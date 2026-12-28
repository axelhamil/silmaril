//! The C interface of `shim/pass.h`.

use std::{
    ffi::{CStr, CString, c_char, c_void},
    os::unix::ffi::OsStrExt,
    ptr::{self, NonNull},
    sync::LazyLock,
    time::Duration,
};

use anyhow::{Context, anyhow, bail};
use ash::vk::{self, Handle};

use crate::{Conditioning, VulkanHandles, model::Model};

static KERNELS: &[(&CStr, &[u8])] = include!(concat!(env!("OUT_DIR"), "/kernels.rs"));

static ASSETS: LazyLock<Vec<Asset>> = LazyLock::new(|| {
    KERNELS.iter().map(|(name, bytes)| Asset { name: name.as_ptr(), data: bytes.as_ptr(), size: bytes.len() }).collect()
});

#[repr(C)]
struct Asset {
    name: *const c_char,
    data: *const u8,
    size: usize,
}

// SAFETY: the pointers lead to immutable statics.
unsafe impl Send for Asset {}
// SAFETY: as above.
unsafe impl Sync for Asset {}

#[repr(C)]
struct PassInfo {
    instance: *mut c_void,
    physical_device: *mut c_void,
    device: *mut c_void,
    queue_family: u32,
    queue_index: u32,
    assets: *const Asset,
    asset_count: usize,
    model_directory: *const c_char,
    width: u32,
    height: u32,
}

#[repr(C)]
#[derive(Default)]
struct PassLayout {
    input: u64,
    output: u64,
    full_width: u32,
    full_height: u32,
    blend_scale: f32,
}

#[repr(C)]
struct Frame {
    local_tone: f32,
    local_structure: f32,
    skin_structure: f32,
    style: f32,
    seed: u32,
    history: u64,
}

#[repr(C)]
#[derive(Default)]
struct FrameReport {
    gpu_milliseconds: f64,
    timed_out_waits: u32,
}

#[repr(C)]
struct EngineError {
    message: [c_char; 512],
}

impl EngineError {
    fn none() -> Self {
        Self { message: [0; 512] }
    }

    fn message(&self) -> String {
        // SAFETY: the engine terminates what it writes, and the array starts out as zeros.
        unsafe { CStr::from_ptr(self.message.as_ptr()) }.to_string_lossy().into_owned()
    }
}

/// The engine only gives the call that failed and its `VkResult`.
fn failure(message: &str) -> anyhow::Error {
    if message.ends_with(&format!("failed: {}", vk::Result::ERROR_OUT_OF_DEVICE_MEMORY.as_raw())) {
        return anyhow!("not enough video memory for the network");
    }
    anyhow!("the neural engine failed to start: {message}")
}

#[repr(C)]
struct RawPass {
    _opaque: [u8; 0],
}

unsafe extern "C" {
    fn silmaril_pass_create(info: *const PassInfo, layout: *mut PassLayout, error: *mut EngineError) -> *mut RawPass;
    fn silmaril_pass_run(
        pass: *mut RawPass,
        frame: *const Frame,
        report: *mut FrameReport,
        error: *mut EngineError,
    ) -> bool;
    fn silmaril_pass_destroy(pass: *mut RawPass);
}

pub struct Pass {
    raw: NonNull<RawPass>,
    layout: PassLayout,
}

// SAFETY: the engine keeps no thread-local state, and every use of the pass goes through an exclusive reference.
unsafe impl Send for Pass {}

impl Pass {
    /// # Safety
    /// As [`crate::NeuralPass::new`].
    pub unsafe fn new(handles: VulkanHandles, model: &Model, width: u32, height: u32) -> anyhow::Result<Self> {
        let directory = CString::new(model.directory.as_os_str().as_bytes()).context("the model path holds a NUL")?;
        let info = PassInfo {
            instance: ptr::with_exposed_provenance_mut(handles.instance.as_raw() as usize),
            physical_device: ptr::with_exposed_provenance_mut(handles.physical_device.as_raw() as usize),
            device: ptr::with_exposed_provenance_mut(handles.device.as_raw() as usize),
            queue_family: handles.queue_family,
            queue_index: handles.queue_index,
            assets: ASSETS.as_ptr(),
            asset_count: ASSETS.len(),
            model_directory: directory.as_ptr(),
            width,
            height,
        };
        let mut layout = PassLayout::default();
        let mut error = EngineError::none();

        // SAFETY: the caller vouches for the handles, and the other pointers are live for the call; the assets the
        // engine keeps are never freed.
        let raw = unsafe { silmaril_pass_create(&info, &mut layout, &mut error) };
        let raw = NonNull::new(raw).ok_or_else(|| failure(&error.message()))?;

        Ok(Self { raw, layout })
    }

    pub fn input(&self) -> vk::Buffer {
        vk::Buffer::from_raw(self.layout.input)
    }

    pub fn output(&self) -> vk::Buffer {
        vk::Buffer::from_raw(self.layout.output)
    }

    pub fn full_size(&self) -> (u32, u32) {
        (self.layout.full_width, self.layout.full_height)
    }

    pub fn blend_scale(&self) -> f32 {
        self.layout.blend_scale
    }

    /// # Safety
    /// As [`crate::NeuralPass::run`].
    pub unsafe fn run(
        &mut self,
        conditioning: &Conditioning,
        seed: u32,
        history: Option<vk::Buffer>,
    ) -> anyhow::Result<Duration> {
        let frame = Frame {
            local_tone: conditioning.local_tone,
            local_structure: conditioning.local_structure,
            skin_structure: conditioning.skin_structure,
            style: f32::from(conditioning.style),
            seed,
            history: history.map_or(0, Handle::as_raw),
        };
        let mut report = FrameReport::default();
        let mut error = EngineError::none();

        // SAFETY: the pass is live, the caller keeps the queue to this thread and vouches for the history.
        if !unsafe { silmaril_pass_run(self.raw.as_ptr(), &frame, &mut report, &mut error) } {
            bail!("the neural engine failed: {}", error.message());
        }
        if report.timed_out_waits > 0 {
            log::warn!(
                "{} chained kernels gave up waiting, the neural pass now runs with barriers",
                report.timed_out_waits
            );
        }

        Ok(Duration::from_secs_f64(report.gpu_milliseconds.max(0.0) / 1000.0))
    }
}

impl Drop for Pass {
    fn drop(&mut self) {
        // SAFETY: created by the engine, destroyed once.
        unsafe { silmaril_pass_destroy(self.raw.as_ptr()) };
    }
}
