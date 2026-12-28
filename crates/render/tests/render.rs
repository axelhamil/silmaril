//! What must hold whatever the look of the filters. Skipped on a machine without a GPU.

mod support;

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use silmaril_neural::model::{self, Model, Network};
use silmaril_render::{EngineState, Gpu, Renderer};
use silmaril_settings::{
    Block, Change, Color, Compare, Detail, Neural, Order, OutputSize, Repeat, Settings, SourceHeight, Upscaler,
};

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
        source_height: SourceHeight::Capture,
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
        source_height: SourceHeight::Lines(144),
        detail: Detail { sharpness: 1.0, denoise: 1.0, deband: 1.0, grain: 1.0, restore: true, ..Default::default() },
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
        detail: Detail { sharpness: 1.0, denoise: 1.0, ..Default::default() },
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
        detail: Detail { sharpness: 0.7, denoise: 0.6, deband: 0.6, grain: 0.2, ..Default::default() },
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

/// The picture was made before the order could change. `SILMARIL_REDRAW` makes it again, after a filter changed on
/// purpose. Another graphics card may round otherwise, hence the level of tolerance.
#[test]
fn the_default_order_draws_what_the_fixed_one_did() -> anyhow::Result<()> {
    let Some(gpu) = open_gpu() else { return Ok(()) };
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/pictures/default-order.png");

    let output = render(&gpu, every_filter(), &pattern(320, 180), (480, 270))?;

    if std::env::var_os("SILMARIL_REDRAW").is_some() {
        image::save_buffer(path, output.pixels.as_flattened(), 480, 270, image::ColorType::Rgba8)?;
    }
    let expected = image::open(path)?.into_rgba8();
    let pixels = expected.pixels().map(|pixel| pixel.0).collect();
    let step = largest_difference(&output, &Picture { width: 480, height: 270, pixels });
    assert!(step <= 1, "{step} levels");
    Ok(())
}

#[test]
fn a_block_does_the_same_in_its_own_pass_as_in_the_final_draw() -> anyhow::Result<()> {
    let Some(gpu) = open_gpu() else { return Ok(()) };
    let frame = pattern(160, 90);
    let settings = Settings { detail: every_filter().detail, color: every_filter().color, ..neutral() };
    let settings = Settings { detail: Detail { denoise: 0.0, deband: 0.0, ..settings.detail }, ..settings };

    let in_final_draw = render(&gpu, settings.clone(), &frame, (160, 90))?;
    // Nothing to enlarge, so only the passes change.
    let order = order(&[Block::Sharpness, Block::Color, Block::Upscale]);
    let in_own_passes = render(&gpu, Settings { order, ..settings }, &frame, (160, 90))?;

    let step = largest_difference(&in_final_draw, &in_own_passes);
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
    assert_eq!(labels, ["to_source", "color", "sharpness", "easu", "deband", "denoise", "present"]);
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

/// Two instances of Vulkan cannot run a network at the same time in one process.
static NETWORK: Mutex<()> = Mutex::new(());

/// For the tests that need a network: `SILMARIL_MODELS` is the directory holding the imported ones.
fn open_network() -> Option<(MutexGuard<'static, ()>, Gpu, Vec<Model>)> {
    let root = std::env::var_os("SILMARIL_MODELS").map(PathBuf::from)?;
    let turn = NETWORK.lock().unwrap_or_else(PoisonError::into_inner);

    Some((turn, open_gpu()?, model::find_all(&root)))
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
    let settings = Settings { neural: Neural { stability, ..Default::default() }, ..neutral() };
    let mut renderer = Renderer::new(gpu, models.to_vec(), settings.clone(), FORMAT)?;
    let target = create_target(gpu, CLIP.0, CLIP.1);
    let render = |renderer: &mut Renderer, frame: &Picture| {
        renderer.render(gpu, &upload(gpu, frame), &target)?;
        download(gpu, &target)
    };

    // Without history while the network is built, or the frames would follow this one.
    renderer.set_settings(Settings { neural: Neural { stability: 0.0, ..Default::default() }, ..settings.clone() });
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

    let after_a_cut = enhance(&gpu, &models, 1.0, &[noisy_shot(0), noisy_shot(1), shot.clone()])?;
    let alone = enhance(&gpu, &models, 1.0, &[shot])?;

    assert!(after_a_cut[2] == alone[0]);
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
        let settings = Settings { detail: Detail { sharpness, ..Default::default() }, ..neutral() };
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
    let settings: [(&str, Set); 20] = [
        ("lighten", |change| change.lighten = 0.0),
        ("darken", |change| change.darken = 0.0),
        ("lightness", |change| change.lightness = 0.0),
        ("chroma", |change| change.chroma = 0.0),
        ("hue", |change| change.hue = 0.0),
        ("in-shadows", |change| change.in_shadows = 0.0),
        ("in-midtones", |change| change.in_midtones = 0.0),
        ("in-highlights", |change| change.in_highlights = 0.0),
        ("broad", |change| change.broad = 0.0),
        ("medium", |change| change.medium = 0.0),
        ("fine", |change| change.fine = 0.0),
        ("radius", |change| (change.fine, change.radius) = (0.0, 4.0)),
        ("max-lighten", |change| change.max_lighten = 0.1),
        ("max-darken", |change| change.max_darken = 0.1),
        ("max-color", |change| change.max_color = 0.01),
        ("neutral-tint", |change| change.neutral_tint = 1.0),
        ("compression", |change| change.compression = 1.0),
        ("dark-halo", |change| change.dark_halo = 1.0),
        ("bright-halo", |change| change.bright_halo = 1.0),
        ("automatic", |change| change.automatic = 1.0),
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
    let without_fine = draw(strong(Change { fine: 0.0, ..Default::default() }))?;

    for (name, set) in settings {
        let mut change = Change::default();
        set(&mut change);
        let reference = if name == "radius" { &without_fine } else { &untouched };

        let difference = largest_difference(&draw(strong(change))?, reference);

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
    let nothing = Change { lightness: 0.0, chroma: 0.0, hue: 0.0, ..Default::default() };
    let no_part = Change { fine: 0.0, medium: 0.0, broad: 0.0, ..Default::default() };

    for change in [nothing, no_part] {
        let output = render_settings_with_network(&gpu, &models, strong(change), &frame)?;

        assert!(mean_difference(&output, &frame) < 0.2);
    }
    Ok(())
}

#[test]
fn later_passes_follow_their_own_settings() -> anyhow::Result<()> {
    let Some((_turn, gpu, models)) = open_network() else { return Ok(()) };
    let frame = colorful();
    let draw = |passes, custom| {
        let repeat = Repeat { custom, pass_light: -1.0, ..Default::default() };
        let settings = strong(Change::default());
        let neural = Neural { passes, ..settings.neural };
        render_settings_with_network(&gpu, &models, Settings { neural, repeat, ..settings }, &frame)
    };

    assert_eq!(mean_difference(&draw(1, false)?, &draw(1, true)?), 0.0);
    assert!(mean_difference(&draw(2, false)?, &draw(2, true)?) > 0.1);
    Ok(())
}

#[test]
fn dark_scenes_get_a_stronger_change() -> anyhow::Result<()> {
    let Some((_turn, gpu, models)) = open_network() else { return Ok(()) };
    let bright = colorful();
    let dark = picture_of(|x, y| {
        let [red, green, blue, _] = bright.pixels[(y * CLIP.0 + x) as usize];
        [red / 5, green / 5, blue / 5]
    });
    let gain = |frame: &Picture| {
        let target = create_target(&gpu, frame.width, frame.height);
        let uploaded = upload(&gpu, frame);
        let settings = strong(Change { dark_scenes: 1.0, ..Default::default() });
        let mut renderer = Renderer::new(&gpu, models.clone(), settings, FORMAT)?;
        run_until_ready(&mut renderer, &gpu, &uploaded, &target)?;
        for _ in 0..5 {
            renderer.render(&gpu, &uploaded, &target)?;
            download(&gpu, &target)?;
        }
        let followed = mean_difference(&download(&gpu, &target)?, frame);
        let steady = render_settings_with_network(&gpu, &models, strong(Change::default()), frame)?;
        anyhow::Ok(followed / mean_difference(&steady, frame))
    };

    let (in_the_dark, in_the_light) = (gain(&dark)?, gain(&bright)?);

    assert!(in_the_dark > in_the_light + 0.3, "{in_the_dark} against {in_the_light}");
    Ok(())
}

#[test]
fn noise_in_the_dark_and_noise_of_color_have_their_own_settings() -> anyhow::Result<()> {
    let Some(gpu) = open_gpu() else { return Ok(()) };
    let noisy = |light: u8, color: u8| {
        picture_of(|x, y| {
            let noise = ((x * 7919 + y * 104_729).wrapping_mul(2_654_435_761) >> 16) as u8;
            [light + noise % 7, light + noise % 7, light + noise % 7 + (noise % 2) * color]
        })
    };
    let changed = |low_light, color_noise, frame: &Picture| {
        let detail = Detail { low_light, color_noise, ..neutral().detail };
        let output = render(&gpu, Settings { detail, ..neutral() }, frame, CLIP)?;
        anyhow::Ok(mean_difference(&output, frame))
    };

    let (dark, bright) = (noisy(15, 0), noisy(180, 0));
    assert!(changed(1.0, 0.0, &dark)? > 1.0);
    assert_eq!(changed(1.0, 0.0, &bright)?, 0.0);
    assert!(changed(0.0, 1.0, &noisy(120, 9))? > 1.0);
    assert!(changed(0.0, 1.0, &bright)? < 0.1);
    Ok(())
}
