use crate::layout::Size;

pub(crate) const WORKING_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// The intermediate pictures, each written by one pass.
#[derive(Clone, Copy)]
pub(crate) enum Slot {
    Source,
    Denoised,
    Smoothed,
    Work,
    Change,
    Blended,
    Debanded,
    Upscaled,
    Resized,
    Sharpened,
    Graded,
    FinelyGraded,
}

const SLOTS: usize = 12;

struct Target {
    size: Size,
    view: wgpu::TextureView,
    is_used: bool,
}

/// Allocates the intermediate pictures on demand and frees those no pass wants any more.
#[derive(Default)]
pub(crate) struct Targets {
    slots: [Option<Target>; SLOTS],
}

impl Targets {
    pub fn get(&mut self, device: &wgpu::Device, slot: Slot, size: Size) -> wgpu::TextureView {
        let entry = &mut self.slots[slot as usize];
        if let Some(target) = entry.as_mut().filter(|target| target.size == size) {
            target.is_used = true;
            return target.view.clone();
        }

        let view = create_view(device, size, WORKING_FORMAT);
        *entry = Some(Target { size, view: view.clone(), is_used: true });
        view
    }

    /// Frees what was not asked for since the last call.
    pub fn trim(&mut self) {
        for slot in &mut self.slots {
            *slot = slot.take().filter(|target| target.is_used).map(|target| Target { is_used: false, ..target });
        }
    }
}

pub(crate) fn create_view(
    device: &wgpu::Device,
    (width, height): Size,
    format: wgpu::TextureFormat,
) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("working picture"),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}
