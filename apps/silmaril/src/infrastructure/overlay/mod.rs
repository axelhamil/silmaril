//! The overlay itself, in this process: capture, enhance, show.

mod frame_loop;
mod height_finder;
mod held_frame;
mod screen;
#[cfg(test)]
mod setting_proofs;
mod snapshot;

use std::{any::Any, sync::Arc};

use anyhow::Context;
use silmaril_neural::ModelFolder;
use silmaril_platform::{Platform, Session, Target};
use silmaril_render::Gpu;
use silmaril_settings::Settings;
use silmaril_vsr::PackageFolder;

use self::{
    frame_loop::{FrameLoop, Installed, Window},
    screen::Screen,
};
use crate::{
    application::{
        error::{AppError, AppResult},
        ports::overlay_launcher::OverlayLauncher,
        services::live_session::LiveSession,
    },
    domain::session::SessionStatus,
};

/// Opens the way in for those who drive the overlay. What it returns closes it when dropped.
pub type Serve = Box<dyn Fn(Arc<LiveSession>) -> anyhow::Result<Box<dyn Any>> + Send + Sync>;

/// Runs the overlay on the calling thread, which must be the main one on macOS, until it is stopped or its window
/// closes.
pub struct InProcessOverlay {
    models: Arc<ModelFolder>,
    rtx_video: Arc<PackageFolder>,
    serve: Serve,
}

impl InProcessOverlay {
    pub fn new(models: Arc<ModelFolder>, rtx_video: Arc<PackageFolder>, serve: Serve) -> Self {
        Self { models, rtx_video, serve }
    }

    fn run(&self, target: &Target, settings: Settings) -> anyhow::Result<()> {
        #[cfg(target_os = "linux")]
        raise_open_files_limit();

        let (live, commands) = LiveSession::new(wanted(target));
        let live = Arc::new(live);
        let _way_in = (self.serve)(live.clone())?;

        let mut session = Session::open(target)?;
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
    fn launch(&self, target: &Target, settings: Settings) -> AppResult<()> {
        self.run(target, settings).map_err(AppError::Session)
    }
}

/// NVIDIA's libraries keep a few files open for each load of RTX Video, and crash the process at the usual limit of 1024.
#[cfg(target_os = "linux")]
fn raise_open_files_limit() {
    use rustix::process::{Resource, Rlimit, getrlimit, setrlimit};

    let limit = getrlimit(Resource::Nofile);
    let raised = Rlimit { current: limit.maximum, ..limit };

    if let Err(error) = setrlimit(Resource::Nofile, raised) {
        log::warn!("cannot raise the limit of open files: {error}");
    }
}

/// Only until the window is found, which can take the user a while when the desktop asks which one to share.
fn wanted(target: &Target) -> SessionStatus {
    let window = match target {
        Target::Matching(text) => text.clone(),
        Target::Focused => "the focused window".to_owned(),
    };

    SessionStatus { window, ..SessionStatus::default() }
}
