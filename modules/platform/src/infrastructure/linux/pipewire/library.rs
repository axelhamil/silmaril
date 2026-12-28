//! The few functions of libpipewire this needs, loaded at run time: the program starts on a system without it.
//!
//! The structures follow the public headers of PipeWire 0.3, whose layout is stable since 0.3.48.

use std::ffi::{c_char, c_int, c_void};
use std::sync::OnceLock;

use anyhow::Context;

/// The states of a stream. An error is below them all.
pub const UNCONNECTED: c_int = 0;
pub const PAUSED: c_int = 2;

pub const DIRECTION_INPUT: c_int = 0;
pub const AUTOCONNECT: c_int = 1 << 0;
pub const MAP_BUFFERS: c_int = 1 << 2;
pub const DONT_RECONNECT: c_int = 1 << 7;

pub type Opaque = *mut c_void;

#[repr(C)]
pub struct Hook {
    link: [*mut c_void; 2],
    callbacks: [*const c_void; 2],
    removed: *const c_void,
    private: *mut c_void,
}

impl Hook {
    pub const EMPTY: Self = Self {
        link: [std::ptr::null_mut(); 2],
        callbacks: [std::ptr::null(); 2],
        removed: std::ptr::null(),
        private: std::ptr::null_mut(),
    };
}

/// PipeWire reads as many fields as `version` announces: all those of version 2 must be here.
#[repr(C)]
pub struct StreamEvents {
    pub version: u32,
    pub destroy: Option<unsafe extern "C" fn(*mut c_void)>,
    pub state_changed: Option<unsafe extern "C" fn(*mut c_void, c_int, c_int, *const c_char)>,
    pub control_info: Option<unsafe extern "C" fn(*mut c_void, u32, *const c_void)>,
    pub io_changed: Option<unsafe extern "C" fn(*mut c_void, u32, *mut c_void, u32)>,
    pub param_changed: Option<unsafe extern "C" fn(*mut c_void, u32, *const u32)>,
    pub add_buffer: Option<unsafe extern "C" fn(*mut c_void, *mut PwBuffer)>,
    pub remove_buffer: Option<unsafe extern "C" fn(*mut c_void, *mut PwBuffer)>,
    pub process: Option<unsafe extern "C" fn(*mut c_void)>,
    pub drained: Option<unsafe extern "C" fn(*mut c_void)>,
    pub command: Option<unsafe extern "C" fn(*mut c_void, *const c_void)>,
    pub trigger_done: Option<unsafe extern "C" fn(*mut c_void)>,
}

/// What a core and a registry point to.
#[repr(C)]
pub struct Interface<M> {
    kind: *const c_char,
    version: u32,
    pub methods: *const M,
    pub object: *mut c_void,
}

/// Its later methods are left out: PipeWire owns it.
#[repr(C)]
pub struct CoreMethods {
    pub version: u32,
    before: [Option<unsafe extern "C" fn()>; 5],
    pub get_registry: Option<unsafe extern "C" fn(*mut c_void, u32, usize) -> Opaque>,
}

/// The first methods of a registry, and the first one of a node: its later ones are left out, PipeWire owns it.
#[repr(C)]
pub struct Methods<E> {
    pub version: u32,
    pub add_listener: Option<unsafe extern "C" fn(*mut c_void, *mut Hook, *const E, *mut c_void) -> c_int>,
    /// Only a registry has it.
    pub bind: Option<unsafe extern "C" fn(*mut c_void, u32, *const c_char, u32, usize) -> Opaque>,
}

#[repr(C)]
pub struct RegistryEvents {
    pub version: u32,
    pub global: Option<unsafe extern "C" fn(*mut c_void, u32, u32, *const c_char, u32, *const Dictionary)>,
    pub global_remove: Option<unsafe extern "C" fn(*mut c_void, u32)>,
}

#[repr(C)]
pub struct NodeEvents {
    pub version: u32,
    pub info: Option<unsafe extern "C" fn(*mut c_void, *const NodeInfo)>,
    pub param: Option<unsafe extern "C" fn(*mut c_void, c_int, u32, u32, u32, *const c_void)>,
}

/// Its later fields are left out: PipeWire owns it.
#[repr(C)]
pub struct NodeInfo {
    id: u32,
    max_ports: [u32; 2],
    change_mask: u64,
    port_counts: [u32; 2],
    state: c_int,
    error: *const c_char,
    pub properties: *const Dictionary,
}

#[repr(C)]
pub struct Dictionary {
    flags: u32,
    pub count: u32,
    pub items: *const [*const c_char; 2],
}

/// Its later fields are left out: it is only ever used behind a pointer.
#[repr(C)]
pub struct PwBuffer {
    pub buffer: *mut SpaBuffer,
}

#[repr(C)]
pub struct SpaBuffer {
    pub n_metas: u32,
    pub n_datas: u32,
    pub metas: *mut SpaMeta,
    pub datas: *mut SpaData,
}

#[repr(C)]
pub struct SpaMeta {
    pub kind: u32,
    pub size: u32,
    pub data: *mut c_void,
}

#[repr(C)]
pub struct SpaData {
    pub kind: u32,
    pub flags: u32,
    pub fd: i64,
    pub map_offset: u32,
    pub max_size: u32,
    pub data: *mut c_void,
    pub chunk: *mut SpaChunk,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SpaChunk {
    pub offset: u32,
    pub size: u32,
    pub stride: i32,
    pub flags: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Region {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

macro_rules! library {
    ($($name:ident: $signature:ty,)*) => {
        pub struct Library {
            $(pub $name: $signature,)*
            /// Keeps the functions above valid.
            _file: libloading::Library,
        }

        impl Library {
            fn load() -> anyhow::Result<Self> {
                // SAFETY: the initialisation code of libpipewire asks nothing of who loads it.
                let file = unsafe { libloading::Library::new("libpipewire-0.3.so.0") }
                    .context("PipeWire is not installed (libpipewire-0.3.so.0)")?;

                // SAFETY: each signature is the one of the public headers.
                unsafe { Ok(Self { $($name: *file.get::<$signature>(concat!(stringify!($name), "\0").as_bytes())?,)* _file: file }) }
            }
        }
    };
}

library! {
    pw_init: unsafe extern "C" fn(*mut c_int, *mut c_void),
    pw_properties_new: unsafe extern "C" fn(*const c_char, ...) -> Opaque,
    pw_thread_loop_new: unsafe extern "C" fn(*const c_char, *const c_void) -> Opaque,
    pw_thread_loop_destroy: unsafe extern "C" fn(Opaque),
    pw_thread_loop_get_loop: unsafe extern "C" fn(Opaque) -> Opaque,
    pw_thread_loop_start: unsafe extern "C" fn(Opaque) -> c_int,
    pw_thread_loop_stop: unsafe extern "C" fn(Opaque),
    pw_thread_loop_lock: unsafe extern "C" fn(Opaque),
    pw_thread_loop_unlock: unsafe extern "C" fn(Opaque),
    pw_context_new: unsafe extern "C" fn(Opaque, Opaque, usize) -> Opaque,
    pw_context_destroy: unsafe extern "C" fn(Opaque),
    pw_context_connect: unsafe extern "C" fn(Opaque, Opaque, usize) -> Opaque,
    pw_context_connect_fd: unsafe extern "C" fn(Opaque, c_int, Opaque, usize) -> Opaque,
    pw_core_disconnect: unsafe extern "C" fn(Opaque) -> c_int,
    pw_stream_new: unsafe extern "C" fn(Opaque, *const c_char, Opaque) -> Opaque,
    pw_stream_destroy: unsafe extern "C" fn(Opaque),
    pw_stream_add_listener: unsafe extern "C" fn(Opaque, *mut Hook, *const StreamEvents, *mut c_void),
    pw_stream_connect: unsafe extern "C" fn(Opaque, c_int, u32, c_int, *const *const u64, u32) -> c_int,
    pw_stream_update_params: unsafe extern "C" fn(Opaque, *const *const u64, u32) -> c_int,
    pw_stream_set_active: unsafe extern "C" fn(Opaque, bool) -> c_int,
    pw_stream_dequeue_buffer: unsafe extern "C" fn(Opaque) -> *mut PwBuffer,
    pw_stream_queue_buffer: unsafe extern "C" fn(Opaque, *mut PwBuffer) -> c_int,
}

/// Loaded once, and never unloaded: the library keeps threads and exit handlers of its own.
pub fn library() -> anyhow::Result<&'static Library> {
    static LOADED: OnceLock<Result<Library, String>> = OnceLock::new();

    let loaded = LOADED.get_or_init(|| {
        let library = Library::load().map_err(|error| format!("{error:#}"))?;
        // SAFETY: null arguments are allowed, and this runs once.
        unsafe { (library.pw_init)(std::ptr::null_mut(), std::ptr::null_mut()) };
        Ok(library)
    });
    loaded.as_ref().map_err(|error| anyhow::anyhow!("{error}"))
}

pub fn is_installed() -> anyhow::Result<()> {
    library().map(|_| ())
}
