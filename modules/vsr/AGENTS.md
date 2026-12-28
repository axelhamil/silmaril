# silmaril-vsr

## NVIDIA's package

- Nothing of it enters the repository, a fixture or a package: the user installs it, `silmaril rtx-video install` downloads it from NVIDIA. NVIDIA's licence also forbids publishing measurements: no timing or score of RTX Video in the code, docs, commits or PRs.
- `InstallRtxVideo` asks for the agreement to the licence before the first byte. It ends on the fact `RtxVideoInstalled`, and `RemoveRtxVideo` on `RtxVideoRemoved`: this crate does not know that an overlay exists.
- Nothing links to it. Libraries are opened by full path, dependencies first, with `RTLD_GLOBAL`: a library already loaded is found by its name, which spares `LD_LIBRARY_PATH`. The folder must keep the layout of the wheel, as some find others by relative path.
- Sizes are checked against the wheel's `RECORD` before the first load: a library that was cut raises SIGBUS in `dlopen`, which kills the overlay.
- They are never unloaded: they start threads.
- Each load keeps 2 file descriptors for ever, inside NVIDIA's libraries, which crash the process once out of them: load as rarely as possible. The overlay raises its limit when it starts.
- `RELEASE` (`domain/package/release.rs`) pins the version and its checksum. A new version may rename the network file and change the enum values: check both, and the look, before moving the pin.

## Vulkan and CUDA

- The effect takes no semaphore. The caller submits and waits before `run`, which returns once the output is written.
- The stream is made with `CU_STREAM_DEFAULT`: part of the effect runs on the default stream, and with a non blocking one, or an asynchronous run, the output is that of the previous frame.
- The effect takes its working memory on its first run, and never again. When it is missing, the library says nothing and writes at addresses that lead nowhere (Xid 31, CUDA error 700), which kills every CUDA context of the process: `LoadedEffect::prepare` checks what is free first, against the bound of `memory.rs`.
- The CUDA context is current per thread: enter it before any other call.
- Drop order: the effect, its CUDA mappings, then the Vulkan buffers, once the GPU no longer uses them.
