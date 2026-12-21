# `cpp-fiber-hud-mod` — C++20 ABI 1.4 Fiber, 2D HUD, Keyboard & Luau Events Starter

Minimal, portable C++20 starter plugin targeting **VISE C ABI 1.4** (`<vise.hpp>`, `<vise_game.hpp>`) with zero `<Windows.h>` or Dear ImGui dependencies.

## What It Demonstrates

- **Cooperative script fiber (`fibers`)**: `host.register_script(...)` + `host.script_wait(100.0)` polling GTA VI `1.0.2.1` speed, heading, and clock safely on the script tick thread.
- **2D overlay HUD (`overlay_draw`)**: `host.register_hud(...)` rendering a top-right telemetry card with `vise_draw_api_v1` (`draw_rect`, `draw_rect_outline`, `draw_line`, `draw_text`, `measure_text`) even while the VISE menu is closed.
- **Game-window keyboard callbacks (`keyboard`)**: `host.register_key(...)` handling `F7` (toggle HUD card) and `F8` (request state broadcast) without invoking game natives from the window thread.
- **Bidirectional Luau interop (`events`)**: subscribes to `"luau:hud_ping"` and emits `"cpp_fiber_hud:state"` JSON payloads directly across the host event bus.

## Companion Luau Script

Drop this snippet into `scripts/fiber_hud_bridge.luau` to exchange live events with `cpp_fiber_hud_mod.asi`:

```lua
vise.events.on("cpp_fiber_hud:state", function(state)
    vise.log(string.format(
        "[bridge] hud=%s speed=%.1f km/h pings=%d",
        tostring(state.hud_visible), state.speed_kmh or 0, state.luau_pings or 0
    ))
end)

vise.on_tick(function()
    if vise.input.just_pressed("F9") then
        vise.events.emit("luau:hud_ping", { source = "luau", msg = "Hello from Leonida" })
    end
end)
```

## Build

### Windows (MSVC 2022)

```powershell
cmake -S examples/cpp-fiber-hud-mod -B build-fiber-hud -A x64
cmake --build build-fiber-hud --config Release
# Output: build-fiber-hud/modules/Release/cpp_fiber_hud_mod.asi
```

### Linux (GCC 11+ / Clang 14+)

```bash
cmake -S examples/cpp-fiber-hud-mod -B build-fiber-hud
cmake --build build-fiber-hud
# Output: build-fiber-hud/modules/cpp_fiber_hud_mod.so
```
