use crate::domain::layout::Size;

pub(crate) const WORKING_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

struct Target {
    size: Size,
    view: wgpu::TextureView,
    is_used: bool,
}

/// The intermediate pictures, each written by one pass. Most are only read by the next one, so a few of them take turns
/// for the whole chain. Allocated on demand, and freed once no pass wants them any more.
#[derive(Default)]
pub(crate) struct Targets {
    pictures: Vec<Target>,
}

impl Targets {
    /// A picture to write whole. Any other than those of `read`, which are still to be read, may lose what it holds.
    pub fn get(&mut self, device: &wgpu::Device, size: Size, read: &[&wgpu::TextureView]) -> wgpu::TextureView {
        let is_free = |target: &&mut Target| target.size == size && !read.contains(&&target.view);
        if let Some(target) = self.pictures.iter_mut().find(is_free) {
            target.is_used = true;
            return target.view.clone();
        }

        let view = create_view(device, size, WORKING_FORMAT);
        self.pictures.push(Target { size, view: view.clone(), is_used: true });
        view
    }

    /// Frees what was not asked for since the last call.
    pub fn trim(&mut self) {
        self.pictures.retain_mut(|target| std::mem::take(&mut target.is_used));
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
