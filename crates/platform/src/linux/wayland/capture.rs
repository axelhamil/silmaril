//! Capture of one window. At most one request is in flight and one image is held: nothing is ever queued.

use std::time::{Duration, Instant};

use anyhow::{Context, bail};
use wayland_client::WEnum;
use wayland_client::protocol::wl_buffer::WlBuffer;
use wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1;
use wayland_protocols::ext::image_capture_source::v1::client::ext_foreign_toplevel_image_capture_source_manager_v1::ExtForeignToplevelImageCaptureSourceManagerV1;
use wayland_protocols::ext::image_copy_capture::v1::client::{
    ext_image_copy_capture_frame_v1::{ExtImageCopyCaptureFrameV1, FailureReason},
    ext_image_copy_capture_manager_v1::{ExtImageCopyCaptureManagerV1, Options},
    ext_image_copy_capture_session_v1::ExtImageCopyCaptureSessionV1,
};

use super::shm::ShmImage;
use super::{Constraints, FrameState, Link, Serial, SessionState, Wayland};
use crate::linux::dmabuf::{DmabufImage, Transfer, is_same_card, transfer};
use crate::linux::duplicates::Comparison;
use crate::linux::ports::{Capture, Found, Source};

/// One held for the comparison, one just captured, one waiting for the next image.
const SLOTS: usize = 3;
/// A resize is often animated: buffers wait for the last size.
const SETTLED: Duration = Duration::from_millis(50);
const RETRY: Duration = Duration::from_millis(500);
const MAX_FAILURES: u32 = 3;
const REPORT_EVERY: Duration = Duration::from_secs(5);

/// A window of ext-foreign-toplevel-list, captured with ext-image-copy-capture.
pub struct ToplevelSource {
    wayland: Link,
    target: ExtForeignToplevelHandleV1,
}

struct ToplevelCapture {
    wayland: Link,
    capture: Copies,
}

struct Copies {
    device: wgpu::Device,
    queue: wgpu::Queue,
    target: ExtForeignToplevelHandleV1,
    comparison: Comparison,
    session: Option<ExtImageCopyCaptureSessionV1>,
    constraints: Constraints,
    resizing_since: Option<Instant>,
    slots: Vec<Slot>,
    pending: Option<(ExtImageCopyCaptureFrameV1, usize)>,
    /// Slot of the last image, owned by wgpu.
    held: Option<usize>,
    /// The next image counts as new whatever it contains.
    must_deliver: bool,
    deliver_held: bool,
    use_shm: bool,
    failures: u32,
    retry_at: Instant,
    serial: u64,
    report: Report,
}

enum Slot {
    Dmabuf(DmabufImage),
    Shm(ShmImage, wgpu::Texture),
}

struct Report {
    since: Instant,
    captured: u32,
    delivered: u32,
    delay: Duration,
}

impl ToplevelSource {
    pub fn new(wayland: &Link, window: &Found) -> anyhow::Result<Self> {
        let state = &wayland.borrow().state;
        let toplevel = state.toplevels.iter().find(|toplevel| toplevel.identifier == window.id);
        let target = toplevel.context("this window cannot be captured")?.handle.clone();

        Ok(Self { wayland: wayland.clone(), target })
    }
}

impl Source for ToplevelSource {
    fn start(&self, device: &wgpu::Device, queue: &wgpu::Queue) -> anyhow::Result<Box<dyn Capture>> {
        let capture = Copies::new(self.target.clone(), device, queue);
        Ok(Box::new(ToplevelCapture { wayland: self.wayland.clone(), capture }))
    }

    fn is_closed(&self) -> bool {
        !self.wayland.borrow().state.toplevels.iter().any(|toplevel| toplevel.handle == self.target)
    }
}

impl Capture for ToplevelCapture {
    fn request(&mut self) -> anyhow::Result<()> {
        self.capture.request(&mut self.wayland.borrow_mut())
    }

    fn take(&mut self) -> anyhow::Result<Option<wgpu::Texture>> {
        self.capture.take(&mut self.wayland.borrow_mut())
    }

    fn pause(&mut self) {
        self.capture.pause();
    }

    fn redeliver(&mut self) {
        self.capture.redeliver();
    }
}

impl Copies {
    fn new(target: ExtForeignToplevelHandleV1, device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        Self {
            device: device.clone(),
            queue: queue.clone(),
            target,
            comparison: Comparison::new(device),
            session: None,
            constraints: Constraints::default(),
            resizing_since: None,
            slots: Vec::new(),
            pending: None,
            held: None,
            must_deliver: true,
            deliver_held: false,
            use_shm: std::env::var_os("SILMARIL_FORCE_SHM").is_some(),
            failures: 0,
            retry_at: Instant::now(),
            serial: 0,
            report: Report::new(),
        }
    }

    /// Asks for the next image, unless one is already on its way.
    fn request(&mut self, wayland: &mut Wayland) -> anyhow::Result<()> {
        if Instant::now() < self.retry_at {
            return Ok(());
        }

        self.restart_if_stopped(wayland)?;
        self.apply_constraints(wayland)?;
        if self.pending.is_none() && self.resizing_since.is_none() {
            self.start(wayland);
        }
        Ok(())
    }

    fn start(&mut self, wayland: &mut Wayland) {
        let Some(session) = &self.session else { return };
        let Some(index) = (0..self.slots.len()).find(|index| Some(*index) != self.held) else { return };

        self.serial += 1;
        wayland.state.frame = FrameState { serial: self.serial, ..FrameState::default() };

        let frame = session.create_frame(&wayland.handle, Serial(self.serial));
        frame.attach_buffer(self.slots[index].buffer());
        frame.damage_buffer(0, 0, self.constraints.width.cast_signed(), self.constraints.height.cast_signed());
        frame.capture();
        self.pending = Some((frame, index));
    }

    /// The new image, when there is one and it differs from the previous one.
    fn take(&mut self, wayland: &mut Wayland) -> anyhow::Result<Option<wgpu::Texture>> {
        let deliver_held = std::mem::take(&mut self.deliver_held);
        let Some(outcome) = wayland.state.frame.outcome.take() else {
            let held = self.held.filter(|_| deliver_held);
            return Ok(held.map(|held| self.slots[held].texture().clone()));
        };
        let Some((frame, index)) = self.pending.take() else { return Ok(None) };
        frame.destroy();

        if let Err(reason) = outcome {
            self.fail(reason);
            return Ok(None);
        }

        self.failures = 0;
        self.must_deliver |= deliver_held;
        let copied_at = wayland.state.frame.copied_at;
        let is_new = self.hold(index, wayland)?;
        self.report.add(is_new, copied_at);
        Ok(is_new.then(|| self.slots[index].texture().clone()))
    }

    /// Stops asking for images; the next one is delivered whatever it contains.
    fn pause(&mut self) {
        if let Some((frame, _)) = self.pending.take() {
            frame.destroy();
        }
        self.must_deliver = true;
    }

    /// Delivers the last image again, without waiting for the window to change.
    fn redeliver(&mut self) {
        self.deliver_held = true;
    }

    /// Takes the image of a slot from the compositor and gives the previous one back. Tells whether they differ.
    fn hold(&mut self, index: usize, wayland: &mut Wayland) -> anyhow::Result<bool> {
        let previous = self.held.replace(index);
        let current = &self.slots[index];
        let mut commands = Vec::new();

        match current {
            Slot::Dmabuf(image) => {
                image.wait_for_writes()?;
                commands.push(transfer(&self.device, &image.texture, Transfer::FromCompositor)?);
            }
            Slot::Shm(image, texture) => image.upload(&self.queue, texture),
        }

        let Some(previous) = previous.map(|previous| &self.slots[previous]) else {
            self.queue.submit(commands);
            self.must_deliver = false;
            return Ok(true);
        };

        commands.push(self.comparison.encode(&self.device, previous.texture(), current.texture()));
        if let Slot::Dmabuf(image) = previous {
            commands.push(self.settle(&image.texture));
            commands.push(transfer(&self.device, &image.texture, Transfer::ToCompositor)?);
        }

        let submission = self.queue.submit(commands).context("the device refused the comparison of two images")?;
        let differs = self.comparison.differs(&self.device, submission)?;

        // Only now is the device done with the previous image. Asking before the caller works on this one leaves the
        // compositor a whole refresh to answer.
        self.start(wayland);
        wayland.flush()?;
        Ok(std::mem::take(&mut self.must_deliver) || differs)
    }

    /// The consumer may have copied from the texture: wgpu brings it back to the layout the transfer starts from.
    fn settle(&self, texture: &wgpu::Texture) -> wgpu::CommandBuffer {
        let descriptor = wgpu::CommandEncoderDescriptor { label: Some("dmabuf settle") };
        let mut encoder = self.device.create_command_encoder(&descriptor);
        let transition = wgpu::TextureTransition { texture, selector: None, state: wgpu::TextureUses::RESOURCE };
        encoder.transition_resources(std::iter::empty(), std::iter::once(transition));
        encoder.finish()
    }

    fn fail(&mut self, reason: WEnum<FailureReason>) {
        if matches!(reason, WEnum::Value(FailureReason::BufferConstraints | FailureReason::Stopped)) {
            return;
        }

        self.failures += 1;
        self.retry_at = Instant::now() + RETRY;
        log::warn!("the compositor could not capture the window ({reason:?})");
        if self.failures >= MAX_FAILURES && !self.use_shm {
            self.fall_back();
        }
    }

    fn fall_back(&mut self) {
        log::warn!("capturing through shared memory, slower");
        self.use_shm = true;
        self.discard_slots();
    }

    fn restart_if_stopped(&mut self, wayland: &mut Wayland) -> anyhow::Result<()> {
        if self.session.is_some() && !wayland.state.session.stopped {
            return Ok(());
        }

        let sources: ExtForeignToplevelImageCaptureSourceManagerV1 = wayland.require(1)?;
        let manager: ExtImageCopyCaptureManagerV1 = wayland.require(1)?;
        if let Some(session) = self.session.take() {
            self.pause();
            session.destroy();
            self.retry_at = Instant::now() + RETRY;
        }

        self.serial += 1;
        wayland.state.session = SessionState::new(self.serial);
        let source = sources.create_source(&self.target, &wayland.handle, ());
        self.session = Some(manager.create_session(&source, Options::empty(), &wayland.handle, Serial(self.serial)));

        source.destroy();
        sources.destroy();
        manager.destroy();
        wayland.roundtrip()
    }

    fn apply_constraints(&mut self, wayland: &mut Wayland) -> anyhow::Result<()> {
        if let Some(constraints) = wayland.state.session.constraints.take()
            && constraints != self.constraints
        {
            self.constraints = constraints;
            self.resizing_since = (!self.slots.is_empty()).then(Instant::now);
        }

        if let Some(since) = self.resizing_since {
            if since.elapsed() < SETTLED {
                return Ok(());
            }
            self.resizing_since = None;
            self.discard_slots();
        }

        let is_empty = self.constraints.width == 0 || self.constraints.height == 0;
        if !self.slots.is_empty() || is_empty {
            return Ok(());
        }

        if !self.use_shm
            && let Err(error) = self.fill_with_dmabufs(wayland)
        {
            log::warn!("no image can be shared with the compositor: {error:#}");
            self.fall_back();
        }
        if self.use_shm {
            self.fill_with_shm(wayland)?;
        }
        Ok(())
    }

    fn fill_with_dmabufs(&mut self, wayland: &mut Wayland) -> anyhow::Result<()> {
        if self.constraints.card.is_some_and(|card| !is_same_card(&self.device, card)) {
            bail!("the compositor runs on another graphics card");
        }

        let offers = &self.constraints.dmabuf;
        let (format, fourcc) = preferred(offers.iter().map(|(fourcc, _)| *fourcc))?;
        let modifiers = offers.iter().filter(|offer| offer.0 == fourcc).flat_map(|offer| offer.1.iter().copied());
        let modifiers: Vec<u64> = modifiers.collect();
        let descriptor = self.descriptor(format, wgpu::TextureUsages::empty());

        let mut commands = Vec::new();
        for _ in 0..SLOTS {
            let image = DmabufImage::new(wayland, &self.device, &descriptor, fourcc, &modifiers)?;
            commands.push(transfer(&self.device, &image.texture, Transfer::Initial)?);
            self.slots.push(Slot::Dmabuf(image));
        }

        if let Some(Slot::Dmabuf(image)) = self.slots.first() {
            log::debug!(
                "capturing {}x{}, modifier {:#x}",
                descriptor.size.width,
                descriptor.size.height,
                image.modifier
            );
        }

        self.queue.submit(commands);
        self.wait_for_device();
        Ok(())
    }

    fn fill_with_shm(&mut self, wayland: &Wayland) -> anyhow::Result<()> {
        let (format, fourcc) = preferred(self.constraints.shm.iter().map(|format| shm_to_fourcc(*format)))?;
        let descriptor = self.descriptor(format, wgpu::TextureUsages::COPY_DST);

        for _ in 0..SLOTS {
            let (width, height) = (self.constraints.width, self.constraints.height);
            let image = ShmImage::new(wayland, fourcc_to_shm(fourcc), width, height)?;
            self.slots.push(Slot::Shm(image, self.device.create_texture(&descriptor)));
        }
        Ok(())
    }

    fn descriptor(&self, format: wgpu::TextureFormat, extra: wgpu::TextureUsages) -> wgpu::TextureDescriptor<'static> {
        wgpu::TextureDescriptor {
            label: Some("captured window"),
            size: wgpu::Extent3d {
                width: self.constraints.width,
                height: self.constraints.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC | extra,
            view_formats: &[],
            texture_binding_view_dimension: None,
        }
    }

    /// The raw transfers are invisible to wgpu: the images only go once the device is done with them.
    fn discard_slots(&mut self) {
        self.pause();
        if self.slots.is_empty() {
            return;
        }

        self.wait_for_device();
        self.held = None;
        self.slots.clear();
    }

    fn wait_for_device(&self) {
        if let Err(error) = self.device.poll(wgpu::PollType::wait_indefinitely()) {
            log::warn!("the device did not finish its work: {error}");
        }
    }
}

impl Drop for Copies {
    fn drop(&mut self) {
        self.discard_slots();
        if let Some(session) = self.session.take() {
            session.destroy();
        }
    }
}

impl Slot {
    fn buffer(&self) -> &WlBuffer {
        match self {
            Self::Dmabuf(image) => &image.buffer,
            Self::Shm(image, _) => &image.buffer,
        }
    }

    fn texture(&self) -> &wgpu::Texture {
        match self {
            Self::Dmabuf(image) => &image.texture,
            Self::Shm(_, texture) => texture,
        }
    }
}

impl Report {
    fn new() -> Self {
        Self { since: Instant::now(), captured: 0, delivered: 0, delay: Duration::ZERO }
    }

    fn add(&mut self, is_new: bool, copied_at: Duration) {
        self.captured += 1;
        self.delivered += u32::from(is_new);
        self.delay += monotonic_now().saturating_sub(copied_at);

        let elapsed = self.since.elapsed();
        if elapsed < REPORT_EVERY {
            return;
        }

        let rate = |count: u32| f64::from(count) / elapsed.as_secs_f64();
        log::debug!(
            "{:.1} images/s captured, {:.1} new, ready {:.2} ms after the copy started",
            rate(self.captured),
            rate(self.delivered),
            self.delay.as_secs_f64() * 1000.0 / f64::from(self.captured)
        );
        *self = Self::new();
    }
}

/// Clock of the timestamps given by the compositor.
fn monotonic_now() -> Duration {
    let now = rustix::time::clock_gettime(rustix::time::ClockId::Monotonic);
    Duration::try_from(now).unwrap_or_default()
}

const fn fourcc(code: &[u8; 4]) -> u32 {
    u32::from_le_bytes(*code)
}

/// Best first: 8 bits without alpha, since what is under a window is not part of the picture.
const FORMATS: [(wgpu::TextureFormat, u32); 5] = [
    (wgpu::TextureFormat::Bgra8Unorm, fourcc(b"XR24")),
    (wgpu::TextureFormat::Bgra8Unorm, fourcc(b"AR24")),
    (wgpu::TextureFormat::Rgba8Unorm, fourcc(b"XB24")),
    (wgpu::TextureFormat::Rgba8Unorm, fourcc(b"AB24")),
    (wgpu::TextureFormat::Rgb10a2Unorm, fourcc(b"XB30")),
];

fn preferred(offered: impl Iterator<Item = u32>) -> anyhow::Result<(wgpu::TextureFormat, u32)> {
    let offered: Vec<u32> = offered.collect();
    let format = FORMATS.into_iter().find(|(_, fourcc)| offered.contains(fourcc));
    format.ok_or_else(|| anyhow::anyhow!("no supported pixel format among {offered:x?}"))
}

/// `wl_shm` numbers its two oldest formats differently from DRM.
fn shm_to_fourcc(format: u32) -> u32 {
    match format {
        0 => fourcc(b"AR24"),
        1 => fourcc(b"XR24"),
        other => other,
    }
}

fn fourcc_to_shm(format: u32) -> u32 {
    match format {
        format if format == fourcc(b"AR24") => 0,
        format if format == fourcc(b"XR24") => 1,
        other => other,
    }
}
