//! Enlarging the picture to the size of the output, one module per upscaler.
//!
//! To add one: a variant in `silmaril_settings::Upscaler`, a module implementing [`Upscale`], and its line in [`create`].

mod anime4k;
mod bilinear;
mod fsr;
mod rtx_video;

use silmaril_settings::{Settings, Upscaler};
use silmaril_vsr::Package;

use crate::layout::Size;
use crate::passes::Passes;
use crate::recorder::Recorder;
use crate::targets::Targets;

#[derive(Clone)]
pub(crate) struct Picture {
    pub view: wgpu::TextureView,
    pub size: Size,
}

/// Where the upscaler the settings ask for stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpscalerState {
    Running,
    /// FSR 1 stands in meanwhile.
    Loading,
    /// It cannot run, and why. FSR 1 stands in.
    Unavailable(String),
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

    /// Whether it also has something to do for a picture that is already at the wanted size.
    fn cleans_at_same_size(&self) -> bool {
        false
    }

    /// Whether dropping it now would wait for a load.
    fn is_busy(&self) -> bool {
        false
    }

    /// As of the last recorded frame.
    fn state(&self) -> UpscalerState {
        UpscalerState::Running
    }
}

pub(crate) fn create(
    settings: &Settings,
    rtx_video: Option<&Package>,
    device: &wgpu::Device,
    passes: &Passes,
) -> Box<dyn Upscale> {
    match settings.upscaler {
        Upscaler::Fsr => Box::new(fsr::Fsr::new(device, passes)),
        Upscaler::Anime4k => Box::new(anime4k::Anime4k::new(device, passes)),
        Upscaler::Bilinear => Box::new(bilinear::Bilinear),
        Upscaler::RtxVideo => Box::new(rtx_video::RtxVideo::new(device, passes, rtx_video, settings.rtx_video_quality)),
    }
}
