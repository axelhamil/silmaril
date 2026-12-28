# Third-party notices

Silmaril is under the [MIT License](LICENSE). It builds on the work below. The Rust crates keep their own licences: `Cargo.lock` lists them, and `RUST-CRATES.txt` in every package holds the texts.

Silmaril is not affiliated with, endorsed by, or supported by NVIDIA Corporation or Advanced Micro Devices, Inc. DLSS is a trademark of NVIDIA Corporation, RTX is another, FidelityFX a trademark of AMD, all named only to say what the software is compatible with. This repository and its releases contain no NVIDIA software or weights. RTX Video is downloaded from NVIDIA by the user, under NVIDIA's licence.

## Code

| Work | Where | Licence |
| --- | --- | --- |
| [OpenDLSS-NR](https://github.com/maanHimself/OpenDLSS-NR), Copyright (c) 2026 maan: the Vulkan implementation of the network, and its temporal loop | `modules/neural/vendor/opendlss-nr`, vendored, and `modules/render/src/infrastructure/wgpu/shaders/network_history.wgsl`, ported to WGSL | MIT, `LICENSE` and `NOTICE` in the folder |
| [volk](https://github.com/zeux/volk), Copyright (c) 2018-2026 Arseny Kapoulkine: Vulkan loader | `modules/neural/vendor/volk`, vendored | MIT, `LICENSE.md` in the folder |
| [Vulkan-Headers](https://github.com/KhronosGroup/Vulkan-Headers), Copyright 2015-2026 The Khronos Group Inc. | `modules/neural/vendor/vulkan-headers`, vendored | Apache-2.0 or MIT, `LICENSE.md` in the folder |
| [FidelityFX Super Resolution 1](https://github.com/GPUOpen-Effects/FidelityFX-FSR), Copyright (c) 2021 Advanced Micro Devices, Inc.: EASU and RCAS | `modules/render/src/infrastructure/wgpu/shaders`, ported to WGSL | MIT, text below |
| [Anime4K](https://github.com/bloc97/Anime4K), Copyright (c) 2019-2021 bloc97: the networks Upscale CNN x2 VL and Restore CNN S, with their weights | `modules/render/src/infrastructure/wgpu/shaders/anime4k`, converted to WGSL | MIT, text below |
| [PySceneDetect](https://github.com/Breakthrough/PySceneDetect), Copyright (C) 2014, Brandon Castellano: the score that tells a cut | `modules/render/src/infrastructure/wgpu/shaders/cut.wgsl`, ported to WGSL | BSD 3-Clause, text below |
| [TAA](https://github.com/GameTechDev/TAA), Copyright (c) 2019-2020, Intel Corporation, with parts of MiniEngine, Copyright (c) 2013-2015 Microsoft: temporal antialiasing | `modules/render/src/infrastructure/wgpu/shaders/taa.wgsl`, ported to WGSL | MIT, text below |
| [fast_blind_video_consistency](https://github.com/phoenix104104/fast_blind_video_consistency), Copyright (c) 2018 UC Merced Vision and Learning Lab: the visibility mask | `modules/render/src/infrastructure/wgpu/shaders/taa.wgsl`, ported to WGSL | MIT, text below |
| [FXAA of three.js](https://github.com/mrdoob/three.js), Copyright © 2010-2026 three.js authors, by Jasper Flick and Dave Hoskins: edge smoothing | `modules/render/src/infrastructure/wgpu/shaders/edges.wgsl`, ported to WGSL | MIT, text in `modules/render/THIRD_PARTY_NOTICES.md` |
| [OpenColorIO](https://github.com/AcademySoftwareFoundation/OpenColorIO), Copyright Contributors to the OpenColorIO Project: tone, wheels and hues | `modules/render/src/domain/grade` and `src/infrastructure/wgpu/shaders/grade.wgsl`, ported to Rust and WGSL | BSD-3-Clause, text in `modules/render/THIRD_PARTY_NOTICES.md` |
| [SweetFX](https://github.com/CeeJayDK/SweetFX), Copyright (c) 2014 CeeJayDK: vibrance and vignette | `modules/render/src/infrastructure/wgpu/shaders`, ported to WGSL | MIT, text in `modules/render/THIRD_PARTY_NOTICES.md` |
| [Deband of ReShade](https://github.com/crosire/reshade-shaders/tree/slim), Copyright (c) 2015 Niklas Haas, modified by JPulowski | `modules/render/src/infrastructure/wgpu/shaders/deband.wgsl`, ported to WGSL | MIT, text in `modules/render/THIRD_PARTY_NOTICES.md` |
| [webgl-noise](https://github.com/stegu/webgl-noise), Copyright (C) 2011 Ashima Arts, 2011-2016 Stefan Gustavson: the field of the grain | `modules/render/src/infrastructure/wgpu/shaders/noise.wgsl`, ported to WGSL | MIT, text in `modules/render/THIRD_PARTY_NOTICES.md` |
| [Maxine VFX SDK](https://github.com/NVIDIA-Maxine/Maxine-VFX-SDK), Copyright (c) 2020-2021 NVIDIA Corporation: the C interface of its MIT headers | `modules/vsr/src/infrastructure/engine/linux/vfx.rs`, declared again in Rust | MIT, text below |

### FidelityFX Super Resolution 1

Copyright (c) 2021 Advanced Micro Devices, Inc. All rights reserved.

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

### Anime4K

Copyright (c) 2019 bloc97

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

### PySceneDetect

Copyright (C) 2014, Brandon Castellano

Redistribution and use in source and binary forms, with or without modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright notice, this list of conditions and the following disclaimer in the documentation and/or other materials provided with the distribution.

3. Neither the name of the copyright holder nor the names of its contributors may be used to endorse or promote products derived from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

### Intel TAA, MiniEngine and fast_blind_video_consistency

Copyright (c) 2019-2020, Intel Corporation

Copyright (c) 2013-2015 Microsoft

Copyright (c) 2018 UC Merced Vision and Learning Lab

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

### Maxine VFX SDK, headers only

Copyright (c) 2020-2021 NVIDIA Corporation

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

## Control panel

The files are in `apps/silmaril/assets/fonts`, with their licences.

| Work | Where | Licence |
| --- | --- | --- |
| [Geist and Geist Mono](https://github.com/vercel/geist-font), Copyright 2026 The Geist Project Authors | `Geist.ttf`, `GeistMono.ttf` | SIL Open Font License 1.1, `OFL.txt` |
| [Lucide](https://github.com/lucide-icons/lucide), Copyright (c) 2026 Lucide Icons and Contributors: icons, some derived from Feather, Copyright (c) 2013-present Cole Bemis | `lucide-subset.ttf`, a subset of the Lucide font | ISC, and MIT for the Feather icons, `LUCIDE-LICENSE.txt` |
| [shadcn/ui](https://github.com/shadcn-ui/ui), Copyright (c) 2023 shadcn: look of the components, rewritten for egui | `apps/silmaril/src/presentation/panel` | MIT, text below |

### shadcn/ui

Copyright (c) 2023 shadcn

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

## Wayland protocol

`modules/platform/protocols/cosmic-toplevel-info-unstable-v1.xml`, from [cosmic-protocols](https://github.com/pop-os/cosmic-protocols), without its descriptions:

Copyright © 2018 Ilia Bozhinov  
Copyright © 2020 Isaac Freund  
Copyright © 2024 Victoria Brekenfeld  
Permission to use, copy, modify, distribute, and sell this  
software and its documentation for any purpose is hereby granted  
without fee, provided that the above copyright notice appear in  
all copies and that both that copyright notice and this permission  
notice appear in supporting documentation, and that the name of  
the copyright holders not be used in advertising or publicity  
pertaining to distribution of the software without specific,  
written prior permission.  The copyright holders make no  
representations about the suitability of this software for any  
purpose.  It is provided "as is" without express or implied  
warranty.  
THE COPYRIGHT HOLDERS DISCLAIM ALL WARRANTIES WITH REGARD TO THIS  
SOFTWARE, INCLUDING ALL IMPLIED WARRANTIES OF MERCHANTABILITY AND  
FITNESS, IN NO EVENT SHALL THE COPYRIGHT HOLDERS BE LIABLE FOR ANY  
SPECIAL, INDIRECT OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES  
WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN  
AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION,  
ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF  
THIS SOFTWARE.



## Wordmark

[Crimson Pro](https://github.com/Fonthausen/CrimsonPro), Copyright 2018 The Crimson Pro Project Authors: SIL Open Font License 1.1. The wordmark of `assets/hero-dark.svg` and `assets/hero-light.svg` is set in it and saved as outlines; the font itself is not distributed.

## Images

The before and after pictures in `assets/` are frames of the films below. They belong to the studios named here and are shown to compare the picture before and after processing. They are not covered by the MIT licence of this project, and a picture is removed on request of its rights holder. Changes made: frames cropped, enlarged and placed side by side, or animated with a moving bar, the right side processed by Silmaril.

- *The Lord of the Rings: The Fellowship of the Ring* and *The Two Towers*, © New Line Productions.
- *Blade Runner 2049*, © 2017 Alcon Entertainment, LLC.
- *Star Wars: The Phantom Menace*, © Lucasfilm Ltd.
- *Rocky*, © 1976 Metro-Goldwyn-Mayer Studios Inc.
- *2001: A Space Odyssey*, © 1968 Turner Entertainment Co.

The icon, `packaging/silmaril.svg`, is the tengwa silmë, [Tengwa silme.svg](https://commons.wikimedia.org/wiki/File:Tengwa_silme.svg) by Tasnu Arakun on Wikimedia Commons, in the public domain, drawn from the Tengwar Eldamar font by Måns Björkman. Changes made: recoloured, slightly thickened, placed on a rounded square.
