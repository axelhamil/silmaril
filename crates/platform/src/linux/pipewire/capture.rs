//! Copies the window out of each image: the compositor gets its buffers back at once, and may lend larger ones.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::os::fd::{BorrowedFd, OwnedFd};
use std::rc::Rc;
use std::time::{Duration, Instant};

use anyhow::{Context, bail};

use super::library::{Region, SpaBuffer, SpaData};
use super::pod::{self, Agreed, Pod};
use super::stream::Stream;
use crate::linux::dmabuf::{self, Plane, Transfer, settle, transfer};
use crate::linux::duplicates::Comparison;
use crate::linux::ports::{Capture, Source};

/// Best first: without alpha, since what is under a window is not part of the picture.
const FORMATS: [(u32, wgpu::TextureFormat); 4] = [
    (8, wgpu::TextureFormat::Bgra8Unorm),
    (12, wgpu::TextureFormat::Bgra8Unorm),
    (7, wgpu::TextureFormat::Rgba8Unorm),
    (11, wgpu::TextureFormat::Rgba8Unorm),
];
const REPORT_EVERY: Duration = Duration::from_secs(5);

/// A window that the desktop records for us.
pub struct Recording {
    /// The connection the portal opened. Taken by the first capture.
    remote: RefCell<Option<OwnedFd>>,
    node: u32,
    /// Ends the recording when dropped, and tells when the desktop did.
    session: Box<dyn RecordingSession>,
    live: Rc<Live>,
}

/// What a recording and who follows its window tell each other.
#[derive(Default)]
pub struct Live {
    stream: RefCell<Option<Rc<Stream>>>,
    /// The part of the images to show, all of it when there is none.
    part: Cell<Option<Region>>,
}

impl Live {
    /// What the desktop calls the window, and the size of its images, once they are known.
    pub fn recorded(&self) -> Option<(String, (u32, u32))> {
        self.stream.borrow().as_ref()?.recorded()
    }

    pub fn show_only(&self, part: Region) {
        self.part.set(Some(part));
    }
}

pub trait RecordingSession {
    fn is_closed(&self) -> bool;
}

struct Images {
    device: wgpu::Device,
    queue: wgpu::Queue,
    stream: Rc<Stream>,
    live: Rc<Live>,
    comparison: Comparison,
    /// Buffers of the compositor, by descriptor.
    lent: HashMap<i64, wgpu::Texture>,
    /// The last image, then the one before.
    slots: [Option<wgpu::Texture>; 2],
    must_deliver: bool,
    deliver_held: bool,
    is_active: bool,
    use_memory: bool,
    report: Report,
}

struct Report {
    since: Instant,
    captured: u32,
    delivered: u32,
    spent: Duration,
}

impl Recording {
    pub fn new(remote: Option<OwnedFd>, node: u32, session: Box<dyn RecordingSession>) -> Self {
        Self { remote: RefCell::new(remote), node, session, live: Rc::default() }
    }

    pub fn live(&self) -> Rc<Live> {
        self.live.clone()
    }
}

impl Source for Recording {
    fn start(&self, device: &wgpu::Device, queue: &wgpu::Queue) -> anyhow::Result<Box<dyn Capture>> {
        let use_memory = std::env::var_os("SILMARIL_FORCE_SHM").is_some();
        let stream = Rc::new(Stream::connect(self.remote.take(), self.node, &offers(device, use_memory))?);
        *self.live.stream.borrow_mut() = Some(stream.clone());

        Ok(Box::new(Images {
            device: device.clone(),
            queue: queue.clone(),
            stream,
            live: self.live.clone(),
            comparison: Comparison::new(device),
            lent: HashMap::new(),
            slots: [None, None],
            must_deliver: true,
            deliver_held: false,
            is_active: true,
            use_memory,
            report: Report::new(),
        }))
    }

    fn is_closed(&self) -> bool {
        let reason = self.live.stream.borrow().as_ref().and_then(|stream| stream.ended());
        if let Some(reason) = &reason {
            log::info!("the capture ended: {reason}");
        }
        reason.is_some() || self.session.is_closed()
    }
}

fn offers(device: &wgpu::Device, use_memory: bool) -> Vec<Pod> {
    let shared = FORMATS.iter().filter(|_| !use_memory).filter_map(|(id, format)| {
        let modifiers = dmabuf::importable_modifiers(device, *format).unwrap_or_default();
        (!modifiers.is_empty()).then(|| pod::offer(*id, &modifiers))
    });
    shared.chain(FORMATS.iter().map(|(id, _)| pod::offer(*id, &[]))).collect()
}

impl Capture for Images {
    fn events(&self) -> Option<BorrowedFd<'_>> {
        Some(self.stream.events())
    }

    /// The compositor sends an image when the window changes: there is nothing to ask but to go on.
    fn request(&mut self) -> anyhow::Result<()> {
        if !self.is_active {
            self.is_active = true;
            self.stream.lock().set_active(true);
        }
        Ok(())
    }

    fn take(&mut self) -> anyhow::Result<Option<wgpu::Texture>> {
        let started = Instant::now();
        let deliver_held = std::mem::take(&mut self.deliver_held);
        let stream = self.stream.clone();
        let locked = stream.lock();

        if locked.take_renewed() {
            self.lent.clear();
        }
        let (Some(image), Some(agreed)) = (locked.newest(), locked.agreed()) else {
            return Ok(self.slots[0].clone().filter(|_| deliver_held));
        };
        // SAFETY: the buffer is dequeued, so its description is valid and does not change until `image` is dropped.
        let Some((data, crop)) = (unsafe { image.buffer.buffer.as_ref().and_then(|buffer| describe(buffer)) }) else {
            return Ok(None);
        };

        let part = crop.or_else(|| self.live.part.get());
        let commands = match self.copy(data, agreed, part) {
            Ok(commands) => commands,
            Err(error) if data.kind == pod::DMABUF && !self.use_memory => {
                log::warn!("capturing through memory, slower: {error:#}");
                self.use_memory = true;
                locked.renegotiate(&offers(&self.device, true));
                return Ok(None);
            }
            Err(error) => return Err(error),
        };

        self.must_deliver |= deliver_held;
        let is_new = self.finish(commands)?;
        drop(image);
        self.report.add(is_new, started.elapsed());
        Ok(self.slots[0].clone().filter(|_| is_new))
    }

    fn pause(&mut self) {
        self.is_active = false;
        self.must_deliver = true;
        self.stream.lock().set_active(false);
    }

    fn redeliver(&mut self) {
        self.deliver_held = true;
    }
}

/// The pixels of an image and the part of them that is the window. `None` for an image without a picture.
///
/// # Safety
///
/// `buffer` must be dequeued.
unsafe fn describe(buffer: &SpaBuffer) -> Option<(&SpaData, Option<Region>)> {
    // SAFETY: the arrays have the announced lengths, and a crop is a region.
    let (data, crop) = unsafe {
        let metas = match buffer.n_metas {
            0 => &[],
            count => std::slice::from_raw_parts(buffer.metas, count as usize),
        };
        let crop = metas.iter().find(|meta| meta.kind == pod::VIDEO_CROP && meta.size >= 16 && !meta.data.is_null());
        let data = (buffer.n_datas > 0).then(|| &*buffer.datas)?;
        (data, crop.map(|meta| meta.data.cast::<Region>().read_unaligned()))
    };

    const CORRUPTED: i32 = 1;
    // SAFETY: the chunk of a dequeued buffer is valid.
    let chunk = unsafe { data.chunk.as_ref()? };
    let has_picture = chunk.size > 0 && chunk.flags & CORRUPTED == 0;
    has_picture.then_some((data, crop.filter(|crop| crop.width > 0 && crop.height > 0)))
}

impl Images {
    fn copy(
        &mut self,
        data: &SpaData,
        agreed: Agreed,
        crop: Option<Region>,
    ) -> anyhow::Result<Vec<wgpu::CommandBuffer>> {
        let format = FORMATS.iter().find(|(id, _)| *id == agreed.format).context("unexpected pixel format")?.1;
        let (left, top, width, height) = visible_part(agreed, crop).context("the window has no size")?;
        self.slots.swap(0, 1);
        let target = self.slot(format, width, height);

        if data.kind != pod::DMABUF {
            self.upload(data, &target, (left, top))?;
            return Ok(Vec::new());
        }

        let lent = self.lent(data, format, agreed)?;
        let from =
            wgpu::TexelCopyTextureInfo { origin: wgpu::Origin3d { x: left, y: top, z: 0 }, ..lent.as_image_copy() };
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("window") });
        encoder.copy_texture_to_texture(from, target.as_image_copy(), target.size());

        Ok(vec![
            transfer(&self.device, &lent, Transfer::FromCompositor)?,
            encoder.finish(),
            settle(&self.device, &lent),
            transfer(&self.device, &lent, Transfer::ToCompositor)?,
        ])
    }

    fn slot(&mut self, format: wgpu::TextureFormat, width: u32, height: u32) -> wgpu::Texture {
        let size = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
        if let Some(slot) = self.slots[0].as_ref().filter(|slot| slot.size() == size && slot.format() == format) {
            return slot.clone();
        }

        log::debug!("capturing {width}x{height}");
        let usage =
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST;
        let slot = self.device.create_texture(&dmabuf::descriptor("captured window", format, size, usage));
        self.slots[0] = Some(slot.clone());
        slot
    }

    fn lent(&mut self, data: &SpaData, format: wgpu::TextureFormat, agreed: Agreed) -> anyhow::Result<wgpu::Texture> {
        // SAFETY: the buffer is dequeued: its descriptor is open and its chunk valid.
        let (file, chunk) = unsafe { (BorrowedFd::borrow_raw(i32::try_from(data.fd)?), *data.chunk) };
        dmabuf::wait_for_writes(file)?;
        if let Some(texture) = self.lent.get(&data.fd) {
            return Ok(texture.clone());
        }

        let modifier = agreed.modifier.context("a shared image without a layout")?;
        let stride = u32::try_from(chunk.stride)?;
        let size = wgpu::Extent3d { width: agreed.width, height: agreed.height, depth_or_array_layers: 1 };
        let plane = Plane { modifier, offset: chunk.offset, stride };
        let texture = dmabuf::import(&self.device, format, size, file, &plane)?;

        log::debug!("lent {}x{}, modifier {modifier:#x}", size.width, size.height);
        self.lent.insert(data.fd, texture.clone());
        Ok(texture)
    }

    fn upload(&self, data: &SpaData, target: &wgpu::Texture, (left, top): (u32, u32)) -> anyhow::Result<()> {
        if data.data.is_null() {
            bail!("the image is in a kind of memory that cannot be read");
        }

        // SAFETY: PipeWire mapped `max_size` bytes at this address until the buffer is given back, and the chunk is valid.
        let (pixels, chunk) =
            unsafe { (std::slice::from_raw_parts(data.data.cast::<u8>(), data.max_size as usize), *data.chunk) };
        let stride = u32::try_from(chunk.stride)?;
        let start = chunk.offset as usize + top as usize * stride as usize + left as usize * 4;
        let needed = (target.height() as usize - 1) * stride as usize + target.width() as usize * 4;
        let pixels = pixels.get(start..).filter(|pixels| pixels.len() >= needed).context("the image is cut")?;

        let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride), rows_per_image: None };
        self.queue.write_texture(target.as_image_copy(), &pixels[..needed], layout, target.size());
        Ok(())
    }

    /// Waits for the copy, after which the buffer can go back. Tells whether the image is another one than the last.
    fn finish(&mut self, mut commands: Vec<wgpu::CommandBuffer>) -> anyhow::Result<bool> {
        let must_deliver = std::mem::take(&mut self.must_deliver);
        let [Some(current), previous] = &self.slots else { return Ok(false) };
        let Some(previous) = previous.as_ref().filter(|previous| previous.size() == current.size()) else {
            self.queue.submit(commands);
            self.device.poll(wgpu::PollType::wait_indefinitely())?;
            return Ok(true);
        };

        commands.push(self.comparison.encode(&self.device, previous, current));
        let submission = self.queue.submit(commands).context("the device refused the comparison of two images")?;
        Ok(self.comparison.differs(&self.device, submission)? || must_deliver)
    }
}

/// Left, top, width and height, inside the image.
fn visible_part(agreed: Agreed, crop: Option<Region>) -> Option<(u32, u32, u32, u32)> {
    let whole = Region { x: 0, y: 0, width: agreed.width, height: agreed.height };
    let crop = crop.unwrap_or(whole);
    let (left, top) = (u32::try_from(crop.x).ok()?, u32::try_from(crop.y).ok()?);
    let width = crop.width.min(agreed.width.checked_sub(left)?);
    let height = crop.height.min(agreed.height.checked_sub(top)?);

    (width > 0 && height > 0).then_some((left, top, width, height))
}

impl Report {
    fn new() -> Self {
        Self { since: Instant::now(), captured: 0, delivered: 0, spent: Duration::ZERO }
    }

    fn add(&mut self, is_new: bool, spent: Duration) {
        self.captured += 1;
        self.delivered += u32::from(is_new);
        self.spent += spent;

        let elapsed = self.since.elapsed();
        if elapsed < REPORT_EVERY {
            return;
        }

        let rate = |count: u32| f64::from(count) / elapsed.as_secs_f64();
        log::debug!(
            "{:.1} images/s captured, {:.1} new, {:.2} ms to take one",
            rate(self.captured),
            rate(self.delivered),
            self.spent.as_secs_f64() * 1000.0 / f64::from(self.captured)
        );
        *self = Self::new();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_is_cut_out_of_a_larger_image() {
        let image = Agreed { format: 8, width: 1920, height: 1080, modifier: None };
        let part = |x, y, width, height| visible_part(image, Some(Region { x, y, width, height }));

        assert_eq!(visible_part(image, None), Some((0, 0, 1920, 1080)));
        assert_eq!(part(10, 20, 800, 600), Some((10, 20, 800, 600)));
        assert_eq!(part(1900, 0, 800, 600), Some((1900, 0, 20, 600)), "never past the image");
        assert_eq!(part(2000, 0, 800, 600), None);
        assert_eq!(part(-1, 0, 800, 600), None);
    }
}
