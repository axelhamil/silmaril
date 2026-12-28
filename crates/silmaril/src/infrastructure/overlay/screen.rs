use anyhow::Context;
use silmaril_render::Gpu;
use wgpu::{CompositeAlphaMode, CurrentSurfaceTexture, PresentMode, SurfaceTexture, TextureFormat};

/// The surface of the overlay.
pub struct Screen {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
}

impl Screen {
    pub fn new(gpu: &Gpu, surface: wgpu::Surface<'static>, (width, height): (u32, u32)) -> anyhow::Result<Self> {
        let offered = surface.get_capabilities(&gpu.adapter);
        let mut config = surface
            .get_default_config(&gpu.adapter, width.max(1), height.max(1))
            .context("this GPU cannot show anything on that screen")?;

        config.format = plain_format(&offered.formats).context("the screen offers no color format")?;
        config.alpha_mode = alpha_mode(&offered.alpha_modes);
        config.present_mode = present_mode(&offered.present_modes);
        config.desired_maximum_frame_latency = 1;
        surface.configure(&gpu.device, &config);

        Ok(Self { surface, config })
    }

    pub fn format(&self) -> TextureFormat {
        self.config.format
    }

    pub fn resize(&mut self, gpu: &Gpu, width: u32, height: u32) {
        self.config.width = width.max(1);
        self.config.height = height.max(1);
        self.surface.configure(&gpu.device, &self.config);
    }

    /// Hands the next image to `draw`, which submits its work, and shows it. Whether there was an image to draw on.
    pub fn show(&mut self, gpu: &Gpu, draw: impl FnOnce(&wgpu::Texture) -> anyhow::Result<()>) -> anyhow::Result<bool> {
        let Some(image) = self.next_image(gpu)? else {
            return Ok(false);
        };
        let is_outdated = image.suboptimal;

        draw(&image.surface.texture)?;
        gpu.queue.present(image.surface);
        if is_outdated {
            self.surface.configure(&gpu.device, &self.config);
        }

        Ok(true)
    }

    fn next_image(&mut self, gpu: &Gpu) -> anyhow::Result<Option<Image>> {
        for _ in 0..2 {
            match self.surface.get_current_texture() {
                CurrentSurfaceTexture::Success(surface) => return Ok(Some(Image { surface, suboptimal: false })),
                CurrentSurfaceTexture::Suboptimal(surface) => return Ok(Some(Image { surface, suboptimal: true })),
                CurrentSurfaceTexture::Timeout | CurrentSurfaceTexture::Occluded => return Ok(None),
                CurrentSurfaceTexture::Outdated | CurrentSurfaceTexture::Lost => {
                    self.surface.configure(&gpu.device, &self.config);
                }
                CurrentSurfaceTexture::Validation => anyhow::bail!("the overlay surface is not valid"),
            }
        }

        Ok(None)
    }
}

struct Image {
    surface: SurfaceTexture,
    suboptimal: bool,
}

/// The pictures are already encoded for the screen: a plain format spares a conversion back and forth.
fn plain_format(offered: &[TextureFormat]) -> Option<TextureFormat> {
    let preferred = [TextureFormat::Bgra8Unorm, TextureFormat::Rgba8Unorm];

    preferred.into_iter().find(|format| offered.contains(format)).or_else(|| offered.first().copied())
}

/// An opaque overlay would be a black rectangle once hidden.
fn alpha_mode(offered: &[CompositeAlphaMode]) -> CompositeAlphaMode {
    if offered.contains(&CompositeAlphaMode::PreMultiplied) {
        return CompositeAlphaMode::PreMultiplied;
    }

    log::warn!("the screen offers no transparency: a hidden overlay may stay black");
    CompositeAlphaMode::Auto
}

/// The freshest frame wins. FIFO, the only mode always there, waits for the screen.
fn present_mode(offered: &[PresentMode]) -> PresentMode {
    [PresentMode::Mailbox, PresentMode::Immediate]
        .into_iter()
        .find(|mode| offered.contains(mode))
        .unwrap_or(PresentMode::Fifo)
}
