# GTA VI `1.0.2.1` - HUD Visibility Tree, Context Manager & Reveal Clock (In-Game Verified)

> **Build:** `1.0.2.1` (`game_scarlett_master.exe`, Xbox Series package), offline single player, observations 2026-12-28 to 2026-12-29.
> **Scope:** per-element HUD visibility evaluation (`g_HudVisibilityTree`), HUD context ref-count table (`CHudContextManager`), HUD reveal controller (`CHudRevealController`), and the reveal-clock snapshot (`g_ClockDataModel` / `UpdateRevealClock`). Complements the static HUD/minimap native notes in [cam-hud-streaming-1.0.2.1.md](./cam-hud-streaming-1.0.2.1.md) and the Pause Map / minimap notes in [pause-map-and-minimap-1.0.2.1.md](./pause-map-and-minimap-1.0.2.1.md).
> **Addresses:** RVAs are title-image RVAs (image base `0x140000000`). `image+X` marks data globals at module base plus `X`.
> **Tags:** `read` = read live from memory; `called` = engine function called and effect observed; `hooked` = call site hooked and behavior observed; `seen` = observed on screen; `static` = disassembly only.

## Summary

| Finding | Verified |
| :--- | :--- |
| Individual HUD element visibility is driven by a tree of `0x40`-byte `HudVisNode` structs rooted at `g_HudVisibilityTree` (`image+0x078AEED0`, 125 slots `0..124`, 98 populated in freeroam). | `read`, `hooked`, `seen`, 2026-12-28..29 |
| Every frame, `0x04F13990` walks the tree via `0x0008EE80` and calls `0x04DDA0F0(node, ctx)` at call site `0x0008EE95` (`E8 56 B2 D4 04`) to compute `node->evaluatedState` (`+0x04`). | `hooked`, `seen`, 2026-12-28 |
| When `([node + 0x04] & 0x0A) != 0` (`0x2` hidden or `0x8` dynamic-hidden), child recursion is skipped and `0x04F4E2C0` propagates hidden state to descendants. | `static`, `hooked`, `seen`, 2026-12-28 |
| Pushing `REVEAL_HUD` (`0x1E98871D`) into `CHudContextManager` (`image+0x0A02D008`) affects 21 separate nodes at once (including Dynamic Minimap, meters, cash, weapon/ammo, compass, and clock). Overriding a single `HudVisNode::evaluatedState` at `0x0008EE95` isolates individual elements. | `read`, `hooked`, `seen`, 2026-12-28 |
| 17 `HudVisNode` component IDs were mapped visually in game, plus all 8 non-root container parents (`3, 4, 38, 40, 42, 59, 68, 78`) holding 28 depth-2 children. | `read`, `hooked`, `seen`, 2026-12-28..29 |
| Node `116` (minimap clock) displays the reveal snapshot at `*(void**)(image + 0x074F8B18) + 0x0A0` (dereferenced `g_ClockDataModel` pointer). Calling `UpdateRevealClock` (`0x023B1790`) refreshes that snapshot so a permanently visible minimap clock ticks live every in-game minute. | `called`, `seen`, 2026-12-28 |

---

## 1. `g_HudVisibilityTree` and `HudVisNode` layout

`image+0x078AEED0` holds a pointer to the HUD visibility tree manager. Starting at `[mgr + 0x20]`, there is a 125-entry direct-lookup pointer table (`slot * 8`, indices `0..124`, `0x7D` entries). In live freeroam (`read`, 2026-12-29), 98 slots are populated with unique `HudVisNode` objects:

- `ROOT` (`componentId = 0`, slot `0`) reports `childCount = 69` direct children.
- 8 of those direct children (`3, 4, 38, 40, 42, 59, 68, 78`) are container nodes holding `28` depth-2 children (`9 + 9 + 2 + 1 + 1 + 4 + 1 + 1`), accounting for all `1 + 69 + 28 = 98` populated nodes.
- Note: our tree walker capped child-array traversal at 64 entries per node, so `ROOT->children[0..63]` (64 direct children + their 28 depth-2 children) were walked via `ROOT` while slots `120..124` (the remaining 5 populated nodes) were read directly from `[mgr + 0x20 + slot * 8]` (see Not confirmed).

Each `HudVisNode` is `0x40` bytes (`read` and `static`, 2026-12-28..29):

| Offset | Type | Field | Notes |
| :--- | :--- | :--- | :--- |
| `+0x00` | `u32` | `committedState` | Compared by `0x000BD6A0`; state changes notify Scaleform listeners via `0x000BD6B0`. |
| `+0x04` | `u32` | `evaluatedState` | Written each frame by `0x04DDA0F0` -> `0x00016FA0`. Values seen: `0x0`, `0x1` (visible), `0x2` (hidden), `0x4` (revealed), `0x8` (dynamic-hidden). |
| `+0x08` | `u32` | `defaultState` | Fallback state when no rule matches. |
| `+0x0C` | `i32` | `componentId` | Stable component ID (`0..124`; `0 = ROOT`). |
| `+0x10` | `HudVisRule**` | `rules` | Pointer array of rule objects (`u16 count` at `+0x18`). Each rule has `u32 targetState` at `+0x00` and `uiCondition* cond` at `+0x08`. |
| `+0x20` | `HudVisNode**` | `children` | Pointer array of child nodes (`u16 count` at `+0x28`). |

### 1.1 Per-frame evaluation pipeline

| Function / Site | RVA | Role | Verified |
| :--- | :--- | :--- | :--- |
| Tree update entry | `0x04F13990` | Walks active root nodes via `0x0008EE80`. | `static`, `read` (stack backtrace), 2026-12-28 |
| `HudVisNode::Update` | `0x0008EE80` | `void(HudVisNode* node, void* ctx, bool recurse)`. Evaluates `node` then recurses into children unless `([node + 0x04] & 0x0A) != 0`. | `static`, `hooked`, 2026-12-28 |
| Rule eval call site | `0x0008EE95` | 5-byte `call 0x04DDA0F0` (`E8 56 B2 D4 04`). Exact 26-byte prologue+site at `0x0008EE80`: `41 56 56 57 53 48 83 EC 28 44 89 C3 48 89 D6 48 89 CF 80 F3 01 E8 56 B2 D4 04`. | `hooked`, `seen`, 2026-12-28 |
| `HudVisNode::EvalRules` | `0x04DDA0F0` | Evaluates `node->rules` and commits `evaluatedState` via `0x00016FA0`. | `static`, `hooked`, 2026-12-28 |
| Hidden propagation / commit | `0x04F4E2C0`, `0x000BD6A0`, `0x000BD6B0` | Propagates parent hidden state (`& 0x0A`) to children; diffs `committedState` (`+0x00`) and dispatches listeners. | `static`, `seen`, 2026-12-28 |

### 1.2 Condition tree evaluators (`uiCondition` vtable `+0x38`)

Inspecting `rule->cond` vtables live across all 98 nodes (`read`, 2026-12-28..29) identified these core condition node evaluators:

| Evaluator RVA | Kind | Payload layout |
| :--- | :--- | :--- |
| `0x04DDA220`, `0x01F6A650` | Context hash check | `+0x08 u32 ctxHash` (queried against `CHudContextManager` via `0x04DDA230`) |
| `0x04DDA1A0` | Logical OR | `+0x08 uiCondition** items`, `+0x10 u16 count` |
| `0x04DDA290` | Logical AND | `+0x08 uiCondition** items`, `+0x10 u16 count` |
| `0x0555BDD0` | Logical NOT | `+0x08 uiCondition* child` |
| `0x0224A7B0` | Wrapper / reference | `+0x08 ptr -> +0x08 uiCondition* child` |
| `0x01F6AF30` | Combinator (node `59`) | `+0x08 uiCondition** items`, `+0x10 u16 count` |

---

## 2. `CHudContextManager` and `CHudRevealController`

`image+0x0A02D008` holds a pointer to `CHudContextManager`. `image+0x074F8AC8` holds `CHudRevealController` (which handles HUD-reveal input).

| Field / Function | Address / Offset | Notes | Verified |
| :--- | :--- | :--- | :--- |
| `g_HudContextManager` | `image+0x0A02D008` | Singleton pointer. | `read`, 2026-12-28..29 |
| `mgr + 0x00` | `u8 isSorted` | Observed `1` in freeroam. | `read`, 2026-12-29 |
| `mgr + 0x08` | `Entry* entries` | Array of `{ u32 hash, u32 refCount }` sorted ascending by `hash`. | `read`, 2026-12-28..29 |
| `mgr + 0x10` / `+0x12` | `u16 count` / `u16 capacity` | Observed `count = 190`, `capacity = 193` in freeroam. | `read`, 2026-12-29 |
| `PushHudCtx` | `0x00450A00` / `0x004509F0` | Non-unique (`unique = 0`) vs exclusive push. | `static`, `called`, 2026-12-28 |
| `PopHudCtx` | `0x003888B0` | Decrements context ref-count. | `static`, `called`, 2026-12-28 |
| `IsHudCtxHandleActive` | `0x00450910` | Binary-searches `entries` for `refCount != 0`. | `static`, 2026-12-28 |

### 2.1 Verified HUD context hashes

| Hash | Meaning | How checked |
| :--- | :--- | :--- |
| `0x1E98871D` | `REVEAL_HUD` (triggered by HUD reveal tap) | Pushed live: revealed minimap, meters, cash, weapon/ammo, compass, and clock simultaneously (`called`, `seen`, 2026-12-28). Present in 21 `HudVisNode` rule trees (`read`, 2026-12-29). |
| `0xA2299E97` | Paired reveal context (appears alongside `0x1E98871D` on almost every reveal rule) | `read`, 2026-12-29 |
| `0xA69693E6` | Expand / alternate HUD context (appears in hide/dynamic rules on minimap, compass, weapon/ammo, and reveal rules on `41, 44, 79`) | `read`, 2026-12-29 |
| `0x85FE15E5` | Global HUD suppress context (active during menus/cutscenes) | `read` against sorted table in game, 2026-12-28 |
| `0xE3EEEB5E` | Minimap suppress context | `read` against sorted table in game, 2026-12-28 |
| `0x9FC5163A` | Primary reveal context for node `76` (standalone bottom-right clock) | `read` from node `76` `rule[0]`, 2026-12-29 |
| `0xC33BAD30` | Shared visibility context for nodes `117..122` | `read` from tree dump, 2026-12-29 |

---

## 3. Verified `HudVisNode` component IDs and container hierarchy

### 3.1 Non-root container nodes (`parent = 0`)

Because a hidden container (`& 0x0A`) blocks traversal of its children, forcing any child visible also requires unblocking its container parent when the parent is hidden (`hooked`, `seen`, 2026-12-28). All 8 non-root containers observed in the live tree (`read`, 2026-12-29):

| Container ID | `defaultState` | Child IDs | Group |
| :--- | :---: | :--- | :--- |
| `3` | `0x1` | `5, 7, 9, 11, 13, 15, 17, 19, 21` | Top-right currency readouts (odd IDs) |
| `4` | `0x8` | `6, 8, 10, 12, 14, 16, 18, 20, 22` | Paired even-ID currency slots (each child shares context hash with its odd twin in `3`, e.g. `5/6` share `0x82039317`, `7/8` share `0x8AD668C3`, `9/10` share `0x8077461A`) |
| `38` | `0x1` | `1, 2` | Weapon & ammo readout |
| `40` | `0x2` | `41` | Unidentified container (`41` has `0x1E98871D` rule) |
| `42` | `0x0` | `44` | Unidentified container (`44` has `0x1E98871D` rule) |
| `59` | `0x8` | `62, 64, 63, 60` | Top-left player meters (`health`, `stamina`, `focus`, plus contextual `64`) |
| `68` | `0x8` | `31` | Vehicle status readout |
| `78` | `0x1` | `77` | Unidentified container |

### 3.2 In-game verified HUD component IDs (17 elements)

Each row below was isolated one-by-one by overriding `node->evaluatedState` at `0x0008EE95` (unblocking its container parent when non-zero) and confirming the result on screen (`hooked`, `seen`, 2026-12-28):

| ID | Parent | `defaultState` | Applied state | Has `0x1E98871D` | Observed HUD element |
| :---: | :---: | :---: | :---: | :---: | :--- |
| `116` | `0` | `0x2` | `0x1` | yes | Minimap clock (above minimap; hides automatically when Dynamic Minimap is hidden) |
| `76` | `0` | `0x8` | `0x4` | no | Standalone bottom-right clock (stays visible even when minimap and other HUD elements are hidden) |
| `69` | `0` | `0x8` | `0x4` | no | Relationship status & criminal profile |
| `34` | `0` | `0x4` | `0x4` | yes | Minimap (overrides Dynamic Minimap hide) |
| `88` | `0` | `0x4` | `0x4` | yes | Top compass bar |
| `62` | `59` | `0x8` | `0x4` | yes | Top-left health bar |
| `63` | `59` | `0x8` | `0x4` | yes | Top-left stamina bar |
| `60` | `59` | `0x8` | `0x4` | yes | Top-left focus bar |
| `5` | `3` | `0x8` | `0x4` | yes | Pocket cash |
| `7` | `3` | `0x8` | `0x4` | yes | BuckMe balance |
| `9` | `3` | `0x8` | `0x4` | yes | Stash cash |
| `19` | `3` | `0x8` | `0x4` | yes | Secondary currency counter (purple/pink vinyl record icon below cash) |
| `21` | `3` | `0x8` | `0x4` | yes | Secondary currency counter (gold heart icon below cash) |
| `1` | `38` | `0x8` | `0x4` | yes | Current or last equipped weapon |
| `2` | `38` | `0x8` | `0x4` | yes | Current or last equipped weapon ammo |
| `31` | `68` | `0x8` | `0x4` | yes | Current or last vehicle name, fuel, engine damage, and nitro readout (greyed out when engine is off) |
| `103` | `0` | `0x8` | `0x4` | yes | Parachute icon (draws even without a parachute equipped) |

Five other `0x1E98871D`-bearing nodes (`41`, `44`, `64`, `82`, `83`) drew nothing when forced individually in normal on-foot freeroam (`hooked`, `seen`, 2026-12-28):

- `64` (`parent = 59`) sits alongside `health` (`62`), `stamina` (`63`), and `focus` (`60`) and gates on `AND(CTX(0x3D16371A), OR(0x1E98871D, ...))`.
- `82` (`parent = 0`, `def = 0x0`) uses `0x1E98871D` inside a `st = 0x8` hide rule rather than a reveal rule (`read`, 2026-12-29).

---

## 4. `g_ClockDataModel` and `UpdateRevealClock`

Forcing node `116` (`minimap_clock`) to `0x1` alone displays a frozen timestamp, because the minimap clock reads a snapshot buffer normally updated only when the player triggers HUD reveal.

| Item | Address | Notes | Verified |
| :--- | :--- | :--- | :--- |
| `g_ClockDataModel` | `image+0x074F8B18` | Pointer to clock data model: `+0x000` live clock, `+0x0A0` reveal snapshot clock (read by node `116`), `+0x140` POSIX clock. | `static`, `called`, 2026-12-28 |
| `UpdateRevealClock` | `0x023B1790` | `void __fastcall (void* clockDataModel)`. Exact 16-byte prologue: `56 57 48 83 EC 48 48 8D 7C 24 28 48 89 CE 48 89`. Copies live clock time into `+0x0A0`. | `called`, `seen`, 2026-12-28 |

Calling `UpdateRevealClock(*(void**)(image + 0x074F8B18))` periodically (e.g. every 250 ms) from a script thread makes node `116` update live every in-game minute with no visible flicker (`called`, `seen`, 2026-12-28).

---

## 5. Not confirmed

- The remaining 81 populated `HudVisNode` IDs outside the 17 visually confirmed above were dumped structurally (`parent`, `defaultState`, rules) on 2026-12-29, but have not been individually labeled on screen.
- What `41`, `44`, `64`, `82`, and `83` draw under their triggering gameplay conditions (e.g. underwater, wanted, mission states) was not tested.
- Slots `120..124` were read directly from `[mgr + 0x20 + slot * 8]` because our tree walker capped child-array iteration at 64 entries (`ROOT` has `childCount = 69`, and `1 + 69 + 28 = 98` matches the populated slot count). That `120..124` are `ROOT->children[64..68]` rather than separate roots is inferred from the count rather than walked via `ROOT->children`; none of `120..124` were forced on screen (`121` and `122` share secondary context hashes with `7` BuckMe and `9` Stash, suggesting pause/menu currency overlays).
- Whether `UpdateRevealClock` is needed for node `76` (`corner_clock`) independently of `116` was not isolated: both ticked live with `UpdateRevealClock` active.

## 6. See also

- [cam-hud-streaming-1.0.2.1.md](./cam-hud-streaming-1.0.2.1.md) - static HUD/map/blip natives and `g_minimapMgr`
- [pause-map-and-minimap-1.0.2.1.md](./pause-map-and-minimap-1.0.2.1.md) - Pause Map camera/zoom/2D flag and minimap heading spring
- [world-time-density-1.0.2.1.md](./world-time-density-1.0.2.1.md) - world clock natives
