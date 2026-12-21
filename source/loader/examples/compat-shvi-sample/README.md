# `compat-shvi-sample` — Clean-Room ScriptHook-VI `.asi` / `.so` Sample

Minimal, cross-platform ScriptHook-VI compatible plugin compiled against VISE's clean-room MIT compatibility headers (`sdk/compat/shvi/`). Unlike ViceHook mods, ScriptHook-VI plugins require **no companion import library** and drop straight into VISE's `plugins/` folder.

## What It Demonstrates

- **ABI handshake & feature detection**: Validates the host function table with `shvi_api_compatible(api)` (returning `SHVI_E_ABI_MISMATCH` on incompatible hosts) and guards optional fields with `SHVI_API_HAS(...)`.
- **Tick & cooperative fiber lifecycle**: Registers both a per-frame `tick_register` callback and a cooperative `script_register` fiber yielding with `shvi::wait(250)`, cleaning everything up in `shvi_plugin_unload` via `module_unregister(SHVI_THIS_MODULE)`.
- **Safe native invocation**: Checks `shvi::native_exists(...)` before calling engine-hash (`GET_CLOCK_HOURS`, `STRING_HASH`) and 64-bit GTA VI `1.0.2.1` natives (`PLAYER::PLAYER_PED_ID`, `ENTITY::GET_ENTITY_SPEED`).
- **Overlay & hotkeys**: Draws a toggleable HUD strip via synthetic `UI_DRAW_RECT` / `UI_DRAW_TEXT` primitives; `F6` toggles visibility and `F7` displays a subtitle/toast notification.

## Running Under VISE

1. Copy `compat_shvi_sample.asi` (Windows) or `compat_shvi_sample.so` (Linux offline host) into VISE's `plugins/` directory.
2. Launch GTA VI with VISE (or run VISE's offline host) — `PluginManager` detects `shvi_plugin_load` automatically, passes VISE's ABI `1.14` `shvi_api` table, and enables shadow-copy hot-reload and fault isolation automatically.

See [docs/compat-layer.md](../../docs/compat-layer.md) for the full compatibility matrix and [docs/migrating-to-vise.md](../../docs/migrating-to-vise.md) when migrating to native VISE ABI 1.4 or Luau.

## Build

### Windows (MSVC 2022)

```powershell
cmake -S examples/compat-shvi-sample -B build-shvi-sample -A x64 `
  -DCMAKE_COMPILE_WARNING_AS_ERROR=ON
cmake --build build-shvi-sample --config Release
# Output: build-shvi-sample/modules/Release/compat_shvi_sample.asi
```

### Linux (GCC / Clang)

```bash
cmake -S examples/compat-shvi-sample -B build-shvi-sample \
  -DCMAKE_COMPILE_WARNING_AS_ERROR=ON
cmake --build build-shvi-sample
# Output: build-shvi-sample/modules/compat_shvi_sample.so
```
