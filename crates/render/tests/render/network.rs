use std::time::Instant;

use silmaril_neural::model::{Model, Network};
use silmaril_render::{EngineState, Gpu, Renderer};
use silmaril_settings::{Block, Change, Neural, Repeat, Settings, Upscaler};

use crate::support::differences::{largest_difference, mean_difference};
use crate::support::drawing::{neutral, order, render, run_until_ready};
use crate::support::gpu::{open_gpu, open_network};
use crate::support::shots::{colorful, noisy_shot, pattern, square_at};
use crate::support::transfer::{FORMAT, Picture, create_target, download, upload};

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
        let repeat = Repeat { custom, pass_light: -1.0, ..Default::default() };
        let settings = strong(Change::default());
        let neural = Neural { passes, ..settings.neural };
        render_settings_with_network(&gpu, &models, Settings { neural, repeat, ..settings }, &frame)
    };

    assert_eq!(mean_difference(&draw(1, false)?, &draw(1, true)?), 0.0);
    assert!(mean_difference(&draw(2, false)?, &draw(2, true)?) > 0.1);
    Ok(())
}

/// A change of the network at full strength in light and colors, to be shaped by the settings.
fn strong(change: Change) -> Settings {
    let neural = Neural { intensity: 4.0, keep_colors: 0.0, stability: 0.0, ..Default::default() };
    Settings { neural, change, ..neutral() }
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
