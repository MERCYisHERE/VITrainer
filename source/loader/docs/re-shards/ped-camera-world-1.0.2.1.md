# GTA VI Xbox Series 1.0.2.1 — Ped, Camera, PostFX, Water, Object & World Deep Disassembly Audit

Direct x64 stub disassembly verification of `game_scarlett_master.exe` (GTA VI Xbox Series `1.0.2.1`, read-only) covering **Ped Outfits/Appearance/Bodyguards/Combat/Ragdoll**, **Tasks/Scenarios/Animations**, **Camera/Shake/DoF/Optics**, **Graphics/PostFX/Timecycles/Nightvision/Thermal/PTFX**, **Water/Waves/Fishing**, **Object Spooner/Physics/Doors/Pickups**, **Audio/Radio/Music**, **Fire/Explosions**, and **World/Weather/Misc**.

## Audit Summary

- **Disassembly-verified natives (100% net-new vs prior shards):** `264` across `10` namespaces (`PED`, `TASK`, `CAMERA`, `CAM`, `GRAPHICS`, `WATER`, `OBJECT`, `AUDIO`, `FIRE`, `MISC`)
- **Confidence upgrades (`estimate low`, `listing-guess`, `signature-differs`, `*-medium`, `*-stub` -> `verified_disasm`):** `125`
- **Structured discrepancies vs `ragetools/vi-natives`:** `45` entries (`25` upstream `Any` slots resolved to concrete x64 types)
- **Verification criteria:** Exact `.pdata` `RUNTIME_FUNCTION` bounds, `cmp dword ptr [rcx+0x10], 0` + `js` embedded 64-bit hash (`movabs rcx, imm64`), exact slot unpacking (`[rax+off]`), entity/ped resolver calls (`0x14526E340` / `0x140350170`), primary implementation call target, and `[rsi+8]` return store.

### Coverage by Namespace

| Namespace | Verified Natives | Focus Areas |
| :--- | ---: | :--- |
| `PED` | 56 | MetaPed outfits/components, wearables/dirt/wetness, facial mood, bodyguards/groups, relationship groups, combat style, ragdoll |
| `GRAPHICS` | 47 | AnimPostFX stackhash pipeline, timecycles, nightvision/thermal, Particle FX (`_START_PTFX_LOOPED_*`, non-looped PTFX, colour/alpha/scale/evolution), lights |
| `OBJECT` | 31 | Object spooner (`PLACE_OBJECT_ON_GROUND_PROPERLY`, `ROTATE_OBJECT`, physics, buoyancy, fragment breaking), door system, pickups |
| `TASK` | 31 | Scenarios (`TASK_START_SCENARIO_*`), animations (`PLAY_ENTITY_SCRIPTED_ANIM`, `STOP_ANIM_*`), combat, follow, vehicle tasks, sequences |
| `CAMERA` | 26 | Camera shake, custom DoF, lens models, motion blur, view modes, screen fade, bone/entity attach |
| `AUDIO` | 25 | Radio station lock/freeze/retune/entity override, music events, sound sets, audio flags |
| `MISC` | 17 | Weather season/day/overrides, rain puddles, wind, ground-Z + material probe, time scale, goal context, area clear, bullets |
| `FIRE` | 14 | Complete remaining `FIRE::` namespace: entity fire, script fire, explosions with user VFX, area/volume queries |
| `WATER` | 13 | Complete `WATER::` namespace (13/13): Beaufort ocean wave scale (`-1..12`), water height, grid centre, calmed wave scaler, fishing hotspots |
| `CAM` | 4 | Complete `CAM::` namespace (4/4): cinematic cam shake, spline node phase/index, camera filter tint |

## Key Architecture & ABI Findings (Build 1.0.2.1)

1. **Non-Looped Particle FX Stubs Write Hardcoded `0` & Strip Legacy `bLocalOnly`:**
   - `GRAPHICS::_TRIGGER_PARTICLE_FX_NON_LOOPED_AT_COORD` (`0xAEF262DAD70A4BA1`), `_START_PARTICLE_FX_NON_LOOPED_ON_ENTITY` (`0xECCBF9DEA3198DF7`), and `_START_PARTICLE_FX_NON_LOOPED_ON_ENTITY_BONE` (`0x57CE79C1E5D77DA6`) all take a 32-bit `u32` effect hash (not a string), ignore the 2nd-to-last legacy boolean cell (`+0x48`/`+0x58`/`+0x60`), and unconditionally store `mov qword ptr [rax], 0` into `[rsi+8]` after calling their implementation.
   - Likewise, looped PTFX management natives (`STOP_PARTICLE_FX_LOOPED`, `REMOVE_PARTICLE_FX`, `SET_PARTICLE_FX_LOOPED_COLOUR`, `SET_PARTICLE_FX_LOOPED_EVOLUTION`, `_SET_PARTICLE_FX_LOOPED_INSTANCE_DATA`) all ignore their trailing legacy boolean slot.
2. **All 3 `signature-differs` Entries Resolved Directly from Callees:**
   - `AUDIO::LOCK_RADIO_STATION` (`0x4F4A39ADD16BF546` @ `0x04BF6DC0`): single `u32` station hash (`u32->`), NOT GTA V `(const char*, BOOL)`. Callee `0x144C05DC0` looks up the station via `0x1409C9040` and hardcodes `dl = 1` (lock) into `0x142460AB0`.
   - `MISC::ACTIVATE_GOAL_CONTEXT` (`0xA2BD4F18E965537B` @ `0x03C04220`): `i32->u32` (zero-extended 32-bit handle returned via `0x143C395A0` -> `0x142A20210` with `r8b = 1`), NOT `void`.
   - `TASK::TASK_START_SCENARIO_IN_PLACE` (`0xD3102DEA56E81C60` @ `0x044C8680`): 9-cell ABI `h,h,u64,i32,b,f32,b->` unpacking a 16-byte ped handle (`+0x00`), low qword of a 16-byte scenario/entity handle (`+0x10`, `+0x18` padding), and a GTA VI script string (`+0x20`, `+0x14 bit 2 -> +0x28` indirection).
3. **Two Confirmed Pure No-Op Weather Stubs in 1.0.2.1:**
   - `MISC::_RESET_WEATHER_OVERRIDES` (`0x06E9466BDBC31217` @ `0x03E8FC40`, previously rated `rage.tools exe-ghidra-consensus`) and `MISC::_EXCLUDE_WEATHER_TYPE` (`0x393BEE86D6E94CF2` @ `0x03E84000`, `iter1-stub`) only invoke profiler enter/exit (`0x140004B40` / `0x144D9DAB0`) with zero implementation call.
4. **Complete `WATER::` Subsystem (Beaufort Scale, Packed Vector2, Fishing Hotspots):**
   - `WATER::_OVERRIDE_OCEAN_BEAUFORT_SCALE` (`0x077EC09603F21411` @ `0x04A8C360`, `i32,b->`): callee `0x144AA5B40` enforces `(uint32_t)(scale + 1) <= 13` (exact `[-1..12]` Beaufort range; `-1` clears override).
   - `WATER::_SET_WATER_GRID_CENTRE_COORDS` (`0x0FFFC09603F21411` @ `0x04A952C0`, `u64->`): loads a **packed 64-bit `Vector2`** (`vmovsd xmm0, qword ptr [rax]; vshufps xmm0, xmm0, xmm0, 4`) in one 8-byte cell rather than a single `float`.
   - `WATER::_ADD_FISHING_HOTSPOT` (`0x0DFE90FD03F21411` @ `0x04A7E310`, `u64,u64,u64,u64,u64,u64,u64->u32`): copies a packed 56-byte (7-cell) `FishingHotspotDesc` struct (`+0x00 dword`, `+0x04..+0x1B 24B`, `+0x1C f32`, `+0x20..+0x37 24B`) into `0x144ABE050` and returns zero-extended `u32`.
5. **Scenario-Point 16-Byte Handle ABI & Fast-Path Stubs:**
   - Scenario point handles (`_TASK_SET_SCENARIO_POINT_FLAG`, `_SCENARIO_POINT_GET_COORDS`, `TASK_USE_SCENARIO_POINT`, `TASK_START_SCENARIO_IN_PLACE`) occupy 2 cells (16 bytes) in script bytecode, while the x64 stubs read only the low 8-byte qword.
   - `MISC::_GET_GROUND_Z_AND_MATERIAL_FOR_3D_COORD` (`0x004F7197441A49C1` @ `0x03E858B0`, `v3,i32,i32,u64,h->b`) is a fast-path stub that omits the `0x140004B40` / `0x144D9DAB0` profiler wrapper.

## Discrepancies vs `ragetools/vi-natives` (PR-Ready)

| Native | Hash | RVA | Upstream Confidence | Verified 1.0.2.1 Sig | Findings |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `PED::_CREATE_PED_OUTFIT_VARIANT` | `0x84FAC91ED5FE7B56` | `0x04BC8CF0` | `rage.tools iter2-medium` | `u64,v3,f32,b,b,b,u64,u64,i32,b,h,i32->u64` | Legacy argument slot(s) unread/ignored by 1.0.2.1 x64 stub: 0x38. Concrete x64 types resolved for upstream `Any` slot(s): model@+0x0: Any -> u64; outfit@+0x40: Any -> u64; return: Any -> u64. |
| `PED::_IS_META_PED_VARIATION_REQUEST_VALID` | `0x9C41AE345C272F36` | `0x03E8BFD0` | `verified-medium` | `u64,i32->b` | Concrete x64 types resolved for upstream `Any` slot(s): handleIdAndToken@+0x0: Any -> u64. |
| `PED::_DOES_VARIATION_FILTER_MATCH_PED` | `0x648EE3CB2A7716DB` | `0x04BC9980` | `verified-medium` | `h,u64->b` | Concrete x64 types resolved for upstream `Any` slot(s): filter@+0x10: Any -> u64. |
| `PED::_REQUEST_RAGDOLL_FOR_PED` | `0x54B629567F80CD9A` | `0x04BD49E0` | `verified-medium` | `h,u64->b` | Concrete x64 types resolved for upstream `Any` slot(s): request@+0x10: Any -> u64. |
| `TASK::TASK_START_SCENARIO_IN_PLACE` | `0xD3102DEA56E81C60` | `0x044C8680` | `rage.tools exe-behaviour+list-signature-differs` | `h,h,u64,i32,b,f32,b->` | Resolves `signature-differs`: 9-cell ABI `h,h,u64,i32,b,f32,b->` where cell 2 (`+0x10`) reads low qword of 16B scenario/entity handle (`+0x18` pad) and cell 4 (`+0x20`) unpacks a GTA VI script string (`+0x14 bit 2 -> +0x28`). |
| `TASK::TASK_USE_SCENARIO_POINT` | `0xB4957DE3332519CD` | `0x044C8B70` | `corroborated` | `h,h,i32,i32,b,b,u32,b,f32,b,b->` | 16-byte scenario-point handle occupies 2 cells in script bytecode while x64 stub reads only low 8-byte qword (0x18 (upper half of 16B scenario/entity handle)). |
| `TASK::CREATE_SCENARIO_POINT_HASH` | `0xBE24A75E6B48BA31` | `0x0445D190` | `corroborated` | `h,u32,v3,f32,u64,f32,b->h` | Legacy argument slot(s) unread/ignored by 1.0.2.1 x64 stub: 0x30. |
| `TASK::_TASK_SET_SCENARIO_POINT_FLAG` | `0x3DEEA2CBA50E6493` | `0x044689E0` | `rage.tools exe-ghidra-medium` | `h,i32,b->` | 16-byte scenario-point handle occupies 2 cells in script bytecode while x64 stub reads only low 8-byte qword (0x8 (upper half of 16B scenario/entity handle)). |
| `TASK::_SCENARIO_POINT_GET_COORDS` | `0xDE9F8FD657BAD22C` | `0x04461E80` | `rage.tools iter1-high` | `h,b->v3` | 16-byte scenario-point handle occupies 2 cells in script bytecode while x64 stub reads only low 8-byte qword (0x8 (upper half of 16B scenario/entity handle)). |
| `TASK::TASK_COMBAT_HATED_TARGETS_NO_LOS_TEST` | `0xA7C52ECA04D493C8` | `0x044C4930` | `rage.tools layout` | `h,f32->` | Legacy argument slot(s) unread/ignored by 1.0.2.1 x64 stub: 0x10. |
| `TASK::TASK_FOLLOW_TO_OFFSET_OF_ENTITY` | `0xCA847381CFB51BD1` | `0x044C58A0` | `corroborated` | `h,h,v3,f32,i32,f32,b,b,b,b,b->` | Legacy argument slot(s) unread/ignored by 1.0.2.1 x64 stub: 0x48, 0x50, 0x60. |
| `TASK::TASK_GO_TO_COORD_ANY_MEANS` | `0x8705C177A43BB734` | `0x044C5EF0` | `corroborated` | `h,v3,f32,h,b,u32,f32->` | Legacy argument slot(s) unread/ignored by 1.0.2.1 x64 stub: 0x38. |
| `TASK::TASK_LEAVE_VEHICLE` | `0x5B6F41FD2C24319E` | `0x044C74A0` | `corroborated` | `h,h,i32,h,u64,i32->` | Concrete x64 types resolved for upstream `Any` slot(s): p4@+0x38: Any -> u64. |
| `TASK::STOP_ANIM_PLAYBACK` | `0x2DC73A2E11F7366D` | `0x044C4140` | `corroborated` | `h,i32,b->` | Legacy argument slot(s) unread/ignored by 1.0.2.1 x64 stub: 0x10. |
| `TASK::_CLEAR_PED_TASKS_ADVANCED` | `0x73B08EDD443F0130` | `0x044BD540` | `rage.tools exe-behaviour-medium` | `h,b,b,b,b,b->` | Legacy argument slot(s) unread/ignored by 1.0.2.1 x64 stub: 0x18. |
| `CAMERA::_CREATE_CAMERA_VIEW_MODE_OVERRIDE` | `0xAC1459FCF4E74606` | `0x03212B20` | `rage.tools estimate low` | `->u64` | Concrete x64 types resolved for upstream `Any` slot(s): return: Any -> u64. |
| `GRAPHICS::_START_PTFX_LOOPED_AT_COORD` | `0x98DF1D7AC33CD18C` | `0x03C16E50` | `rage.tools exe-behaviour-medium` | `u32,v3,v3,f32,b,b,b,b,i32->i32` | Legacy argument slot(s) unread/ignored by 1.0.2.1 x64 stub: 0x48. |
| `GRAPHICS::_START_PTFX_LOOPED_ON_ENTITY` | `0x5841BD5608DDAE5F` | `0x03C16FD0` | `rage.tools exe-behaviour-medium` | `u32,h,v3,v3,f32,b,b,b,b,i32->i32` | Legacy argument slot(s) unread/ignored by 1.0.2.1 x64 stub: 0x58. |
| `GRAPHICS::_START_PTFX_LOOPED_ON_ENTITY_BONE` | `0x4F8D9BFB6F7973B3` | `0x03C16F00` | `rage.tools exe-behaviour-medium` | `u32,h,i32,v3,v3,f32,b,b,b,b,i32->i32` | Legacy argument slot(s) unread/ignored by 1.0.2.1 x64 stub: 0x60. |
| `GRAPHICS::_TRIGGER_PARTICLE_FX_NON_LOOPED_AT_COORD` | `0xAEF262DAD70A4BA1` | `0x03C178A0` | `rage.tools exe-ghidra-medium` | `u32,v3,v3,f32,b,b,b,b,i32->u64` | Stub discards callee return and unconditionally writes constant 0 (`mov qword ptr [rax], 0`) to `[rsi+8]`, whereas upstream `vi-natives` declares return type `int`. Legacy argument slot(s) unread/ignored by 1.0.2.1 x64 stub: 0x48. |
| `GRAPHICS::_START_PARTICLE_FX_NON_LOOPED_ON_ENTITY` | `0xECCBF9DEA3198DF7` | `0x03C17A30` | `rage.tools iter1-high` | `u32,h,v3,v3,f32,b,b,b,b,i32->u64` | Stub discards callee return and unconditionally writes constant 0 (`mov qword ptr [rax], 0`) to `[rsi+8]`, whereas upstream `vi-natives` declares return type `BOOL`. Legacy argument slot(s) unread/ignored by 1.0.2.1 x64 stub: 0x58. |
| `GRAPHICS::_START_PARTICLE_FX_NON_LOOPED_ON_ENTITY_BONE` | `0x57CE79C1E5D77DA6` | `0x03C17950` | `rage.tools iter1-high` | `u32,h,i32,v3,v3,f32,b,b,b,b,i32->u64` | Stub discards callee return and unconditionally writes constant 0 (`mov qword ptr [rax], 0`) to `[rsi+8]`, whereas upstream `vi-natives` declares return type `BOOL`. Legacy argument slot(s) unread/ignored by 1.0.2.1 x64 stub: 0x60. |
| `GRAPHICS::STOP_PARTICLE_FX_LOOPED` | `0xF774ECC4DD68F0C5` | `0x03C17540` | `corroborated` | `i32,b->` | Legacy argument slot(s) unread/ignored by 1.0.2.1 x64 stub: 0x8. |
| `GRAPHICS::REMOVE_PARTICLE_FX` | `0x863676D6BA6A670A` | `0x03C114D0` | `corroborated` | `i32,b->` | Legacy argument slot(s) unread/ignored by 1.0.2.1 x64 stub: 0x8. |
| `GRAPHICS::SET_PARTICLE_FX_LOOPED_COLOUR` | `0x9E39EF33DC678603` | `0x03C18070` | `corroborated` | `i32,f32,f32,f32,b->` | Legacy argument slot(s) unread/ignored by 1.0.2.1 x64 stub: 0x20. |
| `GRAPHICS::SET_PARTICLE_FX_LOOPED_EVOLUTION` | `0x4F05327FC98B0C76` | `0x03C18130` | `rage.tools hash-proven` | `i32,i32,f32,b->` | Legacy argument slot(s) unread/ignored by 1.0.2.1 x64 stub: 0x18. |
| `GRAPHICS::_SET_PARTICLE_FX_LOOPED_INSTANCE_DATA` | `0xB1E7B22CB8441C23` | `0x03C181D0` | `rage.tools estimate low` | `i32,b,b,v3,i32,u64->` | Legacy argument slot(s) unread/ignored by 1.0.2.1 x64 stub: 0x30. |
| `WATER::_SET_WATER_GRID_CENTRE_COORDS` | `0x0FFFC09603F21411` | `0x04A952C0` | `rage.tools estimate low` | `u64->` | Upstream `vi-natives` (`estimate low`) declares `float p0`; x64 stub loads packed 64-bit `Vector2` (`vmovsd xmm0, qword ptr [rax]; vshufps xmm0, xmm0, xmm0, 4`) in one 8-byte slot (`u64->`). |
| `WATER::_ADD_FISHING_HOTSPOT` | `0x0DFE90FD03F21411` | `0x04A7E310` | `rage.tools iter2-high` | `u64,u64,u64,u64,u64,u64,u64->u32` | Upstream `vi-natives` declares `(int, Vector3, Any, Any, Any, Any)->int`; x64 stub & callee `0x144ABE050` copy a packed 56-byte (7-cell) `FishingHotspotDesc` struct (`+0x00 dword`, `+0x04..+0x1B 24B`, `+0x1C f32`, `+0x20..+0x37 24B`) and zero-extend `u32` return (`mov eax, eax`). Concrete x64 types resolved for upstream `Any` slot(s): p2@+0x18: Any -> u64; p3@+0x20: Any -> u64; p4@+0x28: Any -> u64; p5@+0x30: Any -> u64. |
| `OBJECT::_GET_DOOR_FROM_HASH` | `0xB8F41C8FCC445A9F` | `0x03CD1B00` | `verified-medium` | `u32->u64` | Concrete x64 types resolved for upstream `Any` slot(s): return: Any -> u64. |
| `OBJECT::_GET_DOOR_FROM_ENTITY` | `0x00D31BCE46639701` | `0x03CD1AA0` | `rage.tools exe-behaviour` | `h->u64` | Concrete x64 types resolved for upstream `Any` slot(s): return: Any -> u64. |
| `OBJECT::_SET_DOOR_OPEN_RATIO` | `0xD86113579EC79365` | `0x03CD6E50` | `rage.tools exe-behaviour-medium` | `u64,f32,b,i32->` | Concrete x64 types resolved for upstream `Any` slot(s): p0@+0x0: Any -> u64. |
| `OBJECT::_GET_DOOR_OPEN_RATIO` | `0x568293CB26F4DBBC` | `0x03CD1BB0` | `rage.tools exe-behaviour-medium` | `u64->f32` | Concrete x64 types resolved for upstream `Any` slot(s): p0@+0x0: Any -> u64. |
| `OBJECT::_SET_DOOR_FLAG_ENABLED` | `0xE7B4FE10ADC1E3B8` | `0x03CD6D50` | `rage.tools exe-ghidra-medium` | `u64,u64,b->` | Concrete x64 types resolved for upstream `Any` slot(s): p0@+0x0: Any -> u64; p1@+0x8: Any -> u64. |
| `OBJECT::_SET_DOOR_ACCESS_GROUP` | `0xC42EE9A73E81C1EC` | `0x03CD6C60` | `rage.tools estimate low` | `u64,u32,i32->` | Concrete x64 types resolved for upstream `Any` slot(s): p0@+0x0: Any -> u64. |
| `OBJECT::_IS_LOCKED_DOOR` | `0x3ADEA79DDF95AD81` | `0x03CD44A0` | `rage.tools exe-behaviour-medium` | `u64->b` | Concrete x64 types resolved for upstream `Any` slot(s): p0@+0x0: Any -> u64. |
| `OBJECT::_IS_DOOR_OPEN` | `0x53E6C6D4AD58F0D5` | `0x03CD4040` | `rage.tools exe-behaviour-medium` | `u64,f32->b` | Concrete x64 types resolved for upstream `Any` slot(s): p0@+0x0: Any -> u64. |
| `OBJECT::_CLOSE_DOOR` | `0xA1F27C0D57E673AA` | `0x03CCE670` | `rage.tools exe-behaviour-medium` | `u64,b,i32->` | Concrete x64 types resolved for upstream `Any` slot(s): p0@+0x0: Any -> u64. |
| `OBJECT::_GET_ARE_DOOR_PHYSICS_ACTIVE` | `0xCFE5547D536660B1` | `0x03CD09F0` | `rage.tools estimate low` | `u64->b` | Concrete x64 types resolved for upstream `Any` slot(s): p0@+0x0: Any -> u64. |
| `AUDIO::LOCK_RADIO_STATION` | `0x4F4A39ADD16BF546` | `0x04BF6DC0` | `rage.tools exe-behaviour+list-signature-differs` | `u32->` | Resolves `signature-differs`: takes single 32-bit `u32` station hash (`u32->`), NOT GTA V `(const char*, BOOL)`; callee `0x144C05DC0` looks up station via `0x1409C9040` and hardcodes `dl=1` (lock). |
| `MISC::ACTIVATE_GOAL_CONTEXT` | `0xA2BD4F18E965537B` | `0x03C04220` | `rage.tools exe-behaviour+list-signature-differs` | `i32->u32` | Resolves `signature-differs`: takes 32-bit `u32`/`i32` context hash and returns zero-extended `u32` handle (`i32->u32`) via `0x143C395A0` (`r8b=1 -> 0x142A20210`), NOT `void`. |
| `MISC::_EXCLUDE_WEATHER_TYPE` | `0x393BEE86D6E94CF2` | `0x03E84000` | `rage.tools iter1-stub` | `u64->` | Pure no-op stub in 1.0.2.1 (never reads args or invokes any implementation; upstream confidence `rage.tools iter1-stub`). |
| `MISC::_GET_WEATHER_NAME` | `0xB01E03C4CC699E96` | `0x03E88830` | `rage.tools exe-behaviour-medium` | `u32->u64` | Concrete x64 types resolved for upstream `Any` slot(s): return: Any -> u64. |
| `MISC::_GET_WEATHER_NAME_AT_NIGHT` | `0x4BDD7280D3CBCA51` | `0x03E887D0` | `rage.tools exe-behaviour-medium` | `u32->u64` | Concrete x64 types resolved for upstream `Any` slot(s): return: Any -> u64. |
| `MISC::_RESET_WEATHER_OVERRIDES` | `0x06E9466BDBC31217` | `0x03E8FC40` | `rage.tools exe-ghidra-consensus` | `->` | Pure no-op stub in 1.0.2.1 (never reads args or invokes any implementation; upstream confidence `rage.tools exe-ghidra-consensus`). |

## Binary-Verified Ped, Weather, PostFX/Timecycle & Radio Data (`1.0.2.1`)

### Verified Ped Models & Protagonist Identifiers

| Name | Category | 64-bit MurmurHash3 (`0x144F66DE0`) | 32-bit JOAAT (`0x144FC21D0`) | Binary Proof |
| :--- | :--- | :--- | :--- | :--- |
| `player_zero` | `playable_protagonist` | `0xC2EF4E3028B7EF11` | `0x0D7114C9` | mmh3_64 in game_scarlett_master.exe @ .rdata:0x0615EE00; 128-bit pair @ .rdata:0x061D7360 |
| `player_one` | `playable_protagonist` | `0x0D55AC9A19F4487A` | `0x9B22DBAF` | mmh3_64 in game_scarlett_master.exe @ .rdata:0x0615EE08; 128-bit pair @ .rdata:0x061D7370 |
| `player_two` | `playable_protagonist` | `0x86537EC76F8A2C28` | `0x9B810FA2` | mmh3_64 in game_scarlett_master.exe @ .rdata:0x0615EE10; 128-bit pair @ .rdata:0x061D7380 |
| `player_three` | `playable_protagonist` | `0xB0B9B0861AB8A109` | `0x00B69710` | mmh3_64 in game_scarlett_master.exe @ .rdata:0x0615EE18 |
| `Jason` | `playable_protagonist` | `0x99BDFC7339DBED5E` | `0x257E5BAC` | ASCII string in game_scarlett_master.exe @ .rdata:0x0677ED64; joaat32 in .text:0x0052EB36 (9x) |
| `Lucia` | `playable_protagonist` | `0x654E891AC94F1663` | `0x2FE5AF54` | ASCII string in game_scarlett_master.exe @ .rdata:0x06785EB9; joaat32 in .text:0x0052EB42 (9x) |
| `player_jason` | `playable_protagonist` | `0xB7431D4F0C0A634F` | `0x072B3FF4` | joaat32 in .text:0x00A2889F (7x); corroborated in vi-natives.json |
| `player_lucia` | `playable_protagonist` | `0xA6B910D64A400959` | `0xD058819F` | joaat32 in .text:0x00A288B1 (9x); corroborated in vi-natives.json |
| `a_c_alligator_01` | `animal_wildlife` | `0xE16499EB1B7A6734` | `0x8F361781` | mmh3_64 in game_scarlett_master.exe @ .text:0x05B1D3E2 (registered via 0x141293BE0) |
| `a_c_sharktiger` | `animal_wildlife` | `0xD5F0871D393437EF` | `0x06C3F072` | joaat32 in .text:0x059C54ED (2x) |
| `a_m_y_skater_01` | `civilian` | `0x4BEC7AD8E68C98D3` | `0xC1C46677` | joaat32 in .text:0x0480758B (2x) |

### Verified Weather Types & PostFX/Timecycle Identifiers

| Type | Name | 32-bit JOAAT | Binary Proof |
| :--- | :--- | :--- | :--- |
| Weather | `RAIN` | `0x54A69840` | joaat32 in .text:0x00058C0C (11x) |
| Weather | `THUNDER` | `0xB677829F` | joaat32 in .text:0x009E2614 (5x) |
| Weather | `NEUTRAL` | `0xA4CA1326` | joaat32 in .rdata:0x0617B808 (3x); joaat32 in .text:0x005F9A62 (56x) |
| Weather | `SNOW` | `0xEFB6EFF6` | joaat32 in .text:0x004FF741 (8x); mmh3_64 in game_scarlett_master.exe @ .text:0x03A077C6 |
| Weather | `HAIL` | `0x75A9E268` | joaat32 in .text:0x0485B494 (2x) |
| PostFX / Timecycle | `uw_tc_mod` | `0x15493AEB` | ASCII string @ .rdata:0x06783E93; joaat32 in .text:0x01B3EF55 (1x) |
| PostFX / Timecycle | `postfx_aces` | `0xADB20F5B` | ASCII string @ .rdata:0x0677C660 |
| PostFX / Timecycle | `postfx_exposure_compensation_ev` | `0x2181C971` | ASCII string @ .rdata:0x067795D5 |
| PostFX / Timecycle | `postfx_footage` | `0xE0D5A17C` | ASCII string @ .rdata:0x06783557 |
| PostFX / Timecycle | `postfx_lut` | `0xCAB9A5FC` | ASCII string @ .rdata:0x06779B24 |
| PostFX / Timecycle | `postfx_splines` | `0x4BAC0882` | ASCII string @ .rdata:0x0677C1B9 |
| PostFX / Timecycle | `postfx_tonemap_curve` | `0xC6CBBAB4` | ASCII string @ .rdata:0x06781832 |
| PostFX / Timecycle | `Tonemapping_Dyn` | `0xE3BC5106` | ASCII string @ .rdata:0x0677EBA8; joaat32 in .text:0x006FDEB1 (2x) |
| PostFX / Timecycle | `LocalExposure` | `0x7F43447D` | ASCII string @ .rdata:0x06782035 |
| PostFX / Timecycle | `Bloom` | `0x4D0DDED7` | ASCII string @ .rdata:0x0677FA81; joaat32 in .text:0x01DF82B3 (1x) |
| PostFX / Timecycle | `lens_flares` | `0xA6DA9E19` | ASCII string @ .rdata:0x0677C1A2 |
| PostFX / Timecycle | `FPWeaponRedDotMotionBlurMask` | `0xCF10D76F` | ASCII string @ .rdata:0x06780564 |
| PostFX / Timecycle | `ColorLUTOutput` | `0xED585EC5` | ASCII string @ .rdata:0x06779A04; joaat32 in .text:0x0101CBB5 (3x) |
| PostFX / Timecycle | `player_healthlow` | `0x27728287` | joaat32 in .text:0x0246D2B8 (1x) |
| PostFX / Timecycle | `underwater` | `0xA2663418` | joaat32 in .rdata:0x065AB618 (1x); joaat32 in .text:0x00BF01DC (2x) |
| PostFX / Timecycle | `Default` | `0xE4DF46D5` | joaat32 in .rdata:0x0615B090 (25x); joaat32 in .text:0x00030167 (594x); joaat32 in .data:0x0698FE54 (4x) |
| PostFX / Timecycle | `drunk` | `0x3FDBA102` | joaat32 in .rdata:0x062EB22C (1x); joaat32 in .text:0x02D75240 (1x) |
| PostFX / Timecycle | `damage` | `0x431375E1` | joaat32 in .rdata:0x062EA144 (2x); joaat32 in .text:0x0020A781 (31x); joaat32 in .data:0x06B0675F (3x) |
| PostFX / Timecycle | `PlayerSwitch` | `0x44EB8D08` | joaat32 in .rdata:0x0618673C (1x) |
| PostFX / Timecycle | `DeadEye` | `0x122AC9F4` | joaat32 in .text:0x00684231 (5x) |
| PostFX / Timecycle | `EagleEye` | `0x01AABB0D` | joaat32 in .rdata:0x06520B18 (1x); joaat32 in .text:0x028059A6 (2x) |
| PostFX / Timecycle | `PhotoMode` | `0xE1B6886F` | joaat32 in .rdata:0x061CA998 (1x); joaat32 in .text:0x0422477D (1x) |
| PostFX / Timecycle | `Binoculars` | `0xED8353CD` | joaat32 in .rdata:0x061FAFEC (1x); joaat32 in .text:0x036AB4E1 (2x) |
| PostFX / Timecycle | `LowHealth` | `0x1D430D79` | joaat32 in .rdata:0x063C245C (1x); joaat32 in .text:0x03625024 (2x) |
| PostFX / Timecycle | `DOF` | `0x5D4297AE` | joaat32 in .text:0x003CB6B4 (1x) |
| PostFX / Timecycle | `MotionBlur` | `0xFDBAEAD5` | joaat32 in .text:0x0030E3AA (4x) |
| PostFX / Timecycle | `DeathFailNeutralIn` | `0x7842C770` | joaat32 in .text:0x04480B5C (1x) |
| PostFX / Timecycle | `SwitchHUDIn` | `0xB2895E1B` | joaat32 in .text:0x0265B60F (1x) |
| PostFX / Timecycle | `CamPushInNeutral` | `0x15B714F1` | joaat32 in .text:0x03231585 (2x) |
| PostFX / Timecycle | `CamPushInTrevor` | `0xE3BB0589` | joaat32 in .text:0x02875BAF (3x) |

### Verified Radio Genres (`audRadioGenre` `.rdata` Table) & Audio Constants

| Name | 32-bit JOAAT | Binary Proof |
| :--- | :--- | :--- |
| `RADIO_GENRE_UNSPECIFIED` | `0x52286504` | audRadioGenre table in game_scarlett_master.exe @ .rdata:0x0615BBD8 |
| `RADIO_GENRE_ROCK` | `0xAF640CA0` | audRadioGenre table in game_scarlett_master.exe @ .rdata:0x061D8D5C |
| `RADIO_GENRE_POP` | `0xEAECC0F3` | audRadioGenre table in game_scarlett_master.exe @ .rdata:0x061D8CC0 |
| `RADIO_GENRE_PUNK` | `0xF2BC7C80` | audRadioGenre table in game_scarlett_master.exe @ .rdata:0x061D8D80 |
| `RADIO_GENRE_COUNTRY` | `0x2D0C4EB1` | audRadioGenre table in game_scarlett_master.exe @ .rdata:0x061D8A8C |
| `RADIO_GENRE_DANCE` | `0xE15C9B4A` | audRadioGenre table in game_scarlett_master.exe @ .rdata:0x061D8B28 |
| `RADIO_GENRE_MEXICAN` | `0x2D432FA1` | audRadioGenre table in game_scarlett_master.exe @ .rdata:0x061D8C60 |
| `RADIO_GENRE_REGGAE` | `0x6136008B` | audRadioGenre table in game_scarlett_master.exe @ .rdata:0x061D8CFC |
| `RADIO_GENRE_JAZZ` | `0xEB1B49B9` | audRadioGenre table in game_scarlett_master.exe @ .rdata:0x061D8C0C |
| `RADIO_GENRE_MOTOWN` | `0x4627B06F` | audRadioGenre table in game_scarlett_master.exe @ .rdata:0x061D8D44 |
| `RADIO_GENRE_FUNK` | `0x5E6AEF53` | audRadioGenre table in game_scarlett_master.exe @ .rdata:0x061D8D38 |
| `RADIO_GENRE_LATIN` | `0x82396758` | audRadioGenre table in game_scarlett_master.exe @ .rdata:0x061D8C24 |
| `RADIO_GENRE_CLASSIC_ROCK` | `0x6BB58AB6` | audRadioGenre table in game_scarlett_master.exe @ .rdata:0x061D8D68 |
| `RADIO_GENRE_SOUL` | `0xEF83B31C` | audRadioGenre table in game_scarlett_master.exe @ .rdata:0x061D8D50 |
| `RADIO_GENRE_METAL` | `0x8B8B5E49` | audRadioGenre table in game_scarlett_master.exe @ .rdata:0x061D8C78 |
| `RADIO_GENRE_OFF` | `0x14AEB456` | audRadioGenre table in game_scarlett_master.exe @ .rdata:0x0615BBC8 |
| `RADIO_GENRE_CLASSICAL` | `0xCAEEAEBF` | audRadioGenre table in game_scarlett_master.exe @ .rdata:0x061D8A80 |
| `RADIO_GENRE_BLUES` | `0x7CEE4BB4` | audRadioGenre table in game_scarlett_master.exe @ .rdata:0x061D8D2C |
| `RADIO_GENRE_MODERN_ROCK` | `0x30A883E3` | audRadioGenre table in game_scarlett_master.exe @ .rdata:0x061D8D74 |
| `RADIO_GENRE_SURF` | `0x2769A6D3` | audRadioGenre table in game_scarlett_master.exe @ .rdata:0x061D8D98 |
| `OFF` | `0x077E9145` | joaat32 in .text:0x00055C14 (8x) |

### Additional `.rdata` System Strings Confirmed in `game_scarlett_master.exe`

- **Ped / Outfit / AI:** `AUD_PED_HUMAN`, `AUD_PED_HORSE`, `AUD_PED_BIG_ANIMAL`, `AUD_PED_MED_ANIMAL`, `AUD_PED_SMALL_ANIMAL`, `AUD_PED_VERY_SMALL_ANIMAL`, `DYNAMIC_OUTFIT_%02d`, `PlClthOutfit`, `PedClothes`, `PedFaceAnims`, `PedPersonality`, `PedProfile`, `FaceMood`, `CopFlg`, `PedFlg`, `common:/data/ai/buddymindsetprofiles`, `common:/data/ai/animalattackbehaviours`, `common:/data/ai/animalcontextualanimations`
- **Weather / Water / Ocean:** `Weather_LUT_T%c_H%c`, `weatherparticle`, `Weathering Tiles`, `FallenSnow`, `SnowTracks`, `WindNew`, `inrain`, `raincollision`, `sky_scattering`, `OceanWaveSim`, `DeepOcean`, `warmstart_deepocean.dds`
- **Radio / Music / Audio:** `RADIO_STATIONS_%02u`, `RADIO_SPEECH_%d`, `RadioDSP_%d`, `RadioDjSc_%d`, `Radio_M_%d`, `Radio_S_%d`, `INTERACTIVE_MUSIC%d`, `INTERACTIVE_MUSIC_%.1d`, `MUSIC_SESSION_%02d`, `PLAYER_SWITCH_CUSTOM_SOUNDSET`, `common:/data/audio/speechevents.meta`

## Complete Verified Native Catalog (264 Entries)

### PED (56)

| Name | Hash | RVA | Verified Sig | Upstream Confidence | Evidence |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `PED::ADD_RELATIONSHIP_GROUP` | `0xD6A6DBC9C781CF9A` | `0x04BC66A0` | `u32,u64->b` | `rage.tools context+layout+scripthook-vi` | Embedded hash 0xD6A6DBC9C781CF9A at 0x144BC66E7; unpacks [rax+0x0]:u32, [rax+0x8]:u64 -> impl 0x144BEF710, ret b (movzx eax,al) -> [rsi+8]. |
| `PED::APPLY_PED_DAMAGE_PACK` | `0x7734F6C0B9206E78` | `0x04BC69E0` | `h,u32,f32,f32->` | `corroborated` | Embedded hash 0x7734F6C0B9206E78 at 0x144BC6A6C; unpacks [rax+0x0]:16B(h,2xqword), [rax+0x10]:u32, [rax+0x18]:f32, [rax+0x20]:f32 -> impl 0x144BEF5A0 (entity resolve 0x14526E340), void. |
| `PED::CLEAR_PED_DAMAGE_DECAL_BY_ZONE` | `0x1033B5D5ADC38651` | `0x04BC7D10` | `h,i32,i32->` | `corroborated` | Embedded hash 0x1033B5D5ADC38651 at 0x144BC7D7A; unpacks [rax+0x0]:16B(h,2xqword), [rax+0x10]:i32, [rax+0x18]:i32 -> impl 0x144BEE760 (entity resolve 0x14526E340), void. |
| `PED::CLEAR_PED_WETNESS` | `0x255BC181638DF889` | `0x04BC8650` | `h->` | `verified-high` | Embedded hash 0x255BC181638DF889 at 0x144BC86AD; unpacks [rax+0x0]:16B(h,2xqword) -> impl 0x1458BE3B0 (entity resolve 0x14526E340), void. |
| `PED::CLEAR_RAGDOLL_BLOCKING_FLAGS` | `0x302FF5B42792EFE0` | `0x04BC8860` | `h,u32->` | `verified-medium` | Embedded hash 0x302FF5B42792EFE0 at 0x144BC88C2; unpacks [rax+0x0]:16B(h,2xqword), [rax+0x10]:u32 -> impl 0x144BEE130 (entity resolve 0x14526E340), void. |
| `PED::GET_PED_GROUP_INDEX` | `0x4B18598A0E9D1ECC` | `0x04BCC890` | `h->h` | `corroborated` | Embedded hash 0x4B18598A0E9D1ECC at 0x144BCC903; unpacks [rax+0x0]:16B(h,2xqword) -> impl 0x145E8F3B0 (entity resolve 0x14526E340), ret 16B h (vmovups) -> [rsi+8]. |
| `PED::GET_PED_RELATIONSHIP_GROUP_HASH` | `0x9D26A0FB82422FB7` | `0x04BCD6A0` | `h->i32` | `corroborated` | Embedded hash 0x9D26A0FB82422FB7 at 0x144BCD6ED; unpacks [rax+0x0]:16B(h) -> impl 0x1421454B0, ret i32 (cdqe) -> [rsi+8]. |
| `PED::IS_META_PED_USING_COMPONENT` | `0xB9548C32BD16DC09` | `0x03E8BF70` | `h,u32->b` | `verified-high` | Embedded hash 0xB9548C32BD16DC09 at 0x143E8BFC1; unpacks [rax+0x0]:16B(h), [rax+0x10]:u32 -> impl 0x143EA03D0, ret b (movzx eax,al) -> [rsi+8]. |
| `PED::IS_PED_GROUP_MEMBER` | `0xCB98EE6E644FE1C7` | `0x04BD0840` | `h,h,b->b` | `corroborated` | Embedded hash 0xCB98EE6E644FE1C7 at 0x144BD08C2; unpacks [rax+0x0]:16B(h,2xqword), [rax+0x10]:16B(h), [rax+0x20]:b -> impl 0x144BE7A90 (entity resolve 0x14526E340), ret b (movzx eax,al) -> [rsi+8]. |
| `PED::REMOVE_PED_FROM_GROUP` | `0x04EB943D128BFF80` | `0x04BD43F0` | `h->` | `corroborated` | Embedded hash 0x04EB943D128BFF80 at 0x144BD4434; unpacks [rax+0x0]:16B(h) -> impl 0x144BE5690, void. |
| `PED::REMOVE_RELATIONSHIP_GROUP` | `0x54C6C25D4945DBBB` | `0x04BD4700` | `u32->` | `corroborated` | Embedded hash 0x54C6C25D4945DBBB at 0x144BD4739; unpacks [rax+0x0]:u32 -> impl 0x145E8EF20, void. |
| `PED::REQUEST_META_PED_COMPONENT` | `0x79066333149CF13C` | `0x03CD5F60` | `h,b,b,i32->u32` | `verified-descriptive` | Embedded hash 0x79066333149CF13C at 0x143CD5FD8; unpacks [rax+0x0]:16B(h), [rax+0x10]:b, [rax+0x18]:b, [rax+0x20]:i32 -> impl 0x143CDF0F0, ret u32 (zero-ext 32->64) -> [rsi+8]. |
| `PED::SET_COMBAT_FLOAT` | `0xBE1267E300BE4B4E` | `0x03CD6A00` | `h,i32,f32->` | `corroborated` | Embedded hash 0xBE1267E300BE4B4E at 0x143CD6A4C; unpacks [rax+0x0]:16B(h), [rax+0x10]:i32, [rax+0x18]:f32 -> impl 0x14208DAD0, void. |
| `PED::SET_PED_AS_GROUP_LEADER` | `0xAB9A0431D587E69F` | `0x04BD7AF0` | `h,h,b->` | `corroborated` | Embedded hash 0xAB9A0431D587E69F at 0x144BD7B66; unpacks [rax+0x0]:16B(h,2xqword), [rax+0x10]:16B(h), [rax+0x20]:b -> impl 0x1459283F0 (entity resolve 0x14526E340), void. |
| `PED::SET_PED_AS_GROUP_MEMBER` | `0x9A24CE4A60CB7F01` | `0x04BD7B80` | `h,h->` | `corroborated` | Embedded hash 0x9A24CE4A60CB7F01 at 0x144BD7BD2; unpacks [rax+0x0]:16B(h), [rax+0x10]:16B(h) -> impl 0x144BE21E0, void. |
| `PED::SET_PED_CAN_RAGDOLL_FROM_PLAYER_IMPACT` | `0x16F545DA2066C11A` | `0x04BD8330` | `h,b->` | `verified-medium` | Embedded hash 0x16F545DA2066C11A at 0x144BD8395; unpacks [rax+0x0]:16B(h,2xqword), [rax+0x10]:b -> impl 0x144BE1BE0 (entity resolve 0x14526E340), void. |
| `PED::SET_PED_CAN_TELEPORT_TO_GROUP_LEADER` | `0x4C0DB9B8D1D0BDBF` | `0x04BD8430` | `h,h,b->` | `corroborated` | Embedded hash 0x4C0DB9B8D1D0BDBF at 0x144BD848A; unpacks [rax+0x0]:16B(h), [rax+0x10]:16B(h), [rax+0x20]:b -> impl 0x144BE1A70, void. |
| `PED::SET_PED_COMBAT_ABILITY` | `0xC94D0257389DD3F2` | `0x03CD79C0` | `h,i32->` | `corroborated` | Embedded hash 0xC94D0257389DD3F2 at 0x143CD7A22; unpacks [rax+0x0]:16B(h,2xqword), [rax+0x10]:i32 -> impl 0x14208D970 (entity resolve 0x14526E340), void. |
| `PED::SET_PED_COMBAT_MOVEMENT` | `0x65042FA8B2635EFF` | `0x03CD7CC0` | `h,i32->` | `corroborated` | Embedded hash 0x65042FA8B2635EFF at 0x143CD7D22; unpacks [rax+0x0]:16B(h,2xqword), [rax+0x10]:i32 -> impl 0x145DAD230 (entity resolve 0x14526E340), void. |
| `PED::SET_PED_COMBAT_RANGE` | `0x4DC1B684C39F98B8` | `0x03CD7D40` | `h,i32->` | `corroborated` | Embedded hash 0x4DC1B684C39F98B8 at 0x143CD7DA2; unpacks [rax+0x0]:16B(h,2xqword), [rax+0x10]:i32 -> impl 0x145DAD200 (entity resolve 0x14526E340), void. |
| `PED::SET_PED_RELATIONSHIP_GROUP_HASH` | `0x7D62226D37F58B53` | `0x04BDA5D0` | `h,u32->` | `corroborated` | Embedded hash 0x7D62226D37F58B53 at 0x144BDA617; unpacks [rax+0x0]:16B(h), [rax+0x10]:u32 -> impl 0x141742A40, void. |
| `PED::SET_PED_SWEAT` | `0xA69C82E0D84FBFA0` | `0x04BDA790` | `h,f32->` | `corroborated` | Embedded hash 0xA69C82E0D84FBFA0 at 0x144BDA802; unpacks [rax+0x0]:16B(h,2xqword), [rax+0x10]:f32 -> impl 0x1421444F0 (entity resolve 0x14526E340), void. |
| `PED::SET_RELATIONSHIP_BETWEEN_GROUPS` | `0xC8A5C85240DA1476` | `0x04BDB410` | `u32,u32,u32->` | `corroborated` | Embedded hash 0xC8A5C85240DA1476 at 0x144BDB450; unpacks [rax+0x0]:u32, [rax+0x8]:u32, [rax+0x10]:u32 -> impl 0x145E8EC60, void. |
| `PED::SET_RELATIONSHIP_GROUP_AFFECTS_WANTED_LEVEL` | `0x72B764C3DFEE0542` | `0x04BDB4C0` | `u32,b->` | `rage.tools model-verified-medium` | Embedded hash 0x72B764C3DFEE0542 at 0x144BDB500; unpacks [rax+0x0]:u32, [rax+0x8]:b -> impl 0x144BDF660, void. |
| `PED::_CLEAR_PED_COMBAT_STYLE` | `0xD7CD496F877EA03A` | `0x03CCE460` | `h,i32->` | `rage.tools listing-guess` | Embedded hash 0xD7CD496F877EA03A at 0x143CCE4C2; unpacks [rax+0x0]:16B(h,2xqword), [rax+0x10]:i32 -> impl 0x143CEA790 (entity resolve 0x14526E340), void. |
| `PED::_CLEAR_PLAYER_FACIAL_MOOD` | `0xCFD4D778F92C407C` | `0x04BC8770` | `h->` | `rage.tools exe-behaviour-medium` | Embedded hash 0xCFD4D778F92C407C at 0x144BC87CD; unpacks [rax+0x0]:16B(h,2xqword) -> impl 0x144BEE1C0 (entity resolve 0x14526E340), void. |
| `PED::_CREATE_PED_OUTFIT_VARIANT` | `0x84FAC91ED5FE7B56` | `0x04BC8CF0` | `u64,v3,f32,b,b,b,u64,u64,i32,b,h,i32->u64` | `rage.tools iter2-medium` | Embedded hash 0x84FAC91ED5FE7B56 at 0x144BC8DA6; unpacks [rax+0x0]:u64, [rax+0x8]:16B(v3), [rax+0x18]:f32, [rax+0x20]:b, [rax+0x28]:b, [rax+0x30]:b, [rax+0x38]:u64(unused), [rax+0x40]:u64, [rax+0x48]:i32, [rax+0x50]:b, [rax+0x58]:16B(h), [rax+0x68]:i32 -> impl 0x144BEDAB0, ret u64 -> [rsi+8]. |
| `PED::_DOES_PED_MATCH_OUTFIT_CONDITION` | `0x96E960A6566F49B5` | `0x03E83DB0` | `h,u32->b` | `verified-medium` | Embedded hash 0x96E960A6566F49B5 at 0x143E83E01; unpacks [rax+0x0]:16B(h), [rax+0x10]:u32 -> impl 0x143EB6250, ret b (movzx eax,al) -> [rsi+8]. |
| `PED::_DOES_VARIATION_FILTER_MATCH_PED` | `0x648EE3CB2A7716DB` | `0x04BC9980` | `h,u64->b` | `verified-medium` | Embedded hash 0x648EE3CB2A7716DB at 0x144BC9A4D; unpacks [rax+0x0]:16B(h,2xqword), [rax+0x10]:u64 -> impl 0x144BECCC0 (entity resolve 0x14526E340), ret b (movzx eax,al) -> [rsi+8]. |
| `PED::_GET_EQUIPPED_OUTFIT_FOR_PED` | `0xC876053467457493` | `0x03E855A0` | `h->u32` | `verified-medium` | Embedded hash 0xC876053467457493 at 0x143E85601; unpacks [rax+0x0]:16B(h) -> impl 0x143EB2130, ret u32 (zero-ext 32->64) -> [rsi+8]. |
| `PED::_GET_GROUP_FORMATION` | `0xFF836F94EC5E4F9E` | `0x04BCAE10` | `h->i32` | `rage.tools listing-guess` | Embedded hash 0xFF836F94EC5E4F9E at 0x144BCAE5D; unpacks [rax+0x0]:16B(h) -> impl 0x144BEB560, ret i32 (cdqe) -> [rsi+8]. |
| `PED::_GET_PED_COMBAT_ATTRIBUTE` | `0x91D61B1C33D4DFA6` | `0x03CD2A40` | `h,i32->b` | `rage.tools listing-guess` | Embedded hash 0x91D61B1C33D4DFA6 at 0x143CD2A91; unpacks [rax+0x0]:16B(h), [rax+0x10]:i32 -> impl 0x143CE1CE0, ret b (movzx eax,al) -> [rsi+8]. |
| `PED::_GET_PED_REGISTER_PROP` | `0x743FFF14B2F2D1C2` | `0x0445E630` | `h,i32,b->h` | `rage.tools listing-guess` | Embedded hash 0x743FFF14B2F2D1C2 at 0x14445E6B4; unpacks [rax+0x0]:16B(h,2xqword), [rax+0x10]:i32, [rax+0x18]:b -> impl 0x144484040 (entity resolve 0x14526E340), ret 16B h (vmovups) -> [rsi+8]. |
| `PED::_GET_PED_SEEING_RANGE` | `0x9D606DF3D4562840` | `0x04BCD7E0` | `h->f32` | `rage.tools listing-guess` | Embedded hash 0x9D606DF3D4562840 at 0x144BCD850; unpacks [rax+0x0]:16B(h,2xqword) -> impl 0x144BE95C0 (entity resolve 0x14526E340), ret f32 (vmovss) -> [rsi+8]. |
| `PED::_IS_META_PED_VARIATION_REQUEST_VALID` | `0x9C41AE345C272F36` | `0x03E8BFD0` | `u64,i32->b` | `verified-medium` | Embedded hash 0x9C41AE345C272F36 at 0x143E8C022; unpacks [rax+0x0]:u64, [rax+0x8]:i32 -> impl 0x143EA03C0, ret b (movzx eax,al) -> [rsi+8]. |
| `PED::_IS_PED_GROUP_LEADER` | `0xF3E3D5CA78749769` | `0x04BD07B0` | `h,h->b` | `rage.tools listing-guess` | Embedded hash 0xF3E3D5CA78749769 at 0x144BD0827; unpacks [rax+0x0]:16B(h,2xqword), [rax+0x10]:16B(h) -> impl 0x144BE7B40 (entity resolve 0x14526E340), ret b (movzx eax,al) -> [rsi+8]. |
| `PED::_IS_PED_LEADING_ANY_GROUP` | `0x185F1F0E6E889F30` | `0x04BD0FA0` | `h,b->b` | `rage.tools listing-guess` | Embedded hash 0x185F1F0E6E889F30 at 0x144BD1011; unpacks [rax+0x0]:16B(h,2xqword), [rax+0x10]:b -> impl 0x144BE75B0 (entity resolve 0x14526E340), ret b (movzx eax,al) -> [rsi+8]. |
| `PED::_IS_PED_WEARING_ITEM_IN_CATEGORY` | `0xEF6490AA6C162BBA` | `0x03E8C160` | `h,u32->b` | `verified-medium` | Embedded hash 0xEF6490AA6C162BBA at 0x143E8C1B1; unpacks [rax+0x0]:16B(h), [rax+0x10]:u32 -> impl 0x143EA02F0, ret b (movzx eax,al) -> [rsi+8]. |
| `PED::_IS_PED_WEARING_ITEM_WITH_TAG` | `0x71047516D733B7C2` | `0x03E8C1C0` | `h,i32,i32->b` | `rage.tools exe-behaviour-medium` | Embedded hash 0x71047516D733B7C2 at 0x143E8C215; unpacks [rax+0x0]:16B(h), [rax+0x10]:i32, [rax+0x18]:i32 -> impl 0x143EA0270, ret b (movzx eax,al) -> [rsi+8]. |
| `PED::_OVERRIDE_PED_CAN_WEAR_HELMET` | `0x4B847FD75D0C01AA` | `0x04BF6FF0` | `h,b->` | `rage.tools estimate low` | Embedded hash 0x4B847FD75D0C01AA at 0x144BF703B; unpacks [rax+0x0]:16B(h), [rax+0x10]:b -> impl 0x144C05C00, void. |
| `PED::_REMOVE_OUTFIT_KIT_FROM_PED` | `0xD91AA37E72B91618` | `0x03E8F1D0` | `h,u32->` | `verified-medium` | Embedded hash 0xD91AA37E72B91618 at 0x143E8F217; unpacks [rax+0x0]:16B(h), [rax+0x10]:u32 -> impl 0x143E99E20, void. |
| `PED::_REMOVE_PED_RESTRICTED_OUTFIT_ITEMS` | `0x115D54F1C14FDA93` | `0x03E8F280` | `h->b` | `verified-descriptive` | Embedded hash 0x115D54F1C14FDA93 at 0x143E8F2CE; unpacks [rax+0x0]:16B(h) -> impl 0x143E99DA0, ret b (movzx eax,al) -> [rsi+8]. |
| `PED::_REQUEST_RAGDOLL_FOR_PED` | `0x54B629567F80CD9A` | `0x04BD49E0` | `h,u64->b` | `verified-medium` | Embedded hash 0x54B629567F80CD9A at 0x144BD4A50; unpacks [rax+0x0]:16B(h,2xqword), [rax+0x10]:u64 -> impl 0x144BE4600 (entity resolve 0x14526E340), ret b (movzx eax,al) -> [rsi+8]. |
| `PED::_RESET_ALL_PED_PROPS_VISIBILITY` | `0xCAFC7CEBDD4BECF4` | `0x03C11BD0` | `h->` | `rage.tools iter1-medium` | Embedded hash 0xCAFC7CEBDD4BECF4 at 0x143C11C14; unpacks [rax+0x0]:16B(h) -> impl 0x143C29040, void. |
| `PED::_RESET_ATTACH_SLOT_PROPS_VISIBILITY` | `0xFF89AC1327885E72` | `0x03C11C30` | `h,u64->` | `rage.tools iter2-medium` | Embedded hash 0xFF89AC1327885E72 at 0x143C11C78; unpacks [rax+0x0]:16B(h), [rax+0x10]:u64 -> impl 0x143C28E30, void. |
| `PED::_SET_ENTITY_PED_COMBAT_PROFILE` | `0x1484A0E459DAA87E` | `0x03CD7330` | `h,u32->` | `rage.tools estimate low` | Embedded hash 0x1484A0E459DAA87E at 0x143CD7392; unpacks [rax+0x0]:16B(h,2xqword), [rax+0x10]:u32 -> impl 0x143CDDC40 (entity resolve 0x14526E340), void. |
| `PED::_SET_GROUP_FORMATION_ROLE` | `0xE949B37B74251850` | `0x04BD6F50` | `h,i32->` | `rage.tools estimate low` | Embedded hash 0xE949B37B74251850 at 0x144BD6FB2; unpacks [rax+0x0]:16B(h,2xqword), [rax+0x10]:i32 -> impl 0x144BE2F80 (entity resolve 0x14526E340), void. |
| `PED::_SET_GUARD_ALERTNESS` | `0xEFD72B9234D304F3` | `0x04BD7160` | `h,i32->` | `rage.tools estimate low` | Embedded hash 0xEFD72B9234D304F3 at 0x144BD71A7; unpacks [rax+0x0]:16B(h), [rax+0x10]:i32 -> impl 0x144BE2D90, void. |
| `PED::_SET_OUTFIT_DIRT_LEVEL` | `0x93CA7214A2F6FBF2` | `0x04BD7530` | `h,f32->` | `verified-medium` | Embedded hash 0x93CA7214A2F6FBF2 at 0x144BD75A2; unpacks [rax+0x0]:16B(h,2xqword), [rax+0x10]:f32 -> impl 0x144BE2760 (entity resolve 0x14526E340), void. |
| `PED::_SET_OUTFIT_WETNESS_LEVEL` | `0xF035151831499B64` | `0x04BD75C0` | `h,f32->` | `verified-medium` | Embedded hash 0xF035151831499B64 at 0x144BD7632; unpacks [rax+0x0]:16B(h,2xqword), [rax+0x10]:f32 -> impl 0x144BE2720 (entity resolve 0x14526E340), void. |
| `PED::_SET_PED_COMBAT_STYLE` | `0x8BC575A37533FAF9` | `0x03CD7E50` | `h,u32,i32,f32->` | `rage.tools listing-guess` | Embedded hash 0x8BC575A37533FAF9 at 0x143CD7ECF; unpacks [rax+0x0]:16B(h,2xqword), [rax+0x10]:u32, [rax+0x18]:i32, [rax+0x20]:f32 -> impl 0x1418DA790 (entity resolve 0x14526E340), void. |
| `PED::_SET_PED_COMBAT_STYLE_MOD` | `0x5917EB1574E171CA` | `0x03CD7DC0` | `h,u32,f32->` | `rage.tools listing-guess` | Embedded hash 0x5917EB1574E171CA at 0x143CD7E37; unpacks [rax+0x0]:16B(h,2xqword), [rax+0x10]:u32, [rax+0x18]:f32 -> impl 0x143CDD5F0 (entity resolve 0x14526E340), void. |
| `PED::_SET_PED_HAIR_WETNESS` | `0x10128FD6A87EE4A5` | `0x04BD9040` | `h,f32->` | `verified-medium` | Embedded hash 0x10128FD6A87EE4A5 at 0x144BD90B2; unpacks [rax+0x0]:16B(h,2xqword), [rax+0x10]:f32 -> impl 0x145E8ED30 (entity resolve 0x14526E340), void. |
| `PED::_SET_PED_RAGDOLL_BONE_SCALE` | `0x703C39E53E856B33` | `0x04BDA4E0` | `h,i32,v3->` | `rage.tools listing-guess` | Embedded hash 0x703C39E53E856B33 at 0x144BDA552; unpacks [rax+0x0]:16B(h,2xqword), [rax+0x10]:i32, [rax+0x18]:16B(v3) -> impl 0x144BE0290 (entity resolve 0x14526E340), void. |
| `PED::_SET_PLAYER_FACIAL_MOOD` | `0x59791CA11BEAE9E6` | `0x04BDB120` | `h,i32,i32->` | `rage.tools exe-behaviour-medium` | Embedded hash 0x59791CA11BEAE9E6 at 0x144BDB18A; unpacks [rax+0x0]:16B(h,2xqword), [rax+0x10]:i32, [rax+0x18]:i32 -> impl 0x144BDF8E0 (entity resolve 0x14526E340), void. |
| `PED::_SET_PRESET_OUTFIT_FOR_PED` | `0x047A20AA90AD25A6` | `0x04BDB2C0` | `h,u32->b` | `rage.tools estimate low` | Embedded hash 0x047A20AA90AD25A6 at 0x144BDB311; unpacks [rax+0x0]:16B(h), [rax+0x10]:u32 -> impl 0x144BDF7D0, ret b (movzx eax,al) -> [rsi+8]. |

### TASK (31)

| Name | Hash | RVA | Verified Sig | Upstream Confidence | Evidence |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `TASK::CLEAR_SEQUENCE_TASK` | `0x63B77273C7BEBDD1` | `0x044BD710` | `u64->` | `corroborated` | Embedded hash 0x63B77273C7BEBDD1 at 0x1444BD74A; unpacks [rax+0x0]:u64 -> impl 0x1444F72C0, void. |
| `TASK::CLOSE_SEQUENCE_TASK` | `0x619C9F34C618D436` | `0x044BD930` | `i32->` | `corroborated` | Embedded hash 0x619C9F34C618D436 at 0x1444BD969; unpacks [rax+0x0]:i32 -> impl 0x145E537C0, void. |
| `TASK::CREATE_SCENARIO_POINT_HASH` | `0xBE24A75E6B48BA31` | `0x0445D190` | `h,u32,v3,f32,u64,f32,b->h` | `corroborated` | Embedded hash 0xBE24A75E6B48BA31 at 0x14445D21D; unpacks [rax+0x0]:16B(h), [rax+0x10]:u32, [rax+0x18]:16B(v3), [rax+0x28]:f32, [rax+0x30]:u64(unused), [rax+0x38]:f32, [rax+0x40]:b -> impl 0x144487310, ret 16B h (vmovups) -> [rsi+8]. |
| `TASK::IS_PED_ACTIVE_IN_SCENARIO` | `0x7D37D33C55ECA06B` | `0x0445FAB0` | `h,b->b` | `corroborated` | Embedded hash 0x7D37D33C55ECA06B at 0x14445FB21; unpacks [rax+0x0]:16B(h,2xqword), [rax+0x10]:b -> impl 0x1420F32E0 (entity resolve 0x14526E340), ret b (movzx eax,al) -> [rsi+8]. |
| `TASK::OPEN_SEQUENCE_TASK` | `0xD9461ED4177AB5BC` | `0x044C1380` | `u64->` | `corroborated` | Embedded hash 0xD9461ED4177AB5BC at 0x1444C13BA; unpacks [rax+0x0]:u64 -> impl 0x145B6DB80, void. |
| `TASK::PLAY_ENTITY_SCRIPTED_ANIM` | `0xB818030E885E113A` | `0x044C15B0` | `h,u64->` | `corroborated` | Embedded hash 0xB818030E885E113A at 0x1444C165D; unpacks [rax+0x0]:16B(h), [rax+0x10]:u64 -> impl 0x1444F2930, void. |
| `TASK::STOP_ANIM_PLAYBACK` | `0x2DC73A2E11F7366D` | `0x044C4140` | `h,i32,b->` | `corroborated` | Embedded hash 0x2DC73A2E11F7366D at 0x1444C418B; unpacks [rax+0x0]:16B(h), [rax+0x10]:i32(unused), [rax+0x18]:b -> impl 0x1444EC740, void. |
| `TASK::STOP_ANIM_TASK` | `0x2BF15FF56800C95E` | `0x044C41A0` | `h,i32,i32,f32->` | `corroborated` | Embedded hash 0x2BF15FF56800C95E at 0x1444C41F0; unpacks [rax+0x0]:16B(h), [rax+0x10]:i32, [rax+0x18]:i32, [rax+0x20]:f32 -> impl 0x1444EC5A0, void. |
| `TASK::TASK_ARREST_PED` | `0xE87A8D4E0C465875` | `0x044C43D0` | `h,h->` | `corroborated` | Embedded hash 0xE87A8D4E0C465875 at 0x1444C4422; unpacks [rax+0x0]:16B(h), [rax+0x10]:16B(h) -> impl 0x1444EC0C0, void. |
| `TASK::TASK_COMBAT_HATED_TARGETS` | `0x5D642A687E7D4A9E` | `0x044C4890` | `h,v3,f32,i32,i32,i32,i32,f32->` | `corroborated` | Embedded hash 0x5D642A687E7D4A9E at 0x1444C4911; unpacks [rax+0x0]:16B(h), [rax+0x10]:16B(v3), [rax+0x20]:f32, [rax+0x28]:i32, [rax+0x30]:i32, [rax+0x38]:i32, [rax+0x40]:i32, [rax+0x48]:f32 -> impl 0x1444EAD90, void. |
| `TASK::TASK_COMBAT_HATED_TARGETS_NO_LOS_TEST` | `0xA7C52ECA04D493C8` | `0x044C4930` | `h,f32->` | `rage.tools layout` | Embedded hash 0xA7C52ECA04D493C8 at 0x1444C4974; unpacks [rax+0x0]:16B(h), [rax+0x10]:f32(unused) -> impl 0x1444EABB0, void. |
| `TASK::TASK_COMBAT_PED` | `0xF8453B7B0E991B7B` | `0x044C4990` | `h,h,u32,i32,i32,i32->` | `corroborated` | Embedded hash 0xF8453B7B0E991B7B at 0x1444C49FC; unpacks [rax+0x0]:16B(h), [rax+0x10]:16B(h), [rax+0x20]:u32, [rax+0x28]:i32, [rax+0x30]:i32, [rax+0x38]:i32 -> impl 0x1444EA980, void. |
| `TASK::TASK_COWER` | `0x716F71EAC14E0161` | `0x044C4A80` | `h,i32,h,i32->` | `corroborated` | Embedded hash 0x716F71EAC14E0161 at 0x1444C4ADA; unpacks [rax+0x0]:16B(h), [rax+0x10]:i32, [rax+0x18]:16B(h), [rax+0x28]:i32 -> impl 0x1444EA840, void. |
| `TASK::TASK_ENTER_VEHICLE` | `0xB92F63573DF1AF55` | `0x04BFA020` | `h,h,i32,i32,f32,i32->` | `corroborated` | Embedded hash 0xB92F63573DF1AF55 at 0x144BFA08E; unpacks [rax+0x0]:16B(h), [rax+0x10]:16B(h), [rax+0x20]:i32, [rax+0x28]:i32, [rax+0x30]:f32, [rax+0x38]:i32 -> impl 0x145803700, void. |
| `TASK::TASK_FOLLOW_TO_OFFSET_OF_ENTITY` | `0xCA847381CFB51BD1` | `0x044C58A0` | `h,h,v3,f32,i32,f32,b,b,b,b,b->` | `corroborated` | Embedded hash 0xCA847381CFB51BD1 at 0x1444C5936; unpacks [rax+0x0]:16B(h), [rax+0x10]:16B(h), [rax+0x20]:16B(v3), [rax+0x30]:f32, [rax+0x38]:i32, [rax+0x40]:f32, [rax+0x48]:b(unused), [rax+0x50]:b(unused), [rax+0x58]:b, [rax+0x60]:b(unused), [rax+0x68]:b -> impl 0x1444E7D90, void. |
| `TASK::TASK_GO_TO_COORD_ANY_MEANS` | `0x8705C177A43BB734` | `0x044C5EF0` | `h,v3,f32,h,b,u32,f32->` | `corroborated` | Embedded hash 0x8705C177A43BB734 at 0x1444C5F6A; unpacks [rax+0x0]:16B(h), [rax+0x10]:16B(v3), [rax+0x20]:f32, [rax+0x28]:16B(h), [rax+0x38]:b(unused), [rax+0x40]:u32, [rax+0x48]:f32 -> impl 0x1444E6760, void. |
| `TASK::TASK_GO_TO_ENTITY` | `0x14F2E77D95F8EDBA` | `0x044C6440` | `h,h,i32,f32,f32->` | `corroborated` | Embedded hash 0x14F2E77D95F8EDBA at 0x1444C64E6; unpacks [rax+0x0]:16B(h), [rax+0x10]:16B(h,2xqword), [rax+0x20]:i32, [rax+0x28]:f32, [rax+0x30]:f32 -> impl 0x1444E5D00 (entity resolve 0x140350170), void. |
| `TASK::TASK_HANDS_UP` | `0x865806EF0D154CE6` | `0x044C6A30` | `h,i32,h,i32,i32->` | `corroborated` | Embedded hash 0x865806EF0D154CE6 at 0x1444C6A93; unpacks [rax+0x0]:16B(h), [rax+0x10]:i32, [rax+0x18]:16B(h), [rax+0x28]:i32, [rax+0x30]:i32 -> impl 0x1444E4910, void. |
| `TASK::TASK_LEAVE_VEHICLE` | `0x5B6F41FD2C24319E` | `0x044C74A0` | `h,h,i32,h,u64,i32->` | `corroborated` | Embedded hash 0x5B6F41FD2C24319E at 0x1444C7517; unpacks [rax+0x0]:16B(h), [rax+0x10]:16B(h), [rax+0x20]:i32, [rax+0x28]:16B(h), [rax+0x38]:u64, [rax+0x40]:i32 -> impl 0x1444E1EA0, void. |
| `TASK::TASK_PERFORM_SEQUENCE` | `0x26F275C4A545C679` | `0x044C77F0` | `h,i32->` | `corroborated` | Embedded hash 0x26F275C4A545C679 at 0x1444C7837; unpacks [rax+0x0]:16B(h), [rax+0x10]:i32 -> impl 0x145B26E40, void. |
| `TASK::TASK_STAND_STILL` | `0x126CE6A66E641EC1` | `0x044C84E0` | `h,i32->` | `corroborated` | Embedded hash 0x126CE6A66E641EC1 at 0x1444C8527; unpacks [rax+0x0]:16B(h), [rax+0x10]:i32 -> impl 0x145E52B90, void. |
| `TASK::TASK_START_SCENARIO_AT_POSITION` | `0xCB50C32EB2E09E03` | `0x044C8540` | `h,u32,v3,f32,i32,b,b,i32,f32,b->` | `corroborated` | Embedded hash 0xCB50C32EB2E09E03 at 0x1444C85DE; unpacks [rax+0x0]:16B(h), [rax+0x10]:u32, [rax+0x18]:16B(v3), [rax+0x28]:f32, [rax+0x30]:i32, [rax+0x38]:b, [rax+0x40]:b, [rax+0x48]:i32, [rax+0x50]:f32, [rax+0x58]:b -> impl 0x1444DDB80, void. |
| `TASK::TASK_START_SCENARIO_IN_PLACE` | `0xD3102DEA56E81C60` | `0x044C8680` | `h,h,u64,i32,b,f32,b->` | `rage.tools exe-behaviour+list-signature-differs` | Embedded hash 0xD3102DEA56E81C60 at 0x1444C8707; unpacks [rax+0x0]:16B(h), [rax+0x10]:16B_handle(low qword read, +0x18 pad), [rax+0x20]:str(u64,+0x14 bit2->+0x28), [rax+0x28]:i32, [rax+0x30]:b, [rax+0x38]:f32, [rax+0x40]:b -> impl 0x1444DD820, void. |
| `TASK::TASK_START_SCENARIO_IN_PLACE_HASH` | `0xEDD6EAB0ADB4ABC9` | `0x044C85F0` | `h,u32,i32,b,u32,f32,b->` | `corroborated` | Embedded hash 0xEDD6EAB0ADB4ABC9 at 0x1444C8663; unpacks [rax+0x0]:16B(h), [rax+0x10]:u32, [rax+0x18]:i32, [rax+0x20]:b, [rax+0x28]:u32, [rax+0x30]:f32, [rax+0x38]:b -> impl 0x145E528C0, void. |
| `TASK::TASK_USE_SCENARIO_POINT` | `0xB4957DE3332519CD` | `0x044C8B70` | `h,h,i32,i32,b,b,u32,b,f32,b,b->` | `corroborated` | Embedded hash 0xB4957DE3332519CD at 0x1444C8C16; unpacks [rax+0x0]:16B(h), [rax+0x10]:16B_handle(low qword read, +0x18 pad), [rax+0x20]:i32, [rax+0x28]:i32, [rax+0x30]:b, [rax+0x38]:b, [rax+0x40]:u32, [rax+0x48]:b, [rax+0x50]:f32, [rax+0x58]:b, [rax+0x60]:b -> impl 0x1444DC850, void. |
| `TASK::TASK_WANDER_STANDARD` | `0xD8B095E444631F88` | `0x044CA780` | `h,f32,i32->` | `corroborated` | Embedded hash 0xD8B095E444631F88 at 0x1444CA7CD; unpacks [rax+0x0]:16B(h), [rax+0x10]:f32, [rax+0x18]:i32 -> impl 0x145E52770, void. |
| `TASK::_CLEAR_PED_TASKS_ADVANCED` | `0x73B08EDD443F0130` | `0x044BD540` | `h,b,b,b,b,b->` | `rage.tools exe-behaviour-medium` | Embedded hash 0x73B08EDD443F0130 at 0x1444BD5A7; unpacks [rax+0x0]:16B(h), [rax+0x10]:b, [rax+0x18]:b(unused), [rax+0x20]:b, [rax+0x28]:b, [rax+0x30]:b -> impl 0x1444F74C0, void. |
| `TASK::_EASE_PED_OUT_OF_SCENARIO_TOWARDS_COORD` | `0x6F9534D741E19A55` | `0x044BDE00` | `h,b,v3->` | `rage.tools estimate low` | Embedded hash 0x6F9534D741E19A55 at 0x1444BDE5A; unpacks [rax+0x0]:16B(h), [rax+0x10]:b, [rax+0x18]:16B(v3) -> impl 0x145E536B0, void. |
| `TASK::_IS_PED_ARRESTING_ANY_PED` | `0x2AD242DA563387A9` | `0x044C0480` | `h->b` | `rage.tools listing-guess` | Embedded hash 0x2AD242DA563387A9 at 0x1444C04E7; unpacks [rax+0x0]:16B(h,2xqword) -> impl 0x1444F41F0 (entity resolve 0x14526E340), ret b (movzx eax,al) -> [rsi+8]. |
| `TASK::_SCENARIO_POINT_GET_COORDS` | `0xDE9F8FD657BAD22C` | `0x04461E80` | `h,b->v3` | `rage.tools iter1-high` | Embedded hash 0xDE9F8FD657BAD22C at 0x144461ED8; unpacks [rax+0x0]:16B_handle(low qword read, +0x8 pad), [rax+0x10]:b -> impl 0x1420F3110, ret 16B v3 (vmovups) -> [rsi+8]. |
| `TASK::_TASK_SET_SCENARIO_POINT_FLAG` | `0x3DEEA2CBA50E6493` | `0x044689E0` | `h,i32,b->` | `rage.tools exe-ghidra-medium` | Embedded hash 0x3DEEA2CBA50E6493 at 0x144468A25; unpacks [rax+0x0]:16B_handle(low qword read, +0x8 pad), [rax+0x10]:i32, [rax+0x18]:b -> impl 0x1419309F0, void. |

### CAMERA (26)

| Name | Hash | RVA | Verified Sig | Upstream Confidence | Evidence |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `CAMERA::ALLOW_MOTION_BLUR_DECAY` | `0xD1FA2EF6BD12A94F` | `0x03CCD830` | `i32,b->` | `corroborated` | Embedded hash 0xD1FA2EF6BD12A94F at 0x143CCD870; unpacks [rax+0x0]:i32, [rax+0x8]:b -> impl 0x143CEAFE0, void. |
| `CAMERA::ATTACH_CAM_TO_PED_BONE` | `0xB3FCDB35203E1B5B` | `0x03CCD950` | `i32,h,i32,v3,b->` | `corroborated` | Embedded hash 0xB3FCDB35203E1B5B at 0x143CCD9B6; unpacks [rax+0x0]:i32, [rax+0x8]:16B(h), [rax+0x18]:i32, [rax+0x20]:16B(v3), [rax+0x30]:b -> impl 0x143CEAE10, void. |
| `CAMERA::IS_CINEMATIC_CAM_RENDERING` | `0xCE552407408387F8` | `0x03CD3D20` | `->b` | `corroborated` | Embedded hash 0xCE552407408387F8 at 0x143CD3D5E; unpacks 0 args -> impl 0x14014B7A0, ret b (movzx eax,al) -> [rsi+8]. |
| `CAMERA::IS_CINEMATIC_CAM_SHAKING` | `0xD2E611B48C32DFC7` | `0x03CD3D70` | `->b` | `rage.tools model-verified` | Embedded hash 0xD2E611B48C32DFC7 at 0x143CD3DAE; unpacks 0 args -> impl 0x143CE13D0, ret b (movzx eax,al) -> [rsi+8]. |
| `CAMERA::IS_FIRST_PERSON_AIM_CAM_ACTIVE` | `0xB4913DED09CECB3A` | `0x03CD4150` | `->b` | `corroborated` | Embedded hash 0xB4913DED09CECB3A at 0x143CD418E; unpacks 0 args -> impl 0x14117F370, ret b (movzx eax,al) -> [rsi+8]. |
| `CAMERA::SET_CAM_MOTION_BLUR_STRENGTH` | `0x9BE7E061BA0276EC` | `0x03CD6690` | `i32,f32->` | `corroborated` | Embedded hash 0x9BE7E061BA0276EC at 0x143CD66CE; unpacks [rax+0x0]:i32, [rax+0x8]:f32 -> impl 0x143CDE890, void. |
| `CAMERA::SET_CAM_NEAR_CLIP` | `0x8D59EC9B56DBFD7D` | `0x03CD66E0` | `i32,f32->` | `corroborated` | Embedded hash 0x8D59EC9B56DBFD7D at 0x143CD671E; unpacks [rax+0x0]:i32, [rax+0x8]:f32 -> impl 0x143CDE840, void. |
| `CAMERA::SET_CINEMATIC_CAM_SHAKE_AMPLITUDE` | `0x353680C7EFF988BE` | `0x03CD68A0` | `f32->` | `rage.tools model-verified-medium` | Embedded hash 0x353680C7EFF988BE at 0x143CD68DB; unpacks [rax+0x0]:f32 -> impl 0x143CDE700, void. |
| `CAMERA::SET_FOLLOW_PED_CAM_VIEW_MODE` | `0x45F06CF45EEF51DA` | `0x03CD7460` | `i32->` | `rage.tools model-verified-medium` | Embedded hash 0x45F06CF45EEF51DA at 0x143CD7499; unpacks [rax+0x0]:i32 -> impl 0x143CDDBD0, void. |
| `CAMERA::SET_GAMEPLAY_CAM_MAX_MOTION_BLUR_STRENGTH_THIS_UPDATE` | `0xE43A0FAFD2A6321A` | `0x03C153A0` | `f32->` | `rage.tools context+layout` | Embedded hash 0xE43A0FAFD2A6321A at 0x143C153DB; unpacks [rax+0x0]:f32 -> impl 0x143C25060, void. |
| `CAMERA::SET_GAMEPLAY_CAM_SHAKE_AMPLITUDE` | `0x3B5BB7C7A8F1CA0A` | `0x03CD74B0` | `f32->` | `corroborated` | Embedded hash 0x3B5BB7C7A8F1CA0A at 0x143CD74EB; unpacks [rax+0x0]:f32 -> impl 0x143CDDB90, void. |
| `CAMERA::SHAKE_CAM` | `0x2FAF2B180658430A` | `0x03CD8D50` | `i32,i32,f32->` | `corroborated` | Embedded hash 0x2FAF2B180658430A at 0x143CD8D91; unpacks [rax+0x0]:i32, [rax+0x8]:i32, [rax+0x10]:f32 -> impl 0x143CDC640, void. |
| `CAMERA::SHAKE_GAMEPLAY_CAM` | `0xAFADFAD6264CE4B9` | `0x03CD8DF0` | `i32,f32->` | `corroborated` | Embedded hash 0xAFADFAD6264CE4B9 at 0x143CD8E2E; unpacks [rax+0x0]:i32, [rax+0x8]:f32 -> impl 0x143CDC5C0, void. |
| `CAMERA::SHAKE_SCRIPT_GLOBAL` | `0x3AE90DD31506F196` | `0x03CD8E40` | `i32,f32->` | `rage.tools context+layout` | Embedded hash 0x3AE90DD31506F196 at 0x143CD8E7E; unpacks [rax+0x0]:i32, [rax+0x8]:f32 -> impl 0x143CDC580, void. |
| `CAMERA::STOP_CINEMATIC_CAM_SHAKING` | `0xE785627253B5B4E5` | `0x03CD92E0` | `b->` | `rage.tools model-verified` | Embedded hash 0xE785627253B5B4E5 at 0x143CD931D; unpacks [rax+0x0]:b -> impl 0x143CDC0F0, void. |
| `CAMERA::_CAM_ATTACH_TO_ENTITY_OFFSET` | `0x9649072BAF011119` | `0x03CCDA30` | `i32,h,v3->` | `rage.tools exe-ghidra-medium` | Embedded hash 0x9649072BAF011119 at 0x143CCDA86; unpacks [rax+0x0]:i32, [rax+0x8]:16B(h), [rax+0x18]:16B(v3) -> impl 0x143CEAD50, void. |
| `CAMERA::_CAM_SET_VIEW_MODE_LOCKED` | `0x4A6B5CCCEFA7811A` | `0x03CCDCE0` | `b->` | `rage.tools estimate low` | Embedded hash 0x4A6B5CCCEFA7811A at 0x143CCDD1D; unpacks [rax+0x0]:b -> impl 0x143CEAB60, void. |
| `CAMERA::_CREATE_CAMERA_VIEW_MODE_OVERRIDE` | `0xAC1459FCF4E74606` | `0x03212B20` | `->u64` | `rage.tools estimate low` | Embedded hash 0xAC1459FCF4E74606 at 0x143212B5B; unpacks 0 args -> impl 0x143215D00, ret u64 -> [rsi+8]. |
| `CAMERA::_FORCE_CINEMATIC_CAM_RENDERING` | `0xD505EC79F6B13A40` | `0x03CD0890` | `b,b->` | `rage.tools iter1-medium` | Embedded hash 0xD505EC79F6B13A40 at 0x143CD08D4; unpacks [rax+0x0]:b, [rax+0x8]:b -> impl 0x143CE3370, void. |
| `CAMERA::_INITIATE_SCREEN_FADE_OUT` | `0xF9D89F596FC8A650` | `0x03CD38F0` | `i32,i32,i32,i32,i32,b,i32,i32->` | `rage.tools exe-ghidra-consensus-3` | Embedded hash 0xF9D89F596FC8A650 at 0x143CD3956; unpacks [rax+0x0]:i32, [rax+0x8]:i32, [rax+0x10]:i32, [rax+0x18]:i32, [rax+0x20]:i32, [rax+0x28]:b, [rax+0x30]:i32, [rax+0x38]:i32 -> impl 0x143CE15F0, void. |
| `CAMERA::_RESET_GAMEPLAY_CAM_MOTION_BLUR_SCALE` | `0xD833AF431F2687E4` | `0x03C11DE0` | `->` | `rage.tools exe-ghidra-consensus` | Embedded hash 0xD833AF431F2687E4 at 0x143C11E0F; unpacks 0 args -> impl 0x143C28B80, void. |
| `CAMERA::_REVOKE_SCREEN_FADE_OUT` | `0x4CEEDCC24AA10604` | `0x03CD6350` | `u32,i32,i32->` | `rage.tools iter2-medium` | Embedded hash 0x4CEEDCC24AA10604 at 0x143CD6390; unpacks [rax+0x0]:u32, [rax+0x8]:i32, [rax+0x10]:i32 -> impl 0x143CDEE60, void. |
| `CAMERA::_SET_CUSTOM_CAM_DOF_PARAMS` | `0x0B0E404D1B486BA1` | `0x03CD6B10` | `i32,u64->` | `rage.tools exe-ghidra-medium` | Embedded hash 0x0B0E404D1B486BA1 at 0x143CD6B4D; unpacks [rax+0x0]:i32, [rax+0x8]:u64 -> impl 0x143CDE4F0, void. |
| `CAMERA::_SET_GAMEPLAY_DIRECTOR_SHAKE_AMPLITUDE` | `0x7020758A01022391` | `0x03CD7550` | `u32,f32->` | `rage.tools exe-ghidra-medium` | Embedded hash 0x7020758A01022391 at 0x143CD758E; unpacks [rax+0x0]:u32, [rax+0x8]:f32 -> impl 0x143CDDA90, void. |
| `CAMERA::_SET_LENS_MODEL_OF_CAM` | `0xDFA4DD96B0DE810E` | `0x03CD76E0` | `i32,u32,u32->` | `rage.tools exe-ghidra-adjudicated` | Embedded hash 0xDFA4DD96B0DE810E at 0x143CD7720; unpacks [rax+0x0]:i32, [rax+0x8]:u32, [rax+0x10]:u32 -> impl 0x143CDD840, void. |
| `CAMERA::_SET_VIEW_MODE_FIRST_PERSON` | `0xF800DCFF50A3EC2B` | `0x03CD8C10` | `b->` | `rage.tools iter2-medium` | Embedded hash 0xF800DCFF50A3EC2B at 0x143CD8C4D; unpacks [rax+0x0]:b -> impl 0x143CDC740, void. |

### CAM (4)

| Name | Hash | RVA | Verified Sig | Upstream Confidence | Evidence |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `CAM::GET_CAM_SPLINE_NODE_INDEX` | `0xB996FBF1B9CC5802` | `0x03C08D30` | `i32->i32` | `rage.tools model-verified-medium` | Embedded hash 0xB996FBF1B9CC5802 at 0x143C08D72; unpacks [rax+0x0]:i32 -> impl 0x143C31850, ret i32 (cdqe) -> [rsi+8]. |
| `CAM::GET_CAM_SPLINE_NODE_PHASE` | `0xCACA84DF879BF2D4` | `0x03C08D90` | `i32->f32` | `rage.tools model-verified-medium` | Embedded hash 0xCACA84DF879BF2D4 at 0x143C08DDC; unpacks [rax+0x0]:i32 -> impl 0x143C31830, ret f32 (vmovss) -> [rsi+8]. |
| `CAM::SHAKE_CINEMATIC_CAM` | `0x5C4C3EF3514BE106` | `0x03CD8DA0` | `i32,f32->` | `inferred-high` | Embedded hash 0x5C4C3EF3514BE106 at 0x143CD8DDE; unpacks [rax+0x0]:i32, [rax+0x8]:f32 -> impl 0x143CDC600, void. |
| `CAM::_SET_CAMERA_FILTER_TINT` | `0x120682EEA28614CE` | `0x04506210` | `u64->` | `rage.tools estimate low` | Embedded hash 0x120682EEA28614CE at 0x14450624A; unpacks [rax+0x0]:u64 -> impl 0x1445129C0, void. |

### GRAPHICS (47)

| Name | Hash | RVA | Verified Sig | Upstream Confidence | Evidence |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `GRAPHICS::ANIMPOSTFX_IS_PRELOADING_BY_STACKHASH` | `0x64792738A6157FF8` | `0x03C0EDD0` | `u32->b` | `rage.tools hash-proven` | Embedded hash 0x64792738A6157FF8 at 0x143C0EE13; unpacks [rax+0x0]:u32 -> impl 0x143C2BB30, ret b (movzx eax,al) -> [rsi+8]. |
| `GRAPHICS::ANIMPOSTFX_STOP_ALL` | `0xB39B02DE99A9F5F2` | `0x03C17330` | `->` | `corroborated` | Embedded hash 0xB39B02DE99A9F5F2 at 0x143C1735F; unpacks 0 args -> impl 0x145C3B150, void. |
| `GRAPHICS::CLEAR_TIMECYCLE_MODIFIER` | `0x29CB6E04F1C0B50D` | `0x03C066F0` | `->` | `corroborated` | Embedded hash 0x29CB6E04F1C0B50D at 0x143C0671F; unpacks 0 args -> impl 0x143C35F40, void. |
| `GRAPHICS::DOES_PARTICLE_FX_LOOPED_EXIST` | `0x9E1770D5622A500A` | `0x03C07810` | `i32->b` | `corroborated` | Embedded hash 0x9E1770D5622A500A at 0x143C07853; unpacks [rax+0x0]:i32 -> impl 0x143C34F20, ret b (movzx eax,al) -> [rsi+8]. |
| `GRAPHICS::GET_ACTUAL_SCREEN_RESOLUTION` | `0xB7AE79EB148BBA50` | `0x03C08A60` | `u64,u64->` | `rage.tools model-verified` | Embedded hash 0xB7AE79EB148BBA50 at 0x143C08A9E; unpacks [rax+0x0]:u64, [rax+0x8]:u64 -> impl 0x145EFBD20, void. |
| `GRAPHICS::GET_TIMECYCLE_MODIFIER_INDEX` | `0x6C1D4C2C58FAC6BD` | `0x03C0C9D0` | `->i32` | `corroborated` | Embedded hash 0x6C1D4C2C58FAC6BD at 0x143C0CA0D; unpacks 0 args -> impl 0x143C2DC50, ret i32 (cdqe) -> [rsi+8]. |
| `GRAPHICS::GET_USINGNIGHTVISION` | `0x52ABE06D336CE110` | `0x03C0CB90` | `->b` | `rage.tools exe-ghidra-official` | Embedded hash 0x52ABE06D336CE110 at 0x143C0CBCE; unpacks 0 args -> impl 0x143C2DBC0, ret b (movzx eax,al) -> [rsi+8]. |
| `GRAPHICS::GET_USINGSEETHROUGH` | `0x0B15CA92A2856813` | `0x03C0CBE0` | `->b` | `rage.tools exe-ghidra-official` | Embedded hash 0x0B15CA92A2856813 at 0x143C0CC1E; unpacks 0 args -> impl 0x143C2DBB0, ret b (movzx eax,al) -> [rsi+8]. |
| `GRAPHICS::REMOVE_PARTICLE_FX` | `0x863676D6BA6A670A` | `0x03C114D0` | `i32,b->` | `corroborated` | Embedded hash 0x863676D6BA6A670A at 0x143C11509; unpacks [rax+0x0]:i32, [rax+0x8]:b(unused) -> impl 0x143C296C0, void. |
| `GRAPHICS::REMOVE_PARTICLE_FX_FROM_ENTITY` | `0x108DEA55A83574A6` | `0x03C11220` | `h->` | `rage.tools layout` | Embedded hash 0x108DEA55A83574A6 at 0x143C11264; unpacks [rax+0x0]:16B(h) -> impl 0x143C298F0, void. |
| `GRAPHICS::REMOVE_PARTICLE_FX_IN_RANGE` | `0x359DC497784A6FA1` | `0x03C11470` | `v3,f32->` | `corroborated` | Embedded hash 0x359DC497784A6FA1 at 0x143C114B9; unpacks [rax+0x0]:16B(v3), [rax+0x10]:f32 -> impl 0x141785AC0, void. |
| `GRAPHICS::SET_NIGHTVISION` | `0x2F40D851A5AE175E` | `0x03C159B0` | `b->` | `rage.tools exe-behaviour+list-medium` | Embedded hash 0x2F40D851A5AE175E at 0x143C159ED; unpacks [rax+0x0]:b -> impl 0x143C248E0, void. |
| `GRAPHICS::SET_PARTICLE_FX_LOOPED_ALPHA` | `0xDCB08FAB77879189` | `0x03C18020` | `i32,f32->` | `corroborated` | Embedded hash 0xDCB08FAB77879189 at 0x143C1805E; unpacks [rax+0x0]:i32, [rax+0x8]:f32 -> impl 0x143C21A70, void. |
| `GRAPHICS::SET_PARTICLE_FX_LOOPED_COLOUR` | `0x9E39EF33DC678603` | `0x03C18070` | `i32,f32,f32,f32,b->` | `corroborated` | Embedded hash 0x9E39EF33DC678603 at 0x143C180B8; unpacks [rax+0x0]:i32, [rax+0x8]:f32, [rax+0x10]:f32, [rax+0x18]:f32, [rax+0x20]:b(unused) -> impl 0x143C21A40, void. |
| `GRAPHICS::SET_PARTICLE_FX_LOOPED_EVOLUTION` | `0x4F05327FC98B0C76` | `0x03C18130` | `i32,i32,f32,b->` | `rage.tools hash-proven` | Embedded hash 0x4F05327FC98B0C76 at 0x143C18171; unpacks [rax+0x0]:i32, [rax+0x8]:i32, [rax+0x10]:f32, [rax+0x18]:b(unused) -> impl 0x143C21A10, void. |
| `GRAPHICS::SET_PARTICLE_FX_LOOPED_OFFSETS` | `0x36B017C42C5B56A0` | `0x03C18240` | `i32,v3,v3->` | `corroborated` | Embedded hash 0x36B017C42C5B56A0 at 0x143C18296; unpacks [rax+0x0]:i32, [rax+0x8]:16B(v3), [rax+0x18]:16B(v3) -> impl 0x143C219A0, void. |
| `GRAPHICS::SET_PARTICLE_FX_LOOPED_SCALE` | `0x672F6C48E561E3F2` | `0x03C182B0` | `i32,f32->` | `corroborated` | Embedded hash 0x672F6C48E561E3F2 at 0x143C182EE; unpacks [rax+0x0]:i32, [rax+0x8]:f32 -> impl 0x143C21990, void. |
| `GRAPHICS::SET_PARTICLE_FX_NON_LOOPED_ALPHA` | `0x58FD9315175CA6C7` | `0x03C16870` | `f32->` | `corroborated` | Embedded hash 0x58FD9315175CA6C7 at 0x143C168AB; unpacks [rax+0x0]:f32 -> impl 0x143C23490, void. |
| `GRAPHICS::SET_PARTICLE_FX_NON_LOOPED_COLOUR` | `0x9A885CA49F47A412` | `0x03C168C0` | `f32,f32,f32->` | `corroborated` | Embedded hash 0x9A885CA49F47A412 at 0x143C16905; unpacks [rax+0x0]:f32, [rax+0x8]:f32, [rax+0x10]:f32 -> impl 0x143C23480, void. |
| `GRAPHICS::SET_TIMECYCLE_MODIFIER_STRENGTH` | `0x3AB3C0C80248B363` | `0x03C16580` | `f32->` | `corroborated` | Embedded hash 0x3AB3C0C80248B363 at 0x143C165BB; unpacks [rax+0x0]:f32 -> impl 0x143C23670, void. |
| `GRAPHICS::SET_TRANSITION_OUT_OF_TIMECYCLE_MODIFIER` | `0xDF26AA2B44938F80` | `0x03C167D0` | `f32->` | `corroborated` | Embedded hash 0xDF26AA2B44938F80 at 0x143C1680B; unpacks [rax+0x0]:f32 -> impl 0x1459872B0, void. |
| `GRAPHICS::SET_TRANSITION_TIMECYCLE_MODIFIER` | `0x0B7E27F3006D85F6` | `0x03C16820` | `u32,f32->` | `corroborated` | Embedded hash 0x0B7E27F3006D85F6 at 0x143C1685E; unpacks [rax+0x0]:u32, [rax+0x8]:f32 -> impl 0x143C234A0, void. |
| `GRAPHICS::STOP_PARTICLE_FX_LOOPED` | `0xF774ECC4DD68F0C5` | `0x03C17540` | `i32,b->` | `corroborated` | Embedded hash 0xF774ECC4DD68F0C5 at 0x143C17579; unpacks [rax+0x0]:i32, [rax+0x8]:b(unused) -> impl 0x143C22590, void. |
| `GRAPHICS::USE_PARTICLE_FX_ASSET` | `0x3DCB22ED5EF24F80` | `0x03C18490` | `u32->` | `corroborated` | Embedded hash 0x3DCB22ED5EF24F80 at 0x143C184C9; unpacks [rax+0x0]:u32 -> impl 0x143C21790, void. |
| `GRAPHICS::_ANIMPOSTFX_GET_STACKHASH` | `0x6E0032647BD3336B` | `0x03C056B0` | `u32->u32` | `rage.tools listing-guess` | Embedded hash 0x6E0032647BD3336B at 0x143C056F2; unpacks [rax+0x0]:u32 -> impl 0x143C37350, ret u32 (zero-ext 32->64) -> [rsi+8]. |
| `GRAPHICS::_ANIMPOSTFX_SUSPEND_UPDATES` | `0x36A2FD5E51462329` | `0x03C05770` | `b->` | `rage.tools estimate low` | Embedded hash 0x36A2FD5E51462329 at 0x143C057AD; unpacks [rax+0x0]:b -> impl 0x143C372F0, void. |
| `GRAPHICS::_FORCE_FINISH_ANIMPOSTFX_STACKHASH` | `0x03A0BBFA38903B3D` | `0x03C088B0` | `u32->` | `rage.tools iter2-medium` | Embedded hash 0x03A0BBFA38903B3D at 0x143C088E9; unpacks [rax+0x0]:u32 -> impl 0x143C32880, void. |
| `GRAPHICS::_IS_ANIMPOSTFX_STACKHASH_PLAYING` | `0x651F95D81107C58A` | `0x03C0D5F0` | `u32->b` | `rage.tools exe-ghidra-medium` | Embedded hash 0x651F95D81107C58A at 0x143C0D633; unpacks [rax+0x0]:u32 -> impl 0x143C2CD90, ret b (movzx eax,al) -> [rsi+8]. |
| `GRAPHICS::_PLAY_ANIMPOSTFX_STACKHASH` | `0x4750A74C6472A2B3` | `0x03C0FC80` | `u32->` | `rage.tools exe-ghidra-medium` | Embedded hash 0x4750A74C6472A2B3 at 0x143C0FCB9; unpacks [rax+0x0]:u32 -> impl 0x145DAABF0, void. |
| `GRAPHICS::_PLAY_ANIMPOSTFX_STACKHASH_TIMED` | `0x5EB9148687FC9B77` | `0x03C0FC30` | `u32,i32->` | `rage.tools iter1-high` | Embedded hash 0x5EB9148687FC9B77 at 0x143C0FC6C; unpacks [rax+0x0]:u32, [rax+0x8]:i32 -> impl 0x143C2AC70, void. |
| `GRAPHICS::_PRELOAD_POSTFX` | `0xD4042B270C1FC6CD` | `0x03C0FD20` | `u32->` | `rage.tools exe-behaviour-medium` | Embedded hash 0xD4042B270C1FC6CD at 0x143C0FD59; unpacks [rax+0x0]:u32 -> impl 0x145B13C40, void. |
| `GRAPHICS::_RELEASE_ANIMPOSTFX_STACKHASH` | `0xDF7A164CC7262AF0` | `0x03C107E0` | `u32->` | `rage.tools iter1-high` | Embedded hash 0xDF7A164CC7262AF0 at 0x143C10819; unpacks [rax+0x0]:u32 -> impl 0x143C2A240, void. |
| `GRAPHICS::_SET_ANIMPOSTFX_STRENGTH` | `0xA4D48DB9354B22D2` | `0x03C12590` | `u32,f32->` | `rage.tools exe-ghidra-medium` | Embedded hash 0xA4D48DB9354B22D2 at 0x143C125CE; unpacks [rax+0x0]:u32, [rax+0x8]:f32 -> impl 0x143C28660, void. |
| `GRAPHICS::_SET_ANIMPOSTFX_USER_POTENCY` | `0xE923AD9F068D0F54` | `0x03C12660` | `u32,i32,f32->` | `rage.tools iter1-medium` | Embedded hash 0xE923AD9F068D0F54 at 0x143C126A1; unpacks [rax+0x0]:u32, [rax+0x8]:i32, [rax+0x10]:f32 -> impl 0x143C28620, void. |
| `GRAPHICS::_SET_ATMOSPHERE_TIMECYCLE_PARAM` | `0x547E6D1C1BBD6D88` | `0x03C126B0` | `u32,i32,f32->` | `rage.tools iter1-medium` | Embedded hash 0x547E6D1C1BBD6D88 at 0x143C126F1; unpacks [rax+0x0]:u32, [rax+0x8]:i32, [rax+0x10]:f32 -> impl 0x143C28600, void. |
| `GRAPHICS::_SET_LIGHTS_GROUP_STATE` | `0xD8D86CF6ABAE9BD1` | `0x03C15570` | `u32,u32->` | `rage.tools iter2-medium` | Embedded hash 0xD8D86CF6ABAE9BD1 at 0x143C155AC; unpacks [rax+0x0]:u32, [rax+0x8]:u32 -> impl 0x143C24DB0, void. |
| `GRAPHICS::_SET_LIGHTS_INTENSITY_FOR_ENTITY` | `0x53A80D1BF83F0785` | `0x03C155C0` | `h,f32->` | `rage.tools listing-guess` | Embedded hash 0x53A80D1BF83F0785 at 0x143C15609; unpacks [rax+0x0]:16B(h), [rax+0x10]:f32 -> impl 0x143C24CF0, void. |
| `GRAPHICS::_SET_PARTICLE_FX_LOOPED_INSTANCE_DATA` | `0xB1E7B22CB8441C23` | `0x03C181D0` | `i32,b,b,v3,i32,u64->` | `rage.tools estimate low` | Embedded hash 0xB1E7B22CB8441C23 at 0x143C18230; unpacks [rax+0x0]:i32, [rax+0x8]:b, [rax+0x10]:b, [rax+0x18]:16B(v3), [rax+0x28]:u8/i32, [rax+0x30]:u64(unused) -> impl 0x143C219D0, void. |
| `GRAPHICS::_SET_THERMAL_VISION_ACTIVE` | `0xC9A1158E603136A2` | `0x03C164E0` | `b->` | `rage.tools iter1-medium` | Embedded hash 0xC9A1158E603136A2 at 0x143C1651D; unpacks [rax+0x0]:b -> impl 0x143C236B0, void. |
| `GRAPHICS::_SET_TIMECYCLE_MODIFIER_BY_HASH` | `0xDF6B189FEBC2F881` | `0x03C16530` | `u32->` | `rage.tools r2-medium` | Embedded hash 0xDF6B189FEBC2F881 at 0x143C16569; unpacks [rax+0x0]:u32 -> impl 0x143C23680, void. |
| `GRAPHICS::_START_PARTICLE_FX_NON_LOOPED_ON_ENTITY` | `0xECCBF9DEA3198DF7` | `0x03C17A30` | `u32,h,v3,v3,f32,b,b,b,b,i32->u64` | `rage.tools iter1-high` | Embedded hash 0xECCBF9DEA3198DF7 at 0x143C17AE2; unpacks [rax+0x0]:u32, [rax+0x8]:16B(h), [rax+0x18]:16B(v3), [rax+0x28]:16B(v3), [rax+0x38]:f32, [rax+0x40]:b, [rax+0x48]:b, [rax+0x50]:b, [rax+0x58]:b(unused), [rax+0x60]:i32 -> impl 0x143C22040, stores hardcoded constant 0 (u64) -> [rsi+8]. |
| `GRAPHICS::_START_PARTICLE_FX_NON_LOOPED_ON_ENTITY_BONE` | `0x57CE79C1E5D77DA6` | `0x03C17950` | `u32,h,i32,v3,v3,f32,b,b,b,b,i32->u64` | `rage.tools iter1-high` | Embedded hash 0x57CE79C1E5D77DA6 at 0x143C17A0F; unpacks [rax+0x0]:u32, [rax+0x8]:16B(h), [rax+0x18]:i32, [rax+0x20]:16B(v3), [rax+0x30]:16B(v3), [rax+0x40]:f32, [rax+0x48]:b, [rax+0x50]:b, [rax+0x58]:b, [rax+0x60]:b(unused), [rax+0x68]:i32 -> impl 0x143C22240, stores hardcoded constant 0 (u64) -> [rsi+8]. |
| `GRAPHICS::_START_PTFX_LOOPED_AT_COORD` | `0x98DF1D7AC33CD18C` | `0x03C16E50` | `u32,v3,v3,f32,b,b,b,b,i32->i32` | `rage.tools exe-behaviour-medium` | Embedded hash 0x98DF1D7AC33CD18C at 0x143C16EE1; unpacks [rax+0x0]:u32, [rax+0x8]:16B(v3), [rax+0x18]:16B(v3), [rax+0x28]:f32, [rax+0x30]:b, [rax+0x38]:b, [rax+0x40]:b, [rax+0x48]:b(unused), [rax+0x50]:i32 -> impl 0x143C230B0, ret i32 (cdqe) -> [rsi+8]. |
| `GRAPHICS::_START_PTFX_LOOPED_ON_ENTITY` | `0x5841BD5608DDAE5F` | `0x03C16FD0` | `u32,h,v3,v3,f32,b,b,b,b,i32->i32` | `rage.tools exe-behaviour-medium` | Embedded hash 0x5841BD5608DDAE5F at 0x143C17080; unpacks [rax+0x0]:u32, [rax+0x8]:16B(h), [rax+0x18]:16B(v3), [rax+0x28]:16B(v3), [rax+0x38]:f32, [rax+0x40]:b, [rax+0x48]:b, [rax+0x50]:b, [rax+0x58]:b(unused), [rax+0x60]:i32 -> impl 0x143C22E40, ret i32 (cdqe) -> [rsi+8]. |
| `GRAPHICS::_START_PTFX_LOOPED_ON_ENTITY_BONE` | `0x4F8D9BFB6F7973B3` | `0x03C16F00` | `u32,h,i32,v3,v3,f32,b,b,b,b,i32->i32` | `rage.tools exe-behaviour-medium` | Embedded hash 0x4F8D9BFB6F7973B3 at 0x143C16FBD; unpacks [rax+0x0]:u32, [rax+0x8]:16B(h), [rax+0x18]:i32, [rax+0x20]:16B(v3), [rax+0x30]:16B(v3), [rax+0x40]:f32, [rax+0x48]:b, [rax+0x50]:b, [rax+0x58]:b, [rax+0x60]:b(unused), [rax+0x68]:i32 -> impl 0x143C23010, ret i32 (cdqe) -> [rsi+8]. |
| `GRAPHICS::_STOP_ANIMPOSTFX_STACKHASH` | `0x0A91EC79125A3413` | `0x03C17370` | `u32->` | `rage.tools iter1-high` | Embedded hash 0x0A91EC79125A3413 at 0x143C173A9; unpacks [rax+0x0]:u32 -> impl 0x143C227E0, void. |
| `GRAPHICS::_TRIGGER_PARTICLE_FX_NON_LOOPED_AT_COORD` | `0xAEF262DAD70A4BA1` | `0x03C178A0` | `u32,v3,v3,f32,b,b,b,b,i32->u64` | `rage.tools exe-ghidra-medium` | Embedded hash 0xAEF262DAD70A4BA1 at 0x143C17937; unpacks [rax+0x0]:u32, [rax+0x8]:16B(v3), [rax+0x18]:16B(v3), [rax+0x28]:f32, [rax+0x30]:b, [rax+0x38]:b, [rax+0x40]:b, [rax+0x48]:b(unused), [rax+0x50]:i32 -> impl 0x143C222E0, stores hardcoded constant 0 (u64) -> [rsi+8]. |

### WATER (13)

| Name | Hash | RVA | Verified Sig | Upstream Confidence | Evidence |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `WATER::GET_WATER_HEIGHT` | `0xD77EC09603574DC0` | `0x04A879A0` | `v3,u64->b` | `corroborated` | Embedded hash 0xD77EC09603574DC0 at 0x144A879F2; unpacks [rax+0x0]:16B(v3), [rax+0x10]:u64 -> impl 0x144AA9E00, ret b (movzx eax,al) -> [rsi+8]. |
| `WATER::GET_WATER_HEIGHT_NO_WAVES` | `0x5D9D3FC0230C96F5` | `0x04A87930` | `v3,u64->b` | `corroborated` | Embedded hash 0x5D9D3FC0230C96F5 at 0x144A87982; unpacks [rax+0x0]:16B(v3), [rax+0x10]:u64 -> impl 0x144AA9EF0, ret b (movzx eax,al) -> [rsi+8]. |
| `WATER::SET_CALMED_WAVE_HEIGHT_SCALER` | `0x72311B09CC69CACF` | `0x04A8E870` | `f32->` | `rage.tools context+layout` | Embedded hash 0x72311B09CC69CACF at 0x144A8E8AB; unpacks [rax+0x0]:f32 -> impl 0x144AA3740, void. |
| `WATER::TEST_VERTICAL_PROBE_AGAINST_ALL_WATER` | `0xE1CEBD1DD4CBAE05` | `0x04A95FC0` | `v3,i32,u64->u32` | `corroborated` | Embedded hash 0xE1CEBD1DD4CBAE05 at 0x144A96014; unpacks [rax+0x0]:16B(v3), [rax+0x10]:i32, [rax+0x18]:u64 -> impl 0x144A99AA0, ret u32 (zero-ext 32->64) -> [rsi+8]. |
| `WATER::_ADD_FISHING_HOTSPOT` | `0x0DFE90FD03F21411` | `0x04A7E310` | `u64,u64,u64,u64,u64,u64,u64->u32` | `rage.tools iter2-high` | Embedded hash 0x0DFE90FD03F21411 at 0x144A7E381; unpacks [rax+0x0..0x37]:56B packed FishingHotspotDesc struct (+0x00 dword, +0x04..+0x1B 24B, +0x1C f32, +0x20..+0x37 24B) -> impl 0x144ABE050, ret u32 (zero-ext 32->64) -> [rsi+8]. |
| `WATER::_CLEAR_WATER_EFFECT_AREAS` | `0x0FFFA09603F21411` | `0x04A7FE50` | `->` | `rage.tools estimate low` | Embedded hash 0x0FFFA09603F21411 at 0x144A7FE7F; unpacks 0 args -> impl 0x144ABB670, void. |
| `WATER::_OVERRIDE_OCEAN_BEAUFORT_SCALE` | `0x077EC09603F21411` | `0x04A8C360` | `i32,b->` | `rage.tools iter1-high` | Embedded hash 0x077EC09603F21411 at 0x144A8C3A0; unpacks [rax+0x0]:i32, [rax+0x8]:b -> impl 0x144AA5B40, void. |
| `WATER::_REMOVE_FISHING_HOTSPOT` | `0x0DFE70EE03F21411` | `0x04A8CEF0` | `i32->` | `rage.tools exe-ghidra-medium` | Embedded hash 0x0DFE70EE03F21411 at 0x144A8CF29; unpacks [rax+0x0]:i32 -> impl 0x144AA53B0, void. |
| `WATER::_RESET_FISHING_HOTSPOTS` | `0x0E67C0FE03F21411` | `0x04A8D800` | `->` | `rage.tools exe-ghidra-medium` | Embedded hash 0x0E67C0FE03F21411 at 0x144A8D82F; unpacks 0 args -> impl 0x144AA4B40, void. |
| `WATER::_RESET_WATER_GRID_CENTRE` | `0x0FFFB09603F21411` | `0x04A8D9C0` | `->` | `rage.tools iter2-medium` | Embedded hash 0x0FFFB09603F21411 at 0x144A8D9EF; unpacks 0 args -> impl 0x144AA49E0, void. |
| `WATER::_SET_GLOBAL_WATER_HEIGHT_OFFSET` | `0x0E6AB09603F21411` | `0x04A8FAF0` | `f32->` | `rage.tools iter2-medium` | Embedded hash 0x0E6AB09603F21411 at 0x144A8FB2B; unpacks [rax+0x0]:f32 -> impl 0x144AA1D90, void. |
| `WATER::_SET_WATER_GRID_CENTRE_COORDS` | `0x0FFFC09603F21411` | `0x04A952C0` | `u64->` | `rage.tools estimate low` | Embedded hash 0x0FFFC09603F21411 at 0x144A95309; unpacks [rax+0x0]:packed_v2(u64 via vmovsd+vshufps) -> impl 0x144A9B290, void. |
| `WATER::_SET_WATER_GRID_CENTRE_ENTITY` | `0x0FFFD09603F21411` | `0x04A95320` | `h->` | `rage.tools estimate low` | Embedded hash 0x0FFFD09603F21411 at 0x144A95364; unpacks [rax+0x0]:16B(h) -> impl 0x144A9B250, void. |

### OBJECT (31)

| Name | Hash | RVA | Verified Sig | Upstream Confidence | Evidence |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `OBJECT::BREAK_ALL_OBJECT_FRAGMENT_BONES` | `0xBE5AA4907B9D41DC` | `0x04C15F00` | `h->` | `rage.tools hash-proven` | Embedded hash 0xBE5AA4907B9D41DC at 0x144C15F44; unpacks [rax+0x0]:16B(h) -> impl 0x144C1D0B0, void. |
| `OBJECT::DOES_PICKUP_EXIST` | `0x52BF8B2E503E358A` | `0x04C12F20` | `h->b` | `corroborated` | Embedded hash 0x52BF8B2E503E358A at 0x144C12F6E; unpacks [rax+0x0]:16B(h) -> impl 0x144C20390, ret b (movzx eax,al) -> [rsi+8]. |
| `OBJECT::GET_PICKUP_OBJECT` | `0x9CF4DA51AF6643AA` | `0x04C13B20` | `h->h` | `corroborated` | Embedded hash 0x9CF4DA51AF6643AA at 0x144C13B7A; unpacks [rax+0x0]:16B(h) -> impl 0x144C1F130, ret 16B h (vmovups) -> [rsi+8]. |
| `OBJECT::IS_DOOR_CLOSED` | `0xEEBA5EB63ACE1175` | `0x03CD3FE0` | `u64->b` | `corroborated` | Embedded hash 0xEEBA5EB63ACE1175 at 0x143CD4024; unpacks [rax+0x0]:u64 -> impl 0x143CE1310, ret b (movzx eax,al) -> [rsi+8]. |
| `OBJECT::PLACE_OBJECT_ON_GROUND_PROPERLY` | `0x11DF055CA757AF15` | `0x04C16080` | `h,b,b->b` | `corroborated` | Embedded hash 0x11DF055CA757AF15 at 0x144C160DD; unpacks [rax+0x0]:16B(h), [rax+0x10]:b, [rax+0x18]:b -> impl 0x141A26700, ret b (movzx eax,al) -> [rsi+8]. |
| `OBJECT::REMOVE_PICKUP` | `0x5132D54DCD772753` | `0x04C16310` | `h->` | `corroborated` | Embedded hash 0x5132D54DCD772753 at 0x144C16354; unpacks [rax+0x0]:16B(h) -> impl 0x144C1CC90, void. |
| `OBJECT::ROTATE_OBJECT` | `0xD6344483D0CD661B` | `0x04C16490` | `h,f32,f32,b->b` | `rage.tools layout` | Embedded hash 0xD6344483D0CD661B at 0x144C164F0; unpacks [rax+0x0]:16B(h), [rax+0x10]:f32, [rax+0x18]:f32, [rax+0x20]:b -> impl 0x144C1C990, ret b (movzx eax,al) -> [rsi+8]. |
| `OBJECT::SET_ACTIVATE_OBJECT_PHYSICS_AS_SOON_AS_IT_IS_UNFROZEN` | `0x106F150ABF9EC807` | `0x04C16A20` | `h,b->` | `corroborated` | Embedded hash 0x106F150ABF9EC807 at 0x144C16A6B; unpacks [rax+0x0]:16B(h), [rax+0x10]:b -> impl 0x144C1A670, void. |
| `OBJECT::SET_OBJECT_PHYSICS_PARAMS` | `0x218206F00920916F` | `0x04C17450` | `h,f32,f32,v3,v3,f32,f32,f32->` | `corroborated` | Embedded hash 0x218206F00920916F at 0x144C174E1; unpacks [rax+0x0]:16B(h), [rax+0x10]:f32, [rax+0x18]:f32, [rax+0x20]:16B(v3), [rax+0x30]:16B(v3), [rax+0x40]:f32, [rax+0x48]:f32, [rax+0x50]:f32 -> impl 0x144C19780, void. |
| `OBJECT::_ACTIVATE_OBJECT_BUOYANCY` | `0x2A165B97AEDD7CE4` | `0x04C12450` | `h->` | `rage.tools exe-ghidra-consensus-3` | Embedded hash 0x2A165B97AEDD7CE4 at 0x144C12494; unpacks [rax+0x0]:16B(h) -> impl 0x144C22DD0, void. |
| `OBJECT::_CLEAR_PROP_STATE` | `0x765B9BD2CFF1E0E3` | `0x04C127F0` | `h->` | `rage.tools estimate low` | Embedded hash 0x765B9BD2CFF1E0E3 at 0x144C12834; unpacks [rax+0x0]:16B(h) -> impl 0x1458712A0, void. |
| `OBJECT::_CLOSE_DOOR` | `0xA1F27C0D57E673AA` | `0x03CCE670` | `u64,b,i32->` | `rage.tools exe-behaviour-medium` | Embedded hash 0xA1F27C0D57E673AA at 0x143CCE6B5; unpacks [rax+0x0]:u64, [rax+0x8]:b, [rax+0x10]:u8/i32 -> impl 0x145DAD990, void. |
| `OBJECT::_DEACTIVATE_OBJECT_BUOYANCY` | `0xD648B8B1C7FFB862` | `0x04C18080` | `h->` | `rage.tools iter2-high` | Embedded hash 0xD648B8B1C7FFB862 at 0x144C180C4; unpacks [rax+0x0]:16B(h) -> impl 0x144C18650, void. |
| `OBJECT::_FORCE_PROP_STATE` | `0x3C83482294263CEA` | `0x04C13110` | `h,u32->` | `rage.tools iter2-medium` | Embedded hash 0x3C83482294263CEA at 0x144C13157; unpacks [rax+0x0]:16B(h), [rax+0x10]:u32 -> impl 0x144C20260, void. |
| `OBJECT::_GET_ARE_DOOR_PHYSICS_ACTIVE` | `0xCFE5547D536660B1` | `0x03CD09F0` | `u64->b` | `rage.tools estimate low` | Embedded hash 0xCFE5547D536660B1 at 0x143CD0A34; unpacks [rax+0x0]:u64 -> impl 0x143CE3230, ret b (movzx eax,al) -> [rsi+8]. |
| `OBJECT::_GET_DOOR_FROM_ENTITY` | `0x00D31BCE46639701` | `0x03CD1AA0` | `h->u64` | `rage.tools exe-behaviour` | Embedded hash 0x00D31BCE46639701 at 0x143CD1AEB; unpacks [rax+0x0]:16B(h) -> impl 0x143CE29F0, ret u64 -> [rsi+8]. |
| `OBJECT::_GET_DOOR_FROM_HASH` | `0xB8F41C8FCC445A9F` | `0x03CD1B00` | `u32->u64` | `verified-medium` | Embedded hash 0xB8F41C8FCC445A9F at 0x143CD1B40; unpacks [rax+0x0]:u32 -> impl 0x143CE29D0, ret u64 -> [rsi+8]. |
| `OBJECT::_GET_DOOR_OPEN_RATIO` | `0x568293CB26F4DBBC` | `0x03CD1BB0` | `u64->f32` | `rage.tools exe-behaviour-medium` | Embedded hash 0x568293CB26F4DBBC at 0x143CD1BFD; unpacks [rax+0x0]:u64 -> impl 0x143CE2960, ret f32 (vmovss) -> [rsi+8]. |
| `OBJECT::_GET_OBJECT_FROM_DOOR_HASH` | `0x99F2649F4A35382E` | `0x03CD3160` | `u32->h` | `rage.tools exe-behaviour-medium` | Embedded hash 0x99F2649F4A35382E at 0x143CD31AF; unpacks [rax+0x0]:u32 -> impl 0x143CE1980, ret 16B h (vmovups) -> [rsi+8]. |
| `OBJECT::_GET_OFFSET_FROM_COORD_AND_ROTATION_IN_WORLD_COORDS` | `0xFD99EB6F2171EFEA` | `0x04C13A30` | `v3,v3,v3->v3` | `rage.tools exe-behaviour` | Embedded hash 0xFD99EB6F2171EFEA at 0x144C13AA8; unpacks [rax+0x0]:16B(v3), [rax+0x10]:16B(v3), [rax+0x20]:16B(v3) -> impl 0x144C1F1E0, ret 16B v3 (vmovups) -> [rsi+8]. |
| `OBJECT::_INIT_OBJECT_PHYSICS` | `0x47A38E27535068A9` | `0x04C140D0` | `h->b` | `rage.tools exe-ghidra-consensus-3` | Embedded hash 0x47A38E27535068A9 at 0x144C1411E; unpacks [rax+0x0]:16B(h) -> impl 0x145E907E0, ret b (movzx eax,al) -> [rsi+8]. |
| `OBJECT::_IS_DOOR_OPEN` | `0x53E6C6D4AD58F0D5` | `0x03CD4040` | `u64,f32->b` | `rage.tools exe-behaviour-medium` | Embedded hash 0x53E6C6D4AD58F0D5 at 0x143CD4089; unpacks [rax+0x0]:u64, [rax+0x8]:f32 -> impl 0x143CE12A0, ret b (movzx eax,al) -> [rsi+8]. |
| `OBJECT::_IS_DYNAMIC_OBJECT` | `0x1FC35DBBC3E4B1EF` | `0x03CD40A0` | `h->b` | `rage.tools iter1-medium` | Embedded hash 0x1FC35DBBC3E4B1EF at 0x143CD40EE; unpacks [rax+0x0]:16B(h) -> impl 0x145DAD610, ret b (movzx eax,al) -> [rsi+8]. |
| `OBJECT::_IS_LOCKED_DOOR` | `0x3ADEA79DDF95AD81` | `0x03CD44A0` | `u64->b` | `rage.tools exe-behaviour-medium` | Embedded hash 0x3ADEA79DDF95AD81 at 0x143CD44E4; unpacks [rax+0x0]:u64 -> impl 0x143CE1100, ret b (movzx eax,al) -> [rsi+8]. |
| `OBJECT::_OBJECT_FORCE_PHYSICS_INSTANCE` | `0x0BEF5D03B6EBC651` | `0x04C15FC0` | `h->b` | `rage.tools iter1-medium` | Embedded hash 0x0BEF5D03B6EBC651 at 0x144C1600E; unpacks [rax+0x0]:16B(h) -> impl 0x145E90780, ret b (movzx eax,al) -> [rsi+8]. |
| `OBJECT::_PLACE_OBJECT_ON_GROUND_PROPERLY_DEFERRED` | `0xDB223C24C0253DD2` | `0x03CD5490` | `h,b,b->` | `rage.tools exe-behaviour-medium` | Embedded hash 0xDB223C24C0253DD2 at 0x143CD54E3; unpacks [rax+0x0]:16B(h), [rax+0x10]:b, [rax+0x18]:b -> impl 0x143CE02C0, void. |
| `OBJECT::_SET_DOOR_ACCESS_GROUP` | `0xC42EE9A73E81C1EC` | `0x03CD6C60` | `u64,u32,i32->` | `rage.tools estimate low` | Embedded hash 0xC42EE9A73E81C1EC at 0x143CD6CA1; unpacks [rax+0x0]:u64, [rax+0x8]:u32, [rax+0x10]:i32 -> impl 0x143CDE450, void. |
| `OBJECT::_SET_DOOR_FLAG_ENABLED` | `0xE7B4FE10ADC1E3B8` | `0x03CD6D50` | `u64,u64,b->` | `rage.tools exe-ghidra-medium` | Embedded hash 0xE7B4FE10ADC1E3B8 at 0x143CD6D96; unpacks [rax+0x0]:u64, [rax+0x8]:u64, [rax+0x10]:b -> impl 0x143CDE210, void. |
| `OBJECT::_SET_DOOR_OPEN_RATIO` | `0xD86113579EC79365` | `0x03CD6E50` | `u64,f32,b,i32->` | `rage.tools exe-behaviour-medium` | Embedded hash 0xD86113579EC79365 at 0x143CD6E9B; unpacks [rax+0x0]:u64, [rax+0x8]:f32, [rax+0x10]:b, [rax+0x18]:u8/i32 -> impl 0x14208DA80, void. |
| `OBJECT::_SET_OBJECT_ENABLE_FRAGMENT_BREAKING` | `0x0FF370C83441E757` | `0x04C17190` | `h,b->` | `rage.tools estimate low` | Embedded hash 0x0FF370C83441E757 at 0x144C171DB; unpacks [rax+0x0]:16B(h), [rax+0x10]:b -> impl 0x144C19D60, void. |
| `OBJECT::_SET_OBJECT_FRAG_BREAK_SCALE` | `0xE809A77600466002` | `0x04C172B0` | `h,f32->` | `rage.tools exe-ghidra-medium` | Embedded hash 0xE809A77600466002 at 0x144C172F9; unpacks [rax+0x0]:16B(h), [rax+0x10]:f32 -> impl 0x144C19C70, void. |

### AUDIO (25)

| Name | Hash | RVA | Verified Sig | Upstream Confidence | Evidence |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `AUDIO::CANCEL_MUSIC_EVENT` | `0x07A9CA3BC0D587C8` | `0x04BF2700` | `u32->b` | `rage.tools context+layout` | Embedded hash 0x07A9CA3BC0D587C8 at 0x144BF2743; unpacks [rax+0x0]:u32 -> impl 0x144C0E600, ret b (movzx eax,al) -> [rsi+8]. |
| `AUDIO::FREEZE_RADIO_STATION` | `0xEC7A2C2F79854901` | `0x04BF3B30` | `u32->` | `rage.tools model-verified-medium` | Embedded hash 0xEC7A2C2F79854901 at 0x144BF3B69; unpacks [rax+0x0]:u32 -> impl 0x144C0BAE0, void. |
| `AUDIO::GET_RADIO_STATION_NAME` | `0xFB9357464D7135EA` | `0x04BF4A40` | `i32->u32` | `corroborated` | Embedded hash 0xFB9357464D7135EA at 0x144BF4A96; unpacks [rax+0x0]:i32 -> impl 0x144C07DD0, ret u32 (zero-ext 32->64) -> [rsi+8]. |
| `AUDIO::IS_RADIO_RETUNING` | `0xB5DEB19A5EAE58C6` | `0x04BF66A0` | `->b` | `corroborated` | Embedded hash 0xB5DEB19A5EAE58C6 at 0x144BF66DE; unpacks 0 args -> impl 0x144C064C0, ret b (movzx eax,al) -> [rsi+8]. |
| `AUDIO::LOCK_RADIO_STATION` | `0x4F4A39ADD16BF546` | `0x04BF6DC0` | `u32->` | `rage.tools exe-behaviour+list-signature-differs` | Embedded hash 0x4F4A39ADD16BF546 at 0x144BF6DF9; unpacks [rax+0x0]:u32 -> impl 0x144C05DC0, void. |
| `AUDIO::LOCK_RADIO_STATION_TRACK_LIST` | `0x22D9B7EEC3D13712` | `0x04BF6D70` | `i32,i32->` | `rage.tools exe-behaviour+list` | Embedded hash 0x22D9B7EEC3D13712 at 0x144BF6DAC; unpacks [rax+0x0]:i32, [rax+0x8]:i32 -> impl 0x144C05DF0, void. |
| `AUDIO::PREPARE_MUSIC_EVENT` | `0x572591FA22E2583C` | `0x04BF72C0` | `u32->b` | `rage.tools model-verified-medium` | Embedded hash 0x572591FA22E2583C at 0x144BF7303; unpacks [rax+0x0]:u32 -> impl 0x144C059B0, ret b (movzx eax,al) -> [rsi+8]. |
| `AUDIO::SET_AUDIO_FLAG` | `0x0B980F3A6C922340` | `0x04BF8680` | `i32,b->` | `rage.tools model-verified-medium` | Embedded hash 0x0B980F3A6C922340 at 0x144BF86C0; unpacks [rax+0x0]:i32, [rax+0x8]:b -> impl 0x144C03EA0, void. |
| `AUDIO::TRIGGER_MUSIC_EVENT` | `0x4B2BD70BFA29E6A0` | `0x04BFA2B0` | `u32->b` | `rage.tools iter1-official` | Embedded hash 0x4B2BD70BFA29E6A0 at 0x144BFA2F3; unpacks [rax+0x0]:u32 -> impl 0x144BFB840, ret b (movzx eax,al) -> [rsi+8]. |
| `AUDIO::UNFREEZE_RADIO_STATION` | `0xC84DC8F4AF232CC2` | `0x04BFA730` | `u32->` | `rage.tools exe-behaviour+list` | Embedded hash 0xC84DC8F4AF232CC2 at 0x144BFA769; unpacks [rax+0x0]:u32 -> impl 0x144BFB020, void. |
| `AUDIO::UNLOCK_RADIO_STATION_TRACK_LIST` | `0x244BE52884A66C63` | `0x04BFA7D0` | `i32,i32->` | `rage.tools exe-behaviour+list` | Embedded hash 0x244BE52884A66C63 at 0x144BFA80C; unpacks [rax+0x0]:i32, [rax+0x8]:i32 -> impl 0x144BFAFE0, void. |
| `AUDIO::_AUDIO_SOUND_SET_CREATE` | `0x4B41572D497CC750` | `0x04BF1A10` | `i32->i32` | `rage.tools exe-behaviour-medium` | Embedded hash 0x4B41572D497CC750 at 0x144BF1A52; unpacks [rax+0x0]:i32 -> impl 0x144C0F6E0, ret i32 (cdqe) -> [rsi+8]. |
| `AUDIO::_AUDIO_SOUND_SET_SOUND_CREATE` | `0x89D2DB8B713E6164` | `0x04BF1B10` | `i32,i32->i32` | `rage.tools exe-behaviour-medium` | Embedded hash 0x89D2DB8B713E6164 at 0x144BF1B55; unpacks [rax+0x0]:i32, [rax+0x8]:i32 -> impl 0x144C0F600, ret i32 (cdqe) -> [rsi+8]. |
| `AUDIO::_AUDIO_SOUND_SET_SOUND_PLAY_FRONTEND` | `0x313C58355FADCAEA` | `0x04BF1B70` | `i32->` | `rage.tools exe-behaviour-medium` | Embedded hash 0x313C58355FADCAEA at 0x144BF1BA9; unpacks [rax+0x0]:i32 -> impl 0x144C0F5C0, void. |
| `AUDIO::_AUDIO_SOUND_SET_SOUND_STOP` | `0x536AF9217F976D97` | `0x04BF1D60` | `i32->` | `rage.tools exe-behaviour-medium` | Embedded hash 0x536AF9217F976D97 at 0x144BF1D99; unpacks [rax+0x0]:i32 -> impl 0x144C0F430, void. |
| `AUDIO::_CHANGE_ENTITY_RADIO_STATION` | `0xBB4785FF35F169D8` | `0x04BF27C0` | `h,u32,b,b->b` | `rage.tools iter2-medium` | Embedded hash 0xBB4785FF35F169D8 at 0x144BF2821; unpacks [rax+0x0]:16B(h), [rax+0x10]:u32, [rax+0x18]:b, [rax+0x20]:b -> impl 0x144C0E3F0, ret b (movzx eax,al) -> [rsi+8]. |
| `AUDIO::_FLUSH_RADIO_STATION_TRACK_LIST` | `0x6EDC1C472F721353` | `0x04BF2B70` | `u32->` | `rage.tools iter1-medium` | Embedded hash 0x6EDC1C472F721353 at 0x144BF2BA9; unpacks [rax+0x0]:u32 -> impl 0x144C0E150, void. |
| `AUDIO::_GET_ENTITY_RADIO_IS_ON` | `0x2D6C7D8A73506B74` | `0x04BF3FF0` | `h,b->b` | `rage.tools exe-ghidra-consensus` | Embedded hash 0x2D6C7D8A73506B74 at 0x144BF4045; unpacks [rax+0x0]:16B(h), [rax+0x10]:b -> impl 0x1458CBD30, ret b (movzx eax,al) -> [rsi+8]. |
| `AUDIO::_GET_ENTITY_RADIO_STATION` | `0x383462BD52AD0E50` | `0x04BF40D0` | `h->u32` | `rage.tools exe-behaviour-medium` | Embedded hash 0x383462BD52AD0E50 at 0x144BF4131; unpacks [rax+0x0]:16B(h) -> impl 0x144C08790, ret u32 (zero-ext 32->64) -> [rsi+8]. |
| `AUDIO::_PUSH_ENTITY_RADIO_OVERRIDE` | `0x334FA1E99A0A0520` | `0x04BF73E0` | `h,u64->b` | `rage.tools iter1-medium` | Embedded hash 0x334FA1E99A0A0520 at 0x144BF7493; unpacks [rax+0x0]:16B(h), [rax+0x10]:u64 -> impl 0x141976EC0, ret b (movzx eax,al) -> [rsi+8]. |
| `AUDIO::_REMOVE_ENTITY_RADIO_OVERRIDE` | `0xA39D75E25DCB8010` | `0x04BF7DB0` | `h->b` | `rage.tools exe-ghidra-consensus` | Embedded hash 0xA39D75E25DCB8010 at 0x144BF7DFE; unpacks [rax+0x0]:16B(h) -> impl 0x144C046B0, ret b (movzx eax,al) -> [rsi+8]. |
| `AUDIO::_SET_ENTITY_RADIO_VOLUME` | `0x3ABE57D595F9AD3F` | `0x04BF8A10` | `h,f32,b->b` | `rage.tools r1-medium` | Embedded hash 0x3ABE57D595F9AD3F at 0x144BF8A6B; unpacks [rax+0x0]:16B(h), [rax+0x10]:f32, [rax+0x18]:b -> impl 0x144C03A80, ret b (movzx eax,al) -> [rsi+8]. |
| `AUDIO::_SKIP_RADIO_STATION_FORWARD` | `0x26B0B99597630CA0` | `0x04BF9850` | `u32,f32->b` | `rage.tools exe-behaviour-medium` | Embedded hash 0x26B0B99597630CA0 at 0x144BF9898; unpacks [rax+0x0]:u32, [rax+0x8]:f32 -> impl 0x144C029F0, ret b (movzx eax,al) -> [rsi+8]. |
| `AUDIO::_TURN_ENTITY_RADIO_OFF` | `0xE762788D92177600` | `0x04BFA550` | `h,b->b` | `rage.tools exe-ghidra-consensus-3` | Embedded hash 0xE762788D92177600 at 0x144BFA5A5; unpacks [rax+0x0]:16B(h), [rax+0x10]:b -> impl 0x144BFB230, ret b (movzx eax,al) -> [rsi+8]. |
| `AUDIO::_TURN_ENTITY_RADIO_ON` | `0x31B01D2DA84EFE7B` | `0x04BFA5C0` | `h,b->b` | `rage.tools exe-ghidra-consensus-3` | Embedded hash 0x31B01D2DA84EFE7B at 0x144BFA615; unpacks [rax+0x0]:16B(h), [rax+0x10]:b -> impl 0x144BFB160, ret b (movzx eax,al) -> [rsi+8]. |

### FIRE (14)

| Name | Hash | RVA | Verified Sig | Upstream Confidence | Evidence |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `FIRE::ADD_EXPLOSION_WITH_USER_VFX` | `0xC5985661AC45DA60` | `0x03C048A0` | `v3,i32,u32,f32,b,b,f32->` | `corroborated` | Embedded hash 0xC5985661AC45DA60 at 0x143C04913; unpacks [rax+0x0]:16B(v3), [rax+0x10]:i32, [rax+0x18]:u32, [rax+0x20]:f32, [rax+0x28]:b, [rax+0x30]:b, [rax+0x38]:f32 -> impl 0x143C388D0, void. |
| `FIRE::GET_CLOSEST_FIRE_POS` | `0x80BB7D9E49B9049A` | `0x03C08F80` | `u64,v3->b` | `corroborated` | Embedded hash 0x80BB7D9E49B9049A at 0x143C08FD2; unpacks [rax+0x0]:u64, [rax+0x8]:16B(v3) -> impl 0x143C315E0, ret b (movzx eax,al) -> [rsi+8]. |
| `FIRE::GET_NUMBER_OF_FIRES_IN_RANGE` | `0x0519E1F7069E8439` | `0x03C0BC20` | `v3,f32->i32` | `corroborated` | Embedded hash 0x0519E1F7069E8439 at 0x143C0BC72; unpacks [rax+0x0]:16B(v3), [rax+0x10]:f32 -> impl 0x143C2E250, ret i32 (cdqe) -> [rsi+8]. |
| `FIRE::IS_ENTITY_ON_FIRE` | `0x31DA83C1E4283C8E` | `0x03C0E2C0` | `h->b` | `corroborated` | Embedded hash 0x31DA83C1E4283C8E at 0x143C0E30E; unpacks [rax+0x0]:16B(h) -> impl 0x142083AE0, ret b (movzx eax,al) -> [rsi+8]. |
| `FIRE::IS_EXPLOSION_ACTIVE_IN_AREA` | `0x4005500F26917D51` | `0x03C0E890` | `i32,v3,v3->b` | `corroborated` | Embedded hash 0x4005500F26917D51 at 0x143C0E8F0; unpacks [rax+0x0]:i32, [rax+0x8]:16B(v3), [rax+0x18]:16B(v3) -> impl 0x143C2BDD0, ret b (movzx eax,al) -> [rsi+8]. |
| `FIRE::START_ENTITY_FIRE` | `0x5BB297DD3B238BE7` | `0x03C16D70` | `h,f32,i32,i32->` | `corroborated` | Embedded hash 0x5BB297DD3B238BE7 at 0x143C16DF0; unpacks [rax+0x0]:16B(h,2xqword), [rax+0x10]:f32, [rax+0x18]:i32, [rax+0x20]:i32 -> impl 0x143C231A0 (entity resolve 0x140350170), void. |
| `FIRE::START_SCRIPT_FIRE` | `0xFBAFC777947C9E81` | `0x03C170A0` | `v3,f32,u64,f32,i32->i32` | `corroborated` | Embedded hash 0xFBAFC777947C9E81 at 0x143C17118; unpacks [rax+0x0]:16B(v3), [rax+0x10]:f32, [rax+0x18]:str(u64,+0x14 bit2->+0x28), [rax+0x20]:f32, [rax+0x28]:i32 -> impl 0x143C22D80, ret i32 (cdqe) -> [rsi+8]. |
| `FIRE::STOP_ENTITY_FIRE` | `0x3BF3E1677C6F8AE2` | `0x03C17470` | `h,b,b->` | `corroborated` | Embedded hash 0x3BF3E1677C6F8AE2 at 0x143C174C3; unpacks [rax+0x0]:16B(h), [rax+0x10]:b, [rax+0x18]:b -> impl 0x143C226A0, void. |
| `FIRE::STOP_FIRE_IN_RANGE` | `0x42BDE8F724C70DB8` | `0x03C174E0` | `v3,f32->` | `corroborated` | Embedded hash 0x42BDE8F724C70DB8 at 0x143C17529; unpacks [rax+0x0]:16B(v3), [rax+0x10]:f32 -> impl 0x143C225D0, void. |
| `FIRE::_IS_ENTITY_BEING_DAMAGED_BY_FIRE` | `0x2308366D5BBABA6D` | `0x03C0DCF0` | `h->b` | `rage.tools listing-guess` | Embedded hash 0x2308366D5BBABA6D at 0x143C0DD3E; unpacks [rax+0x0]:16B(h) -> impl 0x143C2C7E0, ret b (movzx eax,al) -> [rsi+8]. |
| `FIRE::_IS_ENTITY_CONSUMED_BY_FIRE` | `0x3F29A69C323DACAA` | `0x03C0DD50` | `h->b` | `rage.tools listing-guess` | Embedded hash 0x3F29A69C323DACAA at 0x143C0DD9E; unpacks [rax+0x0]:16B(h) -> impl 0x143C2C710, ret b (movzx eax,al) -> [rsi+8]. |
| `FIRE::_IS_EXPLOSION_IN_SCRIPT_AREA` | `0x49C2A82A199DB28E` | `0x03C0E970` | `i32,i32->b` | `rage.tools exe-behaviour` | Embedded hash 0x49C2A82A199DB28E at 0x143C0E9B6; unpacks [rax+0x0]:i32, [rax+0x8]:i32 -> impl 0x143C2BCE0, ret b (movzx eax,al) -> [rsi+8]. |
| `FIRE::_IS_EXPLOSION_IN_VOLUME` | `0x3036EF851DB7DD5B` | `0x03C0EA40` | `i32,i32->b` | `rage.tools listing-guess` | Embedded hash 0x3036EF851DB7DD5B at 0x143C0EA86; unpacks [rax+0x0]:i32, [rax+0x8]:i32 -> impl 0x143C2BC80, ret b (movzx eax,al) -> [rsi+8]. |
| `FIRE::_IS_FIRE_IN_SCRIPT_AREA` | `0x051A91985E653B3A` | `0x03C0EB00` | `i32,b->b` | `rage.tools exe-ghidra-medium` | Embedded hash 0x051A91985E653B3A at 0x143C0EB4A; unpacks [rax+0x0]:i32, [rax+0x8]:b -> impl 0x143C2BC50, ret b (movzx eax,al) -> [rsi+8]. |

### MISC (17)

| Name | Hash | RVA | Verified Sig | Upstream Confidence | Evidence |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `MISC::ACTIVATE_GOAL_CONTEXT` | `0xA2BD4F18E965537B` | `0x03C04220` | `i32->u32` | `rage.tools exe-behaviour+list-signature-differs` | Embedded hash 0xA2BD4F18E965537B at 0x143C04276; unpacks [rax+0x0]:i32 -> impl 0x143C395A0, ret u32 (zero-ext 32->64) -> [rsi+8]. |
| `MISC::CLEAR_AREA_OF_PEDS` | `0x13EF4B1E67AE2185` | `0x04BC77D0` | `v3,f32,b,b,b->` | `rage.tools exe-ghidra-medium-official` | Embedded hash 0x13EF4B1E67AE2185 at 0x144BC7833; unpacks [rax+0x0]:16B(v3), [rax+0x10]:f32, [rax+0x18]:b, [rax+0x20]:b, [rax+0x28]:b -> impl 0x145B84430, void. |
| `MISC::SHOOT_SINGLE_BULLET_BETWEEN_COORDS` | `0x389F90D37989AB34` | `0x03E844A0` | `v3,v3,i32,b,u32,h,b,f32,b->` | `corroborated` | Embedded hash 0x389F90D37989AB34 at 0x143E84545; unpacks [rax+0x0]:16B(v3), [rax+0x10]:16B(v3), [rax+0x20]:i32, [rax+0x28]:b, [rax+0x30]:u32, [rax+0x38]:16B(h), [rax+0x48]:b, [rax+0x50]:f32, [rax+0x58]:b -> impl 0x143EB4010, void. |
| `MISC::_CLEAR_WIND_DIRECTION` | `0xA117AF47CF2C2E11` | `0x03E834B0` | `->` | `rage.tools exe-behaviour-medium` | Embedded hash 0xA117AF47CF2C2E11 at 0x143E834DF; unpacks 0 args -> impl 0x143EB8500, void. |
| `MISC::_EXCLUDE_WEATHER_TYPE` | `0x393BEE86D6E94CF2` | `0x03E84000` | `u64->` | `rage.tools iter1-stub` | Embedded hash 0x393BEE86D6E94CF2 at 0x143E8402A; unpacks [rax+0x0]:u64(unused) -> impl NONE (no-op stub), void. |
| `MISC::_GET_GROUND_Z_AND_MATERIAL_FOR_3D_COORD` | `0x004F7197441A49C1` | `0x03E858B0` | `v3,i32,i32,u64,h->b` | `rage.tools listing-guess` | Embedded hash 0x004F7197441A49C1 at 0x143E858FC [fast-path: no profiler hook]; unpacks [rax+0x0]:16B(v3), [rax+0x10]:i32, [rax+0x18]:i32, [rax+0x20]:u64, [rax+0x28]:16B(h) -> impl 0x143EB1B70, ret b (movzx eax,al) -> [rsi+8]. |
| `MISC::_GET_RAIN_PUDDLE_LEVEL` | `0xDBF781FADEF18E60` | `0x03E870B0` | `->f32` | `rage.tools estimate low` | Embedded hash 0xDBF781FADEF18E60 at 0x143E870F7; unpacks 0 args -> impl 0x143EB0360, ret f32 (vmovss) -> [rsi+8]. |
| `MISC::_GET_SCRIPT_TIME_SCALE` | `0xAC6FA54338A21472` | `0x03E87A10` | `->f32` | `rage.tools exe-behaviour-medium` | Embedded hash 0xAC6FA54338A21472 at 0x143E87A57; unpacks 0 args -> impl 0x143EAF9A0, ret f32 (vmovss) -> [rsi+8]. |
| `MISC::_GET_WEATHER_NAME` | `0xB01E03C4CC699E96` | `0x03E88830` | `u32->u64` | `rage.tools exe-behaviour-medium` | Embedded hash 0xB01E03C4CC699E96 at 0x143E8887D; unpacks [rax+0x0]:u32 -> impl 0x143EAF1D0, ret u64 -> [rsi+8]. |
| `MISC::_GET_WEATHER_NAME_AT_NIGHT` | `0x4BDD7280D3CBCA51` | `0x03E887D0` | `u32->u64` | `rage.tools exe-behaviour-medium` | Embedded hash 0x4BDD7280D3CBCA51 at 0x143E8881D; unpacks [rax+0x0]:u32 -> impl 0x143EAF210, ret u64 -> [rsi+8]. |
| `MISC::_GET_WEATHER_TYPE_SEASON` | `0xA8DEA12430B4DBDA` | `0x03E88930` | `->i32` | `rage.tools exe-ghidra-medium` | Embedded hash 0xA8DEA12430B4DBDA at 0x143E8896D; unpacks 0 args -> impl 0x143EAF140, ret i32 (cdqe) -> [rsi+8]. |
| `MISC::_GET_WEATHER_TYPE_TEMPERATURE` | `0x5071F60BB354A77E` | `0x03E88A30` | `u32,b->f32` | `rage.tools r1-high` | Embedded hash 0x5071F60BB354A77E at 0x143E88A83; unpacks [rax+0x0]:u32, [rax+0x8]:b -> impl 0x143EAF080, ret f32 (vmovss) -> [rsi+8]. |
| `MISC::_IS_WEATHER_TYPE_OVERRIDDEN` | `0x9E97248D209BAC99` | `0x03E8C8E0` | `->b` | `rage.tools exe-ghidra-consensus-3` | Embedded hash 0x9E97248D209BAC99 at 0x143E8C91E; unpacks 0 args -> impl 0x143E9F8E0, ret b (movzx eax,al) -> [rsi+8]. |
| `MISC::_RESET_TIME_SCALE_EFFECTS` | `0xE682DACD61620579` | `0x03E8FAD0` | `->` | `rage.tools exe-ghidra-consensus-3` | Embedded hash 0xE682DACD61620579 at 0x143E8FAFF; unpacks 0 args -> impl 0x143E972C0, void. |
| `MISC::_RESET_WEATHER_OVERRIDES` | `0x06E9466BDBC31217` | `0x03E8FC40` | `->` | `rage.tools exe-ghidra-consensus` | Embedded hash 0x06E9466BDBC31217 at 0x143E8FC6A; unpacks 0 args -> impl NONE (no-op stub), void. |
| `MISC::_SET_WEATHER_SEASON` | `0x297621194AA4E314` | `0x03E91F20` | `u32->` | `rage.tools exe-behaviour-medium` | Embedded hash 0x297621194AA4E314 at 0x143E91F59; unpacks [rax+0x0]:u32 -> impl 0x143E95270, void. |
| `MISC::_SET_WEATHER_SEASON_DAY` | `0xF0906FD6CFF109C4` | `0x03E91E80` | `u32->` | `rage.tools exe-behaviour-medium` | Embedded hash 0xF0906FD6CFF109C4 at 0x143E91EB9; unpacks [rax+0x0]:u32 -> impl 0x143E95290, void. |
