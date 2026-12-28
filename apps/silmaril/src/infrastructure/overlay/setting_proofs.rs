//! Every setting does something: moved from its default on a renderer that already runs, it changes the picture. A
//! setting added to the catalog without its proof does not compile.
//!
//! Pictures need a GPU. Those of DLSS 5 also need `SILMARIL_MODELS`, the folder of the imported networks, and those of
//! RTX Video `SILMARIL_RTX_VIDEO`, the folder of its package. What is missing is skipped.

use std::{
    io::Write,
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};

use silmaril_neural::model;
use silmaril_render::{Download, Gpu, Renderer};
use silmaril_settings::{
    Preset, PresetName, SettingKey, Settings, SettingsRepository, SourceHeight, Step, TomlSettings, Upscaler,
    picture_changes,
};

use super::snapshot;
use crate::domain::{machine::Machine, pacing::frame_pacer::FramePacer, session::no_effect};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// What an eye can tell from nothing, in levels out of 255 on the pixel that changes the most.
const VISIBLE: u8 = 3;

/// Where the change of a setting shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shows {
    Picture,
    /// Only on several frames that move.
    Motion,
    /// Each frame differs from the last one: both pictures are the first of a renderer.
    FirstFrame,
    /// In the rate of the frames.
    Rate,
    /// In what the overlay is started with, in what the panel gives to copy or in what it asks GitHub. Each has a test of its own there.
    Elsewhere,
}

struct Proof {
    /// The value it is moved to.
    to: &'static str,
    /// What it needs to show, on top of a picture nothing touches.
    under: &'static [(SettingKey, &'static str)],
    shows: Shows,
}

fn proof(key: SettingKey) -> Proof {
    use SettingKey as Key;
    use Shows::{Elsewhere, FirstFrame, Motion, Picture, Rate};

    const SPLIT: (SettingKey, &str) = (SettingKey::CompareEnabled, "on");
    const COLORED: (SettingKey, &str) = (SettingKey::Saturation, "-1");
    const NEURAL: (SettingKey, &str) = (SettingKey::NeuralEnabled, "on");
    const TWICE: (SettingKey, &str) = (SettingKey::Passes, "2");
    const APART: (SettingKey, &str) = (SettingKey::RepeatCustom, "on");
    const REPEATED: &[(SettingKey, &str)] = &[NEURAL, TWICE, APART];
    const FREE_COLORS: (SettingKey, &str) = (SettingKey::KeepColors, "0");
    const GRAINY: &[(SettingKey, &str)] = &[(SettingKey::Grain, "1")];
    const LOOK: &[(SettingKey, &str)] = &[(SettingKey::LutFile, "a file")];

    let (to, under, shows): (_, &'static [_], _) = match key {
        Key::Enabled => ("off", &[COLORED], Picture),
        Key::CompareEnabled => ("on", &[COLORED], Picture),
        Key::ComparePosition => ("0.2", &[COLORED, SPLIT], Picture),
        Key::Order => ("color,sharpness,upscale", &[(Key::Sharpness, "1")], Picture),
        Key::SourceHeight => ("360", &[], Picture),
        Key::SourceRange => ("limited", &[], Picture),
        Key::FrameLimit => ("30", &[], Rate),
        Key::EdgeSmoothing => ("1", &[], Picture),
        Key::EdgeThreshold => ("0.3", &[(Key::EdgeSmoothing, "1")], Picture),
        Key::Restore => ("on", &[], Picture),
        Key::NeuralEnabled => ("on", &[], Picture),
        Key::Network => ("full", &[NEURAL], Picture),
        Key::Style => ("bold", &[NEURAL], Picture),
        Key::Intensity => ("1.5", &[NEURAL], Picture),
        Key::KeepColors => ("0", &[NEURAL], Picture),
        Key::StabilityMethod => ("nvidia", &[NEURAL], Motion),
        Key::Stability => ("1", &[NEURAL], Motion),
        Key::StabilityTolerance => ("0", &[NEURAL, (Key::Stability, "1")], Motion),
        Key::MotionSearch => ("off", &[NEURAL, (Key::Stability, "1")], Motion),
        Key::Light => ("0", &[NEURAL], Picture),
        Key::Texture => ("0", &[NEURAL], Picture),
        Key::SkinTexture => ("0", &[NEURAL], Picture),
        Key::SizeLimit => ("source", &[NEURAL], Picture),
        Key::WorkScale => ("0.5", &[NEURAL], Picture),
        Key::Passes => ("2", &[NEURAL], Picture),
        Key::ChangeLighten | Key::ChangeDarken => ("0", &[NEURAL], Picture),
        Key::ChangeChroma => ("0", &[NEURAL, FREE_COLORS], Picture),
        Key::RepeatCustom => ("on", &[NEURAL, TWICE, (Key::RepeatLight, "-1")], Picture),
        Key::RepeatStyle => ("bold", REPEATED, Picture),
        Key::RepeatLight => ("-1", REPEATED, Picture),
        Key::RepeatTexture | Key::RepeatSkinTexture => ("0", REPEATED, Picture),
        Key::Deband => ("1", &[], Picture),
        Key::DebandRange => ("3", &[(Key::Deband, "1")], Picture),
        Key::Upscaler => ("bilinear", &[], Picture),
        Key::RtxVideoQuality => ("low", &[(Key::Upscaler, "rtx-video")], Picture),
        Key::OutputSize => ("1080", &[], Picture),
        Key::Sharpness => ("0.35", &[], Picture),
        Key::Brightness | Key::Contrast | Key::Vibrance | Key::Warmth | Key::Shadows => ("0.2", &[], Picture),
        Key::Saturation => ("0.2", &[], Picture),
        Key::Highlights | Key::Whites | Key::Blacks | Key::Tint => ("0.2", &[], Picture),
        Key::BlackPoint | Key::WhitePoint => ("0.05", &[], Picture),
        Key::Exposure => ("0.3", &[], Picture),
        Key::Hue => ("10", &[], Picture),
        Key::CurveLuma | Key::CurveAll | Key::CurveRed | Key::CurveGreen | Key::CurveBlue => {
            ("0 0, 0.5 0.6, 1 1", &[], Picture)
        }
        Key::MixerRedHue
        | Key::MixerOrangeHue
        | Key::MixerYellowHue
        | Key::MixerGreenHue
        | Key::MixerAquaHue
        | Key::MixerBlueHue
        | Key::MixerPurpleHue
        | Key::MixerMagentaHue
        | Key::MixerRedSaturation
        | Key::MixerOrangeSaturation
        | Key::MixerYellowSaturation
        | Key::MixerGreenSaturation
        | Key::MixerAquaSaturation
        | Key::MixerBlueSaturation
        | Key::MixerPurpleSaturation
        | Key::MixerMagentaSaturation
        | Key::MixerRedLight
        | Key::MixerOrangeLight
        | Key::MixerYellowLight
        | Key::MixerGreenLight
        | Key::MixerAquaLight
        | Key::MixerBlueLight
        | Key::MixerPurpleLight
        | Key::MixerMagentaLight => ("-0.5", &[], Picture),
        Key::WheelShadowsHue => ("180", &[(Key::WheelShadowsSaturation, "0.5")], Picture),
        Key::WheelMidtonesHue => ("180", &[(Key::WheelMidtonesSaturation, "0.5")], Picture),
        Key::WheelHighlightsHue => ("180", &[(Key::WheelHighlightsSaturation, "0.5")], Picture),
        Key::WheelGlobalHue => ("180", &[(Key::WheelGlobalSaturation, "0.5")], Picture),
        Key::WheelShadowsSaturation
        | Key::WheelMidtonesSaturation
        | Key::WheelHighlightsSaturation
        | Key::WheelGlobalSaturation
        | Key::WheelShadowsLight
        | Key::WheelMidtonesLight
        | Key::WheelHighlightsLight
        | Key::WheelGlobalLight => ("0.3", &[], Picture),
        Key::PrimaryRedHue
        | Key::PrimaryRedSaturation
        | Key::PrimaryGreenHue
        | Key::PrimaryGreenSaturation
        | Key::PrimaryBlueHue
        | Key::PrimaryBlueSaturation => ("0.3", &[], Picture),
        Key::LutFile => ("a file", &[], Picture),
        Key::LutStrength => ("0.5", LOOK, Picture),
        Key::LutInput => ("cineon", LOOK, Picture),
        Key::Grain => ("0.2", &[], FirstFrame),
        Key::GrainSize => ("3", GRAINY, FirstFrame),
        Key::GrainColor => ("1", GRAINY, FirstFrame),
        Key::Vignette => ("0.3", &[], Picture),
        Key::ShowStats => ("on", &[], Picture),
        Key::GraphicsCard => ("RTX 5070", &[], Elsewhere),
        Key::CheckUpdates => ("off", &[], Elsewhere),
        Key::ShortcutStart
        | Key::ShortcutCompare
        | Key::ShortcutNextPreset
        | Key::ShortcutNeural
        | Key::ShortcutScreenshot => ("SUPER + F1", &[], Elsewhere),
    };

    Proof { to, under, shows }
}

/// Every step off, on a video whose height is known.
fn untouched() -> Settings {
    let mut settings =
        Settings { source_height: SourceHeight::Capture, upscaler: Upscaler::Fsr, ..Settings::default() };
    settings.neural.enabled = false;
    settings.neural.intensity = 1.0;
    settings.neural.stability = 0.0;
    settings.detail.sharpness = 0.0;
    settings.detail.restore = false;

    settings
}

fn write(settings: &mut Settings, key: SettingKey, text: &str, look: &str) {
    let text = if key == SettingKey::LutFile { look } else { text };
    key.write_text(settings, text).unwrap_or_else(|error| panic!("{error}"));
}

/// Without and with the setting moved.
fn pair(key: SettingKey, look: &str) -> (Settings, Settings) {
    let Proof { to, under, .. } = proof(key);
    let mut before = untouched();
    for (other, value) in under {
        write(&mut before, *other, value, look);
    }
    let mut after = before.clone();
    write(&mut after, key, to, look);

    (before, after)
}

/// A computer that lacks nothing.
fn machine() -> Machine {
    use silmaril_settings::Network;

    Machine {
        imported: vec![Network::Small, Network::Full],
        rtx_video: crate::domain::machine::rtx_video::RtxVideoPackage::Installed,
        ..Machine::default()
    }
}

#[test]
fn a_setting_that_waits_for_another_says_so() {
    let why = |key: SettingKey, settings: &Settings| {
        machine().blocks(key, settings).or_else(|| no_effect::reason(key, settings, None))
    };

    for key in SettingKey::ALL.iter().copied() {
        let (before, after) = pair(key, "/looks/warm.cube");
        assert_eq!(why(key, &after), None, "{} is proven where it has an effect", key.name());

        let is_told = |setting: &(SettingKey, &str)| {
            let mut without = before.clone();
            write(&mut without, setting.0, &setting.0.value_text(&untouched()), "none");
            why(key, &without).is_some()
        };
        let helps_to_see = [SettingKey::Saturation, SettingKey::Sharpness, SettingKey::Stability];
        let needs = proof(key).under.iter().filter(|(other, _)| !helps_to_see.contains(other));
        // The settings of the passes that follow only serve to see the switch.
        let needs = needs.filter(|(other, _)| key != SettingKey::RepeatCustom || *other != SettingKey::RepeatLight);
        for need in needs {
            assert!(is_told(need), "{} does not say it needs {}", key.name(), need.0.name());
        }
    }
}

/// From the command line and the files to the settings of a preset, the same value.
#[test]
fn a_moved_setting_is_kept_by_files_and_presets() {
    let folder = tempfile::tempdir().expect("a folder");
    let file = TomlSettings::new(folder.path().join("settings.toml"));

    for key in SettingKey::ALL.iter().copied() {
        let (before, after) = pair(key, "/looks/warm.cube");
        assert_ne!(key.value_text(&before), key.value_text(&after), "{}", key.name());

        file.save(&after).expect("saved");
        let read = file.load().expect("loaded");
        assert_eq!(read, after, "{}", key.name());

        let name = PresetName::parse("Mine").expect("a name");
        let applied = Preset { name, settings: read }.applied_to(&before);
        let belongs_to_the_picture = picture_changes(&before, &after) == [key];
        assert_eq!(key.value_text(&applied) == key.value_text(&after), belongs_to_the_picture, "{}", key.name());
    }
}

#[test]
fn a_frame_limit_moved_while_running_is_followed() {
    let start = Instant::now() + Duration::from_secs(1);
    let mut pacer = FramePacer::new(untouched().frame_limit);
    let mut shown = |second: u32| {
        let times = (0..60).map(|frame| start + Duration::from_micros(u64::from(second * 60 + frame) * 16_667));
        times.filter(|time| pacer.accepts(*time)).count()
    };
    assert_eq!(shown(0), 60);

    let mut pacer = FramePacer::new(None);
    pacer.set_limit(pair(SettingKey::FrameLimit, "").1.frame_limit);
    let times = (0..60).map(|frame| start + Duration::from_micros(frame * 16_667));
    assert_eq!(times.filter(|time| pacer.accepts(*time)).count(), 30);
}

struct Bench {
    gpu: Gpu,
    renderer: Renderer,
    /// The same picture, moving.
    frames: Vec<wgpu::Texture>,
    canvas: wgpu::Texture,
    has_networks: bool,
    has_rtx_video: bool,
}

impl Bench {
    /// A video of more than 1080 lines, for the size limit.
    const VIDEO: (u32, u32) = (2048, 1152);
    const SCREEN: (u32, u32) = (2560, 1440);

    fn new(gpu: Gpu) -> anyhow::Result<Self> {
        let folder = |name| std::env::var_os(name).map(PathBuf::from);
        let models = folder("SILMARIL_MODELS").map(|root| model::find_all(&root)).unwrap_or_default();
        let package = folder("SILMARIL_RTX_VIDEO").and_then(|root| silmaril_vsr::Package::find(&root));

        Ok(Self {
            has_networks: !models.is_empty(),
            has_rtx_video: package.is_some(),
            renderer: Renderer::new(&gpu, models, untouched(), FORMAT)?.with_rtx_video(&gpu, package),
            frames: (0..6).map(|shift| scene(&gpu, Self::VIDEO, shift * 6)).collect(),
            canvas: snapshot::canvas(&gpu, Self::SCREEN, FORMAT),
            gpu,
        })
    }

    fn can_show(&self, settings: &Settings) -> bool {
        (self.has_networks || !settings.neural.enabled)
            && (self.has_rtx_video || settings.upscaler != Upscaler::RtxVideo)
    }

    /// Applied as the overlay does, on the renderer that already runs.
    fn shown(&mut self, settings: &Settings, shows: Shows) -> anyhow::Result<Vec<u8>> {
        if shows == Shows::FirstFrame {
            let mut renderer = Renderer::new(&self.gpu, Vec::new(), settings.clone(), FORMAT)?;
            renderer.render(&self.gpu, &self.frames[0], &self.canvas)?;
            return self.picture();
        }

        self.renderer.set_settings(settings.clone());
        let started = Instant::now();
        // A change of network or of its size waits for the slider to rest.
        let rest = if settings.neural.enabled { Duration::from_millis(400) } else { Duration::ZERO };
        self.renderer.render(&self.gpu, &self.frames[0], &self.canvas)?;
        while self.renderer.is_loading() || started.elapsed() < rest {
            thread::sleep(Duration::from_millis(5));
            self.renderer.render(&self.gpu, &self.frames[0], &self.canvas)?;
        }

        if shows == Shows::Motion {
            for frame in self.frames.iter().cycle().take(4 * self.frames.len()) {
                self.renderer.render(&self.gpu, frame, &self.canvas)?;
            }
        }
        self.picture()
    }

    fn picture(&self) -> anyhow::Result<Vec<u8>> {
        Download::start(&self.gpu, &self.canvas)?.wait(&self.gpu.device)
    }
}

/// Every hue from black to white, stairs, stripes, texture and a soft sky, moved by `shift` pixels.
fn scene(gpu: &Gpu, (width, height): (u32, u32), shift: u32) -> wgpu::Texture {
    let pixel = |x: u32, y: u32| -> [u8; 4] {
        let (x, y) = (x + shift, y + shift / 2);
        let (across, down) = ((x % 1024) as f32 / 1024.0, (y % 576) as f32 / 576.0);
        let color = match (x / 1024 % 2, y / 576 % 2) {
            (0, 0) => [0.0, 1.0 / 3.0, 2.0 / 3.0].map(|third| {
                let wave = ((across + third).fract() * 6.0 - 3.0).abs() - 1.0;
                let hue = wave.clamp(0.0, 1.0);
                if down < 0.5 { hue * down * 2.0 } else { hue + (1.0 - hue) * (down * 2.0 - 1.0) }
            }),
            (1, 0) => [if (x + 3 * y) / 37 % 2 == 0 { 0.8 } else { 0.25 }; 3],
            (0, 1) => {
                let speck = (x.wrapping_mul(2_654_435_761) ^ y.wrapping_mul(1_597_334_677)).wrapping_mul(747_796_405);
                let texture = (speck >> 24) as f32 / 255.0 * 0.3;
                [0.5 + texture * across, 0.35 + texture * across, 0.25 + texture * across]
            }
            _ => [(across * 10.0).floor() / 255.0 + 0.2, (across * 12.0).floor() / 255.0 + 0.25, 0.3],
        };
        let [r, g, b] = color.map(|level| (level * 255.0).round() as u8);
        [r, g, b, 255]
    };
    let pixels: Vec<u8> = (0..height).flat_map(|y| (0..width).flat_map(move |x| pixel(x, y))).collect();

    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("scene"),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width * 4), rows_per_image: None };
    gpu.queue.write_texture(texture.as_image_copy(), &pixels, layout, texture.size());
    texture
}

/// The mean and the largest difference, in levels. One value in 7 is enough, and takes each color in turn.
fn difference(one: &[u8], other: &[u8]) -> (f64, u8) {
    let steps: Vec<u8> = one.iter().zip(other).step_by(7).map(|(a, b)| a.abs_diff(*b)).collect();
    let total: u64 = steps.iter().copied().map(u64::from).sum();

    (total as f64 / steps.len() as f64, steps.into_iter().max().unwrap_or(0))
}

fn looks_file(folder: &tempfile::TempDir) -> String {
    let path = folder.path().join("warm.cube");
    let mut file = std::fs::File::create(&path).expect("created");
    writeln!(file, "LUT_3D_SIZE 2").expect("written");
    for color in 0..8_u8 {
        let level = |bit: u8| f32::from(color >> bit & 1);
        writeln!(file, "{} {} {}", level(0), level(1) * 0.9, level(2) * 0.7).expect("written");
    }

    path.to_str().expect("a plain name").to_owned()
}

#[test]
fn every_setting_changes_the_picture_while_it_runs() -> anyhow::Result<()> {
    let Ok(gpu) = Gpu::new() else {
        eprintln!("skipped, no GPU");
        return Ok(());
    };
    let folder = tempfile::tempdir()?;
    let look = looks_file(&folder);
    let mut bench = Bench::new(gpu)?;
    let mut idle = Vec::new();

    for key in SettingKey::ALL.iter().copied() {
        let shows = proof(key).shows;
        let (before, after) = pair(key, &look);
        if [Shows::Rate, Shows::Elsewhere].contains(&shows) {
            continue;
        }
        if !bench.can_show(&before) || !bench.can_show(&after) {
            eprintln!("skipped, what it needs is not given: {}", key.name());
            continue;
        }

        let first = bench.shown(&before, shows)?;
        let moved = bench.shown(&after, shows)?;
        let back = bench.shown(&before, shows)?;
        let ((mean, most), (left, _)) = (difference(&first, &moved), difference(&first, &back));
        eprintln!("{:<32} {:>28} mean {mean:7.3} most {most:3}, once back {left:.3}", key.name(), proof(key).to);

        // What follows motion remembers the frames before: it never comes back exactly the same.
        if most < VISIBLE || mean < 2.0 * left {
            idle.push(key.name());
        }
    }

    assert!(idle.is_empty(), "nothing changes with {}", idle.join(", "));
    Ok(())
}

#[test]
fn a_step_that_is_off_leaves_the_picture_alone() {
    for step in Step::in_order(Settings::default().order).filter(|step| step.block().is_some()) {
        assert!(step == Step::Upscale || !step.is_on(&untouched()), "{step:?}");
    }
}
