use silmaril_render::Renderer;
use silmaril_settings::{Block, Color, Curve, Curves, Detail, Settings, SourceHeight, SourceRange, Upscaler};

use crate::support::differences::largest_difference;
use crate::support::drawing::{neutral, order, render};
use crate::support::gpu::open_gpu;
use crate::support::shots::{colorful, pattern};
use crate::support::transfer::{FORMAT, Picture, create_target, upload};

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

/// `SILMARIL_REDRAW` draws the expected picture again, after a filter changed on purpose. Another graphics card may
/// round otherwise, and the chain adds it up, hence the 2 levels of tolerance.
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
