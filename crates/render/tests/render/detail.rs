use silmaril_settings::{Detail, Settings, SourceHeight};

use crate::support::differences::{largest_difference, mean_difference};
use crate::support::drawing::{neutral, render};
use crate::support::gpu::open_gpu;
use crate::support::shots::{flat, picture_of, square_at};
use crate::support::transfer::Picture;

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

/// Slanted, so that its edge is a staircase of whole pixels.
fn slanted() -> Picture {
    picture_of(|x, y| if x > 60 + y / 5 { [220; 3] } else { [30; 3] })
}
