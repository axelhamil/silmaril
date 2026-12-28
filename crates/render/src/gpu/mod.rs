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
    /// Opens the best adapter. `display` is needed on Linux to present on a Wayland surface; `None` renders offscreen.
    pub fn new(display: Option<Box<dyn wgpu::wgt::WgpuHasDisplayHandle>>) -> anyhow::Result<Self> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: interop::BACKENDS,
            display,
            ..wgpu::InstanceDescriptor::new_without_display_handle_from_env()
        });
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        }))
        .context("no usable GPU")?;

        let neural_unavailable = interop::neural_obstacle(&adapter);
        let (device, queue, neural_unavailable) = open_device(&adapter, neural_unavailable)?;

        log::info!("GPU: {}, neural pass: {neural_unavailable:?}", adapter.get_info().name);
        let has_optical_flow = interop::has_flow(&device);
        Ok(Self { instance, adapter, device, queue, neural_unavailable, has_optical_flow })
    }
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
