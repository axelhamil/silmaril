mod compositors;
mod contracts;
mod copies;
mod desktop;
mod dmabuf;
mod duplicates;
mod mutter;
mod pipewire;
mod portal;
mod recording;
mod shared_buffers;
mod tracker;
mod wayland;
mod x11;

use std::{
    ops::ControlFlow,
    time::{Duration, Instant},
};

pub use self::shared_buffers::Browser;
use self::{
    contracts::{Capture, Display, Screen, Source},
    desktop::Desktop,
    tracker::Tracker,
};
use crate::{Mechanism, Platform, SessionEvent, Target, WindowInfo, domain::view::Found};

const IDLE_AFTER: Duration = Duration::from_millis(50);

type Flow = anyhow::Result<ControlFlow<()>>;
type OnEvent<'a> = &'a mut dyn FnMut(SessionEvent<'_>) -> Flow;

pub struct Session {
    screen: Box<dyn Screen>,
    tracker: Tracker,
    source: Box<dyn Source>,
    visible: bool,
    display: Box<dyn Display>,
}

pub fn windows() -> anyhow::Result<Vec<WindowInfo>> {
    let compositor = Desktop::reach()?.compositor;
    let focused = compositor.focused()?;

    let describe = |window: Found| WindowInfo {
        focused: focused.as_ref() == Some(&window),
        id: window.id,
        app: window.app,
        title: window.title,
    };
    Ok(compositor.windows()?.into_iter().map(describe).collect())
}

pub fn check(target: &Target) -> anyhow::Result<()> {
    Desktop::reach()?.find(target).map(|_| ())
}

pub fn mechanism() -> anyhow::Result<Mechanism> {
    Ok(Desktop::reach()?.mechanism())
}

impl Platform for Session {
    fn open(target: &Target) -> anyhow::Result<Self> {
        let desktop = Desktop::reach()?;
        if let Some(limit) = desktop.mechanism().limit {
            log::warn!("{limit}");
        }

        let target = desktop.find(target)?;
        let source = desktop.compositor.source(&target)?;
        let view = desktop.compositor.view(&target)?;
        let screen = desktop.screen(view.placement)?;
        let tracker = Tracker::new(desktop.compositor, target);

        Ok(Self { screen, tracker, source, visible: view.visible, display: desktop.display })
    }

    fn display(&self) -> Option<Box<dyn wgpu::wgt::WgpuHasDisplayHandle>> {
        Some(self.display.handle())
    }

    fn surface(&self, instance: &wgpu::Instance) -> anyhow::Result<wgpu::Surface<'static>> {
        self.screen.surface(instance)
    }

    fn size(&self) -> (u32, u32) {
        self.screen.size()
    }

    fn title(&self) -> &str {
        self.tracker.title()
    }

    fn process(&self) -> Option<u32> {
        self.tracker.process()
    }

    fn run(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        on_event: &mut dyn FnMut(SessionEvent<'_>) -> anyhow::Result<ControlFlow<()>>,
    ) -> anyhow::Result<()> {
        let capture = self.source.start(device, queue)?;
        let mut running = Running { session: self, capture, on_event, notified: Instant::now() };

        let mut flow = running.start()?;
        while flow.is_continue() {
            flow = running.turn()?;
        }
        Ok(())
    }
}

/// State of one call to [`Platform::run`].
struct Running<'a> {
    session: &'a mut Session,
    capture: Box<dyn Capture>,
    on_event: OnEvent<'a>,
    notified: Instant,
}

impl Running<'_> {
    fn start(&mut self) -> Flow {
        self.session.screen.show(self.session.visible)?;
        if self.session.visible {
            return Ok(ControlFlow::Continue(()));
        }

        self.capture.pause();
        self.notify(SessionEvent::Visible(false))
    }

    fn turn(&mut self) -> Flow {
        if self.session.visible {
            self.capture.request()?;
        }
        self.wait()?;

        if self.session.source.is_closed() || self.session.screen.is_closed() {
            return Ok(ControlFlow::Break(()));
        }
        if self.session.tracker.refresh_due() && self.track()?.is_break() {
            return Ok(ControlFlow::Break(()));
        }
        if self.update_size()?.is_break() {
            return Ok(ControlFlow::Break(()));
        }
        self.show_frame()
    }

    /// Until something happens on the desktop, or it is time for [`SessionEvent::Idle`].
    fn wait(&self) -> anyhow::Result<()> {
        let events = [self.session.tracker.events(), self.capture.events()];
        let others: Vec<_> = events.into_iter().flatten().collect();

        self.session.display.wait(&others, IDLE_AFTER.saturating_sub(self.notified.elapsed()))
    }

    /// Brings the overlay back on the target, and tells when it got covered or came back.
    fn track(&mut self) -> Flow {
        let view = self.session.tracker.view()?;
        if self.session.screen.place(view.placement)? {
            self.capture.redeliver();
        }
        if view.visible == self.session.visible {
            return Ok(ControlFlow::Continue(()));
        }

        self.session.visible = view.visible;
        self.session.screen.show(view.visible)?;
        self.capture.pause();
        self.notify(SessionEvent::Visible(view.visible))
    }

    fn update_size(&mut self) -> Flow {
        let Some((width, height)) = self.session.screen.update() else { return Ok(ControlFlow::Continue(())) };

        self.capture.redeliver();
        self.notify(SessionEvent::Resized { width, height })
    }

    fn show_frame(&mut self) -> Flow {
        let frame = if self.session.visible { self.capture.take()? } else { None };
        if let Some(frame) = frame {
            self.session.screen.fit((frame.width(), frame.height()));
            return self.notify(SessionEvent::Frame(&frame));
        }
        if self.notified.elapsed() < IDLE_AFTER {
            return Ok(ControlFlow::Continue(()));
        }

        self.notified = Instant::now();
        (self.on_event)(SessionEvent::Idle)
    }

    fn notify(&mut self, event: SessionEvent<'_>) -> Flow {
        let flow = (self.on_event)(event);
        self.notified = Instant::now();
        flow
    }
}
