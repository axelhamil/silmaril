mod capture;
mod dmabuf;
mod duplicates;
mod hyprland;
mod overlay;
mod shared_buffers;
mod shm;
mod tracker;
mod wayland;

use std::ops::ControlFlow;
use std::ptr::NonNull;
use std::time::{Duration, Instant};

use anyhow::{Context, bail};
use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, RawDisplayHandle, RawWindowHandle, WaylandDisplayHandle,
    WaylandWindowHandle,
};
use wayland_client::{Connection, Proxy};

use self::capture::Capture;
use self::overlay::Overlay;
pub use self::shared_buffers::Browser;
use self::tracker::Tracker;
use self::wayland::{Toplevel, Wayland};
use crate::{Event, Platform, Target, WindowInfo};

const IDLE: Duration = Duration::from_millis(50);

/// Field order matters: the overlay goes before the connection it lives on.
pub struct Session {
    overlay: Overlay,
    tracker: Tracker,
    target: Toplevel,
    visible: bool,
    wayland: Wayland,
}

pub fn windows() -> anyhow::Result<Vec<WindowInfo>> {
    let mut wayland = Wayland::connect()?;
    let tracker = Tracker::new(&mut wayland)?;
    let focused = tracker.focused(&wayland)?;

    Ok(wayland
        .state
        .toplevels
        .iter()
        .map(|toplevel| WindowInfo {
            app: toplevel.app.clone(),
            title: toplevel.title.clone(),
            focused: focused.as_ref() == Some(&toplevel.identifier),
        })
        .collect())
}

impl Platform for Session {
    fn open(target: &Target) -> anyhow::Result<Self> {
        let mut wayland = Wayland::connect()?;
        let mut tracker = Tracker::new(&mut wayland)?;
        let target = find(target, &tracker, &wayland)?;
        let view = tracker.view(&wayland, &target)?;
        let overlay = Overlay::new(&mut wayland, view.placement)?;

        Ok(Self { overlay, tracker, target, visible: view.visible, wayland })
    }

    fn display(&self) -> Option<Box<dyn wgpu::wgt::WgpuHasDisplayHandle>> {
        Some(Box::new(SharedDisplay(self.wayland.connection.clone())))
    }

    fn surface(&self, instance: &wgpu::Instance) -> anyhow::Result<wgpu::Surface<'static>> {
        let window =
            NonNull::new(self.overlay.surface().id().as_ptr().cast()).context("the overlay surface is gone")?;
        let target = wgpu::SurfaceTargetUnsafe::RawHandle {
            raw_display_handle: Some(raw_display(&self.wayland.connection)?),
            raw_window_handle: RawWindowHandle::Wayland(WaylandWindowHandle::new(window)),
        };

        // SAFETY: both pointers come from live libwayland objects owned by the session, which outlives the surface by
        // contract.
        let surface = unsafe { instance.create_surface_unsafe(target)? };
        Ok(surface)
    }

    fn size(&self) -> (u32, u32) {
        self.overlay.size()
    }

    fn process(&self) -> Option<u32> {
        self.tracker.process(&self.target)
    }

    fn run(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        on_event: &mut dyn FnMut(Event<'_>) -> anyhow::Result<ControlFlow<()>>,
    ) -> anyhow::Result<()> {
        let mut capture = Capture::new(self.target.handle.clone(), device, queue);
        let mut last_event = Instant::now();

        if !self.visible && on_event(Event::Visible(false))?.is_break() {
            return Ok(());
        }

        loop {
            if self.visible {
                capture.request(&mut self.wayland)?;
            }

            let timeout = IDLE.saturating_sub(last_event.elapsed());
            self.wayland.wait(self.tracker.events(), timeout)?;

            if self.wayland.state.is_closed(&self.target) {
                return Ok(());
            }

            let flow = self.step(&mut capture, on_event, &mut last_event)?;
            if flow.is_break() {
                return Ok(());
            }
        }
    }
}

impl Session {
    fn step(
        &mut self,
        capture: &mut Capture,
        on_event: &mut dyn FnMut(Event<'_>) -> anyhow::Result<ControlFlow<()>>,
        last_event: &mut Instant,
    ) -> anyhow::Result<ControlFlow<()>> {
        let mut emit = |event: Event<'_>| {
            let flow = on_event(event);
            *last_event = Instant::now();
            flow
        };

        if self.tracker.refresh_due() {
            let view = self.tracker.view(&self.wayland, &self.target)?;
            if self.overlay.place(&mut self.wayland, view.placement)? {
                capture.redeliver();
            }

            if view.visible != self.visible {
                self.visible = view.visible;
                capture.pause();
                if emit(Event::Visible(view.visible))?.is_break() {
                    return Ok(ControlFlow::Break(()));
                }
            }
        }

        if let Some((width, height)) = self.overlay.update(&mut self.wayland) {
            capture.redeliver();
            if emit(Event::Resized { width, height })?.is_break() {
                return Ok(ControlFlow::Break(()));
            }
        }

        if self.visible
            && let Some(frame) = capture.take(&mut self.wayland)?
        {
            return emit(Event::Frame(&frame));
        }

        if last_event_is_old(last_event) {
            *last_event = Instant::now();
            return on_event(Event::Idle);
        }

        Ok(ControlFlow::Continue(()))
    }
}

fn last_event_is_old(last_event: &Instant) -> bool {
    last_event.elapsed() >= IDLE
}

fn find(target: &Target, tracker: &Tracker, wayland: &Wayland) -> anyhow::Result<Toplevel> {
    let toplevels = &wayland.state.toplevels;

    match target {
        Target::Focused => {
            let focused = tracker.focused(wayland)?.context("no window has the focus")?;
            let toplevel = toplevels.iter().find(|toplevel| toplevel.identifier == focused);
            toplevel.cloned().context("the focused window cannot be captured")
        }
        Target::Matching(text) => {
            let text = text.to_lowercase();
            let matches = |toplevel: &&Toplevel| {
                toplevel.app.to_lowercase().contains(&text) || toplevel.title.to_lowercase().contains(&text)
            };
            let Some(toplevel) = toplevels.iter().find(matches) else {
                bail!("no window has an application or a title that contains \"{text}\"");
            };
            Ok(toplevel.clone())
        }
    }
}

fn raw_display(connection: &Connection) -> anyhow::Result<RawDisplayHandle> {
    let display = NonNull::new(connection.backend().display_ptr().cast()).context("the Wayland display is gone")?;
    Ok(RawDisplayHandle::Wayland(WaylandDisplayHandle::new(display)))
}

#[derive(Debug)]
struct SharedDisplay(Connection);

impl HasDisplayHandle for SharedDisplay {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        let raw = raw_display(&self.0).map_err(|_| HandleError::Unavailable)?;

        // SAFETY: the connection held by `self` keeps the display alive for the lifetime of the handle.
        Ok(unsafe { DisplayHandle::borrow_raw(raw) })
    }
}
