mod compositors;
mod dmabuf;
mod duplicates;
mod ports;
mod shared_buffers;
mod tracker;
mod wayland;

use std::cell::RefCell;
use std::ops::ControlFlow;
use std::rc::Rc;
use std::time::{Duration, Instant};

use anyhow::{Context, bail};

use self::ports::{Capture, Compositor, Display, Found, Screen, Source};
pub use self::shared_buffers::Browser;
use self::tracker::Tracker;
use self::wayland::{LayerOverlay, Link, ToplevelSource, Wayland};
use crate::{Event, Platform, Target, WindowInfo};

const IDLE: Duration = Duration::from_millis(50);

/// Field order matters: the screen goes before the connection it lives on.
pub struct Session {
    screen: Box<dyn Screen>,
    tracker: Tracker,
    source: Box<dyn Source>,
    visible: bool,
    display: Box<dyn Display>,
}

pub fn windows() -> anyhow::Result<Vec<WindowInfo>> {
    let wayland = connect()?;
    let compositor = compositors::connect(&wayland)?;
    let focused = compositor.focused()?;

    let describe =
        |window: Found| WindowInfo { focused: focused.as_ref() == Some(&window), app: window.app, title: window.title };
    Ok(compositor.windows()?.into_iter().map(describe).collect())
}

fn connect() -> anyhow::Result<Link> {
    Ok(Rc::new(RefCell::new(Wayland::connect()?)))
}

impl Platform for Session {
    fn open(target: &Target) -> anyhow::Result<Self> {
        let wayland = connect()?;
        let compositor = compositors::connect(&wayland)?;
        let target = find(target, compositor.as_ref())?;
        let source = ToplevelSource::new(&wayland, &target)?;

        let mut tracker = Tracker::new(compositor, target);
        let view = tracker.view()?;
        let screen = LayerOverlay::new(&wayland, view.placement)?;

        Ok(Self {
            screen: Box::new(screen),
            tracker,
            source: Box::new(source),
            visible: view.visible,
            display: Box::new(wayland),
        })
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

    fn process(&self) -> Option<u32> {
        self.tracker.process()
    }

    fn run(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        on_event: &mut dyn FnMut(Event<'_>) -> anyhow::Result<ControlFlow<()>>,
    ) -> anyhow::Result<()> {
        let mut capture = self.source.start(device, queue)?;
        let mut last_event = Instant::now();

        if !self.visible && on_event(Event::Visible(false))?.is_break() {
            return Ok(());
        }

        loop {
            if self.visible {
                capture.request()?;
            }

            let timeout = IDLE.saturating_sub(last_event.elapsed());
            self.display.wait(self.tracker.events().as_slice(), timeout)?;

            if self.source.is_closed() {
                return Ok(());
            }

            let flow = self.step(capture.as_mut(), on_event, &mut last_event)?;
            if flow.is_break() {
                return Ok(());
            }
        }
    }
}

impl Session {
    fn step(
        &mut self,
        capture: &mut dyn Capture,
        on_event: &mut dyn FnMut(Event<'_>) -> anyhow::Result<ControlFlow<()>>,
        last_event: &mut Instant,
    ) -> anyhow::Result<ControlFlow<()>> {
        let mut emit = |event: Event<'_>| {
            let flow = on_event(event);
            *last_event = Instant::now();
            flow
        };

        if self.tracker.refresh_due() {
            let view = self.tracker.view()?;
            if self.screen.place(view.placement)? {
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

        if let Some((width, height)) = self.screen.update() {
            capture.redeliver();
            if emit(Event::Resized { width, height })?.is_break() {
                return Ok(ControlFlow::Break(()));
            }
        }

        if self.visible
            && let Some(frame) = capture.take()?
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

fn find(target: &Target, compositor: &dyn Compositor) -> anyhow::Result<Found> {
    match target {
        Target::Focused => compositor.focused()?.context("no window that can be captured has the focus"),
        Target::Matching(text) => {
            let text = text.to_lowercase();
            let matches = |window: &Found| {
                window.app.to_lowercase().contains(&text) || window.title.to_lowercase().contains(&text)
            };
            let Some(window) = compositor.windows()?.into_iter().find(matches) else {
                bail!("no window has an application or a title that contains \"{text}\"");
            };
            Ok(window)
        }
    }
}
