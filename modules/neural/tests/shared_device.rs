//! Passes come and go on one thread while another renders on the same device, each on queues of its own.
//!
//! Needs a supported GPU and imported models. The point is what the validation layer has to say, so run it under the
//! layer, set to stop the process at the first error:
//!
//! ```text
//! SILMARIL_MODELS=<import destination> VK_INSTANCE_LAYERS=VK_LAYER_KHRONOS_validation \
//! VK_KHRONOS_VALIDATION_THREAD_SAFETY=true VK_KHRONOS_VALIDATION_VALIDATE_SYNC=true \
//! VK_KHRONOS_VALIDATION_DEBUG_ACTION=VK_DBG_LAYER_ACTION_LOG_MSG,VK_DBG_LAYER_ACTION_BREAK \
//! cargo test --release -p silmaril-neural --test shared_device -- --ignored --nocapture
//! ```
#![cfg(target_os = "linux")]

#[path = "../examples/still/gpu.rs"]
mod gpu;

use std::{
    env, fs,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    sync::{
        Barrier,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};

use anyhow::{Context, ensure};
use gpu::Gpu;
use silmaril_neural::{
    Conditioning, NeuralPass,
    model::{self, Model, Network},
};

const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;
const ROUNDS: usize = 12;

const RENDERED_QUEUE: u32 = 1;
const BUILT_QUEUE: u32 = 2;

#[test]
#[ignore = "needs a supported GPU and imported models"]
fn passes_come_and_go_while_another_thread_renders() -> anyhow::Result<()> {
    let models = env::var_os("SILMARIL_MODELS").context("SILMARIL_MODELS is not set")?;
    let sound = model::find(Path::new(&models), Network::Small).context("the small network is not imported")?;
    let incomplete = incomplete(&sound)?;

    let gpu = Gpu::new(3)?;
    let (started, finished) = (Barrier::new(2), AtomicBool::new(false));

    let frames = thread::scope(|scope| {
        let renderer = scope.spawn(|| render(&gpu, &sound, &started, &finished));
        started.wait();
        let built = build_and_destroy(&gpu, &sound, &incomplete);
        finished.store(true, Ordering::Relaxed);
        built.and(renderer.join().expect("the renderer does not panic"))
    })?;

    println!("{frames} frames rendered meanwhile");
    ensure!(frames > ROUNDS, "too few frames to have met the builds");
    Ok(())
}

/// Copies on the first queue and runs the network on the second, as the renderer does.
fn render(gpu: &Gpu, model: &Model, started: &Barrier, finished: &AtomicBool) -> anyhow::Result<usize> {
    // SAFETY: the device outlives the pass, and this thread alone uses this queue.
    let pass = unsafe { NeuralPass::new(gpu.handles(RENDERED_QUEUE), model, WIDTH, HEIGHT) };
    started.wait();
    let mut pass = pass?;

    let picture = vec![0.5; (WIDTH * HEIGHT * 4) as usize];
    let (stride, rows) = pass.full_size();
    let mut first = None;
    let mut frames = 0;
    while !finished.load(Ordering::Relaxed) {
        gpu.upload(pass.input(), &picture)?;
        // SAFETY: this thread alone uses this queue.
        unsafe { pass.run(&Conditioning::default(), 0, None) }?;
        let output = gpu.download(pass.output(), (stride * rows * 4) as usize)?;

        ensure!(*first.get_or_insert_with(|| output.clone()) == output, "frame {frames} differs from the first");
        frames += 1;
    }

    Ok(frames)
}

fn build_and_destroy(gpu: &Gpu, sound: &Model, incomplete: &Model) -> anyhow::Result<()> {
    let missing = Model { network: Network::Small, directory: PathBuf::from("/nonexistent") };
    // SAFETY: the device outlives the passes, and this thread alone uses this queue.
    let build =
        |model: &Model, width, height| unsafe { NeuralPass::new(gpu.handles(BUILT_QUEUE), model, width, height) };

    for _ in 0..ROUNDS {
        let mut pass = build(sound, WIDTH, HEIGHT)?;
        // SAFETY: as above.
        unsafe { pass.run(&Conditioning::default(), 0, None) }?;
        drop(pass);

        ensure!(build(&missing, WIDTH, HEIGHT).is_err(), "built without a model");
        ensure!(build(sound, 16, 16).is_err(), "built below the smallest size");
        ensure!(build(incomplete, WIDTH, HEIGHT).is_err(), "built without one of its tensors");
    }

    Ok(())
}

/// A network whose last tensor is not found, so that the build fails at its very end.
fn incomplete(model: &Model) -> anyhow::Result<Model> {
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join("incomplete-model");
    if directory.exists() {
        fs::remove_dir_all(&directory)?;
    }
    fs::create_dir_all(&directory)?;
    symlink(fs::canonicalize(model.directory.join("model"))?, directory.join("model"))?;

    let manifest = fs::read_to_string(model.directory.join("manifest.json"))?;
    let renamed = manifest.replace("\"block30.", "\"absent30.");
    ensure!(renamed != manifest, "the manifest has no block 30");
    fs::write(directory.join("manifest.json"), renamed)?;

    Ok(Model { network: model.network, directory })
}
