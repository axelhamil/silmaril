//! What must hold whatever the look of the filters. Skipped on a machine without a GPU.

mod support;

use std::ops::Deref;
use std::path::PathBuf;
use std::sync::{PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};
use std::time::{Duration, Instant};

use silmaril_neural::model::{self, Model, Network};
use silmaril_render::{Download, EngineState, Gpu, Renderer, graphics_cards};
use silmaril_settings::{
    Block, Change, Color, Compare, Curve, Curves, Detail, Lut, LutInput, Mixer, MotionSearch, Neural, Order,
    OutputSize, Primaries, Repeat, Settings, SourceHeight, SourceRange, StabilityMethod, Style, Upscaler,
};

use support::{FORMAT, Picture, create_target, download, upload};

const BLACK: [u8; 4] = [0, 0, 0, 255];

/// The driver of NVIDIA blocks for ever when one device builds a network while another one of the same process opens or
/// builds a pipeline. The tests with a network run alone.
static NETWORK: RwLock<()> = RwLock::new(());

/// The GPU of a test without a network. The fields drop in this order.
struct SharedGpu {
    gpu: Gpu,
    _turn: RwLockReadGuard<'static, ()>,
}

impl Deref for SharedGpu {
    type Target = Gpu;

    fn deref(&self) -> &Gpu {
        &self.gpu
    }
}

fn open_gpu() -> Option<SharedGpu> {
    let turn = NETWORK.read().unwrap_or_else(PoisonError::into_inner);

    Some(SharedGpu { gpu: new_gpu()?, _turn: turn })
}

fn new_gpu() -> Option<Gpu> {
    Gpu::new().inspect_err(|error| eprintln!("skipped, no GPU: {error:#}")).ok()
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
        source_height: SourceHeight::Capture,
        neural: Neural { enabled: false, ..Default::default() },
        detail: Detail { sharpness: 0.0, restore: false, ..Default::default() },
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
        source_height: SourceHeight::Lines(144),
        detail: Detail {
            sharpness: 1.0,
            edge_smoothing: 1.0,
            deband: 1.0,
            grain: 1.0,
            restore: true,
            ..Default::default()
        },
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
        source_height: SourceHeight::Lines(144),
        detail: Detail { sharpness: 1.0, edge_smoothing: 1.0, deband: 1.0, ..neutral().detail },
        ..neutral()
    };

    let output = render(&gpu, settings, &flat(320, 180, color), (640, 360))?;

    let is_same = |pixel: &[u8; 4]| pixel.iter().zip(color).all(|(&level, expected)| level.abs_diff(expected) <= 1);
    assert!(output.pixels.iter().all(is_same));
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

    assert!(matches!(renderer.neural_state(), Some(EngineState::Unavailable(_))));
    assert!(download(&gpu, &target)? == frame);
    Ok(())
}

/// Every filter that needs no engine, at once.
fn every_filter() -> Settings {
    Settings {
        source_height: SourceHeight::Lines(144),
        upscaler: Upscaler::Fsr,
        detail: Detail { sharpness: 0.7, edge_smoothing: 0.6, deband: 0.6, grain: 0.2, ..neutral().detail },
        color: Color { warmth: 0.3, contrast: 0.1, vibrance: 0.2, brightness: -0.1, ..Default::default() },
        ..neutral()
    }
}

fn order(blocks: &[Block]) -> Order {
    Order::repaired(blocks.iter().copied())
}

fn largest_difference(one: &Picture, other: &Picture) -> u8 {
    let levels = one.pixels.as_flattened().iter().zip(other.pixels.as_flattened());
    levels.map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0)
}

/// `SILMARIL_REDRAW` makes it again, after a filter changed on
/// purpose. Another graphics card may round otherwise, and the chain adds it up, hence the 2 levels of tolerance.
#[test]
fn every_filter_draws_what_it_did() -> anyhow::Result<()> {
    let Some(gpu) = open_gpu() else { return Ok(()) };
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/pictures/default-order.png");

    let output = render(&gpu, every_filter(), &pattern(320, 180), (480, 270))?;

    if std::env::var_os("SILMARIL_REDRAW").is_some() {
        image::save_buffer(path, output.pixels.as_flattened(), 480, 270, image::ColorType::Rgba8)?;
    }
    let expected = image::open(path)?.into_rgba8();
    let pixels = expected.pixels().map(|pixel| pixel.0).collect();
    let step = largest_difference(&output, &Picture { width: 480, height: 270, pixels });
    assert!(step <= 2, "{step} levels");
    Ok(())
}

#[test]
fn sharpness_is_the_same_in_its_own_pass_as_in_the_final_draw() -> anyhow::Result<()> {
    let Some(gpu) = open_gpu() else { return Ok(()) };
    let frame = pattern(160, 90);
    let settings = Settings { detail: Detail { sharpness: 0.7, ..neutral().detail }, ..neutral() };

    let in_final_draw = render(&gpu, settings.clone(), &frame, (160, 90))?;
    // Nothing to enlarge and nothing to color, so only the passes change.
    let order = order(&[Block::Sharpness, Block::Upscale]);
    let in_its_own_pass = render(&gpu, Settings { order, ..settings }, &frame, (160, 90))?;

    let step = largest_difference(&in_final_draw, &in_its_own_pass);
    assert!(step <= 1, "{step} levels");
    Ok(())
}

#[test]
fn blocks_run_in_the_order_of_the_settings() -> anyhow::Result<()> {
    let Some(gpu) = open_gpu() else { return Ok(()) };
    if !gpu.device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
        eprintln!("skipped, this GPU does not time its passes");
        return Ok(());
    }
    let reversed: Vec<Block> = Block::ALL.into_iter().rev().collect();
    let settings = Settings { order: order(&reversed), ..every_filter() };
    let mut renderer = Renderer::new(&gpu, Vec::new(), settings, FORMAT)?;
    let frame = upload(&gpu, &pattern(320, 180));
    let target = create_target(&gpu, 640, 360);

    // The timings of a frame come back with one of the next.
    for _ in 0..10 {
        renderer.render(&gpu, &frame, &target)?;
        gpu.device.poll(wgpu::PollType::wait_indefinitely())?;
    }

    let labels: Vec<_> = renderer.timings().iter().map(|timing| timing.label).collect();
    assert_eq!(labels, ["to_source", "color", "sharpness", "easu", "deband", "smooth_edges", "present"]);
    Ok(())
}

#[test]
fn a_smaller_output_is_stretched_to_the_screen() -> anyhow::Result<()> {
    let Some(gpu) = open_gpu() else { return Ok(()) };
    let enlarging = Settings { upscaler: Upscaler::Fsr, ..neutral() };
    let settings = Settings { output_size: OutputSize::Lines1080, ..enlarging.clone() };
    let frame = pattern(640, 360);

    let output = render(&gpu, settings, &frame, (2560, 1440))?;

    let enlarged = render(&gpu, enlarging, &frame, (1920, 1080))?;
    let stretched = render(&gpu, Settings { upscaler: Upscaler::Bilinear, ..neutral() }, &enlarged, (2560, 1440))?;
    let step = largest_difference(&output, &stretched);
    assert!(step <= 1, "{step} levels");
    Ok(())
}

/// For the tests that need a network: `SILMARIL_MODELS` is the directory holding the imported ones.
fn open_network() -> Option<(RwLockWriteGuard<'static, ()>, Gpu, Vec<Model>)> {
    let root = std::env::var_os("SILMARIL_MODELS").map(PathBuf::from)?;
    let turn = NETWORK.write().unwrap_or_else(PoisonError::into_inner);

    Some((turn, new_gpu()?, model::find_all(&root)))
}

#[test]
fn changing_network_does_not_freeze_the_picture() -> anyhow::Result<()> {
    let Some((_turn, gpu, models)) = open_network() else { return Ok(()) };
    let mut renderer = Renderer::new(&gpu, models, Settings::default(), FORMAT)?;
    let frame = upload(&gpu, &pattern(1920, 1080));
    let target = create_target(&gpu, 1920, 1080);
    run_until_ready(&mut renderer, &gpu, &frame, &target)?;

    let neural = Neural { network: Network::Full, ..Default::default() };
    renderer.set_settings(Settings { neural, ..Default::default() });
    let started = Instant::now();
    let slowest = run_until_ready(&mut renderer, &gpu, &frame, &target)?;
    let change = started.elapsed();

    eprintln!("slowest frame while changing network: {slowest:?} of {change:?}");
    assert!(slowest < change / 4, "one frame waited for the network to be built");
    Ok(())
}

#[test]
fn after_the_upscale_the_network_keeps_its_size_limit() -> anyhow::Result<()> {
    let Some((_turn, gpu, models)) = open_network() else { return Ok(()) };
    let settings = Settings {
        order: order(&[Block::Upscale, Block::Neural]),
        neural: Neural::default(),
        upscaler: Upscaler::Fsr,
        ..neutral()
    };
    let without = Settings { neural: Neural { enabled: false, ..Default::default() }, ..settings.clone() };
    let mut renderer = Renderer::new(&gpu, models, settings, FORMAT)?;
    let shot = noisy_shot(0);
    let frame = upload(&gpu, &shot);
    let target = create_target(&gpu, 2560, 1440);

    run_until_ready(&mut renderer, &gpu, &frame, &target)?;
    renderer.render(&gpu, &frame, &target)?;

    let labels: Vec<_> = renderer.timings().iter().map(|timing| timing.label).collect();
    let place = |label| labels.iter().position(|other| *other == label);
    assert!(place("easu") < place("to_work"), "{labels:?}");
    assert!(place("network").is_some(), "{labels:?}");
    let change = mean_difference(&download(&gpu, &target)?, &render(&gpu, without, &shot, (2560, 1440))?);
    assert!((0.5..60.0).contains(&change), "{change} levels");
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
    while started.elapsed() < Duration::from_millis(500) || renderer.neural_state() == Some(EngineState::Loading) {
        let frame_started = Instant::now();
        renderer.render(gpu, frame, target)?;
        gpu.device.poll(wgpu::PollType::wait_indefinitely())?;
        slowest = slowest.max(frame_started.elapsed());
    }
    assert_eq!(renderer.neural_state(), Some(EngineState::Running));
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

        assert!(matches!(renderer.upscaler_state(), EngineState::Unavailable(_)));
        assert!(download(&gpu, &target)? == render(&gpu, neutral(), &frame, size)?);
    }
    Ok(())
}

/// What `render` gives once everything is loaded.
fn render_loaded(gpu: &Gpu, settings: Settings, frame: &Picture, size: (u32, u32)) -> anyhow::Result<Picture> {
    let mut renderer = Renderer::new(gpu, Vec::new(), settings, FORMAT)?;
    let (frame, target) = (upload(gpu, frame), create_target(gpu, size.0, size.1));
    renderer.render(gpu, &frame, &target)?;
    while renderer.is_loading() {
        std::thread::sleep(Duration::from_millis(5));
        renderer.render(gpu, &frame, &target)?;
    }
    renderer.render(gpu, &frame, &target)?;
    download(gpu, &target)
}

fn restoring() -> Settings {
    Settings { detail: Detail { restore: true, ..neutral().detail }, ..neutral() }
}

/// The expected pictures are the same pattern through the mpv shaders of Anime4K, run by libplacebo.
#[test]
fn anime4k_draws_what_its_own_shaders_do() -> anyhow::Result<()> {
    let Some(gpu) = open_gpu() else { return Ok(()) };
    let upscaling = Settings { upscaler: Upscaler::Anime4k, ..neutral() };

    for (settings, name, scale) in [(upscaling, "anime4k-upscale", 2), (restoring(), "anime4k-restore", 1)] {
        let (width, height) = (96 * scale, 54 * scale);
        let output = render_loaded(&gpu, settings, &pattern(96, 54), (width, height))?;

        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("tests/pictures/{name}.png"));
        let expected = image::open(path)?.into_rgba8();
        let pixels = expected.pixels().map(|pixel| pixel.0).collect();
        let step = largest_difference(&output, &Picture { width, height, pixels });
        assert!(step <= 2, "{name}: {step} levels");
    }
    Ok(())
}

#[test]
fn anime4k_leaves_a_small_enlargement_to_fsr_and_says_so() -> anyhow::Result<()> {
    let Some(gpu) = open_gpu() else { return Ok(()) };
    let frame = pattern(320, 180);
    let settings = Settings { upscaler: Upscaler::Anime4k, ..neutral() };
    let mut renderer = Renderer::new(&gpu, Vec::new(), settings, FORMAT)?;
    let target = create_target(&gpu, 352, 198);

    renderer.render(&gpu, &upload(&gpu, &frame), &target)?;

    assert!(matches!(renderer.upscaler_state(), EngineState::Unavailable(_)));
    let fsr = render(&gpu, Settings { upscaler: Upscaler::Fsr, ..neutral() }, &frame, (352, 198))?;
    assert!(download(&gpu, &target)? == fsr);
    Ok(())
}

#[test]
fn an_upscaler_with_nothing_to_enlarge_is_not_loading() -> anyhow::Result<()> {
    let Some(gpu) = open_gpu() else { return Ok(()) };
    let frame = pattern(320, 180);
    let settings = Settings { upscaler: Upscaler::Anime4k, ..neutral() };

    for size in [(320, 180), (160, 90)] {
        let mut renderer = Renderer::new(&gpu, Vec::new(), settings.clone(), FORMAT)?;

        renderer.render(&gpu, &upload(&gpu, &frame), &create_target(&gpu, size.0, size.1))?;

        assert!(!renderer.is_loading(), "{size:?}");
    }
    Ok(())
}

/// 1.5 and 3 times: the result is brought to the size of the output from twice that of the video.
#[test]
fn anime4k_reaches_sizes_other_than_double() -> anyhow::Result<()> {
    let Some(gpu) = open_gpu() else { return Ok(()) };
    let frame = pattern(160, 90);
    let settings = Settings { upscaler: Upscaler::Anime4k, ..neutral() };
    let doubled = render_loaded(&gpu, settings.clone(), &frame, (320, 180))?;

    for size in [(240, 135), (480, 270)] {
        let output = render_loaded(&gpu, settings.clone(), &frame, size)?;

        let resampled = render(&gpu, Settings { upscaler: Upscaler::Bilinear, ..neutral() }, &doubled, size)?;
        let step = largest_difference(&output, &resampled);
        assert!(step <= 1, "{size:?}: {step} levels");
    }
    Ok(())
}

const CLIP: (u32, u32) = (640, 360);

/// Smooth shapes under a noise of 2 levels at most, another one for each `seed`: a still shot, once compressed.
fn noisy_shot(seed: u32) -> Picture {
    let level = |x: u32, y: u32| {
        let shape = 110.0 + 60.0 * (x as f32 / 23.0).sin() * (y as f32 / 17.0).cos();
        let noise = (x * 7919 + y * 104_729 + seed * 1_299_709).wrapping_mul(2_654_435_761) >> 16;
        (shape as u32 + noise % 5) as u8
    };
    picture_of(|x, y| [level(x, y); 3])
}

/// A bright textured square on a dark textured wall.
fn square_at(left: u32) -> Picture {
    picture_of(|x, y| {
        let texture = ((x * 13 + y * 29) % 17) as u8;
        let is_inside = (left..left + 120).contains(&x) && (120..240).contains(&y);
        let light = if is_inside { 200 } else { 40 };
        [light + texture, light, light - texture]
    })
}

fn picture_of(color: impl Fn(u32, u32) -> [u8; 3]) -> Picture {
    let (width, height) = CLIP;
    let pixel = |x, y| {
        let [red, green, blue] = color(x, y);
        [red, green, blue, 255]
    };
    let pixels = (0..height).flat_map(|y| (0..width).map(move |x| (x, y))).map(|(x, y)| pixel(x, y)).collect();
    Picture { width, height, pixels }
}

/// Renders `frames` in a row with the network alone, from an empty history, and returns what each of them became.
fn enhance(gpu: &Gpu, models: &[Model], stability: f32, frames: &[Picture]) -> anyhow::Result<Vec<Picture>> {
    enhance_with(gpu, models, Neural { stability, ..Default::default() }, frames)
}

fn enhance_with(gpu: &Gpu, models: &[Model], neural: Neural, frames: &[Picture]) -> anyhow::Result<Vec<Picture>> {
    let settings = Settings { neural, ..neutral() };
    let mut renderer = Renderer::new(gpu, models.to_vec(), settings.clone(), FORMAT)?;
    let target = create_target(gpu, CLIP.0, CLIP.1);
    let render = |renderer: &mut Renderer, frame: &Picture| {
        renderer.render(gpu, &upload(gpu, frame), &target)?;
        download(gpu, &target)
    };

    // Without history while the network is built, or the frames would follow this one.
    let alone = Neural { stability_method: StabilityMethod::Off, ..settings.neural.clone() };
    renderer.set_settings(Settings { neural: alone, ..settings.clone() });
    while renderer.neural_state() != Some(EngineState::Running) {
        assert!(!matches!(renderer.neural_state(), Some(EngineState::Unavailable(_))));
        render(&mut renderer, &frames[0])?;
        std::thread::sleep(Duration::from_millis(10));
    }
    renderer.set_settings(settings);

    frames.iter().map(|frame| render(&mut renderer, frame)).collect()
}

fn mean_difference(one: &Picture, other: &Picture) -> f32 {
    let levels = one.pixels.as_flattened().iter().zip(other.pixels.as_flattened());
    levels.map(|(a, b)| f32::from(a.abs_diff(*b))).sum::<f32>() / one.pixels.len() as f32
}

fn nvidia() -> Neural {
    Neural { stability_method: StabilityMethod::Nvidia, ..Default::default() }
}

#[test]
fn stability_calms_a_still_shot() -> anyhow::Result<()> {
    let Some((_turn, gpu, models)) = open_network() else { return Ok(()) };
    let shot: Vec<_> = (0..12).map(noisy_shot).collect();
    // What the network adds to the noise of the shot itself.
    let shimmer = |stability| {
        let outputs = enhance(&gpu, &models, stability, &shot)?;
        let change = |index: usize| {
            let pairs = outputs[index].pixels.as_flattened().iter().zip(shot[index].pixels.as_flattened());
            pairs.map(|(output, source)| f32::from(*output) - f32::from(*source)).collect::<Vec<_>>()
        };
        let moves = change(11).into_iter().zip(change(10)).map(|(now, before)| (now - before).abs());
        anyhow::Ok(moves.sum::<f32>())
    };

    let (calmed, raw) = (shimmer(1.0)?, shimmer(0.0)?);

    assert!(calmed < raw * 0.6, "{calmed} against {raw}");
    Ok(())
}

#[test]
fn the_network_follows_its_own_past_with_one_pass_only() -> anyhow::Result<()> {
    let Some((_turn, gpu, models)) = open_network() else { return Ok(()) };
    let shot = [0, 1].map(noisy_shot);
    let last = |method, passes| {
        let neural = Neural { stability_method: method, passes, ..Default::default() };
        anyhow::Ok(enhance_with(&gpu, &models, neural, &shot)?.pop())
    };

    assert!(last(StabilityMethod::Nvidia, 1)? != last(StabilityMethod::Off, 1)?);
    assert!(last(StabilityMethod::Nvidia, 2)? == last(StabilityMethod::Off, 2)?);
    Ok(())
}

#[test]
fn the_strength_and_the_tolerance_change_what_the_past_weighs() -> anyhow::Result<()> {
    let Some((_turn, gpu, models)) = open_network() else { return Ok(()) };
    let shot = [0, 1, 2].map(noisy_shot);
    let last = |stability, stability_tolerance| {
        let neural = Neural { stability, stability_tolerance, ..Default::default() };
        anyhow::Ok(enhance_with(&gpu, &models, neural, &shot)?.pop())
    };
    let usual = last(1.0, 0.5)?;

    assert!(last(0.4, 0.5)? != usual);
    assert!(last(1.0, 0.0)? != usual);
    Ok(())
}

#[test]
fn another_look_keeps_nothing_of_the_last_one() -> anyhow::Result<()> {
    let Some((_turn, gpu, models)) = open_network() else { return Ok(()) };
    let shot = noisy_shot(0);

    for wanted in [nvidia(), Neural { stability: 1.0, ..Default::default() }] {
        let settings = |style| Settings { neural: Neural { style, ..wanted.clone() }, ..neutral() };
        let mut renderer = Renderer::new(&gpu, models.clone(), settings(Style::Bold), FORMAT)?;
        let target = create_target(&gpu, CLIP.0, CLIP.1);
        let frame = upload(&gpu, &shot);
        while renderer.neural_state() != Some(EngineState::Running) {
            renderer.render(&gpu, &frame, &target)?;
            std::thread::sleep(Duration::from_millis(10));
        }
        renderer.render(&gpu, &frame, &target)?;

        renderer.set_settings(settings(Style::Standard));
        renderer.render(&gpu, &frame, &target)?;

        let alone = enhance_with(&gpu, &models, wanted, std::slice::from_ref(&shot))?;
        assert!(download(&gpu, &target)? == alone[0]);
    }
    Ok(())
}

#[test]
fn a_pause_of_the_network_empties_its_past() -> anyhow::Result<()> {
    let Some((_turn, gpu, models)) = open_network() else { return Ok(()) };
    let frame = upload(&gpu, &noisy_shot(1));
    let target = create_target(&gpu, CLIP.0, CLIP.1);

    for wanted in [nvidia(), Neural::default()] {
        let settings = |enabled| Settings { neural: Neural { enabled, ..wanted.clone() }, ..neutral() };
        let mut renderer = Renderer::new(&gpu, models.clone(), settings(true), FORMAT)?;
        for _ in 0..2 {
            while renderer.neural_state() != Some(EngineState::Running) {
                renderer.render(&gpu, &upload(&gpu, &noisy_shot(0)), &target)?;
                std::thread::sleep(Duration::from_millis(10));
            }
            renderer.render(&gpu, &frame, &target)?;
            renderer.set_settings(settings(false));
            renderer.render(&gpu, &frame, &target)?;
            renderer.set_settings(settings(true));
        }

        while renderer.neural_state() != Some(EngineState::Running) {
            renderer.render(&gpu, &frame, &target)?;
            std::thread::sleep(Duration::from_millis(10));
        }
        let alone = enhance_with(&gpu, &models, wanted, &[noisy_shot(1)])?;
        assert!(download(&gpu, &target)? == alone[0]);
    }
    Ok(())
}

/// The same shot, seen by a camera that turns.
#[test]
fn stability_follows_a_moving_picture() -> anyhow::Result<()> {
    let Some((_turn, gpu, models)) = open_network() else { return Ok(()) };
    let wall = |x: u32, y: u32| {
        let (x, y) = (x as f32, y as f32);
        let shape = (x / 9.0).sin() * (y / 7.0).cos() + (x / 31.0 + y / 23.0).sin();
        [(120.0 + 45.0 * shape) as u8; 3]
    };
    let pan: Vec<_> = (0..12).map(|index| picture_of(|x, y| wall(x + index * PAN, y))).collect();
    let shimmer = |stability| {
        let outputs = enhance(&gpu, &models, stability, &pan)?;
        anyhow::Ok(difference_along_the_pan(&outputs[10], &outputs[11]))
    };

    let (calmed, raw) = (shimmer(1.0)?, shimmer(0.0)?);

    assert!(calmed < raw * 0.6, "{calmed} against {raw}");
    Ok(())
}

/// The search feeds the average: without one, a moving wall keeps its shimmer.
#[test]
fn the_motion_search_is_what_calms_a_moving_picture() -> anyhow::Result<()> {
    let Some((_turn, gpu, models)) = open_network() else { return Ok(()) };
    let wall = |x: u32, y: u32| {
        let (x, y) = (x as f32, y as f32);
        let shape = (x / 9.0).sin() * (y / 7.0).cos() + (x / 31.0 + y / 23.0).sin();
        [(120.0 + 45.0 * shape) as u8; 3]
    };
    let pan: Vec<_> = (0..12).map(|index| picture_of(|x, y| wall(x + index * PAN, y))).collect();
    let shimmer = |motion| {
        let neural = Neural { stability: 1.0, motion_search: motion, ..Default::default() };
        let outputs = enhance_with(&gpu, &models, neural, &pan)?;
        anyhow::Ok(difference_along_the_pan(&outputs[10], &outputs[11]))
    };

    let off = shimmer(MotionSearch::Off)?;
    for search in [MotionSearch::Fast, MotionSearch::Balanced, MotionSearch::Precise] {
        let searched = shimmer(search)?;
        assert!(searched < off * 0.8, "{search:?}: {searched} against {off}");
    }
    Ok(())
}

#[test]
fn a_graphics_card_is_opened_by_a_part_of_its_name() -> anyhow::Result<()> {
    let _turn = NETWORK.read().unwrap_or_else(PoisonError::into_inner);
    let Some(name) = graphics_cards().pop() else { return Ok(()) };

    let named = Gpu::open(None, &name.to_uppercase()[1..])?;
    let missing = Gpu::open(None, "a card nobody has")?;

    assert_eq!(named.adapter.get_info().name, name);
    assert_eq!(missing.adapter.get_info().name, Gpu::new()?.adapter.get_info().name);
    Ok(())
}

#[test]
fn a_picture_comes_back_whole_from_the_gpu() -> anyhow::Result<()> {
    let Some(gpu) = open_gpu() else { return Ok(()) };
    // A width whose rows are padded on their way back.
    let picture = pattern(33, 5);

    let back = Download::start(&gpu, &upload(&gpu, &picture))?.wait(&gpu.device)?;

    let expected: Vec<u8> = picture.pixels.iter().flat_map(|[red, green, blue, _]| [*red, *green, *blue]).collect();
    assert_eq!(back, expected);
    Ok(())
}

/// In pixels per frame, to the left. More than the reach of a search around the pixel itself.
const PAN: u32 = 11;

fn difference_along_the_pan(before: &Picture, now: &Picture) -> f32 {
    let rows = before.pixels.chunks(CLIP.0 as usize).zip(now.pixels.chunks(CLIP.0 as usize));
    let pairs = rows.flat_map(|(before, now)| before.iter().skip(PAN as usize).zip(now));
    pairs.map(|(before, now)| f32::from(before[1].abs_diff(now[1]))).sum()
}

#[test]
fn a_frame_delivered_twice_hardly_moves() -> anyhow::Result<()> {
    let Some((_turn, gpu, models)) = open_network() else { return Ok(()) };
    let [first, second] = [0, 1].map(noisy_shot);

    let shown = enhance(&gpu, &models, 1.0, &[first, second.clone(), second])?;

    let step = mean_difference(&shown[2], &shown[1]);
    assert!(step < 0.25, "{step} levels");
    Ok(())
}

#[test]
fn a_new_shot_keeps_nothing_of_the_last_one() -> anyhow::Result<()> {
    let Some((_turn, gpu, models)) = open_network() else { return Ok(()) };
    let shot = pattern(CLIP.0, CLIP.1);

    for neural in [nvidia(), Neural { stability: 1.0, ..Default::default() }] {
        let frames = [noisy_shot(0), noisy_shot(1), shot.clone()];
        let after_a_cut = enhance_with(&gpu, &models, neural.clone(), &frames)?;
        let alone = enhance_with(&gpu, &models, neural, std::slice::from_ref(&shot))?;

        assert!(after_a_cut[2] == alone[0]);
    }
    Ok(())
}

/// The last step is 3 times longer, as when frames are dropped.
#[test]
fn a_moving_object_leaves_no_trail() -> anyhow::Result<()> {
    let Some((_turn, gpu, models)) = open_network() else { return Ok(()) };
    let frames = [100, 116, 132, 148, 196].map(square_at);

    let steady = enhance(&gpu, &models, 1.0, &frames)?;
    let raw = enhance(&gpu, &models, 0.0, &frames)?;

    for (index, (steady, raw)) in steady.iter().zip(&raw).enumerate() {
        let trail = uncovered(steady, raw, index);
        assert!(trail < 1.0, "{trail} levels on frame {index}");
    }
    Ok(())
}

/// Mean difference on the strip the square of [`a_moving_object_leaves_no_trail`] has just left.
fn uncovered(steady: &Picture, raw: &Picture, index: usize) -> f32 {
    let strips = [100..100, 100..116, 116..132, 132..148, 148..196];
    let strip = |picture: &Picture| {
        let rows = picture.pixels.chunks(CLIP.0 as usize).skip(120).take(120);
        let pixels: Vec<_> = rows.flat_map(|row| row[strips[index].clone()].to_vec()).collect();
        Picture { width: strips[index].len() as u32, height: 120, pixels }
    };
    if strips[index].is_empty() { 0.0 } else { mean_difference(&strip(steady), &strip(raw)) }
}

#[test]
fn above_one_the_change_of_the_network_is_multiplied() -> anyhow::Result<()> {
    let Some((_turn, gpu, models)) = open_network() else { return Ok(()) };
    let frame = square_at(100);
    let changed = |intensity| {
        let neural = Neural { intensity, keep_colors: 0.0, stability: 0.0, ..Default::default() };
        let output = render_with_network(&gpu, &models, neural, &frame)?;
        anyhow::Ok(mean_difference(&output, &frame))
    };

    let (once, double, quadruple) = (changed(1.0)?, changed(2.0)?, changed(4.0)?);

    assert!(double > once * 1.7, "{once} then {double}");
    assert!(quadruple > double * 1.7, "{double} then {quadruple}");
    Ok(())
}

fn render_with_network(gpu: &Gpu, models: &[Model], neural: Neural, frame: &Picture) -> anyhow::Result<Picture> {
    render_settings_with_network(gpu, models, Settings { neural, ..neutral() }, frame)
}

fn render_settings_with_network(
    gpu: &Gpu,
    models: &[Model],
    settings: Settings,
    frame: &Picture,
) -> anyhow::Result<Picture> {
    let mut renderer = Renderer::new(gpu, models.to_vec(), settings, FORMAT)?;
    let target = create_target(gpu, frame.width, frame.height);
    let frame = upload(gpu, frame);
    run_until_ready(&mut renderer, gpu, &frame, &target)?;
    download(gpu, &target)
}

#[test]
fn sharpness_keeps_growing_above_one() -> anyhow::Result<()> {
    let Some(gpu) = open_gpu() else { return Ok(()) };
    let frame = square_at(100);
    let changed = |sharpness| {
        let settings = Settings { detail: Detail { sharpness, ..neutral().detail }, ..neutral() };
        let output = render(&gpu, settings, &frame, (frame.width, frame.height))?;
        anyhow::Ok(mean_difference(&output, &frame))
    };

    let (most_of_the_filter, multiplied) = (changed(1.0)?, changed(2.0)?);

    assert!(multiplied > most_of_the_filter * 1.5, "{most_of_the_filter} then {multiplied}");
    Ok(())
}

/// Every tone and every hue, with edges, between a dark side and a bright one.
fn colorful() -> Picture {
    picture_of(|x, y| {
        let light = x as f32 / CLIP.0 as f32;
        let turn = y as f32 / CLIP.1 as f32 * std::f32::consts::TAU;
        let relief = if (x / 24 + y / 24) % 2 == 0 { 0.4 } else { 1.0 };
        let texture = ((x * 13 + y * 29) % 17) as f32;
        let color = if y < 60 { 0.0 } else { 45.0 };
        [0.0, 2.1, 4.2].map(|phase| (light * relief * (190.0 + color * (turn + phase).cos()) + texture) as u8)
    })
}

/// A change of the network at full strength in light and colors, to be shaped by the settings.
fn strong(change: Change) -> Settings {
    let neural = Neural { intensity: 4.0, keep_colors: 0.0, stability: 0.0, ..Default::default() };
    Settings { neural, change, ..neutral() }
}

#[test]
fn every_setting_of_the_change_is_seen() -> anyhow::Result<()> {
    let Some((_turn, gpu, models)) = open_network() else { return Ok(()) };
    type Set = fn(&mut Change);
    let settings: [(&str, Set); 3] = [
        ("lighten", |change| change.lighten = 0.0),
        ("darken", |change| change.darken = 0.0),
        ("chroma", |change| change.chroma = 0.0),
    ];
    let frame = colorful();
    let target = create_target(&gpu, frame.width, frame.height);
    let uploaded = upload(&gpu, &frame);
    let mut renderer = Renderer::new(&gpu, models, strong(Change::default()), FORMAT)?;
    run_until_ready(&mut renderer, &gpu, &uploaded, &target)?;
    let mut draw = |settings| {
        renderer.set_settings(settings);
        renderer.render(&gpu, &uploaded, &target)?;
        download(&gpu, &target)
    };
    let untouched = draw(strong(Change::default()))?;

    for (name, set) in settings {
        let mut change = Change::default();
        set(&mut change);

        let difference = largest_difference(&draw(strong(change))?, &untouched);

        assert!(difference > 4, "{name} changes the picture by {difference} levels at most");
    }
    let again = draw(strong(Change::default()))?;
    assert_eq!(mean_difference(&again, &untouched), 0.0);

    Ok(())
}

#[test]
fn a_change_held_back_entirely_leaves_the_source() -> anyhow::Result<()> {
    let Some((_turn, gpu, models)) = open_network() else { return Ok(()) };
    let frame = colorful();
    let nothing = Change { lighten: 0.0, darken: 0.0, chroma: 0.0 };

    let output = render_settings_with_network(&gpu, &models, strong(nothing), &frame)?;

    assert!(mean_difference(&output, &frame) < 0.2);
    Ok(())
}

#[test]
fn later_passes_follow_their_own_settings() -> anyhow::Result<()> {
    let Some((_turn, gpu, models)) = open_network() else { return Ok(()) };
    let frame = colorful();
    let draw = |passes, custom| {
        let repeat = Repeat { custom, light: -1.0, ..Default::default() };
        let settings = strong(Change::default());
        let neural = Neural { passes, ..settings.neural };
        render_settings_with_network(&gpu, &models, Settings { neural, repeat, ..settings }, &frame)
    };

    assert_eq!(mean_difference(&draw(1, false)?, &draw(1, true)?), 0.0);
    assert!(mean_difference(&draw(2, false)?, &draw(2, true)?) > 0.1);
    Ok(())
}

/// Slanted, so that its edge is a staircase of whole pixels.
fn slanted() -> Picture {
    picture_of(|x, y| if x > 60 + y / 5 { [220; 3] } else { [30; 3] })
}

#[test]
fn every_setting_of_the_picture_is_seen() -> anyhow::Result<()> {
    let Some(gpu) = open_gpu() else { return Ok(()) };
    type Set = fn(&mut Settings);
    let curve = |text: &str| text.parse::<Curve>().expect("a curve");
    let none: Set = |_| {};
    let debanded: Set = |settings| settings.detail.deband = 2.0;
    let grainy: Set = |settings| settings.detail.grain = 2.0;
    let settings: [(&str, Set, Set); 23] = [
        ("source-range", none, |settings| settings.source_range = SourceRange::Limited),
        ("deband-range", debanded, |settings| settings.detail.deband_range = 4.0),
        ("grain-size", grainy, |settings| settings.detail.grain_size = 4.0),
        ("grain-color", grainy, |settings| settings.detail.grain_color = 1.0),
        ("vignette", none, |settings| settings.detail.vignette = 1.0),
        ("light corners", none, |settings| settings.detail.vignette = -1.0),
        ("exposure", none, |settings| settings.tone.exposure = 1.0),
        ("highlights", none, |settings| settings.tone.highlights = -1.0),
        ("whites", none, |settings| settings.tone.whites = -1.0),
        ("blacks", none, |settings| settings.tone.blacks = 1.0),
        ("black-point", none, |settings| settings.tone.black_point = 0.1),
        ("white-point", none, |settings| settings.tone.white_point = 0.1),
        ("tint", none, |settings| settings.tone.tint = 1.0),
        ("hue", none, |settings| settings.tone.hue = 90.0),
        ("mixer hue", none, |settings| settings.mixer.red_hue = 1.0),
        ("mixer saturation", none, |settings| settings.mixer.blue_saturation = -1.0),
        ("mixer light", none, |settings| settings.mixer.green_light = 1.0),
        ("shadows", none, |settings| settings.wheels.shadows_light = 1.0),
        ("midtones", none, |settings| settings.wheels.midtones_light = 1.0),
        ("highlights wheel", none, |settings| settings.wheels.highlights_light = -1.0),
        ("global", none, |settings| settings.wheels.global_saturation = 1.0),
        ("red-hue", none, |settings| settings.primaries.red_hue = 1.0),
        ("blue-saturation", none, |settings| settings.primaries.blue_saturation = 1.0),
    ];
    let frame = colorful();
    let draw = |settings| render(&gpu, settings, &frame, (frame.width, frame.height));

    for (name, base, set) in settings {
        let mut before = neutral();
        base(&mut before);
        let mut after = before.clone();
        set(&mut after);

        let difference = largest_difference(&draw(after)?, &draw(before)?);

        assert!(difference > 4, "{name} changes the picture by {difference} levels at most");
    }

    let curved: [(&str, Curves); 5] = [
        ("all", Curves { all: curve("0 0, 0.5 0.7, 1 1"), ..Default::default() }),
        ("luma", Curves { luma: curve("0 0.2, 1 1"), ..Default::default() }),
        ("red", Curves { red: curve("0 0, 1 0.5"), ..Default::default() }),
        ("green", Curves { green: curve("0 0, 1 0.5"), ..Default::default() }),
        ("blue", Curves { blue: curve("0 0, 1 0.5"), ..Default::default() }),
    ];
    for (name, curves) in curved {
        let difference = largest_difference(&draw(Settings { curves, ..neutral() })?, &frame);

        assert!(difference > 20, "the curve of {name} changes the picture by {difference} levels at most");
    }
    Ok(())
}

/// The expected colors come from the hue curves of OpenColorIO, written by `tooling/references/grade.py`.
#[test]
fn the_mixer_turns_hues_as_opencolorio_does() -> anyhow::Result<()> {
    let Some(gpu) = open_gpu() else { return Ok(()) };

    for line in include_str!("references/hues.txt").lines() {
        let numbers = |text: &str| text.split_whitespace().map(str::parse).collect::<Result<Vec<f32>, _>>();
        let [amounts, colors, results] = line.split(" : ").collect::<Vec<_>>()[..] else { panic!("3 parts") };
        let amounts = numbers(amounts)?;
        let picture = |levels: Vec<f32>| {
            let pixel = |color: &[f32; 3]| {
                let [red, green, blue] = color.map(|level| (level * 255.0).round() as u8);
                [red, green, blue, 255]
            };
            Picture { width: 64, height: 1, pixels: levels.as_chunks::<3>().0.iter().map(pixel).collect() }
        };
        let settings = Settings { mixer: mixer(&amounts), ..neutral() };

        let output = render(&gpu, settings, &picture(numbers(colors)?), (64, 1))?;

        // Between two ranges, the splines of OpenColorIO are not the one the amounts go through.
        let expected = picture(numbers(results)?);
        let is_far = |(one, other): (&[u8; 4], &[u8; 4])| (0..3).any(|index| one[index].abs_diff(other[index]) > 2);
        let far = output.pixels.iter().zip(&expected.pixels).filter(|pair| is_far(*pair)).count();
        let largest = largest_difference(&output, &expected);
        assert!(far <= 6 && largest <= 20, "{amounts:?}: {far} colors of 64, up to {largest}");
    }
    Ok(())
}

/// Hues, saturations then lights, each from red to magenta.
fn mixer(amounts: &[f32]) -> Mixer {
    Mixer {
        red_hue: amounts[0],
        orange_hue: amounts[1],
        yellow_hue: amounts[2],
        green_hue: amounts[3],
        aqua_hue: amounts[4],
        blue_hue: amounts[5],
        purple_hue: amounts[6],
        magenta_hue: amounts[7],
        red_saturation: amounts[8],
        orange_saturation: amounts[9],
        yellow_saturation: amounts[10],
        green_saturation: amounts[11],
        aqua_saturation: amounts[12],
        blue_saturation: amounts[13],
        purple_saturation: amounts[14],
        magenta_saturation: amounts[15],
        red_light: amounts[16],
        orange_light: amounts[17],
        yellow_light: amounts[18],
        green_light: amounts[19],
        aqua_light: amounts[20],
        blue_light: amounts[21],
        purple_light: amounts[22],
        magenta_light: amounts[23],
    }
}

/// A setting that asks for almost nothing goes through the pass: the pass itself must not move the picture.
#[test]
fn the_pass_of_the_grade_adds_nothing_of_its_own() -> anyhow::Result<()> {
    let Some(gpu) = open_gpu() else { return Ok(()) };
    let frame = colorful();
    let settings = Settings { mixer: Mixer { red_hue: 1e-4, ..Default::default() }, ..neutral() };

    let output = render(&gpu, settings, &frame, (frame.width, frame.height))?;

    assert!(largest_difference(&output, &frame) <= 2);
    Ok(())
}

#[test]
fn black_white_and_grey_survive_a_grade_of_the_hues() -> anyhow::Result<()> {
    let Some(gpu) = open_gpu() else { return Ok(()) };
    let settings = Settings {
        mixer: Mixer { red_hue: 1.0, blue_saturation: 1.0, green_light: -1.0, ..Default::default() },
        primaries: Primaries { red_hue: 1.0, blue_saturation: 1.0, ..Default::default() },
        ..neutral()
    };

    for level in [0, 128, 255] {
        let frame = flat(64, 36, [level, level, level, 255]);
        let output = render(&gpu, settings.clone(), &frame, (64, 36))?;
        assert!(largest_difference(&output, &frame) <= 1, "{level}");
    }
    Ok(())
}

#[test]
fn edge_smoothing_softens_stairs_and_leaves_straight_edges() -> anyhow::Result<()> {
    let Some(gpu) = open_gpu() else { return Ok(()) };
    let smooth = |frame: &Picture, edge_threshold| {
        let detail = Detail { edge_smoothing: 1.0, edge_threshold, ..neutral().detail };
        render(&gpu, Settings { detail, ..neutral() }, frame, (frame.width, frame.height))
    };
    let straight = picture_of(|x, _| if x > 60 { [220; 3] } else { [30; 3] });
    let faint = picture_of(|x, y| if x > 60 + y / 5 { [130; 3] } else { [110; 3] });

    assert!(largest_difference(&smooth(&slanted(), 0.12)?, &slanted()) > 40);
    let softened = largest_difference(&smooth(&straight, 0.12)?, &straight);
    assert!(softened < 20, "{softened} levels on straight edges");
    let kept = largest_difference(&smooth(&faint, 0.3)?, &faint);
    assert!(kept <= 1, "{kept} levels on a faint edge");
    assert!(largest_difference(&smooth(&faint, 0.02)?, &faint) > 3);
    Ok(())
}

#[test]
fn a_look_is_applied_and_a_broken_one_is_left_out() -> anyhow::Result<()> {
    let Some(gpu) = open_gpu() else { return Ok(()) };
    let folder = std::env::temp_dir().join(format!("silmaril-look-{}", std::process::id()));
    std::fs::create_dir_all(&folder)?;
    let corners = (0..8).map(|index| format!("{} {} {}\n", 1 - index % 2, 1 - index / 2 % 2, 1 - index / 4));
    let inverse = format!("LUT_3D_SIZE 2\n{}", corners.collect::<String>());
    let (good, broken) = (folder.join("good.cube"), folder.join("broken.cube"));
    std::fs::write(&good, &inverse)?;
    std::fs::write(&broken, inverse.replace("LUT_3D_SIZE 2", "LUT_3D_SIZE 3"))?;

    let frame = colorful();
    let draw = |file: &std::path::Path, input, strength| {
        let lut = Lut { file: file.display().to_string(), strength, input };
        let mut renderer = Renderer::new(&gpu, Vec::new(), Settings { lut, ..neutral() }, FORMAT)?;
        let target = create_target(&gpu, frame.width, frame.height);
        let uploaded = upload(&gpu, &frame);
        let started = Instant::now();
        renderer.render(&gpu, &uploaded, &target)?;
        while renderer.look_state() == Some(EngineState::Loading) {
            assert!(started.elapsed() < Duration::from_secs(20), "the look never comes");
            std::thread::sleep(Duration::from_millis(5));
            renderer.render(&gpu, &uploaded, &target)?;
        }
        anyhow::Ok((download(&gpu, &target)?, renderer.look_state()))
    };
    let (inverted, state) = draw(&good, LutInput::Srgb, 1.0)?;
    let (untouched, refused) = draw(&broken, LutInput::Srgb, 1.0)?;
    let half = draw(&good, LutInput::Srgb, 0.5)?.0;
    let others = [draw(&good, LutInput::Cineon, 1.0)?.0, draw(&good, LutInput::Pq, 1.0)?.0];
    std::fs::remove_dir_all(&folder)?;

    assert!(untouched == frame);
    let inverted_pixel = |[one, two, three, alpha]: &[u8; 4]| [255 - one, 255 - two, 255 - three, *alpha];
    let expected = Picture { pixels: frame.pixels.iter().map(inverted_pixel).collect(), ..frame };
    assert_eq!(state, Some(EngineState::Running));
    assert!(largest_difference(&inverted, &expected) <= 1);
    assert!(half.pixels.iter().all(|pixel| pixel[0].abs_diff(128) <= 2));
    assert!(others.iter().all(|other| mean_difference(other, &inverted) > 10.0));
    assert!(matches!(refused, Some(EngineState::Unavailable(_))), "{refused:?}");
    Ok(())
}
