use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Duration;

use silmaril_settings::Block;

const PASSES: u32 = 32;
const BYTES: u64 = PASSES as u64 * 2 * size_of::<u64>() as u64;
/// Frames whose timings may be on their way back at once.
const IN_FLIGHT: usize = 4;

const IDLE: u8 = 0;
const MAPPING: u8 = 1;
const MAPPED: u8 = 2;

/// Which part of the chain a pass belongs to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stage {
    /// Bringing the capture to the size of the video.
    #[default]
    Source,
    Block(Block),
    /// The final draw, which may sharpen: see [`Renderer::sharpens_in_output`](crate::Renderer::sharpens_in_output).
    Output,
}

/// Time of one pass, or of one run of an engine outside of wgpu.
#[derive(Clone, Copy, Debug)]
pub struct Timing {
    pub label: &'static str,
    pub stage: Stage,
    pub ms: f32,
}

type Label = (&'static str, Stage);

struct Readback {
    buffer: wgpu::Buffer,
    state: Arc<AtomicU8>,
    labels: Vec<Label>,
    /// What wgpu does not run, timed by whoever waited for it.
    engines: Vec<Timing>,
    tail: usize,
    cpu: Duration,
}

/// What one frame cost, known a few frames later.
pub(crate) struct FrameTimings {
    pub passes: Vec<Timing>,
    /// From the call to the end of the GPU work.
    pub total_ms: f32,
}

/// Times every pass with GPU timestamps, without ever waiting for them.
pub(crate) struct Timer {
    period_ns: f32,
    queries: wgpu::QuerySet,
    resolved: wgpu::Buffer,
    readbacks: Vec<Readback>,
    current: Option<usize>,
    stage: Stage,
    labels: Vec<Label>,
    engines: Vec<Timing>,
    tail: usize,
}

impl Timer {
    /// `None` when the device has no timestamps.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Self> {
        if !device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return None;
        }
        let buffer = |usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("timestamps"),
                size: BYTES,
                usage,
                mapped_at_creation: false,
            })
        };
        let readback = |_| Readback {
            buffer: buffer(wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ),
            state: Arc::default(),
            labels: Vec::new(),
            engines: Vec::new(),
            tail: 0,
            cpu: Duration::ZERO,
        };

        Some(Self {
            period_ns: queue.get_timestamp_period(),
            queries: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("timestamps"),
                ty: wgpu::QueryType::Timestamp,
                count: PASSES * 2,
            }),
            resolved: buffer(wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC),
            readbacks: (0..IN_FLIGHT).map(readback).collect(),
            current: None,
            stage: Stage::default(),
            labels: Vec::new(),
            engines: Vec::new(),
            tail: 0,
        })
    }

    pub fn begin_frame(&mut self) {
        self.stage = Stage::default();
        self.labels.clear();
        self.engines.clear();
        self.tail = 0;
        self.current = self.readbacks.iter().position(|readback| readback.state.load(Ordering::Acquire) == IDLE);
    }

    /// What comes next counts as time of `stage`.
    pub fn enter(&mut self, stage: Stage) {
        self.stage = stage;
    }

    /// An engine ran for `elapsed`, on its own queue.
    pub fn add_engine(&mut self, label: &'static str, elapsed: Duration) {
        self.engines.push(Timing { label, stage: self.stage, ms: elapsed.as_secs_f32() * 1e3 });
    }

    /// The queries to write around the next pass.
    pub fn next_pass(&mut self, label: &'static str) -> Option<(&wgpu::QuerySet, u32, u32)> {
        let index = self.labels.len() as u32;
        if self.current.is_none() || index >= PASSES {
            return None;
        }
        self.labels.push((label, self.stage));
        Some((&self.queries, index * 2, index * 2 + 1))
    }

    /// The passes recorded so far are over: the CPU waited for them, so they already count in its time.
    pub fn mark_waited(&mut self) {
        self.tail = self.labels.len();
    }

    pub fn resolve(&mut self, encoder: &mut wgpu::CommandEncoder) {
        let Some(readback) = self.current.map(|index| &self.readbacks[index]) else { return };
        let count = self.labels.len() as u32 * 2;
        if count == 0 {
            return;
        }
        encoder.resolve_query_set(&self.queries, 0..count, &self.resolved, 0);
        encoder.copy_buffer_to_buffer(&self.resolved, 0, &readback.buffer, 0, BYTES);
    }

    /// To call once the frame is submitted. `cpu` is the time from the call to that submission.
    pub fn end_frame(&mut self, cpu: Duration) {
        let Some(readback) = self.current.take().map(|index| &mut self.readbacks[index]) else { return };
        if self.labels.is_empty() {
            return;
        }
        readback.labels = std::mem::take(&mut self.labels);
        readback.engines = std::mem::take(&mut self.engines);
        readback.tail = self.tail;
        readback.cpu = cpu;
        readback.state.store(MAPPING, Ordering::Release);

        let state = readback.state.clone();
        readback.buffer.map_async(wgpu::MapMode::Read, .., move |result| {
            state.store(if result.is_ok() { MAPPED } else { IDLE }, Ordering::Release);
        });
    }

    /// The timings that came back since the last call, oldest first.
    pub fn collect(&mut self) -> Vec<FrameTimings> {
        let period = self.period_ns;
        let arrived = self.readbacks.iter_mut().filter(|readback| readback.state.load(Ordering::Acquire) == MAPPED);
        arrived.filter_map(|readback| readback.read(period)).collect()
    }
}

impl Readback {
    fn read(&mut self, period_ns: f32) -> Option<FrameTimings> {
        let ticks: Vec<u64> = {
            let bytes = self.buffer.get_mapped_range(..).ok()?;
            bytes.chunks_exact(8).filter_map(|chunk| chunk.try_into().ok()).map(u64::from_le_bytes).collect()
        };
        self.buffer.unmap();
        self.state.store(IDLE, Ordering::Release);

        let to_ms = |ticks: u64| ticks as f32 * period_ns / 1e6;
        let spans = ticks.chunks_exact(2).take(self.labels.len());
        let passes = self
            .labels
            .iter()
            .zip(spans.clone())
            .map(|(&(label, stage), span)| Timing { label, stage, ms: to_ms(span[1].saturating_sub(span[0])) })
            .chain(self.engines.drain(..))
            .collect();

        let tail = || spans.clone().skip(self.tail);
        let start = tail().map(|span| span[0]).min().unwrap_or(0);
        let end = tail().map(|span| span[1]).max().unwrap_or(0);
        let total_ms = self.cpu.as_secs_f32() * 1e3 + to_ms(end.saturating_sub(start));
        Some(FrameTimings { passes, total_ms })
    }
}
