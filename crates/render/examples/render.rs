//! Runs a still picture through the pipeline, offscreen, and prints what each pass costs.
//!
//! `cargo run --release -p silmaril-render --example render -- in.png out.png 3840x2160 --settings '{"detail":{"denoise":0.5}}'`

#[path = "../tests/support/mod.rs"]
mod support;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::Context;
use clap::Parser;
use image::RgbaImage;
use image::imageops::{self, FilterType};
use silmaril_neural::model::{self, Network};
use silmaril_render::{Gpu, NeuralState, Renderer, UpscalerState};
use silmaril_settings::Settings;

use support::{FORMAT, Picture, create_target, download, upload};

#[derive(Parser)]
struct Arguments {
    input: PathBuf,
    output: PathBuf,
    /// Size of the target. That of the capture by default.
    #[arg(value_parser = parse_size)]
    size: Option<(u32, u32)>,
    /// Stretches the input to that size first, as a browser stretches a video.
    #[arg(long, value_parser = parse_size)]
    capture: Option<(u32, u32)>,
    /// Settings in JSON. A missing field takes its default.
    #[arg(long, default_value = "{}")]
    settings: String,
    /// Directory of the imported networks.
    #[arg(long)]
    models: Option<PathBuf>,
    /// Directory of the RTX Video package, unpacked.
    #[arg(long)]
    rtx_video: Option<PathBuf>,
    /// Frames to render, to time the passes. The last one is written.
    #[arg(long, default_value_t = 1)]
    frames: usize,
}

fn main() -> anyhow::Result<()> {
    env_logger::init();
    let arguments = Arguments::parse();
    let settings: Settings = serde_json::from_str(&arguments.settings).context("invalid settings")?;

    let gpu = Gpu::new(None)?;
    let capture = read_capture(&arguments.input, arguments.capture)?;
    let (width, height) = arguments.size.unwrap_or((capture.width, capture.height));
    let frame = upload(&gpu, &capture);
    let target = create_target(&gpu, width, height);

    let models = arguments.models.as_deref().map(find_models).unwrap_or_default();
    let rtx_video = arguments.rtx_video.as_deref().and_then(silmaril_vsr::Package::find);
    let mut renderer = Renderer::new(&gpu, models, settings, FORMAT)?.with_rtx_video(&gpu, rtx_video);
    wait_for_upscaler(&mut renderer, &gpu, &frame, &target)?;
    wait_for_network(&mut renderer, &gpu, &frame, &target)?;

    let mut report = Report::default();
    for index in 0..=arguments.frames.max(1) {
        renderer.render(&gpu, &frame, &target)?;
        gpu.device.poll(wgpu::PollType::wait_indefinitely())?;
        // The timings are those of the previous frame.
        if index > 0 {
            report.add(&renderer);
        }
    }
    report.print(&renderer);
    write_picture(download(&gpu, &target)?, &arguments.output)
}

fn parse_size(text: &str) -> anyhow::Result<(u32, u32)> {
    let (width, height) = text.split_once('x').context("expected WxH")?;
    Ok((width.parse()?, height.parse()?))
}

fn read_capture(path: &Path, size: Option<(u32, u32)>) -> anyhow::Result<Picture> {
    let mut image = image::open(path).with_context(|| path.display().to_string())?.to_rgba8();
    if let Some((width, height)) = size.filter(|&size| size != image.dimensions()) {
        image = imageops::resize(&image, width, height, FilterType::Triangle);
    }
    let (width, height) = image.dimensions();
    Ok(Picture { width, height, pixels: image.pixels().map(|pixel| pixel.0).collect() })
}

fn write_picture(picture: Picture, path: &Path) -> anyhow::Result<()> {
    let bytes = picture.pixels.into_flattened();
    let image = RgbaImage::from_raw(picture.width, picture.height, bytes).context("truncated picture")?;
    Ok(image.save(path)?)
}

fn find_models(root: &Path) -> Vec<model::Model> {
    [Network::Small, Network::Full].into_iter().filter_map(|network| model::find(root, network)).collect()
}

fn wait_for_network(
    renderer: &mut Renderer,
    gpu: &Gpu,
    frame: &wgpu::Texture,
    target: &wgpu::Texture,
) -> anyhow::Result<()> {
    loop {
        renderer.render(gpu, frame, target)?;
        match renderer.neural_state() {
            NeuralState::Building => std::thread::sleep(Duration::from_millis(20)),
            NeuralState::Unavailable(reason) => {
                eprintln!("no neural pass: {reason}");
                return Ok(());
            }
            NeuralState::Off | NeuralState::Running => return Ok(()),
        }
    }
}

fn wait_for_upscaler(
    renderer: &mut Renderer,
    gpu: &Gpu,
    frame: &wgpu::Texture,
    target: &wgpu::Texture,
) -> anyhow::Result<()> {
    renderer.render(gpu, frame, target)?;
    while renderer.upscaler_state() == UpscalerState::Loading {
        std::thread::sleep(Duration::from_millis(20));
        renderer.render(gpu, frame, target)?;
    }
    if let UpscalerState::Unavailable(reason) = renderer.upscaler_state() {
        eprintln!("FSR 1 stands in: {reason}");
    }
    Ok(())
}

#[derive(Default)]
struct Report {
    costs: BTreeMap<&'static str, Vec<f32>>,
}

impl Report {
    fn add(&mut self, renderer: &Renderer) {
        let stats = renderer.stats();
        self.costs.entry("= total").or_default().push(stats.total_ms);
        self.costs.entry("network").or_default().push(stats.neural_ms);
        for timing in renderer.timings() {
            self.costs.entry(timing.label).or_default().push(timing.ms);
        }
    }

    fn print(mut self, renderer: &Renderer) {
        let stats = renderer.stats();
        println!("{:?} -> {:?}", stats.source, stats.output);
        for (label, costs) in &mut self.costs {
            costs.sort_by(f32::total_cmp);
            let rank = |share: f32| costs[((costs.len() - 1) as f32 * share) as usize];
            println!("{label:>14}  median {:6.3} ms  p95 {:6.3} ms", rank(0.5), rank(0.95));
        }
    }
}
