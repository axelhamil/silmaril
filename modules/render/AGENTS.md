# silmaril-render

## GPU

- A `Renderer` lives on one thread, the one that submits to `gpu.queue`. Only the loads of the network, of RTX Video and of Anime4K run elsewhere.
- On Linux the device is opened by hand (`infrastructure/vulkan/linux.rs`): queue 0 for wgpu, queue 1 of family 0 for the engine, and a queue of the optical flow family when there is one. Without a second queue, the neural pass is unavailable; do not share queue 0.
- wgpu does not know about the engine's queue, nor about CUDA: submit and wait before `NeuralPass::run` and `SuperResolution::run`, and put a memory barrier before what reads its output.
- An engine that cannot open or run degrades to a picture without it, with a reason for the UI. It never fails the frame.
- Every load that takes video memory holds `engine::take_video_memory`: RTX Video checks what is free, then takes it. When the pictures themselves do not fit, `render` fails with a sentence: a lack of memory never panics.
- While `Renderer::is_building_network`, never configure nor drop a surface: wgpu calls `vkDeviceWaitIdle` there, which races with the submissions of the build and loses the GPU.
- At most one network exists: the old one is freed before the next is built, for video memory. A resize waits for the size to settle (`domain/settling.rs`), for the network and for RTX Video.
- The files named below without a folder are in `infrastructure/wgpu`.
- WGSL is prefixed with `shaders/common.wgsl`, whose `Params` must match `params.rs` byte for byte.

## Picture

- No step may count on its place: `domain/plan.rs` gives each its size, and the order comes from the settings. The default order is held by `tests/pictures/default-order.png`; redraw it (`SILMARIL_REDRAW`) only for a change of the picture that is wanted.
- A setting at its neutral value records no pass and changes no pixel.
- An upscaler that cannot run hands the frame to FSR 1, with a reason for the UI (`EngineState`).
- The color step is one pass, `grade.rs`, whatever is asked. Only the sharpness can be done by the final draw, when it is the last step.
- No image processing of our own: each algorithm is a port of a published one under a permissive licence, or a formula as published. Its origin and commit open the file, its notice goes in `THIRD_PARTY_NOTICES.md`, and a test compares it with the original (`tests/references`, written by `tooling/references/grade.py`).
- A `.cube` file comes from anywhere: `domain/grade/cube.rs` checks its size before it allocates, and a bad one leaves the picture as it is, with a reason for the UI.
- The notices of ported code (`THIRD_PARTY_NOTICES.md` here) must follow the binaries.
- `shaders/anime4k` is written by `tooling/anime4k/convert.py` from a pinned commit: change the script, never the shaders.

## Stability

- `motion.rs` asks the optical flow hardware where things were, on a queue of its own, while the network runs. `neural.motion-search` sets how careful it is, and `off` gives vectors of zero. Without that hardware there is no stability, and no home made search replaces it.
- Only what the network changed has a past, never the picture: the source goes through untouched, so nothing of it can trail.
- Two methods. NVIDIA's gives the network its previous result, moved (`network_history.wgsl`): the loop of its runtime, with a seed that counts the frames of the shot, and 1 pass only. The other is the TAA of Intel on the change (`taa.wgsl`). On film TAA is steadier, faces included: the network redraws its detail at the slightest shift or recompression, which its own past does not cure.
- It works at the size of the network (`Key`) and knows nothing of what comes before or after: keep it so.
- A cut empties the past of both (`cut.rs`): the last shot would haunt the network for some 30 frames, and TAA where the colours happen to match. Settings that change what the network draws must be in `Recipe`, or the old look lingers.
- What becomes of the change afterwards (`change.*`, in `blend.wgsl`) is not in `Recipe`: it applies once the change is steady.

## Testing

- Tests return early, and pass, without a GPU: green CI proves nothing about the picture. Run them on a real one, with `SILMARIL_MODELS=<imported models folder>` for the network test.
- `WGPU_VALIDATION=1` reports `StandaloneSpirv-None-10684` at shader creation: it comes from naga, not from our code.
