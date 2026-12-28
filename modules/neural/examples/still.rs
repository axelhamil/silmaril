//! Runs the network on one picture, from the user's DLL to a PNG, on a Vulkan device of its own.
//!
//! ```text
//! cargo run --release --example still -- nvngx_dlssnr.dll in.png out.png [small|full] [expected.png]
//! ```
//!
//! With an expected picture, fails when the result is further from it than rounding explains.

#[cfg(target_os = "linux")]
#[path = "still/gpu.rs"]
mod gpu;

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("the neural engine only runs on Linux");
}

#[cfg(target_os = "linux")]
fn main() -> anyhow::Result<()> {
    linux::main()
}

#[cfg(target_os = "linux")]
mod linux {
    use std::{
        env,
        fs::File,
        io::{BufReader, BufWriter},
        path::Path,
        time::{Duration, Instant},
    };

    use anyhow::{Context, bail, ensure};
    use silmaril_neural::{
        Conditioning, NeuralPass,
        model::{self, Network},
    };

    use super::gpu::Gpu;

    const FRAMES: usize = 200;
    /// Mean difference with the expected picture, in 8-bit steps.
    const TOLERANCE: f64 = 0.05;

    struct Picture {
        width: u32,
        height: u32,
        rgb: Vec<u8>,
    }

    pub fn main() -> anyhow::Result<()> {
        let arguments: Vec<String> = env::args().skip(1).collect();
        let [dll, input, output, rest @ ..] = arguments.as_slice() else {
            bail!("usage: still nvngx_dlssnr.dll in.png out.png [small|full] [expected.png]");
        };
        let network = match rest.first().map(String::as_str) {
            None | Some("small") => Network::Small,
            Some("full") => Network::Full,
            Some(other) => bail!("unknown network {other}"),
        };

        let picture = read(Path::new(input))?;
        let enhanced = enhance(Path::new(dll), network, &picture)?;
        write(Path::new(output), &enhanced)?;

        match rest.get(1) {
            Some(expected) => compare(&enhanced, &read(Path::new(expected))?),
            None => Ok(()),
        }
    }

    fn enhance(dll: &Path, network: Network, picture: &Picture) -> anyhow::Result<Picture> {
        let models = env::temp_dir().join(format!("silmaril-still-{}", std::process::id()));
        let result = enhance_with(&models, dll, network, picture);
        let _ = std::fs::remove_dir_all(&models);
        result
    }

    fn enhance_with(models: &Path, dll: &Path, network: Network, picture: &Picture) -> anyhow::Result<Picture> {
        let started = Instant::now();
        model::import(dll, models)?;
        println!("import: {:.0?}", started.elapsed());
        let model = model::find(models, network).context("the DLL lacks this network")?;

        let gpu = Gpu::new(1)?;
        let started = Instant::now();
        // SAFETY: the device was created for the engine, is used by this thread only and outlives the pass.
        let mut pass = unsafe { NeuralPass::new(gpu.handles(0), &model, picture.width, picture.height) }?;
        println!("start: {:.0?}", started.elapsed());

        let proxy: Vec<f32> = picture.rgb.chunks_exact(3).flat_map(to_proxy).collect();
        gpu.upload(pass.input(), &proxy)?;
        time(&mut pass)?;

        let (stride, rows) = pass.full_size();
        let head = gpu.download(pass.output(), stride as usize * rows as usize * 4)?;
        compose(picture, &proxy, &head, stride as usize)
    }

    fn to_proxy(rgb: &[u8]) -> [f32; 4] {
        [rgb[0], rgb[1], rgb[2], u8::MAX].map(|value| f32::from(value) / 255.0)
    }

    fn time(pass: &mut NeuralPass) -> anyhow::Result<()> {
        let (mut gpu, mut wall) = (Vec::new(), Vec::new());
        for _ in 0..FRAMES {
            let started = Instant::now();
            // SAFETY: nothing else uses the queue.
            unsafe { pass.run(&Conditioning::default(), 0, None) }?;
            wall.push(started.elapsed());
            gpu.push(pass.gpu_time());
        }

        println!("gpu:  {}", summary(gpu));
        println!("wall: {}", summary(wall));
        Ok(())
    }

    fn summary(mut times: Vec<Duration>) -> String {
        times.sort();
        let at = |percent: usize| times[(times.len() - 1) * percent / 100];
        format!("median {:.2?}, p95 {:.2?}, max {:.2?}", at(50), at(95), at(100))
    }

    fn compose(picture: &Picture, proxy: &[f32], head: &[f32], stride: usize) -> anyhow::Result<Picture> {
        let width = picture.width as usize;
        let broken = head.iter().filter(|value| !value.is_finite()).count();
        ensure!(broken == 0, "{broken} values of the output are not finite");

        let rows = proxy.chunks_exact(width * 4).zip(head.chunks_exact(stride * 4));
        let rgb = rows
            .flat_map(|(proxy, head)| proxy.chunks_exact(4).zip(head.chunks_exact(4)))
            .flat_map(|(proxy, head)| [0, 1, 2].map(|channel| (proxy[channel] + head[channel] / 4.0).clamp(0.0, 1.0)))
            .map(|value| (value * 255.0).round() as u8)
            .collect();

        Ok(Picture { width: picture.width, height: picture.height, rgb })
    }

    fn compare(actual: &Picture, expected: &Picture) -> anyhow::Result<()> {
        ensure!((actual.width, actual.height) == (expected.width, expected.height), "the sizes differ");
        let differences = || actual.rgb.iter().zip(&expected.rgb).map(|(a, b)| a.abs_diff(*b));
        let mean = differences().map(f64::from).sum::<f64>() / actual.rgb.len() as f64;
        let (largest, changed) = (differences().max().unwrap_or(0), differences().filter(|&step| step > 0).count());

        println!("difference: mean {mean:.5}, max {largest}, {changed} of {} values", actual.rgb.len());
        ensure!(mean <= TOLERANCE, "too far from the expected picture");
        Ok(())
    }

    fn read(path: &Path) -> anyhow::Result<Picture> {
        let file = File::open(path).with_context(|| format!("cannot open {}", path.display()))?;
        let mut reader = png::Decoder::new(BufReader::new(file)).read_info()?;
        let mut rgb = vec![0; reader.output_buffer_size().context("a picture too large")?];
        let info = reader.next_frame(&mut rgb)?;
        ensure!(
            (info.color_type, info.bit_depth) == (png::ColorType::Rgb, png::BitDepth::Eight),
            "{} is not an 8-bit RGB picture",
            path.display()
        );

        Ok(Picture { width: info.width, height: info.height, rgb })
    }

    fn write(path: &Path, picture: &Picture) -> anyhow::Result<()> {
        let file = File::create(path).with_context(|| format!("cannot create {}", path.display()))?;
        let mut encoder = png::Encoder::new(BufWriter::new(file), picture.width, picture.height);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header()?.write_image_data(&picture.rgb)?;
        Ok(())
    }
}
