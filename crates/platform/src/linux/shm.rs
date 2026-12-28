//! Shared memory buffer, used when the graphics cards of the compositor and of the device cannot share an image.

use std::os::fd::AsFd;
use std::ptr::NonNull;

use rustix::fs::{MemfdFlags, ftruncate, memfd_create};
use rustix::mm::{MapFlags, ProtFlags, mmap, munmap};
use wayland_client::WEnum;
use wayland_client::protocol::{wl_buffer::WlBuffer, wl_shm::WlShm};

use super::wayland::Wayland;

pub struct ShmImage {
    pub buffer: WlBuffer,
    pixels: NonNull<u8>,
    length: usize,
    stride: u32,
}

impl ShmImage {
    pub fn new(wayland: &Wayland, format: u32, width: u32, height: u32) -> anyhow::Result<Self> {
        let format = WEnum::<wayland_client::protocol::wl_shm::Format>::from(format)
            .into_result()
            .map_err(|_| anyhow::anyhow!("unknown shared memory format"))?;
        let shm: WlShm = wayland.require(1)?;
        let stride = width * 4;
        let length = stride as usize * height as usize;

        let file = memfd_create("silmaril", MemfdFlags::CLOEXEC)?;
        ftruncate(&file, length as u64)?;
        // SAFETY: a fresh shared mapping of a file we just sized, unmapped in `drop`.
        let pixels = unsafe { mmap(std::ptr::null_mut(), length, ProtFlags::READ, MapFlags::SHARED, &file, 0)? };
        let pixels = NonNull::new(pixels.cast()).ok_or(rustix::io::Errno::NOMEM)?;

        let pool = shm.create_pool(file.as_fd(), i32::try_from(length)?, &wayland.handle, ());
        let (width, height, stride_) = (width.cast_signed(), height.cast_signed(), stride.cast_signed());
        let buffer = pool.create_buffer(0, width, height, stride_, format, &wayland.handle, ());
        pool.destroy();

        Ok(Self { buffer, pixels, length, stride })
    }

    pub fn upload(&self, queue: &wgpu::Queue, texture: &wgpu::Texture) {
        // SAFETY: the mapping is `length` bytes long and the compositor only writes to it between `capture` and
        // `ready`, never while a delivered image is uploaded.
        let pixels = unsafe { std::slice::from_raw_parts(self.pixels.as_ptr(), self.length) };
        let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(self.stride), rows_per_image: None };
        queue.write_texture(texture.as_image_copy(), pixels, layout, texture.size());
    }
}

impl Drop for ShmImage {
    fn drop(&mut self) {
        self.buffer.destroy();
        // SAFETY: same address and length as the mapping made in `new`, and no slice outlives `upload`.
        if let Err(error) = unsafe { munmap(self.pixels.as_ptr().cast(), self.length) } {
            log::warn!("could not unmap a capture buffer: {error}");
        }
    }
}
