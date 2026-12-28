use silmaril_settings::{Color, Compare, Detail, OutputSize, Settings, SourceHeight, Upscaler};

use crate::support::differences::largest_difference;
use crate::support::drawing::{neutral, render};
use crate::support::gpu::open_gpu;
use crate::support::shots::pattern;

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

const BLACK: [u8; 4] = [0, 0, 0, 255];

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

fn gray() -> Color {
    Color { saturation: -1.0, ..Default::default() }
}

fn is_gray(pixel: &[u8; 4]) -> bool {
    pixel[0].abs_diff(pixel[1]) <= 1 && pixel[1].abs_diff(pixel[2]) <= 1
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
