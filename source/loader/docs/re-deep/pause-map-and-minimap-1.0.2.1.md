# GTA VI `1.0.2.1` - Pause Map Camera, Zoom, Far-Clip, 2D Flag & Minimap Heading Spring (In-Game Verified)

> **Build:** `1.0.2.1` (`game_scarlett_master.exe`, Xbox Series package), offline single player, observations 2026-12-25 to 2026-12-28.
> **Scope:** Pause Map camera struct, zoom/tilt/transition functions, 3D far-clip immediate, persistent 2D open flag on `g_minimapMgr`, and the minimap-exclusive heading damped spring. Builds on `g_minimapMgr` (`image+0x074FC260`) in [cam-hud-streaming-1.0.2.1.md](./cam-hud-streaming-1.0.2.1.md) and the map input handler in [gta6-scarlett-ecs-reference.md](../architecture/gta6-scarlett-ecs-reference.md).
> **Addresses:** RVAs are title-image RVAs (image base `0x140000000`). `image+X` marks data globals at module base plus `X`.
> **Tags:** `read` = read live from memory; `written` = written live and effect observed; `hooked` = function or call site hooked and behavior observed; `seen` = observed on screen; `static` = disassembly only.

## Summary

| Finding | Verified |
| :--- | :--- |
| Pause Map zoom limits live on the Pause Map camera object (`+0x3A0` outdoor `maxZoom = 1.2`, `+0x3A4` `minZoom = 0.04`, `+0x3C8` `zoneMaxZoom = 0.7`, `+0x3D0` `maxZoomInterior = 6.5`), updated in `updateViewport` (`0x022C74E0`). | `read`, `hooked`, `seen`, 2026-12-25..26 |
| Zooming out past `minZoom ~ 0.033` pushes the 3D Pause Map camera beyond a hardcoded `30000.0f` far-clip immediate at `0x00ACA62E` (inside `0x00ACA500`), clipping both terrain rendering and mouse-drag raycasts. Raising that immediate fixes both down to `minZoom = 0.001`. | `written`, `seen`, 2026-12-26..27 |
| Expanding `maxZoom` compresses normalized `zoomT` (`camera + 0x31C`) inside `setZoom` (`0x022C7270`) and `computeTransitionTargets` (`0x022C6EA0`), flattening 3D tilt and breaking the `V` (2D -> 3D) transition until the next zoom/pan. Computing pitch against stock `[origMinZoom, origMaxZoom]` preserves natural 3D tilt. | `hooked`, `seen`, 2026-12-26..27 |
| `openMap` (`0x022C912F..0x022C9153`) copies `byte [g_minimapMgr + 0x484]` into `byte [camera + 0x46D]`. Setting `[g_minimapMgr + 0x484] = 1` while the Pause Map is closed makes the map open natively in 2D with working 3D toggle legend and animation. | `written`, `seen`, 2026-12-27 |
| Minimap heading smoothing runs through a dedicated `camDampedSpring::Update` (`0x0548EE10`) call site at `0x00A82304` inside `camHeadingDirector::Update` (`0x00A81FA0`). Stock parameters read live are `springConstant = 100.0`, `dampingRatio = 1.0`. Passing `springConstant = 0.0` triggers RAGE's native instant snap path. | `read`, `hooked`, `seen`, 2026-12-28 |

---

## 1. Pause Map camera struct

Passed in `rcx` (`camera`) to `updateViewport`, `setZoom`, and `computeTransitionTargets` (`read` and `written`, 2026-12-25..27):

| Offset | Type | Meaning | Stock value (live) |
| :--- | :--- | :--- | :--- |
| `+0x1C0` | pointer / struct | Viewport data | non-null while map active |
| `+0x314` | `f32` | Current zoom | dynamic |
| `+0x31C` | `f32` | Normalized zoom progress `zoomT` (drives 3D tilt pitch) | dynamic `[0..1]` |
| `+0x3A0` | `f32` | Outdoor `maxZoom` | `1.2` |
| `+0x3A4` | `f32` | `minZoom` (zoom-out floor) | `0.04` |
| `+0x3C8` | `f32` | `zoneMaxZoom` | `0.7` |
| `+0x3CC` | `u8` | Interior flag (`1` when viewing an interior map) | `0` / `1` |
| `+0x3D0` | `f32` | `maxZoomInterior` | `6.5` |
| `+0x46D` | `u8` | Current view is 2D (`1 = 2D`, `0 = 3D`) | `0` / `1` |

---

## 2. Pause Map zoom, 3D tilt, and far-clip

| Symbol | RVA | Exact verified bytes | Behavior |
| :--- | :--- | :--- | :--- |
| `updateViewport` | `0x022C74E0` | 19B prologue: `56 57 53 48 83 EC 70 C5 78 29 44 24 60 C5 F8 29 7C 24 50` | Per-frame Pause Map camera update (`void(camera)`). Runs while the Pause Map is open. |
| `setZoom` | `0x022C7270` | 15B prologue: `56 53 48 83 EC 48 C5 F8 29 74 24 30 44 89 C3` | `void(camera, f32 zoom, u8 updatePitch, u8 clampMaxByPos, u8 saveZoom)`. Computes `zoomT` (`+0x31C`) from `[minZoom, maxZoom]` and optionally clamps by `GET_MAX_ZOOM_AT_POS` when `clampMaxByPos != 0`. |
| `computeTransitionTargets` | `0x022C6EA0` | 16B prologue: `41 57 41 56 41 55 41 54 56 57 55 53 48 83 EC 68` | `void(camera, u8 mode, void* outPos, f32* outZoom, f32* outHeading, f32* outPitch, u32* outIntId)`. Called with `mode = 1` on 2D/3D toggle; reads `+0x3A4` / `+0x3A0` to compute `*outPitch`. |
| 3D far-clip immediate | `0x00ACA625` (imm at `0x00ACA62E`) | 16B at `0x00ACA625`: `C6 44 24 28 00 C7 44 24 20 00 60 EA 46 C5 F8 77` | Inside `0x00ACA500`: `mov dword ptr [rsp+0x20], 0x46EA6000` (`30000.0f`). |

Observed interactions when extending zoom limits (`hooked`, `written`, `seen`, 2026-12-26..27):

1. **Terrain and drag loss below `minZoom ~ 0.033`:** Pause Map camera altitude scales roughly as `~1000 / zoom`. Below `~0.033`, the camera moves further than `30,000 m` from the ground plane, so both terrain geometry and mouse-drag raycasts clip against the `30000.0f` far plane at `0x00ACA62E`. Increasing that 4-byte float immediate (e.g. `max(500000.0f, 2500.0f / minZoom)`) restores rendering and dragging cleanly down to `minZoom = 0.001`.
2. **Flattened 3D pitch at high `maxZoom`:** With `maxZoom` raised (e.g. `25.0`), normal zoom levels map to a very small `zoomT` in `setZoom`, flattening the 3D camera pitch. Clearing `clampMaxByPos = 0` and temporarily restoring stock `[origMinZoom, origMaxZoom]` around the original `setZoom` call keeps the stock 3D tilt curve intact while still allowing zoomed-in values.
3. **2D -> 3D toggle staying flat:** Pressing the 2D/3D toggle calls `computeTransitionTargets` (`0x022C6EA0`) with `mode = 1`. With expanded `maxZoom`, `*outPitch` stays flat until the player zooms or pans. Running `computeTransitionTargets` once with expanded limits (to preserve `*outZoom`), then re-running it with stock `[origMinZoom, origMaxZoom]` when `mode == 1 && is2D == 0 && interior == 0` to obtain `*outPitch`, makes 2D -> 3D animate immediately to the natural 3D tilt angle.

---

## 3. Native persistent 2D Pause Map flag

Inside `openMap` (`0x022C912F..0x022C9153`, `static` and `written`, 2026-12-27):

```text
0x022C912F: 48 8B 3D 2A 31 23 05  mov rdi, [image + 0x074FC260] ; g_minimapMgr
0x022C9148: 8A 87 84 04 00 00     mov al,  byte ptr [rdi + 0x484]
0x022C914E: 88 86 6D 04 00 00     mov byte ptr [rsi + 0x46D], al
```

- Exact 12-byte check at `0x022C9148`: `8A 87 84 04 00 00 88 86 6D 04 00 00`.
- Writing `1` to `byte [*(void**)(image + 0x074FC260) + 0x484]` while the Pause Map is closed opens the Pause Map natively in 2D with the `3D VIEW` prompt active in the legend and no inline hook required. Writing `0` restores default 3D opening (`written`, `seen`, 2026-12-27).

---

## 4. Minimap heading damped spring

Tracing from `MAP::UNLOCK_MINIMAP_ANGLE` (`0xE8643D5FAC8C2171`, `0x044D24F0` -> `CMinimap::UnlockAngle` `0x022DDD00`, which writes `-360` / `0xFE98` to `[g_minimapMgr + 0x450]`):

### 4.1 Pipeline and call-site isolation

| Symbol / Site | RVA | Notes | Verified |
| :--- | :--- | :--- | :--- |
| Heading director singleton | `image+0x08012970` | `+0x30` minimap `camDampedSpring`, `+0x18` camera metadata ptr, `+0x70` movement steering heading, `+0x88` smoothed minimap heading (radians), `+0x8C` raw target minimap heading (radians). | `static`, `read`, 2026-12-28 |
| `camHeadingDirector::Update` | `0x00A81FA0` | Called per frame from `0x00A8121A`. Calls `0x02135C90` to compute raw target heading from the rendered camera (`0x05073C10`), then loads `[metadata + 0x88]` (`springConstant`) and `[metadata + 0x8C]` (`dampingRatio`). | `static`, `hooked`, 2026-12-28 |
| Minimap spring call site | `0x00A82304` | 5-byte `call 0x0548EE10` (`E8 07 CB A0 04`). Exact 22-byte context at `0x00A822FB`: `48 8D 4E 30 C6 44 24 20 01 E8 07 CB A0 04 C5 FA 11 86 88 00 00 00`. | `hooked`, `seen`, 2026-12-28 |
| `camDampedSpring::Update` | `0x0548EE10` | `f32 __fastcall (void* spring, f32 target, f32 springConstant, f32 dampingRatio, u8 useRealTime)`. Shared with gameplay movement steering at `0x00806A5A`. | `static`, `hooked`, 2026-12-28 |
| Minimap consumer chain | `0x0047BB30` -> `0x0047BB20` -> `0x022C6330` | `0x0047BB30` reads `[*(void**)(image + 0x08012970) + 0x88]` and has one caller (`0x0047BB20`), whose sole caller is `CMinimap::ComputeMinimapParams` (`0x022C6330`). | `static`, 2026-12-28 |

Because `camDampedSpring::Update` (`0x0548EE10`) is shared with player movement heading smoothing (`0x00806A5A` -> `[+0x70]`), hooking `0x0548EE10` globally affects player steering, whereas patching only the 5-byte `call` at `0x00A82304` isolates minimap rotation completely. Downstream (`0x022C6330` -> `0x00B844E0` -> `0x009E8460` / `0x00ACA940`), script-locked angles (`[g_minimapMgr + 0x450] != 0xFE98`), look-behind hysteresis (`0x022C63D1..0x022C643D`), and North-Up mode (`[+0x250] & 0x4`) remain untouched.

### 4.2 Observed spring values and instant-snap path

- **Live stock parameters (`read` via hook at `0x00A82304`, 2026-12-28):** `springConstant = 100.0` (natural angular frequency `omega_0 = sqrt(k) = 10 rad/s`), `dampingRatio = 1.0` (critically damped), `useRealTime = 1`.
- **Scaling:** Increasing `springConstant` (e.g. `3162.0` with `dampingRatio = 1.0`) produces visibly faster, critically damped rotation with no overshoot (`hooked`, `seen`, 2026-12-28).
- **Instant snap:** At `0x0548EF61 -> 0x0548F074`, `camDampedSpring::Update` checks `springConstant < 1e-6` and executes an exact snap (`m_result = target`, `m_velocity = 0`). Passing `springConstant = 0.0f` at `0x00A82304` snaps the spring output 1:1 to camera heading before downstream North-Up and `LOCK_MINIMAP_ANGLE` overrides, giving zero-lag 1:1 minimap rotation whenever those overrides are inactive (`hooked`, `seen`, 2026-12-28).

---

## 5. Not confirmed

- The engine viewport clamp at `0x009E8554` checks a floor of `0.0001f` (`static`), while in-game testing only went down to `minZoom = 0.001` (with `minZoom = 0.015` used in normal play). Behavior between `0.0001` and `0.001` was not tested.
- Whether `springConstant` or `dampingRatio` change under special cameras (e.g. aircraft, sniper scope, or scripted vehicle cameras) was not exhaustively logged; only normal on-foot and driving freeroam (`100.0` / `1.0`) were logged.
- Whether `[g_minimapMgr + 0x484]` is also saved to profile/settings storage by the game itself was not checked.

## 6. See also

- [cam-hud-streaming-1.0.2.1.md](./cam-hud-streaming-1.0.2.1.md) - `g_minimapMgr` (`0x1474FC260`) and `MAP::` / `HUD::` natives
- [hud-visibility-tree-1.0.2.1.md](./hud-visibility-tree-1.0.2.1.md) - HUD visibility tree and minimap/clock nodes
- [blips-and-cash-1.0.2.1.md](./blips-and-cash-1.0.2.1.md) - in-game blip styles, modifiers, and waypoint queries
