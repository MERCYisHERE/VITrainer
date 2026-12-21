# NPC & Vehicle Spawn Interception

VISE provides a fault-isolated spawn interception and filtering pipeline across C++ Core and Luau scripts. Modders can observe, block, or substitute model hashes for NPC and vehicle spawns to build randomizers, traffic replacers, custom population mods, and spawn telemetry tools.

## Architecture

### Core Registry (`vise::core::SpawnInterceptor`)

Implemented in [spawn_intercept.hpp](../core/include/vise/spawn_intercept.hpp) and [spawn_intercept.cpp](../core/src/spawn_intercept.cpp):

- **Fixed-capacity, generation-counted registry** (`max_filters = 64`) with deterministic priority ordering (lower `priority` executes first; ties break by registration order).
- **Chaining**: Filters run in priority order. If filter A substitutes `model_hash` (`VISE_SPAWN_ACTION_REPLACE`), filter B observes the updated `model_hash` alongside the immutable `original_model_hash`. Returning `VISE_SPAWN_ACTION_BLOCK` short-circuits remaining filters and cancels the spawn.
- **Two filter modes**:
  1. **Declarative C++ rules** (`register_rule` / `vise.spawn.add_rule`): Pure C++ model-match, blocklist, exact replacement, or uniform pool randomization with optional probability (`chance` in `0.0..1.0`). Evaluates with zero Luau VM touch, so it is safe on any game thread.
  2. **Callback filters** (`register_filter` / `vise.spawn.on_ped` / `on_vehicle` / `on_spawn`): Synchronous filter callbacks receiving `(kind, source, model, original_model, x, y, z, heading)`.
- **Recursion guard**: Thread-local `ScopedBypass` prevents infinite recursion if a filter triggers a nested spawn and prevents double evaluation when `VISE::_CREATE_PED` / `VISE::_CREATE_VEHICLE` submits to a hooked game function.
- **Fault isolation & timeout quarantine**:
  - Every filter callback runs inside `vise::core::invoke_guarded` + C++ exception catch. A faulting or throwing filter is immediately quarantined and excluded from future calls while other filters continue unaffected.
  - Per-filter soft/hard wall-clock caps (default `2 ms` soft / `3` strikes, `10 ms` hard) quarantine slow filters so they cannot stall game spawn threads.
- **Owner-scoped cleanup**: `clear_owner(owner_id)` automatically removes every filter and rule registered by a plugin or Luau script on reload or unload.

### Hook Coverage (GTA VI `1.0.2.1`)

- **VISE Natives**:
  - `VISE::_CREATE_PED` ([ped_spawn.cpp](../core/src/ped_spawn.cpp)) evaluates `SpawnInterceptor` before streaming/spawning (`source = "vise_native"`). Blocked spawns return `0`.
  - `VISE::_CREATE_VEHICLE` ([vehicle_create.cpp](../core/src/vehicle_create.cpp)) evaluates `SpawnInterceptor` before submitting to the vehicle create queue (`source = "vise_native"`). Blocked spawns return `-1`.
- **Byte-verified 1.0.2.1 Game Hooks** ([core_dll.cpp](../core/src/core_dll.cpp)):
  - `PED::_CREATE_PED_OUTFIT` (`NearHook`, verified prologue, 7-byte move)
  - `PED::_CREATE_PED_OUTFIT_VARIANT` (`NearHook`, verified prologue, 11-byte move)
  - `vehicle_create.submit` (`InlineHook`, profile-located, verified 21-byte prologue)
  - Every game hook runs its inspection and evaluation under `invoke_guarded` and auto-disables itself on any fault, forwarding directly to the original game handler.

### Core Event Bus Integration

Whenever at least one event subscriber is registered on the VISE Core event bus, evaluated spawns emit structured deferred JSON events:

- `"vise:ped_spawn"`
- `"vise:vehicle_spawn"`

Payload schema:

```json
{
  "kind": "vehicle",
  "source": "game_hook",
  "action": "replace",
  "model": "0x0000000011223344",
  "original_model": "0x00000000AABBCCDD",
  "x": 120.5000,
  "y": -45.2500,
  "z": 18.0000,
  "heading": 1.5708
}
```

## Luau API (`vise.spawn` & `scripts/lib/spawn_hooks.luau`)

### Core Bridge (`vise.spawn`)

| Function | Description |
| --- | --- |
| `vise.spawn.available()` | Returns `true` when the host spawn interception bridge is bound. |
| `vise.spawn.is_enabled()` | Returns `true` when spawn interception is globally enabled. |
| `vise.spawn.set_enabled(enabled)` | Global kill-switch for spawn interception. |
| `vise.spawn.stats()` | Returns live counters (`active_filters`, `quarantined_filters`, `ped_seen`, `ped_blocked`, `ped_replaced`, `vehicle_seen`, `vehicle_blocked`, `vehicle_replaced`, `filter_faults`, `filter_timeouts`, `recursion_skips`, `game_ped_hook_active`, `game_vehicle_hook_active`). |
| `vise.spawn.add_rule(rule)` | Registers a thread-safe C++ rule (`kind`, `action`, optional `match`/`model`, `replace_with`, `chance`, `priority`). Returns a token or `false, reason`. |
| `vise.spawn.on_ped(fn, priority?)` | Registers a Luau ped spawn filter callback on the script thread. |
| `vise.spawn.on_vehicle(fn, priority?)` | Registers a Luau vehicle spawn filter callback on the script thread. |
| `vise.spawn.on_spawn(fn, kind?, priority?)` | Registers a Luau filter callback for `"ped"`, `"vehicle"`, or `"any"`. |
| `vise.spawn.remove(token)` | Removes one filter or rule owned by the calling script. |
| `vise.spawn.clear()` | Removes all filters and rules owned by the calling script. |

### Filter Callback Return Values

A callback passed to `on_ped`, `on_vehicle`, or `on_spawn` receives `req` and may return:

- `nil`, `false`, or `"allow"` — allow the spawn unchanged.
- `"block"` or `{ action = "block" }` — cancel the spawn.
- `"0x..."` (64-bit model hash string) or `{ action = "replace", model = "0x..." }` — substitute the model hash.

> Note: Synchronous Luau filter callbacks execute on the script thread with game native calls disabled to avoid nested native re-entrancy. For ambient/background thread spawns (such as traffic replacement and pool randomization), prefer `vise.spawn.add_rule` or `SpawnHooks.replace_model` / `SpawnHooks.randomize_pool`.

### Helper Library Example (`scripts/lib/spawn_hooks.luau`)

```lua
local SpawnHooks = require("spawn_hooks")

-- Replace one vehicle model across all game threads
local tok = SpawnHooks.replace_model("vehicle", "taxi", "banshee", {
    chance = 1.0,
    priority = 0,
})

-- Observe all ped spawn decisions via the core event bus
SpawnHooks.observe_peds(function(ev)
    if ev.action == "replace" then
        vise.log("Replaced ped " .. ev.original_model .. " -> " .. ev.model)
    end
end)
```

See [spawn_randomizer.luau](../scripts/examples/spawn_randomizer.luau) for a complete toggleable example (off by default; press `F9` to toggle).
