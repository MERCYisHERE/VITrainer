# GTA VI Xbox Series `1.0.2.1` - Coordinate Blips, Blip Styles That Draw, Robbery Cash Props & Item-Count Credit (In-Game Observations)

What was seen when map blips were created from a mod and when the game's own store and NPC robberies were recorded: build `1.0.2.1` (`game_scarlett_master.exe`, Xbox Series package), offline single player, observations from 2026-12-06 to 2026-12-11, the distance at a blip (section 2.1) from 2026-12-22, and additional player-marker style, modifier, waypoint, and blip-texture observations (section 2.2) from 2026-12-26 to 2026-12-27. The blip work is calls made in the running game and what was visible on the map; the cash work is a native-call recording of live robberies plus reads of the object pool before and after a pick-up. RVAs are title-image RVAs (image base `0x140000000`). This is a short report: the blip styles tested are few, and one result changed between two test rounds (section 2). It complements the static map/blip entries in [natives-verified-1.0.2.1.md](../natives-verified-1.0.2.1.md).

---

## Summary

| Finding | Verified |
| :--- | :--- |
| A **coordinate blip** (`BLIP_ADD_FOR_COORDS(style, pos)`) needs no entity, follows a moving target when moved with `SET_BLIP_COORDS`, and is removed with `REMOVE_BLIP(&handle)`. | made, moved, removed in game, 2026-12-06..08 and 2026-12-11 |
| **Style `1`** with a position drew on the map (seen on screen). An earlier test of other styles found only `blip_style_objective` (`0x1857A152`) drawing; six others returned a handle and drew nothing. | seen on screen, 2026-12-11; style test 2026-12-06..08 |
| The game draws the **distance at a blip** when the blip is the target of the route in GPS slot 1 (section 2.1). | seen on screen, 2026-12-22 |
| `BLIP_STYLE_PLAYER_MARKER` (`0x25ED0947`) draws natively on Pause Map and minimap (~300 m HUD culling), accepts `SET_BLIP_SPRITE` + `MAP::_BLIP_SET_TEXT_BY_HASH`, and `BLIP_MODIFIER_PAUSE_MAP_ONLY` (`0xB170E8AF`) hides a blip from minimap/HUD only (section 2.2). | called and seen on screen, 2026-12-26..27 |
| `MAP::IS_WAYPOINT_ACTIVE`, `MAP::_GET_WAYPOINT_COORDS`, and `MAP::_IS_STORED_ROUTE_TO_BLIP` return live waypoint state, coordinates, and route-target matching (section 2.2). | called and read back, 2026-12-26..27 |
| In a **store robbery** the cash bundles on the counter are ordinary **object-pool props**, made by engine code; no pickup-creation native is called. | native-call recording, 2026-12-10 |
| Picking a bundle up comes with a `_SET_ITEM_COUNT_FOR_PED` call on the player and frees the prop's pool slot. That this call is what pays the money is not established (section 4). | same recording, pool read before/after |
| In an **NPC robbery** (the NPC throws cash with an animation) the recording shows the same `_SET_ITEM_COUNT_FOR_PED` call and no object-creating native. Whether an object exists was not checked. | recording, 2026-12-10 |

---

## 1. Blip natives

| Native | Hash | RVA | Signature (profile) | Finding |
| :--- | :--- | :--- | :--- | :--- |
| `MAP::BLIP_ADD_FOR_COORDS` | `0x09692FFDAAB262AC` | `0x044BBFE0` | `u32,v3->i32` | Cells: `+0x00 u32 style hash`, `+0x08` packed 16-byte vec3 (position in two cells); returns a 4-byte blip handle. Style `1` with a position drew on the map (2026-12-11). Needs no entity, so it keeps marking a position when whatever it marks is not streamed in (used so in game, 2026-12-06..08). |
| `MAP::SET_BLIP_COORDS` | `0x1DC2B631B0098B0A` | `0x044C28C0` | `i32,v3->b` | `(blip, pos)`. Used on a blip that tracked a moving target: it moved with it (seen on screen, 2026-12-11). Our calls were throttled to moves of 0.5 m or more, at most every 100 ms; that is a choice of ours, not a requirement, and no other rate was tested. |
| `MAP::REMOVE_BLIP` | `0xB8555AB50D3C3625` | `0x044C2080` | `u64->` (pointer) | Takes a **pointer to the handle cell**, not the handle; the handler dereferences a 32-bit value and writes 0 back on removal. Called with a handle cell in game (2026-12-06..08). Calling it with no current game script is expected to fault: the code reads the script context without a null check (static reading; the add native faulted the same way in such a setting). |
| `MAP::DOES_BLIP_EXIST` | `0xBF7F4C4E327D05E8` | `0x044BDB20` | `i` | Used as the existence check before re-creating a tracked blip. We did not log a case of the game dropping a blip, so the drop path is unexercised. |
| `MAP::SET_BLIP_SPRITE` | `0xF812ADA38B08B2CD` | `0x044C29C0` | `i32,u32,b->` | Called in game with `BLIP_STYLE_PLAYER_MARKER` (`0x25ED0947`) blips and JOAAT32 `blip_*` sprite hashes (seen on screen, 2026-12-26..27). Static: third boolean updates the label from the sprite. |
| `MAP::BLIP_ADD_FOR_ENTITY` | `0x2591839EDC08B3D0` | `0x044BC040` | `u32,h,u32,i32,v3,b->i32` | **Not called by us.** Static: 8 cells. Its behaviour on `1.0.2.1` is open (section 4). |

How the calls were made: from a native hook on the game thread with a script thread current (the same condition the async create natives need; see [ped-spawning-population-1.0.2.1.md](ped-spawning-population-1.0.2.1.md) for the create ABI). Blip handles come back in the low 32 bits of the return cell.

## 2. Styles: what drew and what did not

| Style (joaat) | Name | Result |
| :--- | :--- | :--- |
| `0x1857A152` | `blip_style_objective` | **Drew** (a pink dot) |
| `0xFAAB68A9` | friendly | handle returned, **nothing drew** |
| `0x19365607` | companion | handle returned, nothing drew |
| `0xC07FFF62` | player | handle returned, nothing drew |
| `0x318C617C` | enemy | handle returned, nothing drew |
| `0x9A7FB0BF` | debug pink | handle returned, nothing drew |
| `0x48C76438` | (unnamed) | handle returned, nothing drew |
| literal `1` | n/a | **Drew** on the map, no colour set, 2026-12-11 |
| `0x25ED0947` | `BLIP_STYLE_PLAYER_MARKER` | **Drew** natively on Pause Map + minimap (~300 m HUD culling), 2026-12-26..27 |

The first seven rows are from the early round (made, moved and removed in game, 2026-12-06..08). The literal `1` row is from a later round (2026-12-11), seen by the person at the screen, and `BLIP_STYLE_PLAYER_MARKER` (`0x25ED0947`) is from 2026-12-26..27 (section 2.2). **These rounds are not reconciled**: literal `1` and `0x25ED0947` may simply be other valid style values alongside `0x1857A152` (a handle is returned for any style, so a returned handle proves nothing; judge by the map). A style-`1` blip drew with no colour set, so a specific style plus a colour is not required.

Practical rule from these rounds: after creating a blip, **look at the map**; do not assume a returned handle means it is drawn.

### 2.1 The distance at a blip

Seen on screen on 2026-12-22, in a car, with the Compass HUD setting on: a coordinate blip in the objective style, and a scripted route in GPS slot 1 whose target is that blip (`VISE::_START_GPS_ROUTE_TO_BLIP`, see [gps-route.md](../gps-route.md)).

| Finding | Verified |
| :--- | :--- |
| The distance stands at the blip on the compass, and near the target under its mark in the world. | seen on screen |
| It shows only once the game has a route. With the blip made where the player stood it came as the player drove off. | seen on screen |
| The mark moves from the compass into the world between 90 and 80 m. The style's own ranges in the game's `blip_data.xml` say the same. | seen on screen, data |
| `MAP::BLIP_ADD_MODIFIER(blip, 0x11FE3AE6)` keeps the distance under the mark in the world. Without it the objective style shows none there. | seen on screen; without it on the same route started from structs built in Luau |
| After `SET_BLIP_COORDS` (150 m away) the route and the distance follow the blip without a new start. | seen on screen |
| The test compares the blip with the target of slot 1 only. | static, RVA `0x0224C980` |

### 2.2 Player-marker style, pause-map-only modifier, waypoint queries, and blip textures

Observed in game (offline single player, 2026-12-26 to 2026-12-27):

| Item | Hash / RVA | Finding | Verified |
| :--- | :--- | :--- | :--- |
| `BLIP_STYLE_PLAYER_MARKER` | `0x25ED0947` | Creating coordinate blips with `0x25ED0947` gives native Pause Map hover behavior and built-in ~300 m HUD/minimap distance culling (unlike generic waypoint styles, which label as `"Destination"` and stay pinned to the HUD edge). Custom sprites via `MAP::SET_BLIP_SPRITE` draw on both Pause Map and minimap. | called, seen on screen, 2026-12-26..27 |
| `BLIP_MODIFIER_PAUSE_MAP_ONLY` | `0xB170E8AF` | Passed to `MAP::BLIP_ADD_MODIFIER` / `MAP::BLIP_REMOVE_MODIFIER`: hides the blip from the minimap and HUD while keeping it visible on the Pause Map. Toggling it at runtime updates visibility cleanly without recreating the blip. | called, seen on screen, 2026-12-26..27 |
| `MAP::_BLIP_SET_TEXT_BY_HASH` | `0xDDBB343E2839E45E`, RVA `0x044BC690` | `(i32 blip, u32 textKeyHash)`. Sets the Pause Map hover label from a dynamic text key (e.g. registered via VISE GameUI `text_key`). | called, seen on screen, 2026-12-26..27 |
| `MAP::IS_WAYPOINT_ACTIVE` / `MAP::_GET_WAYPOINT_COORDS` | `0x3954A11BDFD4E440` / `0x3C0878C4D64CF2F8` | Return active waypoint flag and packed 16-byte `Vector3` matching the player waypoint placed on the Pause Map. | called and read back, 2026-12-26..27 |
| `MAP::_IS_STORED_ROUTE_TO_BLIP` | `0x8F65275C99A73674`, RVA `0x045039E0` | `(i32 blip, i32 slot, bool, bool) -> bool`. Matches when the active Pause Map waypoint / route targets that blip. | called and read back, 2026-12-26..27 |
| `map_sprite_table` -> `TxdStore["blips"]` | `image+0x0999A9C8` -> `image+0x0AB42E88` | Map sprites reference texture dictionary key `0x6D1CC0F2D54799BB` (`MurmurHash3_x64_128("blips")`, slot 90, 1,198 `grcTexture` entries of `0x70` bytes: `+0x30` ASCII `blip_*` name ptr, `+0x38/+0x3A` `u16` width/height `64x64`, `+0x3F` `u8` DXGI format `0x62` = `BC7_UNORM`, `+0x40` `u8` swizzle `0x05` = `SW_4KB_D`, `+0x68` GPU descriptor rather than CPU-readable pixels). | read from memory, 2026-12-27 |

---

## 3. Robbery cash

Recorded with a native-call recording of the live game on 2026-12-10 (a store robbery with three bundles, an NPC robbery), then read back.

### 3.1 Store robbery

- You threaten the clerk; he lays bundles on the counter (**3 seen**); you take each with the on-screen prompt.
- The bundles are **ordinary object-pool props**, models `prop_am_com_cash_pile_used_02a`, `_03a`, `_04a` (stored as 64-bit hashes), made by engine code. **No `CREATE_PICKUP*`, `_CREATE_PICKUP_OBJECT_ASYNC` or `_SET_LOOT_CASH_AMOUNT` call appears anywhere in the recording.** So pickup natives will not find them.
- Picking one up: the story script calls `_SET_ITEM_COUNT_FOR_PED` on the player, and **the prop's object-pool slot is freed** (read before and after). The call is seen at the moment of payment; that it is what changes the cash was not measured (section 4). A pick-up can therefore be seen as a bundle prop leaving the pool near the player.
- The pool is the object pool (the one world doors point into): items `0x110` bytes, capacity 27,500, pointer at `image+0xABBE2E8`; an item's model is read through its archetype pointer (`*(*(slot+0x20)+0x60)` in the notes). The route was used for doors; walking it for props was written but **not run against a robbery in game** (section 5).

### 3.2 NPC robbery

The NPC "throws" cash with an animation. The recording shows the same `_SET_ITEM_COUNT_FOR_PED` call on the player and no pickup- or object-creating native. The recording holds native calls only and the object pool was not read during this robbery, so whether an object (made by engine code, as in the store) exists is **not confirmed** (section 5).

---

## 4. Item-count natives

| Native | Hash | RVA | Signature (profile) | Finding |
| :--- | :--- | :--- | :--- | :--- |
| `PED::_SET_ITEM_COUNT_FOR_PED` (kb aliases `_SET_INTERACTION_ITEM_FOR_PED`, `_SET_INTERACTION_ANIM_NODE`) | `0xB6F2FCB5C3519AD7` | `0x04BD7370` | `e,i,i->` (4 cells) | **Observed**, not called by us: the story script calls it on the player when a cash bundle is taken (and in the NPC robbery). The call coincides with the payment; that it changes the cash is an inference, not a measurement. Static look: stores an int pair on the ped's interaction task; the story script passes two fields of an inventory-change entry. **Which int is the item and which is the count is not confirmed**, and the name is disputed (low-confidence static evidence). |
| `_TRY_GET_INVENTORY_ITEM_COUNT` / `_INVENTORY_GET_ITEM_QUANTITY_WITH_ITEMID` / `_..._WITH_GUID` | `0xBC924BC5DB36A6E2` / `0x0368842118780FA2` / `0xFDC7DDEE3681F2DC` | `0x04BFA3D0` / `0x03E8A820` / `0x03E8A760` | | **Not called.** Names only, from static work. |

Use of this section: to detect "the player was paid", **hook or record `_SET_ITEM_COUNT_FOR_PED`** and compare the cash the script reads before and after; do not rely on the pick-up natives, which never run for these robberies. This before/after check has **not been run**: it is the way to confirm the credit, not a confirmed result.

---

## 5. Not confirmed

- Which additional style values draw beyond `0x1857A152`, `0x25ED0947`, and literal `1`; whether `1` is a documented style or an accident.
- `BLIP_ADD_FOR_ENTITY`: not called, so its behaviour on this build is not known.
- Waypoint setter natives (`HUD::_SET_NEW_WAYPOINT_AT_COORD`, `MAP::SET_WAYPOINT_OFF`): not called (`IS_WAYPOINT_ACTIVE` and `_GET_WAYPOINT_COORDS` were verified in section 2.2).
- Detection of cash bundles by a pool walk (new prop = bundle; vanished prop while the player stands within 3.5 m = pick-up) was designed and unit-tested, but never run against a robbery. Whether decor cash piles outside robberies trigger false hits is unknown.
- Whether a prop made by `CREATE_OBJECT_NO_OFFSET` (the async object create) can stand in for a bundle: the call was never made, and its type hash was not checked.
- Whether `_SET_ITEM_COUNT_FOR_PED` is what changes the player's cash (seen only alongside payment; the cash before/after comparison was not run), its argument meaning (item id versus count), and whether a credit is absolute or a delta.
- Whether an NPC robbery creates any object: the recording holds native calls only, and no pool read was made during one.
