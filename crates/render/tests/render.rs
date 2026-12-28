//! What must hold whatever the look of the filters. Skipped on a machine without a GPU.

mod support;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use silmaril_neural::model::{self, Network};
use silmaril_render::{Gpu, NeuralState, Renderer, UpscalerState};
use silmaril_settings::{Color, Compare, Detail, Neural, Settings, Upscaler};

use support::{FORMAT, Picture, create_target, download, upload};

const BLACK: [u8; 4] = [0, 0, 0, 255];

fn open_gpu() -> Option<Gpu> {
    Gpu::new(None).inspect_err(|error| eprintln!("skipped, no GPU: {error:#}")).ok()
}

/// Every pixel differs from its neighbours, so a shift of one pixel shows.
fn pattern(width: u32, height: u32) -> Picture {
    let pixel = |x: u32, y: u32| [(x * 7 % 256) as u8, (y * 11 % 256) as u8, ((x * 3 + y * 5) % 256) as u8, 255];
    let pixels = (0..height).flat_map(|y| (0..width).map(move |x| pixel(x, y))).collect();
    Picture { width, height, pixels }
}

fn flat(width: u32, height: u32, color: [u8; 4]) -> Picture {
    Picture { width, height, pixels: vec![color; (width * height) as usize] }
}

/// Every pass off.
fn neutral() -> Settings {
    Settings {
        source_height: None,
        neural: Neural { enabled: false, ..Default::default() },
        detail: Detail { sharpness: 0.0, ..Default::default() },
        ..Default::default()
    }
}

fn gray() -> Color {
    Color { saturation: -1.0, ..Default::default() }
}

fn render(gpu: &Gpu, settings: Settings, frame: &Picture, size: (u32, u32)) -> anyhow::Result<Picture> {
    let mut renderer = Renderer::new(gpu, Vec::new(), settings, FORMAT)?;
    let target = create_target(gpu, size.0, size.1);
    renderer.render(gpu, &upload(gpu, frame), &target)?;
    download(gpu, &target)
}

fn is_gray(pixel: &[u8; 4]) -> bool {
    pixel[0].abs_diff(pixel[1]) <= 1 && pixel[1].abs_diff(pixel[2]) <= 1
}

#[test]
fn neutral_settings_change_no_pixel() -> anyhow::Result<()> {
    let Some(gpu) = open_gpu() else { return Ok(()) };
    let frame = pattern(160, 90);

    assert!(render(&gpu, neutral(), &frame, (160, 90))? == frame);
    Ok(())
}

#[test]
fn turned_off_everything_else_is_ignored() -> anyhow::Result<()> {
    let Some(gpu) = open_gpu() else { return Ok(()) };
    let frame = pattern(160, 90);
    let settings = Settings {
        enabled: false,
        source_height: Some(144),
        detail: Detail { sharpness: 1.0, denoise: 1.0, edge_smoothing: 1.0, deband: 1.0, grain: 1.0 },
        color: gray(),
        compare: Compare { enabled: true, position: 0.5 },
        ..Default::default()
    };

    assert!(render(&gpu, settings, &frame, (160, 90))? == frame);
    Ok(())
}

#[test]
fn bars_are_black_and_the_picture_between_them_untouched() -> anyhow::Result<()> {
    let Some(gpu) = open_gpu() else { return Ok(()) };
    let frame = pattern(160, 90);

    let output = render(&gpu, neutral(), &frame, (160, 130))?;

    let (above, rest) = output.pixels.split_at(160 * 20);
    let (picture, below) = rest.split_at(160 * 90);
    assert!(above.iter().chain(below).all(|&pixel| pixel == BLACK));
    assert!(picture == frame.pixels);
    Ok(())
}

#[test]
fn the_split_shows_the_original_on_its_left_only() -> anyhow::Result<()> {
    let Some(gpu) = open_gpu() else { return Ok(()) };
    let frame = pattern(200, 100);
    let settings = Settings { color: gray(), compare: Compare { enabled: true, position: 0.25 }, ..neutral() };

    let output = render(&gpu, settings, &frame, (200, 100))?;

    for (row, original) in output.pixels.chunks(200).zip(frame.pixels.chunks(200)) {
        assert_eq!(row[..48], original[..48]);
        assert!(row[52..].iter().all(is_gray));
    }
    Ok(())
}

#[test]
fn no_filter_shifts_the_level_of_a_flat_picture() -> anyhow::Result<()> {
    let Some(gpu) = open_gpu() else { return Ok(()) };
    let color = [90, 140, 200, 255];
    let settings = Settings {
        source_height: Some(144),
        detail: Detail { sharpness: 1.0, denoise: 1.0, edge_smoothing: 1.0, ..Default::default() },
        ..neutral()
    };

    let output = render(&gpu, settings, &flat(320, 180, color), (640, 360))?;

    let is_same = |pixel: &[u8; 4]| pixel.iter().zip(color).all(|(&level, expected)| level.abs_diff(expected) <= 1);
    assert!(output.pixels.iter().all(is_same));
    Ok(())
}

#[test]
fn a_frame_beyond_the_limit_shows_the_previous_one() -> anyhow::Result<()> {
    let Some(gpu) = open_gpu() else { return Ok(()) };
    let settings = Settings { frame_limit: Some(10), ..neutral() };
    let mut renderer = Renderer::new(&gpu, Vec::new(), settings, FORMAT)?;
    let target = create_target(&gpu, 64, 64);
    let (first, second) = (flat(64, 64, [200, 0, 0, 255]), flat(64, 64, [0, 200, 0, 255]));

    renderer.render(&gpu, &upload(&gpu, &first), &target)?;
    renderer.render(&gpu, &upload(&gpu, &second), &target)?;
    assert!(download(&gpu, &target)? == first);

    std::thread::sleep(Duration::from_millis(110));
    renderer.render(&gpu, &upload(&gpu, &second), &target)?;
    assert!(download(&gpu, &target)? == second);
    Ok(())
}

#[test]
fn without_its_network_the_picture_is_still_rendered() -> anyhow::Result<()> {
    let Some(gpu) = open_gpu() else { return Ok(()) };
    let frame = pattern(160, 90);
    let settings = Settings { neural: Neural::default(), ..neutral() };
    let mut renderer = Renderer::new(&gpu, Vec::new(), settings, FORMAT)?;
    let target = create_target(&gpu, 160, 90);

    renderer.render(&gpu, &upload(&gpu, &frame), &target)?;

    assert!(matches!(renderer.neural_state(), NeuralState::Unavailable(_)));
    assert!(download(&gpu, &target)? == frame);
    Ok(())
}

/// Needs the imported networks: `SILMARIL_MODELS` is the directory holding them.
#[test]
fn changing_network_does_not_freeze_the_picture() -> anyhow::Result<()> {
    let Some(root) = std::env::var_os("SILMARIL_MODELS").map(PathBuf::from) else { return Ok(()) };
    let Some(gpu) = open_gpu() else { return Ok(()) };
    let models = [Network::Small, Network::Full].into_iter().filter_map(|network| model::find(&root, network));
    let mut renderer = Renderer::new(&gpu, models.collect(), Settings::default(), FORMAT)?;
    let frame = upload(&gpu, &pattern(1920, 1080));
    let target = create_target(&gpu, 1920, 1080);
    run_until_ready(&mut renderer, &gpu, &frame, &target)?;

    let neural = Neural { network: Network::Full, ..Default::default() };
    renderer.set_settings(Settings { neural, ..Default::default() });
    let slowest = run_until_ready(&mut renderer, &gpu, &frame, &target)?;

    eprintln!("slowest frame while changing network: {slowest:?}");
    assert!(slowest < Duration::from_millis(100));
    Ok(())
}

/// Renders for as long as a change takes to settle and build, and returns the slowest frame.
fn run_until_ready(
    renderer: &mut Renderer,
    gpu: &Gpu,
    frame: &wgpu::Texture,
    target: &wgpu::Texture,
) -> anyhow::Result<Duration> {
    let started = Instant::now();
    let mut slowest = Duration::ZERO;
    while started.elapsed() < Duration::from_millis(500) || renderer.neural_state() == NeuralState::Building {
        let frame_started = Instant::now();
        renderer.render(gpu, frame, target)?;
        gpu.device.poll(wgpu::PollType::wait_indefinitely())?;
        slowest = slowest.max(frame_started.elapsed());
    }
    assert_eq!(renderer.neural_state(), NeuralState::Running);
    Ok(slowest)
}

#[test]
fn without_its_package_rtx_video_leaves_the_picture_to_fsr_and_says_so() -> anyhow::Result<()> {
    let Some(gpu) = open_gpu() else { return Ok(()) };
    let frame = pattern(160, 90);
    let settings = Settings { upscaler: Upscaler::RtxVideo, ..neutral() };

    for size in [(320, 180), (160, 90)] {
        let mut renderer = Renderer::new(&gpu, Vec::new(), settings.clone(), FORMAT)?;
        let target = create_target(&gpu, size.0, size.1);
        renderer.render(&gpu, &upload(&gpu, &frame), &target)?;

        assert!(matches!(renderer.upscaler_state(), UpscalerState::Unavailable(_)));
        assert!(download(&gpu, &target)? == render(&gpu, neutral(), &frame, size)?);
    }
    Ok(())
}
