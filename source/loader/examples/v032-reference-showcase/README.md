# VISE `v0.3.2` Flagship Reference Mod Showcase (C++20 + Luau)

A production-grade reference architecture demonstrating **VISE `v0.3.2`** and **GTA VI `1.0.2.1` (Scarlett)** best practices across both native **C++20** plugins and **Luau** scripts.

## Architecture

```text
examples/v032-reference-showcase/
  CMakeLists.txt                       Standalone & suite-compatible CMake build + CTest
  include/showcase_state.hpp           Pure C++20 finite-float guards, presets & restore flags
  src/reference_showcase.cpp           Flagship C++20 ABI 1.1 plugin (<vise.hpp> + <vise_game.hpp>)
  tests/showcase_state_tests.cpp       CTest unit tests for safety guards and state transitions
  luau/v032_reference_showcase.luau    Flagship Luau v0.3.2 script (VISE::_SHOW_HINT, Prompt, ListMenu, ViseHelpers)
```

## C++20 Showcase Highlights (`v032_reference_showcase.asi` / `.so`)

- **Modern `<vise.hpp>` + `<vise_game.hpp>` patterns**: `vise::game::NativeInvoker`, `Player`, `Ped`, `Vehicle`, `World`, `Protagonist`, `Camera`, `model_hash64()`, and `joaat32()`.
- **Safe Handle & Float Validation**: Checks `valid() && exists()` on 16-byte entity handles, rejects non-finite `dt_seconds` and coordinates (`std::isfinite` / `vise::game::is_finite`), uses 16-byte aligned ground probes (`World::get_ground_z_and_normal`), and clamps vehicle dirt to the verified `1.0.2.1` normalized `[0.0f..1.0f]` scale.
- **Deterministic Shutdown Restore**: Tracks every toggled state (`godmode_active`, `slow_motion_active`, `police_ignore_active`, `clock_paused_by_mod`) and restores all modified game state on `VISE_PLUGIN_SHUTDOWN` (or `F9`).
- **Zero Warnings**: Builds cleanly under `-Wall -Wextra -Wpedantic -Werror` (GCC & Clang) and `/W4 /WX /permissive-` (MSVC).

### C++20 Hotkeys

| Key | Action |
| :--- | :--- |
| `F5` | Log live protagonist, coordinates, ground-probe Z, heading, and speed snapshot |
| `F6` | Cycle environment preset (Golden Hour / Neon Midnight / Tropical Storm) |
| `F7` | Toggle slow-motion (`0.35x`) and police-ignore stealth mode |
| `F8` | Toggle godmode and repair/wash current vehicle (if seated) |
| `F9` | Restore all toggled states immediately |

## Luau `v0.3.2` Showcase Highlights (`luau/v032_reference_showcase.luau`)

- **`VISE::_SHOW_HINT`**: Displays native HUD type-7 hint boxes using NUL-terminated Luau `buffer`s and clears active hints via `HUD::_CLEAR_MESSAGE_REQUEST`.
- **`Prompt` (`prompt_helpers`)**: Places context-aware interaction prompts ahead of the player (`Prompt.at`) or attached to the current vehicle (`Prompt.on`), updates prompt text on press, and cleans up with `Prompt.remove_all()`.
- **`ListMenu` (`list_menu_helpers`)**: Opens a native vertical list menu (`ListMenu.open`), handles `"picked"` / `"blocked"` events, and dynamically enables/disables the vehicle repair row based on whether the player is seated.
- **`ViseHelpers` (`vise_helpers`)**: Uses `safe_dt()`, `player_ped()`, `current_vehicle()`, `entity_coords()`, `entity_heading()`, `get_clock()`, `set_clock()`, `set_weather()`, `clear_wanted_level()`, `set_time_scale()`, and `model_hash64()`.
- **Clean Unload Restoration**: Restores time scale, closes the list menu, removes all prompts, and clears active hints on `F10`, menu selection, or `vise.on_unload`.

## Building & Validating

```bash
# Build C++20 plugin & run unit tests (Linux GCC or Clang)
cmake -S examples/v032-reference-showcase -B build/v032-showcase \
  -DCMAKE_BUILD_TYPE=Release -DCMAKE_COMPILE_WARNING_AS_ERROR=ON
cmake --build build/v032-showcase -j
ctest --test-dir build/v032-showcase --output-on-failure

# Validate the Luau script in strict mode
python3 scripts/validate-luau-scripts.py examples/ --strict --check
```
