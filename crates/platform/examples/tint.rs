//! Shows a window under a slight red tint, and prints what it costs every second.
//!
//! `cargo run --release -p silmaril-platform --example tint -- <window> [seconds]`

#[cfg(target_os = "linux")]
fn main() -> anyhow::Result<()> {
    linux::main()
}

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
mod linux {
    use std::ops::ControlFlow;
    use std::time::{Duration, Instant};

    use anyhow::{Context, bail};
    use ash::{ext, khr};
    use silmaril_platform::{Event, Platform, Session, Target, windows};
    use wgpu_hal::api::Vulkan;

    pub fn main() -> anyhow::Result<()> {
        env_logger::init();
        let mut arguments = std::env::args().skip(1);
        let Some(window) = arguments.next() else {
            for window in windows()? {
                println!("{}{} | {}", if window.focused { "* " } else { "  " }, window.app, window.title);
            }
            return Ok(());
        };
        let seconds = arguments.next().map_or(Ok(u64::MAX), |seconds| seconds.parse())?;

        let mut session = Session::open(&Target::Matching(window))?;
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::VULKAN,
            flags: wgpu::InstanceFlags::from_build_config().with_env(),
            memory_budget_thresholds: wgpu::MemoryBudgetThresholds::default(),
            backend_options: wgpu::BackendOptions::default(),
            display: session.display(),
        });
        let surface = session.surface(&instance)?;
        let (device, queue) = open_device(&instance, &surface)?;
        let mut painter = Painter::new(device.clone(), queue.clone(), surface, session.size())?;

        let started = Instant::now();
        session.run(&device, &queue, &mut |event| {
            match event {
                Event::Frame(frame) => painter.paint(frame)?,
                Event::Resized { width, height } => {
                    println!("resized to {width}x{height}");
                    painter.resize(width, height);
                }
                Event::Visible(visible) => {
                    println!("visible: {visible}");
                    if !visible {
                        painter.clear()?;
                    }
                }
                Event::Idle => {}
            }
            painter.stats.print_every_second();

            let is_over = started.elapsed().as_secs() >= seconds;
            Ok(if is_over { ControlFlow::Break(()) } else { ControlFlow::Continue(()) })
        })
    }

    fn open_device(
        instance: &wgpu::Instance,
        surface: &wgpu::Surface<'_>,
    ) -> anyhow::Result<(wgpu::Device, wgpu::Queue)> {
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(surface),
            ..Default::default()
        }))?;
        println!("{}", adapter.get_info().name);

        let descriptor = wgpu::DeviceDescriptor::default();
        // SAFETY: the raw adapter is only used below, while `adapter` lives.
        let raw = unsafe { adapter.as_hal::<Vulkan>() }.context("not a Vulkan adapter")?;
        let wanted = [
            khr::external_memory_fd::NAME,
            ext::external_memory_dma_buf::NAME,
            ext::image_drm_format_modifier::NAME,
            ext::queue_family_foreign::NAME,
        ];
        let capabilities = raw.physical_device_capabilities();
        let supported: Vec<_> = wanted.into_iter().filter(|name| capabilities.supports_extension(name)).collect();

        // SAFETY: the callback only adds extensions that the device supports.
        let device = unsafe {
            raw.open_with_callback(
                descriptor.required_features,
                &descriptor.required_limits,
                &descriptor.memory_hints,
                Some(Box::new(move |arguments| {
                    for name in supported {
                        if !arguments.extensions.contains(&name) {
                            arguments.extensions.push(name);
                        }
                    }
                })),
            )?
        };
        drop(raw);

        // SAFETY: the device was just opened from this adapter, with the features and limits of `descriptor`.
        Ok(unsafe { adapter.create_device_from_hal(device, &descriptor)? })
    }

    struct Painter {
        device: wgpu::Device,
        queue: wgpu::Queue,
        surface: wgpu::Surface<'static>,
        configuration: wgpu::SurfaceConfiguration,
        pipeline: wgpu::RenderPipeline,
        sampler: wgpu::Sampler,
        stats: Stats,
    }

    impl Painter {
        fn new(
            device: wgpu::Device,
            queue: wgpu::Queue,
            surface: wgpu::Surface<'static>,
            (width, height): (u32, u32),
        ) -> anyhow::Result<Self> {
            let configuration = wgpu::SurfaceConfiguration {
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                format: wgpu::TextureFormat::Bgra8Unorm,
                color_space: wgpu::SurfaceColorSpace::Auto,
                width,
                height,
                present_mode: wgpu::PresentMode::Mailbox,
                desired_maximum_frame_latency: 1,
                alpha_mode: wgpu::CompositeAlphaMode::PreMultiplied,
                view_formats: Vec::new(),
            };
            surface.configure(&device, &configuration);

            let shader = device.create_shader_module(wgpu::include_wgsl!("tint.wgsl"));
            let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("tint"),
                layout: None,
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vertex"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fragment"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(configuration.format.into())],
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            });
            let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            });

            Ok(Self { device, queue, surface, configuration, pipeline, sampler, stats: Stats::new() })
        }

        fn resize(&mut self, width: u32, height: u32) {
            self.configuration.width = width;
            self.configuration.height = height;
            self.surface.configure(&self.device, &self.configuration);
        }

        fn paint(&mut self, frame: &wgpu::Texture) -> anyhow::Result<()> {
            let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("tint"),
                layout: &self.pipeline.get_bind_group_layout(0),
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&frame.create_view(&Default::default())),
                    },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                ],
            });
            self.draw(Some(&bind_group))
        }

        fn clear(&mut self) -> anyhow::Result<()> {
            self.draw(None)
        }

        fn draw(&mut self, frame: Option<&wgpu::BindGroup>) -> anyhow::Result<()> {
            let received = Instant::now();
            let target = match self.surface.get_current_texture() {
                wgpu::CurrentSurfaceTexture::Success(target) | wgpu::CurrentSurfaceTexture::Suboptimal(target) => {
                    target
                }
                wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Timeout => {
                    self.surface.configure(&self.device, &self.configuration);
                    return Ok(());
                }
                other => bail!("no image to draw on: {other:?}"),
            };

            let view = target.texture.create_view(&Default::default());
            let mut encoder = self.device.create_command_encoder(&Default::default());
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("tint"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                });
                if let Some(frame) = frame {
                    pass.set_pipeline(&self.pipeline);
                    pass.set_bind_group(0, frame, &[]);
                    pass.draw(0..3, 0..1);
                }
            }

            let submission = self.queue.submit([encoder.finish()]);
            self.queue.present(target);
            self.device.poll(wgpu::PollType::Wait { submission_index: submission, timeout: None })?;
            self.stats.drawn.push(received.elapsed());
            Ok(())
        }
    }

    struct Stats {
        since: Instant,
        drawn: Vec<Duration>,
    }

    impl Stats {
        fn new() -> Self {
            Self { since: Instant::now(), drawn: Vec::new() }
        }

        fn print_every_second(&mut self) {
            let elapsed = self.since.elapsed();
            if elapsed < Duration::from_secs(1) {
                return;
            }

            let drawn = std::mem::take(&mut self.drawn);
            let files = std::fs::read_dir("/proc/self/fd").map_or(0, Iterator::count);
            let memory = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
            let memory = memory.lines().find(|line| line.starts_with("VmRSS")).unwrap_or_default().replace('\t', " ");

            let rate = drawn.len() as f64 / elapsed.as_secs_f64();
            let slowest = drawn.iter().max().map_or(0.0, |time| time.as_secs_f64() * 1000.0);
            println!("{rate:.1} frames/s, drawn within {slowest:.2} ms, {files} files, {memory}");
            self.since = Instant::now();
        }
    }
}
