use std::path::Path;
use std::time::{Duration, Instant};

use silmaril_render::{EngineState, Renderer};
use silmaril_settings::{Lut, LutInput, Mixer, Primaries, Settings};

use crate::support::differences::{largest_difference, mean_difference};
use crate::support::drawing::{neutral, render};
use crate::support::gpu::open_gpu;
use crate::support::shots::{colorful, flat};
use crate::support::transfer::{FORMAT, Picture, create_target, download, upload};

/// The expected colors come from the hue curves of OpenColorIO, written by `tooling/references/grade.py`.
#[test]
fn the_mixer_turns_hues_as_opencolorio_does() -> anyhow::Result<()> {
    let Some(gpu) = open_gpu() else { return Ok(()) };

    for line in include_str!("../references/hues.txt").lines() {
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
    let draw = |file: &Path, input, strength| {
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
