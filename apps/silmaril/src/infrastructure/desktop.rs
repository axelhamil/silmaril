use silmaril_platform::Target;
use silmaril_render::Gpu;

use crate::{
    application::{
        error::{AppError, AppResult},
        ports::{
            gpu_probe::{GpuProbe, GpuReport},
            window_catalog::{DesktopReport, WindowCatalog},
        },
    },
    domain::{session::WindowChoice, window::Window},
};

/// The windows and the GPU of this machine.
pub struct Desktop;

impl WindowCatalog for Desktop {
    fn windows(&self) -> AppResult<Vec<Window>> {
        let windows = silmaril_platform::windows().map_err(AppError::Windows)?;

        Ok(windows
            .into_iter()
            .map(|window| Window { id: window.id, app: window.app, title: window.title, focused: window.focused })
            .collect())
    }

    fn check(&self, window: &WindowChoice) -> AppResult<()> {
        silmaril_platform::check(&to_target(window)).map_err(AppError::Session)
    }

    fn desktop(&self) -> AppResult<DesktopReport> {
        let mechanism = silmaril_platform::mechanism().map_err(AppError::Windows)?;

        Ok(DesktopReport { name: mechanism.name.to_owned(), limit: mechanism.limit })
    }
}

pub fn to_target(window: &WindowChoice) -> Target {
    match window {
        WindowChoice::Focused => Target::Focused,
        WindowChoice::Matching(text) => Target::Matching(text.clone()),
    }
}

impl GpuProbe for Desktop {
    fn cards(&self) -> Vec<String> {
        silmaril_render::graphics_cards()
    }

    fn probe(&self, card: &str) -> AppResult<GpuReport> {
        let gpu = Gpu::open(None, card).map_err(AppError::Gpu)?;
        let neural_unavailable = if silmaril_neural::SUPPORTED {
            gpu.neural_unavailable
        } else {
            Some("this system has no DLSS 5 engine".to_owned())
        };

        Ok(GpuReport { name: gpu.adapter.get_info().name, neural_unavailable, has_optical_flow: gpu.has_optical_flow })
    }
}
