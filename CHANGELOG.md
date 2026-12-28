# Changelog

## 0.1.0 (2026-12-28)


### ⚠ BREAKING CHANGES

* **settings:** name each setting with the words of the panel
* **settings:** read only the current names and scale of the settings file

### Features

* **neural:** let dlss 5 follow its own past, as in games ([6fae4bf](https://github.com/axelhamil/silmaril/commit/6fae4bfa258a0810362704d787993c7780b0ceb7))
* **neural:** run the DLSS 5 networks on the caller's Vulkan device ([3de91a7](https://github.com/axelhamil/silmaril/commit/3de91a74a71346a25599d63766e4cb83f4cd8c89))
* **neural:** steady dlss 5 with the taa of intel ([474cf0d](https://github.com/axelhamil/silmaril/commit/474cf0d1e9029c9edfb3b5861d69db9ea90231f3))
* **panel:** choose the order of the steps and the output size ([98e448f](https://github.com/axelhamil/silmaril/commit/98e448f71624404452a30fb417b96e635538d6c1))
* **panel:** give the control panel the look of shadcn/ui ([0578ece](https://github.com/axelhamil/silmaril/commit/0578ece5a6df3ee7994d9815a26251b80774911f))
* **panel:** guide the user step by step and explain every setting ([5eda470](https://github.com/axelhamil/silmaril/commit/5eda470f1c8e2ac76102daa3892792b6aa88e809))
* **panel:** offer to try RTX Video again once it has stopped ([b043d70](https://github.com/axelhamil/silmaril/commit/b043d7045ca623f9d8683851404a5b69a8ca4a32))
* **panel:** say when a newer version is out ([7c05eb5](https://github.com/axelhamil/silmaril/commit/7c05eb57d89ca87d22be28ef77a4e16d182ef079))
* **panel:** show where RTX Video stands in the status card ([76577c1](https://github.com/axelhamil/silmaril/commit/76577c16ca24719512721a5858ecf7323d20f250))
* **platform:** capture a window and cover it on linux ([5e4cac0](https://github.com/axelhamil/silmaril/commit/5e4cac0ccbb8f49c3e28909dda851cf1654ca511))
* **platform:** capture a window and show the overlay on macOS ([9c556e5](https://github.com/axelhamil/silmaril/commit/9c556e5c15807f0500660f6ca788ac87418d11bc))
* **platform:** follow the window on COSMIC ([b38bccb](https://github.com/axelhamil/silmaril/commit/b38bccb4fd5d68569bb97ccb70bd39608cd3ad06))
* **platform:** follow the window on KDE Plasma ([f642208](https://github.com/axelhamil/silmaril/commit/f642208e7b52b354d5c3e8b95590667b3e971910))
* **platform:** follow the window on Sway ([71a23ca](https://github.com/axelhamil/silmaril/commit/71a23ca4346c45822f340354ce24b8c23e0ef1af))
* **platform:** follow the window on X11 ([6e81e10](https://github.com/axelhamil/silmaril/commit/6e81e103294a462837b64276475399777d94930b))
* **platform:** show the overlay over a fullscreen window on niri ([fcbc240](https://github.com/axelhamil/silmaril/commit/fcbc240cd85e68032c9758d0533b3fda54d765a3))
* **platform:** show the result in a window of its own where no overlay is possible ([ed12d95](https://github.com/axelhamil/silmaril/commit/ed12d953a152393bcccb8220bfbe356f1200e635))
* **presets:** add Old CGI, the look of the README pictures ([affa9a6](https://github.com/axelhamil/silmaril/commit/affa9a63aca35f597e88c74f647616944f0a9c31))
* **presets:** add presets for services and make every preset stronger ([9b3fb22](https://github.com/axelhamil/silmaril/commit/9b3fb226a42ad1ccea77d2fd653623b0bd02604f))
* **presets:** enlarge with RTX Video by default ([82a8f29](https://github.com/axelhamil/silmaril/commit/82a8f29b09f94007ec9f0503601bdc66cba605bf))
* **presets:** keep the light of the film in Cinema ([2393b2d](https://github.com/axelhamil/silmaril/commit/2393b2dee1f9025f61885a28377e99377f997062))
* **render:** enlarge and restore animation with anime4k ([c4891e4](https://github.com/axelhamil/silmaril/commit/c4891e40af94506749c39ea10ff37b1962171162))
* **render:** follow the motion of the video with nvidia's optical flow ([76190ce](https://github.com/axelhamil/silmaril/commit/76190ce1bfcac4fddbd3645a29a35ed811acb5ce))
* **render:** hold 60 fps on 4k video ([5bf8921](https://github.com/axelhamil/silmaril/commit/5bf89214e97114718c4b1f8a0dd4652b4043928a))
* **render:** offer rtx video as an upscaler ([ba5221f](https://github.com/axelhamil/silmaril/commit/ba5221f4c0fec0dddf6f35bb89f1b05103aa65c6))
* **render:** run frames through the network, FSR 1 and the picture settings ([050fb5d](https://github.com/axelhamil/silmaril/commit/050fb5d1aac0523b996e6c7a5d51028a69c64a1e))
* **render:** stop the detail dlss 5 adds from shimmering ([bd251a4](https://github.com/axelhamil/silmaril/commit/bd251a4c0d6e79e2b093aa60a5fdeace610dcf21))
* **settings:** find the height of the video by itself ([939d96a](https://github.com/axelhamil/silmaril/commit/939d96a7403a547c800debcdc3f802f1beb53b40))
* **settings:** grade the picture as a film or photo tool does ([8b07468](https://github.com/axelhamil/silmaril/commit/8b07468f2f5f122e9f13aac70379f25308fae5f2))
* **settings:** let every strength go as far as the picture holds ([a255efb](https://github.com/axelhamil/silmaril/commit/a255efb85b776a29dda368213a153f7df0ab6028))
* **settings:** make every setting visible and say when one is idle ([6696761](https://github.com/axelhamil/silmaril/commit/66967617553dfb2a5471dd620a68373616fa1447))
* **settings:** pick the graphics card, the motion search and the keys, and save a picture ([ec140de](https://github.com/axelhamil/silmaril/commit/ec140de18040545e5078d336f6074de9a8b1e519))
* **settings:** pick the level of rtx video by itself ([a84f0e6](https://github.com/axelhamil/silmaril/commit/a84f0e62607fd65e2a1d8234ba62faadd2e9e454))
* **settings:** shape what DLSS 5 changes ([42ec3f3](https://github.com/axelhamil/silmaril/commit/42ec3f3038a97acb6772d20138aa67dff24d56b9))
* **silmaril:** enhance a window from the panel or the command line ([5ab1b98](https://github.com/axelhamil/silmaril/commit/5ab1b9819f83f02389d35a056cf2269fd6a895d1))


### Bug fixes

* **cli:** keep the diagnosis fit for a public bug report ([b7b8487](https://github.com/axelhamil/silmaril/commit/b7b848705aeab4b8569a4cb2f090ad1f17a0afc3))
* **cli:** report damaged files, and say it when toggle stops ([0646307](https://github.com/axelhamil/silmaril/commit/0646307cdf3d078a5a1c32f18b951d97a0da2c51))
* **neural:** leave the caller's other queues alone when a pass ends ([28d4e93](https://github.com/axelhamil/silmaril/commit/28d4e93fcafbe24baf1a1582904cd79ef65d6b2b))
* **neural:** refuse a model whose tensors are too short ([2c87f70](https://github.com/axelhamil/silmaril/commit/2c87f70a26a03b1f16e0dd49320cb2c2d35abe6f))
* **overlay:** name the window that is really enhanced ([8ebf0a4](https://github.com/axelhamil/silmaril/commit/8ebf0a420876bc4508a6f132a5621a291f648b93))
* **overlay:** pace and count the frames right under a frame limit ([5dd496f](https://github.com/axelhamil/silmaril/commit/5dd496fcd8b78fbf9e496ed78fed1d2e86adfb73))
* **overlay:** stop losing the gpu when the window is resized ([681bfea](https://github.com/axelhamil/silmaril/commit/681bfeaf416af61c85222674dd21b2c570b551a4))
* **overlay:** test the turn of a refused frame, and document the fixes ([b9e0047](https://github.com/axelhamil/silmaril/commit/b9e0047804849a35837e8937af996d3316b4afd3))
* **packaging:** give nix the third-party notices ([177bb0b](https://github.com/axelhamil/silmaril/commit/177bb0b05100cf34c6f68f350e0df80aa15a45fd))
* **packaging:** ship the third-party notices and require macOS 14 ([3dac881](https://github.com/axelhamil/silmaril/commit/3dac88140a83e0d94dfbe1311e7d37e10c04780e))
* **panel:** keep every control within reach under a long message ([4369960](https://github.com/axelhamil/silmaril/commit/43699603541ec8915d53f9420aea5aea90f7841f))
* **platform:** keep the effect on while another window has the focus ([9885a3f](https://github.com/axelhamil/silmaril/commit/9885a3fb6c9052c087531236391d03ff85c0ef6f))
* **platform:** keep the overlay alive when it changes screen ([7743b3c](https://github.com/axelhamil/silmaril/commit/7743b3c039e99083f536b301018fcd05e9b7b83f))
* **preset:** apply the built-in presets when presets.toml is broken ([fa5e3aa](https://github.com/axelhamil/silmaril/commit/fa5e3aa30a6a2be6621ae876538a5d3edb46cf66))
* **render:** do not wait for an upscaler that has nothing to do ([90ad4bf](https://github.com/axelhamil/silmaril/commit/90ad4bf5d3483fc5094f02924ed05fa4ba0244b3))
* **render:** go on without an engine that lacks video memory ([1569ca7](https://github.com/axelhamil/silmaril/commit/1569ca774067cb92ef34d9f9d4b5d30fb4258bc1))
* **render:** stop chaining loads of RTX Video while a window is resized ([9084ca0](https://github.com/axelhamil/silmaril/commit/9084ca0a6fbc261038fa2e3ba41709128ee4b2b8))
* **rtx-video:** end a download whose server goes silent ([e0ce617](https://github.com/axelhamil/silmaril/commit/e0ce61751c9877fb5b50b4afb56f711c7ebf102e))
* **rtx-video:** let two installations run at once ([3744be2](https://github.com/axelhamil/silmaril/commit/3744be24b7c3fa9adcf2fa7bfb7c210e0639199e))
* **session:** keep the running overlay until the new window is found ([6ee292b](https://github.com/axelhamil/silmaril/commit/6ee292b35ca2ad11849d69287f8dcc2db6e1a721))
* **settings:** keep a refused settings file before the panel replaces it ([ad600b8](https://github.com/axelhamil/silmaril/commit/ad600b803fd4b123a08dcca31f598076a2f403a7))
* **source:** stop taking a soft video for a smaller one ([8328ccc](https://github.com/axelhamil/silmaril/commit/8328cccb615a77c7cdf824b334353badac4dfa64))
* **vsr:** let the package check build in macos tests ([e5c6087](https://github.com/axelhamil/silmaril/commit/e5c6087fe9361e54164b3069be468aaa422ee0eb))


### Performance

* **neural:** keep a history only for the method that reads one ([d79afe1](https://github.com/axelhamil/silmaril/commit/d79afe1df9605cb10b15cd0ef7f53a9e17fe1158))
* **neural:** let the stages of the network share their memory ([37786be](https://github.com/axelhamil/silmaril/commit/37786bee5ec050b239f6e12495ded1d74cb86b18))
* **neural:** take no video memory for buffers no kernel reads ([3119cb8](https://github.com/axelhamil/silmaril/commit/3119cb86a717aa2e067164438aa36cb48445b0c1))
* **render:** let two or three pictures take turns for the whole chain ([ce1552a](https://github.com/axelhamil/silmaril/commit/ce1552a373132eaec5f2849bca3d72bcacfb810c))
* **render:** stop setting aside memory blocks that stay half empty ([27ef557](https://github.com/axelhamil/silmaril/commit/27ef5571fff5ce0857048c55401feec5b0286126))
* **vsr:** let the thread sleep while RTX Video works ([79a19c0](https://github.com/axelhamil/silmaril/commit/79a19c092e95e3411aa78cbd86a6a00dfb4e3f37))


### Documentation

* add short templates for bugs, ideas and pull requests ([bf4c75c](https://github.com/axelhamil/silmaril/commit/bf4c75c4903ab8ccdd4ca0fdb4508148a65e88ed))
* add the agent guides ([3033918](https://github.com/axelhamil/silmaril/commit/3033918313e85b63eca35b15b5f66a9d1ed2e460))
* add the author's opinion and a 2001 comparison to the readme ([7174bde](https://github.com/axelhamil/silmaril/commit/7174bdeb21ba5ca1fb1f7b173b639cf95c980715))
* always offer the choice between recognised methods ([00d3686](https://github.com/axelhamil/silmaril/commit/00d36868cb4c29243e7032cbdd9c0e43267e7365))
* compare 3 more films and say plainly that this is ai ([deedfe7](https://github.com/axelhamil/silmaril/commit/deedfe77deba4f4e24ec35387758d2d8e057bd88))
* draw the panel again with the new name of a step ([f42dc26](https://github.com/axelhamil/silmaril/commit/f42dc2619da860ff2e59a697985e1651494da3ad))
* explain what silmaril does, how to use it and its limits ([270205d](https://github.com/axelhamil/silmaril/commit/270205dade332b4637f57de8bd32a90fdf98f57b))
* explain why the dlss 5 file is needed ([f025940](https://github.com/axelhamil/silmaril/commit/f025940df6c0624610d7ab4f81d70c1a5315d9f5))
* forbid home made image processing ([6a6ea08](https://github.com/axelhamil/silmaril/commit/6a6ea082936d57c9a46c9c5825dbe297766f6004))
* give silmaril the visual identity of its sibling projects ([b2a6777](https://github.com/axelhamil/silmaril/commit/b2a677736479e768a97573d13e7c8e821e57e22a))
* link to the gallery repository instead of keeping it here ([9334c46](https://github.com/axelhamil/silmaril/commit/9334c4604383a28bfa148df672c4e4f9e5735322))
* make plugging existing bricks the rule over home made processing ([e430177](https://github.com/axelhamil/silmaril/commit/e4301772d39cf1c78707d29cbb3961b15508b0d2))
* **neural:** keep opendlss-nr as published and only plug it in ([61fc74f](https://github.com/axelhamil/silmaril/commit/61fc74fe8846825179a2be0509583d35c883c216))
* open the readme with gollum instead of aragorn ([55cb33d](https://github.com/axelhamil/silmaril/commit/55cb33d2ce9ea01130cecb99a84f12de9bc4fa64))
* **panel:** say in plain words what each setting does ([eb43ff0](https://github.com/axelhamil/silmaril/commit/eb43ff0b28d60584e102654c151c0b49e19eb33a))
* plan frame generation for 0.2, then files, plugins and cloud gaming ([6f5bc5e](https://github.com/axelhamil/silmaril/commit/6f5bc5ef28b454fe845127ce47bce631b23b7e42))
* plan ready to use packages for 0.2 ([e2d0c6a](https://github.com/axelhamil/silmaril/commit/e2d0c6a4171d30928b52ebfce66f4e680a2383fb))
* plan updates from the app for 0.2 ([4a53355](https://github.com/axelhamil/silmaril/commit/4a533550c6acf37d08145203e770981db03d97ad))
* publish the timings measured through the overlay ([73bf1f5](https://github.com/axelhamil/silmaril/commit/73bf1f561a4bca97b555d399f167305cf248cafa))
* review every page for the first release ([8aa612a](https://github.com/axelhamil/silmaril/commit/8aa612a5c3fc7d61a90af2ab119c263d5e5fadd8))
* say how a module tells what changed ([446f844](https://github.com/axelhamil/silmaril/commit/446f8449e83ecf52372feefefee73ab68ae9213b))
* say plainly that dlss 5 only runs on linux ([f7ca46d](https://github.com/axelhamil/silmaril/commit/f7ca46dad9db2809873bf7f1c2b63533bc8f86c8))
* say that the comparisons push the effect all the way on purpose ([22fde47](https://github.com/axelhamil/silmaril/commit/22fde4787bd2a135beb25943719fd2afe8ba17e8))
* say what comes next in the readme ([40ce324](https://github.com/axelhamil/silmaril/commit/40ce324c0d324627eaf8bb961257c2b7579bf6bb))
* say where nvidia publishes the dlss 5 file ([2ca4aa8](https://github.com/axelhamil/silmaril/commit/2ca4aa85245b8756ecfd8791bb9f06ba0c1ba60e))
* show gollum at his scariest in the night example ([15ace94](https://github.com/axelhamil/silmaril/commit/15ace9419e36aa32439124693e1dc98b28779493))
* show the before and after on the fellowship of the ring ([c6b4766](https://github.com/axelhamil/silmaril/commit/c6b476694c9577c68ee0053e45b1c155b1fe5a26))
* show the examples at full strength ([84a508c](https://github.com/axelhamil/silmaril/commit/84a508c81a447f4f02ddfd0464ff6f513fde1672))
* show the readme comparisons with a moving before / after bar ([2b900c6](https://github.com/axelhamil/silmaril/commit/2b900c6594853aee3b2533c43709041882a10265))
* show what dlss 5 does to early 2000s cgi ([e203fce](https://github.com/axelhamil/silmaril/commit/e203fce433e967ee42cf295c4c5bec487533385c))
* take the first release off what comes next ([519cdf3](https://github.com/axelhamil/silmaril/commit/519cdf3486ff47907bf9980861431c33fbab2eeb))
* use the exact gollum frame picked for the readme ([ee68099](https://github.com/axelhamil/silmaril/commit/ee6809933ac1474b565a3bd65839b34bdb883824))


### Refactoring

* **settings:** name each setting with the words of the panel ([d1b91c7](https://github.com/axelhamil/silmaril/commit/d1b91c719f371707fcc4e1d68c937e0b01667d7b))
* **settings:** read only the current names and scale of the settings file ([324b39e](https://github.com/axelhamil/silmaril/commit/324b39eb2cb12995b8a7d1dda967e8fe4c7f0970))
