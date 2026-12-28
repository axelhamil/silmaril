use anyhow::Context;
use silmaril_render::Gpu;
use wgpu::{CompositeAlphaMode, CurrentSurfaceTexture, PresentMode, SurfaceTexture, TextureFormat};

/// The surface of the overlay.
///
/// To configure it, or to drop it, waits for every queue of the device, which Vulkan forbids while another thread submits
/// to one of them: the GPU can be lost. The build of a network does submit, so a change waits for its end. Meanwhile, the
/// system stretches the pictures of the previous size.
pub struct Screen {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    wanted: (u32, u32),
    is_outdated: bool,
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

        let wanted = (config.width, config.height);
        Ok(Self { surface, config, wanted, is_outdated: false })
    }

    pub fn format(&self) -> TextureFormat {
        self.config.format
    }

    /// Of the pictures now, which can differ from the one asked for last.
    pub fn size(&self) -> (u32, u32) {
        (self.config.width, self.config.height)
    }

    /// From the next picture on, or from the first one that may configure the surface.
    pub fn resize(&mut self, width: u32, height: u32) {
        self.wanted = (width.max(1), height.max(1));
    }

    pub fn is_resizing(&self) -> bool {
        self.size() != self.wanted
    }

    /// Hands the next image to `draw`, which submits its work, and shows it. Whether there was an image to draw on.
    ///
    /// `can_configure` is false while another thread submits to the device.
    pub fn show(
        &mut self,
        gpu: &Gpu,
        can_configure: bool,
        draw: impl FnOnce(&wgpu::Texture) -> anyhow::Result<()>,
    ) -> anyhow::Result<bool> {
        if can_configure && (self.is_outdated || self.is_resizing()) {
            self.configure(gpu);
        }
        let Some(image) = self.next_image(gpu, can_configure)? else {
            return Ok(false);
        };

        draw(&image.texture)?;
        gpu.queue.present(image);

        Ok(true)
    }

    fn configure(&mut self, gpu: &Gpu) {
        (self.config.width, self.config.height) = self.wanted;
        self.surface.configure(&gpu.device, &self.config);
        self.is_outdated = false;
    }

    fn next_image(&mut self, gpu: &Gpu, can_configure: bool) -> anyhow::Result<Option<SurfaceTexture>> {
        for _ in 0..2 {
            match self.surface.get_current_texture() {
                CurrentSurfaceTexture::Success(image) => return Ok(Some(image)),
                CurrentSurfaceTexture::Suboptimal(image) => {
                    self.is_outdated = true;
                    return Ok(Some(image));
                }
                CurrentSurfaceTexture::Timeout | CurrentSurfaceTexture::Occluded => return Ok(None),
                CurrentSurfaceTexture::Outdated | CurrentSurfaceTexture::Lost if can_configure => self.configure(gpu),
                CurrentSurfaceTexture::Outdated | CurrentSurfaceTexture::Lost => {
                    self.is_outdated = true;
                    return Ok(None);
                }
                CurrentSurfaceTexture::Validation => anyhow::bail!("the overlay surface is not valid"),
            }
        }

        Ok(None)
    }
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
