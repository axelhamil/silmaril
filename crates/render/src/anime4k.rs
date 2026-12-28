//! The two networks of [Anime4K](https://github.com/bloc97/Anime4K): their shaders, which hold the weights, are written
//! by `tooling/anime4k/convert.py`. They run as ordinary draws, one per layer.

use std::thread::JoinHandle;
use std::time::Instant;

use crate::layout::Size;
use crate::passes::{DrawPass, PICTURE, module, pipeline_layout, render_pass, shader};
use crate::recorder::Recorder;
use crate::targets::{WORKING_FORMAT, create_view};
use crate::upscale::{Picture, UpscalerState};

/// What a layer reads.
enum Input {
    Picture,
    /// Every output of that layer.
    Layer(usize),
}

struct Layer {
    /// Also the name of its entry point.
    label: &'static str,
    /// In the order of the bindings of the shader.
    inputs: &'static [Input],
    outputs: usize,
}

/// The last layer draws the result.
pub(crate) struct Definition {
    name: &'static str,
    source: &'static str,
    layers: &'static [Layer],
    pub scale: u32,
}

/// Firms up the lines of drawn pictures, at their size.
pub(crate) const RESTORE: Definition = Definition {
    name: "anime4k restore",
    source: shader!("anime4k/restore_cnn_s"),
    layers: &[
        Layer { label: "conv2d", inputs: &[Input::Picture], outputs: 1 },
        Layer { label: "conv2d_1", inputs: &[Input::Layer(0)], outputs: 1 },
        Layer { label: "conv2d_2", inputs: &[Input::Layer(1)], outputs: 1 },
        Layer { label: "restored", inputs: &[Input::Picture, Input::Layer(2)], outputs: 1 },
    ],
    scale: 1,
};

/// Doubles the size.
pub(crate) const UPSCALE: Definition = Definition {
    name: "anime4k upscale",
    source: shader!("anime4k/upscale_cnn_x2_vl"),
    layers: &[
        Layer { label: "conv2d", inputs: &[Input::Picture], outputs: 2 },
        Layer { label: "conv2d_1", inputs: &[Input::Layer(0)], outputs: 2 },
        Layer { label: "conv2d_2", inputs: &[Input::Layer(1)], outputs: 2 },
        Layer { label: "conv2d_3", inputs: &[Input::Layer(2)], outputs: 2 },
        Layer { label: "conv2d_4", inputs: &[Input::Layer(3)], outputs: 2 },
        Layer { label: "conv2d_5", inputs: &[Input::Layer(4)], outputs: 2 },
        Layer { label: "conv2d_6", inputs: &[Input::Layer(5)], outputs: 2 },
        Layer {
            label: "conv2d_last",
            inputs: &[
                Input::Layer(0),
                Input::Layer(1),
                Input::Layer(2),
                Input::Layer(3),
                Input::Layer(4),
                Input::Layer(5),
                Input::Layer(6),
            ],
            outputs: 3,
        },
        Layer { label: "depth_to_space", inputs: &[Input::Picture, Input::Layer(7)], outputs: 1 },
    ],
    scale: 2,
};

impl Definition {
    /// Why this GPU cannot run it, when it cannot.
    fn obstacle(&self, limits: &wgpu::Limits) -> Option<String> {
        let pictures = self.layers.iter().map(|layer| self.pictures_read(layer)).max().unwrap_or(0) as u32;
        let outputs = self.layers.iter().map(|layer| layer.outputs).max().unwrap_or(0) as u32;
        let bytes = outputs * WORKING_FORMAT.block_copy_size(None).unwrap_or(0);

        let is_enough = limits.max_sampled_textures_per_shader_stage >= pictures
            && limits.max_color_attachments >= outputs
            && limits.max_color_attachment_bytes_per_sample >= bytes;
        (!is_enough).then(|| "this graphics card reads or draws too few pictures at once".to_owned())
    }

    fn pictures_read(&self, layer: &Layer) -> usize {
        let count = |input: &Input| match input {
            Input::Picture => 1,
            Input::Layer(index) => self.layers[*index].outputs,
        };
        layer.inputs.iter().map(count).sum()
    }
}

/// A network on its way: the driver can take half a second to compile it, so that happens on a thread of its own.
pub(crate) struct Loader(Stage);

enum Stage {
    Loading(JoinHandle<Network>),
    Ready(Network),
    Failed(String),
}

impl Loader {
    pub fn new(device: &wgpu::Device, definition: &'static Definition) -> Self {
        if let Some(obstacle) = definition.obstacle(&device.limits()) {
            return Self(Stage::Failed(obstacle));
        }

        let device = device.clone();
        let load = move || {
            let started = Instant::now();
            let network = Network::new(&device, definition);
            log::info!("{} loaded in {} ms", definition.name, started.elapsed().as_millis());
            network
        };
        match std::thread::Builder::new().name("anime4k load".to_owned()).spawn(load) {
            Ok(load) => Self(Stage::Loading(load)),
            Err(error) => Self(Stage::Failed(error.to_string())),
        }
    }

    /// The network, once it is loaded.
    pub fn network(&mut self) -> Option<&mut Network> {
        if !self.is_busy() {
            self.finish();
        }

        match &mut self.0 {
            Stage::Ready(network) => Some(network),
            _ => None,
        }
    }

    pub fn state(&self) -> UpscalerState {
        match &self.0 {
            Stage::Loading(_) => UpscalerState::Loading,
            Stage::Ready(_) => UpscalerState::Running,
            Stage::Failed(reason) => UpscalerState::Unavailable(reason.clone()),
        }
    }

    /// Whether dropping it now would wait for the load.
    pub fn is_busy(&self) -> bool {
        matches!(&self.0, Stage::Loading(load) if !load.is_finished())
    }

    fn finish(&mut self) {
        let crashed = Stage::Failed("its load crashed".to_owned());
        self.0 = match std::mem::replace(&mut self.0, crashed) {
            Stage::Loading(load) => match load.join() {
                Ok(network) => Stage::Ready(network),
                Err(_) => return,
            },
            settled => settled,
        };
    }
}

impl Drop for Loader {
    fn drop(&mut self) {
        // A load left alone could outlive the process it compiles for.
        self.finish();
    }
}

/// A network ready to run, with the pictures its layers write.
pub(crate) struct Network {
    definition: &'static Definition,
    passes: Vec<(DrawPass, wgpu::BindGroupLayout)>,
    drawn: Option<(Size, Vec<Vec<wgpu::TextureView>>)>,
}

impl Network {
    pub fn new(device: &wgpu::Device, definition: &'static Definition) -> Self {
        let module = module(device, definition.name, definition.source);
        let pass = |layer: &Layer| {
            let inputs = pictures_layout(device, definition.pictures_read(layer));
            let layout = pipeline_layout(device, &[Some(&inputs)]);
            let targets = vec![Some(WORKING_FORMAT.into()); layer.outputs];
            (render_pass(device, &layout, &module, layer.label, &targets), inputs)
        };

        Self { definition, passes: definition.layers.iter().map(pass).collect(), drawn: None }
    }

    pub fn record(&mut self, recorder: &mut Recorder<'_>, picture: &Picture) -> Picture {
        let Definition { layers, scale, .. } = self.definition;
        let device = recorder.device();
        let result_size = (picture.size.0 * scale, picture.size.1 * scale);
        if self.drawn.as_ref().is_none_or(|(size, _)| *size != picture.size) {
            // The previous ones go first, for video memory.
            self.drawn = None;
        }
        let (_, drawn) =
            self.drawn.get_or_insert_with(|| (picture.size, create_drawn(device, layers, picture.size, result_size)));

        for ((layer, (pass, layout)), outputs) in layers.iter().zip(&self.passes).zip(&*drawn) {
            let inputs: Vec<_> = layer
                .inputs
                .iter()
                .flat_map(|input| match input {
                    Input::Picture => std::slice::from_ref(&picture.view),
                    Input::Layer(index) => &drawn[*index],
                })
                .collect();
            recorder.draw_all(pass, &[&bind_pictures(device, layout, &inputs)], outputs);
        }

        let result = drawn.last().and_then(|outputs| outputs.first());
        result.map_or_else(|| picture.clone(), |view| Picture { view: view.clone(), size: result_size })
    }
}

fn create_drawn(device: &wgpu::Device, layers: &[Layer], size: Size, result_size: Size) -> Vec<Vec<wgpu::TextureView>> {
    let create = |(index, layer): (usize, &Layer)| {
        let size = if index + 1 == layers.len() { result_size } else { size };
        (0..layer.outputs).map(|_| create_view(device, size, WORKING_FORMAT)).collect()
    };
    layers.iter().enumerate().map(create).collect()
}

fn pictures_layout(device: &wgpu::Device, count: usize) -> wgpu::BindGroupLayout {
    let entry = |binding| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: PICTURE,
        count: None,
    };
    let entries: Vec<_> = (0..count as u32).map(entry).collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("anime4k"), entries: &entries })
}

fn bind_pictures(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    pictures: &[&wgpu::TextureView],
) -> wgpu::BindGroup {
    let entries: Vec<_> = (0..)
        .zip(pictures)
        .map(|(binding, view)| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(view) })
        .collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("anime4k"), layout, entries: &entries })
}
