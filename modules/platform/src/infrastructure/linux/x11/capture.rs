//! XComposite keeps the picture of a window apart, whatever covers it; XDamage tells when it is drawn.

use std::os::fd::{AsFd, OwnedFd};

use anyhow::{Context, bail, ensure};
use rustix::fs::{MemfdFlags, ftruncate, memfd_create};
use rustix::mm::{MapFlags, ProtFlags, mmap, munmap};
use x11rb::connection::{Connection as _, RequestConnection as _};
use x11rb::protocol::composite::{ConnectionExt as _, Redirect};
use x11rb::protocol::damage::{ConnectionExt as _, ReportLevel};
use x11rb::protocol::dri3::{self, ConnectionExt as _};
use x11rb::protocol::shm::{self, ConnectionExt as _};
use x11rb::protocol::xproto::{
    ChangeWindowAttributesAux, ConnectionExt as _, EventMask, GetGeometryReply, ImageFormat, Pixmap, Window,
};

use super::Link;
use crate::infrastructure::linux::contracts::{Capture, Source};
use crate::infrastructure::linux::copies::{Copies, Part, Picture};
use crate::infrastructure::linux::dmabuf::{self, Plane};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8Unorm;

pub struct WindowSource {
    x11: Link,
    window: Window,
}

struct Images {
    x11: Link,
    window: Window,
    damage: u32,
    copies: Copies,
    importable: Vec<u64>,
    picture: Option<WindowPicture>,
}

/// The picture of the window, until it is resized or hidden.
struct WindowPicture {
    x11: Link,
    pixmap: Pixmap,
    /// With the border of the window.
    size: (u16, u16),
    border: u16,
    pixels: Pixels,
}

enum Pixels {
    /// On the graphics card.
    Shared(wgpu::Texture, OwnedFd),
    Copied(Memory),
}

/// Memory that the X server writes to.
struct Memory {
    x11: Link,
    segment: shm::Seg,
    address: std::ptr::NonNull<u8>,
    length: usize,
}

impl WindowSource {
    pub fn new(x11: &Link, window: Window) -> anyhow::Result<Self> {
        let connection = &x11.connection;
        let depth = connection.get_geometry(window)?.reply()?.depth;
        ensure!(matches!(depth, 24 | 32), "windows with {depth} bits per pixel cannot be captured, only 24 and 32");

        let events = ChangeWindowAttributesAux::new().event_mask(EventMask::STRUCTURE_NOTIFY);
        connection.change_window_attributes(window, &events)?.check()?;
        connection.composite_redirect_window(window, Redirect::AUTOMATIC)?.check()?;
        x11.followed.set(Some(window));
        Ok(Self { x11: x11.clone(), window })
    }
}

impl Source for WindowSource {
    fn start(&self, device: &wgpu::Device, queue: &wgpu::Queue) -> anyhow::Result<Box<dyn Capture>> {
        let damage = self.x11.connection.generate_id()?;
        self.x11.connection.damage_create(damage, self.window, ReportLevel::NON_EMPTY)?.check()?;
        self.x11.drawn.set(true);

        Ok(Box::new(Images {
            x11: self.x11.clone(),
            window: self.window,
            damage,
            copies: Copies::new(device, queue),
            importable: importable(&self.x11, device),
            picture: None,
        }))
    }

    fn is_closed(&self) -> bool {
        self.x11.followed.get() != Some(self.window)
    }
}

impl Drop for WindowSource {
    fn drop(&mut self) {
        let _ = self.x11.connection.composite_unredirect_window(self.window, Redirect::AUTOMATIC);
        let _ = self.x11.connection.flush();
    }
}

/// Image layouts the graphics card can read, none when the X server cannot share its pictures.
fn importable(x11: &Link, device: &wgpu::Device) -> Vec<u64> {
    let use_memory = std::env::var_os("SILMARIL_FORCE_SHM").is_some();
    let connection = &x11.connection;
    let has_dri3 = connection.extension_information(dri3::X11_EXTENSION_NAME).is_ok_and(|found| found.is_some());
    if use_memory || !has_dri3 {
        return Vec::new();
    }

    let version = connection.dri3_query_version(1, 2).ok().and_then(|version| version.reply().ok());
    let is_recent = version.is_some_and(|version| (version.major_version, version.minor_version) >= (1, 2));
    if is_recent { dmabuf::importable_modifiers(device, FORMAT).unwrap_or_default() } else { Vec::new() }
}

impl Capture for Images {
    /// The X server tells when the window is drawn: there is nothing to ask.
    fn request(&mut self) -> anyhow::Result<()> {
        Ok(())
    }

    fn take(&mut self) -> anyhow::Result<Option<wgpu::Texture>> {
        if !self.x11.drawn.take() {
            return Ok(self.copies.held());
        }

        let taken = self.copy();
        if taken.is_err() && self.x11.connection.get_window_attributes(self.window)?.reply().is_err() {
            self.x11.followed.set(None);
            return Ok(None);
        }
        taken
    }

    /// The picture is another one when the window comes back.
    fn pause(&mut self) {
        self.picture = None;
        self.copies.forget();
        self.x11.drawn.set(true);
    }

    fn redeliver(&mut self) {
        self.copies.redeliver();
    }
}

impl Images {
    fn copy(&mut self) -> anyhow::Result<Option<wgpu::Texture>> {
        // Before the copy: what is drawn during it is told again.
        self.x11.connection.damage_subtract(self.damage, x11rb::NONE, x11rb::NONE)?;
        let geometry = self.x11.connection.get_geometry(self.window)?.reply()?;

        let picture = match self.picture.take().filter(|picture| picture.fits(&geometry)) {
            Some(picture) => picture,
            None => WindowPicture::of(&self.x11, self.window, &geometry, self.copies.device(), &self.importable)?,
        };
        let picture = self.picture.insert(picture);

        let border = u32::from(picture.border);
        let (width, height) = (u32::from(geometry.width), u32::from(geometry.height));
        let part = Part { left: border, top: border, width, height };
        match &mut picture.pixels {
            Pixels::Shared(texture, file) => {
                dmabuf::wait_for_writes(file.as_fd())?;
                self.copies.copy(&Picture::Lent(texture), part, FORMAT)
            }
            Pixels::Copied(memory) => {
                let stride = u32::from(picture.size.0) * 4;
                let bytes = memory.read(picture.pixmap, picture.size)?;
                self.copies.copy(&Picture::Pixels { bytes, stride }, part, FORMAT)
            }
        }
    }
}

impl Drop for Images {
    fn drop(&mut self) {
        let _ = self.x11.connection.damage_destroy(self.damage);
    }
}

impl WindowPicture {
    fn of(
        x11: &Link,
        window: Window,
        geometry: &GetGeometryReply,
        device: &wgpu::Device,
        importable: &[u64],
    ) -> anyhow::Result<Self> {
        let pixmap = x11.connection.generate_id()?;
        x11.connection.composite_name_window_pixmap(window, pixmap)?.check()?;

        let size = outer_size(geometry);
        let pixels = share(x11, pixmap, size, device, importable).or_else(|error| {
            log::debug!("capturing through memory, slower: {error:#}");
            Memory::new(x11, usize::from(size.0) * usize::from(size.1) * 4).map(Pixels::Copied)
        });
        if pixels.is_err() {
            x11.connection.free_pixmap(pixmap)?;
        }
        Ok(Self { x11: x11.clone(), pixmap, size, border: geometry.border_width, pixels: pixels? })
    }

    fn fits(&self, geometry: &GetGeometryReply) -> bool {
        self.size == outer_size(geometry) && self.border == geometry.border_width
    }
}

impl Drop for WindowPicture {
    fn drop(&mut self) {
        let _ = self.x11.connection.free_pixmap(self.pixmap);
    }
}

fn outer_size(geometry: &GetGeometryReply) -> (u16, u16) {
    (geometry.width + 2 * geometry.border_width, geometry.height + 2 * geometry.border_width)
}

fn share(
    x11: &Link,
    pixmap: Pixmap,
    (width, height): (u16, u16),
    device: &wgpu::Device,
    importable: &[u64],
) -> anyhow::Result<Pixels> {
    ensure!(!importable.is_empty(), "the X server and the graphics card share no picture");
    let shared = x11.connection.dri3_buffers_from_pixmap(pixmap)?.reply()?;
    let ([file], [stride], [offset]) = (&shared.buffers[..], &shared.strides[..], &shared.offsets[..]) else {
        bail!("the picture is in several parts");
    };
    ensure!(importable.contains(&shared.modifier), "the graphics card cannot read layout {:#x}", shared.modifier);

    let size = wgpu::Extent3d { width: width.into(), height: height.into(), depth_or_array_layers: 1 };
    let plane = Plane { modifier: shared.modifier, offset: *offset, stride: *stride };
    let texture = dmabuf::import(device, FORMAT, size, file.as_fd(), &plane)?;
    log::debug!("lent {width}x{height}, modifier {:#x}", shared.modifier);
    Ok(Pixels::Shared(texture, file.as_fd().try_clone_to_owned()?))
}

impl Memory {
    fn new(x11: &Link, length: usize) -> anyhow::Result<Self> {
        let file = memfd_create("silmaril", MemfdFlags::CLOEXEC)?;
        ftruncate(&file, length as u64)?;
        // SAFETY: a fresh shared mapping of a file we just sized, unmapped in `drop`.
        let address = unsafe { mmap(std::ptr::null_mut(), length, ProtFlags::READ, MapFlags::SHARED, &file, 0)? };
        let address = std::ptr::NonNull::new(address.cast()).context("no memory for the images")?;

        let segment = x11.connection.generate_id()?;
        let memory = Self { x11: x11.clone(), segment, address, length };
        let attached = x11.connection.shm_attach_fd(segment, file, false)?.check();
        attached.context("the X server is on another computer, or too old to share memory")?;
        Ok(memory)
    }

    /// Borrows the memory for as long as the result lives: the next image overwrites it.
    fn read(&mut self, pixmap: Pixmap, (width, height): (u16, u16)) -> anyhow::Result<&[u8]> {
        let everything = u32::MAX;
        let format = ImageFormat::Z_PIXMAP.into();
        self.x11.connection.shm_get_image(pixmap, 0, 0, width, height, everything, format, self.segment, 0)?.reply()?;

        // SAFETY: the mapping is `length` bytes long, and the server only writes to it for the request above. It
        // answered, and `self` stays borrowed until the result goes, so no other request is made meanwhile.
        Ok(unsafe { std::slice::from_raw_parts(self.address.as_ptr(), self.length) })
    }
}

impl Drop for Memory {
    fn drop(&mut self) {
        let _ = self.x11.connection.shm_detach(self.segment);
        // SAFETY: same address and length as the mapping made in `new`, and no slice outlives `self`.
        if let Err(error) = unsafe { munmap(self.address.as_ptr().cast(), self.length) } {
            log::warn!("could not unmap a capture buffer: {error}");
        }
    }
}
