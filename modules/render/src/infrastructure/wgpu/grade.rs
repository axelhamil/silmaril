//! The color step, in one pass whatever is asked for. The curves are worked out once for each change of the settings.

use std::path::Path;

use bytemuck::{Pod, Zeroable};
use silmaril_settings::{Color, Curves, Lut, LutInput, Mixer, Primaries, Settings, Spline, Tone, Wheels};
use wgpu::util::DeviceExt;

use super::engine::{BackgroundLoad, EngineState};
use super::passes::{DrawPass, Passes, bind_buffers, buffers_layout, shader};
use super::recorder::Recorder;
use super::targets::WORKING_FORMAT;
use crate::domain::grade::cube::Cube;
use crate::domain::grade::matrix::{self, Matrix};
use crate::domain::grade::{primary, tone};

/// How many steps a curve is cut into, as in the shader.
const STEPS: usize = 1024;
/// And the circle of the hues.
const HUES: usize = 360;

/// Whether the settings ask for something. A LUT that cannot be read is only known later.
pub(crate) fn has_grade(settings: &Settings) -> bool {
    let Settings { color, tone, curves, mixer, wheels, primaries, lut, .. } = settings;

    *color != Color::default()
        || *tone != Tone::default()
        || *curves != Curves::default()
        || *mixer != Mixer::default()
        || *wheels != Wheels::default()
        || *primaries != Primaries::default()
        || has_lut(lut)
}

fn has_lut(lut: &Lut) -> bool {
    !lut.file.is_empty() && lut.strength > 0.0
}

/// Mirrors `Grade` in `shaders/grade.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniform {
    light: [[f32; 4]; 3],
    turn: [[f32; 4]; 3],
    lut_low: [f32; 4],
    lut_scale: [f32; 4],
    saturation: f32,
    vibrance: f32,
    has_hues: u32,
    lut_strength: f32,
    lut_size: u32,
    lut_input: u32,
    unused: [u32; 2],
}

/// Made when it is first used.
pub(crate) struct Grading {
    pass: DrawPass,
    layout: wgpu::BindGroupLayout,
    file: LutFile,
    bound: Option<(Settings, wgpu::BindGroup)>,
}

/// The file of the settings, read on a thread of its own.
struct LutFile {
    path: String,
    load: Option<BackgroundLoad<Cube>>,
    state: EngineState,
    /// Without its levels, once they are in `buffer`.
    cube: Option<Cube>,
    buffer: Option<wgpu::Buffer>,
}

impl Grading {
    pub fn new(device: &wgpu::Device, passes: &Passes) -> Self {
        let layout = buffers_layout(device, wgpu::ShaderStages::FRAGMENT, &[true, true]);
        let pass = passes.create_draw(device, "color", shader!("grade"), WORKING_FORMAT, &[&layout]);
        Self { pass, layout, file: LutFile::none(), bound: None }
    }

    /// Where the LUT of the file stands. `None` when the settings ask for none.
    pub fn lut_state(&self) -> Option<EngineState> {
        (!self.file.path.is_empty()).then(|| self.file.state.clone())
    }

    /// Follows the settings. Nothing is worked out again while they stay the same.
    pub fn follow(&mut self, device: &wgpu::Device, settings: &Settings) {
        let has_new_lut = self.file.follow(device, &settings.lut);
        let is_bound = self.bound.as_ref().is_some_and(|(bound, _)| is_same_grade(bound, settings));
        if is_bound && !has_new_lut {
            return;
        }

        let uniform = uniform(settings, self.file.cube.as_ref());
        let curves = bake_channels(settings);
        let hues = bake_hues(&settings.mixer);
        let mut bytes = bytemuck::bytes_of(&uniform).to_vec();
        bytes.extend_from_slice(bytemuck::cast_slice(&curves));
        bytes.extend_from_slice(bytemuck::cast_slice(&hues));
        let params = buffer(device, "grade", &bytes);
        let none = buffer(device, "no LUT", &[0; 16]);
        let levels = self.file.buffer.as_ref().unwrap_or(&none);
        self.bound = Some((settings.clone(), bind_buffers(device, &self.layout, &[&params, levels])));
    }

    /// Only after [`Self::follow`].
    pub fn record(&self, recorder: &mut Recorder<'_>, picture: &wgpu::TextureView, output: &wgpu::TextureView) {
        if let Some((_, buffers)) = &self.bound {
            recorder.draw(&self.pass, picture, picture, output, &[buffers]);
        }
    }
}

impl LutFile {
    fn none() -> Self {
        Self { path: String::new(), load: None, state: EngineState::Running, cube: None, buffer: None }
    }

    /// Whether another LUT is there, or gone.
    fn follow(&mut self, device: &wgpu::Device, lut: &Lut) -> bool {
        let is_busy = self.load.as_ref().is_some_and(BackgroundLoad::is_busy);
        // A load is never dropped before it is over: the frame would wait for it.
        if self.path != lut.file && !is_busy {
            *self = Self::open(&lut.file);
            return true;
        }

        let Some(loaded) = self.load.as_mut().and_then(BackgroundLoad::take) else { return false };
        self.load = None;
        self.receive(device, loaded);
        true
    }

    fn open(file: &str) -> Self {
        let opened = Self { path: file.to_owned(), ..Self::none() };
        if file.is_empty() {
            return opened;
        }

        let path = file.to_owned();
        match BackgroundLoad::start("lut", move || Cube::read(Path::new(&path))) {
            Ok(load) => Self { load: Some(load), state: EngineState::Loading, ..opened },
            Err(error) => Self { state: EngineState::Unavailable(error.to_string()), ..opened },
        }
    }

    fn receive(&mut self, device: &wgpu::Device, loaded: anyhow::Result<Cube>) {
        match loaded {
            Ok(mut cube) => {
                let levels = std::mem::take(&mut cube.levels);
                self.buffer = Some(buffer(device, "lut", bytemuck::cast_slice(&levels)));
                self.cube = Some(cube);
                self.state = EngineState::Running;
            }
            Err(error) => {
                log::warn!("the LUT {} is left out: {error:#}", self.path);
                self.state = EngineState::Unavailable(error.to_string());
            }
        }
    }
}

fn is_same_grade(one: &Settings, other: &Settings) -> bool {
    let parts = |settings: &Settings| {
        let Settings { color, tone, curves, mixer, wheels, primaries, lut, .. } = settings.clone();
        (color, tone, curves, mixer, wheels, primaries, lut)
    };
    parts(one) == parts(other)
}

fn buffer(device: &wgpu::Device, label: &str, contents: &[u8]) -> wgpu::Buffer {
    let usage = wgpu::BufferUsages::STORAGE;
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents, usage })
}

/// Red, green and blue on their own, then the light, for each step.
fn bake_channels(settings: &Settings) -> Vec<[f32; 4]> {
    let Settings { color, tone, curves, wheels, .. } = settings;
    let levels = levels(tone);
    let primary = primaries(color.brightness, wheels).map(primary::curve);
    let shape = tone::curve(tone::Amounts {
        highlights: 1.0 + 0.8 * tone.highlights,
        whites: 1.0 + 0.9 * tone.whites,
        shadows: 1.0 + 0.8 * color.shadows,
        blacks: 1.0 + 0.9 * tone.blacks,
        contrast: 1.0 + 0.99 * color.contrast,
    });
    let [all, luma, red, green, blue] = [&curves.all, &curves.luma, &curves.red, &curves.green, &curves.blue]
        .map(|curve| Spline::new(curve.points().to_vec()));
    let channel = |value: f32, index: usize, own: &Spline| {
        let shaped = shape(primary[index](levels(value))).clamp(0.0, 1.0);
        own.at(all.at(shaped))
    };

    (0..STEPS)
        .map(|step| {
            let value = step as f32 / (STEPS - 1) as f32;
            [channel(value, 0, &red), channel(value, 1, &green), channel(value, 2, &blue), luma.at(value)]
        })
        .collect()
}

/// Stretches what is between the two points to the whole range, as every levels tool.
fn levels(tone: &Tone) -> impl Fn(f32) -> f32 + use<> {
    let (black, range) = (tone.black_point, 1.0 - tone.black_point - tone.white_point);
    move |value| ((value - black) / range).clamp(0.0, 1.0)
}

/// Shadows, mid tones, highlights and everything are the lift, gamma, gain and offset of each channel.
fn primaries(brightness: f32, wheels: &Wheels) -> [primary::Amounts; 3] {
    let shadows = wheel(wheels.shadows_hue, wheels.shadows_saturation, wheels.shadows_light);
    let midtones = wheel(wheels.midtones_hue, wheels.midtones_saturation, wheels.midtones_light);
    let highlights = wheel(wheels.highlights_hue, wheels.highlights_saturation, wheels.highlights_light);
    let global = wheel(wheels.global_hue, wheels.global_saturation, wheels.global_light);

    std::array::from_fn(|index| primary::Amounts {
        lift: 0.2 * shadows[index],
        gamma: (brightness + midtones[index]).exp2(),
        gain: (0.5 * highlights[index]).exp2(),
        offset: 0.2 * global[index],
    })
}

/// The color of the HSV circle at `degrees`, without its mean, so that it tints and leaves the light to `light`.
fn wheel(degrees: f32, saturation: f32, light: f32) -> [f32; 3] {
    let level = |offset: f32| {
        let place = (degrees / 60.0 + offset).rem_euclid(6.0);
        (2.0 - (place - 3.0).abs()).clamp(0.0, 1.0)
    };
    let levels = [level(3.0), level(1.0), level(5.0)];
    let mean = levels.iter().sum::<f32>() / 3.0;
    levels.map(|level| light + saturation * (level - mean))
}

/// For each step around the circle, how far the hue moves, then the gains of the saturation and of the light.
///
/// The amounts of the mixer make the hue curves of OpenColorIO, on whose circle magenta is at 0.
fn bake_hues(mixer: &Mixer) -> Vec<[f32; 4]> {
    let [hues, saturations, lights] = ranges(mixer).map(|amounts| around(&amounts));

    (0..HUES)
        .map(|step| {
            let place = step as f32 / HUES as f32;
            // Up to the range beside it.
            [hues.at(place) / 12.0, 1.0 + saturations.at(place), 1.0 + lights.at(place), 0.0]
        })
        .collect()
}

/// From red to magenta: hue, saturation and light.
fn ranges(mixer: &Mixer) -> [[f32; 8]; 3] {
    let Mixer { red_hue, orange_hue, yellow_hue, green_hue, aqua_hue, blue_hue, purple_hue, magenta_hue, .. } = *mixer;
    [
        [red_hue, orange_hue, yellow_hue, green_hue, aqua_hue, blue_hue, purple_hue, magenta_hue],
        [
            mixer.red_saturation,
            mixer.orange_saturation,
            mixer.yellow_saturation,
            mixer.green_saturation,
            mixer.aqua_saturation,
            mixer.blue_saturation,
            mixer.purple_saturation,
            mixer.magenta_saturation,
        ],
        [
            mixer.red_light,
            mixer.orange_light,
            mixer.yellow_light,
            mixer.green_light,
            mixer.aqua_light,
            mixer.blue_light,
            mixer.purple_light,
            mixer.magenta_light,
        ],
    ]
}

/// Through the amount of each range, and the same after a whole turn.
fn around(amounts: &[f32; 8]) -> Spline {
    const PLACES: [f32; 8] = [2.0, 3.0, 4.0, 6.0, 8.0, 10.0, 11.0, 12.0];
    let turn = |start: f32| PLACES.iter().zip(amounts).map(move |(place, amount)| [start + place / 12.0, *amount]);
    Spline::new([-1.0, 0.0, 1.0].into_iter().flat_map(turn).collect())
}

fn uniform(settings: &Settings, cube: Option<&Cube>) -> Uniform {
    let Settings { color, tone, curves, mixer, primaries, lut, .. } = settings;
    let (low, scale) = cube.map_or(([0.0; 3], [1.0; 3]), |cube| {
        (cube.low, std::array::from_fn(|index| 1.0 / (cube.high[index] - cube.low[index])))
    });
    let rows = |matrix: Matrix| matrix.map(|[red, green, blue]| [red, green, blue, 0.0]);

    Uniform {
        light: rows(matrix::light(color.warmth, tone, primaries)),
        turn: rows(matrix::hue_turn(tone.hue)),
        lut_low: [low[0], low[1], low[2], 0.0],
        lut_scale: [scale[0], scale[1], scale[2], 0.0],
        saturation: 1.0 + color.saturation,
        vibrance: color.vibrance,
        has_hues: u32::from(*mixer != Mixer::default() || !curves.luma.is_neutral()),
        lut_strength: lut.strength,
        lut_size: cube.filter(|_| has_lut(lut)).map_or(0, |cube| cube.size as u32),
        lut_input: match lut.input {
            LutInput::Srgb => 0,
            LutInput::Cineon => 1,
            LutInput::Pq => 2,
        },
        unused: [0; 2],
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// What an original implementation gives for some amounts, written by `tooling/references/grade.py`.
    pub fn references(text: &str) -> impl Iterator<Item = (Vec<f32>, Vec<f32>)> {
        let numbers = |text: &str| text.split_whitespace().map(|number| number.parse().expect("a number")).collect();
        text.lines().map(move |line| {
            let (amounts, expected) = line.split_once(" : ").expect("amounts, then results");
            (numbers(amounts), numbers(expected))
        })
    }

    fn assert_follows(curve: impl Fn(f32) -> f32, expected: &[f32], about: &[f32]) {
        for (step, expected) in expected.iter().enumerate() {
            let light = step as f32 / 20.0;
            let result = curve(light);
            assert!((result - expected).abs() < 2e-4, "{about:?} at {light}: {result} for {expected}");
        }
    }

    #[test]
    fn the_tone_curve_is_that_of_opencolorio() {
        for (amounts, expected) in references(include_str!("../../../tests/references/tone.txt")) {
            let [highlights, whites, shadows, blacks, contrast] = amounts[..] else { panic!("5 amounts") };

            let curve = tone::curve(tone::Amounts { highlights, whites, shadows, blacks, contrast });

            assert_follows(curve, &expected, &amounts);
        }
    }

    #[test]
    fn lift_gamma_and_gain_are_those_of_opencolorio() {
        for (amounts, expected) in references(include_str!("../../../tests/references/primary.txt")) {
            let [lift, gamma, gain, offset] = amounts[..] else { panic!("4 amounts") };

            let curve = primary::curve(primary::Amounts { lift, gamma, gain, offset });

            assert_follows(|light| curve(light).clamp(0.0, 1.0), &expected, &amounts);
        }
    }

    #[test]
    fn a_free_curve_is_that_of_scipy() {
        for (points, expected) in references(include_str!("../../../tests/references/pchip.txt")) {
            let spline = Spline::new(points.as_chunks::<2>().0.to_vec());

            assert_follows(|light| spline.at(light), &expected, &points);
        }
    }

    #[test]
    fn a_wheel_tints_without_changing_the_mean() {
        let [red, green, blue] = [0.0, 120.0, 240.0].map(|degrees| wheel(degrees, 1.0, 0.0));

        assert!(red[0] > red[1] && green[1] > green[2] && blue[2] > blue[0], "{red:?} {green:?} {blue:?}");
        assert!([red, green, blue].iter().all(|tint| tint.iter().sum::<f32>().abs() < 1e-5));
    }
}
