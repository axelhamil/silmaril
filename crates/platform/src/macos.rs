mod capture;
mod overlay;
mod stack;
mod window_list;

use std::ops::ControlFlow;
use std::time::{Duration, Instant};

use anyhow::{Context, bail};
use objc2::MainThreadMarker;
use objc2::rc::autoreleasepool;
use objc2_app_kit::{NSApplication, NSEventMask};
use objc2_core_foundation::{CFRunLoop, kCFRunLoopDefaultMode};
use objc2_core_graphics::{CGPreflightScreenCaptureAccess, CGRequestScreenCaptureAccess};
use objc2_foundation::NSDefaultRunLoopMode;

use crate::{Event, Mechanism, Platform, Target, WindowInfo, title_or_app};
use capture::{Capture, Stop};
use overlay::Overlay;
use stack::Window;

const IDLE_AFTER: Duration = Duration::from_millis(50);

/// macOS does not tell when the window of another application moves, so it is looked up at the pace of a 60 Hz screen.
const TRACK_EVERY: Duration = Duration::from_millis(16);

type Flow = anyhow::Result<ControlFlow<()>>;
type OnEvent<'a> = &'a mut dyn FnMut(Event<'_>) -> Flow;

pub struct Session {
    target: u32,
    title: String,
    overlay: Overlay,
    size: (u32, u32),
    visible: bool,
}

pub fn mechanism() -> anyhow::Result<Mechanism> {
    ensure_permission()?;
    Ok(Mechanism { name: "macOS", limit: None })
}

pub fn windows() -> anyhow::Result<Vec<WindowInfo>> {
    ensure_permission()?;

    let candidates = window_list::on_screen().into_iter().filter(window_list::is_candidate);
    let infos = candidates.enumerate().map(|(position, window)| WindowInfo {
        id: window.id.to_string(),
        app: window.app,
        title: window.title,
        focused: position == 0,
    });

    Ok(infos.collect())
}

pub fn check(target: &Target) -> anyhow::Result<()> {
    ensure_permission()?;
    find(target).map(|_| ())
}

/// Chromium shares its frames as IOSurfaces here, which another process cannot list: it is never known to play anything.
pub struct Browser;

impl Browser {
    pub fn new(_process: u32) -> Self {
        Self
    }

    pub fn playing(&mut self) -> Vec<Vec<(u32, u32)>> {
        Vec::new()
    }
}

impl Platform for Session {
    fn open(target: &Target) -> anyhow::Result<Self> {
        let mtm = main_thread()?;
        ensure_permission()?;

        let window = find(target)?;
        let overlay = Overlay::new(mtm, window.bounds)?;
        let size = overlay.size();
        let title = title_or_app(&window.title, &window.app).to_owned();

        Ok(Self { target: window.id, title, overlay, size, visible: true })
    }

    fn display(&self) -> Option<Box<dyn wgpu::wgt::WgpuHasDisplayHandle>> {
        None
    }

    fn surface(&self, instance: &wgpu::Instance) -> anyhow::Result<wgpu::Surface<'static>> {
        self.overlay.surface(instance)
    }

    fn size(&self) -> (u32, u32) {
        self.size
    }

    fn title(&self) -> &str {
        &self.title
    }

    fn process(&self) -> Option<u32> {
        None
    }

    fn run(
        &mut self,
        device: &wgpu::Device,
        _queue: &wgpu::Queue,
        on_event: &mut dyn FnMut(Event<'_>) -> anyhow::Result<ControlFlow<()>>,
    ) -> anyhow::Result<()> {
        let app = NSApplication::sharedApplication(main_thread()?);
        let capture = Capture::start(self.target, self.size)?;
        let now = Instant::now();
        let mut running = Running {
            session: self,
            device,
            on_event,
            capture,
            frame: None,
            stale: false,
            tracked: now,
            notified: now,
        };

        while autoreleasepool(|_| running.turn(&app))?.is_continue() {}
        Ok(())
    }
}

/// State of one call to [`Platform::run`].
struct Running<'a> {
    session: &'a mut Session,
    device: &'a wgpu::Device,
    on_event: OnEvent<'a>,
    capture: Capture,
    /// Last frame, kept to draw again after a resize or a return to the front: a paused video sends no new one.
    frame: Option<wgpu::Texture>,
    /// Whether `frame` still has to be shown.
    stale: bool,
    tracked: Instant,
    notified: Instant,
}

impl Running<'_> {
    fn turn(&mut self, app: &NSApplication) -> Flow {
        pump(app, self.time_to_wait());

        if let Some(stop) = self.capture.take_stop() {
            return self.finish(stop);
        }
        if self.tracked.elapsed() >= TRACK_EVERY && self.track()?.is_break() {
            return Ok(ControlFlow::Break(()));
        }
        if self.show_frame()?.is_break() {
            return Ok(ControlFlow::Break(()));
        }
        if self.notified.elapsed() >= IDLE_AFTER {
            return self.notify(Event::Idle);
        }

        Ok(ControlFlow::Continue(()))
    }

    fn time_to_wait(&self) -> Duration {
        let until_track = TRACK_EVERY.saturating_sub(self.tracked.elapsed());
        let until_idle = IDLE_AFTER.saturating_sub(self.notified.elapsed());

        until_track.min(until_idle)
    }

    /// Losing the capture because the window closed is a normal end.
    fn finish(&self, stop: Stop) -> Flow {
        match stop {
            Stop::Failed(reason) if exists(self.session.target) => bail!("the capture stopped: {reason}"),
            Stop::Failed(_) | Stop::ByUser => Ok(ControlFlow::Break(())),
        }
    }

    /// Brings the overlay back on the target and tells what changed.
    fn track(&mut self) -> Flow {
        self.tracked = Instant::now();

        let windows = window_list::on_screen();
        let target = windows.iter().find(|window| window.id == self.session.target);
        match target {
            Some(target) => self.session.overlay.move_to(target.bounds),
            None if !exists(self.session.target) => return Ok(ControlFlow::Break(())),
            None => {}
        }

        if self.update_size()?.is_break() {
            return Ok(ControlFlow::Break(()));
        }

        let visible = stack::is_in_front(&windows, self.session.target, self.session.overlay.id());
        self.update_visible(visible)
    }

    fn update_size(&mut self) -> Flow {
        let size = self.session.overlay.size();
        self.capture.follow_size(size);

        if size == self.session.size {
            return Ok(ControlFlow::Continue(()));
        }

        self.session.size = size;
        self.stale = true;
        self.notify(Event::Resized { width: size.0, height: size.1 })
    }

    fn update_visible(&mut self, visible: bool) -> Flow {
        if visible == self.session.visible {
            return Ok(ControlFlow::Continue(()));
        }

        self.session.visible = visible;
        self.stale = true;
        self.notify(Event::Visible(visible))
    }

    fn show_frame(&mut self) -> Flow {
        if let Some(frame) = self.capture.take_frame() {
            self.frame = Some(frame.into_texture(self.device)?);
            self.stale = true;
        }

        if !self.stale || !self.session.visible {
            return Ok(ControlFlow::Continue(()));
        }

        // wgpu textures are handles: this clones a reference, not the pixels.
        let Some(frame) = self.frame.clone() else { return Ok(ControlFlow::Continue(())) };
        self.stale = false;
        self.notify(Event::Frame(&frame))
    }

    fn notify(&mut self, event: Event<'_>) -> Flow {
        let flow = (self.on_event)(event);
        self.notified = Instant::now();
        flow
    }
}

/// Handles what AppKit has for us, then waits for a frame or for the end of `timeout`.
fn pump(app: &NSApplication, timeout: Duration) {
    // SAFETY: the constant is initialized when Foundation loads.
    let mode = unsafe { NSDefaultRunLoopMode };
    while let Some(event) = app.nextEventMatchingMask_untilDate_inMode_dequeue(NSEventMask::Any, None, mode, true) {
        app.sendEvent(&event);
    }

    // SAFETY: the constant is initialized when CoreFoundation loads.
    let mode = unsafe { kCFRunLoopDefaultMode };
    CFRunLoop::run_in_mode(mode, timeout.as_secs_f64(), true);
}

fn find(target: &Target) -> anyhow::Result<Window> {
    let mut visible = window_list::on_screen().into_iter().filter(window_list::is_candidate);

    match target {
        Target::Focused => visible.next().context("no window is open on this screen"),
        Target::Matching(text) => visible
            .find(|window| matches(window, text))
            .or_else(|| find_in_other_spaces(text))
            .with_context(|| format!("no window has \"{text}\" in its application or title")),
    }
}

/// A full-screen video has a space of its own, which is not the one the command is typed in. Applications also keep
/// hidden windows there, recognizable by their lack of title.
fn find_in_other_spaces(text: &str) -> Option<Window> {
    window_list::everywhere()
        .into_iter()
        .filter(window_list::is_candidate)
        .find(|window| !window.title.is_empty() && matches(window, text))
}

fn matches(window: &Window, text: &str) -> bool {
    let text = text.to_lowercase();
    window.app.to_lowercase().contains(&text) || window.title.to_lowercase().contains(&text)
}

fn exists(id: u32) -> bool {
    window_list::everywhere().iter().any(|window| window.id == id)
}

fn main_thread() -> anyhow::Result<MainThreadMarker> {
    MainThreadMarker::new().context("the overlay only works on the main thread")
}

fn ensure_permission() -> anyhow::Result<()> {
    if CGPreflightScreenCaptureAccess() || CGRequestScreenCaptureAccess() {
        return Ok(());
    }

    bail!(
        "macOS does not let Silmaril see the screen. Open System Settings > Privacy & Security > Screen & System Audio \
         Recording (Screen Recording on macOS 14), turn on Silmaril, or the terminal it was started from, then start \
         it again"
    )
}
