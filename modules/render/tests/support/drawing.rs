//! Settings and renders the tests share.

use std::time::{Duration, Instant};

use silmaril_render::{EngineState, Gpu, Renderer};
use silmaril_settings::{Block, Detail, Neural, Order, Settings, SourceHeight};

use super::transfer::{FORMAT, Picture, create_target, download, upload};

/// Every pass off.
pub fn neutral() -> Settings {
    Settings {
        source_height: SourceHeight::Capture,
        neural: Neural { enabled: false, ..Default::default() },
        detail: Detail { sharpness: 0.0, restore: false, ..Default::default() },
        ..Default::default()
    }
}

pub fn order(blocks: &[Block]) -> Order {
    Order::repaired(blocks.iter().copied())
}

pub fn render(gpu: &Gpu, settings: Settings, frame: &Picture, size: (u32, u32)) -> anyhow::Result<Picture> {
    let mut renderer = Renderer::new(gpu, Vec::new(), settings, FORMAT)?;
    let target = create_target(gpu, size.0, size.1);
    renderer.render(gpu, &upload(gpu, frame), &target)?;
    download(gpu, &target)
}

/// Renders for as long as a change takes to settle and build, and returns the slowest frame.
pub fn run_until_ready(
    renderer: &mut Renderer,
    gpu: &Gpu,
    frame: &wgpu::Texture,
    target: &wgpu::Texture,
) -> anyhow::Result<Duration> {
    let started = Instant::now();
    let mut slowest = Duration::ZERO;
    while started.elapsed() < Duration::from_millis(500) || renderer.neural_state() == Some(EngineState::Loading) {
        let frame_started = Instant::now();
        renderer.render(gpu, frame, target)?;
        gpu.device.poll(wgpu::PollType::wait_indefinitely())?;
        slowest = slowest.max(frame_started.elapsed());
    }
    assert_eq!(renderer.neural_state(), Some(EngineState::Running));
    Ok(slowest)
}
