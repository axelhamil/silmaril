//! The fine grading of the color block, in one pass whatever is asked for.

mod cube;
mod curve;

use std::path::Path;

use bytemuck::{Pod, Zeroable};
use silmaril_settings::{Curves, Gray, Lut, LutInput, Mixer, Primaries, Settings, Spline, Tone, Wheels};
use wgpu::util::DeviceExt;

use crate::engine::{BackgroundLoad, EngineState};
use crate::passes::{DrawPass, Passes, bind_buffers, buffers_layout, shader};
use crate::recorder::Recorder;
use crate::targets::WORKING_FORMAT;
use cube::Cube;
use curve::STEPS;

/// Whether the settings ask for something. A look that cannot be read is only known later.
pub(crate) fn has_grade(settings: &Settings) -> bool {
    let Settings { tone, curves, mixer, gray, wheels, primaries, lut, .. } = settings;
    let is_curved = [&curves.all, &curves.luma, &curves.red, &curves.green, &curves.blue]
        .into_iter()
        .any(|curve| !curve.is_neutral());

    is_curved
        || *tone != Tone::default()
        || has_hues(tone, mixer, gray, wheels)
        || *primaries != Primaries::default()
        || has_lut(lut)
}

fn has_hues(tone: &Tone, mixer: &Mixer, gray: &Gray, wheels: &Wheels) -> bool {
    tone.hue != 0.0 || *mixer != Mixer::default() || gray.enabled || *wheels != Wheels::default()
}

fn has_lut(lut: &Lut) -> bool {
    !lut.file.is_empty() && lut.strength > 0.0
}

/// Mirrors `Grade` in `shaders/grade.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniform {
    primaries: [[f32; 4]; 3],
    bands: [[f32; 4]; 8],
    wheels: [[f32; 4]; 4],
    lut_low: [f32; 4],
    lut_scale: [f32; 4],
    exposure: f32,
    black_point: f32,
    point_gain: f32,
    tint: f32,
    hue: f32,
    shadow_tint: f32,
    pivot: f32,
    softness: f32,
    is_gray: u32,
    has_hues: u32,
    lut_strength: f32,
    lut_size: u32,
    lut_input: u32,
    unused: [u32; 3],
}

/// Made when it is first used.
pub(crate) struct Grading {
    pass: DrawPass,
    layout: wgpu::BindGroupLayout,
    look: Look,
    bound: Option<(Settings, wgpu::BindGroup)>,
}

/// The file of the settings, read on a thread of its own.
struct Look {
    file: String,
    load: Option<BackgroundLoad<Cube>>,
    state: EngineState,
    /// Without its levels, once they are in `buffer`.
    cube: Option<Cube>,
    buffer: Option<wgpu::Buffer>,
}

impl Grading {
    pub fn new(device: &wgpu::Device, passes: &Passes) -> Self {
        let layout = buffers_layout(device, wgpu::ShaderStages::FRAGMENT, &[true, true]);
        let pass = passes.create_draw(device, "fine_grade", shader!("grade"), WORKING_FORMAT, &[&layout]);
        Self { pass, layout, look: Look::none(), bound: None }
    }

    /// Where the look of the file stands. `None` when the settings ask for none.
    pub fn look_state(&self) -> Option<EngineState> {
        (!self.look.file.is_empty()).then(|| self.look.state.clone())
    }

    /// Follows the settings. Nothing is worked out again while they stay the same.
    pub fn follow(&mut self, device: &wgpu::Device, settings: &Settings) {
        let has_new_look = self.look.follow(device, &settings.lut);
        let is_bound = self.bound.as_ref().is_some_and(|(bound, _)| is_same_grade(bound, settings));
        if is_bound && !has_new_look {
            return;
        }

        let uniform = uniform(settings, self.look.cube.as_ref());
        let curves = bake(&settings.tone, &settings.curves);
        let mut bytes = bytemuck::bytes_of(&uniform).to_vec();
        bytes.extend_from_slice(bytemuck::cast_slice(&curves));
        let params = buffer(device, "grade", &bytes);
        let none = buffer(device, "no look", &[0; 16]);
        let levels = self.look.buffer.as_ref().unwrap_or(&none);
        self.bound = Some((settings.clone(), bind_buffers(device, &self.layout, &[&params, levels])));
    }

    /// Only after [`Self::follow`].
    pub fn record(&self, recorder: &mut Recorder<'_>, picture: &wgpu::TextureView, output: &wgpu::TextureView) {
        if let Some((_, buffers)) = &self.bound {
            recorder.draw(&self.pass, picture, picture, output, &[buffers]);
        }
    }
}

impl Look {
    fn none() -> Self {
        Self { file: String::new(), load: None, state: EngineState::Running, cube: None, buffer: None }
    }

    /// Whether another look is there, or gone.
    fn follow(&mut self, device: &wgpu::Device, lut: &Lut) -> bool {
        let is_busy = self.load.as_ref().is_some_and(BackgroundLoad::is_busy);
        // A load is never dropped before it is over: the frame would wait for it.
        if self.file != lut.file && !is_busy {
            let path = lut.file.clone();
            *self = Self { file: lut.file.clone(), ..Self::none() };
            if !path.is_empty() {
                self.state = EngineState::Loading;
                match BackgroundLoad::start("look", move || Cube::read(Path::new(&path))) {
                    Ok(load) => self.load = Some(load),
                    Err(error) => self.state = EngineState::Unavailable(error.to_string()),
                }
            }
            return true;
        }

        let Some(loaded) = self.load.as_mut().and_then(BackgroundLoad::take) else { return false };
        self.load = None;
        match loaded {
            Ok(mut cube) => {
                self.buffer = Some(buffer(device, "look", bytemuck::cast_slice(&std::mem::take(&mut cube.levels))));
                self.cube = Some(cube);
                self.state = EngineState::Running;
            }
            Err(error) => {
                log::warn!("the look {} is left out: {error:#}", self.file);
                self.state = EngineState::Unavailable(error.to_string());
            }
        }
        true
    }
}

fn is_same_grade(one: &Settings, other: &Settings) -> bool {
    let parts = |settings: &Settings| {
        let Settings { tone, curves, mixer, gray, wheels, primaries, lut, .. } = settings.clone();
        (tone, curves, mixer, gray, wheels, primaries, lut)
    };
    parts(one) == parts(other)
}

fn buffer(device: &wgpu::Device, label: &str, contents: &[u8]) -> wgpu::Buffer {
    let usage = wgpu::BufferUsages::STORAGE;
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents, usage })
}

/// The light, then red, green and blue, for each step.
fn bake(tone: &Tone, curves: &Curves) -> Vec<[f32; 4]> {
    let light = curve::light(tone, &curves.luma);
    let [all, red, green, blue] =
        [&curves.all, &curves.red, &curves.green, &curves.blue].map(|curve| Spline::new(curve.points().to_vec()));

    (0..STEPS)
        .map(|step| {
            let value = step as f32 / (STEPS - 1) as f32;
            let shared = all.at(value);
            [light(value), red.at(shared), green.at(shared), blue.at(shared)]
        })
        .collect()
}

fn uniform(settings: &Settings, cube: Option<&Cube>) -> Uniform {
    let Settings { tone, mixer, gray, wheels, primaries, lut, .. } = settings;
    let (low, scale) = cube.map_or(([0.0; 3], [1.0; 3]), |cube| {
        (cube.low, std::array::from_fn(|index| 1.0 / (cube.high[index] - cube.low[index])))
    });

    Uniform {
        primaries: primary_rows(primaries).map(|[red, green, blue]| [red, green, blue, 0.0]),
        bands: bands(mixer, gray),
        wheels: wheel_colors(wheels),
        lut_low: [low[0], low[1], low[2], 0.0],
        lut_scale: [scale[0], scale[1], scale[2], 0.0],
        exposure: tone.exposure.exp2(),
        black_point: tone.black_point,
        point_gain: 1.0 / (1.0 - tone.black_point - tone.white_point),
        tint: tone.tint,
        hue: tone.hue / 360.0,
        shadow_tint: 2.0 * primaries.shadow_tint,
        pivot: 0.5 - 0.3 * wheels.balance,
        softness: 0.05 + 0.4 * wheels.blending,
        is_gray: u32::from(gray.enabled),
        has_hues: u32::from(has_hues(tone, mixer, gray, wheels)),
        lut_strength: lut.strength,
        lut_size: cube.filter(|_| has_lut(lut)).map_or(0, |cube| cube.size as u32),
        lut_input: match lut.input {
            LutInput::Srgb => 0,
            LutInput::Cineon => 1,
            LutInput::Pq => 2,
        },
        unused: [0; 3],
    }
}

/// A hue moves by a twelfth of a turn at most, up to the range beside it.
fn bands(mixer: &Mixer, gray: &Gray) -> [[f32; 4]; 8] {
    let Mixer { red_hue, orange_hue, yellow_hue, green_hue, aqua_hue, blue_hue, purple_hue, magenta_hue, .. } = *mixer;
    let hues = [red_hue, orange_hue, yellow_hue, green_hue, aqua_hue, blue_hue, purple_hue, magenta_hue];
    let saturations = [
        mixer.red_saturation,
        mixer.orange_saturation,
        mixer.yellow_saturation,
        mixer.green_saturation,
        mixer.aqua_saturation,
        mixer.blue_saturation,
        mixer.purple_saturation,
        mixer.magenta_saturation,
    ];
    let lights = [
        mixer.red_light,
        mixer.orange_light,
        mixer.yellow_light,
        mixer.green_light,
        mixer.aqua_light,
        mixer.blue_light,
        mixer.purple_light,
        mixer.magenta_light,
    ];
    let grays = [gray.red, gray.orange, gray.yellow, gray.green, gray.aqua, gray.blue, gray.purple, gray.magenta];

    std::array::from_fn(|index| [hues[index] / 12.0, saturations[index], lights[index], grays[index]])
}

fn wheel_colors(wheels: &Wheels) -> [[f32; 4]; 4] {
    [
        (wheels.shadows_hue, wheels.shadows_saturation, wheels.shadows_light),
        (wheels.midtones_hue, wheels.midtones_saturation, wheels.midtones_light),
        (wheels.highlights_hue, wheels.highlights_saturation, wheels.highlights_light),
        (wheels.global_hue, wheels.global_saturation, wheels.global_light),
    ]
    .map(|(hue, saturation, light)| {
        let [a, b] = direction_of(hue);
        [0.12 * saturation * a, 0.12 * saturation * b, 0.2 * light, 0.0]
    })
}

/// Where a hue of the color wheel everyone knows, with red at 0, lies in OKLab.
fn direction_of(degrees: f32) -> [f32; 2] {
    let level = |offset: f32| {
        let place = (degrees / 60.0 + offset).rem_euclid(6.0);
        (2.0 - (place - 3.0).abs()).clamp(0.0, 1.0)
    };
    let [red, green, blue] = [level(3.0), level(1.0), level(5.0)].map(|level: f32| level.powf(2.2));
    let cones = [
        0.412_221_46 * red + 0.536_332_55 * green + 0.051_445_995 * blue,
        0.211_903_5 * red + 0.680_699_5 * green + 0.107_396_96 * blue,
        0.088_302_46 * red + 0.281_718_85 * green + 0.629_978_7 * blue,
    ]
    .map(f32::cbrt);
    let a = 1.977_998_5 * cones[0] - 2.428_592_2 * cones[1] + 0.450_593_7 * cones[2];
    let b = 0.025_904_037 * cones[0] + 0.782_771_77 * cones[1] - 0.808_675_77 * cones[2];
    let length = a.hypot(b).max(1e-6);
    [a / length, b / length]
}

/// Each primary turns towards one of its neighbours and moves away from grey or closer. White stays white.
fn primary_rows(primaries: &Primaries) -> [[f32; 3]; 3] {
    let Primaries { red_hue, red_saturation, green_hue, green_saturation, blue_hue, blue_saturation, .. } = *primaries;
    let moves = [(red_hue, red_saturation), (green_hue, green_saturation), (blue_hue, blue_saturation)];
    let columns: [[f32; 3]; 3] = std::array::from_fn(|index| {
        let (hue, saturation) = moves[index];
        let neighbour = if hue > 0.0 { (index + 1) % 3 } else { (index + 2) % 3 };
        let mut column = [0.0; 3];
        column[index] = 1.0 - 0.3 * hue.abs();
        column[neighbour] += 0.3 * hue.abs();
        column.map(|part| 1.0 / 3.0 + (part - 1.0 / 3.0) * (1.0 + 0.5 * saturation))
    });

    std::array::from_fn(|row| {
        let parts = columns.map(|column| column[row]);
        let sum: f32 = parts.iter().sum();
        parts.map(|part| part / sum)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neutral_primaries_leave_every_color_and_the_others_leave_white() {
        assert_eq!(primary_rows(&Primaries::default()), [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);

        let moved = Primaries { red_hue: 1.0, green_saturation: -1.0, blue_saturation: 1.0, ..Primaries::default() };
        for row in primary_rows(&moved) {
            assert!((row.iter().sum::<f32>() - 1.0).abs() < 1e-5);
        }
    }

    #[test]
    fn the_hues_of_the_wheels_go_from_red_to_green_to_blue() {
        let [red, green, blue] = [0.0, 120.0, 240.0].map(direction_of);

        assert!(red[0] > 0.8 && green[0] < -0.7 && blue[1] < -0.9, "{red:?} {green:?} {blue:?}");
    }
}
