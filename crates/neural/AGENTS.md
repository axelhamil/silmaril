# silmaril-neural

## Device and queue

- The caller creates the Vulkan device. `DeviceFeatures::enable` goes last on the create info, never in wgpu-hal's `open_with_callback`: wgpu-hal pushes its structs after the callback, and a repeated `sType` is invalid.
- A new feature goes in both `FEATURE_STRUCTS` and `FEATURES`, with its `VulkanXXFeatures` alias if it was promoted.
- The engine submits only on the queue it is given, while another thread renders on queue 0. Never `vkDeviceWaitIdle`, which needs every queue idle: use `vkQueueWaitIdle`. `tests/shared_device.rs` proves it, by hand (ignored by default): run it after any change to the lifetime of a pass.
- Passes alive at the same time share one Vulkan instance: volk's entry points are process globals.
- Input and output buffers belong to the pass. wgpu wraps them with `from_raw_externally_owned` (`from_raw` destroys them) and drops them first.
- `NeuralPass::new` takes a noticeable time: never in a frame.

## Engine

- `vendor/opendlss-nr` is patched: record every change in `vendor/README.md`.
- `spirv/` and `ptx/` are generated and committed so that a build needs no glslang or Python. Regenerate with `scripts/build_shaders.sh` as that README says, never edit them.
- Keep `LICENSE*` and `NOTICE*` under `vendor/`: packaging copies them from there.
- Release builds compile the C++ on Ubuntu 22.04 (GCC 11).
- `model::import` parses the user's DLL as data. Nothing may load or execute it.
