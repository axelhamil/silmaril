//! The few calls of the CUDA driver that share memory with Vulkan. The driver ships the library, nothing links to it.

use std::{
    ffi::{CStr, c_char, c_int, c_uint, c_void},
    os::fd::{AsRawFd, IntoRawFd, OwnedFd},
    ptr,
    sync::Arc,
};

use anyhow::{Context as _, bail};
use libloading::os::unix::{Library, RTLD_GLOBAL, RTLD_NOW};

type Status = c_int;
type RawContext = *mut c_void;
pub type Stream = *mut c_void;
pub type ExternalMemory = *mut c_void;
pub type DevicePointer = u64;

/// A stream that waits for the default one, on which the effect does part of its work.
const STREAM_DEFAULT: c_uint = 0;
/// The thread sleeps while the GPU works. By default CUDA keeps a core busy until the effect is done.
const BLOCKING_SYNC: c_uint = 4;
const OPAQUE_FD: c_int = 1;
const DEDICATED: c_uint = 1;

#[repr(C)]
struct MemoryHandle {
    kind: c_int,
    /// A union in C, as large as two pointers.
    fd: [u64; 2],
    size: u64,
    flags: c_uint,
    reserved: [c_uint; 16],
}

#[repr(C)]
struct MemoryRange {
    offset: u64,
    size: u64,
    flags: c_uint,
    reserved: [c_uint; 16],
}

macro_rules! driver {
    ($($name:ident = $symbol:literal ($($argument:ty),*);)+) => {
        pub struct Driver {
            $($name: unsafe extern "C" fn($($argument),*) -> Status,)+
            error_string: unsafe extern "C" fn(Status, *mut *const c_char) -> Status,
            _library: Library,
        }

        impl Driver {
            fn read(library: Library) -> anyhow::Result<Self> {
                // SAFETY: each symbol has this signature in the interface of the driver, stable for its version suffix.
                unsafe {
                    Ok(Self {
                        $($name: *library.get($symbol)?,)+
                        error_string: *library.get(b"cuGetErrorString\0")?,
                        _library: library,
                    })
                }
            }
        }
    };
}

driver! {
    init = b"cuInit\0" (c_uint);
    device_count = b"cuDeviceGetCount\0" (*mut c_int);
    device = b"cuDeviceGet\0" (*mut c_int, c_int);
    device_uuid = b"cuDeviceGetUuid_v2\0" (*mut [u8; 16], c_int);
    set_context_flags = b"cuDevicePrimaryCtxSetFlags_v2\0" (c_int, c_uint);
    retain_context = b"cuDevicePrimaryCtxRetain\0" (*mut RawContext, c_int);
    release_context = b"cuDevicePrimaryCtxRelease_v2\0" (c_int);
    memory = b"cuMemGetInfo_v2\0" (*mut usize, *mut usize);
    set_current = b"cuCtxSetCurrent\0" (RawContext);
    create_stream = b"cuStreamCreate\0" (*mut Stream, c_uint);
    synchronize = b"cuStreamSynchronize\0" (Stream);
    destroy_stream = b"cuStreamDestroy_v2\0" (Stream);
    import_memory = b"cuImportExternalMemory\0" (*mut ExternalMemory, *const MemoryHandle);
    map_buffer = b"cuExternalMemoryGetMappedBuffer\0" (*mut DevicePointer, ExternalMemory, *const MemoryRange);
    destroy_memory = b"cuDestroyExternalMemory\0" (ExternalMemory);
    free = b"cuMemFree_v2\0" (DevicePointer);
}

impl Driver {
    pub fn load() -> anyhow::Result<Self> {
        // SAFETY: the library of the installed driver, whose initializers have no requirement.
        let library = unsafe { Library::open(Some("libcuda.so.1"), RTLD_NOW | RTLD_GLOBAL) };
        Self::read(library.context("the NVIDIA driver has no CUDA library")?)
    }

    fn check(&self, call: &str, status: Status) -> anyhow::Result<()> {
        if status == 0 {
            return Ok(());
        }

        let mut text = ptr::null();
        // SAFETY: `text` receives a static string, or stays null.
        unsafe { (self.error_string)(status, &mut text) };
        if text.is_null() {
            bail!("CUDA failed to {call} ({status})");
        }
        // SAFETY: a static string of the driver, terminated.
        let text = unsafe { CStr::from_ptr(text) }.to_string_lossy();
        bail!("CUDA failed to {call} ({status}, {text})")
    }

    fn find_device(&self, uuid: [u8; 16]) -> anyhow::Result<c_int> {
        let mut count = 0;
        // SAFETY: `count` is live.
        self.check("count the GPUs", unsafe { (self.device_count)(&mut count) })?;

        for index in 0..count {
            let (mut device, mut found) = (0, [0; 16]);
            // SAFETY: `device` is live, and `index` is in range.
            self.check("open a GPU", unsafe { (self.device)(&mut device, index) })?;
            // SAFETY: `found` is as large as a UUID.
            self.check("identify a GPU", unsafe { (self.device_uuid)(&mut found, device) })?;
            if found == uuid {
                return Ok(device);
            }
        }
        bail!("CUDA does not see the GPU that draws the picture")
    }
}

/// The CUDA context of the GPU Vulkan draws with, and the stream the effect runs on.
pub struct Context {
    driver: &'static Driver,
    device: c_int,
    raw: RawContext,
    stream: Stream,
}

// SAFETY: contexts and streams may be used from any thread, once the context is current there.
unsafe impl Send for Context {}
// SAFETY: as above, and nothing changes behind a shared reference.
unsafe impl Sync for Context {}

impl Context {
    pub fn new(driver: &'static Driver, uuid: [u8; 16]) -> anyhow::Result<Arc<Self>> {
        // SAFETY: no requirement.
        driver.check("start", unsafe { (driver.init)(0) })?;
        let device = driver.find_device(uuid)?;

        // SAFETY: no requirement.
        driver.check("set how to wait", unsafe { (driver.set_context_flags)(device, BLOCKING_SYNC) })?;

        let mut raw = ptr::null_mut();
        // SAFETY: `raw` is live. The drop releases what is retained here.
        driver.check("open a context", unsafe { (driver.retain_context)(&mut raw, device) })?;

        let mut context = Self { driver, device, raw, stream: ptr::null_mut() };
        context.make_current()?;
        // SAFETY: the context is current.
        let status = unsafe { (driver.create_stream)(&mut context.stream, STREAM_DEFAULT) };
        driver.check("create a stream", status)?;

        Ok(Arc::new(context))
    }

    pub fn stream(&self) -> Stream {
        self.stream
    }

    /// To call before anything else on each thread that comes here.
    pub fn make_current(&self) -> anyhow::Result<()> {
        // SAFETY: the context is retained for as long as `self`.
        self.driver.check("enter the context", unsafe { (self.driver.set_current)(self.raw) })
    }

    /// The video memory no program holds, in bytes. The context must be current.
    pub fn free_memory(&self) -> anyhow::Result<u64> {
        let (mut free, mut total) = (0, 0);
        // SAFETY: both are live.
        self.driver.check("read the free memory", unsafe { (self.driver.memory)(&mut free, &mut total) })?;
        Ok(u64::try_from(free)?)
    }

    pub fn wait(&self) -> anyhow::Result<()> {
        // SAFETY: the stream lives as long as `self`.
        self.driver.check("run the effect", unsafe { (self.driver.synchronize)(self.stream) })
    }

    /// `fd` stands for the memory of a buffer of `size` bytes, allocated for it alone.
    pub fn import(&self, fd: OwnedFd, allocated: u64, size: u64) -> anyhow::Result<Import<'_>> {
        let handle = MemoryHandle {
            kind: OPAQUE_FD,
            fd: [u64::from(fd.as_raw_fd().cast_unsigned()), 0],
            size: allocated,
            flags: DEDICATED,
            reserved: [0; 16],
        };
        let mut import = Import { context: self, memory: ptr::null_mut(), pointer: 0 };
        // SAFETY: `handle` describes a dedicated allocation of Vulkan, exported on the same GPU.
        let status = unsafe { (self.driver.import_memory)(&mut import.memory, &handle) };
        self.driver.check("import the memory of Vulkan", status)?;
        // CUDA owns it from now on.
        let _ = fd.into_raw_fd();

        let range = MemoryRange { offset: 0, size, flags: 0, reserved: [0; 16] };
        // SAFETY: the memory was just imported, and holds at least `size` bytes.
        let status = unsafe { (self.driver.map_buffer)(&mut import.pointer, import.memory, &range) };
        self.driver.check("map the memory of Vulkan", status)?;

        Ok(import)
    }

    /// # Safety
    /// Both come from [`Self::import`], are released once, and no work uses them any more.
    pub unsafe fn release(&self, memory: ExternalMemory, pointer: DevicePointer) {
        // SAFETY: vouched by the caller.
        unsafe {
            if pointer != 0 {
                (self.driver.free)(pointer);
            }
            if !memory.is_null() {
                (self.driver.destroy_memory)(memory);
            }
        }
    }
}

impl Drop for Context {
    fn drop(&mut self) {
        let _ = self.make_current();
        // SAFETY: both were obtained once, and whatever used them holds the context, so it is gone.
        unsafe {
            if !self.stream.is_null() {
                (self.driver.destroy_stream)(self.stream);
            }
            (self.driver.release_context)(self.device);
        }
    }
}

/// Memory of Vulkan seen by CUDA. Released on drop unless it is kept.
pub struct Import<'a> {
    context: &'a Context,
    memory: ExternalMemory,
    pointer: DevicePointer,
}

impl Import<'_> {
    pub fn keep(self) -> (ExternalMemory, DevicePointer) {
        let kept = (self.memory, self.pointer);
        std::mem::forget(self);
        kept
    }
}

impl Drop for Import<'_> {
    fn drop(&mut self) {
        // SAFETY: not kept, so nothing used them.
        unsafe { self.context.release(self.memory, self.pointer) };
    }
}
