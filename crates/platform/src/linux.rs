mod compositors;
mod copies;
mod desktop;
mod dmabuf;
mod duplicates;
mod mutter;
mod pipewire;
mod portal;
mod ports;
mod recording;
mod shared_buffers;
mod tracker;
mod wayland;
mod x11;

use std::ops::ControlFlow;
use std::time::{Duration, Instant};

use self::desktop::Desktop;
use self::ports::{Capture, Display, Found, Screen, Source};
pub use self::shared_buffers::Browser;
use self::tracker::Tracker;
use crate::{Event, Mechanism, Platform, Target, WindowInfo};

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
        self.screen.show(self.visible)?;

        if !self.visible {
            capture.pause();
            if on_event(Event::Visible(false))?.is_break() {
                return Ok(());
            }
        }

        loop {
            if self.visible {
                capture.request()?;
            }

            let timeout = IDLE.saturating_sub(last_event.elapsed());
            let others: Vec<_> = self.tracker.events().into_iter().chain(capture.events()).collect();
            self.display.wait(&others, timeout)?;

            if self.source.is_closed() || self.screen.is_closed() {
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
                self.screen.show(view.visible)?;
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
            self.screen.fit((frame.width(), frame.height()));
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
