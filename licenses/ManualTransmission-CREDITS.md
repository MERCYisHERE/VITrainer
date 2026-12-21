# Credits

- **Manual-6** by **jackonick**: https://github.com/jackonick/Manual-6 (GPL-3.0-or-later).
  The original idea, behaviour, controls and all game research (function, offsets, drive states, natives,
  controller layout) come from Manual-6 and its SPEC.md. Reference commit: `b81bb192aa336523c74605e4d77ef92b6b6534c8`.
  Manual-6 in turn credits VIctory for its hook code. The gauge follows Manual-6's `extras/larp-gauge`.
- **VISE** (VI Script Extender) by **letilav0**: https://github.com/letilav0/VISE (MIT). Plugin host, hooks,
  native calls, overlay, the game UI atlas. SDK pinned to `v0.5.2` (`81f76bf3e4a48b5b092cae2b6a53da9c9bdb5ca2`).
  `src/plugin/vise_ui_bridge.hpp` mirrors a struct from VISE's `core/include/vise/dx12_imgui_overlay.hpp`.
- **MinHook** by **Tsuda Kageyu**: https://github.com/TsudaKageyu/minhook (BSD-2-Clause). Inline hooks on the
  runner's SDL3.dll ([D3](docs/decisions/0003-input-path.md) path B). Pinned to `v1.3.4`
  (`c3fcafdc10146beb5919319d0683e44e3c30d537`). BSD-2 asks for its copyright notice and license to ship with
  the binary: the release zip must include it.
- **doctest** (MIT), unit tests only, not shipped.

This project is a port of Manual-6. If you share it, keep this file and the GPL license with it.
