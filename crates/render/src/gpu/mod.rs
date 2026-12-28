#[cfg(target_os = "linux")]
#[path = "vulkan.rs"]
pub(crate) mod interop;

#[cfg(not(target_os = "linux"))]
#[path = "fallback.rs"]
pub(crate) mod interop;

use anyhow::Context;

/// The GPU shared by capture, neural pass and rendering.
pub struct Gpu {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    /// Why the neural pass cannot run on this device, `None` when it can.
    pub neural_unavailable: Option<String>,
    /// Whether the motion of the picture can be found, without which nothing of the network is steadied.
    pub has_optical_flow: bool,
}

impl Gpu {
    /// Opens the fastest graphics card, off screen.
    pub fn new() -> anyhow::Result<Self> {
        Self::open(None, "")
    }

    /// Opens the graphics card whose name holds `card`, case ignored, or the fastest one when none does. `display` is
    /// needed on Linux to present on a Wayland surface.
    pub fn open(display: Option<Box<dyn wgpu::wgt::WgpuHasDisplayHandle>>, card: &str) -> anyhow::Result<Self> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: interop::BACKENDS,
            display,
            ..wgpu::InstanceDescriptor::new_without_display_handle_from_env()
        });
        let adapter = match named(&instance, card) {
            Some(adapter) => adapter,
            None => fastest(&instance)?,
        };

        let neural_unavailable = interop::neural_obstacle(&adapter);
        let (device, queue, neural_unavailable) = open_device(&adapter, neural_unavailable)?;

        log::info!("GPU: {}, neural pass: {neural_unavailable:?}", adapter.get_info().name);
        let has_optical_flow = interop::has_flow(&device);
        Ok(Self { instance, adapter, device, queue, neural_unavailable, has_optical_flow })
    }
}

/// Every graphics card that can be opened, by name. A processor that draws in the place of one does not count.
pub fn graphics_cards() -> Vec<String> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: interop::BACKENDS,
        ..wgpu::InstanceDescriptor::new_without_display_handle_from_env()
    });
    let mut names: Vec<String> = cards(&instance).map(|card| card.get_info().name).collect();
    names.dedup();
    names
}

fn cards(instance: &wgpu::Instance) -> impl Iterator<Item = wgpu::Adapter> {
    let adapters = pollster::block_on(instance.enumerate_adapters(interop::BACKENDS));
    adapters.into_iter().filter(|adapter| adapter.get_info().device_type != wgpu::DeviceType::Cpu)
}

fn named(instance: &wgpu::Instance, card: &str) -> Option<wgpu::Adapter> {
    if card.is_empty() {
        return None;
    }

    let wanted = card.to_lowercase();
    let names = |adapter: &wgpu::Adapter| adapter.get_info().name.to_lowercase();
    // The whole name first: "RTX 5070" is also in "RTX 5070 Ti".
    let found = cards(instance)
        .find(|adapter| names(adapter) == wanted)
        .or_else(|| cards(instance).find(|adapter| names(adapter).contains(&wanted)));
    if found.is_none() {
        log::warn!("no graphics card is named \"{card}\", taking the fastest one");
    }
    found
}

fn fastest(instance: &wgpu::Instance) -> anyhow::Result<wgpu::Adapter> {
    let options =
        wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, ..Default::default() };
    pollster::block_on(instance.request_adapter(&options)).context("no usable GPU")
}

type Opened = (wgpu::Device, wgpu::Queue, Option<String>);

fn open_device(adapter: &wgpu::Adapter, neural_unavailable: Option<String>) -> anyhow::Result<Opened> {
    let descriptor = wgpu::DeviceDescriptor {
        label: Some("silmaril"),
        required_features: adapter.features() & wgpu::Features::TIMESTAMP_QUERY,
        required_limits: adapter.limits(),
        ..Default::default()
    };
    let with_neural = neural_unavailable.is_none();

    match interop::open(adapter, &descriptor, with_neural) {
        Ok((device, queue)) => Ok((device, queue, neural_unavailable)),
        Err(error) if with_neural => {
            log::warn!("no device for the neural pass, opening an ordinary one: {error:#}");
            let (device, queue) = interop::open(adapter, &descriptor, false)?;
            Ok((device, queue, Some(format!("{error:#}"))))
        }
        Err(error) => Err(error),
    }
}
