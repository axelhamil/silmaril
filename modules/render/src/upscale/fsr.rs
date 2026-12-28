use super::{Picture, Upscale};
use crate::layout::Size;
use crate::passes::{DrawPass, Passes, shader};
use crate::recorder::Recorder;
use crate::targets::{Slot, Targets, WORKING_FORMAT};

/// FSR 1 EASU, straight to the wanted size. RCAS belongs to the last pass, which sharpens whatever the upscaler.
pub(super) struct Fsr {
    easu: DrawPass,
}

impl Fsr {
    pub fn new(device: &wgpu::Device, passes: &Passes) -> Self {
        Self { easu: passes.create_draw(device, "easu", shader!("easu"), WORKING_FORMAT, &[]) }
    }
}

impl Upscale for Fsr {
    fn record(
        &mut self,
        recorder: &mut Recorder<'_>,
        targets: &mut Targets,
        picture: &Picture,
        wanted: Size,
    ) -> Picture {
        let view = targets.get(recorder.device(), Slot::Upscaled, wanted);
        recorder.draw(&self.easu, &picture.view, &picture.view, &view, &[]);
        Picture { view, size: wanted }
    }
}
