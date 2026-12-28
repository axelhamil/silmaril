//! The overlay itself, in this process: capture, enhance, show.

mod fps_meter;
mod frame_loop;
mod frame_pacer;
mod height_finder;
mod held_frame;
#[cfg(target_os = "linux")]
mod open_files;
mod screen;
#[cfg(test)]
mod setting_proofs;
mod snapshot;

use std::{any::Any, sync::Arc};

use anyhow::Context;
use silmaril_platform::{Platform, Session};
use silmaril_render::Gpu;
use silmaril_settings::Settings;

use self::{
    frame_loop::{FrameLoop, Installed, Window},
    screen::Screen,
};
use super::{desktop::to_target, model_folder::ModelFolder, rtx_video_folder::RtxVideoFolder};
use crate::{
    application::{
        error::{AppError, AppResult},
        live_session::LiveSession,
        ports::overlay_launcher::OverlayLauncher,
    },
    domain::session::{SessionStatus, WindowChoice},
};

/// Opens the way in for those who drive the overlay. What it returns closes it when dropped.
pub type Serve = Box<dyn Fn(Arc<LiveSession>) -> anyhow::Result<Box<dyn Any>> + Send + Sync>;

/// Runs the overlay on the calling thread, which must be the main one on macOS, until it is stopped or its window
/// closes.
pub struct InProcessOverlay {
    models: ModelFolder,
    rtx_video: RtxVideoFolder,
    serve: Serve,
}

impl InProcessOverlay {
    pub fn new(models: ModelFolder, rtx_video: RtxVideoFolder, serve: Serve) -> Self {
        Self { models, rtx_video, serve }
    }

    fn run(&self, window: &WindowChoice, settings: Settings) -> anyhow::Result<()> {
        #[cfg(target_os = "linux")]
        open_files::raise_limit();

        let (live, commands) = LiveSession::new(wanted(window));
        let live = Arc::new(live);
        let _way_in = (self.serve)(live.clone())?;

        let mut session = Session::open(&to_target(window))?;
        let name = session.title().to_owned();
        live.publish(SessionStatus { window: name.clone(), ..SessionStatus::default() });

        let gpu = Gpu::open(session.display(), &settings.graphics_card).context("cannot open the GPU")?;
        let screen = Screen::new(&gpu, session.surface(&gpu.instance)?, session.size())?;
        let installed = Installed { models: &self.models, rtx_video: &self.rtx_video };
        let window = Window { name, process: session.process() };
        let mut frames = FrameLoop::new(&gpu, screen, installed, settings, &live, commands, window)?;

        session.run(&gpu.device, &gpu.queue, &mut |event| frames.on_event(event))
    }
}

impl OverlayLauncher for InProcessOverlay {
    fn launch(&self, window: &WindowChoice, settings: Settings) -> AppResult<()> {
        self.run(window, settings).map_err(AppError::Session)
    }
}

/// Only until the window is found, which can take the user a while when the desktop asks which one to share.
fn wanted(window: &WindowChoice) -> SessionStatus {
    let window = match window {
        WindowChoice::Matching(text) => text.clone(),
        WindowChoice::Focused => "the focused window".to_owned(),
    };

    SessionStatus { window, ..SessionStatus::default() }
}
