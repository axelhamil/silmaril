//! One video stream. Its callbacks run on a thread of PipeWire and only note what happened.

use std::cell::{Cell, UnsafeCell};
use std::ffi::{CStr, c_char, c_int, c_void};
use std::os::fd::{AsFd, BorrowedFd, IntoRawFd, OwnedFd};
use std::sync::{Mutex, MutexGuard, PoisonError};

use anyhow::ensure;
use rustix::event::{EventfdFlags, eventfd};

use super::library::{
    AUTOCONNECT, CoreMethods, DIRECTION_INPUT, DONT_RECONNECT, Dictionary, Hook, Interface, Library, MAP_BUFFERS,
    Methods, NodeEvents, NodeInfo, Opaque, PAUSED, PwBuffer, RegistryEvents, StreamEvents, UNCONNECTED, library,
};
use super::pod::{self, Agreed, Pod};

pub struct Stream {
    library: &'static Library,
    thread: Opaque,
    context: Opaque,
    core: Opaque,
    stream: Opaque,
    /// PipeWire keeps its address until the stream is destroyed.
    hook: Box<Hook>,
    /// The same, until the core is.
    registry_hook: Box<Hook>,
    shared: Box<Shared>,
}

struct Shared {
    library: &'static Library,
    node: u32,
    registry: Cell<Opaque>,
    /// PipeWire keeps its address until the core is freed.
    node_hook: UnsafeCell<Hook>,
    /// Readable when an image or a change is there.
    wake: OwnedFd,
    news: Mutex<News>,
}

#[derive(Default)]
struct News {
    stream: usize,
    agreed: Option<Agreed>,
    /// The buffers are not those of before.
    renewed: bool,
    was_ready: bool,
    ended: Option<String>,
    /// What the desktop calls what it records.
    recorded_name: Option<String>,
}

/// Nothing happens to the stream nor to its buffers while this lives.
pub struct Locked<'a>(&'a Stream);

static EVENTS: StreamEvents = StreamEvents {
    version: 2,
    destroy: None,
    state_changed: Some(on_state),
    control_info: None,
    io_changed: None,
    param_changed: Some(on_param),
    add_buffer: Some(on_buffers),
    remove_buffer: Some(on_buffers),
    process: Some(on_process),
    drained: None,
    command: None,
    trigger_done: None,
};

static REGISTRY_EVENTS: RegistryEvents = RegistryEvents { version: 0, global: Some(on_global), global_remove: None };
static NODE_EVENTS: NodeEvents = NodeEvents { version: 0, info: Some(on_info), param: None };

impl Stream {
    /// `remote` is the connection the portal opened, or the one of the user when there is none.
    pub fn connect(remote: Option<OwnedFd>, node: u32, offers: &[Pod]) -> anyhow::Result<Self> {
        let library = library()?;
        let wake = eventfd(0, EventfdFlags::CLOEXEC | EventfdFlags::NONBLOCK)?;
        let null = std::ptr::null_mut();
        let mut stream = Self {
            library,
            thread: null,
            context: null,
            core: null,
            stream: null,
            hook: Box::new(Hook::EMPTY),
            registry_hook: Box::new(Hook::EMPTY),
            shared: Box::new(Shared {
                library,
                node,
                registry: Cell::new(null),
                node_hook: UnsafeCell::new(Hook::EMPTY),
                wake,
                news: Mutex::default(),
            }),
        };

        stream.open(remote)?;
        stream.watch_names();
        stream.listen(node, offers)?;
        Ok(stream)
    }

    fn open(&mut self, remote: Option<OwnedFd>) -> anyhow::Result<()> {
        let library = self.library;
        let null = std::ptr::null_mut();

        // SAFETY: each object is checked before the next one is made from it, and `drop` frees them in reverse order.
        // PipeWire takes the descriptor over, even when it fails.
        unsafe {
            self.thread = (library.pw_thread_loop_new)(c"silmaril".as_ptr(), null);
            ensure!(!self.thread.is_null(), "PipeWire could not start a thread");

            self.context = (library.pw_context_new)((library.pw_thread_loop_get_loop)(self.thread), null, 0);
            ensure!(!self.context.is_null(), "PipeWire could not start");

            self.core = match remote {
                Some(remote) => (library.pw_context_connect_fd)(self.context, remote.into_raw_fd(), null, 0),
                None => (library.pw_context_connect)(self.context, null, 0),
            };
            ensure!(!self.core.is_null(), "PipeWire is not running");
        }
        Ok(())
    }

    fn watch_names(&mut self) {
        let shared = std::ptr::from_ref::<Shared>(&self.shared).cast_mut().cast();

        // SAFETY: the thread is not started yet. A core and a registry start with their interface, whose methods live as
        // long as they do. The core frees the registry; the listener and what it is given outlive both.
        unsafe {
            let core = &*self.core.cast::<Interface<CoreMethods>>();
            let Some(get_registry) = (*core.methods).get_registry else { return };
            let registry = get_registry(core.object, 3, 0);
            self.shared.registry.set(registry);
            let Some(registry) = registry.cast::<Interface<Methods<RegistryEvents>>>().as_ref() else { return };
            let Some(add_listener) = (*registry.methods).add_listener else { return };
            add_listener(registry.object, &raw mut *self.registry_hook, &raw const REGISTRY_EVENTS, shared);
        }
    }

    fn listen(&mut self, node: u32, offers: &[Pod]) -> anyhow::Result<()> {
        let library = self.library;
        let end = std::ptr::null::<c_char>();
        let offers: Vec<*const u64> = offers.iter().map(|offer| offer.as_ptr()).collect();
        let flags = AUTOCONNECT | MAP_BUFFERS | DONT_RECONNECT;

        // SAFETY: the thread only starts at the end, so nothing runs meanwhile. The strings, the listener and what it is
        // given outlive the stream; the offers are copied by the call.
        let result = unsafe {
            let properties = (library.pw_properties_new)(
                c"media.type".as_ptr(),
                c"Video".as_ptr(),
                c"media.category".as_ptr(),
                c"Capture".as_ptr(),
                c"media.role".as_ptr(),
                c"Screen".as_ptr(),
                end,
            );
            self.stream = (library.pw_stream_new)(self.core, c"silmaril".as_ptr(), properties);
            ensure!(!self.stream.is_null(), "PipeWire refused the stream");
            self.shared.news().stream = self.stream.expose_provenance();

            let shared = std::ptr::from_ref::<Shared>(&self.shared).cast_mut().cast();
            (library.pw_stream_add_listener)(self.stream, &raw mut *self.hook, &raw const EVENTS, shared);
            let count = offers.len() as u32;
            let connected =
                (library.pw_stream_connect)(self.stream, DIRECTION_INPUT, node, flags, offers.as_ptr(), count);
            connected.min((library.pw_thread_loop_start)(self.thread))
        };

        ensure!(result >= 0, "PipeWire refused the capture: {}", std::io::Error::from_raw_os_error(-result));
        Ok(())
    }

    pub fn events(&self) -> BorrowedFd<'_> {
        self.shared.wake.as_fd()
    }

    /// What the desktop calls what it records, and the size of its images, once both are known.
    pub fn recorded(&self) -> Option<(String, (u32, u32))> {
        let news = self.shared.news();
        let agreed = news.agreed?;
        Some((news.recorded_name.clone()?, (agreed.width, agreed.height)))
    }

    /// Why the images stopped for good.
    pub fn ended(&self) -> Option<String> {
        self.shared.news().ended.clone()
    }

    pub fn lock(&self) -> Locked<'_> {
        // SAFETY: the thread lives as long as `self`; the guard unlocks it.
        unsafe { (self.library.pw_thread_loop_lock)(self.thread) };
        Locked(self)
    }
}

impl Locked<'_> {
    /// The most recent image. The older ones go back unseen.
    pub fn newest(&self) -> Option<Image<'_>> {
        let _ = rustix::io::read(&self.0.shared.wake, &mut [0; 8]);

        let mut newest = self.dequeue()?;
        while let Some(newer) = self.dequeue() {
            newest = newer;
        }
        Some(newest)
    }

    fn dequeue(&self) -> Option<Image<'_>> {
        // SAFETY: the stream is alive and locked.
        let buffer = unsafe { (self.0.library.pw_stream_dequeue_buffer)(self.0.stream).as_mut()? };
        Some(Image { buffer, lock: self })
    }

    pub fn agreed(&self) -> Option<Agreed> {
        self.0.shared.news().agreed
    }

    /// Whether the buffers changed since the last call.
    pub fn take_renewed(&self) -> bool {
        std::mem::take(&mut self.0.shared.news().renewed)
    }

    pub fn set_active(&self, active: bool) {
        // SAFETY: the stream is alive and locked.
        unsafe { (self.0.library.pw_stream_set_active)(self.0.stream, active) };
        if !active {
            // Nobody would read it: it would stay readable, and the session would never sleep.
            let _ = rustix::io::read(&self.0.shared.wake, &mut [0; 8]);
        }
    }

    /// Starts the negotiation again with other offers.
    pub fn renegotiate(&self, offers: &[Pod]) {
        // SAFETY: the stream is alive and locked.
        unsafe { update(self.0.library, self.0.stream, offers) };
    }
}

impl Drop for Locked<'_> {
    fn drop(&mut self) {
        // SAFETY: locked by `Stream::lock` on this very thread, since the pointers inside are not `Send`.
        unsafe { (self.0.library.pw_thread_loop_unlock)(self.0.thread) };
    }
}

/// An image lent by the compositor, given back when dropped.
pub struct Image<'a> {
    pub buffer: &'a mut PwBuffer,
    lock: &'a Locked<'a>,
}

impl Drop for Image<'_> {
    fn drop(&mut self) {
        let stream = self.lock.0;
        // SAFETY: the buffer was dequeued from this stream, still locked, and is given back once.
        unsafe { (stream.library.pw_stream_queue_buffer)(stream.stream, self.buffer) };
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        let library = self.library;
        // SAFETY: the thread is stopped first, then each object that exists is freed once, before what it was made from.
        unsafe {
            if !self.thread.is_null() {
                (library.pw_thread_loop_stop)(self.thread);
            }
            if !self.stream.is_null() {
                (library.pw_stream_destroy)(self.stream);
            }
            if !self.core.is_null() {
                (library.pw_core_disconnect)(self.core);
            }
            if !self.context.is_null() {
                (library.pw_context_destroy)(self.context);
            }
            if !self.thread.is_null() {
                (library.pw_thread_loop_destroy)(self.thread);
            }
        }
    }
}

impl Shared {
    fn news(&self) -> MutexGuard<'_, News> {
        self.news.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn wake(&self) {
        let _ = rustix::io::write(&self.wake, &1_u64.to_ne_bytes());
    }
}

/// What the listener was given.
///
/// # Safety
///
/// `data` must be the pointer that [`Stream::listen`] registered.
unsafe fn shared<'a>(data: *mut c_void) -> &'a Shared {
    // SAFETY: the box outlives the stream, which outlives its callbacks.
    unsafe { &*data.cast::<Shared>() }
}

unsafe extern "C" fn on_state(data: *mut c_void, _: c_int, state: c_int, error: *const c_char) {
    // SAFETY: called by PipeWire with what it was given.
    let shared = unsafe { shared(data) };
    let mut news = shared.news();

    news.was_ready |= state >= PAUSED;
    let is_over = state < UNCONNECTED || (state == UNCONNECTED && news.was_ready);
    if is_over {
        // SAFETY: null or a string that lives through the call.
        let error = (!error.is_null()).then(|| unsafe { CStr::from_ptr(error) }.to_string_lossy().into_owned());
        news.ended = Some(error.unwrap_or_else(|| "the desktop stopped the capture".to_owned()));
        shared.wake();
    }
}

unsafe extern "C" fn on_param(data: *mut c_void, id: u32, param: *const u32) {
    if id != pod::FORMAT || param.is_null() {
        return;
    }

    // SAFETY: called by PipeWire with what it was given; a parameter starts with the size of what follows its header.
    let (shared, bytes) = unsafe {
        let length = 8 + *param as usize;
        (shared(data), std::slice::from_raw_parts(param.cast::<u8>(), length))
    };
    let Some(agreed) = pod::agreed(bytes) else { return };

    let stream = {
        let mut news = shared.news();
        news.agreed = Some(agreed);
        std::ptr::with_exposed_provenance_mut(news.stream)
    };
    // SAFETY: this is a callback of that stream.
    unsafe { update(shared.library, stream, &[pod::buffers(agreed.modifier.is_some()), pod::crop()]) };
}

unsafe extern "C" fn on_global(
    data: *mut c_void,
    id: u32,
    _: u32,
    kind: *const c_char,
    version: u32,
    _: *const Dictionary,
) {
    // SAFETY: called by PipeWire with what it was given, while the registry lives. The core frees the node; the listener
    // and what it is given outlive both.
    unsafe {
        let shared = shared(data);
        if id != shared.node {
            return;
        }

        let Some(registry) = shared.registry.get().cast::<Interface<Methods<RegistryEvents>>>().as_ref() else {
            return;
        };
        let Some(bind) = (*registry.methods).bind else { return };
        let node = bind(registry.object, id, kind, version, 0);
        let Some(node) = node.cast::<Interface<Methods<NodeEvents>>>().as_ref() else { return };
        let Some(add_listener) = (*node.methods).add_listener else { return };
        add_listener(node.object, shared.node_hook.get(), &raw const NODE_EVENTS, data);
    }
}

unsafe extern "C" fn on_info(data: *mut c_void, info: *const NodeInfo) {
    // SAFETY: called by PipeWire with what it was given, and with a dictionary whose strings live through the call.
    unsafe {
        let Some(properties) = info.as_ref().and_then(|info| info.properties.as_ref()) else { return };
        if properties.count == 0 {
            return;
        }

        let name = std::slice::from_raw_parts(properties.items, properties.count as usize)
            .iter()
            .find(|[key, value]| !value.is_null() && CStr::from_ptr(*key) == c"media.name")
            .map(|[_, value]| CStr::from_ptr(*value).to_string_lossy().into_owned());
        if name.is_some() {
            shared(data).news().recorded_name = name;
        }
    }
}

unsafe extern "C" fn on_buffers(data: *mut c_void, _: *mut PwBuffer) {
    // SAFETY: called by PipeWire with what it was given.
    unsafe { shared(data) }.news().renewed = true;
}

unsafe extern "C" fn on_process(data: *mut c_void) {
    // SAFETY: called by PipeWire with what it was given.
    unsafe { shared(data) }.wake();
}

/// # Safety
///
/// `stream` must be alive, and locked unless this runs in one of its callbacks.
unsafe fn update(library: &Library, stream: Opaque, params: &[Pod]) {
    let params: Vec<*const u64> = params.iter().map(|param| param.as_ptr()).collect();
    // SAFETY: the caller answers for the stream, and the parameters are copied by the call.
    unsafe { (library.pw_stream_update_params)(stream, params.as_ptr(), params.len() as u32) };
}
