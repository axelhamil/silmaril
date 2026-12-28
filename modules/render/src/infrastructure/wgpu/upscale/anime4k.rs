use super::fsr::Fsr;
use super::{Picture, Upscale};
use crate::domain::layout::Size;
use crate::infrastructure::wgpu::anime4k::{Loader, UPSCALE};
use crate::infrastructure::wgpu::engine::EngineState;
use crate::infrastructure::wgpu::passes::Passes;
use crate::infrastructure::wgpu::recorder::Recorder;
use crate::infrastructure::wgpu::targets::Targets;

/// Under that enlargement, the authors of the network do not run it: most of what it draws would be averaged away.
const LEAST_ENLARGEMENT: f32 = 1.2;

/// Anime4K, which doubles the size, with FSR 1 in its place while it loads, and whenever it cannot run or is not worth it.
pub(super) struct Anime4k {
    network: Loader,
    largest: u32,
    skipped: Option<String>,
    stand_in: Fsr,
}

impl Anime4k {
    pub fn new(device: &wgpu::Device, passes: &Passes) -> Self {
        Self {
            network: Loader::new(device, &UPSCALE),
            largest: device.limits().max_texture_dimension_2d,
            skipped: None,
            stand_in: Fsr::new(device, passes),
        }
    }
}

impl Upscale for Anime4k {
    fn record(
        &mut self,
        recorder: &mut Recorder<'_>,
        targets: &mut Targets,
        picture: &Picture,
        wanted: Size,
    ) -> Picture {
        self.skipped = reason_to_skip(picture.size, wanted, self.largest);

        match self.network.network() {
            Some(network) if self.skipped.is_none() => network.record(recorder, picture),
            _ => self.stand_in.record(recorder, targets, picture, wanted),
        }
    }

    fn is_busy(&self) -> bool {
        self.network.is_busy()
    }

    fn state(&self) -> EngineState {
        let skipped = self.skipped.clone().map(EngineState::Unavailable);
        skipped.unwrap_or_else(|| self.network.state())
    }
}

fn reason_to_skip(from: Size, to: Size, largest: u32) -> Option<String> {
    let enlargement = (to.0 as f32 / from.0 as f32).min(to.1 as f32 / from.1 as f32);
    if enlargement <= LEAST_ENLARGEMENT {
        return Some("the video is already almost as large as its output".to_owned());
    }

    let is_too_large = from.0.max(from.1) * UPSCALE.scale > largest;
    is_too_large.then(|| "the video is too large for this graphics card to double".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_runs_only_for_a_real_enlargement_the_gpu_can_hold() {
        let runs = |from, to, largest| reason_to_skip(from, to, largest).is_none();

        assert!(runs((1920, 1080), (3840, 2160), 8192));
        assert!(runs((1920, 1080), (2560, 1440), 8192));
        assert!(!runs((1920, 1080), (2304, 1296), 8192));
        assert!(!runs((5120, 2880), (7680, 4320), 8192));
    }
}
