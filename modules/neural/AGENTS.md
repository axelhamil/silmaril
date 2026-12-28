# silmaril-neural

## Device and queue

- The caller creates the Vulkan device. `DeviceFeatures::enable` goes last on the create info, never in wgpu-hal's `open_with_callback`: wgpu-hal pushes its structs after the callback, and a repeated `sType` is invalid.
- A new feature goes in both `FEATURE_STRUCTS` and `FEATURES`, with its `VulkanXXFeatures` alias if it was promoted.
- The engine submits only on the queue it is given, while another thread renders on queue 0. Never `vkDeviceWaitIdle`, which needs every queue idle: use `vkQueueWaitIdle`. `tests/shared_device.rs` proves it, by hand (ignored by default): run it after any change to the lifetime of a pass.
- Passes alive at the same time share one Vulkan instance: volk's entry points are process globals.
- Input and output buffers belong to the pass. wgpu wraps them with `from_raw_externally_owned` (`from_raw` destroys them) and drops them first.
- `NeuralPass::new` takes a noticeable time: never in a frame.

## Optical flow

- `infrastructure/vulkan/flow.rs` drives `VK_NV_optical_flow`. It is apart from the network and optional: never put it in the required extensions.
- Its buffers are shared by two queue families, so no ownership is handed over. The vectors go from now to the past, in 1/32 of a pixel.

## Engine

- DLSS 5 is OpenDLSS-NR, used as published: our job is the plumbing around it. Its kernels and shaders are never rewritten here; a fix goes upstream first.
- The few patches in `vendor/opendlss-nr` only make it fit our device and build: record every change in `vendor/README.md`, and drop it when upstream has it.
- `spirv/` and `ptx/` of `vendor/opendlss-nr` are generated and committed so that a build needs no glslang or Python. Regenerate them as `vendor/README.md` says, never edit them.
- Keep `LICENSE*` and `NOTICE*` under `vendor/`: packaging copies them from there.
- Release builds compile the C++ on Ubuntu 22.04 (GCC 11).
- `ImportModel` ends on the fact `ModelImported`. Who holds an engine open reacts to it: this crate does not know that an overlay exists.
- `model::import` parses the user's DLL as data. Nothing may load or execute it.
- The engine trusts the length of some tensors: `domain/shape.rs` checks them all, at import and before a load. An update of the engine that changes the architecture changes that table.
