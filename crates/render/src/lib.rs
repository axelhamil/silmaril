//! The image pipeline: downscale to the source size, optional neural pass, FSR 1 upscale (EASU) and sharpen (RCAS).

use silmaril_neural::model::Model;
use silmaril_settings::Settings;

/// The GPU shared by capture, neural pass and rendering.
pub struct Gpu {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    /// Why the neural pass cannot run on this device, `None` when it can.
    pub neural_unavailable: Option<String>,
}

impl Gpu {
    /// Opens the best adapter. `display` is needed on Linux to present on a Wayland surface; `None` renders offscreen.
    pub fn new(_display: Option<Box<dyn wgpu::wgt::WgpuHasDisplayHandle>>) -> anyhow::Result<Self> {
        anyhow::bail!("not implemented")
    }
}

/// What the last rendered frame cost.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub source: (u32, u32),
    pub output: (u32, u32),
    /// GPU time of the neural pass, in milliseconds. 0 when it did not run.
    pub neural_ms: f32,
    /// Time from the call to the end of the GPU work, in milliseconds.
    pub total_ms: f32,
}

/// Renders frames on a surface or into a texture.
pub struct Renderer {
    _private: (),
}

impl Renderer {
    /// `models` holds the imported networks; without the one the settings ask for, the neural pass is skipped.
    /// `format` is the format of the targets given to [`Self::render`].
    pub fn new(
        _gpu: &Gpu,
        _models: Vec<Model>,
        _settings: Settings,
        _format: wgpu::TextureFormat,
    ) -> anyhow::Result<Self> {
        anyhow::bail!("not implemented")
    }

    /// Applies new settings from the next frame on. Cheap enough to follow a slider, except for a change of network or
    /// of size, which rebuilds the neural pass.
    pub fn set_settings(&mut self, _settings: Settings) {}

    pub fn stats(&self) -> Stats {
        Stats::default()
    }

    /// Renders `frame` (BGRA or RGBA, not sRGB-typed) into `target`, letterboxed when the ratios differ, and submits.
    /// Resizes its own resources when a size changes.
    pub fn render(&mut self, _gpu: &Gpu, _frame: &wgpu::Texture, _target: &wgpu::Texture) -> anyhow::Result<()> {
        anyhow::bail!("not implemented")
    }

    /// Clears `target` to transparent and submits: the overlay lets what is under it show.
    pub fn clear(&self, _gpu: &Gpu, _target: &wgpu::Texture) {}
}
