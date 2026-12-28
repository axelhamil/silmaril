# Vendored code

Everything the neural engine is built from, so that `cargo build` needs no network, no Vulkan SDK and no Python.
No NVIDIA software or weights are in here.

| Directory | Upstream | Version | Licence |
|---|---|---|---|
| `opendlss-nr` | https://github.com/maanHimself/OpenDLSS-NR | commit `9d08f4184bbcb9d858e2fb7a7834ec0837a9d2f1` | MIT |
| `volk` | https://github.com/zeux/volk | `vulkan-sdk-1.4.357.0` | MIT |
| `vulkan-headers` | https://github.com/KhronosGroup/Vulkan-Headers | `v1.4.363` | Apache-2.0 or MIT |

## What was changed in `opendlss-nr`

Two pull requests, open upstream when this was vendored, both by labj1987:

- #8 at `f92c2ae430f9c609f8fc912adc97c398b3b8237c`: builds with GCC on Linux;
- #12 at `82899604a6081131362a5f022e993ea26519583d`: runs the small, 31-block network of DLL 310.9.16.

Then, for Silmaril:

- the command line tool, the verification, the demo and the code that creates a device are left out;
- `src/assets.h` is new: kernels come from a table embedded in the binary, never from a path;
- `vk::Context` and `nr::Model` free what they hold when their constructor throws, and are not copyable;
- destroying a `vk::Context` waits for its own queue, not for the device, whose other queues belong to other threads;
- `vk::EntryPoints` writes volk's global function pointers once for all live contexts, never under a running one;
- a buffer whose allocation fails is destroyed;
- the staging buffer is 32 MiB instead of 256;
- the activations and the raw tensors get their memory, and their contents, the first time a kernel is given them
  (`vk::Context::createBufferOnUse`): upstream gives it to every buffer of every route, a third of it never read;
- the activations after the 32-channel encoder live in the memory of the input features, which only block 0 reads, and
  hand it to one another stage by stage (`nr::Graph::reuseMemoryOf`): a part is only handed back behind a barrier;
- `nr::Model::auxOf` gives the split and the ViT blocks the aux values of a tensor without its matrix;
- `vk::Buffer::isForeign` marks a buffer the caller owns, for the history given with a frame;
- timestamps are reset from a command buffer, so `hostQueryReset` is not needed;
- `shaders/preprocess.comp` reads the previous output, already moved, from a second buffer, and
  `Kernels::preprocessFromProxy` binds it: the published kernel had no history, while `demo/shaders/nr_preprocess.comp`,
  which it follows, has one. Where its alpha is 0, the features are those of the published kernel;
- `nr::Graph::disableChaining` turns the chained kernels off for one graph.

## Generated files

`opendlss-nr/spirv` and `opendlss-nr/ptx` are the output of `opendlss-nr/scripts/build_shaders.sh`, from the sources
in `shaders` and `scripts/ptx`. They are committed because generating them takes glslang 16.6.0 and Python: a plain
`cargo build`, or one in a Nix sandbox, must not depend on either, and the bytes that run must be the ones that were
tested. The script reproduces them byte for byte. To do so, put glslang at `opendlss-nr/tools/glslang/bin/glslang`, run
the script, then copy `build/shaders/*.spv` to `spirv` and `build/ptx/*.ptx` to `ptx`. Do not commit `tools` or `build`.
