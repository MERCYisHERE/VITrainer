# `compat-vicehook-sample` — Clean-Room ViceHook `.asi` Compatibility Sample

Minimal ViceHook-style `.asi` plugin showing how existing ViceHook source code compiles against VISE's clean-room MIT compatibility SDK (`sdk/compat/vicehook/`) and runs inside VISE through `ViceHook.dll`.

## What It Demonstrates

- **Classic `DllMain` registration**: `scriptRegister(hModule, &script_main)` and `keyboardHandlerRegister(&on_keyboard)` (safe under loader lock; VISE drains registrations on the script tick thread), with `keyboardHandlerUnregister` + `scriptUnregister` on unload.
- **Typed 64-bit native calls**: `nativeExists(...)` and `vh::invoke<Ped>(...)` / `vh::invoke<float>(...)` targeting verified GTA VI `1.0.2.1` hashes (`PLAYER::PLAYER_PED_ID`, `ENTITY::GET_ENTITY_SPEED`).
- **Normalized 2D overlay & toasts**: `drawRect`, `drawText`, and `showNotification` routed through VISE ABI 1.4 `register_hud`.
- **Hotkeys**: `F6` toggles the HUD strip; `F7` triggers `addStoryCash()` and displays a toast notification.

## Running Under VISE

1. Ensure VISE's clean-room `ViceHook.dll` (built by CMake target `vise_compat_vicehook`) is placed next to `vise_core.dll` (or in `compat/` or `plugins/`).
2. Copy `compat_vicehook_sample.asi` into VISE's `plugins/` folder.
3. Launch the game with VISE — `vise_core.dll` preloads `ViceHook.dll` automatically before scanning `plugins/`.

See [docs/compat-layer.md](../../docs/compat-layer.md) for the full ViceHook & ScriptHook-VI compatibility matrix and `<vise_compat.hpp>` migration helpers.

## Build

### Windows (MSVC 2022)

```powershell
# Standalone (auto-generates ViceHook.lib from compat/vicehook/vicehook.def on MSVC):
cmake -S examples/compat-vicehook-sample -B build-vh-sample -A x64
cmake --build build-vh-sample --config Release
# Output: build-vh-sample/modules/Release/compat_vicehook_sample.asi

# Or link against a pre-built ViceHook.lib:
cmake -S examples/compat-vicehook-sample -B build-vh-sample -A x64 `
  -DVICEHOOK_LIB="build\compat\Release\ViceHook.lib"
cmake --build build-vh-sample --config Release
```

### Linux (compile-check only)

`ViceHook.dll` is Windows-only; on Linux this target compiles `src/plugin.cpp` as an object library to verify header and warning cleanliness:

```bash
cmake -S examples/compat-vicehook-sample -B build-vh-sample
cmake --build build-vh-sample
```
