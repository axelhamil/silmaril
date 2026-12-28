//! Enlarging the picture to the size of the output, one module per upscaler.
//!
//! To add one: a variant in `silmaril_settings::Upscaler`, a module implementing [`Upscale`], and its line in [`create`].

mod bilinear;
mod fsr;

use silmaril_settings::Upscaler;

use crate::layout::Size;
use crate::passes::Passes;
use crate::recorder::Recorder;
use crate::targets::Targets;

#[derive(Clone)]
pub(crate) struct Picture {
    pub view: wgpu::TextureView,
    pub size: Size,
}

/// Owns whatever its method needs: pipelines, weights, intermediate textures.
pub(crate) trait Upscale {
    /// Records the passes enlarging `picture` towards `wanted`, and is not called when there is nothing to enlarge.
    ///
    /// The result may have another size, as the output of a network with a fixed factor does: the renderer resamples it.
    fn record(
        &mut self,
        recorder: &mut Recorder<'_>,
        targets: &mut Targets,
        picture: &Picture,
        wanted: Size,
    ) -> Picture;
}

pub(crate) fn create(upscaler: Upscaler, device: &wgpu::Device, passes: &Passes) -> Box<dyn Upscale> {
    match upscaler {
        Upscaler::Fsr => Box::new(fsr::Fsr::new(device, passes)),
        Upscaler::Bilinear => Box::new(bilinear::Bilinear),
    }
}
