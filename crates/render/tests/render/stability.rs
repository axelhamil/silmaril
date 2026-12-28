use std::slice;
use std::time::Duration;

use silmaril_neural::model::Model;
use silmaril_render::{EngineState, Gpu, Renderer};
use silmaril_settings::{MotionSearch, Neural, Settings, StabilityMethod, Style};

use crate::support::differences::mean_difference;
use crate::support::drawing::neutral;
use crate::support::gpu::open_network;
use crate::support::shots::{CLIP, noisy_shot, pattern, picture_of, square_at};
use crate::support::transfer::{FORMAT, Picture, create_target, download, upload};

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
fn stability_follows_a_moving_picture() -> anyhow::Result<()> {
    let Some((_turn, gpu, models)) = open_network() else { return Ok(()) };
    let pan = turning_shot();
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
    let pan = turning_shot();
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
fn a_frame_delivered_twice_hardly_moves() -> anyhow::Result<()> {
    let Some((_turn, gpu, models)) = open_network() else { return Ok(()) };
    let [first, second] = [0, 1].map(noisy_shot);

    let shown = enhance(&gpu, &models, 1.0, &[first, second.clone(), second])?;

    let step = mean_difference(&shown[2], &shown[1]);
    assert!(step < 0.25, "{step} levels");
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
fn a_new_shot_keeps_nothing_of_the_last_one() -> anyhow::Result<()> {
    let Some((_turn, gpu, models)) = open_network() else { return Ok(()) };
    let shot = pattern(CLIP.0, CLIP.1);

    for neural in [nvidia(), Neural { stability: 1.0, ..Default::default() }] {
        let frames = [noisy_shot(0), noisy_shot(1), shot.clone()];
        let after_a_cut = enhance_with(&gpu, &models, neural.clone(), &frames)?;
        let alone = enhance_with(&gpu, &models, neural, slice::from_ref(&shot))?;

        assert!(after_a_cut[2] == alone[0]);
    }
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
        render_until_running(&mut renderer, &gpu, &frame, &target)?;
        renderer.render(&gpu, &frame, &target)?;

        renderer.set_settings(settings(Style::Standard));
        renderer.render(&gpu, &frame, &target)?;

        let alone = enhance_with(&gpu, &models, wanted, slice::from_ref(&shot))?;
        assert!(download(&gpu, &target)? == alone[0]);
    }
    Ok(())
}

#[test]
fn a_pause_of_the_network_empties_its_past() -> anyhow::Result<()> {
    let Some((_turn, gpu, models)) = open_network() else { return Ok(()) };
    let [former, frame] = [0, 1].map(|seed| upload(&gpu, &noisy_shot(seed)));
    let target = create_target(&gpu, CLIP.0, CLIP.1);

    for wanted in [nvidia(), Neural::default()] {
        let settings = |enabled| Settings { neural: Neural { enabled, ..wanted.clone() }, ..neutral() };
        let mut renderer = Renderer::new(&gpu, models.clone(), settings(true), FORMAT)?;
        for _ in 0..2 {
            render_until_running(&mut renderer, &gpu, &former, &target)?;
            renderer.render(&gpu, &frame, &target)?;
            renderer.set_settings(settings(false));
            renderer.render(&gpu, &frame, &target)?;
            renderer.set_settings(settings(true));
        }

        render_until_running(&mut renderer, &gpu, &frame, &target)?;
        let alone = enhance_with(&gpu, &models, wanted, &[noisy_shot(1)])?;
        assert!(download(&gpu, &target)? == alone[0]);
    }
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

fn nvidia() -> Neural {
    Neural { stability_method: StabilityMethod::Nvidia, ..Default::default() }
}

/// Renders `frames` in a row with the network alone, from an empty history, and returns what each of them became.
fn enhance(gpu: &Gpu, models: &[Model], stability: f32, frames: &[Picture]) -> anyhow::Result<Vec<Picture>> {
    enhance_with(gpu, models, Neural { stability, ..Default::default() }, frames)
}

fn enhance_with(gpu: &Gpu, models: &[Model], neural: Neural, frames: &[Picture]) -> anyhow::Result<Vec<Picture>> {
    let settings = Settings { neural, ..neutral() };
    let mut renderer = Renderer::new(gpu, models.to_vec(), settings.clone(), FORMAT)?;
    let target = create_target(gpu, CLIP.0, CLIP.1);

    // Without history while the network is built, or the frames would follow this one.
    let alone = Neural { stability_method: StabilityMethod::Off, ..settings.neural.clone() };
    renderer.set_settings(Settings { neural: alone, ..settings.clone() });
    render_until_running(&mut renderer, gpu, &upload(gpu, &frames[0]), &target)?;
    renderer.set_settings(settings);

    let shown = frames.iter().map(|frame| {
        renderer.render(gpu, &upload(gpu, frame), &target)?;
        download(gpu, &target)
    });
    shown.collect()
}

fn render_until_running(
    renderer: &mut Renderer,
    gpu: &Gpu,
    frame: &wgpu::Texture,
    target: &wgpu::Texture,
) -> anyhow::Result<()> {
    while renderer.neural_state() != Some(EngineState::Running) {
        assert!(!matches!(renderer.neural_state(), Some(EngineState::Unavailable(_))));
        renderer.render(gpu, frame, target)?;
        std::thread::sleep(Duration::from_millis(10));
    }
    Ok(())
}

/// In pixels per frame, to the left. More than the reach of a search around the pixel itself.
const PAN: u32 = 11;

/// A textured wall, seen by a camera that turns.
fn turning_shot() -> Vec<Picture> {
    let wall = |x: u32, y: u32| {
        let (x, y) = (x as f32, y as f32);
        let shape = (x / 9.0).sin() * (y / 7.0).cos() + (x / 31.0 + y / 23.0).sin();
        [(120.0 + 45.0 * shape) as u8; 3]
    };
    (0..12).map(|index| picture_of(|x, y| wall(x + index * PAN, y))).collect()
}

fn difference_along_the_pan(before: &Picture, now: &Picture) -> f32 {
    let rows = before.pixels.chunks(CLIP.0 as usize).zip(now.pixels.chunks(CLIP.0 as usize));
    let pairs = rows.flat_map(|(before, now)| before.iter().skip(PAN as usize).zip(now));
    pairs.map(|(before, now)| f32::from(before[1].abs_diff(now[1]))).sum()
}
