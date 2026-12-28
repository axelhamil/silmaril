use super::{Picture, Upscale};
use crate::domain::layout::Size;
use crate::infrastructure::wgpu::recorder::Recorder;
use crate::infrastructure::wgpu::targets::Targets;

/// The resampling the renderer ends with is already bilinear.
pub(super) struct Bilinear;

impl Upscale for Bilinear {
    fn record(&mut self, _: &mut Recorder<'_>, _: &mut Targets, picture: &Picture, _: Size) -> Picture {
        picture.clone()
    }
}
