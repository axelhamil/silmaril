//! Images copied out of buffers that belong to someone else, and compared with the one before.

use std::time::{Duration, Instant};

use anyhow::Context;

use super::dmabuf::{self, Transfer, settle, transfer};
use super::duplicates::Comparison;

const REPORT_EVERY: Duration = Duration::from_secs(5);

pub struct Copies {
    device: wgpu::Device,
    queue: wgpu::Queue,
    comparison: Comparison,
    /// The last image, then the one before.
    slots: [Option<wgpu::Texture>; 2],
    must_deliver: bool,
    deliver_held: bool,
    report: Report,
}

/// An image that is only valid during the copy.
pub enum Picture<'a> {
    Lent(&'a wgpu::Texture),
    Pixels { bytes: &'a [u8], stride: u32 },
}

/// What to copy of a picture, inside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    pub left: u32,
    pub top: u32,
    pub width: u32,
    pub height: u32,
}

struct Report {
    since: Instant,
    captured: u32,
    delivered: u32,
    spent: Duration,
}

impl Copies {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        Self {
            device: device.clone(),
            queue: queue.clone(),
            comparison: Comparison::new(device),
            slots: [None, None],
            must_deliver: true,
            deliver_held: false,
            report: Report::new(),
        }
    }

    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    /// The next image counts as a new one, whatever it contains.
    pub fn forget(&mut self) {
        self.must_deliver = true;
    }

    /// The last image is wanted again.
    pub fn redeliver(&mut self) {
        self.deliver_held = true;
    }

    /// The last image, when it is wanted again and no newer one came.
    pub fn held(&mut self) -> Option<wgpu::Texture> {
        let is_wanted = std::mem::take(&mut self.deliver_held);
        self.slots[0].clone().filter(|_| is_wanted)
    }

    /// Returns once the copy is done, after which the picture can go back. `None` when it is the same as the last one.
    pub fn copy(
        &mut self,
        picture: &Picture<'_>,
        part: Part,
        format: wgpu::TextureFormat,
    ) -> anyhow::Result<Option<wgpu::Texture>> {
        let started = Instant::now();
        self.slots.swap(0, 1);
        let target = self.slot(format, part);

        let commands = match picture {
            Picture::Lent(lent) => self.blit(lent, &target, part)?,
            Picture::Pixels { bytes, stride } => {
                self.upload(bytes, *stride, &target, part)?;
                Vec::new()
            }
        };
        self.must_deliver |= std::mem::take(&mut self.deliver_held);
        let is_new = self.finish(commands)?;

        self.report.add(is_new, started.elapsed());
        Ok(is_new.then_some(target))
    }

    fn slot(&mut self, format: wgpu::TextureFormat, Part { width, height, .. }: Part) -> wgpu::Texture {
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

    fn blit(
        &self,
        lent: &wgpu::Texture,
        target: &wgpu::Texture,
        Part { left, top, .. }: Part,
    ) -> anyhow::Result<Vec<wgpu::CommandBuffer>> {
        let from =
            wgpu::TexelCopyTextureInfo { origin: wgpu::Origin3d { x: left, y: top, z: 0 }, ..lent.as_image_copy() };
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("window") });
        encoder.copy_texture_to_texture(from, target.as_image_copy(), target.size());

        Ok(vec![
            transfer(&self.device, lent, Transfer::FromCompositor)?,
            encoder.finish(),
            settle(&self.device, lent),
            transfer(&self.device, lent, Transfer::ToCompositor)?,
        ])
    }

    fn upload(&self, bytes: &[u8], stride: u32, target: &wgpu::Texture, part: Part) -> anyhow::Result<()> {
        let start = part.top as usize * stride as usize + part.left as usize * 4;
        let needed = (part.height as usize - 1) * stride as usize + part.width as usize * 4;
        let bytes = bytes.get(start..).and_then(|bytes| bytes.get(..needed)).context("the image is cut")?;

        let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride), rows_per_image: None };
        self.queue.write_texture(target.as_image_copy(), bytes, layout, target.size());
        Ok(())
    }

    /// Waits for the copy, and tells whether the image is another one than the last.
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
    use std::io::Write as _;

    use async_io::block_on;

    use super::*;

    /// `None` without a graphics card, and says so past the test harness, which hides what a passing test prints.
    fn open_gpu() -> Option<(wgpu::Device, wgpu::Queue)> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::VULKAN,
            ..wgpu::InstanceDescriptor::new_without_display_handle_from_env()
        });
        let opened = block_on(async {
            let adapter = instance.request_adapter(&wgpu::RequestAdapterOptions::default()).await?;
            anyhow::Ok(adapter.request_device(&wgpu::DeviceDescriptor::default()).await?)
        });

        opened.inspect_err(|error| skipped(&format!("no GPU: {error:#}"))).ok()
    }

    fn skipped(reason: &str) {
        let test = std::thread::current();
        let _ = writeln!(std::io::stderr(), "test {} ... skipped, {reason}", test.name().unwrap_or("?"));
    }

    #[test]
    fn an_image_is_delivered_when_it_changed_or_is_wanted_again() {
        const SIZE: (u32, u32) = (20, 12);
        let Some((device, queue)) = open_gpu() else { return };
        let mut copies = Copies::new(&device, &queue);
        let is_delivered = |copies: &mut Copies, bytes: &[u8]| {
            let picture = Picture::Pixels { bytes, stride: SIZE.0 * 4 };
            let part = Part { left: 0, top: 0, width: SIZE.0, height: SIZE.1 };
            copies.copy(&picture, part, wgpu::TextureFormat::Bgra8Unorm).expect("copied").is_some()
        };
        let still = [40; (SIZE.0 * SIZE.1 * 4) as usize];
        let (mut other_alpha, mut moved) = (still, still);
        other_alpha[3] = 0;
        moved[still.len() - 2] = 41;

        assert!(is_delivered(&mut copies, &still));
        assert!(!is_delivered(&mut copies, &still));
        assert!(!is_delivered(&mut copies, &other_alpha), "nobody sees it");
        assert!(is_delivered(&mut copies, &moved), "one pixel, in the last corner");
        assert!(!is_delivered(&mut copies, &moved));

        copies.forget();
        assert!(is_delivered(&mut copies, &moved));
        copies.redeliver();
        assert!(copies.held().is_some());
        assert!(copies.held().is_none());
    }
}
