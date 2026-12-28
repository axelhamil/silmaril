//! The C interface of NVIDIA's Video Effects library. The declarations follow `nvVideoEffects.h` and `nvCVImage.h` of
//! the Maxine VFX SDK, MIT License, Copyright (c) 2020-2021 NVIDIA Corporation, see `THIRD_PARTY_NOTICES.md`.

use std::{
    ffi::{CStr, c_char, c_int, c_uint, c_void},
    path::Path,
    ptr,
    sync::Arc,
};

use anyhow::{Context as _, bail};
use libloading::os::unix::{Library, RTLD_GLOBAL, RTLD_NOW};

use super::{
    cuda::{Context, Stream},
    memory::SharedBuffer,
};
use crate::Package;

/// Dependencies first. Each one finds those already loaded by their name, which is what spares `LD_LIBRARY_PATH`. The
/// last two are what the library would otherwise look for on the system when it creates the effect.
const LIBRARIES: [&str; 12] = [
    "libnppc.so.12",
    "libnppial.so.12",
    "libnppicc.so.12",
    "libnppidei.so.12",
    "libnppig.so.12",
    "libcudnn.so.9",
    "libNVCVImage.so",
    "libnvngxruntime.so",
    "libVideoFXLocal.so",
    "libVideoFX.so",
    "libnvVFXVideoSuperRes.so",
    crate::infrastructure::folder::package::NETWORK,
];

const RGBA: c_int = 6;
const UNSIGNED_BYTES: c_int = 1;
const INTERLEAVED: c_uint = 0;
const ON_GPU: c_uint = 1;
const WAIT: c_int = 0;

type Status = c_int;
type Handle = *mut c_void;

/// `NvCVImage`.
#[repr(C)]
struct Image {
    width: c_uint,
    height: c_uint,
    row_bytes: c_int,
    format: c_int,
    component: c_int,
    /// Sizes, layout, location and colour space, one byte each.
    traits: [u8; 8],
    pixels: *mut c_void,
    delete_pointer: *mut c_void,
    delete: Option<unsafe extern "C" fn(*mut c_void)>,
    bytes: u64,
}

macro_rules! library {
    ($($name:ident = $symbol:literal ($($argument:ty),*);)+) => {
        pub struct Vfx {
            $($name: unsafe extern "C" fn($($argument),*) -> Status,)+
            destroy: unsafe extern "C" fn(Handle),
            error_string: unsafe extern "C" fn(Status) -> *const c_char,
            _libraries: Vec<Library>,
        }

        impl Vfx {
            fn read(libraries: Vec<Library>) -> anyhow::Result<Self> {
                let global = Library::this();
                // SAFETY: the signatures of the headers, which the version of the package pins.
                unsafe {
                    Ok(Self {
                        $($name: *global.get($symbol)?,)+
                        destroy: *global.get(b"NvVFX_DestroyEffect\0")?,
                        error_string: *global.get(b"NvCV_GetErrorStringFromCode\0")?,
                        _libraries: libraries,
                    })
                }
            }
        }
    };
}

library! {
    create = b"NvVFX_CreateEffect\0" (*const c_char, *mut Handle);
    set_u32 = b"NvVFX_SetU32\0" (Handle, *const c_char, c_uint);
    set_f32 = b"NvVFX_SetF32\0" (Handle, *const c_char, f32);
    set_image = b"NvVFX_SetImage\0" (Handle, *const c_char, *mut Image);
    set_stream = b"NvVFX_SetCudaStream\0" (Handle, *const c_char, Stream);
    load = b"NvVFX_Load\0" (Handle);
    run = b"NvVFX_Run\0" (Handle, c_int);
    init_image = b"NvCVImage_Init\0"
        (*mut Image, c_uint, c_uint, c_int, *mut c_void, c_int, c_int, c_uint, c_uint);
}

impl Vfx {
    /// The CUDA driver must be loaded.
    pub fn load(package: &Package) -> anyhow::Result<Self> {
        package.check()?;
        let folder = package.libraries();
        let libraries = LIBRARIES.iter().map(|name| open(&folder.join(name))).collect::<anyhow::Result<_>>()?;

        Self::read(libraries).context("another version of RTX Video is installed")
    }

    fn check(&self, call: &str, status: Status) -> anyhow::Result<()> {
        if status == 0 {
            return Ok(());
        }

        // SAFETY: any code is accepted.
        let text = unsafe { (self.error_string)(status) };
        if text.is_null() {
            bail!("RTX Video failed to {call} ({status})");
        }
        // SAFETY: a static string of the library, terminated.
        let text = unsafe { CStr::from_ptr(text) }.to_string_lossy();
        bail!("RTX Video failed to {call} ({status}, {text})")
    }

    fn describe(&self, buffer: &SharedBuffer) -> anyhow::Result<Box<Image>> {
        let (width, height) = buffer.size();
        let mut image = Box::new(Image {
            width: 0,
            height: 0,
            row_bytes: 0,
            format: 0,
            component: 0,
            traits: [0; 8],
            pixels: ptr::null_mut(),
            delete_pointer: ptr::null_mut(),
            delete: None,
            bytes: 0,
        });
        let pixels = ptr::with_exposed_provenance_mut(usize::try_from(buffer.pointer())?);
        let row_bytes = c_int::try_from(buffer.row_bytes())?;

        // SAFETY: `image` is live, and `pixels` is only kept as an address of the GPU.
        let status = unsafe {
            (self.init_image)(&mut *image, width, height, row_bytes, pixels, RGBA, UNSIGNED_BYTES, INTERLEAVED, ON_GPU)
        };
        self.check("describe a picture", status)?;
        Ok(image)
    }
}

fn open(path: &Path) -> anyhow::Result<Library> {
    // SAFETY: a library of NVIDIA the user installed, whose checksum was verified then.
    unsafe { Library::open(Some(path), RTLD_NOW | RTLD_GLOBAL) }
        .with_context(|| format!("cannot load {}", path.display()))
}

/// The effect, loaded for one pair of buffers.
pub struct SuperResolution {
    vfx: &'static Vfx,
    raw: Handle,
    /// The library may keep their address.
    _images: [Box<Image>; 2],
    context: Arc<Context>,
}

// SAFETY: the library ties an effect to a CUDA context, not to a thread, and every use enters the context first.
unsafe impl Send for SuperResolution {}

impl SuperResolution {
    /// # Safety
    /// The context must be current, and both buffers must outlive the effect.
    pub unsafe fn new(
        vfx: &'static Vfx,
        context: Arc<Context>,
        input: &SharedBuffer,
        output: &SharedBuffer,
        quality: u32,
    ) -> anyhow::Result<Self> {
        let mut images = [vfx.describe(input)?, vfx.describe(output)?];
        let [input, output] = images.each_mut().map(|image| ptr::from_mut(&mut **image));

        let mut raw = ptr::null_mut();
        // SAFETY: a terminated name, and a live place for the handle.
        vfx.check("start", unsafe { (vfx.create)(c"VideoSuperRes".as_ptr(), &mut raw) })?;
        let effect = Self { vfx, raw, _images: images, context };

        // SAFETY: the handle is live, the names are terminated, the images live in `effect`, and the caller vouches for
        // the buffers they describe.
        unsafe {
            vfx.check("set the encoding", (vfx.set_u32)(raw, c"ImageEncodingMode".as_ptr(), 0))?;
            vfx.check("set the input", (vfx.set_image)(raw, c"SrcImage0".as_ptr(), input))?;
            vfx.check("set the output", (vfx.set_image)(raw, c"DstImage0".as_ptr(), output))?;
            vfx.check("set the quality", (vfx.set_u32)(raw, c"QualityLevel".as_ptr(), quality))?;
            vfx.check("set the strength", (vfx.set_f32)(raw, c"Strength".as_ptr(), 1.0))?;
            vfx.check("set the stream", (vfx.set_stream)(raw, c"CudaStream".as_ptr(), effect.context.stream()))?;
            vfx.check("load its network", (vfx.load)(raw))?;
        }
        Ok(effect)
    }

    /// Returns once the output is written.
    pub fn run(&mut self) -> anyhow::Result<()> {
        self.context.make_current()?;
        // SAFETY: the effect is loaded, and its buffers outlive it by the contract of `new`.
        self.vfx.check("enlarge the picture", unsafe { (self.vfx.run)(self.raw, WAIT) })?;
        self.context.wait()
    }
}

impl Drop for SuperResolution {
    fn drop(&mut self) {
        let _ = self.context.make_current();
        // SAFETY: created once, destroyed once, and `run` waits for its work.
        unsafe { (self.vfx.destroy)(self.raw) };
    }
}
