use std::path::PathBuf;
use std::time::Duration;

use silmaril_render::{EngineState, Gpu, Renderer};
use silmaril_settings::{Detail, Settings, Upscaler};

use crate::support::differences::largest_difference;
use crate::support::drawing::{neutral, render};
use crate::support::gpu::open_gpu;
use crate::support::shots::pattern;
use crate::support::transfer::{FORMAT, Picture, create_target, download, upload};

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

fn restoring() -> Settings {
    Settings { detail: Detail { restore: true, ..neutral().detail }, ..neutral() }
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
