use silmaril_render::Gpu;

use crate::application::{
    error::{AppError, AppResult},
    ports::gpu_probe::{GpuProbe, GpuReport},
};

/// Those of this machine.
pub struct GraphicsCards;

impl GpuProbe for GraphicsCards {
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

        let card = gpu.adapter.get_info();

        Ok(GpuReport {
            name: card.name,
            driver: format!("{} {}", card.driver, card.driver_info).trim().to_owned(),
            neural_unavailable,
            has_optical_flow: gpu.has_optical_flow,
        })
    }
}
