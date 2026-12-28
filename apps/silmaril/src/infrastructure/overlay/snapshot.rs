use std::{fs::File, io::BufWriter, path::Path, sync::mpsc::Sender, thread};

use anyhow::Context;
use png::{BitDepth, ColorType, Compression, Encoder};
use silmaril_render::{Download, Gpu};

pub type Outcome = Result<(), String>;

/// A texture the renderer can draw on, then read back.
pub fn canvas(gpu: &Gpu, (width, height): (u32, u32), format: wgpu::TextureFormat) -> wgpu::Texture {
    gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("snapshot"),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

/// Off the thread of the frames: a 4K picture takes longer to write than a frame lasts.
pub fn save(gpu: &Gpu, picture: Download, path: std::path::PathBuf, done: Sender<Outcome>) {
    let device = gpu.device.clone();

    thread::spawn(move || {
        let outcome = picture.wait(&device).and_then(|pixels| write(&path, picture.size(), &pixels));
        let _ = done.send(outcome.map_err(|error| format!("{error:#}")));
    });
}

/// Never over a file that is there.
fn write(path: &Path, (width, height): (u32, u32), pixels: &[u8]) -> anyhow::Result<()> {
    let file = File::create_new(path).with_context(|| format!("cannot write {}", path.display()))?;
    let mut encoder = Encoder::new(BufWriter::new(file), width, height);
    encoder.set_color(ColorType::Rgb);
    encoder.set_depth(BitDepth::Eight);
    encoder.set_compression(Compression::Fast);

    let mut writer = encoder.write_header()?;
    writer.write_image_data(pixels)?;
    writer.finish()?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_written_once() {
        let folder = tempfile::tempdir().expect("a folder");
        let path = folder.path().join("picture.png");

        write(&path, (2, 1), &[255, 0, 0, 0, 0, 255]).expect("written");

        assert!(std::fs::read(&path).expect("there").starts_with(b"\x89PNG"));
        assert!(write(&path, (2, 1), &[0; 6]).is_err());
    }
}
