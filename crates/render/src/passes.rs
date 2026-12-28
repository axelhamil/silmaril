use std::num::NonZeroU64;

use crate::params::Params;
use crate::targets::WORKING_FORMAT;

macro_rules! shader {
    ($name:literal) => {
        concat!(
            include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/shaders/common.wgsl")),
            include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/shaders/", $name, ".wgsl"))
        )
    };
}

pub(crate) use shader;

/// A pass drawing one picture.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Draw {
    ToSource,
    Denoise,
    SmoothEdges,
    ToWork,
    Blend,
    BlendSteady,
    TakeChange,
    Deband,
    ToOutput,
    Sharpness,
    Color,
    Present,
}

impl Draw {
    /// In the order of the declaration, which indexes the pipelines.
    const ALL: [Self; 12] = [
        Self::ToSource,
        Self::Denoise,
        Self::SmoothEdges,
        Self::ToWork,
        Self::Blend,
        Self::BlendSteady,
        Self::TakeChange,
        Self::Deband,
        Self::ToOutput,
        Self::Sharpness,
        Self::Color,
        Self::Present,
    ];

    /// Also the name of its entry point.
    pub fn label(self) -> &'static str {
        match self {
            Self::ToSource => "to_source",
            Self::Denoise => "denoise",
            Self::SmoothEdges => "smooth_edges",
            Self::ToWork => "to_work",
            Self::Blend => "blend",
            Self::BlendSteady => "blend_steady",
            Self::TakeChange => "take_change",
            Self::Deband => "deband",
            Self::ToOutput => "to_output",
            Self::Sharpness => "sharpness",
            Self::Color => "color",
            Self::Present => "present",
        }
    }

    fn source(self) -> &'static str {
        match self {
            Self::ToSource | Self::ToWork | Self::ToOutput => shader!("scale"),
            Self::Denoise => shader!("denoise"),
            Self::SmoothEdges => shader!("edges"),
            Self::Blend | Self::BlendSteady | Self::TakeChange => shader!("blend"),
            Self::Deband => shader!("deband"),
            Self::Sharpness | Self::Color | Self::Present => shader!("present"),
        }
    }
}

/// A pass moving a picture in or out of the buffers of the network.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Exchange {
    Fill,
    FeedBack,
}

impl Exchange {
    const ALL: [Self; 2] = [Self::Fill, Self::FeedBack];

    pub fn label(self) -> &'static str {
        match self {
            Self::Fill => "fill",
            Self::FeedBack => "feed_back",
        }
    }
}

#[derive(Clone)]
pub(crate) struct DrawPass {
    pub label: &'static str,
    pub pipeline: wgpu::RenderPipeline,
}

pub(crate) struct ComputePass {
    pub label: &'static str,
    pub pipeline: wgpu::ComputePipeline,
}

/// The passes every configuration shares, and what it takes to make others.
pub(crate) struct Passes {
    draws: Vec<DrawPass>,
    exchanges: Vec<ComputePass>,
    pictures: wgpu::BindGroupLayout,
    writable_field: wgpu::BindGroupLayout,
    readable_field: wgpu::BindGroupLayout,
    params: wgpu::Buffer,
    sampler: wgpu::Sampler,
}

impl Passes {
    pub fn new(device: &wgpu::Device, target_format: wgpu::TextureFormat) -> Self {
        let pictures = pictures_layout(device);
        let writable_field = buffers_layout(device, wgpu::ShaderStages::COMPUTE, &[false, true]);
        let readable_field = buffers_layout(device, wgpu::ShaderStages::FRAGMENT, &[true, true]);

        let writing = pipeline_layout(device, &[Some(&pictures), Some(&writable_field)]);

        let draw = |draw: Draw| {
            let extra: &[_] = if matches!(draw, Draw::Blend | Draw::TakeChange) { &[&readable_field] } else { &[] };
            let format = if matches!(draw, Draw::Present) { target_format } else { WORKING_FORMAT };
            draw_pass(device, &pictures, extra, draw.label(), draw.source(), format)
        };
        let exchange_module = module(device, "neural_io", shader!("neural_io"));

        Self {
            draws: Draw::ALL.into_iter().map(draw).collect(),
            exchanges: Exchange::ALL
                .into_iter()
                .map(|exchange| compute_pass(device, &writing, &exchange_module, exchange.label()))
                .collect(),
            pictures,
            writable_field,
            readable_field,
            params: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("params"),
                size: size_of::<Params>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
        }
    }

    /// A pass on the working pictures, bound as those of [`Draw`], then on the `extra` groups. `label` is also its
    /// entry point.
    pub fn create_draw(
        &self,
        device: &wgpu::Device,
        label: &'static str,
        source: &'static str,
        format: wgpu::TextureFormat,
        extra: &[&wgpu::BindGroupLayout],
    ) -> DrawPass {
        draw_pass(device, &self.pictures, extra, label, source, format)
    }

    /// A pass on the picture, bound as those of [`Draw`], and on the buffers of `extra`. `label` is also its entry point.
    pub fn create_compute(
        &self,
        device: &wgpu::Device,
        label: &'static str,
        source: &'static str,
        extra: &wgpu::BindGroupLayout,
    ) -> ComputePass {
        let layout = pipeline_layout(device, &[Some(&self.pictures), Some(extra)]);
        compute_pass(device, &layout, &module(device, label, source), label)
    }

    /// Layout of the buffers of the network once it ran.
    pub fn readable_field(&self) -> &wgpu::BindGroupLayout {
        &self.readable_field
    }

    pub fn draw(&self, draw: Draw) -> &DrawPass {
        &self.draws[draw as usize]
    }

    pub fn exchange(&self, exchange: Exchange) -> &ComputePass {
        &self.exchanges[exchange as usize]
    }

    pub fn write_params(&self, queue: &wgpu::Queue, params: &Params) {
        queue.write_buffer(&self.params, 0, bytemuck::bytes_of(params));
    }

    pub fn bind_pictures(
        &self,
        device: &wgpu::Device,
        picture: &wgpu::TextureView,
        reference: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        let entry = |binding, resource| wgpu::BindGroupEntry { binding, resource };
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("pictures"),
            layout: &self.pictures,
            entries: &[
                entry(0, self.params.as_entire_binding()),
                entry(1, wgpu::BindingResource::TextureView(picture)),
                entry(2, wgpu::BindingResource::TextureView(reference)),
                entry(3, wgpu::BindingResource::Sampler(&self.sampler)),
            ],
        })
    }

    /// The buffers of the network, to write the input then to read both.
    pub fn bind_field(
        &self,
        device: &wgpu::Device,
        input: &wgpu::Buffer,
        output: &wgpu::Buffer,
    ) -> (wgpu::BindGroup, wgpu::BindGroup) {
        let bind = |layout| bind_buffers(device, layout, &[input, output]);
        (bind(&self.writable_field), bind(&self.readable_field))
    }
}

/// What a pass reads as a picture.
pub(crate) const PICTURE: wgpu::BindingType = wgpu::BindingType::Texture {
    sample_type: wgpu::TextureSampleType::Float { filterable: true },
    view_dimension: wgpu::TextureViewDimension::D2,
    multisampled: false,
};

fn pictures_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let visibility = wgpu::ShaderStages::FRAGMENT | wgpu::ShaderStages::COMPUTE;
    let entry = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
    let params = wgpu::BindingType::Buffer {
        ty: wgpu::BufferBindingType::Uniform,
        has_dynamic_offset: false,
        min_binding_size: NonZeroU64::new(size_of::<Params>() as u64),
    };

    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("pictures"),
        entries: &[
            entry(0, params),
            entry(1, PICTURE),
            entry(2, PICTURE),
            entry(3, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
        ],
    })
}

/// One more picture to read, for the passes that need 3.
pub(crate) fn picture_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("picture"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: PICTURE,
            count: None,
        }],
    })
}

pub(crate) fn bind_picture(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    picture: &wgpu::TextureView,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("picture"),
        layout,
        entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(picture) }],
    })
}

/// Storage buffers, each read only or not.
pub(crate) fn buffers_layout(
    device: &wgpu::Device,
    visibility: wgpu::ShaderStages,
    are_read_only: &[bool],
) -> wgpu::BindGroupLayout {
    let entry = |(binding, &read_only)| wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    };
    let entries: Vec<_> = (0..).zip(are_read_only).map(entry).collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("buffers"), entries: &entries })
}

pub(crate) fn bind_buffers(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    buffers: &[&wgpu::Buffer],
) -> wgpu::BindGroup {
    let entries: Vec<_> = (0..)
        .zip(buffers)
        .map(|(binding, buffer)| wgpu::BindGroupEntry { binding, resource: buffer.as_entire_binding() })
        .collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("buffers"), layout, entries: &entries })
}

pub(crate) fn pipeline_layout(
    device: &wgpu::Device,
    groups: &[Option<&wgpu::BindGroupLayout>],
) -> wgpu::PipelineLayout {
    device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: groups,
        immediate_size: 0,
    })
}

pub(crate) fn module(device: &wgpu::Device, label: &str, source: &'static str) -> wgpu::ShaderModule {
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    })
}

fn draw_pass(
    device: &wgpu::Device,
    pictures: &wgpu::BindGroupLayout,
    extra: &[&wgpu::BindGroupLayout],
    label: &'static str,
    source: &'static str,
    format: wgpu::TextureFormat,
) -> DrawPass {
    let groups: Vec<_> = std::iter::once(pictures).chain(extra.iter().copied()).map(Some).collect();
    let layout = pipeline_layout(device, &groups);
    render_pass(device, &layout, &module(device, label, source), label, &[Some(format.into())])
}

/// `label` is also the entry point of the fragments. The vertices are those of `fullscreen`.
pub(crate) fn render_pass(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    label: &'static str,
    targets: &[Option<wgpu::ColorTargetState>],
) -> DrawPass {
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("fullscreen"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(label),
            compilation_options: Default::default(),
            targets,
        }),
        multiview_mask: None,
        cache: None,
    });
    DrawPass { label, pipeline }
}

fn compute_pass(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    label: &'static str,
) -> ComputePass {
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        module,
        entry_point: Some(label),
        compilation_options: Default::default(),
        cache: None,
    });
    ComputePass { label, pipeline }
}
