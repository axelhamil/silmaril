//! Copies the window out of each image: the compositor gets its buffers back at once, and may lend larger ones.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::os::fd::{BorrowedFd, OwnedFd};
use std::rc::Rc;

use anyhow::{Context, bail};

use super::library::{Region, SpaBuffer, SpaData};
use super::pod::{self, Agreed, Pod};
use super::stream::Stream;
use crate::infrastructure::linux::contracts::{Capture, Source};
use crate::infrastructure::linux::copies::{Copies, Part, Picture};
use crate::infrastructure::linux::dmabuf::{self, Plane};

/// Best first: without alpha, since what is under a window is not part of the picture.
const FORMATS: [(u32, wgpu::TextureFormat); 4] = [
    (pod::BGRX, wgpu::TextureFormat::Bgra8Unorm),
    (pod::BGRA, wgpu::TextureFormat::Bgra8Unorm),
    (pod::RGBX, wgpu::TextureFormat::Rgba8Unorm),
    (pod::RGBA, wgpu::TextureFormat::Rgba8Unorm),
];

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
    stream: Rc<Stream>,
    live: Rc<Live>,
    copies: Copies,
    /// Buffers of the compositor, by descriptor.
    lent: HashMap<i64, wgpu::Texture>,
    is_active: bool,
    use_memory: bool,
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
            stream,
            live: self.live.clone(),
            copies: Copies::new(device, queue),
            lent: HashMap::new(),
            is_active: true,
            use_memory,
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
        let stream = self.stream.clone();
        let locked = stream.lock();

        if locked.take_renewed() {
            self.lent.clear();
        }
        let (Some(image), Some(agreed)) = (locked.newest(), locked.agreed()) else {
            return Ok(self.copies.held());
        };
        // SAFETY: the buffer is dequeued, so its description is valid and does not change until `image` is dropped.
        let Some((data, crop)) = (unsafe { image.buffer.buffer.as_ref().and_then(|buffer| describe(buffer)) }) else {
            return Ok(None);
        };

        let part = crop.or_else(|| self.live.part.get());
        match self.copy(data, agreed, part) {
            Err(error) if data.kind == pod::DMABUF && !self.use_memory => {
                log::warn!("capturing through memory, slower: {error:#}");
                self.use_memory = true;
                locked.renegotiate(&offers(self.copies.device(), true));
                Ok(None)
            }
            copied => copied,
        }
    }

    fn pause(&mut self) {
        self.is_active = false;
        self.copies.forget();
        self.stream.lock().set_active(false);
    }

    fn redeliver(&mut self) {
        self.copies.redeliver();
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
    fn copy(&mut self, data: &SpaData, agreed: Agreed, crop: Option<Region>) -> anyhow::Result<Option<wgpu::Texture>> {
        let format = FORMATS.iter().find(|(id, _)| *id == agreed.format).context("unexpected pixel format")?.1;
        let part = visible_part(agreed, crop).context("the window has no size")?;

        if data.kind == pod::DMABUF {
            let lent = self.lent(data, format, agreed)?;
            return self.copies.copy(&Picture::Lent(&lent), part, format);
        }

        // SAFETY: the buffer is dequeued, and stays so during the copy.
        let picture = unsafe { pixels(data)? };
        self.copies.copy(&picture, part, format)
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
        let texture = dmabuf::import(self.copies.device(), format, size, file, &plane)?;

        log::debug!("lent {}x{}, modifier {modifier:#x}", size.width, size.height);
        self.lent.insert(data.fd, texture.clone());
        Ok(texture)
    }
}

/// # Safety
///
/// `data` must belong to a dequeued buffer, during the whole life of the result.
unsafe fn pixels(data: &SpaData) -> anyhow::Result<Picture<'_>> {
    if data.data.is_null() {
        bail!("the image is in a kind of memory that cannot be read");
    }

    // SAFETY: PipeWire mapped `max_size` bytes at this address until the buffer is given back, and the chunk is valid.
    let (bytes, chunk) =
        unsafe { (std::slice::from_raw_parts(data.data.cast::<u8>(), data.max_size as usize), *data.chunk) };
    let bytes = bytes.get(chunk.offset as usize..).context("the image is cut")?;
    Ok(Picture::Pixels { bytes, stride: u32::try_from(chunk.stride)? })
}

/// Never past the image.
fn visible_part(agreed: Agreed, crop: Option<Region>) -> Option<Part> {
    let whole = Region { x: 0, y: 0, width: agreed.width, height: agreed.height };
    let crop = crop.unwrap_or(whole);
    let (left, top) = (u32::try_from(crop.x).ok()?, u32::try_from(crop.y).ok()?);
    let width = crop.width.min(agreed.width.checked_sub(left)?);
    let height = crop.height.min(agreed.height.checked_sub(top)?);

    (width > 0 && height > 0).then_some(Part { left, top, width, height })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_is_cut_out_of_a_larger_image() {
        let image = Agreed { format: 8, width: 1920, height: 1080, modifier: None };
        let part = |x, y, width, height| visible_part(image, Some(Region { x, y, width, height }));

        let whole = Part { left: 0, top: 0, width: 1920, height: 1080 };
        assert_eq!(visible_part(image, None), Some(whole));
        assert_eq!(part(10, 20, 800, 600), Some(Part { left: 10, top: 20, width: 800, height: 600 }));
        assert_eq!(
            part(1900, 0, 800, 600),
            Some(Part { left: 1900, top: 0, width: 20, height: 600 }),
            "never past the image"
        );
        assert_eq!(part(2000, 0, 800, 600), None);
        assert_eq!(part(-1, 0, 800, 600), None);
    }
}
