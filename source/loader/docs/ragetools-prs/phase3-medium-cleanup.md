# Phase 3 — Medium Behavioral Stubs, Aliases & `Any` Upgrades (814 Natives)

> **Suggested PR Title:** `chore(abi): document stubs, resolve signature-differs, map impl aliases, and upgrade 453 Any types (1.0.2.1)`
> **Target Repository:** `ragetools/vi-natives`
> **Machine-Readable Patch File:** [`phase3-medium-cleanup.json`](phase3-medium-cleanup.json) (`vise.vi-natives-pr-phase.v1`)
> **Verified Build:** `xboxsx-930 (1.0.2.1)` — `game_scarlett_master.exe` (ImageBase `0x140000000`, 6,829 / 6,829 handlers audited, `0` hash/RVA mismatches)

## Summary

Completes the remaining 814 binary-verified discrepancies in GTA VI `xboxsx-930 (1.0.2.1)`: 361 medium behavioral/structural cleanups (NOOP/const stubs, skipped/unused parameter slots, hard scalar/vector mismatches, `u32` zero-extended returns, 16B scenario-point low-qword reads, and 9+2=11/11 `signature-differs` promotions), 10 shared-implementation alias groups (23 natives), and 453 pure `Any` -> concrete x64 type upgrades.

### Why This Phase Matters

Low-risk documentation, typing, and cleanup pass that brings `ragetools/vi-natives` to 100% parity with the 6,829 / 6,829 binary-verified `1.0.2.1` handler audit. Can optionally be split by namespace or `medium_behavior_stub` vs. `info_any_upgrade` if upstream maintainers prefer smaller diffs.

## Breakdown by Primary Category

| Primary Category | Description | Patch Count |
| :--- | :--- | ---: |
| `signature_differs_resolved` | Upstream `signature-differs` Resolved | 9 |
| `noop_or_const_stub` | NOOP / Constant-Return Stub | 104 |
| `skipped_internal_slot` | Skipped Internal Parameter Slot | 68 |
| `hard_scalar_or_vector_type_mismatch` | Hard Scalar / Vector Type Mismatch | 68 |
| `unused_trailing_params` | Unused Trailing Parameter Slots | 66 |
| `scenario_point_16b_low_qword` | 16-Byte Scenario Point (Low Qword Only) | 18 |
| `u32_zext_return_vs_int` | Zero-Extended `u32` Return vs. Signed `int` | 28 |
| `any_concrete_type_upgrade` | `Any` -> Concrete x64 Type Upgrade | 453 |
| **Total** | **All patches in Phase 3** | **814** |

## Breakdown by Namespace

| Namespace | Patches |
| :--- | ---: |
| `ANIMSCENE` | 3 |
| `ANIMSCRIPT` | 9 |
| `AUDIO` | 8 |
| `BUILTIN` | 3 |
| `CAMERA` | 10 |
| `CLOCK` | 1 |
| `COLLECTABLE` | 3 |
| `DATABINDING` | 6 |
| `DATAFILE` | 2 |
| `DECORATOR` | 1 |
| `ENTITY` | 28 |
| `EVENT` | 3 |
| `FLOCK` | 1 |
| `GRAPHICS` | 46 |
| `HUD` | 37 |
| `INTERIOR` | 3 |
| `INVENTORY` | 10 |
| `ITEMDATABASE` | 9 |
| `LAW` | 17 |
| `MAP` | 6 |
| `MISC` | 135 |
| `MOBILE` | 1 |
| `NETWORK` | 42 |
| `OBJECT` | 55 |
| `PAD` | 3 |
| `PATH` | 15 |
| `PED` | 44 |
| `PERSCHAR` | 12 |
| `PHYSICS` | 5 |
| `PLAYER` | 34 |
| `POPULATION` | 5 |
| `PROPSET` | 1 |
| `SCRIPT` | 49 |
| `SHAPETEST` | 1 |
| `SOCIALCLUB` | 3 |
| `STATS` | 8 |
| `STREAMING` | 15 |
| `TASK` | 78 |
| `TXD` | 4 |
| `UIAPPS` | 4 |
| `UIEVENTS` | 13 |
| `UILOG` | 1 |
| `VEHICLE` | 53 |
| `VOLUME` | 9 |
| `WEAPON` | 18 |

## Baseline `signature-differs` Confirmations (2 + 9 = 11 / 11 Resolved)

In addition to the 9 `signature_differs_resolved` discrepancy patches below, the following 2 baseline handlers resolve the remaining upstream `rage.tools exe-behaviour+list-signature-differs` flags:

| Hash | RVA | Native | Upstream Signature | Verified x64 Signature | Impl VA | Evidence |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `0x62D7F2A8EC299D67` | `0x04C12A70` | `OBJECT::CREATE_OBJECT` | `(Any p0, Vector3 p1, BOOL p2, BOOL p3, Any p4, BOOL p5, int p6, Any p7, int p8) -> Any` | `u64,v3,b,b,i32,b,i32,u64,i32->u64` | `0x144C21710` | Embedded hash 0x62D7F2A8EC299D67 at 0x144C12AF6; unpacks u64 modelHash [rax] + v3 pos [rax+8] + bool isNetwork [rax+18h] + bool bScriptHostObj [rax+20h] + unused [rax+28h] + bool dynamic [rax+30h] + i32 [rax+38h] + u64 [rax+40h] + i32 [rax+48h] -> calls 0x144C21710 -> same core 0x144C217D0 with r8d=0 (applyOffset=false), stores 1-slot u64 result. |
| `0xB5D931480F975EE7` | `0x04C129C0` | `OBJECT::CREATE_OBJECT_NO_OFFSET` | `(Any p0, Vector3 p1, BOOL p2, BOOL p3, Any p4, BOOL p5, BOOL p6, int p7, Any p8, int p9) -> Any` | `u64,v3,b,b,i32,b,b,i32,u64,i32->u64` | `0x144C22070` | Embedded hash 0xB5D931480F975EE7 at 0x144C12A5A; unpacks u64 modelHash [rax] + v3 pos [rax+8] + bool isNetwork [rax+18h] + bool bScriptHostObj [rax+20h] + unused [rax+28h] + bool dynamic [rax+30h] + bool [rax+38h] + i32 [rax+40h] + u64 [rax+48h] + i32 [rax+50h] -> calls 0x144C22070 -> core 0x144C217D0 with r8b=1 (applyOffset=true), stores 1-slot u64 result. |

## Shared-Implementation Alias Groups (10 Groups, 23 Natives)

These native hashes resolve to the exact same final engine implementation VA in `game_scarlett_master.exe` (`1.0.2.1`):

| Final Impl VA | Count | Aliased Natives |
| :--- | ---: | :--- |
| `0x14081B9A0` | 5 | `ANIMSCRIPT::_CREATE_BLACKBOARD_BOOL_LISTENER` (`0x9278B505EEAE400F`), `ANIMSCRIPT::_CREATE_BLACKBOARD_FLOAT_LISTENER` (`0x07951F625AC95F4E`), `ANIMSCRIPT::_CREATE_BLACKBOARD_QUATERNION_LISTENER` (`0x43B7B995FD682F72`), `ANIMSCRIPT::_CREATE_BLACKBOARD_VECTOR2_LISTENER` (`0x0644E68779ADDFB5`), `ANIMSCRIPT::_CREATE_BLACKBOARD_VECTOR_LISTENER` (`0xA64EB6AE4C2C9799`) |
| `0x14166AE10` | 2 | `STREAMING::IS_MODEL_IN_CDIMAGE` (`0x8E930071290C4928`), `STREAMING::IS_MODEL_VALID` (`0xF848F103C6D37271`) |
| `0x1420A0680` | 2 | `ITEMDATABASE::_ITEMDATABASE_GET_ACQUIRE_COSTS_COUNT` (`0x6D2FBEBBFE02252C`), `ITEMDATABASE::_ITEMDATABASE_GET_BUNDLE_ACQUIRE_COSTS_COUNT` (`0x96D4162485CA58D5`) |
| `0x1421469C0` | 2 | `NETWORK::GET_NETWORK_TIME` (`0x605594B785AB7801`), `NETWORK::GET_NETWORK_TIME_ACCURATE` (`0x06DFF16076FDC044`) |
| `0x1423D7590` | 2 | `STREAMING::REQUEST_IPL_HASH` (`0x85651925A68983A5`), `STREAMING::_EVICT_IPL_HASH` (`0x34C4F8991623E404`) |
| `0x1423D75C0` | 2 | `STREAMING::REMOVE_IPL_HASH` (`0x4BFEB469A5C1A308`), `STREAMING::_UNLOAD_IPL_HASH` (`0x7719EC1FF42C12B8`) |
| `0x143330540` | 2 | `STATS::_STAT_MISSION_START` (`0xDC31B251A004317E`), `STATS::_STAT_MISSION_STOP` (`0x0A5431A08E00733E`) |
| `0x14446BD00` | 2 | `STREAMING::REQUEST_ADDITIONAL_COLLISION_AT_COORD` (`0xAF2E76B07C5728E9`), `STREAMING::REQUEST_COLLISION_AT_COORD` (`0x9D5FCC36F5C8DF0E`) |
| `0x1444D4A90` | 2 | `TASK::TASK_WANDER_AND_CONVERSE_WITH_PED` (`0xF78CE8CD753892EB`), `TASK::_TASK_WANDER_WITH_PED` (`0x315D07B534D88A3C`) |
| `0x144C1DEB0` | 2 | `NETWORK::NETWORK_GET_LOCAL_HANDLE` (`0x94993271179FAE87`), `NETWORK::NETWORK_HANDLE_FROM_PLAYER` (`0x938C494CC7714D47`) |

## Patch Details

### `signature_differs_resolved` — Upstream `signature-differs` Resolved (9)

| Hash | RVA | Native | Upstream Signature | Verified x64 Signature | Impl VA | Evidence |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `0x873F10C9063A3585` | `0x04BF9C50` | `ANIMSCENE::TAKE_OWNERSHIP_OF_ANIM_SCENE` | `(int p0) -> Any` | `i32->u64` | `0x144BFD420` | Resolves `rage.tools exe-behaviour+list-signature-differs`: 1.0.2.1 x64 stub confirmed as `i32->u64` calling impl `0x144BFD420` (1 arg cells, 1 return cells). Return (`Any`) resolved via x64 disassembly to concrete `u64`. |
| `0x4F4A39ADD16BF546` | `0x04BF6DC0` | `AUDIO::LOCK_RADIO_STATION` | `(int p0) -> void` | `i32->` | `0x144C05DC0` | Confirmed GTA VI 1.0.2.1 ABI: takes single 32-bit station hash u32 [rax] (not GTA V's (const char*, BOOL)); impl 0x144C05DC0 resolves station via 0x1409C9040 and hardcodes lock=1 (paired with _UNLOCK_RADIO_STATION). Resolves `signature-differs`: takes single 32-bit `u32` station hash (`u32->`), NOT GTA V `(const char*, BOOL)`; callee `0x144C05DC0` looks up station via `0x1409C9040` and hardcodes `dl=1` (lock). |
| `0x0AEFBBF666EBA88C` | `0x044CB470` | `HUD::TEXT_BLOCK_REQUEST` | `(int p0) -> BOOL` | `i32->b` | `0x1444D4270` | Resolves `exe-behaviour+list-signature-differs` vs RDR3 `(const char*) -> void`: GTA VI 1.0.2.1 loads 32-bit `dword [rax]` (text-block hash/ID) and returns `BOOL` (`movzx eax, al`). Confirmed GTA VI 1.0.2.1 ABI from x64 stub: i32->b (impl 0x1444D4270, takes 32-bit text block hash/id and returns BOOL). |
| `0xA2BD4F18E965537B` | `0x03C04220` | `MISC::ACTIVATE_GOAL_CONTEXT` | `(int p0) -> int` | `i32->u32` | `0x143C395A0` | Resolves `signature-differs`: takes 32-bit `u32`/`i32` context hash and returns zero-extended `u32` handle (`i32->u32`) via `0x143C395A0` (`r8b=1 -> 0x142A20210`), NOT `void`. |
| `0x12B59CE98E74147F` | `0x04C14800` | `NETWORK::NETWORK_BAIL` | `(Any p0) -> void` | `_->` | — | Resolves `rage.tools exe-behaviour+list-signature-differs`: 1.0.2.1 handler is a pure 57B NOOP stub (no impl call, 1 arg cells ignored, ret=void). 1.0.2.1 handler (57B) is a pure NOOP (profiler lock/unlock only, zero impl call, all 1 arg cell(s) ignored). |
| `0xD3102DEA56E81C60` | `0x044C8680` | `TASK::TASK_START_SCENARIO_IN_PLACE` | `(Ped p0, Entity p1, const char* p2, int p3, BOOL p4, float p5, BOOL p6) -> void` | `h,h,u64,i32,b,f32,b->` | `0x1444DD820` | Resolves `signature-differs`: 9-cell ABI `h,h,u64,i32,b,f32,b->` where cell 2 (`+0x10`) reads low qword of 16B scenario/entity handle (`+0x18` pad) and cell 4 (`+0x20`) unpacks a GTA VI script string (`+0x14 bit 2 -> +0x28`). |
| `0xF68C07BB40B1A8E9` | `0x04A7E600` | `VEHICLE::ADD_VEHICLE_STUCK_CHECK_WITH_WARP` | `(Vehicle p0, float p1, int p2, BOOL p3, BOOL p4, BOOL p5, int p6) -> void` | `h,f32,i32,b,b,b,i32->` | `0x144ABDCA0` | Confirmed exact GTA VI 1.0.2.1 ABI from x64 stub: h,f32,i32,b,b,b,i32-> (8 arg cells, impl 0x144ABDCA0). |
| `0xEFC0EC16E9C3227D` | `0x04A7EE50` | `VEHICLE::ATTACH_ENTITY_TO_CARGOBOB` | `(Entity p0, Entity p1, Any p2, Vector3 p3) -> void` | `h,h->` | `0x144ABD210` | Confirmed signature-differs: reads only 2 entity handles (h,h) and ignores trailing 3 cells (p2, Vector3 p3) of 7 script cells. |
| `0x656F4E4D7BF52DB0` | `0x04A944E0` | `VEHICLE::SET_VEHICLE_SEARCHLIGHT` | `(Vehicle p0, BOOL p1, BOOL p2, BOOL p3) -> void` | `h,b,b,b->` | `0x144A9C690` | Confirmed signature-differs: GTA VI takes 5 cells = h,b,b,b-> (3 booleans: toggle, canBeUsedByAI, p3 vs 2 booleans in GTA V). |

### `noop_or_const_stub` — NOOP / Constant-Return Stub (104)

| Hash | RVA | Native | Upstream Signature | Verified x64 Signature | Impl VA | Evidence |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `0xBEA94C66007C50AC` | `0x03C133D0` | `ENTITY::SET_ENTITY_CAN_ONLY_BE_DAMAGED_BY_SCRIPT_PARTICIPANTS` | `(Entity p0, BOOL p1) -> void` | `h,b->` | — | [noop_stub] Pure NOOP stub in 1.0.2.1 (no implementation callee; profiler enter/exit only). Upstream vi-natives confidence: `rage.tools exe-behaviour+list-medium`. |
| `0xA209FC5638E6AE66` | `0x03C14B20` | `ENTITY::SET_ENTITY_RECORDS_COLLISIONS` | `(Any p0, Any p1, BOOL p2) -> void` | `->` | — | Stub calls NO implementation in 1.0.2.1 (scripts pass 3 cells); returns void. |
| `0x8800EF23D36DDD49` | `0x04A7E270` | `ENTITY::_ADD_ENTITY_CLEANUP_HANDLE` | `(Any p0) -> void` | `u64->` | — | [noop_stub] Pure NOOP stub in 1.0.2.1 (no implementation callee; profiler enter/exit only). Upstream vi-natives confidence: `rage.tools iter2-stub`. |
| `0x8C2E59018695AB61` | `0x03C11320` | `ENTITY::_REMOVE_PARTICLE_FX_FROM_OWNED_ENTITY` | `(Entity p0, int p1, BOOL p2) -> int` | `h,i32,b->u64` | `0x143C29730` | [const_return] Calls impl 0x143C29730 then discards return and writes hardcoded constant `0` to `[ctx+8]` (upstream declares `int`). |
| `0x26EA3D1B72750F90` | `0x04C16C20` | `ENTITY::_SET_ENTITY_GHOSTED_FOR_TEAM` | `(Entity p0, int p1, int p2, BOOL p3) -> void` | `h,i32,i32,b->` | — | [noop_stub] Pure NOOP stub in 1.0.2.1 (no implementation callee; profiler enter/exit only). Upstream vi-natives confidence: `rage.tools iter2-stub`. |
| `0x2E0E737BE23808C2` | `0x03C07470` | `GRAPHICS::DISABLE_VEHICLE_DISTANTLIGHTS` | `(Any p0) -> void` | `->` | — | Void no-op stub in 1.0.2.1 (scripts pass 1 cell(s)); calls NO implementation. |
| `0x08659E40A09AAA6C` | `0x03C079A0` | `GRAPHICS::DOES_VEHICLE_HAVE_CREW_EMBLEM` | `(Vehicle p0, Any p1) -> int` | `h->i32` | `0x143C29630` | Calls handle-only no-op impl 0x143C29630, ignores trailing cell [rax+0x10] (p1) of 3 script cells, and writes hardcoded 0 to [rsi+8]. |
| `0x199A58B6202B1C44` | `0x03C0B9E0` | `GRAPHICS::GET_MAX_NUMBER_OF_LOCAL_PHOTOS` | `() -> int` | `->i32` | — | Stub calls NO implementation in 1.0.2.1; writes hardcoded constant 0x20 to [rsi+8]. |
| `0xAD5DE3C4D6CD6A2C` | `0x03C110E0` | `GRAPHICS::_REMOVE_MARKER` | `(int marker) -> int` | `i32->i32` | `0x143C299F0` | Calls impl 0x143C299F0 then ignores its return value and writes hardcoded 1 to [rsi+8]. |
| `0xECCBF9DEA3198DF7` | `0x03C17A30` | `GRAPHICS::_START_PARTICLE_FX_NON_LOOPED_ON_ENTITY` | `(Hash p0, Entity p1, Vector3 p2, Vector3 p3, float p4, BOOL p5, BOOL p6, BOOL p7, BOOL p8, int p9) -> BOOL` | `u32,h,v3,v3,f32,b,b,b,b,i32->b` | `0x143C22040` | Calls impl 0x143C22040 then ignores its return value and writes hardcoded 0 to [rsi+8]; also skips middle cell(s) +0x58(p8). Stub discards callee return and unconditionally writes constant 0 (`mov qword ptr [rax], 0`) to `[rsi+8]`, whereas upstream `vi-natives` declares return type `BOOL`. Legacy argument slot(s) unread/ignored by 1.0.2.1 x64 stub: 0x58. |
| `0x57CE79C1E5D77DA6` | `0x03C17950` | `GRAPHICS::_START_PARTICLE_FX_NON_LOOPED_ON_ENTITY_BONE` | `(Hash p0, Entity p1, int p2, Vector3 p3, Vector3 p4, float p5, BOOL p6, BOOL p7, BOOL p8, BOOL p9, int p10) -> BOOL` | `u32,h,i32,v3,v3,f32,b,b,b,b,i32->b` | `0x143C22240` | Calls impl 0x143C22240 then ignores its return value and writes hardcoded 0 to [rsi+8]; also skips middle cell(s) +0x60(p9). Stub discards callee return and unconditionally writes constant 0 (`mov qword ptr [rax], 0`) to `[rsi+8]`, whereas upstream `vi-natives` declares return type `BOOL`. Legacy argument slot(s) unread/ignored by 1.0.2.1 x64 stub: 0x60. |
| `0xAEF262DAD70A4BA1` | `0x03C178A0` | `GRAPHICS::_TRIGGER_PARTICLE_FX_NON_LOOPED_AT_COORD` | `(int effectName, Vector3 coords, Vector3 rot, float scale, BOOL xAxis, BOOL yAxis, BOOL zAxis, BOOL p7, int p8) -> int` | `i32,v3,v3,f32,b,b,b,b,i32->i32` | `0x143C222E0` | Calls impl 0x143C222E0 then ignores its return value and writes hardcoded 0 to [rsi+8]; also skips middle cell(s) +0x48(p7). Stub discards callee return and unconditionally writes constant 0 (`mov qword ptr [rax], 0`) to `[rsi+8]`, whereas upstream `vi-natives` declares return type `int`. Legacy argument slot(s) unread/ignored by 1.0.2.1 x64 stub: 0x48. |
| `0x8322B5196D98C143` | `0x03C17F90` | `GRAPHICS::_UPDATE_RENDER_TARGET_ON_ENTITY` | `(Entity p0, int p1, int p2) -> int` | `h,i32,i32->i32` | `0x143C21A80` | Calls impl 0x143C21A80 then ignores its return value and writes hardcoded 1 to [rsi+8]. |
| `0x92C93F43E72CA7D7` | `0x03C09540` | `HUD::GET_DEFAULT_SCRIPT_RENDERTARGET_RENDER_ID` | `() -> int` | `->i32` | — | 1.0.2.1 handler makes no impl call, ignores all arguments, and writes hardcoded const(0) directly to [rsi+8]. Stub calls NO implementation in 1.0.2.1; writes hardcoded 0 to [rsi+8]. |
| `0x908FD97ABB8ECB62` | `0x04C16290` | `HUD::_REMOVE_COP_BLIP_FROM_PED` | `(Ped p0) -> void` | `->` | — | Void no-op stub in 1.0.2.1 (scripts pass 2 cell(s)); calls NO implementation. |
| `0x8CD770D90B402AE8` | `0x0445C8B0` | `INTERIOR::_CLEAR_FORCED_INTERIOR` | `(int p0, BOOL p1) -> void` | `->` | — | Stub calls NO implementation in 1.0.2.1 (scripts pass 2 cells); returns void. |
| `0x1CBAF3CD83359F0E` | `0x03E82AB0` | `INVENTORY::_APPLY_INVENTORY_UPDATES` | `() -> void` | `->` | — | Pure void NOOP in 1.0.2.1: stub acquires/releases profiler lock (0x140004B40 -> 0x144D9DAB0) and calls NO implementation (scripts pass 0 arg cell(s)). |
| `0xC8D72D9C8B3C4EF6` | `0x03E8CC70` | `ITEMDATABASE::_ITEMDATABASE_FILLOUT_BUNDLE_UI_DATA` | `(Hash p0, Any* p1, int p2) -> int` | `u32,u64,i32->const(1)` | `0x143E9EAF0` | Calls impl 0x143E9EAF0, ignores return register, and unconditionally writes hardcoded 1 (mov qword ptr [rax], 1) to [rsi+8] (vi-natives declares -> int). |
| `0x2398539F4790833D` | `0x03E8CF70` | `ITEMDATABASE::_ITEMDATABASE_FILLOUT_UI_DATA` | `(Hash p0, Any* p1, int p2) -> int` | `u32,u64,i32->const(1)` | `0x141A87A70` | Calls impl 0x141A87A70, ignores return register, and unconditionally writes hardcoded 1 (mov qword ptr [rax], 1) to [rsi+8] (vi-natives declares -> int). |
| `0x21066F23131802B8` | `0x03E82CB0` | `LAW::_BLOCK_LAW_RESPONSE_FOR_ENTITY` | `(Entity p0, BOOL p1) -> BOOL` | `h,b->b` | — | 1.0.2.1 handler makes no impl call, ignores all arguments, and writes hardcoded const(0) directly to [rsi+8]. |
| `0xA45AD5720492E7C4` | `0x03E8C580` | `MISC::IS_PROSPERO_VERSION` | `() -> int` | `->i32` | — | 1.0.2.1 handler (36B) makes no impl call and writes hardcoded constant `0` directly to `[ctx+8]`. |
| `0xCF7B019CE3A92DC9` | `0x03CCF760` | `MISC::_CONDITION_GET_DATA` | `(Hash p0, Any* p1) -> BOOL` | `u32,u64->b` | `0x143CE9CB0` | 1.0.2.1 handler calls impl `0x143CE9CB0`, discards its return value, and unconditionally writes hardcoded constant `1` to `[ctx+8]`. |
| `0x393BEE86D6E94CF2` | `0x03E84000` | `MISC::_EXCLUDE_WEATHER_TYPE` | `(Hash weatherType) -> void` | `u64->` | — | Pure no-op stub in 1.0.2.1 (never reads args or invokes any implementation; upstream confidence `rage.tools iter1-stub`). |
| `0x1B2FD25990E7ED74` | `0x03E846A0` | `MISC::_FORCE_ENTITY_COP_BLIP_ALERT` | `(Entity p0, BOOL p1) -> void` | `h,b->` | — | 1.0.2.1 handler makes no implementation call and ignores all arguments (only acquires/releases native profiling lock). |
| `0xD7387DCE9FF752DA` | `0x03E846E0` | `MISC::_FORCE_ENTITY_COP_BLIP_SEARCH` | `(Entity p0, BOOL p1) -> void` | `h,b->` | — | 1.0.2.1 handler makes no implementation call and ignores all arguments (only acquires/releases native profiling lock). |
| `0x54FBFE5B2B6420E1` | `0x03CD1580` | `MISC::_GET_DESCRIPTOR_ID_FOR_KIND_0` | `(int p0) -> int` | `u32->u32` | — | vi-natives marks this iter2-stub (`int -> int`); 1.0.2.1 makes no impl call and executes inline zero-extending passthrough `mov eax, dword [rax]; mov qword [rcx], rax` (`u32->u32`). |
| `0x3B398BDA3DAECA3B` | `0x03CD15D0` | `MISC::_GET_DESCRIPTOR_ID_FOR_KIND_1` | `(int p0) -> int` | `u32->u32` | — | vi-natives marks this iter2-stub (`int -> int`); 1.0.2.1 makes no impl call and executes inline zero-extending passthrough `mov eax, dword [rax]; mov qword [rcx], rax` (`u32->u32`). |
| `0x03EA8FCE23FA8479` | `0x03E85780` | `MISC::_GET_GAME_BUILD_TYPE` | `() -> int` | `->i32` | — | 1.0.2.1 handler makes no implementation call, ignores all arguments, and writes hardcoded const(1) directly to [rsi+8]. |
| `0xF775795FF626DC2A` | `0x03C0C150` | `MISC::_GET_PROGRESS_DATA_OF_COMPOUND` | `(Hash compound, Any* outData) -> BOOL` | `u32,u64->b` | `0x143C2DEB0` | 1.0.2.1 handler calls impl `0x143C2DEB0`, discards its return value, and unconditionally writes hardcoded constant `1` to `[ctx+8]`. |
| `0x8F3A432BAA08CFCE` | `0x03C0C700` | `MISC::_GET_SPAWN_TIMINGS_OF_COMPOUNDS` | `(Any* p0) -> BOOL` | `u64->b` | `0x145EFBCF0` | 1.0.2.1 handler calls impl `0x145EFBCF0`, discards its return value, and unconditionally writes hardcoded constant `1` to `[ctx+8]`. |
| `0x2E89A454BD6A8373` | `0x03E828D0` | `MISC::_INSERT_POP_MULTIPLIER_SPHERE` | `(Vector3 p0, float p1, float p2, float p3, BOOL p4, BOOL p5) -> int` | `v3,f32,f32,f32,b,b->i32` | — | 1.0.2.1 handler makes no implementation call, ignores all arguments, and writes hardcoded const(0xffffffffffffffff) directly to [rsi+8]. |
| `0x128B4AF1E366DE4D` | `0x03E8BCB0` | `MISC::_IS_FRONTEND_FADING` | `() -> BOOL` | `->b` | — | 1.0.2.1 handler (73B) makes no impl call and writes hardcoded constant `0` directly to `[ctx+8]`. |
| `0x375442F85CEAD890` | `0x03C1A390` | `MISC::_REMOVE_AREA` | `(int area) -> int` | `i32->i32` | `0x141397590` | 1.0.2.1 handler calls impl `0x141397590`, discards its return value, and unconditionally writes hardcoded constant `0` to `[ctx+8]`. |
| `0x06E9466BDBC31217` | `0x03E8FC40` | `MISC::_RESET_WEATHER_OVERRIDES` | `() -> void` | `->` | — | Pure no-op stub in 1.0.2.1 (never reads args or invokes any implementation; upstream confidence `rage.tools exe-ghidra-consensus`). |
| `0x7B86339EA7F31BBC` | `0x04C148A0` | `NETWORK::NETWORK_CAN_BAIL` | `() -> int` | `->i32` | — | 1.0.2.1 handler (73B) makes no impl call and writes hardcoded constant `0` directly to `[ctx+8]`. |
| `0x8B21E109D57EED56` | `0x04C14960` | `NETWORK::NETWORK_CHECK_ACCESS_AND_ALERT_IF_FAIL` | `() -> int` | `->i32` | — | 1.0.2.1 handler (73B) makes no impl call and writes hardcoded constant `0` directly to `[ctx+8]`. |
| `0xB8623387387D86A6` | `0x04C14A70` | `NETWORK::NETWORK_GET_ENTITY_IS_NETWORKED` | `(Entity p0) -> int` | `h->i32` | — | 1.0.2.1 handler (73B) makes no impl call and writes hardcoded constant `0` directly to `[ctx+8]`. |
| `0x0A5F5B6231A09763` | `0x04C14BB0` | `NETWORK::NETWORK_GET_PLAYER_FROM_GAMER_HANDLE` | `(Any* p0) -> int` | `_->i32` | — | 1.0.2.1 handler (73B) makes no impl call and writes hardcoded constant `255` directly to `[ctx+8]`. |
| `0x9616ACA1D6EF9966` | `0x04C14CB0` | `NETWORK::NETWORK_GET_THIS_SCRIPT_IS_NETWORK_SCRIPT` | `() -> int` | `->i32` | — | 1.0.2.1 handler (73B) makes no impl call and writes hardcoded constant `0` directly to `[ctx+8]`. |
| `0x281E882D2BA347E8` | `0x04C14D00` | `NETWORK::NETWORK_HANDLE_FROM_FRIEND` | `(int p0, Any* p1) -> void` | `_,_->` | — | 1.0.2.1 handler (57B) is a pure NOOP (profiler lock/unlock only, zero impl call, all 2 arg cell(s) ignored). |
| `0x1FDEAE79B2C9F8F0` | `0x04C14EE0` | `NETWORK::NETWORK_HAS_CONTROL_OF_NETWORK_ID` | `(Entity p0) -> int` | `h->i32` | — | 1.0.2.1 handler (73B) makes no impl call and writes hardcoded constant `1` directly to `[ctx+8]`. |
| `0x19F9E54A7C32665E` | `0x04C15040` | `NETWORK::NETWORK_IS_HOST_OF_THIS_SCRIPT` | `() -> int` | `->i32` | — | 1.0.2.1 handler (73B) makes no impl call and writes hardcoded constant `1` directly to `[ctx+8]`. |
| `0x3BCD389ECE902BE9` | `0x04C15090` | `NETWORK::NETWORK_IS_IN_TUTORIAL_SESSION` | `() -> int` | `->i32` | — | 1.0.2.1 handler (73B) makes no impl call and writes hardcoded constant `0` directly to `[ctx+8]`. |
| `0x68F3A3FA45CE9514` | `0x04C15260` | `NETWORK::NETWORK_IS_SIGNED_ONLINE` | `() -> int` | `->i32` | — | 1.0.2.1 handler (73B) makes no impl call and writes hardcoded constant `0` directly to `[ctx+8]`. |
| `0xD050042F598F4C99` | `0x04C152B0` | `NETWORK::NETWORK_REQUEST_CONTROL_OF_NETWORK_ID` | `(Entity p0) -> void` | `h->` | — | 1.0.2.1 handler (57B) is a pure NOOP (profiler lock/unlock only, zero impl call, all 2 arg cell(s) ignored). |
| `0x446FC7298C97197C` | `0x04C15EC0` | `NETWORK::NETWORK_UNREGISTER_NETWORKED_ENTITY` | `(Entity p0) -> void` | `h->` | — | 1.0.2.1 handler (57B) is a pure NOOP (profiler lock/unlock only, zero impl call, all 2 arg cell(s) ignored). |
| `0x47D536F28EAECA0B` | `0x04C16250` | `NETWORK::REMOVE_ALL_STICKY_BOMBS_FROM_ENTITY` | `(Any p0, Any p1) -> void` | `_,_->` | — | 1.0.2.1 handler (57B) is a pure NOOP (profiler lock/unlock only, zero impl call, all 2 arg cell(s) ignored). |
| `0x77059C371FA17E57` | `0x04C16F00` | `NETWORK::SET_NETWORK_ID_EXISTS_ON_ALL_MACHINES` | `(Entity p0, BOOL p1) -> void` | `h,_->` | — | 1.0.2.1 handler (57B) is a pure NOOP (profiler lock/unlock only, zero impl call, all 3 arg cell(s) ignored). |
| `0x6DB0EED6AECC307E` | `0x04C12540` | `NETWORK::_CAN_ACCESS_MULTIPLAYER` | `() -> BOOL` | `->b` | — | 1.0.2.1 handler (73B) makes no impl call and writes hardcoded constant `0` directly to `[ctx+8]`. |
| `0xF4E94F908573B33D` | `0x04C13550` | `NETWORK::_GET_LOCAL_ID_OF_REPLICATED_OBJECT` | `(Any p0) -> int` | `_->i32` | — | 1.0.2.1 handler (73B) makes no impl call and writes hardcoded constant `0` directly to `[ctx+8]`. |
| `0x3DF2532E5ACD9A72` | `0x03C0BFE0` | `NETWORK::_GET_PHYSICAL_ENTITY_OWNER_PLAYER` | `(Entity p0) -> Player` | `h->i32` | — | 1.0.2.1 handler (73B) makes no impl call and writes hardcoded constant `255` directly to `[ctx+8]`. |
| `0x3B2296A3689A826F` | `0x04C13E90` | `NETWORK::_HAS_CONTROL_OF_REPLICATED_OBJECT` | `(Any p0) -> BOOL` | `_->b` | — | 1.0.2.1 handler (73B) makes no impl call and writes hardcoded constant `1` directly to `[ctx+8]`. |
| `0x92C37C7C312577E2` | `0x04C14390` | `NETWORK::_IS_REPLICATED_OBJECT_LOCAL` | `(Any p0) -> BOOL` | `_->b` | — | 1.0.2.1 handler (73B) makes no impl call and writes hardcoded constant `1` directly to `[ctx+8]`. |
| `0x217B4D9EE3A7E6BB` | `0x04C143E0` | `NETWORK::_IS_REPLICATED_OBJECT_REGISTERED` | `(Any p0) -> BOOL` | `_->b` | — | 1.0.2.1 handler (73B) makes no impl call and writes hardcoded constant `0` directly to `[ctx+8]`. |
| `0xE469432E8083F500` | `0x04C14A10` | `NETWORK::_NETWORK_GET_DISPLAY_NAME_FROM_HANDLE` | `(Any* gamerHandle, Any* outName) -> int` | `u64,u64->i32` | `0x144C1DF70` | 1.0.2.1 handler calls impl `0x144C1DF70`, discards its return value, and unconditionally writes hardcoded constant `0` to `[ctx+8]`. |
| `0xBC36A7C1593F878B` | `0x04C14AC0` | `NETWORK::_NETWORK_GET_ENTITY_OWNER` | `(Entity p0) -> int` | `h->i32` | — | 1.0.2.1 handler (73B) makes no impl call and writes hardcoded constant `255` directly to `[ctx+8]`. |
| `0xFABC43C22287F902` | `0x04C14B10` | `NETWORK::_NETWORK_GET_FRIEND_COUNT` | `() -> int` | `->i32` | — | 1.0.2.1 handler (73B) makes no impl call and writes hardcoded constant `0` directly to `[ctx+8]`. |
| `0xB84489C0821288C7` | `0x04C15430` | `NETWORK::_NETWORK_SET_REPLICATED_OBJECT_FLAGS` | `(Any p0, BOOL flag1, BOOL flag2) -> void` | `_,_,_->` | — | 1.0.2.1 handler (57B) is a pure NOOP (profiler lock/unlock only, zero impl call, all 3 arg cell(s) ignored). |
| `0x0A928622DD3031B6` | `0x04C16E00` | `NETWORK::_SET_LOCAL_PED_NETWORK_VISIBLE` | `(Ped p0, BOOL p1) -> void` | `h,_->` | — | 1.0.2.1 handler (57B) is a pure NOOP (profiler lock/unlock only, zero impl call, all 3 arg cell(s) ignored). |
| `0xE62A9E552D9C4407` | `0x04C180E0` | `NETWORK::_UNREGISTER_REPLICATED_OBJECT` | `(Any p0) -> void` | `_->` | — | 1.0.2.1 handler (57B) is a pure NOOP (profiler lock/unlock only, zero impl call, all 1 arg cell(s) ignored). |
| `0xE37599FCCF24AC1C` | `0x04A7E3F0` | `OBJECT::_ADD_OBJECT_CLEANUP_HANDLE` | `(Any p0) -> void` | `->` | — | Pure void NOOP in 1.0.2.1: stub acquires/releases profiler lock (0x140004B40 -> 0x144D9DAB0) and calls NO implementation (scripts pass 1 arg cell(s)). |
| `0x7ACB8F8EAA69A1D7` | `0x04C130D0` | `OBJECT::_FORCE_PICKUP_ROTATE_FACE_UP` | `() -> void` | `->` | — | Pure void NOOP in 1.0.2.1: stub acquires/releases profiler lock (0x140004B40 -> 0x144D9DAB0) and calls NO implementation (scripts pass 0 arg cell(s)). |
| `0x2F6158CF3B9BB53C` | `0x03CD7050` | `OBJECT::_SET_ENABLE_EXTRA_OBJECT_FLAGS` | `(BOOL p0) -> int` | `b->const(1)` | `0x143CDDF20` | Calls impl 0x143CDDF20, ignores return register, and unconditionally writes hardcoded 1 (mov qword ptr [rax], 1) to [rsi+8] (vi-natives declares -> int). |
| `0xD81D48E75A8E2B98` | `0x04BD2520` | `PAD::IS_USING_KEYBOARD_AND_MOUSE` | `(int p0) -> int` | `->i32` | — | Stub calls NO implementation in 1.0.2.1 (ignores 1 script arg cell(s)); writes hardcoded 0 to [rsi+8]. |
| `0x2083D368D7ACC242` | `0x0445F570` | `PATH::GET_VEHICLE_NODE_IS_SWITCHED_OFF` | `(int p0) -> int` | `->i32` | — | Stub calls NO implementation in 1.0.2.1 (scripts pass 1 cells); writes hardcoded 0 to [rsi+8]. |
| `0x95CCFF1AC6674ED8` | `0x04BCFC10` | `PED::IS_PED_AIMING_FROM_COVER` | `(Ped p0) -> int` | `h->u64` | — | [noop_stub] Pure NOOP stub in 1.0.2.1 (no implementation callee; profiler enter/exit only, unconditionally writes constant 0 to [ctx+8]). Upstream vi-natives confidence: `corroborated`. [const_return] Writes hardcoded constant `0` to return slot `[ctx+8]` (upstream declares `int`). |
| `0x72E5B1FD17513080` | `0x044C0570` | `PED::IS_PED_BEING_HOGTIED` | `(Ped p0) -> int` | `h->u64` | — | [noop_stub] Pure NOOP stub in 1.0.2.1 (no implementation callee; profiler enter/exit only, resolves ped/entity handle via 0x14526E340 then discards it, unconditionally writes constant 0 to [ctx+8]). Upstream vi-natives confidence: `rage.tools model-verified-medium`. [const_return] Writes hardcoded constant `0` to return slot `[ctx+8]` (upstream declares `int`). |
| `0xD694CD2B5ED980B4` | `0x04BD0190` | `PED::IS_PED_DUCKING` | `(Ped p0) -> int` | `h->u64` | — | [noop_stub] Pure NOOP stub in 1.0.2.1 (no implementation callee; profiler enter/exit only, resolves ped/entity handle via 0x14526E340 then discards it, unconditionally writes constant 0 to [ctx+8]). Upstream vi-natives confidence: `rage.tools model-verified-medium`. [const_return] Writes hardcoded constant `0` to return slot `[ctx+8]` (upstream declares `int`). |
| `0xC81A652A609A243A` | `0x04BD06E0` | `PED::IS_PED_GOING_INTO_COVER` | `(Ped p0) -> int` | `h->u64` | — | [noop_stub] Pure NOOP stub in 1.0.2.1 (no implementation callee; profiler enter/exit only, resolves ped/entity handle via 0x14526E340 then discards it, unconditionally writes constant 0 to [ctx+8]). Upstream vi-natives confidence: `corroborated`. [const_return] Writes hardcoded constant `0` to return slot `[ctx+8]` (upstream declares `int`). |
| `0x6210BAEAC5E57E0E` | `0x04BD44D0` | `PED::REMOVE_PED_PREFERRED_COVER_SET` | `(Ped p0) -> void` | `h->` | — | [noop_stub] Pure NOOP stub in 1.0.2.1 (no implementation callee; profiler enter/exit only, resolves ped/entity handle via 0x14526E340 then discards it). Upstream vi-natives confidence: `rage.tools exe-behaviour+list-medium`. |
| `0x67DFC8F39FF4422D` | `0x04BD4980` | `PED::REQUEST_PED_VISIBILITY_TRACKING` | `(Ped p0) -> void` | `h->` | — | [noop_stub] Pure NOOP stub in 1.0.2.1 (no implementation callee; profiler enter/exit only, resolves ped/entity handle via 0x14526E340 then discards it). Upstream vi-natives confidence: `rage.tools model-verified-medium`. |
| `0x6D678B0C53CF4581` | `0x04BDA240` | `PED::SET_PED_PATH_CLIMB_COST_MODIFIER` | `(Ped p0, float p1) -> void` | `h,f32->` | — | [noop_stub] Pure NOOP stub in 1.0.2.1 (no implementation callee; profiler enter/exit only, resolves ped/entity handle via 0x14526E340 then discards it). Upstream vi-natives confidence: `rage.tools model-verified-medium`. |
| `0x58A512C26B26B40E` | `0x04BDA400` | `PED::SET_PED_PLAYS_HEAD_ON_HORN_ANIM_WHEN_DIES_IN_VEHICLE` | `(Ped p0, BOOL p1) -> void` | `h,b->` | — | [noop_stub] Pure NOOP stub in 1.0.2.1 (no implementation callee; profiler enter/exit only, resolves ped/entity handle via 0x14526E340 then discards it). Upstream vi-natives confidence: `corroborated`. |
| `0xF84ACFE64AB7A1B6` | `0x04BDAB50` | `PED::SET_PED_WETNESS_ENABLED_THIS_FRAME` | `(Ped ped) -> void` | `h->` | — | [noop_stub] Pure NOOP stub in 1.0.2.1 (no implementation callee; profiler enter/exit only, resolves ped/entity handle via 0x14526E340 then discards it). Upstream vi-natives confidence: `verified-medium`. |
| `0x439346CDFF90167A` | `0x04BC64B0` | `PED::_ADD_PED_STAY_OUT_AREA` | `(Ped p0, int p1) -> int` | `h,i32->u64` | `0x144BEF7A0` | [const_return] Calls impl 0x144BEF7A0 then discards return and writes hardcoded constant `0` to `[ctx+8]` (upstream declares `int`). |
| `0x84CC840F164E97AD` | `0x04BC6530` | `PED::_ADD_PED_STAY_OUT_VOLUME` | `(Ped p0, Volume p1) -> int` | `h,i32->u64` | `0x145B6C7B0` | [const_return] Calls impl 0x145B6C7B0 then discards return and writes hardcoded constant `0` to `[ctx+8]` (upstream declares `int`). |
| `0x4B0F7F64F0F68A14` | `0x04BCF950` | `PED::_IS_LANDING` | `(Ped p0) -> BOOL` | `h->u64` | — | [noop_stub] Pure NOOP stub in 1.0.2.1 (no implementation callee; profiler enter/exit only, resolves ped/entity handle via 0x14526E340 then discards it, unconditionally writes constant 0 to [ctx+8]). Upstream vi-natives confidence: `rage.tools iter2-stub`. [const_return] Writes hardcoded constant `0` to return slot `[ctx+8]` (upstream declares `BOOL`). |
| `0x0A8FE2EB4F79373F` | `0x04BCFFC0` | `PED::_IS_PED_COWERING` | `(Ped p0) -> int` | `h->u64` | — | [noop_stub] Pure NOOP stub in 1.0.2.1 (no implementation callee; profiler enter/exit only, resolves ped/entity handle via 0x14526E340 then discards it, unconditionally writes constant 0 to [ctx+8]). Upstream vi-natives confidence: `rage.tools listing-guess`. [const_return] Writes hardcoded constant `0` to return slot `[ctx+8]` (upstream declares `int`). |
| `0x72E02A6409A77DFF` | `0x04BD7310` | `PED::_SET_INTENSITY_OF_PED_REACTION` | `(Ped p0, float p1) -> void` | `h,f32->` | — | [noop_stub] Pure NOOP stub in 1.0.2.1 (no implementation callee; profiler enter/exit only, resolves ped/entity handle via 0x14526E340 then discards it). Upstream vi-natives confidence: `rage.tools iter2-stub`. |
| `0xCE0D593AE3BF0383` | `0x04504B30` | `PLAYER::_REGISTER_GENERIC_MODEL_ACTIVE` | `(Hash p0) -> void` | `u32->` | — | [noop_stub] Pure NOOP stub in 1.0.2.1 (no implementation callee; profiler enter/exit only). Upstream vi-natives confidence: `rage.tools r1-stub`. |
| `0x52BAA7CC38F38D5B` | `0x04505370` | `PLAYER::_RELAY_TRACKED_STATE_CHANGE` | `(int p0) -> void` | `i32->` | — | [noop_stub] Pure NOOP stub in 1.0.2.1 (no implementation callee; profiler enter/exit only). Upstream vi-natives confidence: `rage.tools iter2-stub`. |
| `0x9C50EA5369F459D8` | `0x04C162D0` | `PLAYER::_REMOVE_LOCAL_PLAYER_CONTROL_OVERRIDE` | `(Player player) -> void` | `i32->` | — | [noop_stub] Pure NOOP stub in 1.0.2.1 (no implementation callee; profiler enter/exit only). Upstream vi-natives confidence: `rage.tools exe-ghidra-consensus`. |
| `0x6C70E4773327B89A` | `0x04C16E40` | `PLAYER::_SET_LOCAL_PLAYER_CONTROL_OVERRIDE` | `(Player player, BOOL toggle) -> void` | `i32,b->` | — | [noop_stub] Pure NOOP stub in 1.0.2.1 (no implementation callee; profiler enter/exit only). Upstream vi-natives confidence: `rage.tools exe-ghidra-consensus`. |
| `0x0550D1281090D5CA` | `0x04A971F0` | `PLAYER::_WAS_PLAYER_SPEAKING` | `(Player p0) -> BOOL` | `i32->b` | — | 1.0.2.1 handler makes no impl call, ignores all arguments, and writes hardcoded const(0) directly to [rsi+8]. |
| `0x3C60D2EF44883225` | `0x04BD3720` | `POPULATION::_POPULATION_GET_PLACED_PERSCHAR_STATE` | `() -> int` | `->i32` | — | Stub calls NO implementation in 1.0.2.1 (scripts pass 0 cells); writes hardcoded 0 to [rsi+8]. |
| `0xA8A34E5AC8A36D95` | `0x04C17AD0` | `SCRIPT::_SET_GAME_MODE_UI_STATE` | `(Any p0, BOOL p1) -> void` | `u64,b->` | — | 1.0.2.1 handler makes no implementation call and ignores all arguments (only acquires/releases native profiling lock). |
| `0xDC67136955DC0E13` | `0x04467D60` | `SCRIPT::_TAG_INIT` | `(Any p0) -> void` | `_->` | — | 1.0.2.1 handler (57B) is a pure NOOP (profiler lock/unlock only, zero impl call, all 1 arg cell(s) ignored). |
| `0xD718021CFCC036E7` | `0x0445D690` | `STATS::_FENCE_STOLEN_VEHICLES_METRIC` | `(int p0) -> void` | `->` | — | Pure void NOOP in 1.0.2.1: stub acquires/releases profiler lock (0x140004B40 -> 0x144D9DAB0) and calls NO implementation (scripts pass 1 arg cell(s)). |
| `0x22844F89B113115E` | `0x04464980` | `STATS::_STAT_SET_GOAL_CONTEXT_ACTIVE` | `(BOOL p0) -> void` | `->` | — | Pure void NOOP in 1.0.2.1: stub acquires/releases profiler lock (0x140004B40 -> 0x144D9DAB0) and calls NO implementation (scripts pass 1 arg cell(s)). |
| `0xBA0129776F5F60C5` | `0x044C0500` | `TASK::IS_PED_BEING_ARRESTED` | `(Ped p0) -> int` | `h->i32` | — | 1.0.2.1 handler (107B) makes no impl call and writes hardcoded constant `0` directly to `[ctx+8]`. |
| `0x32EE013EC1515AEE` | `0x044C2BC0` | `TASK::SET_COVER_TASK_TARGET` | `(Any p0, Any p1, Any p2, Any p3, Any p4, Any p5, Any p6, Any p7) -> void` | `_,_,_,_,_,_,_,_->` | — | 1.0.2.1 handler (57B) is a pure NOOP (profiler lock/unlock only, zero impl call, all 8 arg cell(s) ignored). |
| `0x460F48B9BFB5A556` | `0x044C2E30` | `TASK::SET_DRIVE_TASK_MAX_CRUISE_SPEED` | `(Ped p0, float p1) -> void` | `->` | — | Effective NOOP in 1.0.2.1: stub resolves 16B handle via CPed* resolve (0x14526E340), ignores remaining slot(s) (scripts pass 3 cells), discards the pointer, and exits without calling any implementation. |
| `0x4C72E4F5B7D3662F` | `0x044C7610` | `TASK::TASK_MELEE` | `(Any p0) -> int` | `u64->i32` | `0x1444E1560` | 1.0.2.1 handler calls impl `0x1444E1560`, discards its return value, and unconditionally writes hardcoded constant `1` to `[ctx+8]`. p0 (`Any p0` @ +0x0) resolved via x64 disassembly to concrete `u64`. |
| `0x883D8E165F579543` | `0x049531E0` | `TASK::_IS_ANIM_ITEM_DEBUG_ENABLED` | `() -> BOOL` | `->b` | — | 1.0.2.1 handler makes no implementation call, ignores all arguments, and writes hardcoded const(0) directly to [rsi+8]. |
| `0x883D8E175F579543` | `0x04952B60` | `TASK::_IS_ANIM_ITEM_DEBUG_OVERRIDE_ACTIVE` | `() -> BOOL` | `->b` | — | 1.0.2.1 handler makes no implementation call, ignores all arguments, and writes hardcoded const(0) directly to [rsi+8]. |
| `0x2EBDAACF261592AA` | `0x04952DB0` | `TASK::_MARK_ANIM_ITEM_USED` | `(int p0, Vector3 p1) -> int` | `i32,v3->i32` | `0x145820430` | 1.0.2.1 handler calls impl `0x145820430`, discards its return value, and unconditionally writes hardcoded constant `1` to `[ctx+8]`. |
| `0x883D8E185F579543` | `0x04953210` | `TASK::_SHOULD_USE_ANIM_ITEM_DATABASE` | `() -> BOOL` | `->b` | — | 1.0.2.1 handler makes no implementation call, ignores all arguments, and writes hardcoded const(1) directly to [rsi+8]. |
| `0x2A6CF278FD7300BD` | `0x04A80750` | `VEHICLE::DETACH_VEHICLE_FROM_ANY_TOW_TRUCK` | `(Any p0, Any p1) -> int` | `->i32` | — | Stub calls NO implementation in 1.0.2.1 (scripts pass 2 cells); writes hardcoded 0 to [rsi+8]. |
| `0x178990082BD779FC` | `0x04A8EFB0` | `VEHICLE::SET_DISABLE_RANDOM_TRAINS_THIS_FRAME` | `(BOOL p0) -> void` | `->` | — | Stub calls NO implementation in 1.0.2.1 (scripts pass 1 cells); returns void immediately. |
| `0x56B70723DC7E6882` | `0x04A92EF0` | `VEHICLE::SET_VEHICLE_DOORS_LOCKED_FOR_ALL_PLAYERS` | `(Vehicle p0, BOOL p1) -> void` | `->` | — | Stub calls NO implementation in 1.0.2.1 (scripts pass 3 cells); returns void immediately. |
| `0x047290F0CA65715E` | `0x04A92FA0` | `VEHICLE::SET_VEHICLE_DOORS_LOCKED_FOR_PLAYER` | `(Any p0, Any p1, Any p2, BOOL p3) -> void` | `->` | — | Stub calls NO implementation in 1.0.2.1 (scripts pass 4 cells); returns void immediately. |
| `0xB355AA74DF65D1B5` | `0x04A94B50` | `VEHICLE::SET_VEHICLE_TURNS_TO_FACE_COORD` | `(Vehicle p0, Any p1, Any p2) -> void` | `h->` | `0x143C29630` | Stub reads ONLY 16B handle [rax] (ignores p1/p2 of 4 script cells) and impl 0x143C29630 only resolves handle via 0x140D35050 then returns immediately (effective no-op in 1.0.2.1). |
| `0x0F6BB7512E461A16` | `0x04A83BA0` | `VEHICLE::_GET_IS_VEHICLE_STUCK` | `(Vehicle p0) -> BOOL` | `->b` | — | Stub calls NO implementation in 1.0.2.1 (scripts pass 2 cells); writes hardcoded 0 to [rsi+8]. |
| `0x51891F834418971C` | `0x04A801A0` | `VOLUME::_CREATE_SPEED_VOLUME` | `(Any p0, Vector3 p1, Vector3 p2, Vector3 p3, Any p4, Any p5, Any p6, BOOL p7, BOOL p8) -> Volume` | `_,v3,v3,v3,_,_,_,_,_->i32` | `0x1422106E0` | 1.0.2.1 handler calls impl `0x1422106E0`, discards its return value, and unconditionally writes hardcoded constant `-1` to `[ctx+8]`. Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x0 (Any p0), +0x8 (Vector3 p1), +0x10, +0x18 (Vector3 p2), +0x20, +0x28 (Vector3 p3), +0x30, +0x38 (Any p4), +0x40 (Any p5), +0x48 (Any p6), +0x50 (BOOL p7), +0x58 (BOOL p8). |

### `skipped_internal_slot` — Skipped Internal Parameter Slot (68)

| Hash | RVA | Native | Upstream Signature | Verified x64 Signature | Impl VA | Evidence |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `0x433592D1FAC6828F` | `0x03182750` | `ANIMSCRIPT::_ANIMSCRIPT_APPLY_ENTITY_ANIM_PARAM` | `(Hash p0, Any p1, Any p2, Any p3, Any p4, BOOL p5, Any* p6) -> BOOL` | `u32,u64,_,u64,_,_,u64->b` | `0x144F950D0` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x10 (Any p2), +0x20 (Any p4), +0x28 (BOOL p5). p1 (`Any p1` @ +0x8) resolved via x64 disassembly to concrete `u64`. p3 (`Any p3` @ +0x18) resolved via x64 disassembly to concrete `u64`. |
| `0xACCB24C8CE258313` | `0x03C057C0` | `ENTITY::APPLY_FORCE_TO_ENTITY_CENTER_OF_MASS` | `(Entity p0, int p1, Vector3 p2, BOOL p3, BOOL p4, BOOL p5, BOOL p6) -> void` | `h,i32,v3,u64,b,b,b->` | `0x143C37270` | Stub never reads internal arg slot(s) +0x28..+0x30 (dead legacy parameter(s)); callers must still push padding cell(s) so subsequent offsets align (total 9 cells). |
| `0x1490BD4CB4A1F498` | `0x03C14BC0` | `ENTITY::_SET_ENTITY_RENDER_TARGETS` | `(Entity p0, Any* p1, Any* p2, Any* p3, Any* p4, int p5, BOOL p6, BOOL p7) -> void` | `h,u64,u64,u64,u64,i32,b,b->` | `0x143C24720` | [skipped_internal_slot] Middle parameter slot(s) unread/skipped by 1.0.2.1 x64 stub: p2(Any*)@+0x18. |
| `0x17B3E5EBDB922FB6` | `0x044BE350` | `EVENT::_FIRE_GAME_EVENT_WITH_PARAMS` | `(Hash p0, int p1, Entity p2, Any p3, int p4, Any* p5, int p6, BOOL p7, BOOL p8, Entity p9, int p10) -> void` | `u32,_,h,_,i32,u64,i32,_,b,h,i32->` | `0x1444F6650` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x8 (int p1), +0x20 (Any p3), +0x40 (BOOL p7). |
| `0x863676D6BA6A670A` | `0x03C114D0` | `GRAPHICS::REMOVE_PARTICLE_FX` | `(int ptfxHandle, BOOL unused) -> void` | `i32->` | `0x143C296C0` | Stub ignores trailing cell(s) (reads 1/2 script cells) -> calls impl 0x143C296C0. Legacy argument slot(s) unread/ignored by 1.0.2.1 x64 stub: 0x8. |
| `0x9E39EF33DC678603` | `0x03C18070` | `GRAPHICS::SET_PARTICLE_FX_LOOPED_COLOUR` | `(int p0, float p1, float p2, float p3, BOOL p4) -> void` | `i32,f32,f32,f32->` | `0x143C21A40` | Stub ignores trailing cell(s) (reads 4/5 script cells) -> calls impl 0x143C21A40. Legacy argument slot(s) unread/ignored by 1.0.2.1 x64 stub: 0x20. |
| `0x4F05327FC98B0C76` | `0x03C18130` | `GRAPHICS::SET_PARTICLE_FX_LOOPED_EVOLUTION` | `(int p0, int p1, float p2, BOOL p3) -> void` | `i32,i32,f32->` | `0x143C21A10` | Stub ignores trailing cell(s) (reads 3/4 script cells) -> calls impl 0x143C21A10. Legacy argument slot(s) unread/ignored by 1.0.2.1 x64 stub: 0x18. |
| `0xF774ECC4DD68F0C5` | `0x03C17540` | `GRAPHICS::STOP_PARTICLE_FX_LOOPED` | `(int p0, BOOL p1) -> void` | `i32->` | `0x143C22590` | Stub ignores trailing cell(s) (reads 1/2 script cells) -> calls impl 0x143C22590. Legacy argument slot(s) unread/ignored by 1.0.2.1 x64 stub: 0x8. |
| `0x8A54239508F7D679` | `0x03C042F0` | `GRAPHICS::_ADD_BLOOD_POOL_AT_COORDS_WITH_PARAMS` | `(Vector3 p0, float p1, float p2, float p3, BOOL p4, float p5, BOOL p6) -> void` | `v3,f32,f32,f32,b,f32,b->` | `0x143C394E0` | Stub skips leading/middle cell(s) +0x28(BOOL p4), +0x30(float p5) -> calls impl 0x143C394E0. |
| `0xB1E7B22CB8441C23` | `0x03C181D0` | `GRAPHICS::_SET_PARTICLE_FX_LOOPED_INSTANCE_DATA` | `(int p0, BOOL p1, BOOL p2, Vector3 p3, int p4, Any p5) -> void` | `i32,b,b,v3,i32->` | `0x143C219D0` | Stub ignores trailing cell(s) (reads 6/7 script cells) -> calls impl 0x143C219D0. Legacy argument slot(s) unread/ignored by 1.0.2.1 x64 stub: 0x30. |
| `0x5AABB75840D3E886` | `0x03C15B10` | `GRAPHICS::_SET_PINNED_MAP_ENTITY_RENDER_TARGETS` | `(int p0, Any* p1, Any* p2, Any* p3, Any* p4, int p5, BOOL p6, BOOL p7) -> void` | `i32,u64,u64,u64,u64,i32,b,b->` | `0x143C246E0` | Stub skips leading/middle cell(s) +0x10(Any* p2) -> calls impl 0x143C246E0. |
| `0x98DF1D7AC33CD18C` | `0x03C16E50` | `GRAPHICS::_START_PTFX_LOOPED_AT_COORD` | `(int p0, Vector3 p1, Vector3 p2, float p3, BOOL p4, BOOL p5, BOOL p6, BOOL p7, int p8) -> int` | `i32,v3,v3,f32,b,b,b,b,i32->i32` | `0x143C230B0` | Stub skips leading/middle cell(s) +0x48(BOOL p7) -> calls impl 0x143C230B0. Legacy argument slot(s) unread/ignored by 1.0.2.1 x64 stub: 0x48. |
| `0x5841BD5608DDAE5F` | `0x03C16FD0` | `GRAPHICS::_START_PTFX_LOOPED_ON_ENTITY` | `(int p0, Entity p1, Vector3 p2, Vector3 p3, float p4, BOOL p5, BOOL p6, BOOL p7, BOOL p8, int p9) -> int` | `i32,h,v3,v3,f32,b,b,b,b,i32->i32` | `0x143C22E40` | Stub skips leading/middle cell(s) +0x58(BOOL p8) -> calls impl 0x143C22E40. Legacy argument slot(s) unread/ignored by 1.0.2.1 x64 stub: 0x58. |
| `0x4F8D9BFB6F7973B3` | `0x03C16F00` | `GRAPHICS::_START_PTFX_LOOPED_ON_ENTITY_BONE` | `(int p0, Entity p1, int p2, Vector3 p3, Vector3 p4, float p5, BOOL p6, BOOL p7, BOOL p8, BOOL p9, int p10) -> int` | `i32,h,i32,v3,v3,f32,b,b,b,b,i32->i32` | `0x143C23010` | Stub skips leading/middle cell(s) +0x60(BOOL p9) -> calls impl 0x143C23010. Legacy argument slot(s) unread/ignored by 1.0.2.1 x64 stub: 0x60. |
| `0x10C356DB91BC37FE` | `0x03E87490` | `LAW::_GET_RECOGNITION_BY_LAW_OF_PED_WITH_OUTFIT` | `(Ped ped, int outfitHandle, Hash lawFaction, BOOL incidentActive, Any unused, BOOL p5, BOOL p6) -> int` | `h,i32,u32,b,b,b->u32` | `0x143EB0150` | Stub skips internal arg cell(s) +0x28 (p4: Any unused) while reading later cells up to +0x38 (scripts pass 8 cells). |
| `0x13862361F7FDA81F` | `0x03E871C0` | `LAW::_GET_RECOGNITION_STATE_FOR_PED_APPEARANCE` | `(Ped ped, int lawFaction, BOOL incidentActive, BOOL unused, BOOL p4, BOOL p5) -> int` | `h,i32,b,b,b->u32` | `0x143EB0310` | Stub skips internal arg cell(s) +0x20 (p3: BOOL unused) while reading later cells up to +0x30 (scripts pass 7 cells). |
| `0xB436A07F7A99227E` | `0x03E87270` | `LAW::_GET_RECOGNITION_STATE_FOR_PED_IDENTITY` | `(Ped p0, int lawFaction, BOOL incidentActive, BOOL p3, BOOL p4, BOOL p5) -> int` | `h,i32,b,b,b->u32` | `0x143EB02F0` | Stub skips internal arg cell(s) +0x20 (p3: BOOL p3) while reading later cells up to +0x30 (scripts pass 7 cells). |
| `0x030E16E5AB6D70F9` | `0x03E87320` | `LAW::_GET_RECOGNITION_STATE_FOR_PED_VEHICLE` | `(Ped p0, int lawFaction, BOOL incidentActive, BOOL p3, BOOL p4, BOOL p5) -> int` | `h,i32,b,b,b->u32` | `0x143EB02D0` | Stub skips internal arg cell(s) +0x20 (p3: BOOL p3) while reading later cells up to +0x30 (scripts pass 7 cells). |
| `0x6D33F1CC8C1FB6A6` | `0x03E873D0` | `LAW::_GET_RECOGNITION_STATE_FOR_PED_WITH_OUTFIT_BY_LAW` | `(Ped ped, int outfitCollection, int lawFaction, BOOL incidentActive, Any p4, BOOL p5, BOOL p6) -> int` | `h,i32,i32,b,b,b->u32` | `0x143EB0210` | Stub skips internal arg cell(s) +0x28 (p4: Any p4) while reading later cells up to +0x38 (scripts pass 8 cells). |
| `0xC89881405AB31556` | `0x03E87550` | `LAW::_GET_RECOGNITION_VALUE_FOR_PED_KIT` | `(Ped ped, int kit, int lawFaction, BOOL incidentActive, BOOL p4, BOOL p5, BOOL p6) -> float` | `h,i32,i32,b,b,b->f32` | `0x143EB0070` | Stub skips internal arg cell(s) +0x28 (p4: BOOL p4) while reading later cells up to +0x38 (scripts pass 8 cells). |
| `0x5A3B2836F385DD76` | `0x044CB4D0` | `MAP::_TRIGGER_SONAR_BLIP_ON_ENTITY` | `(Hash p0, Entity p1, float p2) -> void` | `u32,h,f32->` | `0x1444D4230` | 1.0.2.1 stub never reads p0 (`Hash p0` @ +0x0), p2 (`float p2` @ +0x18) even though scripts pass 4 arg cells. Stub skips leading/middle cell(s) +0x0(Hash p0); ignores trailing cell(s) (reads 3/4 script cells) -> calls impl 0x1444D4230. |
| `0xC362C39E29C959CE` | `0x03C18EB0` | `MISC::_FIND_BEST_RESPAWN_POINT_ASYNC` | `(int p0, float radius, int p2, Vector3 coords, int kind, Any p5, Any typeHandle) -> Any` | `i32,f32,i32,v3,_,u64,i32->u64` | `0x145BD02C0` | Return (`Any`) resolved via x64 disassembly to concrete `u64`. Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x28 (int kind). p5 (`Any p5` @ +0x30) resolved via x64 disassembly to concrete `u64`. p6 (`Any typeHandle` @ +0x38) resolved via x64 disassembly to concrete `u32`. |
| `0x316D9E331851B805` | `0x044CAD90` | `MISC::_TELEMETRY_FAST_TRAVEL` | `(Hash p0, Hash p1) -> void` | `_,u32->` | `0x1444D4850` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x0 (Hash p0). |
| `0x8B0CFD21E25B51C4` | `0x03E92D90` | `MISC::_TRY_GET_MATCHING_DISPLAY_MEDIA_WITH_FILTER` | `(Any p0, Any p1, Any p2, Hash p3, int p4, Any p5, Any* p6, BOOL p7) -> BOOL` | `u64,u64,_,u32,i32,i32,u64,b->b` | `0x143E94670` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x10 (Any p2). p0 (`Any p0` @ +0x0) resolved via x64 disassembly to concrete `u64`. p1 (`Any p1` @ +0x8) resolved via x64 disassembly to concrete `u64`. |
| `0x2EFDEBB5CEDC5AA1` | `0x04C12940` | `MOBILE::_CREATE_MOBILE_PHONE_FOR_PED` | `(Entity p0, BOOL p1, int p2, float p3, BOOL p4, Any p5, BOOL p6) -> void` | `h,_,i32,f32,b,u64,b->` | `0x144C22140` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x10 (BOOL p1). p5 (`Any p5` @ +0x30) resolved via x64 disassembly to concrete `u64`. |
| `0x938C494CC7714D47` | `0x04C14DB0` | `NETWORK::NETWORK_HANDLE_FROM_PLAYER` | `(Any p0, Any* p1) -> void` | `_,u64->` | `0x144C1DEB0` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x0 (Any p0). |
| `0x557C530415DC3B61` | `0x04C15360` | `NETWORK::NETWORK_RESURRECT_LOCAL_PLAYER` | `(Vector3 p0, float p1, int p2, BOOL p3, Entity p4, BOOL p5) -> void` | `v3,f32,i32,_,h,b->` | `0x144C1DAD0` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x20 (BOOL p3). |
| `0x5FC24D5E36ADEC2C` | `0x04C148F0` | `NETWORK::_NETWORK_CAN_USE_ONLINE_PRIVILEGE` | `(BOOL p0, Any* p1, int p2) -> BOOL` | `_,u64,i32->b` | `0x144C1DFF0` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x0 (BOOL p0). |
| `0xDD0A6164C4CC9BD9` | `0x04C161B0` | `NETWORK::_REGISTER_REPLICATED_OBJECT_ASYNC` | `(Any p0, Hash p1, Any p2, Any p3, int p4) -> Any` | `_,_,_,u64,i32->u64` | `0x144C1CD20` | Return (`Any`) resolved via x64 disassembly to concrete `u64`. Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x0 (Any p0), +0x8 (Hash p1), +0x10 (Any p2). p3 (`Any p3` @ +0x18) resolved via x64 disassembly to concrete `u64`. |
| `0x91AFD0A5032A371F` | `0x04BC62D0` | `PATH::ADD_NAVMESH_BLOCKING_OBJECT` | `(Vector3 p0, Vector3 p1, float p2, BOOL p3, int p4) -> int` | `v3,v3,f32,u64,i32->i32` | `0x145E8F620` | Stub never reads internal arg slot(s) +0x28..+0x30 (dead legacy parameter(s)); callers must still push padding cell(s) so subsequent offsets align (total 7 cells). |
| `0x5A8F016DECD0AD44` | `0x0445DB60` | `PATH::GET_CLOSEST_ROAD` | `(Vector3 p0, float p1, BOOL p2, Vector3* p3, Any* p4, Any* p5, Entity p6, BOOL p7) -> BOOL` | `v3,u64,u64,u64,u64,u64,h->b` | `0x144485E80` | Stub never reads internal arg slot(s) +0x10..+0x20 (dead legacy parameter(s)); callers must still push padding cell(s) so subsequent offsets align (total 9 cells). Stub only unpacks 9 cell(s), ignoring 1 trailing cell(s) passed by scripts (handlers.tsv=10 cells, vi-natives=10 cells). |
| `0xBF48C5826C1F247B` | `0x0445E9E0` | `PATH::GET_RANDOM_VEHICLE_NODE` | `(Vector3 p0, float p1, BOOL p2, BOOL p3, BOOL p4, Vector3* p5, int* p6) -> BOOL` | `v3,f32,u64,b,u64,u64,u64->b` | `0x141B6F7A0` | Stub never reads internal arg slot(s) +0x18..+0x20, +0x28..+0x30 (dead legacy parameter(s)); callers must still push padding cell(s) so subsequent offsets align (total 8 cells). |
| `0xA0F855F83DB2884B` | `0x0445EA60` | `PATH::_GET_RANDOM_WATER_NODE` | `(Vector3 p0, float p1, BOOL p2, BOOL p3, BOOL p4, Any p5, Any* p6) -> BOOL` | `v3,f32,u64,b,u64,u64,u64->b` | `0x1420F3660` | Stub never reads internal arg slot(s) +0x18..+0x20, +0x28..+0x30 (dead legacy parameter(s)); callers must still push padding cell(s) so subsequent offsets align (total 8 cells). Upgrades vi-natives Any slot(s) to concrete x64 types: p5@+0x30: Any -> u64 (mov r9, qword ptr [rax + 0x30]). |
| `0x7E308D8712FF28D0` | `0x04BC9330` | `PED::DETACH_CARRIABLE_ENTITY` | `(Entity p0, BOOL p1, BOOL p2) -> void` | `h,b,b->` | `0x144BED430` | [skipped_internal_slot] Middle parameter slot(s) unread/skipped by 1.0.2.1 x64 stub: p1(BOOL)@+0x10. |
| `0xB0A8F2350D769A2F` | `0x04BCA100` | `PED::FORCE_PED_MOTION_STATE` | `(Ped p0, Hash p1, BOOL p2, int p3, BOOL p4) -> BOOL` | `h,u32,b,i32,b->b` | `0x144BEC560` | [skipped_internal_slot] Middle parameter slot(s) unread/skipped by 1.0.2.1 x64 stub: p2(BOOL)@+0x18. |
| `0xC99EA0B790287E95` | `0x04BD25E0` | `PED::KNOCK_OFF_PED_PROP` | `(Ped p0, BOOL p1, BOOL p2, BOOL p3, BOOL p4) -> void` | `h,b,b,b,b->` | `0x144BE69B0` | [skipped_internal_slot] Middle parameter slot(s) unread/skipped by 1.0.2.1 x64 stub: p1(BOOL)@+0x10. |
| `0x1A24ECD6B3C636A5` | `0x0445CA30` | `PED::_CLEAR_GENERATED_SCENARIOS_IN_VOLUME` | `(Volume p0, BOOL p1, int p2) -> int` | `i32,b,i32->i32` | `0x145B66760` | [skipped_internal_slot] Middle parameter slot(s) unread/skipped by 1.0.2.1 x64 stub: p1(BOOL)@+0x8. |
| `0x8028290CFD9E5C58` | `0x04BC8A50` | `PED::_CLONE_PED_ASYNC` | `(Ped p0, BOOL p1, BOOL p2, Any p3, BOOL p4, Any cancelToken, int typeHandle) -> Any` | `h,b,b,u64,b,u64,i32->u64` | `0x144BEDDE0` | [skipped_internal_slot] Middle parameter slot(s) unread/skipped by 1.0.2.1 x64 stub: p3(Any)@+0x20. [any_concrete_type_upgrade] cancelToken@+0x30: Any -> u64; return: Any -> u64 (u64 (raw 64-bit mov [ret], rax)) |
| `0x84FAC91ED5FE7B56` | `0x04BC8CF0` | `PED::_CREATE_PED_OUTFIT_VARIANT` | `(Any model, Vector3 coords, float heading, BOOL flag1, BOOL flag2, BOOL flag3, Any flag4, Any outfit, int flag5, BOOL flag6, Entity cancellationToken, int typeHandle) -> Any` | `u64,v3,f32,b,b,b,u64,u64,i32,b,h,i32->u64` | `0x144BEDAB0` | Legacy argument slot(s) unread/ignored by 1.0.2.1 x64 stub: 0x38. Concrete x64 types resolved for upstream `Any` slot(s): model@+0x0: Any -> u64; outfit@+0x40: Any -> u64; return: Any -> u64. |
| `0xCB94482DD1E29278` | `0x044C1E60` | `PED::_REACT_TO_PED` | `(Ped p0, Ped p1, BOOL p2, BOOL p3) -> void` | `h,h,b,b->` | `0x1444F20F0` | [skipped_internal_slot] Middle parameter slot(s) unread/skipped by 1.0.2.1 x64 stub: p2(BOOL)@+0x20. |
| `0x091CF70CD19B72E9` | `0x044FE770` | `PHYSICS::BREAK_ENTITY_GLASS` | `(Entity p0, Vector3 p1, float p2, Vector3 p3, float p4, int p5, BOOL p6) -> void` | `h,v3,f32,v3,u64,i32,b->` | `0x14451A100` | Stub never reads internal arg slot(s) +0x38..+0x40 (dead legacy parameter(s)); callers must still push padding cell(s) so subsequent offsets align (total 10 cells). |
| `0xFFE8FBF09FF2555D` | `0x04504CB0` | `PLAYER::_REGISTER_INTERACTION_DISPLAY_TARGET` | `(Any p0, int p1) -> void` | `u64,i32->` | `0x14450D1B0` | [skipped_internal_slot] Middle parameter slot(s) unread/skipped by 1.0.2.1 x64 stub: p0(Any)@+0x0. |
| `0x9ED8C3C3883D9C74` | `0x03CD5650` | `SCRIPT::_READ_SCRIPT_COMPONENT_OF_TYPE` | `(Any p0, Any p1, int p2, Any p3, Any p4, int p5, Any* p6) -> void` | `u64,u64,i32,h,u64,u64->` | `0x143CE0040` | Stub never reads internal arg slot(s) +0x28..+0x30 (dead legacy parameter(s)); callers must still push padding cell(s) so subsequent offsets align (total 7 cells). Upgrades vi-natives Any slot(s) to concrete x64 types: p0@+0x0: Any -> u64 (mov rcx, qword ptr [rdx]); p1@+0x8: Any -> u64 (mov rdx, qword ptr [rdx + 8]); p3@+0x18: Any -> h (vmovups xmm0, xmmword ptr [rdx + 0x18]). |
| `0xECBFED88A18A9D7F` | `0x03CD9870` | `SCRIPT::_TRY_GET_SCRIPT_COMPONENT_OF_TYPE` | `(Any p0, Any p1, int p2, Any p3, Any p4, int p5, Any* p6) -> BOOL` | `u64,u64,i32,h,u64,u64->b` | `0x143CDB8A0` | Stub never reads internal arg slot(s) +0x28..+0x30 (dead legacy parameter(s)); callers must still push padding cell(s) so subsequent offsets align (total 7 cells). Upgrades vi-natives Any slot(s) to concrete x64 types: p0@+0x0: Any -> u64 (mov rcx, qword ptr [rdx]); p1@+0x8: Any -> u64 (mov rdx, qword ptr [rdx + 8]); p3@+0x18: Any -> h (vmovups xmm0, xmmword ptr [rdx + 0x18]). |
| `0xBE24A75E6B48BA31` | `0x0445D190` | `TASK::CREATE_SCENARIO_POINT_HASH` | `(Entity p0, Hash p1, Vector3 p2, float p3, Any p4, float p5, BOOL p6) -> Entity` | `h,u32,v3,f32,u64,f32,b->h` | `0x144487310` | Legacy argument slot(s) unread/ignored by 1.0.2.1 x64 stub: 0x30. |
| `0x658BF9B286B54EC8` | `0x0445D0D0` | `TASK::CREATE_SCENARIO_POINT_HASH_ATTACHED_TO_ENTITY` | `(Entity p0, Entity p1, Hash p2, Vector3 p3, float p4, Any p5, float p6, BOOL p7) -> Entity` | `h,h,u32,v3,f32,_,f32,b->h` | `0x144487630` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x40 (Any p5). |
| `0x2DC73A2E11F7366D` | `0x044C4140` | `TASK::STOP_ANIM_PLAYBACK` | `(Entity p0, int p1, BOOL p2) -> void` | `h,i32,b->` | `0x1444EC740` | Legacy argument slot(s) unread/ignored by 1.0.2.1 x64 stub: 0x10. |
| `0xA7C52ECA04D493C8` | `0x044C4930` | `TASK::TASK_COMBAT_HATED_TARGETS_NO_LOS_TEST` | `(Entity p0, float p1) -> void` | `h,f32->` | `0x1444EABB0` | Legacy argument slot(s) unread/ignored by 1.0.2.1 x64 stub: 0x10. |
| `0x18C6D4AAB7600333` | `0x044C5450` | `TASK::TASK_FOLLOW_AND_CONVERSE_WITH_PED` | `(Entity p0, Ped p1, BOOL p2, BOOL p3, float p4, float p5, Any p6, float p7, float p8, float p9, float p10, int p11, Entity p12) -> void` | `h,h,_,_,f32,f32,u64,f32,f32,f32,f32,i32,h->` | `0x1444E8880` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x20 (BOOL p2), +0x28 (BOOL p3). p6 (`Any p6` @ +0x40) resolved via x64 disassembly to concrete `u64`. |
| `0xCA847381CFB51BD1` | `0x044C58A0` | `TASK::TASK_FOLLOW_TO_OFFSET_OF_ENTITY` | `(Ped p0, Entity p1, Vector3 p2, float p3, int p4, float p5, BOOL p6, BOOL p7, BOOL p8, BOOL p9, BOOL p10) -> void` | `h,h,v3,f32,i32,f32,b,b,b,b,b->` | `0x1444E7D90` | Legacy argument slot(s) unread/ignored by 1.0.2.1 x64 stub: 0x48, 0x50, 0x60. Stub never reads internal arg slot(s) +0x48..+0x58, +0x60..+0x68 (dead legacy parameter(s)); callers must still push padding cell(s) so subsequent offsets align (total 14 cells). |
| `0x8705C177A43BB734` | `0x044C5EF0` | `TASK::TASK_GO_TO_COORD_ANY_MEANS` | `(Ped p0, Vector3 p1, float p2, Entity p3, BOOL p4, Hash p5, float p6) -> void` | `h,v3,f32,h,b,u32,f32->` | `0x1444E6760` | Legacy argument slot(s) unread/ignored by 1.0.2.1 x64 stub: 0x38. Stub never reads internal arg slot(s) +0x38..+0x40 (dead legacy parameter(s)); callers must still push padding cell(s) so subsequent offsets align (total 10 cells). |
| `0x3024E436E22BA061` | `0x044C5E10` | `TASK::TASK_GO_TO_COORD_ANY_MEANS_EXTRA_PARAMS` | `(Ped p0, Vector3 p1, float p2, Vehicle p3, BOOL p4, Hash p5, float p6, float p7, float p8, int p9, float p10) -> void` | `h,v3,f32,h,u64,u32,f32,f32,f32,i32,f32->` | `0x1444E6980` | Stub never reads internal arg slot(s) +0x38..+0x40 (dead legacy parameter(s)); callers must still push padding cell(s) so subsequent offsets align (total 14 cells). |
| `0xACE584FD471329E0` | `0x044C5D00` | `TASK::TASK_GO_TO_COORD_ANY_MEANS_EXTRA_PARAMS_WITH_CRUISE_SPEED` | `(Ped p0, Vector3 p1, float p2, Vehicle p3, BOOL p4, Hash p5, float p6, float p7, float p8, int p9, float p10, float p11, const char* p12) -> void` | `h,v3,f32,h,u64,u32,f32,f32,f32,i32,f32,f32,u64->` | `0x1444E6CE0` | Stub never reads internal arg slot(s) +0x38..+0x40 (dead legacy parameter(s)); callers must still push padding cell(s) so subsequent offsets align (total 16 cells). |
| `0xF2D80404A37AEBAB` | `0x044C6D90` | `TASK::TASK_INVESTIGATE` | `(Ped p0, Vector3 p1, Any p2, int p3) -> void` | `h,v3,_,i32->` | `0x1444E3B90` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x20 (Any p2). |
| `0x941E0131BE8DC6C1` | `0x044C7CF0` | `TASK::TASK_PUT_PED_DIRECTLY_INTO_COVER` | `(Ped p0, Vector3 p1, int p2, BOOL p3, float p4, BOOL p5, BOOL p6, ScrHandle p7, BOOL p8, BOOL p9, BOOL p10) -> void` | `h,v3,i32,b,_,_,_,i32,_,b,_->` | `0x1444E0110` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x30 (float p4), +0x38 (BOOL p5), +0x40 (BOOL p6), +0x50 (BOOL p8). Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x60 (BOOL p10). |
| `0xEEACAC53A52DC2BF` | `0x044C87F0` | `TASK::TASK_TURN_PED_TO_FACE_ENTITY` | `(Ped p0, Entity p1, int p2, float p3, float p4, float p5) -> void` | `h,h,i32,_,f32,_->` | `0x141A5F380` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x28 (float p3). Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x38 (float p5). |
| `0x9A6288581D5D55D0` | `0x044C9120` | `TASK::TASK_VEHICLE_DRIVE_TO_COORD` | `(Ped p0, Vehicle p1, Vector3 p2, float p3, int p4, Hash p5, int p6, float p7, float p8) -> void` | `h,h,v3,f32,i32,u64,i32,f32,f32->` | `0x1444DA7D0` | Stub never reads internal arg slot(s) +0x40..+0x48 (dead legacy parameter(s)); callers must still push padding cell(s) so subsequent offsets align (total 12 cells). |
| `0x73B08EDD443F0130` | `0x044BD540` | `TASK::_CLEAR_PED_TASKS_ADVANCED` | `(Ped p0, BOOL p1, BOOL p2, BOOL p3, BOOL p4, BOOL p5) -> void` | `h,b,b,b,b,b->` | `0x1444F74C0` | Legacy argument slot(s) unread/ignored by 1.0.2.1 x64 stub: 0x18. |
| `0x654F5B4D56EE660C` | `0x0445D820` | `TASK::_FIND_SCENARIO_POINTS_IN_SCRIPT_AREA` | `(int p0, Any* p1, Hash p2, BOOL p3, BOOL p4, BOOL p5, BOOL p6) -> void` | `i32,u64,u32,b,_,_,b->` | `0x1444869E0` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x20 (BOOL p4), +0x28 (BOOL p5). |
| `0xD0C86B82471DEC2F` | `0x0445D890` | `TASK::_FIND_SCENARIO_POINTS_IN_VOLUME` | `(int p0, Any* p1, Hash p2, BOOL p3, BOOL p4, BOOL p5, BOOL p6) -> void` | `i32,u64,u32,b,_,_,b->` | `0x144486620` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x20 (BOOL p4), +0x28 (BOOL p5). |
| `0x03660B6150CC4169` | `0x04BFA170` | `TASK::_TASK_PED_REMOVE_HELMET` | `(Ped p0, BOOL p1, BOOL p2, int p3, BOOL p4) -> BOOL` | `h,b,_,i32,b->b` | `0x144BFB8E0` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x18 (BOOL p2). |
| `0x460656842075A7AA` | `0x044C7C10` | `TASK::_TASK_PUT_PED_DIRECTLY_INTO_COVER_FROM_TARGET` | `(Ped p0, Ped p1, Vehicle p2, Vector3 p3, Vector3 p4, int p5, BOOL p6, float p7, BOOL p8, BOOL p9, int p10, BOOL p11, BOOL p12, BOOL p13) -> void` | `h,h,h,v3,v3,i32,b,_,_,_,i32,_,b,_->` | `0x1444E0340` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x60 (float p7), +0x68 (BOOL p8), +0x70 (BOOL p9), +0x80 (BOOL p11). Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x90 (BOOL p13). |
| `0x8F32D78F7BC2CA1D` | `0x044C7E20` | `TASK::_TASK_RAPPEL_DOWN_WALL` | `(Ped p0, Vector3 p1, Vector3 p2, float p3, Entity p4) -> void` | `h,v3,v3,_,h->` | `0x1444DFB60` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x10 (Vector3 p1), +0x18, +0x20 (Vector3 p2), +0x28, +0x30 (float p3). |
| `0x72BB4D8B509D51E6` | `0x04A8DE90` | `VEHICLE::_SET_ALL_VEHICLE_GENERATORS_ACTIVE_IN_VOLUME` | `(int p0, BOOL p1, BOOL p2, BOOL p3) -> void` | `i32,b,b->` | `0x144AA4570` | Stub skips internal arg cell(s) +0x10 (p2: BOOL p2) while reading later cells up to +0x18 (scripts pass 4 cells). |
| `0xE1B0BCC79A07F917` | `0x0446A030` | `VOLUME::_RESET_VOLUME_RESTRICTION_FLAG` | `(int volume, int flag, Any unused, BOOL p3) -> int` | `i32,i32,_,b->u32` | `0x14446BA00` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x10 (Any unused). |
| `0x1C5FD52FA5B1E5BE` | `0x0446A090` | `VOLUME::_RESET_VOLUME_RESTRICTION_TYPE` | `(int p0, int p1, BOOL p2, BOOL p3) -> Hash` | `i32,i32,_,b->u32` | `0x14446B950` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x10 (BOOL p2). |
| `0x6879640220779097` | `0x0446A4C0` | `VOLUME::_SET_VOLUME_RESTRICTION_FLAG` | `(int volume, int flag, Any unused, BOOL p3) -> int` | `i32,i32,_,b->u32` | `0x14446B150` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x10 (Any unused). |
| `0x8028CA454FC6BBFA` | `0x0446A520` | `VOLUME::_SET_VOLUME_RESTRICTION_TYPE` | `(int p0, int p1, BOOL p2, BOOL p3) -> Hash` | `i32,i32,_,b->u32` | `0x145E51850` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x10 (BOOL p2). |

### `hard_scalar_or_vector_type_mismatch` — Hard Scalar / Vector Type Mismatch (68)

| Hash | RVA | Native | Upstream Signature | Verified x64 Signature | Impl VA | Evidence |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `0xCE97EBA619D25DA6` | `0x02BB2CE0` | `ANIMSCRIPT::_DECLARE_BLACKBOARD_KEY` | `(int p0, int p1, int p2, int p3, int p4, BOOL p5) -> void` | `i32,i32,u8,i32,u8,b->` | `0x145B58A30` | p2 (`int p2` @ +0x10) is loaded as single low byte `u8`, not `int`. p4 (`int p4` @ +0x20) is loaded as single low byte `u8`, not `int`. |
| `0x86627FEF930149FE` | `0x03CD6BB0` | `CAMERA::_SET_DIRECTOR_HINT_PED` | `(int p0, Ped p1) -> void` | `i32,h->` | `0x143CDE4A0` | Stub truncates script integer cell to u16 at +0x0 (u16_trunc: movzx ecx, word ptr [rax]) before calling impl 0x143CDE4A0. |
| `0xC4BEC4FE44FB40C6` | `0x03C09060` | `ENTITY::GET_COLLISION_NORMAL_OF_LAST_HIT_FOR_ENTITY` | `(Entity p0) -> Entity` | `h->v3` | `0x143C314B0` | Disassembled impl 0x143C314B0 initializes zero vec3 normal via vxorps/vmovaps [rsi], xmm0 and returns collision normal Vector3, NOT Entity; vi-natives declares -> Entity. |
| `0xE3EDB5DDBDE4CB12` | `0x03C0B5E0` | `ENTITY::_GET_LAST_DRAWN_ROTATION_OF_ENTITY_BONE` | `(Entity p0, int p1, BOOL p2, int p3) -> Entity` | `h,i32,b,i32->v3` | `0x143C2E8C0` | Disassembled impl 0x143C2E8C0 resolves CEntity* via 0x140350170, queries bone matrix vtable [rax+0xA8], and returns Euler Vector3 rotation, NOT Entity; vi-natives declares -> Entity. |
| `0xEE259D14CBC7301B` | `0x03C14490` | `ENTITY::_SET_ENTITY_KINEMATIC_TARGET` | `(Entity p0, Vector3 coords, float qx, float qy, float qz, float qw, int flags) -> void` | `h,v3,f32,f32,f32,f32,f32->` | `0x143C26490` | [param_type_mismatch] flags@+0x40: vi-natives `int` vs x64 `f32` (`vmovss xmm0, dword ptr [rax + 0x40]`) |
| `0x320C3FF45146827B` | `0x03C05330` | `FLOCK::_ALLOW_ANIMAL_WILD_BEHAVIOUR` | `(Ped p0, BOOL toggle) -> void` | `h,i32->` | `0x143C37710` | p1 (`BOOL toggle` @ +0x10) is loaded as 32-bit `u32`, not `BOOL`. |
| `0xE3CE3A8A20411C7B` | `0x044FFE40` | `GRAPHICS::_GET_LOCAL_PLAYER_LIGHT_PRESET_AREA_SCALED` | `(int p0) -> BOOL` | `i32->b` | `0x144517AA0` | Stub truncates script integer cell to u8 at +0x0 (u8_trunc: mov cl, byte ptr [rax]) before calling impl 0x144517AA0. |
| `0x97A19F4DC914609B` | `0x04500370` | `GRAPHICS::_GET_MANAGED_LIGHT_PRESET_INTENSITY_CURVE` | `(int p0) -> int` | `i32->i32` | `0x1445176F0` | Stub truncates script integer cell to u8 at +0x0 (u8_trunc: mov cl, byte ptr [rax]) before calling impl 0x1445176F0. |
| `0xF4B208C4B724634B` | `0x045003D0` | `GRAPHICS::_GET_MANAGED_LIGHT_PRESET_MAX_INTENSITY` | `(int p0) -> float` | `i32->f32` | `0x1445176C0` | Stub truncates script integer cell to u8 at +0x0 (u8_trunc: mov cl, byte ptr [rax]) before calling impl 0x1445176C0. |
| `0xFBA93D8672D24441` | `0x04500430` | `GRAPHICS::_GET_MANAGED_LIGHT_PRESET_TEXTURE_DICT` | `(int p0) -> Hash` | `i32->u32` | `0x144517690` | Stub truncates script integer cell to u8 at +0x0 (u8_trunc: mov dl, byte ptr [rax]) before calling impl 0x144517690. |
| `0x8869149D210074DD` | `0x045004A0` | `GRAPHICS::_GET_MANAGED_LIGHT_PRESET_TITLE` | `(int p0) -> Hash` | `i32->u32` | `0x144517660` | Stub truncates script integer cell to u8 at +0x0 (u8_trunc: mov dl, byte ptr [rax]) before calling impl 0x144517660. |
| `0x878AF648126F5AA0` | `0x04506B90` | `GRAPHICS::_SET_LIGHT_TYPE` | `(int p0, int p1) -> void` | `i32,i32->` | `0x144512300` | Stub truncates script integer cell to u8 at +0x8 (u8_trunc: mov dl, byte ptr [rax + 8]) before calling impl 0x144512300. |
| `0x0321DB0FF7E8A7FE` | `0x045086D0` | `GRAPHICS::_SET_PRESET_INDEX_OF_LIGHT` | `(int p0, int p1) -> void` | `i32,i32->` | `0x14450FEA0` | Stub truncates script integer cell to u8 at +0x8 (u8_trunc: mov dl, byte ptr [rax + 8]) before calling impl 0x14450FEA0. |
| `0xFC0CDB7461436D3E` | `0x03C15030` | `LAW::_SET_ESCALATION_CHARACTERS` | `(Hash p0, int p1) -> void` | `u32,u8->` | `0x143C25980` | p1 (int p1)@+0x8: vi-natives declares 32-bit int, x64 reads single low byte u8 (mov dl, byte ptr [rax + 8]). |
| `0xE43D4BA6F6C22A5C` | `0x044C2970` | `MAP::SET_BLIP_NAME_TO_PLAYER_NAME` | `(Blip p0, int p1) -> void` | `i32,i32->` | `0x1444EF1C0` | Stub truncates script integer cell to u8 at +0x8 (u8_trunc: mov dl, byte ptr [rax + 8]) before calling impl 0x1444EF1C0. |
| `0xE1E167B6AC1CD34E` | `0x03E83CF0` | `MISC::_DOES_KIT_EXIST` | `(int database, int kitHash) -> BOOL` | `u8,i32->b` | `0x143EB62D0` | p0 (`int database` @ +0x0) is loaded as single low byte `u8`, not `int`. |
| `0x28E82D6395957260` | `0x03E83D50` | `MISC::_DOES_OUTFIT_EXIST` | `(int database, int outfitHash) -> BOOL` | `u8,i32->b` | `0x143EB62C0` | p0 (`int database` @ +0x0) is loaded as single low byte `u8`, not `int`. |
| `0x5EDFE108B19BE3E9` | `0x04A81A90` | `MISC::_GET_ACTIVE_GUID_TYPE` | `(Entity p0) -> int` | `h->b` | `0x14213D100` | Return is normalized `BOOL` (`movzx eax, al`), whereas vi-natives declares `int`. |
| `0x9083BA7FACB63D4C` | `0x03CD09A0` | `MISC::_GET_ACTIVE_STARTUP_MODE` | `() -> int` | `->b` | `0x1413AFBC0` | Return is `BOOL` (`movzx eax, al`) in 1.0.2.1, not `int`. |
| `0xAD99F2BEBF0B1BA8` | `0x03CD1190` | `MISC::_GET_CONTENT_LOCATION_STATE` | `(int location) -> int` | `i32->b` | `0x143CE3020` | Return is normalized `BOOL` (`movzx eax, al`), whereas vi-natives declares `int`. |
| `0x6FE0A6811EB17395` | `0x03C0ABF0` | `MISC::_GET_ESCALATION_CHARACTERS` | `(Hash p0) -> int` | `u32->b` | `0x143C2F9C0` | Return is normalized `BOOL` (`movzx eax, al`), whereas vi-natives declares `int`. |
| `0x8A7A172421D89484` | `0x03E856A0` | `MISC::_GET_EXPANDED_KIT_HASHES` | `(int kitTable, int kit) -> Any` | `u8,i32->u64` | `0x143EB1F00` | Return (`Any`) resolved via x64 disassembly to concrete `u64`. p0 (`int kitTable` @ +0x0) is loaded as single low byte `u8`, not `int`. |
| `0x58257ED08C62A66A` | `0x03C0B860` | `MISC::_GET_LOOTED_FLAGS_OF_COMPOUND` | `(Hash p0) -> int` | `u32->b` | `0x143C2E680` | Return is normalized `BOOL` (`movzx eax, al`), whereas vi-natives declares `int`. |
| `0xAE0CB4A1F40EDF81` | `0x04A84EF0` | `MISC::_GET_OPEN_ACTIVITIES_OF_TYPE` | `(int p0, Entity p1) -> int` | `u8,h->i32` | `0x1416F4860` | p0 (`int p0` @ +0x0) is loaded as single low byte `u8`, not `int`. |
| `0x720E1FEEB8C2F549` | `0x03E86BE0` | `MISC::_GET_PAUSE_STATE_FLAGS` | `() -> int` | `->b` | `0x143EB0870` | Return is normalized `BOOL` (`movzx eax, al`), whereas vi-natives declares `int`. |
| `0x8E1A2837A38068D9` | `0x04C13AC0` | `MISC::_GET_PERSISTENT_HASH_ACTIVE` | `(Hash p0, int p1) -> BOOL` | `u32,u8->b` | `0x144C1F1C0` | p1 (`int p1` @ +0x8) is loaded as single low byte `u8`, not `int`. |
| `0xEC53DB2D723600CC` | `0x03C0F4D0` | `MISC::_LAUNCH_GAME_MODE` | `(Hash gameModeHash) -> int` | `u32->b` | `0x143C2B030` | Return is normalized `BOOL` (`movzx eax, al`), whereas vi-natives declares `int`. |
| `0x505C1435D0F8B556` | `0x03C0FE80` | `MISC::_PROCESS_GAME_MODE_REQUEST` | `(Hash p0, BOOL p1) -> int` | `u32,u8->u32` | `0x143C2AB90` | p1 (`BOOL p1` @ +0x8) is loaded as single low byte `u8`, not `BOOL`. |
| `0x61E0D6465AD78AFB` | `0x04D02240` | `MISC::_QUATERNION_LOOK_AT` | `(Entity p0, Entity p1, int p2, int p3, Entity p4) -> Entity` | `h,h,u8,u8,h->h` | `0x142155720` | p2 (`int p2` @ +0x20) is loaded as single low byte `u8`, not `int`. p3 (`int p3` @ +0x28) is loaded as single low byte `u8`, not `int`. |
| `0x7640533B8ABF1655` | `0x04D022C0` | `MISC::_QUATERNION_LOOK_AT_UP_FROM_QUATERNION` | `(Entity p0, Vector3 p1, Entity p2, int p3, int p4, int p5) -> Vector3` | `h,v3,h,u8,u8,u8->v3` | `0x14540E340` | p3 (`int p3` @ +0x30) is loaded as single low byte `u8`, not `int`. p4 (`int p4` @ +0x38) is loaded as single low byte `u8`, not `int`. p5 (`int p5` @ +0x40) is loaded as single low byte `u8`, not `int`. |
| `0x3917CCB414B4228D` | `0x03E8F500` | `MISC::_REQUEST_OUTFIT_FOR_BODY_TYPE_FROM_KIT` | `(int bodyType, int kit, int kitState, BOOL flag, Any cancellationToken, int taskType) -> Any` | `u8,i32,i32,b,u64,i32->u64` | `0x143E99700` | Return (`Any`) resolved via x64 disassembly to concrete `u64`. p0 (`int bodyType` @ +0x0) is loaded as single low byte `u8`, not `int`. p4 (`Any cancellationToken` @ +0x20) resolved via x64 disassembly to concrete `u64`. |
| `0xAC4EF8F92E5C040C` | `0x03E8F6B0` | `MISC::_REQUEST_OUTFIT_HASH_FOR_BODY_TYPE` | `(int bodyType, int outfitHash, BOOL flag, Any cancellationToken, int taskType) -> Any` | `u8,i32,b,u64,i32->u64` | `0x143E97F80` | Return (`Any`) resolved via x64 disassembly to concrete `u64`. p0 (`int bodyType` @ +0x0) is loaded as single low byte `u8`, not `int`. p3 (`Any cancellationToken` @ +0x18) resolved via x64 disassembly to concrete `u64`. |
| `0xE92A63AAFC1B8176` | `0x04A8DD10` | `MISC::_SET_ACTIVITY_TYPE_ENABLED` | `(int p0, BOOL p1) -> void` | `u8,b->` | `0x145C491B0` | p0 (`int p0` @ +0x0) is loaded as single low byte `u8`, not `int`. |
| `0x31786E57AA97969D` | `0x03C12B10` | `MISC::_SET_CHARACTER_LEVEL_OF_COMPOUND` | `(int p0, int p1, int p2) -> void` | `i32,u8,u8->` | `0x143C281C0` | p1 (`int p1` @ +0x8) is loaded as single low byte `u8`, not `int`. p2 (`int p2` @ +0x10) is loaded as single low byte `u8`, not `int`. |
| `0x33F3AD9A608AC56E` | `0x03CD6A60` | `MISC::_SET_CONTENT_LOCATION_DEFAULT_STATE` | `(Hash location, int state) -> void` | `u32,u8->` | `0x143CDE5D0` | p1 (`int state` @ +0x8) is loaded as single low byte `u8`, not `int`. |
| `0x2476D3254738006C` | `0x04A8F300` | `MISC::_SET_DYNAMIC_PRIORITY_FOR_GUID` | `(Entity p0, int p1) -> void` | `h,u16->` | `0x144AA2720` | p1 (`int p1` @ +0x10) is loaded as 16-bit `u16`, not `int`. |
| `0x2FD5AD18F566B6A4` | `0x04A903F0` | `MISC::_SET_LOCATION_CONTENT_RESTRICTED_UNTIL` | `(int p0, int p1, int p2) -> void` | `i32,u8,i32->` | `0x144AA14D0` | p1 (`int p1` @ +0x8) is loaded as single low byte `u8`, not `int`. |
| `0x664FF060F67AC7ED` | `0x04A90440` | `MISC::_SET_LOCATION_POPULATION_RESTRICTED_UNTIL` | `(int p0, int p1, int p2) -> void` | `i32,u8,i32->` | `0x144AA14A0` | p1 (`int p1` @ +0x8) is loaded as single low byte `u8`, not `int`. |
| `0xBC2126ECAD47C890` | `0x03C15830` | `MISC::_SET_LOOTED_FLAGS_OF_COMPOUND` | `(Hash p0, int p1) -> void` | `u32,u8->` | `0x143C24AA0` | p1 (`int p1` @ +0x8) is loaded as single low byte `u8`, not `int`. |
| `0x22975C2F98FC759A` | `0x04A91220` | `MISC::_SET_SCRIPT_HASH_STATE` | `(Hash p0, int p1) -> void` | `u32,u8->` | `0x144AA0250` | p1 (`int p1` @ +0x8) is loaded as single low byte `u8`, not `int`. |
| `0x264BF4E193553E32` | `0x04A96700` | `MISC::_TRY_CHECK_VOLUME_LOCKS_FOR_GUID` | `(Entity p0, int p1, BOOL p2, Any* p3) -> BOOL` | `h,u16,b,u64->b` | `0x141A5FDD0` | p1 (`int p1` @ +0x10) is loaded as 16-bit `u16`, not `int`. |
| `0x6C86541175C8A400` | `0x04509C50` | `MISC::_TRY_GET_LOCATION_DISPLAY_INFO` | `(int p0, int p1, Any* p2) -> BOOL` | `i32,u8,u64->b` | `0x14450DFF0` | p1 (`int p1` @ +0x8) is loaded as single low byte `u8`, not `int`. |
| `0xBA435D08165B8026` | `0x0450A250` | `MISC::_TRY_GET_LOCATION_ZONE_DISPLAY_INFO` | `(int p0, int p1, Any* p2) -> BOOL` | `i32,u8,u64->b` | `0x14450D6E0` | p1 (`int p1` @ +0x8) is loaded as single low byte `u8`, not `int`. |
| `0x50C39669FE3B360B` | `0x04A96900` | `MISC::_TRY_GET_RESTRICTION_EXPIRY_TIME` | `(int p0, int p1, Any* p2) -> BOOL` | `i32,u8,u64->b` | `0x144A99310` | p1 (`int p1` @ +0x8) is loaded as single low byte `u8`, not `int`. |
| `0x968C1ECA47202CF2` | `0x04C15140` | `NETWORK::NETWORK_IS_PLAYER_ACTIVE` | `(int p0) -> BOOL` | `u8->b` | `0x1406382F0` | p0 (`int p0` @ +0x0) is loaded as single low byte `u8`, not `int`. |
| `0x4834287BC35A7093` | `0x04C150E0` | `NETWORK::NETWORK_IS_PLAYER_A_PARTICIPANT` | `(int p0) -> BOOL` | `u8->b` | `0x144C1DD80` | p0 (`int p0` @ +0x0) is loaded as single low byte `u8`, not `int`. |
| `0xA1256E98DAA5A109` | `0x04C151A0` | `NETWORK::NETWORK_IS_PLAYER_INDEX_VALID` | `(int p0) -> BOOL` | `u8->b` | `0x144C1DD70` | p0 (`int p0` @ +0x0) is loaded as single low byte `u8`, not `int`. |
| `0x2721C52BC1154ECB` | `0x04C134F0` | `NETWORK::_GET_LIST_OF_ONLINE_ITEMS` | `(Any* p0) -> int` | `u64->b` | `0x144C1FDB0` | Return is normalized `BOOL` (`movzx eax, al`), whereas vi-natives declares `int`. |
| `0x895D8AE7D61C50ED` | `0x04C13D20` | `NETWORK::_GET_SUBSCRIPTION_STATUS` | `() -> int` | `->b` | `0x144C1EC80` | Return is normalized `BOOL` (`movzx eax, al`), whereas vi-natives declares `int`. |
| `0x6C9D7ED984C00D2E` | `0x04C15A60` | `NETWORK::_NETWORK_SPAWN_CONFIG_SET_PLAYER` | `(int p0) -> void` | `u8->` | `0x144C1D520` | p0 (`int p0` @ +0x0) is loaded as single low byte `u8`, not `int`. |
| `0x3A20BEF482A4EB87` | `0x03CD6EB0` | `OBJECT::_SET_DOOR_RATIO_AWAY_FROM_POSITION` | `(Any p0, float p1, BOOL p2, Vector3 p3, int p4) -> void` | `u64,f32,b,v3,u8->` | `0x143CDDFE0` | p4 (int p4)@+0x28: vi-natives declares 32-bit int, x64 reads single low byte u8 (mov dl, byte ptr [rax + 0x28]). Upgrades vi-natives `Any` slot(s) to concrete x64 types: p0 (p0)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]). |
| `0x74747C1F19CCFE39` | `0x03CD6F20` | `OBJECT::_SET_DOOR_RATIO_CLOCKWISE` | `(Any p0, float p1, BOOL p2, int p3) -> void` | `u64,f32,b,u8->` | `0x145BE71A0` | p3 (int p3)@+0x18: vi-natives declares 32-bit int, x64 reads single low byte u8 (mov r9b, byte ptr [rax + 0x18]). Upgrades vi-natives `Any` slot(s) to concrete x64 types: p0 (p0)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]). |
| `0x63A4C87D28A78ABD` | `0x03CD6F80` | `OBJECT::_SET_DOOR_RATIO_COUNTERCLOCKWISE` | `(Any p0, float p1, BOOL p2, int p3) -> void` | `u64,f32,b,u8->` | `0x143CDDF90` | p3 (int p3)@+0x18: vi-natives declares 32-bit int, x64 reads single low byte u8 (mov r9b, byte ptr [rax + 0x18]). Upgrades vi-natives `Any` slot(s) to concrete x64 types: p0 (p0)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]). |
| `0x5FADB2F0AE3EEE7D` | `0x03CD6FE0` | `OBJECT::_SET_DOOR_RATIO_TOWARDS_POSITION` | `(Any door, float ratio, BOOL requestDoor, Vector3 coords, int flags) -> void` | `u64,f32,b,v3,u8->` | `0x143CDDF30` | p4 (int flags)@+0x28: vi-natives declares 32-bit int, x64 reads single low byte u8 (mov dl, byte ptr [rax + 0x28]). Upgrades vi-natives `Any` slot(s) to concrete x64 types: p0 (door)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]). |
| `0x249A764B1F4692DB` | `0x03C0B660` | `PATH::_GET_LAST_END_POINT_OF_ROUTE_IN_GPS_SLOT` | `(int slot, float* distance, Vector3* out_coords, Vector3* out_direction, BOOL flag) -> void` | `i32,u64,u64,u64,i32->` | `0x143C2E7E0` | arg@+0x20: disasm=i32 (no setne bool cast) vs vn=BOOL flag. |
| `0xCFA7227120B4BF6D` | `0x04BC7490` | `PERSCHAR::_CAN_PERSCHAR_OWNERSHIP_BE_CLAIMED` | `(Entity p0, int p1) -> BOOL` | `h,u8->b` | `0x142145D90` | p1 (int p1)@+0x10: vi-natives declares 32-bit int, x64 reads single low byte u8 (mov dl, byte ptr [rax + 0x10]). |
| `0x9AD9ECF1F2C77EED` | `0x04BC98A0` | `PERSCHAR::_DOES_THREAD_OWN_PERSCHAR` | `(Entity p0, int p1, int p2) -> BOOL` | `h,i32,u8->b` | `0x141310340` | p2 (int p2)@+0x18: vi-natives declares 32-bit int, x64 reads single low byte u8 (mov r8b, byte ptr [rax + 0x18]). |
| `0x56F4844DF08DFD65` | `0x04BD3D00` | `PERSCHAR::_RELEASE_PERSCHAR_OWNERSHIP` | `(Entity p0, int p1, int p2, int p3, int p4) -> BOOL` | `h,i32,u8,i32,u8->b` | `0x145750B40` | p2 (int p2)@+0x18: vi-natives declares 32-bit int, x64 reads single low byte u8 (mov r8b, byte ptr [rax + 0x18]); p4 (int p4)@+0x28: vi-natives declares 32-bit int, x64 reads single low byte u8 (mov r10b, byte ptr [rax + 0x28]). |
| `0x57C323B6CFB9608F` | `0x04BDC750` | `PERSCHAR::_TRY_TO_CLAIM_PERSCHAR_OWNERSHIP` | `(Entity p0, int p1, int p2) -> BOOL` | `h,i32,u8->b` | `0x144BDDBD0` | p2 (int p2)@+0x18: vi-natives declares 32-bit int, x64 reads single low byte u8 (mov r8b, byte ptr [rax + 0x18]). |
| `0x4049F64BD9922282` | `0x044FC170` | `PLAYER::_ADD_STORY_CHARACTER_TEMPERAMENT_DELTA` | `(Player player, int amount, int extra) -> void` | `i32,i32,f32->` | `0x14451CE40` | p2 (`int extra` @ +0x10) is loaded via `vmovss` as `f32` in 1.0.2.1, not `int`. |
| `0xE8EB16D7A1645CA2` | `0x045016A0` | `PLAYER::_GET_READY_STATE_OF_LOCAL_PLAYER` | `() -> int` | `->b` | `0x144516A10` | Return is `BOOL` (`movzx eax, al`) in 1.0.2.1, not `int`. |
| `0x0C0E746EFC703F7D` | `0x04C16610` | `SOCIALCLUB::_SC_INBOX_GET_MESSAGES_MARKED` | `(Hash p0) -> BOOL` | `u32->u32` | `0x144C1C470` | Return is 32-bit integer `u32` (no `movzx al` / `vmovss`), whereas vi-natives declares `BOOL`. |
| `0x2C61FA994B5D7377` | `0x03CCDD30` | `STATS::_CHAL_ACTIVITY_GET_STATE` | `(Hash p0) -> int` | `u32->b` | `0x143CEAB40` | Return is `BOOL` (`movzx eax, al`) in 1.0.2.1, not `int`. |
| `0x5EE48C3A7C3DDCE6` | `0x04463630` | `STATS::_STAT_DRONE_RACE_RESULT` | `(int race, Hash medal, int time, BOOL completed) -> void` | `i32,u32,i32,i32->` | `0x14447CE30` | p3 (BOOL completed)@+0x18: vi-natives declares BOOL, x64 reads i32 without cmp/setne (mov r9d, dword ptr [rax + 0x18]). |
| `0xC42F5B30F87E8D0F` | `0x04464590` | `STATS::_STAT_POOL_GAME_ENDED` | `(int p0, BOOL p1, BOOL p2, BOOL p3, int p4) -> void` | `i32,b,b,b,b->` | `0x14447C3F0` | p4 (`int p4` @ +0x20) is normalized via `cmp/test + setne` as `BOOL` in 1.0.2.1, not `int`. |
| `0x14E5F2782BB15189` | `0x04A8DA00` | `VEHICLE::RETURN_TRAIN_INFO_FROM_HANDLE` | `(Vehicle p0, int p1, int p2) -> BOOL` | `h,i32,u8->b` | `0x144AA4990` | p2 (int p2)@+0x18: vi-natives declares 32-bit int, x64 reads single low byte u8 (mov r8b, byte ptr [rax + 0x18]). |
| `0x0BD67FB8D7739376` | `0x04A814A0` | `VEHICLE::_EQUIP_VEHICLE_SETUP_FORCED` | `(Vehicle p0, int setupId, int bakedSetup, BOOL p3) -> BOOL` | `h,i32,i32,u8->b` | `0x144AB6070` | p3 (BOOL p3)@+0x20: vi-natives declares BOOL, x64 reads u8 without cmp/setne (mov r9b, byte ptr [rax + 0x20]). |
| `0x0C9944B00BBAAA5B` | `0x04A81510` | `VEHICLE::_EQUIP_VEHICLE_SETUP_IF_VALID` | `(Vehicle p0, int p1, int p2, BOOL p3) -> BOOL` | `h,i32,i32,u8->b` | `0x144AB6010` | p3 (BOOL p3)@+0x20: vi-natives declares BOOL, x64 reads u8 without cmp/setne (mov r9b, byte ptr [rax + 0x20]). |

### `unused_trailing_params` — Unused Trailing Parameter Slots (66)

| Hash | RVA | Native | Upstream Signature | Verified x64 Signature | Impl VA | Evidence |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `0xC4B8BF0E06733F78` | `0x02BB2D30` | `ANIMSCRIPT::_GET_ANIM_SCRIPT_DATA` | `(Hash p0, BOOL p1) -> Any` | `u32,_->u64` | `0x142BB2D70` | Return (`Any`) resolved via x64 disassembly to concrete `u64`. Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x8 (BOOL p1). |
| `0xFC75A31343651E99` | `0x04BF2E40` | `AUDIO::PLAY_PAIN` | `(Ped p0, int p1, float p2, BOOL p3, BOOL p4) -> void` | `h,i32,f32,b->` | `0x144C0DA60` | Stub ignores trailing cell(s) (reads 5/6 script cells) -> calls impl 0x144C0DA60. |
| `0x5ACCC56D14E3983C` | `0x03DDF420` | `BUILTIN::START_NEW_SCRIPT_WITH_NAME_HASH` | `(Hash p0, Any* p1, int p2, Any p3) -> Hash` | `u32,u64,i32->u32` | `0x143DDF4F0` | Stub only unpacks 3 cell(s), ignoring 1 trailing cell(s) passed by scripts (handlers.tsv=4 cells, vi-natives=4 cells). |
| `0x92E8F3C3EA28A89F` | `0x03C0A3E0` | `ENTITY::GET_ENTITY_MAX_HEALTH` | `(Entity p0, BOOL p1) -> int` | `h,b->i32` | `0x143C2FDF0` | [unused_trailing_params] Trailing parameter slot(s) unread/ignored by 1.0.2.1 x64 stub: p1(BOOL)@+0x10. |
| `0x47923DFE602C8727` | `0x04BD3480` | `ENTITY::_PERSISTENCE_ADD_ENTITY` | `(Entity p0, Any p1) -> BOOL` | `h,u64->b` | `0x144BE6010` | [unused_trailing_params] Trailing parameter slot(s) unread/ignored by 1.0.2.1 x64 stub: p1(Any)@+0x10. |
| `0xDB107A3FA834D989` | `0x03C04540` | `GRAPHICS::ADD_DECAL` | `(int p0, Vector3 p1, Entity p2, Vector3 p3, float p4, float p5, float p6, float p7, float p8, float p9, float p10, float p11, BOOL p12, BOOL p13, BOOL p14, BOOL p15, BOOL p16) -> int` | `i32,v3,h,v3,f32,f32,f32,f32,f32,f32,f32,f32,b,b,b,b->i32` | `0x143C38E20` | Stub ignores trailing cell(s) (reads 19/20 script cells) -> calls impl 0x143C38E20. |
| `0x8949756EA89C6027` | `0x03C12140` | `GRAPHICS::SAVE_HIGH_QUALITY_PHOTO` | `(BOOL p0) -> BOOL` | `->b` | `0x143C28A10` | Stub ignores trailing cell(s) (reads 0/1 script cells) -> calls impl 0x143C28A10. |
| `0x59FEB2B005D13387` | `0x03C04360` | `GRAPHICS::_ADD_BLOOD_POOL_AT_COORDS` | `(Vector3 p0, BOOL p1) -> void` | `v3->` | `0x143C394C0` | Stub ignores trailing cell(s) (reads 2/3 script cells) -> calls impl 0x143C394C0. |
| `0xC3203F118D22BCD0` | `0x044CB530` | `HUD::TRIGGER_SONAR_BLIP` | `(Hash p0, float p1, float p2, float p3) -> void` | `->` | `0x1427D31D0` | Stub ignores trailing cell(s) (reads 0/4 script cells) -> calls impl 0x1427D31D0. |
| `0xB36896BA43D65676` | `0x03E84810` | `INTERIOR::FORCE_ROOM_FOR_ENTITY` | `(Entity p0, Interior p1, Hash p2) -> void` | `h,i32->` | `0x143EB37F0` | Stub only unpacks 3 cell(s), ignoring 1 trailing cell(s) passed by scripts (handlers.tsv=4 cells, vi-natives=4 cells). |
| `0x3B546F7668FF1710` | `0x03E8A4B0` | `INVENTORY::INVENTORY_GET_INVENTORY_ITEM` | `(int p0, Any* p1, Any* p2, BOOL p3) -> BOOL` | `i32,u64,u64,b->b` | `0x143EA7E90` | 1.0.2.1 stub never reads p3 (`BOOL p3` @ +0x18) even though scripts pass 4 arg cells. |
| `0xA69A47FF7FACE4E7` | `0x03C06570` | `LAW::_CLEAR_PED_LAW_RECORDS_FOR_FACTION` | `(Ped p0, Hash faction, int p2, BOOL p3) -> void` | `h,u32->` | `0x143C35FE0` | Stub reads only 3 of 5 passed script arg cells; completely ignores trailing p2 (int p2)@+0x18, p3 (BOOL p3)@+0x20. |
| `0xC3939178C5E11AA9` | `0x03C15300` | `LAW::_SET_FOUND_FACTION_TIME_CLEARED` | `(Hash faction, int unused) -> void` | `u32->` | `0x143C25080` | Stub reads only 1 of 2 passed script arg cells; completely ignores trailing p1 (int unused)@+0x8. |
| `0x2DC925CBECF754D5` | `0x044C2920` | `MAP::_SET_BLIP_NAME_TO_PED_NAME` | `(Blip blip, Entity p1) -> void` | `i32->` | `0x1444EF280` | Stub ignores trailing cell(s) (reads 1/3 script cells) -> calls impl 0x1444EF280. |
| `0x3B648C6FCA9BB8DD` | `0x03C18BB0` | `MISC::_CREATE_SCRIPT_AREA` | `(int p0, Any p1, Any p2) -> Hash` | `i32,u64,u64->u32` | `0x143C20CF0` | p1 (`Any p1` @ +0x8) confirmed as 64-bit `u64` (u64(q64)). 1.0.2.1 stub never reads p2 (`Any p2` @ +0x10) even though scripts pass 3 arg cell(s). |
| `0x6D433D5A67282592` | `0x03C19C00` | `MISC::_HAS_MAP_STATE_PENDING_CHANGE` | `(Hash p0, BOOL p1) -> BOOL` | `u32,_->b` | `0x143C1E530` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x8 (BOOL p1). |
| `0x7BF16C28C4E2235D` | `0x044CAAF0` | `MISC::_TELEMETRY_CREATE_UNIQUE_ID` | `(int threadId, Any p1, Any p2, BOOL p3) -> Any` | `i32,_,_,_->u64` | `0x141993FD0` | Return (`Any`) resolved via x64 disassembly to concrete `u64`. Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x8 (Any p1), +0x10 (Any p2), +0x18 (BOOL p3). |
| `0x4B199C58F61C802A` | `0x044CAB40` | `MISC::_TELEMETRY_EVENT_CREATE` | `(Hash eventType, BOOL p1) -> int` | `u32,_->u32` | `0x141AABA70` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x8 (BOOL p1). |
| `0x1DB1E7D1420C2FDB` | `0x03E928F0` | `MISC::_TEXT_LABEL_TO_STRING` | `(Any* p0, Any p1) -> Any` | `u64,_->u64` | `0x143E94D90` | Return (`Any`) resolved via x64 disassembly to concrete `u64`. Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x8 (Any p1). |
| `0x07B414C1EA578383` | `0x04C154C0` | `NETWORK::NETWORK_SET_VEHICLE_DRIVEN_LOCATION` | `(BOOL p0) -> void` | `_->` | `0x142146990` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x0 (BOOL p0). |
| `0x58BECE7D02A750A7` | `0x04C14700` | `NETWORK::_NETWORK_ACTIVITY_REPORT_RESULT` | `(Hash p0, int p1, BOOL p2, int p3) -> void` | `u32,_,_,_->` | `0x144C1E0C0` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x8 (int p1), +0x10 (BOOL p2), +0x18 (int p3). |
| `0x7CA254F9DFD62ED1` | `0x04C149B0` | `NETWORK::_NETWORK_CHECK_PRIVILEGE_FOR_GAMER_HANDLE` | `(Any* p0, int p1) -> int` | `u64,_->u32` | `0x144C1DFB0` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x8 (int p1). |
| `0xA29B3EAACAEDDFDA` | `0x04BC9A60` | `PAD::ENABLE_CONTROL_ACTION` | `(int p0, Hash p1, BOOL p2) -> void` | `i32,u32->` | `0x144BECC40` | Stub ignores trailing cell(s) (reads 2/3 script cells) -> calls impl 0x144BECC40. |
| `0x34DBCCABDC3002B3` | `0x0445DBE0` | `PATH::GET_CLOSEST_VEHICLE_NODE_WITH_HEADING` | `(Vector3 p0, Vector3* p1, float* p2, int p3, float p4, BOOL p5) -> BOOL` | `v3,u64,u64,i32->b` | `0x145E52580` | Stub only unpacks 5 cell(s), ignoring 2 trailing cell(s) passed by scripts (handlers.tsv=7 cells, vi-natives=7 cells). |
| `0x58088992BEEB1557` | `0x0445E500` | `PATH::GET_NTH_CLOSEST_VEHICLE_NODE_ID_WITH_HEADING` | `(Vector3 p0, int p1, float* p2, int* p3, int p4, float p5, BOOL p6) -> int` | `v3,i32,u64,u64,i32->i32` | `0x141810130` | Stub only unpacks 6 cell(s), ignoring 2 trailing cell(s) passed by scripts (handlers.tsv=8 cells, vi-natives=8 cells). |
| `0x03AC94F6EDA40B54` | `0x0445FF20` | `PATH::IS_POINT_ON_ROAD` | `(Vector3 p0, Vehicle p1) -> BOOL` | `v3->b` | `0x145E52410` | Stub only unpacks 2 cell(s), ignoring 2 trailing cell(s) passed by scripts (handlers.tsv=4 cells, vi-natives=4 cells). |
| `0xF011E5C26FC8F141` | `0x04BC8C20` | `PED::CREATE_GROUP` | `(int p0) -> Entity` | `i32->h` | `0x144BEDC80` | [unused_trailing_params] Trailing parameter slot(s) unread/ignored by 1.0.2.1 x64 stub: p0(int)@+0x0. |
| `0x391D6299CE2E948B` | `0x04460ED0` | `PED::REMOVE_SCENARIO_BLOCKING_AREA` | `(int p0, BOOL p1) -> void` | `i32,b->` | `0x1459D3FA0` | [unused_trailing_params] Trailing parameter slot(s) unread/ignored by 1.0.2.1 x64 stub: p1(BOOL)@+0x8. |
| `0x80307B0A1C8EFD21` | `0x04BCC920` | `PED::_GET_PED_HAS_ANY_CARRIED_ENTITY` | `(Ped p0, BOOL p1, BOOL p2) -> BOOL` | `h,b,b->b` | `0x144BE9B30` | [unused_trailing_params] Trailing parameter slot(s) unread/ignored by 1.0.2.1 x64 stub: p2(BOOL)@+0x18. |
| `0xA65DE3A60F3447F0` | `0x04BD7D80` | `PED::_SET_PED_BLACKBOARD_TIMER` | `(Ped p0, int p1, int p2, BOOL p3) -> void` | `h,i32,i32,b->` | `0x144BE2030` | [unused_trailing_params] Trailing parameter slot(s) unread/ignored by 1.0.2.1 x64 stub: p3(BOOL)@+0x20. |
| `0xC8DA141170B917D8` | `0x04BDBB90` | `PED::_SET_TEMPORARY_POP_CONTROL_SPHERE` | `(Vector3 p0, float p1, float p2) -> void` | `v3,f32,f32->` | `0x144BDF280` | [unused_trailing_params] Trailing parameter slot(s) unread/ignored by 1.0.2.1 x64 stub: p2(float)@+0x18. |
| `0x2A060376D68F6D60` | `0x044FE3D0` | `PLAYER::DISABLE_PLAYER_FIRING` | `(Any p0, BOOL p1) -> void` | `u64,b->` | `0x14451A430` | [unused_trailing_params] Trailing parameter slot(s) unread/ignored by 1.0.2.1 x64 stub: p0(Any)@+0x0, p1(BOOL)@+0x8. |
| `0xA12259A42077DD3A` | `0x04509330` | `PLAYER::START_PLAYER_TELEPORT` | `(int p0, Vector3 p1, float p2, BOOL p3, BOOL p4, BOOL p5, BOOL p6, BOOL p7, BOOL p8) -> void` | `i32,v3,f32,b,b,b,b,b,b->` | `0x141C2D220` | [unused_trailing_params] Trailing parameter slot(s) unread/ignored by 1.0.2.1 x64 stub: p8(BOOL)@+0x48. |
| `0x8D34043E3C6231B9` | `0x0450AC70` | `PLAYER::UPDATE_PLAYER_TELEPORT` | `(int p0, BOOL p1) -> BOOL` | `i32,b->b` | `0x140B17160` | [unused_trailing_params] Trailing parameter slot(s) unread/ignored by 1.0.2.1 x64 stub: p1(BOOL)@+0x8. |
| `0x6B1BD1794A92BE59` | `0x044FBCE0` | `POPULATION::_ADD_AMBIENT_VOLUME_AVOIDANCE_RESTRICTION` | `(Volume p0, Hash p1, int p2, Hash p3, Hash p4, Hash p5, int p6, BOOL p7) -> void` | `i32,u32,i32,u32,u32,u32,i32->` | `0x145C038F0` | Stub only unpacks 7 cell(s), ignoring 1 trailing cell(s) passed by scripts (handlers.tsv=8 cells, vi-natives=8 cells). |
| `0x0FA73EDF06E56BE5` | `0x0445C940` | `POPULATION::_CLEAR_GENERATED_POPULATION_IN_VOLUME` | `(int p0, BOOL p1, BOOL p2) -> void` | `i32,b->` | `0x1458A7B50` | Stub only unpacks 2 cell(s), ignoring 1 trailing cell(s) passed by scripts (handlers.tsv=3 cells, vi-natives=3 cells). |
| `0xAA26284BA753E8C5` | `0x044FE200` | `PROPSET::_DELETE_PROP_SET` | `(Entity p0, BOOL p1, BOOL p2) -> void` | `h,b,_->` | `0x14451A550` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x18 (BOOL p2). |
| `0xE220C2324E227F3C` | `0x04465310` | `SCRIPT::_SUBMIT_SCRIPT_EVENT` | `(Any p0, Any* p1, Any p2) -> void` | `u64,u64->` | `0x1412CB0F0` | Stub only unpacks 2 cell(s), ignoring 1 trailing cell(s) passed by scripts (handlers.tsv=3 cells, vi-natives=3 cells). Upgrades vi-natives Any slot(s) to concrete x64 types: p0@+0x0: Any -> u64 (mov rcx, qword ptr [rcx]). |
| `0xB42B7EB3D84B4BCD` | `0x04464E20` | `STATS::_STATSTRACKER_SET_WANTED_STATUS` | `(Hash p0, BOOL p1, int p2) -> void` | `u32,b,i32->` | `0x14447BDC0` | 1.0.2.1 stub never reads p2 (`int p2` @ +0x10) even though scripts pass 3 arg cells. |
| `0xD1BF6B5B6BD836B2` | `0x0445F790` | `STREAMING::_HAS_SCENARIO_TYPE_LOADED` | `(Hash p0, BOOL p1) -> BOOL` | `u32->b` | `0x144482E40` | Stub only unpacks 1 cell(s), ignoring 1 trailing cell(s) passed by scripts (handlers.tsv=2 cells, vi-natives=2 cells). |
| `0x79CD772A880E4147` | `0x044BF470` | `TASK::GET_SCRIPT_TASK_STATUS` | `(Ped ped, Hash taskNumber, BOOL unused) -> int` | `h,u32,_->i32` | `0x1444F5070` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x18 (BOOL unused). |
| `0xBCAEED0E7626033D` | `0x044C4720` | `TASK::TASK_CLIMB` | `(Ped p0, BOOL p1) -> void` | `h,_->` | `0x1444EB1D0` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x10 (BOOL p1). |
| `0x30660C9711C55BEB` | `0x044C4780` | `TASK::TASK_COMBAT_ANIMAL_CHARGE_PED` | `(Ped p0, Ped p1, Any p2, BOOL p3) -> void` | `h,h,_,_->` | `0x1444EB070` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x20 (Any p2), +0x28 (BOOL p3). |
| `0xFB1F984EF51BF79E` | `0x044C6EF0` | `TASK::TASK_JUMP` | `(Ped p0, BOOL p1) -> void` | `h,_->` | `0x1444E3330` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x10 (BOOL p1). |
| `0x794E332BFAC1C285` | `0x044C7530` | `TASK::TASK_LOOK_AT_ENTITY` | `(Entity p0, Any p1, Any p2, int p3, BOOL p4, int p5, Any p6) -> void` | `h,u64,u64,i32,b,i32,u64->` | `0x1444E1620` | p1 (`Any p1` @ +0x10) confirmed as 64-bit `u64` (u64(q64)). p2 (`Any p2` @ +0x18) confirmed as 64-bit `u64` (u64(GC-ptr)). 1.0.2.1 stub never reads p6 (`Any p6` @ +0x38) even though scripts pass 8 arg cell(s). |
| `0x68117E542D0E3AC3` | `0x044C7670` | `TASK::TASK_PARACHUTE` | `(Ped p0, BOOL p1, BOOL p2) -> void` | `h,_,_->` | `0x1444E14B0` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x10 (BOOL p1), +0x18 (BOOL p2). |
| `0xA3F46D34A1C2DB17` | `0x04BFA1E0` | `TASK::TASK_POLICE` | `(Ped p0, BOOL p1) -> BOOL` | `h,_->b` | `0x144BFB880` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x10 (BOOL p1). |
| `0xA94632D29D2D6E90` | `0x044C7F90` | `TASK::TASK_RELOAD_WEAPON` | `(Ped p0, BOOL p1) -> void` | `h,_->` | `0x1444DF610` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x10 (BOOL p1). |
| `0x27C7F9A4BADBE634` | `0x044C83B0` | `TASK::TASK_SHOCKING_EVENT_REACT` | `(Ped p0, int p1, BOOL p2) -> void` | `h,i32,_->` | `0x1444DE2B0` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x18 (BOOL p2). |
| `0x1AC94F5F9FE8C930` | `0x044C8480` | `TASK::TASK_SKY_DIVE` | `(Ped p0, BOOL p1) -> void` | `h,_->` | `0x1444DE0F0` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x10 (BOOL p1). |
| `0xF78CE8CD753892EB` | `0x044CA590` | `TASK::TASK_WANDER_AND_CONVERSE_WITH_PED` | `(Ped p0, Ped p1, BOOL p2, BOOL p3) -> void` | `h,h->` | `0x1444D4A90` | Stub only unpacks 4 cell(s), ignoring 2 trailing cell(s) passed by scripts (handlers.tsv=6 cells, vi-natives=6 cells). |
| `0x4A471F8B5A8B1353` | `0x0445F110` | `TASK::_GET_SCENARIO_POINT_TIME_TILL_PED_LEAVES` | `(Any p0, Any p1) -> float` | `u64,_->f32` | `0x144483460` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x8 (Any p1). p0 (`Any p0` @ +0x0) resolved via x64 disassembly to concrete `u64`. |
| `0x4A9663B789EF56CA` | `0x044BF750` | `TASK::_GET_VEHICLE_SCRIPT_TASK_STATUS` | `(Vehicle vehicle, int taskNumber, BOOL unused) -> Hash` | `h,i32,_->u32` | `0x1444F4DC0` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x18 (BOOL unused). |
| `0x3CF3A8C6822394F8` | `0x04952B90` | `TASK::_SELECT_ANIM_ITEM` | `(int p0, Vector3 p1, int p2, int p3, int p4, int p5, float p6, Any p7, int p8, int p9, int p10, int p11, int p12, int p13, int p14, int p15, Any* p16, int p17, Any p18, BOOL p19) -> int` | `i32,v3,i32,i32,i32,i32,f32,u64,i32,i32,i32,i32,i32,i32,i32,i32,u64,i32,_,_->i32` | `0x145B55270` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x98 (Any p18), +0xA0 (BOOL p19). p7 (`Any p7` @ +0x40) resolved via x64 disassembly to concrete `u64`. |
| `0xEA985A67AAF84F7A` | `0x044CE510` | `UIAPPS::_UNREGISTER_PAGE_CALLBACK` | `(Hash p0, Any p1) -> void` | `u32->` | `0x14591E9B0` | Stub ignores trailing cell(s) (reads 1/2 script cells) -> calls impl 0x14591E9B0. |
| `0x5D6E3ED8190FB1A0` | `0x04A7EC60` | `VEHICLE::ARE_PLANE_CONTROL_PANELS_INTACT` | `(Vehicle p0, BOOL p1) -> BOOL` | `h->b` | `0x144ABD630` | Reads ONLY 16B handle [rax] (ignores trailing BOOL cell [rax+10h] of 3 script cells) -> calls 0x144ABD630, returns movzx bool. |
| `0x0E6ECF1C245613A7` | `0x04A7EFC0` | `VEHICLE::ATTACH_VEHICLE_TO_CARGOBOB` | `(Entity p0, Entity p1, Any p2, Vector3 p3) -> void` | `h,h->` | `0x144ABD040` | Reads 16B handle [rax] + 16B handle [rax+10h], IGNORES trailing 3 cells (p2, Vector3 p3) of 7 script cells -> calls 0x144ABD040, void return. |
| `0x47C77FC1BD0B5A74` | `0x04A80140` | `VEHICLE::CREATE_PICK_UP_ROPE_FOR_CARGOBOB` | `(Vehicle p0, BOOL p1) -> void` | `h->` | `0x144AB9D60` | Stub only unpacks 2 cell(s), ignoring 1 trailing cell(s) passed by scripts (handlers.tsv=3 cells, vi-natives=3 cells). Reads ONLY 16B handle [rax] (ignores trailing BOOL cell [rax+10h] of 3 script cells) -> calls 0x144AB9D60, void return. |
| `0x62AF3F33444ECB04` | `0x04A8DE20` | `VEHICLE::SET_ALL_VEHICLE_GENERATORS_ACTIVE_IN_AREA` | `(Vector3 p0, Vector3 p1, BOOL p2, BOOL p3) -> void` | `v3,v3,b->` | `0x144AA45B0` | Reads 16B v3 [rax], 16B v3 [rax+10h], bool [rax+20h], IGNORES trailing BOOL [rax+28h] of 6 script cells -> calls 0x144AA45B0, void return. |
| `0xB64B641744189B7C` | `0x04A90610` | `VEHICLE::SET_MISSION_TRAIN_AS_NO_LONGER_NEEDED` | `(Any* p0, BOOL p1) -> void` | `u64->` | `0x144AA1290` | Reads ONLY qword pointer [rax] (ignores trailing BOOL [rax+8] of 2 script cells) -> calls 0x144AA1290, void return. |
| `0x41281B362479E5A8` | `0x02B79070` | `VEHICLE::_RECORD_VEHICLE_DAMAGE_EVENT` | `(Vehicle p0, Any* p1, int p2, Any p3) -> void` | `h,u64,i32->` | `0x142B7A160` | Reads 16B handle [rax], script-stack-guarded u64 ptr [rax+10h], i32 [rax+18h], IGNORES trailing cell [rax+20h] (p3) of 5 script cells -> calls 0x142B7A160, void return. |
| `0x46E0930180CA6E6F` | `0x04A8EAB0` | `VEHICLE::_SET_CLEAR_VEHICLE_DAMAGE` | `(Vehicle p0, BOOL p1) -> void` | `h->` | `0x144A9D780` | Reads ONLY 16B handle [rax] (ignores trailing BOOL cell [rax+10h] of 3 script cells); calls 0x144A9D780 — exact same impl as VEHICLE::SET_VEHICLE_FIXED! |
| `0xEA99CA4EF14873D4` | `0x04A800C0` | `VOLUME::_CREATE_ANTI_GRIEF_VOLUME` | `(Hash p0, Vector3 p1, Vector3 p2, Vector3 p3, BOOL p4) -> Volume` | `u32,v3,v3,v3,_->i32` | `0x144AB9DC0` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x38 (BOOL p4). |
| `0xFF803F19DF75E777` | `0x04A8C470` | `WEAPON::SET_PED_DROPS_INVENTORY_WEAPON` | `(Ped p0, Hash p1, Vector3 p2, BOOL p3) -> void` | `h,u32->` | `0x144AA5990` | Stub reads only 3 of 6 passed script arg cells; completely ignores trailing p2 (Vector3 p2)@+0x18, cell@+0x20, p3 (BOOL p3)@+0x28. |
| `0xB6BD7F776A5B4AEC` | `0x04A8BE80` | `WEAPON::_REMOVE_ALL_PED_WEAPONS_OF_CATEGORY` | `(Ped p0, int category, Hash removeReason) -> void` | `h,i32,u32->` | `0x145F33DC0` | 1.0.2.1 stub never reads p2 (`Hash removeReason` @ +0x18) even though scripts pass 4 arg cells. |
| `0xEA2BB98924C11E6C` | `0x04A8C060` | `WEAPON::_REMOVE_PED_WEAPONS_OF_TYPE` | `(Ped p0, int p1, Any p2) -> void` | `h,i32,u64->` | `0x144AA5F00` | 1.0.2.1 stub never reads p2 (`Any p2` @ +0x18) even though scripts pass 4 arg cells. |

### `scenario_point_16b_low_qword` — 16-Byte Scenario Point (Low Qword Only) (18)

| Hash | RVA | Native | Upstream Signature | Verified x64 Signature | Impl VA | Evidence |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `0x4994306163ABFBE4` | `0x0445FD30` | `PED::IS_PED_USING_THIS_SCENARIO` | `(Ped p0, Entity p1) -> BOOL` | `h,h->b` | `0x144482C30` | [param_type_mismatch] p1@+0x10: vi-natives 16B handle `Entity` but stub reads only 8-byte `q64` (`mov rdi, qword ptr [rax + 0x10]`) |
| `0x69186B2E7BEB8A53` | `0x04461EF0` | `TASK::DOES_SCENARIO_POINT_EXIST` | `(Entity p0) -> BOOL` | `h->b` | `0x14074A2D0` | p0 (`Entity p0` @ +0x0, 2 cells) reads only low 8B `qword [args+0x0]` in 1.0.2.1 stub (high 8B at +0x8 unread). |
| `0xB4957DE3332519CD` | `0x044C8B70` | `TASK::TASK_USE_SCENARIO_POINT` | `(Ped p0, Entity p1, int p2, int p3, BOOL p4, BOOL p5, Hash p6, BOOL p7, float p8, BOOL p9, BOOL p10) -> void` | `h,h,i32,i32,b,b,u32,b,f32,b,b->` | `0x1444DC850` | 16-byte scenario-point handle occupies 2 cells in script bytecode while x64 stub reads only low 8-byte qword (0x18 (upper half of 16B scenario/entity handle)). |
| `0x48F99BB6E9DD9D4D` | `0x0445DB00` | `TASK::_GET_ATTACHED_ENTITY_ID_OF_SCENARIO_POINT` | `(Entity p0) -> unsigned int` | `h->u32` | `0x144486070` | p0 (`Entity p0` @ +0x0, 2 cells) reads only low 8B `qword [args+0x0]` in 1.0.2.1 stub (high 8B at +0x8 unread). |
| `0xAFE15833077E8610` | `0x0445ED80` | `TASK::_GET_SCENARIO_OVERRIDE_HASH` | `(Entity p0) -> Hash` | `h->u32` | `0x1420F3520` | p0 (`Entity p0` @ +0x0) occupies 16B (2 cells) on stack as a `ScenarioPoint` handle; 1.0.2.1 stub loads only low 8B `qword [rax+0x0]` (high 8B unused). |
| `0xDA0E3E5D29E9B856` | `0x0445EED0` | `TASK::_GET_SCENARIO_POINT_ATTACHED_MODEL_SET` | `(Entity scenarioPoint) -> Hash` | `h->i32` | `0x1420F3440` | p0 (`Entity scenarioPoint` @ +0x0, 2 cells) reads only low 8B `qword [args+0x0]` in 1.0.2.1 stub (high 8B at +0x8 unread). |
| `0xB4557A3C46C158E7` | `0x0445EFB0` | `TASK::_GET_SCENARIO_POINT_DIRECTION` | `(Entity p0, BOOL p1) -> float` | `h,b->f32` | `0x1420F33F0` | p0 (`Entity p0` @ +0x0, 2 cells) reads only low 8B `qword [args+0x0]` in 1.0.2.1 stub (high 8B at +0x8 unread). |
| `0x1682C3978B98E9A1` | `0x0445F020` | `TASK::_GET_SCENARIO_POINT_ENTITY` | `(Entity scenarioPoint) -> Entity` | `h->h` | `0x145E524B0` | p0 (`Entity scenarioPoint` @ +0x0, 2 cells) reads only low 8B `qword [args+0x0]` in 1.0.2.1 stub (high 8B at +0x8 unread). |
| `0xCAE602E79CABC8C5` | `0x044601D0` | `TASK::_IS_SCENARIO_INFO_FLAG_SET` | `(Entity p0, int p1) -> BOOL` | `h,i32->b` | `0x144482A10` | p0 (`Entity p0` @ +0x0, 2 cells) reads only low 8B `qword [args+0x0]` in 1.0.2.1 stub (high 8B at +0x8 unread). |
| `0x33332A5EA41F82F3` | `0x04460230` | `TASK::_IS_SCENARIO_OCCUPIED` | `(Entity scenarioPoint, BOOL onlyUsersActuallyAtScenario) -> BOOL` | `h,b->b` | `0x1444826E0` | p0 (`Entity scenarioPoint` @ +0x0, 2 cells) reads only low 8B `qword [args+0x0]` in 1.0.2.1 stub (high 8B at +0x8 unread). |
| `0xA9FF9AF6F33C92BE` | `0x04460290` | `TASK::_IS_SCENARIO_POINT_ACTIVE` | `(Entity p0) -> BOOL` | `h->b` | `0x1420F31F0` | p0 (`Entity p0` @ +0x0) occupies 16B (2 cells) on stack as a `ScenarioPoint` handle; 1.0.2.1 stub loads only low 8B `qword [rax+0x0]` (high 8B unused). |
| `0xDE9F8FD657BAD22C` | `0x04461E80` | `TASK::_SCENARIO_POINT_GET_COORDS` | `(Entity scenarioPoint, BOOL worldSpace) -> Vector3` | `h,b->v3` | `0x1420F3110` | 16-byte scenario-point handle occupies 2 cells in script bytecode while x64 stub reads only low 8-byte qword (0x8 (upper half of 16B scenario/entity handle)). |
| `0xFB06C111111B7D6C` | `0x04462840` | `TASK::_SET_SCENARIO_POINT_ACTIVE` | `(Entity p0, BOOL p1) -> void` | `h,b->` | `0x145E51C50` | p0 (`Entity p0` @ +0x0) occupies 16B (2 cells) on stack as a `ScenarioPoint` handle; 1.0.2.1 stub loads only low 8B `qword [rax+0x0]` (high 8B unused). |
| `0x553C103F196025BF` | `0x044627F0` | `TASK::_SET_SCENARIO_POINT_ALLOW_ATTRACTION` | `(Entity p0, BOOL p1) -> void` | `h,b->` | `0x14447EC40` | p0 (`Entity p0` @ +0x0) occupies 16B (2 cells) on stack as a `ScenarioPoint` handle; 1.0.2.1 stub loads only low 8B `qword [rax+0x0]` (high 8B unused). |
| `0x43E850F1523BAFEF` | `0x04462890` | `TASK::_SET_SCENARIO_POINT_MISSION_CRITICAL` | `(Entity p0, BOOL p1) -> void` | `h,b->` | `0x14447EC00` | p0 (`Entity p0` @ +0x0, 2 cells) reads only low 8B `qword [args+0x0]` in 1.0.2.1 stub (high 8B at +0x8 unread). |
| `0x9AC9E12458B86049` | `0x044628E0` | `TASK::_SET_SCENARIO_POINT_PED_SPAWNING` | `(Entity p0, BOOL p1) -> void` | `h,b->` | `0x14447EBA0` | p0 (`Entity p0` @ +0x0, 2 cells) reads only low 8B `qword [args+0x0]` in 1.0.2.1 stub (high 8B at +0x8 unread). |
| `0xA8D808BA0CA20D9C` | `0x04462930` | `TASK::_SET_SCENARIO_POINT_RADIUS` | `(Entity scenarioPoint, float radius) -> void` | `h,f32->` | `0x14447EB50` | p0 (`Entity scenarioPoint` @ +0x0, 2 cells) reads only low 8B `qword [args+0x0]` in 1.0.2.1 stub (high 8B at +0x8 unread). |
| `0x3DEEA2CBA50E6493` | `0x044689E0` | `TASK::_TASK_SET_SCENARIO_POINT_FLAG` | `(Entity p0, int p1, BOOL p2) -> void` | `h,i32,b->` | `0x1419309F0` | 16-byte scenario-point handle occupies 2 cells in script bytecode while x64 stub reads only low 8-byte qword (0x8 (upper half of 16B scenario/entity handle)). |

### `u32_zext_return_vs_int` — Zero-Extended `u32` Return vs. Signed `int` (28)

| Hash | RVA | Native | Upstream Signature | Verified x64 Signature | Impl VA | Evidence |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `0x82C12348BE8EF532` | `0x04BF3D20` | `AUDIO::GET_CURRENT_TRACK_SOUND_NAME` | `(int p0) -> int` | `i32->u32` | `0x144C08F20` | vi-natives declares signed int return, but x64 stub zero-extends 32-bit JOAAT/unsigned hash via `mov qword [rcx], 0; mov dword [rcx], eax` (impl 0x144C08F20). |
| `0xFB9357464D7135EA` | `0x04BF4A40` | `AUDIO::GET_RADIO_STATION_NAME` | `(int p0) -> int` | `i32->u32` | `0x144C07DD0` | vi-natives declares signed int return, but x64 stub zero-extends 32-bit JOAAT/unsigned hash via `mov qword [rcx], 0; mov dword [rcx], eax` (impl 0x144C07DD0). |
| `0x383462BD52AD0E50` | `0x04BF40D0` | `AUDIO::_GET_ENTITY_RADIO_STATION` | `(Entity p0) -> int` | `h->u32` | `0x144C08790` | vi-natives declares signed int return, but x64 stub zero-extends 32-bit JOAAT/unsigned hash via `mov qword [rcx], 0; mov dword [rcx], eax` (impl 0x144C08790). |
| `0x0329D4DB2FC4C2D5` | `0x04BF48C0` | `AUDIO::_GET_PLAYER_RADIO_STATION_HASH` | `() -> int` | `->u32` | `0x144C07EE0` | vi-natives declares signed int return, but x64 stub zero-extends 32-bit JOAAT/unsigned hash via `mov qword [rcx], 0; mov dword [rcx], eax` (impl 0x144C07EE0). |
| `0xB701846E24BBE5E4` | `0x03CD2020` | `CAMERA::_GET_GAMEPLAY_CAM_STATE_FOR_HASH` | `(Hash p0, int p1) -> int` | `u32,i32->u32` | `0x143CE1FA0` | vi-natives declares signed int return, but x64 stub zero-extends 32-bit return via `mov eax, eax; mov qword [rcx], rax` (impl 0x143CE1FA0). |
| `0x11368BCD95E31E73` | `0x044FBE80` | `GRAPHICS::_ADD_MANAGED_LIGHT` | `() -> int` | `->u32` | `0x14451CF70` | vi-natives declares signed int return, but x64 stub zero-extends 32-bit return via `mov eax, eax; mov qword [rcx], rax` (impl 0x14451CF70). |
| `0xD0487A38CFFAC0C9` | `0x03C06940` | `GRAPHICS::_CREATE_DYNAMIC_TRACKING_TRAIL` | `(Vector3 p0, Vector3 p1, float p2, float p3, BOOL p4, float p5, float p6, float p7, BOOL p8, Entity p9, float p10, float p11, float p12, float p13) -> int` | `v3,v3,f32,f32,b,f32,f32,f32,b,h,f32,f32,f32,f32->u32` | `0x143C35B10` | vi-natives declares signed int return, but x64 stub zero-extends 32-bit return via `mov eax, eax; mov qword [rcx], rax` (impl 0x143C35B10). |
| `0x5A1D052797B8F304` | `0x03C093A0` | `GRAPHICS::_GET_CURRENT_NUMBER_OF_TYPED_DECALS_IN_RANGE` | `(Hash p0, Vector3 p1, float p2) -> int` | `u32,v3,f32->u32` | `0x143C31340` | vi-natives declares signed int return, but x64 stub zero-extends 32-bit return via `mov eax, eax; mov qword [rcx], rax` (impl 0x143C31340). |
| `0x4382DFD9B5266CA6` | `0x03C09410` | `GRAPHICS::_GET_CURRENT_NUMBER_OF_TYPED_DECALS_ON_ENTITY` | `(Entity p0, Hash p1, float p2) -> int` | `h,u32,f32->u32` | `0x143C312C0` | vi-natives declares signed int return, but x64 stub zero-extends 32-bit return via `mov eax, eax; mov qword [rcx], rax` (impl 0x143C312C0). |
| `0x5C24185C34EB3087` | `0x04500150` | `GRAPHICS::_GET_MANAGED_LIGHT_COUNT` | `() -> int` | `->u32` | `0x1445177C0` | vi-natives declares signed int return, but x64 stub zero-extends 32-bit return via `mov eax, eax; mov qword [rcx], rax` (impl 0x1445177C0). |
| `0x93E605BB2CA1AE3F` | `0x045002C0` | `GRAPHICS::_GET_MANAGED_LIGHT_PRESET_COUNT` | `() -> int` | `->u32` | `0x144517750` | vi-natives declares signed int return, but x64 stub zero-extends 32-bit return via `mov eax, eax; mov qword [rcx], rax` (impl 0x144517750). |
| `0x667EB624B4425D48` | `0x03C0C380` | `GRAPHICS::_GET_RENDERTARGET_HASH_OF_MODEL` | `(Any p0, int p1) -> int` | `u64,i32->u32` | `0x143C2DDE0` | vi-natives declares signed int return, but x64 stub zero-extends 32-bit JOAAT/unsigned hash via `mov qword [rcx], 0; mov dword [rcx], eax` (impl 0x143C2DDE0). |
| `0xF29380B47E3A6801` | `0x04505770` | `GRAPHICS::_REMOVE_POSITIONED_LIGHT` | `(int p0) -> int` | `i32->u32` | `0x144513180` | vi-natives declares signed int return, but x64 stub zero-extends 32-bit return via `mov eax, eax; mov qword [rcx], rax` (impl 0x144513180). |
| `0x9608BA7361EBD265` | `0x03C171D0` | `GRAPHICS::_STATUS_OF_DELETE_LOCAL_PHOTO` | `(int p0) -> int` | `i32->u32` | `0x143C22850` | vi-natives declares signed int return, but x64 stub zero-extends 32-bit return via `mov eax, eax; mov qword [rcx], rax` (impl 0x143C22850). |
| `0xFBD63755D7BFF6D3` | `0x03C17230` | `GRAPHICS::_STATUS_OF_LOAD_ALL_GALLERY_PHOTOS` | `() -> int` | `->u32` | `0x143C22840` | vi-natives declares signed int return, but x64 stub zero-extends 32-bit return via `mov eax, eax; mov qword [rcx], rax` (impl 0x143C22840). |
| `0x6B56EBD5447CE98C` | `0x03E88C40` | `HUD::HAS_ADDITIONAL_TEXT_LOADED` | `(int threadId) -> int` | `i32->u32` | `0x143EAEE70` | vi-natives declares signed int return, but x64 stub zero-extends 32-bit JOAAT/unsigned hash via `mov qword [rcx], 0; mov dword [rcx], eax` (impl 0x143EAEE70). |
| `0x333B03B7D4BE2E66` | `0x044BF050` | `HUD::_GET_MESSAGE_REQUEST_STATUS` | `(int type, int requestId) -> int` | `i32,i32->u32` | `0x1413905E0` | vi-natives declares signed int return, but x64 stub zero-extends 32-bit return via `mov eax, eax; mov qword [rcx], rax` (impl 0x1413905E0). |
| `0xF5680C120E9A5A0A` | `0x044BF610` | `HUD::_GET_STORED_MESSAGE_COUNT` | `(int p0) -> int` | `i32->u32` | `0x1444F4F00` | vi-natives declares signed int return, but x64 stub zero-extends 32-bit return via `mov eax, eax; mov qword [rcx], rax` (impl 0x1444F4F00). |
| `0xC3D88B09FDB62E69` | `0x044C1670` | `HUD::_PLAY_HUD_MESSAGE_00` | `(Any* p0) -> int` | `u64->u32` | `0x1444F2860` | vi-natives declares signed int return, but x64 stub zero-extends 32-bit return via `mov eax, eax; mov qword [rcx], rax` (impl 0x1444F2860). |
| `0xE03ED5F3CF89BE78` | `0x044C1730` | `HUD::_PLAY_HUD_MESSAGE_01` | `(Any* p0) -> int` | `u64->u32` | `0x1444F2790` | vi-natives declares signed int return, but x64 stub zero-extends 32-bit return via `mov eax, eax; mov qword [rcx], rax` (impl 0x1444F2790). |
| `0x9E6D7DBA958A3325` | `0x044C17F0` | `HUD::_PLAY_HUD_MESSAGE_02` | `(Any* p0) -> int` | `u64->u32` | `0x1444F2720` | vi-natives declares signed int return, but x64 stub zero-extends 32-bit return via `mov eax, eax; mov qword [rcx], rax` (impl 0x1444F2720). |
| `0x4D217EB6E757EA26` | `0x044C18B0` | `HUD::_PLAY_HUD_MESSAGE_03` | `(Any* p0) -> int` | `u64->u32` | `0x1444F2650` | vi-natives declares signed int return, but x64 stub zero-extends 32-bit return via `mov eax, eax; mov qword [rcx], rax` (impl 0x1444F2650). |
| `0x808D0C83BECE7ACE` | `0x044C1970` | `HUD::_PLAY_HUD_MESSAGE_04` | `(Any* p0) -> int` | `u64->u32` | `0x145A40EF0` | vi-natives declares signed int return, but x64 stub zero-extends 32-bit return via `mov eax, eax; mov qword [rcx], rax` (impl 0x145A40EF0). |
| `0x8087DCA1216118D5` | `0x044C1A30` | `HUD::_PLAY_HUD_MESSAGE_06` | `(Any* p0) -> int` | `u64->u32` | `0x1444F2580` | vi-natives declares signed int return, but x64 stub zero-extends 32-bit return via `mov eax, eax; mov qword [rcx], rax` (impl 0x1444F2580). |
| `0x5E66DD02E54CC35C` | `0x044C1AF0` | `HUD::_PLAY_HUD_MESSAGE_07` | `(Any* p0) -> int` | `u64->u32` | `0x1444F24B0` | vi-natives declares signed int return, but x64 stub zero-extends 32-bit return via `mov eax, eax; mov qword [rcx], rax` (impl 0x1444F24B0). |
| `0x980649006A81A193` | `0x044C1BB0` | `HUD::_PLAY_HUD_MESSAGE_08` | `(Any* p0) -> int` | `u64->u32` | `0x1444F23E0` | vi-natives declares signed int return, but x64 stub zero-extends 32-bit return via `mov eax, eax; mov qword [rcx], rax` (impl 0x1444F23E0). |
| `0xBA7724030088670D` | `0x044C1C70` | `HUD::_PLAY_HUD_MESSAGE_11` | `(Any* p0) -> int` | `u64->u32` | `0x145A50840` | vi-natives declares signed int return, but x64 stub zero-extends 32-bit return via `mov eax, eax; mov qword [rcx], rax` (impl 0x145A50840). |
| `0xDEC439A6D9502CAB` | `0x044C1D30` | `HUD::_PLAY_HUD_MESSAGE_12` | `(Any* p0) -> int` | `u64->u32` | `0x1444F2310` | vi-natives declares signed int return, but x64 stub zero-extends 32-bit return via `mov eax, eax; mov qword [rcx], rax` (impl 0x1444F2310). |

### `any_concrete_type_upgrade` — `Any` -> Concrete x64 Type Upgrade (453)

| Hash | RVA | Native | Upstream Signature | Verified x64 Signature | Impl VA |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `0x6E60C14FB1196778` | `0x04BF3120` | `ANIMSCENE::CREATE_ANIM_SCENE` | `(int sceneHash, Any flags, int playbackListHash, BOOL p3, BOOL p4) -> Any` | `i32,u64,i32,b,b->u64` | `0x144C0D080` |
| `0x9537FF710F2109A1` | `0x04BF3A70` | `ANIMSCENE::_FIND_SCENE_FOR_ENTITY` | `(Entity p0) -> Any` | `h->u64` | `0x144C0BB50` |
| `0x9278B505EEAE400F` | `0x02BB29C0` | `ANIMSCRIPT::_CREATE_BLACKBOARD_BOOL_LISTENER` | `(Any p0, Any p1) -> Any` | `u64,u64->u64` | `0x14081B9A0` |
| `0x07951F625AC95F4E` | `0x02BB2A60` | `ANIMSCRIPT::_CREATE_BLACKBOARD_FLOAT_LISTENER` | `(Any p0, Any p1) -> Any` | `u64,u64->u64` | `0x14081B9A0` |
| `0x43B7B995FD682F72` | `0x02BB2B00` | `ANIMSCRIPT::_CREATE_BLACKBOARD_QUATERNION_LISTENER` | `(Any p0, Any p1) -> Any` | `u64,u64->u64` | `0x14081B9A0` |
| `0x0644E68779ADDFB5` | `0x02BB2BA0` | `ANIMSCRIPT::_CREATE_BLACKBOARD_VECTOR2_LISTENER` | `(Any blackboard, Any key) -> Any` | `u64,u64->u64` | `0x14081B9A0` |
| `0xA64EB6AE4C2C9799` | `0x02BB2C40` | `ANIMSCRIPT::_CREATE_BLACKBOARD_VECTOR_LISTENER` | `(Any p0, Any p1) -> Any` | `u64,u64->u64` | `0x14081B9A0` |
| `0x972F65B47FA3C102` | `0x03ED6EC0` | `ANIMSCRIPT::_CREATE_PROPERTY_LISTENER` | `(Any p0, Any* p1) -> Any` | `u64,u64->u64` | `0x140976E30` |
| `0x677FF584DDFB6EF5` | `0x04BF49F0` | `AUDIO::_GET_RADIO_STATION_INFO` | `(int p0, Any p1) -> void` | `i32,u64->` | `0x144C07E20` |
| `0xBC924BC5DB36A6E2` | `0x04BFA3D0` | `AUDIO::_TRY_GET_BLACKBOARD_DATA_ARRAY` | `(Hash p0, Hash p1) -> Any` | `u32,u32->u64` | `0x144BFB400` |
| `0xED16F67F17EC96DA` | `0x03DDF140` | `BUILTIN::_GET_TYPE_HANDLE` | `(Any* p0) -> Any` | `u64->u64` | `0x143DDFC30` |
| `0x5B66B36A0DF963D0` | `0x03DDF3C0` | `BUILTIN::_START_NEW_SCRIPT_WITH_DELEGATE` | `(Any script, Any args) -> Hash` | `u64,u64->u32` | `0x142098C60` |
| `0x15235934F23A5F99` | `0x03212B70` | `CAMERA::_CREATE_CAMERA_DATA_REQUEST` | `() -> Any` | `->u64` | `0x141B50BD0` |
| `0x4801FE7000EA8EFD` | `0x03212CB0` | `CAMERA::_CREATE_CAMERA_POI` | `() -> Any` | `->u64` | `0x143212D00` |
| `0xAC1459FCF4E74606` | `0x03212B20` | `CAMERA::_CREATE_CAMERA_VIEW_MODE_OVERRIDE` | `() -> Any` | `->u64` | `0x143215D00` |
| `0x4E5018D56E5FBB01` | `0x03212AD0` | `CAMERA::_CREATE_CUSTOM_CAMERA_REQUEST` | `() -> Any` | `->u64` | `0x143216940` |
| `0x78F783259F24AAFF` | `0x03212BC0` | `CAMERA::_CREATE_GAMEPLAY_HINT` | `() -> Any` | `->u64` | `0x145B57CA0` |
| `0xC0D92276715AAD62` | `0x03212C60` | `CAMERA::_CREATE_LETTER_BOX_REQUEST` | `() -> Any` | `->u64` | `0x143213B40` |
| `0x44231ADF1D912AB4` | `0x03212A30` | `CAMERA::_CREATE_PHOTO_MODE_CAMERA` | `() -> Any` | `->u64` | `0x143218750` |
| `0x30362AF8D0FB8956` | `0x032129E0` | `CAMERA::_CREATE_SCRIPTED_SHOT_LOCATION` | `() -> Any` | `->u64` | `0x143219F40` |
| `0xB900CCD4D815908B` | `0x03CD1680` | `CLOCK::_GET_DIFFERENCE_BETWEEN_NOW_AND_TIMESTAMP` | `(int p0, Any p1, Any* p2, Any* p3, Entity p4, Any* p5) -> void` | `i32,u64,u64,u64,i32,u64,u64->` | `0x1413D9C00` |
| `0x7BF294AA422DDE1A` | `0x03CCE6D0` | `COLLECTABLE::_COLLECTABLE_CATEGORY_GET_COLLECTABLES` | `(int p0, int p1, Hash p2) -> Any` | `i32,i32,u32->u64` | `0x14208DF20` |
| `0x6D7D3C8D8C395577` | `0x03CCF3F0` | `COLLECTABLE::_COLLECTABLE_GET_TIME_FOUND` | `(int p0) -> Any` | `i32->u64` | `0x143CE9DB0` |
| `0x39E90BE336D26161` | `0x03CCF550` | `COLLECTABLE::_COLLECTABLE_SET_TIME_FOUND` | `(int p0, Any p1) -> void` | `i32,u64->` | `0x143CE9CD0` |
| `0x7147EE9826BD19E9` | `0x044BBDB0` | `DATABINDING::DATABINDING_ADD_DATA_BOOL_FROM_PATH` | `(Any p0, int p1, BOOL p2) -> Hash` | `u64,i32,b->u32` | `0x1444F93B0` |
| `0xA6F162820AC173A1` | `0x044CCEE0` | `DATABINDING::_REGISTER_OBJECT` | `(Hash p0, Any p1) -> void` | `u32,u64->` | `0x1459D4340` |
| `0x81C0D8996594720F` | `0x044CCFE0` | `DATABINDING::_REGISTER_SCRIPT_POST_CALLBACK` | `(Any p0) -> void` | `u64->` | `0x141501670` |
| `0xFC60D4FAC8B8742B` | `0x044CD030` | `DATABINDING::_REGISTER_SCRIPT_PRE_CALLBACK` | `(Any p0) -> void` | `u64->` | `0x141867CC0` |
| `0x5AF1636DA00F3260` | `0x044CD140` | `DATABINDING::_REGISTER_TYPE` | `(Any type) -> BOOL` | `u64->b` | `0x1420F41D0` |
| `0x471E04DBEAF88D46` | `0x044CD080` | `DATABINDING::_REGISTER_TYPE_FIELD` | `(int key, Any* valueOrType, Any field) -> void` | `i32,u64,u64->` | `0x14133BC10` |
| `0x27562CE5E8973564` | `0x03CD4EF0` | `DATAFILE::_PARSEDDATA_GET_SUBNODES` | `(int p0, int p1, Any p2, Any* p3) -> BOOL` | `i32,i32,u64,u64->b` | `0x141663AA0` |
| `0xBE0CD35CB9D2103D` | `0x03CD5010` | `DATAFILE::_PARSEDDATA_REQUEST_FILE_ASYNC` | `(int p0, Any p1, int p2) -> Any` | `i32,u64,i32->u64` | `0x143CE0B10` |
| `0x6B9D823F6721FBB8` | `0x03CDA490` | `DECORATOR::_DECOR_GET_PLAYER_INDEX` | `(Entity p0, int p1) -> Any` | `h,i32->u64` | `0x143CDAA40` |
| `0x2FAA28C16C830F1C` | `0x03C08AB0` | `ENTITY::_GET_ALL_ATTACHED_ENTITIES` | `(Entity p0) -> Any` | `h->u64` | `0x145DAB260` |
| `0x19ABD85B91CEBB7D` | `0x03C08B10` | `ENTITY::_GET_ALL_ENTITIES_WITH_TAG` | `(int p0, Any p1, int p2, Any* p3) -> Any` | `i32,u64,i32,u64->u64` | `0x143C32140` |
| `0x69BBC28AFCC0AD86` | `0x03C08E50` | `ENTITY::_GET_CARRIABLE_ENTITY_LIST_FROM_PED` | `(Entity p0, int p1, Hash p2) -> Any` | `h,i32,u32->u64` | `0x143C31670` |
| `0x06E02A93249AE9DD` | `0x03C0A1E0` | `ENTITY::_GET_ENTITY_ITEM_HAS_FLAGS` | `(Entity p0, Any flags) -> BOOL` | `h,u64->b` | `0x142084D30` |
| `0xF264E6DA6193AEFB` | `0x03C0B8C0` | `ENTITY::_GET_MATCHING_ENTITIES_IN_SCRIPT_AREA` | `(int scriptArea, ItemSet itemset, int entityType, int flags, Any p4, const char* decorator) -> int` | `i32,i32,i32,i32,u64,u64->i32` | `0x141DB0860` |
| `0x4CE7928F8528FBC5` | `0x04C13CC0` | `ENTITY::_GET_STORED_ENTITIES_OF_ENTITY` | `(Entity p0) -> Any` | `h->u64` | `0x144C1ECC0` |
| `0x51ABEE187023A594` | `0x03C10310` | `ENTITY::_REGISTER_ENTITY_EVENT_HANDLER` | `(Entity p0, int p1, Any p2) -> Entity` | `h,i32,u64->h` | `0x143C2A410` |
| `0x47AD80BB81FD40B6` | `0x03C10210` | `ENTITY::_REGISTER_ENTITY_EVENT_HANDLER_DEFERRED` | `(Entity p0, Hash p1, Any p2) -> Entity` | `h,u32,u64->h` | `0x143C2A4A0` |
| `0xF6EC0E721D91F1EA` | `0x03C10580` | `ENTITY::_REGISTER_INTERACTION_CALLBACK` | `(Entity p0, Any callback) -> BOOL` | `h,u64->b` | `0x143C2A360` |
| `0xF73E2ACAF9E7A743` | `0x03C10760` | `ENTITY::_REGISTER_SCRIPT_ENTITY_EVENT_HANDLER` | `(Entity p0, Any p1, Hash p2) -> Entity` | `h,u64,u32->h` | `0x143C2A250` |
| `0x4EEB383E9AF1CFD9` | `0x03C11090` | `ENTITY::_REMOVE_MAP_ENTITY_EXTENSION` | `(Any p0) -> void` | `u64->` | `0x143C29A00` |
| `0xD03378EF82AED379` | `0x03C12250` | `ENTITY::_SET_ALL_ENTITY_CARRYING_FLAGS` | `(Entity p0, Any flags) -> void` | `h,u64->` | `0x143C28920` |
| `0x58B21C715DBFC527` | `0x03C122B0` | `ENTITY::_SET_ALL_ENTITY_INTERACTION_FLAGS` | `(Entity p0, Any flags) -> void` | `h,u64->` | `0x143C28890` |
| `0xD2E2C85DC0E3A3EA` | `0x03C13F90` | `ENTITY::_SET_ENTITY_INTERACTION_FLAGS` | `(Entity p0, Any flags, BOOL toggle) -> void` | `h,u64,b->` | `0x142083280` |
| `0x0E710EB3F36CCAC4` | `0x03C14A40` | `ENTITY::_SET_ENTITY_OWNER` | `(Entity p0, Any p1) -> void` | `h,u64->` | `0x1418CFF50` |
| `0x2182A6CDBAE7E971` | `0x03C16670` | `ENTITY::_SET_TRACKABLE_MAP_ENTITY_GROUP_ENABLED` | `(Any p0, BOOL p1) -> void` | `u64,b->` | `0x143C23500` |
| `0x700BCB9543335057` | `0x03C08280` | `EVENT::_EVENT_CHECK_PED_TRACKED_EVENTS_FROM_PED` | `(Ped p0, Ped p1, Any p2, Any* p3, BOOL p4) -> BOOL` | `h,h,u64,u64,b->b` | `0x143C32D00` |
| `0x210599E39B0BDC4B` | `0x03C081B0` | `EVENT::_EVENT_CHECK_PED_TRACKED_EVENT_FROM_PED` | `(Ped p0, Ped p1, Any p2, BOOL p3) -> BOOL` | `h,h,u64,b->b` | `0x145520000` |
| `0x7EA9CE4910A25596` | `0x03C07C20` | `GRAPHICS::DRAW_SPRITE_ARX_WITH_UV` | `(Any dict, Any texture, float x, float y, float width, float height, float heading, int red, int green, int blue, int alpha, int p11, float u1, float p13, float u2, float p15) -> void` | `u64,u64,f32,f32,f32,f32,f32,i32,i32,i32,i32,i32,f32,f32,f32,f32->` | `0x143C34910` |
| `0xD5FD8059A5ADD7F7` | `0x03C044E0` | `GRAPHICS::_ADD_DECAL_WITH_PARAMS` | `(Any p0) -> int` | `u64->i32` | `0x143C390B0` |
| `0x3EE3A8EDB00C611A` | `0x03C06A90` | `GRAPHICS::_CREATE_MARKER` | `(Any p0) -> int` | `u64->i32` | `0x143C35A80` |
| `0x9F47B86CD5A28148` | `0x03C07B10` | `GRAPHICS::_DRAW_SCRIPT_SPRITE_WITH_UV` | `(Any dict, int texture, float x, float y, float width, float height, float heading, int red, int green, int blue, int alpha, float u1, float p12, float u2, float p14) -> void` | `u64,i32,f32,f32,f32,f32,f32,i32,i32,i32,i32,f32,f32,f32,f32->` | `0x143C34A60` |
| `0x8D4DB9B0A2CE7065` | `0x03C07D40` | `GRAPHICS::_DRAW_SPRITE_WITH_UV` | `(Any dict, Any texture, float x, float y, float width, float height, float heading, int red, int green, int blue, int alpha, float u1, float p12, float u2, float p14) -> void` | `u64,u64,f32,f32,f32,f32,f32,i32,i32,i32,i32,f32,f32,f32,f32->` | `0x143C345D0` |
| `0x7ED12AA35AEFA0C9` | `0x04500310` | `GRAPHICS::_GET_MANAGED_LIGHT_PRESET_ICON` | `(int p0) -> Any` | `i32->u64` | `0x144517720` |
| `0xB8A42C02BB9A3C2E` | `0x03C11280` | `GRAPHICS::_REMOVE_PARTICLE_FX_FROM_MODEL` | `(Any key) -> void` | `u64->` | `0x143C298E0` |
| `0x37CE04C68AA1A8A0` | `0x04465A10` | `GRAPHICS::_SYNC_TRY_REGISTER_SCREENSHOT_CALLBACK` | `(Any p0) -> void` | `u64->` | `0x14447ACB0` |
| `0xD1E3705136AD7FE8` | `0x0450BF60` | `HUD::UI_PROMPT_SET_TAG` | `(int p0, Any p1) -> void` | `i32,u64->` | `0x14450C240` |
| `0xEA1B663679B66ED1` | `0x03758750` | `HUD::_CREATE_COPY_OF_LOCALIZED_TEXT` | `(Any* p0) -> Any` | `u64->u64` | `0x143759820` |
| `0xF6A70862450D627C` | `0x03758810` | `HUD::_CREATE_EMPTY_LOCALIZED_TEXT` | `() -> Any` | `->u64` | `0x141BDD7E0` |
| `0x2383CE86E9D52467` | `0x037589B0` | `HUD::_CREATE_LOCALIZED_TEXT` | `(int p0, int p1, Any p2) -> Any` | `i32,i32,u64->u64` | `0x143758AE0` |
| `0xD6D72999D007EBF0` | `0x03758870` | `HUD::_CREATE_LOCALIZED_TEXT_FROM_INT` | `(int value) -> Any` | `i32->u64` | `0x143759660` |
| `0x6A8A4B809BEC56D9` | `0x037588D0` | `HUD::_CREATE_LOCALIZED_TEXT_FROM_LABEL_WITH_ARG` | `(int flags, int text_hash, Any p2) -> Any` | `i32,i32,u64->u64` | `0x143759410` |
| `0xC353F42F8DF7CA46` | `0x03758940` | `HUD::_CREATE_LOCALIZED_TEXT_WITH_ARGS` | `(int p0, int p1, Any p2, Any p3) -> Any` | `i32,i32,u64,u64->u64` | `0x143758B00` |
| `0x6F0BCBDE39C5E783` | `0x044BF670` | `HUD::_GET_STORED_MESSAGES` | `(int p0, int p1, int p2) -> Any` | `i32,i32,i32->u64` | `0x1444F4EE0` |
| `0x3D12B03B73A11760` | `0x044BFD00` | `HUD::_INSERT_LIST_MENU_ITEM` | `(Any p0, BOOL p1, BOOL p2, BOOL p3, int p4) -> void` | `u64,b,b,b,i32->` | `0x1444F4860` |
| `0xD508CB8181F36F94` | `0x044BFBC0` | `HUD::_INSERT_LIST_MENU_ITEM_WITH_SUBTEXT` | `(Any p0, Any p1, BOOL p2, BOOL p3, BOOL p4, int p5) -> void` | `u64,u64,b,b,b,i32->` | `0x1444F48C0` |
| `0x018EAFFAA2C501E5` | `0x03758A20` | `HUD::_IS_LOCALIZED_TEXT_EMPTY` | `(Any text) -> BOOL` | `u64->b` | `0x141323480` |
| `0x2FF1727E1E30FCCF` | `0x044CCE90` | `HUD::_REGISTER_DIALOG_CALLBACK` | `(Any callback) -> void` | `u64->` | `0x1444D0F70` |
| `0x586E9365017189CF` | `0x044C1FE0` | `HUD::_REGISTER_UI_MESSAGE_CALLBACK` | `(int p0, Any p1) -> void` | `i32,u64->` | `0x145AFA270` |
| `0x85F3D981AA4FEC6E` | `0x044CD870` | `HUD::_SET_MISSION_HUD_ITEM_SUBTITLE_STRING` | `(Any text) -> void` | `u64->` | `0x1444CF3C0` |
| `0x42E150EA5A2EFDD7` | `0x044CD910` | `HUD::_SET_MISSION_HUD_ITEM_TEXT_STRING` | `(Any p0) -> void` | `u64->` | `0x1444CF360` |
| `0x839E2CE34F6E837D` | `0x044CE240` | `HUD::_SET_PAUSEMAP_MESSAGE` | `(Any p0) -> void` | `u64->` | `0x1444CEF80` |
| `0x8D57FCA15522B1C4` | `0x044CE2F0` | `HUD::_SHOW_DIALOG_WITH_OPTIONS` | `(Hash p0, Hash p1, Any* p2, Hash p3) -> Any` | `u32,u32,u64,u32->u64` | `0x1444CEE80` |
| `0x42687BA33EC86A16` | `0x044CB410` | `HUD::_TEXT_BLOCK_REQUEST_ASYNC` | `(int p0, Any p1, int p2) -> Any` | `i32,u64,i32->u64` | `0x1444D4300` |
| `0x38BD81969E74099C` | `0x044CD400` | `HUD::_UICONTROLLER_GET_MINIGAME_INSTANCE` | `() -> Any` | `->u64` | `0x1444CF580` |
| `0xB89BC0616F45DACC` | `0x044CC260` | `HUD::_UI_CREATE_ITEM_SOURCE` | `() -> Any` | `->u64` | `0x145BDCBC0` |
| `0xE981890A1D04A3A6` | `0x03E85420` | `INTERIOR::_GET_ENTITIES_OF_INTERIOR_ENTITY_SET` | `(int interior, Hash entitySetHash) -> Any` | `i32,u32->u64` | `0x143EB2660` |
| `0x816B3FF0E9A2B799` | `0x03E8A940` | `INVENTORY::INVENTORY_IS_INVENTORY_ITEM_EQUIPPED` | `(int p0, Any p1, BOOL p2) -> Any` | `i32,u64,b->u64` | `0x143EA7410` |
| `0xCB938A84ADA7AA53` | `0x03E829C0` | `INVENTORY::_ADD_INVENTORY_ITEM_TO_PED` | `(Ped ped, int outfitCollection, Any cancellationToken, int taskType) -> Any` | `h,i32,u64,i32->u64` | `0x143EB9110` |
| `0x33E80177B03DA5B6` | `0x03E82A30` | `INVENTORY::_APPLY_INVENTORY_ITEM_TO_PED` | `(Ped ped, Any itemKey, int itemKeyFlags, BOOL modeFlag) -> BOOL` | `h,u64,i32,b->b` | `0x143EB8F90` |
| `0xF1FDDA92A0A0FE0D` | `0x03E893F0` | `INVENTORY::_INVENTORY_CHANGE_LISTENER_CREATE` | `(int inventoryId, Any callback1, Any callback2, Any callback3, Any callback4, Any callback5, Any callback6) -> int` | `i32,u64,u64,u64,u64,u64,u64->i32` | `0x143EAE190` |
| `0x8494376A48A2BF5C` | `0x03E89F00` | `INVENTORY::_INVENTORY_GET_ALL_ITEM_DATA_WITH_ITEMID` | `(int inventoryId, int itemId) -> Any` | `i32,i32->u64` | `0x143EA85F0` |
| `0xEEE1A7927BDBDDFD` | `0x03E8AF20` | `INVENTORY::_INVENTORY_LOOKUP_ITEMS_ASYNC` | `(int inventoryId, Any items, BOOL p2, BOOL p3, Any p4, int resultType) -> Any` | `i32,u64,b,b,u64,i32->u64` | `0x143EA6750` |
| `0x7145869C1D7EF209` | `0x03E8B650` | `INVENTORY::_INVENTORY_TRANSFER_ITEM` | `(int p0, int p1, Any p2, Any p3, Any p4, int p5, Any* p6) -> BOOL` | `i32,i32,u64,u64,u64,i32,u64->b` | `0x143EA55F0` |
| `0xDB7F6CAE1493F80E` | `0x03E8B970` | `INVENTORY::_INVENTORY_VALIDATE_ITEM_LIST` | `(int inventoryId, Any items) -> int` | `i32,u64->i32` | `0x143EA0790` |
| `0x0307BB72CAD44418` | `0x03E8CB50` | `ITEMDATABASE::ITEMDATABASE_FILLOUT_ACQUIRE_COST` | `(int p0, Any p1, int p2) -> BOOL` | `i32,u64,i32->b` | `0x143E9EE30` |
| `0xAE754FE0CAE78C11` | `0x04A836C0` | `ITEMDATABASE::_GET_INSTANCE_ITEMS` | `() -> Any` | `->u64` | `0x14213CB00` |
| `0x0681EF3CF8D7BDD6` | `0x04A84670` | `ITEMDATABASE::_GET_MODEL_ITEMS` | `(Any p0, Any* p1) -> void` | `u64,u64->` | `0x144AAF920` |
| `0x4FB74118B6329EAD` | `0x04A84620` | `ITEMDATABASE::_GET_MODEL_ITEM_KEYS` | `(Any p0, Any* p1) -> void` | `u64,u64->` | `0x144AAFC20` |
| `0x464CBA94B8F82BF2` | `0x04A84730` | `ITEMDATABASE::_GET_MODEL_PART_SCALE` | `(Any p0) -> float` | `u64->f32` | `0x144AAF900` |
| `0xCD3C022E858E82B5` | `0x03E8D3A0` | `ITEMDATABASE::_ITEMDATABASE_GET_BUNDLE_INFO` | `(int p0, Any p1, int p2) -> BOOL` | `i32,u64,i32->b` | `0x143E9D090` |
| `0xFFE079C8E451C6C2` | `0x03E8DD30` | `ITEMDATABASE::_ITEMDATABASE_GET_ITEM_SUBSETS` | `(Hash p0, Any p1, int p2) -> Any` | `u32,u64,i32->u64` | `0x143E9B500` |
| `0xB508B6766FBBCC27` | `0x03C1AEC0` | `LAW::_GET_PED_CRIMES_ENTRY` | `(Entity p0, Any p1, Any* p2) -> BOOL` | `h,u64,u64->b` | `0x142081F90` |
| `0x0D1C6CB33404B6AE` | `0x03E881F0` | `LAW::_GET_WANTED_INCIDENT_INFO` | `(int p0, Any p1, BOOL p2) -> BOOL` | `i32,u64,b->b` | `0x143EAF480` |
| `0xCF65B110D1B61FD3` | `0x03C1B220` | `LAW::_REGISTER_LAW_RECORD_CALLBACK` | `(Any p0) -> void` | `u64->` | `0x143C1BBC0` |
| `0x2979BE146454AA8E` | `0x03C1B270` | `LAW::_REGISTER_LAW_RECORD_UPDATE_CALLBACK` | `(Any p0) -> void` | `u64->` | `0x143C1BBB0` |
| `0x034AA91DFBAF133D` | `0x03C1B330` | `LAW::_REPORT_PED_CRIME_WITH_ID` | `(Entity ped, Any* factionTraceInfo, Any recordId) -> Any` | `h,u64,u64->u64` | `0x143C1B870` |
| `0xC97EB5637561E5B9` | `0x03C1B540` | `LAW::_UNREGISTER_LAW_RECORD_CALLBACK` | `(Any p0) -> void` | `u64->` | `0x143C1B5F0` |
| `0x931FB9A64F52A3C5` | `0x03C1B590` | `LAW::_UNREGISTER_LAW_RECORD_UPDATE_CALLBACK` | `(Any p0) -> void` | `u64->` | `0x143C1B5E0` |
| `0x6D506409F43F5177` | `0x044BC6E0` | `MAP::_BLIP_SET_TEXT` | `(int p0, Any p1) -> void` | `i32,u64->` | `0x1444F85E0` |
| `0x24F432657ED52B5A` | `0x0445CA90` | `MAP::_CLEAR_GROUP_POI_INFO` | `(Any p0, Any* p1) -> void` | `u64,u64->` | `0x144487D00` |
| `0x29CCF77C6C3D946A` | `0x0445CF80` | `MAP::_COMPLETE_POI_VISIT` | `(Any p0) -> void` | `u64->` | `0x1444879F0` |
| `0x80C6E1F184E0E32E` | `0x03E86710` | `MISC::GET_LENGTH_OF_LITERAL_STRING` | `(const char* p0) -> Any` | `u64->u64` | `0x143EB0D20` |
| `0xEBBF995F42C62BAA` | `0x03CCE530` | `MISC::_CLEAR_POSITION_OVERRIDE_FOR_LOCATION_SLOT` | `(Any p0) -> void` | `u64->` | `0x143CEA730` |
| `0xF9E01EE54ADFE622` | `0x03C18B60` | `MISC::_CLEAR_SCRIPT_AREA_OF_ENTITIES` | `(int p0, Any p1) -> void` | `i32,u64->` | `0x14164BB40` |
| `0xCE775B6F898FBB90` | `0x03E83360` | `MISC::_CLEAR_VOLUME_AREA_WITH_FLAGS` | `(int volume, Any flags) -> void` | `i32,u64->` | `0x145972BF0` |
| `0x890F22D957C86D4B` | `0x03212A80` | `MISC::_CREATE_DATA_OBJECT` | `() -> Any` | `->u64` | `0x141CBD830` |
| `0x62B782D3EC007F84` | `0x03ED6F10` | `MISC::_CREATE_KEY_SET` | `(Any* p0, int p1) -> Any` | `u64,i32->u64` | `0x140D6A0D0` |
| `0x7CB2C44217AD78A0` | `0x03E840E0` | `MISC::_FETCH_OUTFIT_COLLECTION_KITS_ASYNC` | `(int collection, Any cancellationToken, int taskType) -> Any` | `i32,u64,i32->u64` | `0x143EB5E50` |
| `0x28C06A9D385C0DAE` | `0x03E84140` | `MISC::_FILL_OUTFIT_COLLECTION_ASYNC` | `(int collection, Any sourceOutfits, Any appearancesA, Any appearancesB, BOOL flag, Any cancellationToken, int taskType) -> Any` | `i32,u64,u64,u64,b,u64,i32->u64` | `0x143EB50E0` |
| `0xA490361132B4E30A` | `0x03E841C0` | `MISC::_FILL_OUTFIT_COLLECTION_WITH_FILTER_ASYNC` | `(int collection, Any sourceOutfits, Any appearances, BOOL flag, Any cancellationToken, int taskType) -> Any` | `i32,u64,u64,b,u64,i32->u64` | `0x143EB4230` |
| `0xA959FDDA343677C8` | `0x03CD0510` | `MISC::_FIND_BLIP_LOCATION_AND_INDEX` | `(int blip) -> Any` | `i32->u64` | `0x143CE3A90` |
| `0xCEEF9DE3BABB7872` | `0x03CD0800` | `MISC::_FIND_CLOSEST_LOCATIONS_OF_TYPE` | `(Vector3 p0, float p1, int p2, BOOL p3, BOOL p4, int p5, Any p6) -> BOOL` | `v3,f32,i32,b,b,i32,u64->b` | `0x143CE33C0` |
| `0x1D08D64CD52A2376` | `0x03CD0770` | `MISC::_FIND_CLOSEST_LOCATIONS_OF_TYPE_WITH_FLAGS` | `(Vector3 p0, float p1, int p2, int p3, int p4, int p5, Any p6) -> BOOL` | `v3,f32,i32,i32,i32,i32,u64->b` | `0x143CE3430` |
| `0x1A48DC6DBBEB4543` | `0x03C18F90` | `MISC::_FIND_SPAWN_POSITION_FOR_PED` | `(Any* outData, Ped p1, Vector3 coords, float radius, int kind, BOOL p5, BOOL p6, Any callback) -> BOOL` | `u64,h,v3,f32,i32,b,b,u64->b` | `0x145C042E0` |
| `0xE8D8030504D180D3` | `0x03E845B0` | `MISC::_FORCE_APPLY_OUTFIT_AND_OVERRIDES_FROM_COLLECTION_TO_PED` | `(int collection, Any outfit, Ped ped, Any override1, Any override2, int flags) -> BOOL` | `i32,u64,h,u64,u64,i32->b` | `0x143EB39E0` |
| `0x445E49C55E96BD9E` | `0x03E84630` | `MISC::_FORCE_APPLY_OUTFIT_FROM_COLLECTION_TO_PED` | `(int collection, Any outfit, Ped ped, int flags) -> BOOL` | `i32,u64,h,i32->b` | `0x143EB3960` |
| `0xB735284B7A23BA3C` | `0x0445DA50` | `MISC::_GET_ALL_ESTATES` | `(int p0, BOOL p1) -> Any` | `i32,b->u64` | `0x1444862C0` |
| `0xDD2D3F7F25C4288A` | `0x0445DAB0` | `MISC::_GET_ALL_OWNED_ESTATE_ITEMS` | `() -> Any` | `->u64` | `0x1444860B0` |
| `0x14530F74F9DD2614` | `0x03C08BD0` | `MISC::_GET_ALL_TERRITORY_DATA` | `() -> Any` | `->u64` | `0x143C318D0` |
| `0x7D0EAC92549AC8DD` | `0x0445DCA0` | `MISC::_GET_CURRENT_OWNED_ESTATES` | `() -> Any` | `->u64` | `0x1420F36F0` |
| `0xB444D69D74E254E2` | `0x0445DC50` | `MISC::_GET_CURRENT_OWNED_ESTATES_FOR_CHARACTER` | `(Hash p0) -> Any` | `u32->u64` | `0x144485D00` |
| `0x38363B4EA1F48A64` | `0x03E85240` | `MISC::_GET_DIRT_TYPE_HASHES` | `() -> Any` | `->u64` | `0x143EB2BD0` |
| `0x953E3D745EBD5F97` | `0x03E85310` | `MISC::_GET_DYNAMIC_HASH_STRING` | `(const char* p0) -> Any` | `u64->u64` | `0x143EB2B50` |
| `0x279EBA5C6B88DD2F` | `0x03E85370` | `MISC::_GET_ELEMENTS_OF_OUTFIT` | `(int outfit, Any outArray, int flags) -> BOOL` | `i32,u64,i32->b` | `0x143EB2840` |
| `0x884A4CF4F8B77332` | `0x03CD1CC0` | `MISC::_GET_ELEMENT_ENTITY_OF_LOCATION` | `(Any p0) -> Entity` | `u64->h` | `0x143CE22D0` |
| `0xE903678CC2989C3D` | `0x03CD1D20` | `MISC::_GET_ELEMENT_ENTRY_HASHES_OF_LOCATION` | `(Any p0) -> Any` | `u64->u64` | `0x143CE20F0` |
| `0xE3FF9B99DC3C21A1` | `0x0445DDE0` | `MISC::_GET_ESTATE_ENTITY_DATA` | `(Hash p0) -> Any` | `u32->u64` | `0x144484D20` |
| `0x53C4A60D683DA651` | `0x0445DF70` | `MISC::_GET_ESTATE_OWNER_CHARACTERS` | `(Hash p0) -> Any` | `u32->u64` | `0x144484AF0` |
| `0xE7622B4886266059` | `0x03E85850` | `MISC::_GET_GARMENT_CATEGORY_AND_CONFLICTS` | `(Any kitAndState, Any* hash, Any* garments) -> BOOL` | `u64,u64,u64->b` | `0x143EB1D10` |
| `0xFE58E801D3E689E1` | `0x03E85960` | `MISC::_GET_GROUP_MEMBER_HASHES` | `(int id) -> Any` | `i32->u64` | `0x143EB1990` |
| `0x8328220B8FBD3BF3` | `0x03C0ADF0` | `MISC::_GET_HASH_LIST_OF_COMPOUND_FACTIONS` | `() -> Any` | `->u64` | `0x143C2F6D0` |
| `0xEE7226110FF2DCC4` | `0x03E85B00` | `MISC::_GET_IDENTIFIERS_OF_KIT_ATTRIBUTE` | `(Any item, int attribute, Any* identifiers) -> BOOL` | `u64,i32,u64->b` | `0x143EB1860` |
| `0xD2FA4DD15D9B71AD` | `0x03E85B60` | `MISC::_GET_INCLUDED_ITEMS_OF_KIT` | `(Any item, Any* includedItems) -> BOOL` | `u64,u64->b` | `0x143EB17B0` |
| `0x417DA746507A12C5` | `0x03E85BC0` | `MISC::_GET_INCLUDED_KITS_FOR_MODEL` | `(int outfit, Any model, Any* kits) -> BOOL` | `i32,u64,u64->b` | `0x143EB15A0` |
| `0xE8BF3A800EA89901` | `0x03E86340` | `MISC::_GET_KIT_ENTRIES_FOR_MODEL` | `(Any model) -> Any` | `u64->u64` | `0x143EB1030` |
| `0x83680C18D6BD6BBF` | `0x03CD2490` | `MISC::_GET_MESSAGE_THREAD_DATA` | `(Hash p0, BOOL* p1) -> Any` | `u32,u64->u64` | `0x14127A480` |
| `0xDE4A3C656620D1D1` | `0x03CD2600` | `MISC::_GET_NEWS_ITEM_INFO` | `(Hash p0, BOOL* p1) -> Any` | `u32,u64->u64` | `0x143CE1E10` |
| `0xA68511918A064CEA` | `0x03CD2660` | `MISC::_GET_NEWS_SOURCE_INFO` | `(Hash p0, BOOL* p1) -> Any` | `u32,u64->u64` | `0x143CE1DE0` |
| `0xB89BD7319094ADD8` | `0x03E86860` | `MISC::_GET_NONFINAL_HASH_FROM_STRING` | `(const char* p0) -> Any` | `u64->u64` | `0x143EB0CD0` |
| `0xEC3033DE5262205E` | `0x03E86B90` | `MISC::_GET_OUTFIT_TAG_HASHES` | `(int tagHash) -> Any` | `i32->u64` | `0x143EB08D0` |
| `0xAEC2F0891F05374F` | `0x0445E570` | `MISC::_GET_OWNED_ESTATE_HASHES_FOR_CHARACTER` | `(int p0, Hash p1, BOOL p2) -> Any` | `i32,u32,b->u64` | `0x144484410` |
| `0x8CAFBB99DFF17B5F` | `0x0445E5D0` | `MISC::_GET_OWNED_ESTATE_LOTS_FOR_CHARACTER` | `(int p0, Hash p1, BOOL p2) -> Any` | `i32,u32,b->u64` | `0x144484130` |
| `0x7C18D4585F0BA630` | `0x03CD2D20` | `MISC::_GET_PERSCHAR_OF_CONTENT_LOCATION_SLOT` | `(Any p0) -> int` | `u64->u32` | `0x143CE1B80` |
| `0xB2D3D1F420EDAE03` | `0x0445E730` | `MISC::_GET_PERSCHAR_OWNED_ITEMS` | `(Hash p0) -> Any` | `u32->u64` | `0x144483DA0` |
| `0x8F82310ED7195F38` | `0x0445E780` | `MISC::_GET_PLAYER_OWNED_ITEMS` | `() -> Any` | `->u64` | `0x144483B70` |
| `0x70B3F63F7CD86634` | `0x0445E8C0` | `MISC::_GET_POINTS_OF_INTEREST_AT_COORDS` | `(Vector3 p0) -> Any` | `v3->u64` | `0x1458BDD90` |
| `0x0AA0D35B0AD89469` | `0x0445EBA0` | `MISC::_GET_REAL_ESTATE_HASHES` | `() -> Any` | `->u64` | `0x1420F35B0` |
| `0x5EC56300AD7D1084` | `0x03E87750` | `MISC::_GET_ROOT_LOCATION_HASHES` | `() -> Any` | `->u64` | `0x143EAFA70` |
| `0x709FD3E754324D2A` | `0x02F1F550` | `MISC::_GET_SCRIPT_AREA_INFO` | `(int p0, Any p1) -> BOOL` | `i32,u64->b` | `0x1414A4930` |
| `0x57DDE4CA53308CAD` | `0x03E877A0` | `MISC::_GET_SCRIPT_CLASS_NAME_HASH_KEY` | `(const char* p0) -> Any` | `u64->u64` | `0x143EAFA50` |
| `0xC301F0251E3B2F53` | `0x03E878E0` | `MISC::_GET_SCRIPT_FIELD_NAME_HASH_KEY` | `(const char* p0) -> Any` | `u64->u64` | `0x143EAF9F0` |
| `0xD37EFD1FF61FC00A` | `0x03E879B0` | `MISC::_GET_SCRIPT_HASH_KEY_64` | `(const char* string) -> Any` | `u64->u64` | `0x143EAF9B0` |
| `0x5B18E7A46F12F62E` | `0x03E87AB0` | `MISC::_GET_SET_LOCATION_HASHES` | `(Hash p0) -> Any` | `u32->u64` | `0x143EAF780` |
| `0x3B786C0D6288906E` | `0x03E87FC0` | `MISC::_GET_TYPED_HASH_KEY_2` | `(const char* p0) -> Any` | `u64->u64` | `0x143EAF5A0` |
| `0x12BE9A65F39CEAC2` | `0x03E88700` | `MISC::_GET_WEATHER_DESCRIPTION` | `(Hash p0) -> Any` | `u32->u64` | `0x143EAF290` |
| `0xB01E03C4CC699E96` | `0x03E88830` | `MISC::_GET_WEATHER_NAME` | `(int p0) -> Any` | `u32->u64` | `0x143EAF1D0` |
| `0x4BDD7280D3CBCA51` | `0x03E887D0` | `MISC::_GET_WEATHER_NAME_AT_NIGHT` | `(int p0) -> Any` | `u32->u64` | `0x143EAF210` |
| `0x702229C7017811F7` | `0x03E82810` | `MISC::_INSERT_OUTFIT_COLLECTION_ITEM` | `(int collection, Any item) -> BOOL` | `i32,u64->b` | `0x143EB9560` |
| `0x3E3C457F9E0D201B` | `0x03E82870` | `MISC::_INSERT_OUTFIT_COLLECTION_NAMED_ITEM` | `(int collection, int name, Any model) -> BOOL` | `i32,i32,u64->b` | `0x143EB94C0` |
| `0xB072DED4B6622B03` | `0x04C144D0` | `MISC::_LOG_EVENT_START` | `(Any p0) -> void` | `u64->` | `0x141AC9560` |
| `0xB632FA114CF4ED4F` | `0x04C14610` | `MISC::_LOG_UI_STATE` | `(Any p0) -> void` | `u64->` | `0x144C1E3C0` |
| `0xB3F48E673F454605` | `0x04C14660` | `MISC::_LOG_VEHICLE_MANAGEMENT` | `(Any p0) -> void` | `u64->` | `0x144C1E360` |
| `0xB82E05472CF0134E` | `0x04C146B0` | `MISC::_LOG_VIBE_OVER` | `(Any p0) -> void` | `u64->` | `0x144C1E0D0` |
| `0xD888AA4834E08439` | `0x03CD4D20` | `MISC::_OVERRIDE_LOCATION_SLOT_COORDS` | `(Any locationSlot, Vector3 coords) -> void` | `u64,v3->` | `0x141BF3280` |
| `0xB330F335BBABBCF7` | `0x045045D0` | `MISC::_QUERY_DATA_ITEM_FIND` | `(Hash p0) -> Any` | `u32->u64` | `0x144514A20` |
| `0x074EB246A5DC4D0B` | `0x03C10460` | `MISC::_REGISTER_GOAL_CONTEXT_CALLBACKS` | `(int p0, Any p1, Any p2) -> void` | `i32,u64,u64->` | `0x143C2A3F0` |
| `0x24B7F84B4D189D25` | `0x03E8EF60` | `MISC::_REMOVE_CONFLICTING_OUTFIT_COLLECTION_ITEMS` | `(int outfitCollection, Any zoneHashes) -> void` | `i32,u64->` | `0x143E99FC0` |
| `0xAAB1DA038E5C18C0` | `0x03E8F570` | `MISC::_REQUEST_OUTFIT_FOR_PED_FROM_KIT` | `(Ped ped, int kit, int kitState, Any cancellationToken, int taskType) -> Any` | `h,i32,i32,u64,i32->u64` | `0x143E98F10` |
| `0xF5232E6708E87849` | `0x03E8F5E0` | `MISC::_REQUEST_OUTFIT_FROM_MODEL` | `(Any modelHash, int outfitHash, Any cancellationToken, int taskType) -> Any` | `u64,i32,u64,i32->u64` | `0x143E98E80` |
| `0x0D705C30D6E46F42` | `0x03E8F640` | `MISC::_REQUEST_OUTFIT_FROM_PED` | `(Ped ped, int outfitHash, Any cancellationToken, int taskType) -> Any` | `h,i32,u64,i32->u64` | `0x143E986C0` |
| `0x9E4F889A82485E21` | `0x03E8F720` | `MISC::_REQUEST_OUTFIT_NAMED` | `(int presetHash, Any cancellationToken, int taskType) -> Any` | `i32,u64,i32->u64` | `0x143E97600` |
| `0x18BF4B8DCC2DA693` | `0x03E8FC80` | `MISC::_RESOLVE_OUTFIT_COLLECTION_FROM_PED` | `(Ped ped, int flags, Any hashes) -> int` | `h,i32,u64->i32` | `0x143E97020` |
| `0xDA34BB10F77B476C` | `0x04A8DB90` | `MISC::_SELECT_WORLD_EVENT_ASYNC` | `(int p0, Any p1, int p2) -> Any` | `i32,u64,i32->u64` | `0x144AA47C0` |
| `0x266536A8D986F4B2` | `0x04A8DC60` | `MISC::_SET_ACTIVITY_CALLBACK` | `(Any p0) -> void` | `u64->` | `0x145B675C0` |
| `0xC564DBE7301F124C` | `0x03E903E0` | `MISC::_SET_DIRT_PRESET_ON_OUTFIT_COLLECTION` | `(int outfitCollection, int preset, Any modelHash) -> BOOL` | `i32,i32,u64->b` | `0x143E96700` |
| `0x65F45909812A5248` | `0x03CD72B0` | `MISC::_SET_ENTITY_FOR_CONTENT_LOCATION_SLOT` | `(Any locationSlot, Entity p1) -> void` | `u64,h->` | `0x141B12D20` |
| `0x5860304CCB943C5F` | `0x04A8FDD0` | `MISC::_SET_INSTANCE_CALLBACK` | `(Any p0) -> void` | `u64->` | `0x145B6F980` |
| `0x14CD904C595AE9FD` | `0x03C1A860` | `MISC::_SET_SCRIPT_AREA_SHAPE` | `(int p0, Any p1) -> BOOL` | `i32,u64->b` | `0x143C1C570` |
| `0x05F33D59170214EA` | `0x03E926B0` | `MISC::_STRING_TO_TEXT_LABEL` | `(Any p0, Any* p1, int p2) -> void` | `u64,u64,i32->` | `0x143E94F90` |
| `0xAC4B7EBCA298778F` | `0x04465500` | `MISC::_SYNC_GET_DATA_BEST_MATCH` | `(Any* p0, Any* p1, Any* p2, Any p3) -> BOOL` | `u64,u64,u64,u64->b` | `0x14447B220` |
| `0xBA779A3EF147D6B7` | `0x044CACA0` | `MISC::_TELEMETRY_EVENT_SET_INT64` | `(int p0, int p1, Any p2) -> void` | `i32,i32,u64->` | `0x141730B90` |
| `0x9904591EFCC89B2E` | `0x044CB240` | `MISC::_TELEMETRY_TRACKED_ACTIVITY_SWITCH` | `(Entity p0, Any p1) -> void` | `h,u64->` | `0x1459B7200` |
| `0x8FA3EB75D0CF4B5B` | `0x03E92E10` | `MISC::_TRY_GET_MATCHING_DISPLAY_MEDIA` | `(Any p0, Any p1, Any* p2) -> BOOL` | `u64,u64,u64->b` | `0x141B81660` |
| `0xE06C2F161AC98A65` | `0x03E93010` | `MISC::_UPDATE_OUTFIT_COLLECTION_ITEM` | `(int collection, Any item) -> BOOL` | `i32,u64->b` | `0x143E94260` |
| `0xB156FF787B8057AC` | `0x04C153E0` | `NETWORK::NETWORK_SET_LOCAL_PLAYER_INVINCIBLE_TIME` | `(Any p0) -> void` | `u64->` | `0x141ABFF00` |
| `0x92024E199580110E` | `0x04C13C10` | `NETWORK::_GET_POSIX_TIME_MS` | `() -> Any` | `->u64` | `0x144C1F0D0` |
| `0x03F702CB2068322B` | `0x03CD02B0` | `OBJECT::DOOR_SYSTEM_GET_IS_PHYSICS_LOADED` | `(Any p0) -> BOOL` | `u64->b` | `0x143CE3B40` |
| `0xB7D41A12927A624F` | `0x03CCD880` | `OBJECT::_ASSOCIATE_DOOR_FLAGS_REQUEST_WITH_SCRIPT` | `(Any p0, BOOL p1, BOOL p2) -> void` | `u64,b,b->` | `0x143CEAFA0` |
| `0xADC134C21B0AB75D` | `0x03CCE120` | `OBJECT::_CLEAR_DOOR_FLAGS_REQUEST` | `(Any p0, BOOL p1) -> void` | `u64,b->` | `0x143CEA910` |
| `0xA1F27C0D57E673AA` | `0x03CCE670` | `OBJECT::_CLOSE_DOOR` | `(Any p0, BOOL p1, int p2) -> void` | `u64,b,i32->` | `0x145DAD990` |
| `0x38DF8677F06E106C` | `0x03E838F0` | `OBJECT::_CREATE_KIT_OBJECT_ASYNC` | `(int item, Vector3 coords, Vector3 rotation, BOOL p3, Any p4, int typeHandle) -> Any` | `i32,v3,v3,b,u64,i32->u64` | `0x143EB6980` |
| `0xCFE5547D536660B1` | `0x03CD09F0` | `OBJECT::_GET_ARE_DOOR_PHYSICS_ACTIVE` | `(Any p0) -> BOOL` | `u64->b` | `0x143CE3230` |
| `0x5ABD65B978E27958` | `0x03CD0A50` | `OBJECT::_GET_ARE_DOOR_UNLOCK_OVERRIDE_SET` | `(Any p0) -> BOOL` | `u64->b` | `0x143CE3210` |
| `0x19C74A0B460288D6` | `0x03CD1C70` | `OBJECT::_GET_DOORS_IN_GROUP` | `(Hash group) -> Any` | `u32->u64` | `0x143CE28B0` |
| `0xC4502554656C40E2` | `0x03CD19D0` | `OBJECT::_GET_DOOR_ENTITY_GROUP` | `(Any door) -> int` | `u64->u32` | `0x143CE2AB0` |
| `0x00D31BCE46639701` | `0x03CD1AA0` | `OBJECT::_GET_DOOR_FROM_ENTITY` | `(Object entity) -> Any` | `h->u64` | `0x143CE29F0` |
| `0xB8F41C8FCC445A9F` | `0x03CD1B00` | `OBJECT::_GET_DOOR_FROM_HASH` | `(int doorHash) -> Any` | `u32->u64` | `0x143CE29D0` |
| `0x582304C39FD40485` | `0x03CD1B50` | `OBJECT::_GET_DOOR_IS_FLAG_SET` | `(Any p0, Any p1) -> BOOL` | `u64,u64->b` | `0x143CE2990` |
| `0x568293CB26F4DBBC` | `0x03CD1BB0` | `OBJECT::_GET_DOOR_OPEN_RATIO` | `(Any p0) -> float` | `u64->f32` | `0x143CE2960` |
| `0xA35FFAE3A19190C1` | `0x03CD1C10` | `OBJECT::_GET_DOOR_TARGET_OPEN_RATIO` | `(Any p0) -> float` | `u64->f32` | `0x143CE2930` |
| `0x0BA017E7BE1AA375` | `0x04C13780` | `OBJECT::_GET_OBJECT_EFFECT_PARAM_FLOAT` | `(Entity p0, int p1, int p2, Any p3) -> BOOL` | `h,i32,i32,u64->b` | `0x144C1FBA0` |
| `0xD74DEAB640ACE9DC` | `0x044BF220` | `OBJECT::_GET_OBJECT_ITEM_ID` | `(Entity p0) -> Any` | `h->u64` | `0x1444F58D0` |
| `0xFE4F0AC3A113154B` | `0x03CD37E0` | `OBJECT::_HAS_DOOR_BEEN_REGISTERED` | `(Any doorId) -> BOOL` | `u64->b` | `0x143CE16F0` |
| `0x6412EED4713A26E5` | `0x03CD39C0` | `OBJECT::_IS_BARRED_DOOR` | `(Any p0) -> BOOL` | `u64->b` | `0x143CE15C0` |
| `0xFB6559CAAF4BB56B` | `0x03CD3A20` | `OBJECT::_IS_BREACHABLE_DOOR` | `(Any p0) -> BOOL` | `u64->b` | `0x143CE1590` |
| `0xDD4AA653EA2F8271` | `0x03CD3A80` | `OBJECT::_IS_BROKEN_DOOR` | `(Any doorId) -> BOOL` | `u64->b` | `0x143CE1560` |
| `0x53E6C6D4AD58F0D5` | `0x03CD4040` | `OBJECT::_IS_DOOR_OPEN` | `(Any p0, float p1) -> BOOL` | `u64,f32->b` | `0x143CE12A0` |
| `0x3ADEA79DDF95AD81` | `0x03CD44A0` | `OBJECT::_IS_LOCKED_DOOR` | `(Any p0) -> BOOL` | `u64->b` | `0x143CE1100` |
| `0xAFA6B4522B4C26F0` | `0x03CD47B0` | `OBJECT::_IS_PED_USING_DOOR` | `(Any doorId) -> BOOL` | `u64->b` | `0x143CE1030` |
| `0xB6A97E8EE814A32A` | `0x03CD4B20` | `OBJECT::_IS_STUCK_DOOR` | `(Any doorId) -> BOOL` | `u64->b` | `0x143CE0FE0` |
| `0xD9EA3C9383EA2D5F` | `0x03CD5910` | `OBJECT::_REGISTER_ON_ANY_DOOR_EVENT` | `(Any callback) -> void` | `u64->` | `0x143CDF8E0` |
| `0x399E0B206844DDFF` | `0x03CD5A00` | `OBJECT::_REGISTER_ON_DOOR_FLAG_CHANGED` | `(Any p0, Any p1) -> void` | `u64,u64->` | `0x143CDF880` |
| `0x313A665390F9BECD` | `0x03CD5A50` | `OBJECT::_REGISTER_ON_DOOR_OPEN_RATIO_CHANGED` | `(Any door, Any callback) -> void` | `u64,u64->` | `0x143CDF860` |
| `0x395269F19E3F424E` | `0x03CD5FF0` | `OBJECT::_REQUEST_SET_DOOR_FLAGS` | `(Any door, BOOL scripted, int flagsToSet, int flagsMask, int flagsExtra) -> void` | `u64,b,i32,i32,i32->` | `0x1417CA540` |
| `0xA2A64F95E82383DD` | `0x03CD6170` | `OBJECT::_RESET_DOOR_ACCESS_GROUP` | `(Any p0) -> void` | `u64->` | `0x143CDF040` |
| `0x3B63083E829E8335` | `0x03CD61C0` | `OBJECT::_RESET_DOOR_ACCESS_TYPE` | `(Any p0) -> void` | `u64->` | `0x143CDF010` |
| `0xCC07BD2C9EB2F4BA` | `0x03CD6120` | `OBJECT::_RESET_DOOR_ENTITY_FLAG` | `(Any door) -> void` | `u64->` | `0x143CDF070` |
| `0xC42EE9A73E81C1EC` | `0x03CD6C60` | `OBJECT::_SET_DOOR_ACCESS_GROUP` | `(Any p0, Hash p1, int p2) -> void` | `u64,u32,i32->` | `0x143CDE450` |
| `0x0D3F1ADC72DBF7CB` | `0x03CD6CB0` | `OBJECT::_SET_DOOR_ACCESS_TYPE` | `(Any p0, Hash p1) -> void` | `u64,u32->` | `0x143CDE410` |
| `0xDD9AF6E8DA22B212` | `0x03CD6D00` | `OBJECT::_SET_DOOR_AUTOMATIC_DISTANCE` | `(Any door, float distance) -> void` | `u64,f32->` | `0x143CDE3D0` |
| `0xCFF9370180BA74AB` | `0x03CD6DB0` | `OBJECT::_SET_DOOR_FLAGS` | `(Any p0, Any p1) -> void` | `u64,u64->` | `0x143CDE060` |
| `0xE7B4FE10ADC1E3B8` | `0x03CD6D50` | `OBJECT::_SET_DOOR_FLAG_ENABLED` | `(Any p0, Any p1, BOOL p2) -> void` | `u64,u64,b->` | `0x143CDE210` |
| `0x1DE879FD25AF2169` | `0x03CD6E00` | `OBJECT::_SET_DOOR_LOCK_STATE` | `(Any door, int state) -> void` | `u64,i32->` | `0x143CDE040` |
| `0xD86113579EC79365` | `0x03CD6E50` | `OBJECT::_SET_DOOR_OPEN_RATIO` | `(Any p0, float p1, BOOL p2, int p3) -> void` | `u64,f32,b,i32->` | `0x14208DA80` |
| `0x47ED6DBD9052004A` | `0x03CD8F50` | `OBJECT::_START_DOOR_SWING_AWAY_FROM_PLAYER` | `(Any p0, float p1, BOOL p2) -> void` | `u64,f32,b->` | `0x143CDC4F0` |
| `0x560B2C8F98982057` | `0x03CD8FB0` | `OBJECT::_START_DOOR_SWING_AWAY_FROM_POSITION` | `(Any p0, float p1, BOOL p2, Vector3 p3) -> void` | `u64,f32,b,v3->` | `0x143CDC490` |
| `0x20EC7702F599BCE0` | `0x03CD9020` | `OBJECT::_START_DOOR_SWING_CLOCKWISE` | `(Any door, float speed, BOOL toggle) -> void` | `u64,f32,b->` | `0x143CDC440` |
| `0x3CE0D06D17E5230F` | `0x03CD9080` | `OBJECT::_START_DOOR_SWING_COUNTERCLOCKWISE` | `(Any door, float speed, BOOL toggle) -> void` | `u64,f32,b->` | `0x143CDC3F0` |
| `0x5372511E1F717AFE` | `0x03CD90E0` | `OBJECT::_START_DOOR_SWING_TOWARDS_POSITION` | `(Any door, float speed, BOOL toggle, Vector3 coords) -> void` | `u64,f32,b,v3->` | `0x143CDC390` |
| `0xEAD93914F4F2AE6F` | `0x04A96890` | `OBJECT::_TRY_GET_OBJECT_GUID` | `(Object p0, Any p1) -> BOOL` | `h,u64->b` | `0x144A99350` |
| `0x8508E2CB3193B91F` | `0x03CD9CC0` | `OBJECT::_UNREGISTER_DOOR_ENTITY_HANDLER` | `(Any door) -> void` | `u64->` | `0x143CDB3C0` |
| `0xCBD31FB762AAE2C8` | `0x03CD9D10` | `OBJECT::_UNREGISTER_DOOR_EVENT_HANDLER` | `(Any door) -> void` | `u64->` | `0x143CDB3B0` |
| `0x281B084452BF53D8` | `0x03CD9D60` | `OBJECT::_UNREGISTER_DOOR_FLAG_CHANGED_HANDLER` | `(Any p0) -> void` | `u64->` | `0x143CDB3A0` |
| `0x7D23A5EF4A67E1DF` | `0x03CD9DB0` | `OBJECT::_UNREGISTER_DOOR_OPEN_RATIO_HANDLER` | `(Any p0) -> void` | `u64->` | `0x143CDB390` |
| `0xA1607A446D5B2865` | `0x04BCB110` | `PAD::_GET_INPUT_ACTION_FOR_SCRIPT` | `(Hash action) -> Any` | `u32->u64` | `0x145BDC690` |
| `0x3C43E9F6C5800962` | `0x0445D6D0` | `PATH::_FIND_CLOSEST_POINT_ON_ROAD` | `(Any p0) -> BOOL` | `u64->b` | `0x144486E30` |
| `0x079672557DDCDDD8` | `0x0445D730` | `PATH::_FIND_CLOSEST_VEHICLE_NODE` | `(Any p0) -> int` | `u64->i32` | `0x141A2E900` |
| `0xD60E129B40A3CD50` | `0x03C0C090` | `PATH::_GET_POINT_OF_ROUTE_IN_GPS_SLOT` | `(int p0, Any* p1, Any p2) -> BOOL` | `i32,u64,u64->b` | `0x143C2DF10` |
| `0xC20997AF2658F6AD` | `0x04469A90` | `PATH::_JUNCTION_GET_ENTRANCE_INFO` | `(int p0, int p1, Any p2) -> BOOL` | `i32,i32,u64->b` | `0x14446C730` |
| `0xD43C85B2C1B32EA3` | `0x04BD2AD0` | `PATH::_NAVMESH_SWAP_IS_LOADED_AT_COORDS` | `(Any swapId, Vector3 coords) -> BOOL` | `u64,v3->b` | `0x144BE67C0` |
| `0xC192853F65E4A3DC` | `0x04462CE0` | `PATH::_SIMULATED_ROUTE_GET_COORD_AND_DIRECTION` | `(int p0, float p1, Any p2, Any p3) -> void` | `i32,f32,u64,u64->` | `0x14447E680` |
| `0x8E9AFE80626AEE27` | `0x04BF10B0` | `PED::_ADD_STREAMED_VEHICLE_ENTRY_REQUEST_FOR_PED` | `(Ped p0, Hash p1, Vehicle p2, int p3, int p4, Any p5) -> BOOL` | `h,u32,h,i32,i32,i32->b` | `0x144C0FFF0` |
| `0x6598E15722018E76` | `0x04BC6CB0` | `PED::_ARE_PED_TARGET_ACTION_DISABLE_FLAGS_SET` | `(Ped p0, Any p1) -> BOOL` | `h,u64->b` | `0x144BEF3D0` |
| `0x886750AC410F0141` | `0x04BC7340` | `PED::_CAN_PED_PICK_UP_ITEM` | `(Ped p0, Any item) -> BOOL` | `h,u64->b` | `0x144BEEEF0` |
| `0x86791FDDB8F1D6FA` | `0x04BC7530` | `PED::_CHANGE_PED_DEFERRED_VALUE` | `(Ped p0, Any value, BOOL p2) -> void` | `h,u64,b->` | `0x144BEED80` |
| `0x9DE5C2D4763927E9` | `0x04BC7FB0` | `PED::_CLEAR_PED_MELEE_ACTION_DISABLE_FLAGS` | `(Ped p0, Any p1) -> void` | `h,u64->` | `0x144BEE650` |
| `0x0C6A7F2CD96BA89A` | `0x04BC8510` | `PED::_CLEAR_PED_TARGET_ACTION_DISABLE_MULTIPLE_FLAGS` | `(Ped p0, Any p1) -> void` | `h,u64->` | `0x144BEE3A0` |
| `0xC66E5C39D8F38065` | `0x04BF31A0` | `PED::_CREATE_ASYNC_PED_INSIDE_VEHICLE` | `(Vehicle p0, int p1, int p2, BOOL p3, BOOL p4, BOOL p5, Any p6, int p7) -> Any` | `h,i32,i32,b,b,b,u64,i32->u64` | `0x144C0C590` |
| `0x648EE3CB2A7716DB` | `0x04BC9980` | `PED::_DOES_VARIATION_FILTER_MATCH_PED` | `(Ped ped, Any filter) -> BOOL` | `h,u64->b` | `0x144BECCC0` |
| `0x3E488E76D2A7A0E1` | `0x03CD1010` | `PED::_GET_COMBAT_GROUP_DEFINITION` | `(int p0, Any p1) -> BOOL` | `i32,u64->b` | `0x143CE3060` |
| `0x21657BA953693A3B` | `0x03E85540` | `PED::_GET_EQUIPPED_ITEM_KIT_DATA_FOR_PED` | `(Ped ped) -> Any` | `h->u64` | `0x143EB21E0` |
| `0xF70DA920004908BA` | `0x04BCD140` | `PED::_GET_PED_KNOWN_LOOT_TABLES` | `(Ped p0) -> Any` | `h->u64` | `0x142145610` |
| `0x05EEB529A39B2789` | `0x04A85DC0` | `PED::_GET_SPORTS_PED_DATA` | `(Ped p0, Any p1) -> void` | `h,u64->` | `0x144AAC860` |
| `0x9C41AE345C272F36` | `0x03E8BFD0` | `PED::_IS_META_PED_VARIATION_REQUEST_VALID` | `(Any handleIdAndToken, int handleKind) -> BOOL` | `u64,i32->b` | `0x143EA03C0` |
| `0x54B629567F80CD9A` | `0x04BD49E0` | `PED::_REQUEST_RAGDOLL_FOR_PED` | `(Ped ped, Any request) -> BOOL` | `h,u64->b` | `0x144BE4600` |
| `0x62B93B18D3732493` | `0x044C3990` | `PED::_SET_PED_ITEM_INTERACTION_OVERRIDE` | `(Ped p0, Any p1, BOOL p2, BOOL p3) -> void` | `h,u64,b,b->` | `0x1444EDAB0` |
| `0x4370DDF79A0D1F61` | `0x04BD9BC0` | `PED::_SET_PED_MELEE_ACTION_DISABLE_MASK` | `(Ped p0, Any p1) -> void` | `h,u64->` | `0x144BE0900` |
| `0x75691FE93672D757` | `0x04BDA880` | `PED::_SET_PED_TARGET_ACTION_DISABLE_MASK` | `(Ped p0, Any p1) -> void` | `h,u64->` | `0x144BE00D0` |
| `0x6938061DC7C7076C` | `0x04BCA2A0` | `PERSCHAR::_FORCE_SPAWN_PERSCHAR_ASYNC` | `(Entity p0, Any p1, int p2) -> Any` | `h,u64,i32->u64` | `0x144BEC250` |
| `0xDA5A36CE85898F68` | `0x04BCDD30` | `PERSCHAR::_GET_PERSCHAR_DISPLAY_NAME` | `(Hash perscharHash) -> Any` | `u32->u64` | `0x144BE9490` |
| `0x3879AA499D7513C7` | `0x04BCDEE0` | `PERSCHAR::_GET_PERSCHAR_LOCALIZED_NAME` | `(Hash perscharHash) -> Any` | `u32->u64` | `0x144BE9430` |
| `0x4A36708A59FA5270` | `0x03E8FA80` | `PERSCHAR::_RESET_SPECIFIC_PERSCHAR_DIRT_ZONES` | `(Hash perscharHash, Any zoneHashes) -> void` | `u32,u64->` | `0x143E97300` |
| `0xB776F68AB1521E6B` | `0x04461C60` | `PERSCHAR::_SAVEGAME_AWAIT_PERSCHAR` | `(int characterHash, int timeoutMs, Any cancellationToken, int callerLine) -> Any` | `i32,i32,u64,i32->u64` | `0x14447F0E0` |
| `0x6616897E9C93C20C` | `0x04461E20` | `PERSCHAR::_SAVEGAME_WAIT_FOR_PLAYER_PERSCHAR` | `(int timeoutMs, Any cancellationToken, int callerLine) -> Any` | `i32,u64,i32->u64` | `0x14447F090` |
| `0xB5A5A173743AAAFC` | `0x04BDADF0` | `PERSCHAR::_SET_PERSCHAR_MODEL` | `(Hash p0, Any p1) -> void` | `u32,u64->` | `0x144BDFB80` |
| `0xB8BE88D853EF6F30` | `0x04BDB050` | `PERSCHAR::_SET_PERSCHAR_VEHICLE_MODEL` | `(int p0, Any p1) -> void` | `i32,u64->` | `0x144BDFA10` |
| `0xCF03D2E7BBA90DD6` | `0x04952B20` | `PHYSICS::_GET_MATERIAL_ID_FROM_BOUND_HANDLE` | `(Any p0) -> Any` | `u64->u64` | `0x144953240` |
| `0xF5DC24FD0C884394` | `0x044614B0` | `PHYSICS::_ROPE_ADD_ATTACHMENT` | `(Entity p0, Any p1, Any p2) -> BOOL` | `h,u64,u64->b` | `0x144480F40` |
| `0x30732038B243CD3B` | `0x04461590` | `PHYSICS::_ROPE_CREATE` | `(Any p0) -> Entity` | `u64->h` | `0x1444801F0` |
| `0x772D41C89A888352` | `0x044617C0` | `PHYSICS::_ROPE_GET_ENTITY_ROPES` | `(Entity p0, int ropeHash, Any outRopes) -> BOOL` | `h,i32,u64->b` | `0x144480040` |
| `0xBE0F39BFDF49C015` | `0x022D3120` | `PLAYER::PLAYER_ID` | `() -> Any` | `->u64` | `0x1418343E0` |
| `0x029900C58121D059` | `0x044FBED0` | `PLAYER::_ADD_INTERACTION_ENTITY_MODEL` | `(Any model) -> void` | `u64->` | `0x1417B81E0` |
| `0xB18B4F1089F9F7DD` | `0x044FC270` | `PLAYER::_ADD_PLAYER_DISCOVERABLE_SUPPRESSION` | `(int player, Any key, int value) -> void` | `i32,u64,i32->` | `0x14451CD80` |
| `0xB7A6FCE3C95BF442` | `0x044FDD70` | `PLAYER::_ADD_PLAYER_INTERACTIVE_FOCUS_AREA_AT_COORDS` | `(int player, Vector3 coords, Hash preset, Any area, Any* params, Vector3 offset, Entity p6, int flags, float heading) -> void` | `i32,v3,u32,u64,u64,v3,h,i32,f32->` | `0x14451B040` |
| `0x1F402CF6851761F3` | `0x044FDA50` | `PLAYER::_ADD_PLAYER_INTERACTIVE_FOCUS_PRESET_AT_COORDS` | `(int p0, Vector3 p1, Hash p2, Any p3, Any* p4, Vector3 p5, Entity p6, int p7, float p8) -> void` | `i32,v3,u32,u64,u64,v3,h,i32,f32->` | `0x14451B3A0` |
| `0x1C4C804DE367770C` | `0x044FDBD0` | `PLAYER::_ADD_PLAYER_INTERACTIVE_FOCUS_PRESET_ON_ENTITY` | `(int p0, Entity p1, Hash p2, Any p3, Any* p4, BOOL p5, Vector3 p6, Entity p7, int p8, float p9, Vector3 p10) -> void` | `i32,h,u32,u64,u64,b,v3,h,i32,f32,v3->` | `0x14451B1D0` |
| `0xF7C6A5E3507AB2AC` | `0x044FC220` | `PLAYER::_ADD_TO_PLAYER_ALT_LIST` | `(int player, Any key, int value) -> void` | `i32,u64,i32->` | `0x14451CDC0` |
| `0xA0A1CFBB9A79C349` | `0x044FCE20` | `PLAYER::_CHANGE_PLAYER_PERSCHAR_ASYNC` | `(Hash p0, BOOL p1, BOOL p2, BOOL p3, Any p4, int p5) -> Any` | `u32,b,b,b,u64,i32->u64` | `0x14451BCD0` |
| `0xDA2DD28D9463378A` | `0x03C09650` | `PLAYER::_GET_DISCOVERABLE_NAME_HASH_FOR_MODEL` | `(Any p0) -> int` | `u64->i32` | `0x1416D1E40` |
| `0x3531BD2E5850AD1F` | `0x044FFFD0` | `PLAYER::_GET_LOOK_DIRECTION` | `() -> Any` | `->v2` | `0x144517860` |
| `0x55413AD8FBD994C2` | `0x04500C70` | `PLAYER::_GET_PLAYER_FITNESS_LEVEL_ENTRY` | `(Hash p0, int p1, int p2, Any* p3) -> Any` | `u32,i32,i32,u64->u64` | `0x1445172A0` |
| `0xA55825FFCF7E16EF` | `0x04500D40` | `PLAYER::_GET_PLAYER_FITNESS_SETTINGS` | `(Any* p0) -> Any` | `u64->u64` | `0x140930000` |
| `0x27BFC989DE9F7B5B` | `0x04500D90` | `PLAYER::_GET_PLAYER_FITNESS_TABLE_ENTRY_BY_ID` | `(Hash p0, int p1, Any* p2) -> Any` | `u32,i32,u64->u64` | `0x144517240` |
| `0x2F989D7004B07C3F` | `0x04500DF0` | `PLAYER::_GET_PLAYER_FITNESS_TABLE_ENTRY_BY_LEVELS` | `(Hash p0, int p1, int p2, Any* p3) -> Any` | `u32,i32,i32,u64->u64` | `0x144517210` |
| `0x2C9D74213EE6EBC6` | `0x04504AD0` | `PLAYER::_REGISTER_GENERIC_INTERACTIVE_FOCUS` | `(Any data) -> Hash` | `u64->u32` | `0x141BE4E80` |
| `0x985271180EE35A67` | `0x04505680` | `PLAYER::_REMOVE_PLAYER_DISCOVERABLE_OVERRIDE` | `(int player, Any key, int value) -> void` | `i32,u64,i32->` | `0x144513230` |
| `0xEEDC4C8A4BC07989` | `0x045056D0` | `PLAYER::_REMOVE_PLAYER_DISCOVERABLE_SUPPRESSION` | `(int player, Any key, int value) -> void` | `i32,u64,i32->` | `0x1445131F0` |
| `0x1932244C80CF42D2` | `0x045071F0` | `PLAYER::_SET_PLAYER_ACTION_LABEL_FOR_HASH` | `(int p0, Any p1, Hash p2, int p3) -> void` | `i32,u64,u32,i32->` | `0x1445118B0` |
| `0x9D082B7562BFD308` | `0x045073F0` | `PLAYER::_SET_PLAYER_ACTION_POINT_CONTEXT_NAME` | `(int p0, Any p1) -> void` | `i32,u64->` | `0x1445116D0` |
| `0xDA932CAEE92F54FB` | `0x045077B0` | `PLAYER::_SET_PLAYER_ACTION_PROMPT_LABEL_TEXT` | `(int action, Any text) -> void` | `i32,u64->` | `0x1445112C0` |
| `0xD27A4E61E75152D3` | `0x04507960` | `PLAYER::_SET_PLAYER_ACTION_PROMPT_PROFILE` | `(int p0, Any p1) -> void` | `i32,u64->` | `0x144511180` |
| `0x6176263D9ADFEB38` | `0x04507B10` | `PLAYER::_SET_PLAYER_ACTION_TARGET_AT_COORDS` | `(Hash type, Vector3 coords, Any flags) -> void` | `u32,v3,u64->` | `0x144510FD0` |
| `0x6462C1BE6BD5B700` | `0x04507B70` | `PLAYER::_SET_PLAYER_ACTION_TARGET_ENTITY` | `(Hash type, Entity p1, Any flags) -> void` | `u32,h,u64->` | `0x144510F50` |
| `0x8D383C0A47FA2ECC` | `0x04A816C0` | `POPULATION::_FORCE_POPULATION_REFRESH_AT_COORDS_TASK` | `(Vector3 coords, int flags, Any cancellationToken, int typeHandle) -> Any` | `v3,i32,u64,i32->u64` | `0x144AB5D70` |
| `0xAACEC5D9D51B3526` | `0x04A81790` | `POPULATION::_FORCE_POPULATION_REFRESH_TASK` | `(int flags, Any cancellationToken, int typeHandle) -> Any` | `i32,u64,i32->u64` | `0x144AB5C70` |
| `0xB43C52820BB931FC` | `0x029CC370` | `SCRIPT::GET_EVENT_DATA` | `(int p0, int p1, Any p2, int p3) -> int` | `i32,i32,u64,i32->i32` | `0x1409D4270` |
| `0x077C944C9453210E` | `0x03212990` | `SCRIPT::_CREATE_ENTITY_OBSERVER` | `() -> Any` | `->u64` | `0x14321C0E0` |
| `0x584E70EE794A16F5` | `0x029CC220` | `SCRIPT::_CREATE_SCRIPT_ARGUMENT_PACKET` | `(Any* args, BOOL flag, Hash program_hash) -> Any` | `u64,b,u32->u64` | `0x1429CE220` |
| `0x48850716AEC19525` | `0x03CCFFC0` | `SCRIPT::_CREATE_SCRIPT_DATA_MANAGER` | `() -> Any` | `->u64` | `0x145A6FB60` |
| `0x973D9118C2C1C3D6` | `0x03212C10` | `SCRIPT::_CREATE_SCRIPT_PED_GROUP` | `() -> Any` | `->u64` | `0x143214450` |
| `0x5C5835CC943D0D9B` | `0x029CC290` | `SCRIPT::_DEQUEUE_EVENTS_IN_GROUP` | `(int p0, Any* p1, Any p2, Any* p3) -> BOOL` | `i32,u64,h->b` | `0x140EE5F70` |
| `0xCF43114C7FD28FEB` | `0x044FEBB0` | `SCRIPT::_FIND_SCRIPT_HANDLER` | `(int p0, Any p1) -> int` | `i32,u64->i32` | `0x141456410` |
| `0xD833EE07CA6271BA` | `0x044FEAE0` | `SCRIPT::_FIND_SCRIPT_HANDLER_WITH_CALLBACK` | `(int p0, Any p1, Any p2) -> int` | `i32,u64,u64->i32` | `0x1420F4E80` |
| `0x28615A54F6695440` | `0x04469090` | `SCRIPT::_GET_LOADED_ROBBERY_SITE_INFO` | `(int p0, Any p1) -> BOOL` | `i32,u64->b` | `0x145E51900` |
| `0x31A680B23ADA811A` | `0x044690F0` | `SCRIPT::_GET_NAMED_ROBBERY_SITE_INFO` | `(Hash p0, Any p1) -> BOOL` | `u32,u64->b` | `0x141C3AA10` |
| `0x030D885829952274` | `0x03DDF0F0` | `SCRIPT::_GET_SCRIPT_TYPE_FROM_ID` | `(Any p0) -> Any` | `u64->u64` | `0x143DDFC50` |
| `0x57CD9BE02CC675FC` | `0x029CC430` | `SCRIPT::_INVOKE_SCRIPT_THREAD_METHOD` | `(int p0, int p1, Any p2) -> Any` | `i32,i32,u64->u64` | `0x1429CD780` |
| `0x9F27CDC3B3F9CCBF` | `0x04503E00` | `SCRIPT::_LOAD_SCRIPT_MODULE_ASYNC` | `(Any p0, int typeHandle) -> Any` | `u64,i32->u64` | `0x144515250` |
| `0x34A1259D3B92244B` | `0x03CD5730` | `SCRIPT::_REGISTER_GAMEMODE_CALLBACK` | `(Any callback) -> void` | `u64->` | `0x145C59C30` |
| `0xAD59FE9380432403` | `0x03CD5780` | `SCRIPT::_REGISTER_GLOBAL_CALLBACK` | `(Any handle) -> void` | `u64->` | `0x143CDFC90` |
| `0x23C6CA4EAF1F38F6` | `0x0450B160` | `SCRIPT::_REGISTER_GLOBAL_SAVE_DATA` | `(Any p0, Any p1, Any* p2) -> void` | `u64,u64,u64->` | `0x145E53930` |
| `0xBAEC6F3F2E276FB6` | `0x04460C20` | `SCRIPT::_REGISTER_HASH_CALLBACK` | `(Hash p0, Any p1) -> void` | `u32,u64->` | `0x144481F70` |
| `0x06553FFF8EA70F66` | `0x0450B2E0` | `SCRIPT::_REGISTER_SAVE_DATA_CALLBACK` | `(Any p0, int p1) -> void` | `u64,i32->` | `0x145867060` |
| `0x10440F8E0FE74B32` | `0x0450B390` | `SCRIPT::_REGISTER_SAVE_DATA_STRUCT` | `(Any p0, Any p1, int p2, Any* p3) -> void` | `u64,u64,i32,u64->` | `0x1417B6790` |
| `0x4EA87858C27B335A` | `0x0450B510` | `SCRIPT::_REGISTER_SAVE_DATA_WRAPPED` | `(Any p0, Any p1, int p2, Any* p3) -> void` | `u64,u64,i32,u64->` | `0x1420F4840` |
| `0xAA91E3E128F036AA` | `0x04505260` | `SCRIPT::_REGISTER_TRACKED_CLIENT` | `() -> Any` | `->u64` | `0x141AA66F0` |
| `0xC1D326E309B1F532` | `0x04461230` | `SCRIPT::_REQUEST_SCRIPT_WITH_NAME_HASH_ASYNC` | `(Hash p0, Any p1, Any p2) -> Any` | `u32,u64,i32->u64` | `0x144481650` |
| `0xDF8574FFC713A109` | `0x029CC670` | `SCRIPT::_SERIALIZE_SCRIPT_OBJECT` | `(Any* p0) -> Any` | `u64->u64` | `0x1429CC6E0` |
| `0x61AFCD525911DC6C` | `0x03E925B0` | `SCRIPT::_START_SCRIPT_TIMER` | `(int p0, int p1, Any p2, int p3) -> Any` | `i32,i32,u64,i32->u64` | `0x145BD3150` |
| `0x6E17E8E6D54EB2D2` | `0x03E92610` | `SCRIPT::_STOP_SCRIPT_TIMER` | `(Any p0) -> void` | `u64->` | `0x1417BB720` |
| `0x9B712EB409038D31` | `0x04465250` | `SCRIPT::_SUBMIT_SCRIPT_EVENT_TO_THREAD` | `(Any p0, Any p1, int p2) -> void` | `u64,u64,i32->` | `0x14447B520` |
| `0x31CF9DDB420738AB` | `0x044666E0` | `SCRIPT::_TAG_GET_ENTRIES_OF_LIST_IN_SCOPE_WITH_LABEL` | `(int label, int list, Hash scope) -> Any` | `i32,i32,u32->u64` | `0x144476A40` |
| `0xE9E2F6F6EAE70607` | `0x04466820` | `SCRIPT::_TAG_GET_HASHES_OF_LIST_IN_SCOPE` | `(int p0, int p1) -> Any` | `i32,i32->u64` | `0x144476300` |
| `0x131BB29DFA1DB33C` | `0x04466B20` | `SCRIPT::_TAG_GET_LIST_HASHES` | `(Hash p0) -> Any` | `u32->u64` | `0x1417B8EA0` |
| `0x347FA2EDFFEA438B` | `0x044673D0` | `SCRIPT::_TAG_GET_PED_DATA` | `(Hash p0, Hash p1, Any p2) -> BOOL` | `u32,u32,u64->b` | `0x144473560` |
| `0x084EA65F90B3C606` | `0x04467550` | `SCRIPT::_TAG_GET_PICKUP_DATA` | `(int p0, int p1, Any p2) -> BOOL` | `i32,i32,u64->b` | `0x144473030` |
| `0xD8EC7AB144E0E2FC` | `0x04467670` | `SCRIPT::_TAG_GET_PROP_DATA` | `(Hash p0, Hash p1, Any p2) -> BOOL` | `u32,u32,u64->b` | `0x144472E40` |
| `0x03E9775F2B4218A4` | `0x04467790` | `SCRIPT::_TAG_GET_SCENARIO_POINT_DATA` | `(Hash p0, int p1, Any p2) -> BOOL` | `u32,i32,u64->b` | `0x144472A80` |
| `0x530F84B8F3334ACC` | `0x04467AC0` | `SCRIPT::_TAG_GET_TRANSFORM` | `(int p0, int p1, Any p2, Any p3) -> BOOL` | `i32,i32,u64,u64->b` | `0x141AC0B80` |
| `0x6D35B9EE98B2FDA3` | `0x04467B20` | `SCRIPT::_TAG_GET_VEHICLE_DATA` | `(Hash p0, Hash p1, Any p2) -> BOOL` | `u32,u32,u64->b` | `0x144471F00` |
| `0x92CC222DF2B386FC` | `0x04467BE0` | `SCRIPT::_TAG_GET_VOLUME_DATA` | `(Hash p0, Hash p1, Any p2) -> BOOL` | `u32,u32,u64->b` | `0x144471D10` |
| `0x71F899B60AD82152` | `0x04467CA0` | `SCRIPT::_TAG_GET_WEAPON_PICKUP_DATA` | `(int p0, int p1, Any p2) -> BOOL` | `i32,i32,u64->b` | `0x144471B20` |
| `0xB3B3ABAD40F11A62` | `0x04468850` | `SCRIPT::_TAG_UPDATE_SCOPE` | `(Hash p0, Hash p1, Any p2) -> void` | `u32,u32,u64->` | `0x14446D830` |
| `0x8BA8C1C246006184` | `0x044687D0` | `SCRIPT::_TAG_UPDATE_SCOPE_ASYNC` | `(Hash p0, Hash p1, Any p2, Any p3, Any p4) -> Any` | `u32,u32,u64,u64,i32->u64` | `0x14446DA20` |
| `0xCA5E5AA9990D1B5D` | `0x04468700` | `SCRIPT::_TAG_UPDATE_SCOPE_ASYNC_WITH_CALLBACK` | `(Hash p0, Hash p1, Any p2, Any* p3) -> void` | `u32,u32,u64,u64->` | `0x14446EA40` |
| `0x03029916C19AE4B1` | `0x04A965A0` | `SCRIPT::_TRY_BEGIN_SCRIPT_INSTANCE_FOR_GUID` | `(Entity p0, Any* p1, Any p2, BOOL p3, BOOL p4) -> int` | `h,u64,u64,b,b->i32` | `0x141B9B970` |
| `0x10793BF8FF8B4B75` | `0x03CD9BE0` | `SCRIPT::_UNREGISTER_CALLBACK_FOR_THIS_SCRIPT` | `(Any callback) -> void` | `u64->` | `0x143CDB670` |
| `0xF25ED533A8CC8962` | `0x03CD9C30` | `SCRIPT::_UNREGISTER_CALLBACK_HANDLER` | `(Any callback) -> void` | `u64->` | `0x143CDB3F0` |
| `0x49FA947272EDF6CF` | `0x0450A9F0` | `SCRIPT::_UNREGISTER_TRACKED_CLIENT` | `(Any p0) -> void` | `u64->` | `0x141AB27D0` |
| `0x50842C300C43409C` | `0x04463000` | `SHAPETEST::_START_SHAPE_TEST_BOX_EXCLUDING_ENTITIES` | `(Vector3 p0, Vector3 p1, Vector3 p2, Any p3, int p4, int p5, int p6) -> int` | `v3,v3,v3,u64,i32,i32,i32->i32` | `0x145E51960` |
| `0xC324BB1B5ACEEFBB` | `0x04C16730` | `SOCIALCLUB::_SC_INBOX_MARK_MESSAGES` | `(Hash feed, int count, Any messageGuids) -> void` | `u32,i32,u64->` | `0x144C1C3B0` |
| `0x5A8349804CB73DEB` | `0x04C16950` | `SOCIALCLUB::_SC_INBOX_RETRIEVE_MESSAGE_AT_INDEX` | `(int p0, int p1, Any p2, BOOL p3) -> BOOL` | `i32,i32,u64,b->b` | `0x144C1BF00` |
| `0x3AC50C3C66808414` | `0x04463C70` | `STATS::_STAT_HUSTLE_RESULT` | `(int p0, int p1, Any p2) -> void` | `i32,i32,u64->` | `0x14447CA80` |
| `0xA2198AE3A7ABEE4B` | `0x04463E40` | `STATS::_STAT_ID_GET_UINT64` | `(Any p0, Any* p1) -> BOOL` | `u64,u64->b` | `0x14447C900` |
| `0x1901FB8088931194` | `0x03C04D30` | `STREAMING::_ADD_PREFETCH_FRUSTUM` | `(Vector3 position, Vector3 direction, float farClip, float nearClip, float p4) -> Any` | `v3,v3,f32,f32,f32->u64` | `0x143C38090` |
| `0x17DD3CABB194332B` | `0x03C0EE90` | `STREAMING::_IS_PREFETCH_FRUSTUM_VALID` | `(Any p0) -> BOOL` | `u64->b` | `0x143C2BAD0` |
| `0x739CE144D3B98AE5` | `0x04460710` | `STREAMING::_LOAD_GUID_ASSET` | `(Any* assetGuid) -> Any` | `u64->u64` | `0x141C3A1C0` |
| `0x87B39BF60F47B847` | `0x044606B0` | `STREAMING::_LOAD_GUID_ASSET_WITH_KEY` | `(Any* p0, Any p1) -> Any` | `u64,u64->u64` | `0x145C72F10` |
| `0x0DD97259FFBCB442` | `0x03C0F580` | `STREAMING::_LOAD_STREAMING_GROUP_ASYNC` | `(int p0, Any p1, Any p2) -> Any` | `i32,u64,i32->u64` | `0x143C2AF30` |
| `0x2FAD4E388F044CC2` | `0x03C101C0` | `STREAMING::_REFRESH_PREFETCH_FRUSTUM` | `(Any p0) -> void` | `u64->` | `0x143C2A530` |
| `0x0E65466DBDACA6B2` | `0x04460C70` | `STREAMING::_REGISTER_MODELS_LOADED_CALLBACK` | `(Any callback, Any models, int flags) -> void` | `u64,u64,i32->` | `0x1416F5CF0` |
| `0x7B6347106A32EFAD` | `0x04469C00` | `STREAMING::_RELEASE_IPL_HASH` | `(Any iplHash) -> void` | `u64->` | `0x14446C1D0` |
| `0xA60E381EC1A27E66` | `0x04460D70` | `STREAMING::_REMOVE_LOADED_GUID_ASSET_WITH_KEY` | `(Any* p0, Any p1) -> void` | `u64,u64->` | `0x144481E80` |
| `0x8D3BF9249A7145EE` | `0x04461000` | `STREAMING::_REQUEST_MODEL_ASYNC` | `(Any p0, Any p1, int p2) -> Any` | `u64,u64,i32->u64` | `0x144481A50` |
| `0x7C6958A17E7DE0FA` | `0x044610B0` | `STREAMING::_REQUEST_NAMED_PTFX_ASSET_ASYNC` | `(Hash p0, Any p1, int p2) -> Any` | `u32,u64,i32->u64` | `0x1444818E0` |
| `0x85F32F00ECA27047` | `0x03C17690` | `STREAMING::_STREAMING_PRESET_GET_CHARACTER_TEXTURE` | `(Hash p0) -> Any` | `u32->u64` | `0x143C22540` |
| `0x7719EC1FF42C12B8` | `0x04468B60` | `STREAMING::_UNLOAD_IPL_HASH` | `(Any p0) -> void` | `u64->` | `0x14446BF60` |
| `0xA199544B1C8095C8` | `0x03C18380` | `STREAMING::_UPDATE_SCRIPTED_PREFETCH_FRUSTUM` | `(Any lightHandle, Vector3 position, Vector3 direction, float p3, float p4, float p5) -> void` | `u64,v3,v3,f32,f32,f32->` | `0x143C217C0` |
| `0x4EF83194F9141FBD` | `0x03E90160` | `TASK::SET_ANIM_FILTER` | `(Any p0, int p1, BOOL p2, int p3) -> void` | `u64,i32,b,i32->` | `0x143E96910` |
| `0xF9BD99BB3DCD64FD` | `0x044C4C90` | `TASK::TASK_ENTER_ANIM_SCENE` | `(Ped p0, AnimScene p1) -> Any` | `h,u64->u64` | `0x1444E98B0` |
| `0x82DA150AC6F1F496` | `0x044C4F90` | `TASK::TASK_FLEE_COORD_VIA` | `(Entity p0, Vector3 p1, Vector3 p2, int p3, Any p4) -> void` | `h,v3,v3,i32,u64->` | `0x1444E9510` |
| `0xEF1B30E2A7FD1F06` | `0x044C51E0` | `TASK::TASK_FLEE_PED_VIA` | `(Entity p0, Entity p1, Vector3 p2, int p3, Any p4) -> void` | `h,h,v3,i32,u64->` | `0x1444E8EC0` |
| `0x5B6F41FD2C24319E` | `0x044C74A0` | `TASK::TASK_LEAVE_VEHICLE` | `(Ped p0, Vehicle p1, int p2, Ped p3, Any p4, int p5) -> void` | `h,h,i32,h,u64,i32->` | `0x1444E1EA0` |
| `0xBEE6BB07F211EB2A` | `0x04952E40` | `TASK::_CREATE_ANIM_CLIP_NODE` | `(Hash p0, float p1, int p2, int p3, int p4, BOOL p5) -> Any` | `u32,f32,i32,i32,i32,b->u64` | `0x14172C8A0` |
| `0x2D63BC57552DFC2E` | `0x04952EA0` | `TASK::_CREATE_ANIM_CLIP_NODE_FROM_DICTIONARY` | `(Hash p0, Hash p1, BOOL p2) -> Any` | `u32,u32,b->u64` | `0x145B17990` |
| `0xF4D1B81FBD5CBDE4` | `0x04953110` | `TASK::_CREATE_ANIM_ITEM_NODE` | `(int p0, float p1, int p2, BOOL p3, BOOL p4, int p5) -> Any` | `i32,f32,i32,b,b,i32->u64` | `0x141D005A0` |
| `0xE977B07DE268D581` | `0x04952EF0` | `TASK::_CREATE_ANIM_MOTION_NODE` | `(Hash p0, Any* p1, int p2, int p3, float p4, int p5, int p6, int p7, Vector3 p8, Vector3 p9, BOOL p10) -> Any` | `u32,u64,i32,i32,f32,i32,i32,i32,v3,v3,b->u64` | `0x145E86770` |
| `0x6E04B883D77C49A1` | `0x04952E00` | `TASK::_CREATE_ANIM_MOTION_PARAMS` | `() -> Any` | `->u64` | `0x1458EE3D0` |
| `0x483A2F32B3F2EC02` | `0x04953170` | `TASK::_CREATE_ANIM_TARGET_NODE` | `(Vector3 p0, Vector3 p1, float p2, float p3, BOOL p4) -> Any` | `v3,v3,f32,f32,b->u64` | `0x142130D70` |
| `0xCB8C91AA3CBCB939` | `0x02E0FDB0` | `TASK::_CREATE_WAYPOINT_RECORDING_PLAYBACK` | `(Entity p0, int p1, int p2, int p3, int p4) -> Any` | `h,i32,i32,i32,i32->u64` | `0x142E12160` |
| `0xADD7AE02C8476ACD` | `0x02E0FE20` | `TASK::_CREATE_WAYPOINT_RECORDING_REQUEST` | `(int p0) -> Any` | `i32->u64` | `0x142E0FE70` |
| `0x996762451A138FFA` | `0x04A85570` | `TASK::_GET_POSITION_ALONG_ROUTE` | `(int p0, float p1, Any* p2, Any p3) -> BOOL` | `i32,f32,u64,u64->b` | `0x144AAE630` |
| `0xABA16E88DDC31078` | `0x044C40D0` | `TASK::_START_ITEM_INTERACTION` | `(Entity p0, Any p1) -> BOOL` | `h,u64->b` | `0x1444EC7D0` |
| `0xE66892DEEDA3D25F` | `0x044C4E30` | `TASK::_TASK_FLEE_COORD_ADVANCED` | `(Entity p0, Vector3 p1, int p2, Any p3, float p4, int p5, Entity p6) -> void` | `h,v3,i32,u64,f32,i32,h->` | `0x145B4DAC0` |
| `0x1DA56D83E2C2BCFF` | `0x044C4ED0` | `TASK::_TASK_FLEE_COORD_VIA_ADVANCED` | `(Entity p0, Vector3 p1, int p2, Vector3 p3, Any p4, float p5, int p6, Entity p7) -> void` | `h,v3,i32,v3,u64,f32,i32,h->` | `0x1444E95E0` |
| `0xEEA36FAE7FABEB0A` | `0x044C5080` | `TASK::_TASK_FLEE_PED_ADVANCED` | `(Entity p0, Entity fleeTarget, int fleeStyle, Any flags, float p4, int p5, Entity p6) -> void` | `h,h,i32,u64,f32,i32,h->` | `0x1444E9250` |
| `0x6387B378476E7A0A` | `0x044C5120` | `TASK::_TASK_FLEE_PED_VIA_ADVANCED` | `(Entity p0, Entity p1, int p2, Vector3 p3, Any p4, float p5, int p6, Entity p7) -> void` | `h,h,i32,v3,u64,f32,i32,h->` | `0x1444E9070` |
| `0xBD5AB7AE2F0DABE6` | `0x044C24E0` | `TXD::_REQUEST_TEXTURE_DICTS_ASYNC` | `(Any txdHashes, Any token, int resultType) -> Any` | `u64,u64,i32->u64` | `0x1444F14C0` |
| `0x6321D48241F15CF0` | `0x04C17B10` | `TXD::_TEXTURE_REQUEST_ASYNC` | `(int p0, int p1, Any* p2, int p3) -> Any` | `i32,i32,u64,i32->u64` | `0x144C189F0` |
| `0xE8AC2129CAFCF569` | `0x04C17C30` | `TXD::_TEXTURE_REQUEST_HAS_FAILED` | `(Any p0, int p1) -> BOOL` | `u64,i32->b` | `0x144C188F0` |
| `0x5884F8A080EB112A` | `0x04C17C90` | `TXD::_TEXTURE_REQUEST_HAS_LOADED` | `(Any p0, int p1) -> BOOL` | `u64,i32->b` | `0x144C188E0` |
| `0x6798EC4CB000A1CB` | `0x044CCF90` | `UIAPPS::_REGISTER_PAGE_CALLBACK` | `(Hash p0, Any p1) -> void` | `u32,u64->` | `0x145BEFFC0` |
| `0x5CD6498ACC3ED36E` | `0x044CD200` | `UIAPPS::_SET_UIAPP_EVENT_HANDLER` | `(int p0, int p1, Any p2) -> void` | `i32,i32,u64->` | `0x1444D0F10` |
| `0x89ED4E3CEB6ADDBD` | `0x044CD3B0` | `UIAPPS::_UIAPP_GET_HANDLE_BY_HASH` | `(int p0) -> Any` | `i32->u64` | `0x145C1C9B0` |
| `0x8B6E7A69382F1CE0` | `0x044CC680` | `UIEVENTS::_EVENTS_UI_NOTIFY_ARRAY_ADDED_AT` | `(Any p0, int p1) -> void` | `u64,i32->` | `0x145915100` |
| `0x320756966C76D04C` | `0x044CC6D0` | `UIEVENTS::_EVENTS_UI_NOTIFY_ARRAY_ADDED_BY_HASH` | `(int p0, Any p1) -> void` | `i32,u64->` | `0x1444D14C0` |
| `0x3E9C0A165D5D2381` | `0x044CC720` | `UIEVENTS::_EVENTS_UI_NOTIFY_ARRAY_ALL_CHANGED` | `(Any array) -> void` | `u64->` | `0x1444D1430` |
| `0xBDA2D65CB47B15BE` | `0x044CC7C0` | `UIEVENTS::_EVENTS_UI_NOTIFY_ARRAY_APPENDED` | `(Any p0) -> void` | `u64->` | `0x1444D1310` |
| `0x11C13DD5C42EF056` | `0x044CC770` | `UIEVENTS::_EVENTS_UI_NOTIFY_ARRAY_APPENDED_BY_HASH` | `(int p0, Any p1) -> void` | `i32,u64->` | `0x1444D13A0` |
| `0xE8F92156D811AA3F` | `0x044CC860` | `UIEVENTS::_EVENTS_UI_NOTIFY_ARRAY_CLEARED` | `(Any p0) -> void` | `u64->` | `0x145A74BB0` |
| `0x94A25E5BB1EDF88E` | `0x044CC810` | `UIEVENTS::_EVENTS_UI_NOTIFY_ARRAY_CLEARED_BY_HASH` | `(int p0, Any p1) -> void` | `i32,u64->` | `0x1444D12C0` |
| `0xB780F85471953647` | `0x044CC900` | `UIEVENTS::_EVENTS_UI_NOTIFY_ARRAY_REMOVED_AT` | `(Any p0, int p1) -> void` | `u64,i32->` | `0x145E526E0` |
| `0x48F7582B86E94FA9` | `0x044CC8B0` | `UIEVENTS::_EVENTS_UI_NOTIFY_ARRAY_REMOVED_AT_BY_HASH` | `(int p0, Any p1, int p2) -> void` | `i32,u64,i32->` | `0x1444D1230` |
| `0x635B9DBEC306DF1D` | `0x044CC9A0` | `UIEVENTS::_EVENTS_UI_NOTIFY_FIELD_CHANGED` | `(Any field) -> void` | `u64->` | `0x141517F10` |
| `0x329EE9EE5730DA8C` | `0x044CC950` | `UIEVENTS::_EVENTS_UI_NOTIFY_FIELD_CHANGED_BY_HASH` | `(int sourceHash, Any field) -> void` | `i32,u64->` | `0x1444D1200` |
| `0x507C851CDE6B95C6` | `0x044CCAB0` | `UIEVENTS::_EVENTS_UI_NOTIFY_OBJECT_CHANGED` | `(Any object) -> void` | `u64->` | `0x1444D1190` |
| `0x73E57080F44AEB90` | `0x044CC9F0` | `UIEVENTS::_EVENTS_UI_NOTIFY_OBJECT_CHANGED_BY_HASH` | `(Hash sourceHash, Any p1) -> void` | `u32,u64->` | `0x1444D11D0` |
| `0xBB8C275AF34A2E1E` | `0x044CD4F0` | `UILOG::UILOG_SET_CACHED_OBJECTIVE` | `(Any text) -> void` | `u64->` | `0x1444CF500` |
| `0x18E48FD30685E9FA` | `0x04A82D90` | `VEHICLE::GET_DISPLAY_NAME_FROM_VEHICLE_MODEL` | `(Any p0) -> int` | `u64->u32` | `0x144AB2A70` |
| `0x0ED48AFE8A2DE9E3` | `0x04A83FD0` | `VEHICLE::GET_MAKE_NAME_FROM_VEHICLE_MODEL` | `(Any p0) -> Any` | `u64->u64` | `0x144AB1440` |
| `0xCAC92F6C14265773` | `0x04A85930` | `VEHICLE::GET_RANDOM_VEHICLE_BACK_BUMPER_IN_SPHERE` | `(Vector3 p0, float p1, Any p2, int p3, Entity p4) -> Entity` | `v3,f32,u64,i32,h->h` | `0x144AADA30` |
| `0x067936C0C47A72C9` | `0x04A859C0` | `VEHICLE::GET_RANDOM_VEHICLE_FRONT_BUMPER_IN_SPHERE` | `(Vector3 p0, float p1, Any p2, int p3, Entity p4) -> Entity` | `v3,f32,u64,i32,h->h` | `0x144AAD9E0` |
| `0x9BF5426069120B2A` | `0x04A85A50` | `VEHICLE::GET_RANDOM_VEHICLE_IN_SPHERE` | `(Vector3 p0, float p1, Any p2, int p3) -> Entity` | `v3,f32,u64,i32->h` | `0x144AAD620` |
| `0x295D8BE7A3545C70` | `0x04A86280` | `VEHICLE::GET_VEHICLE_CLASS_FROM_NAME` | `(Any p0) -> Hash` | `u64->u32` | `0x144AAC230` |
| `0xD7CA5AE9D45F5198` | `0x04A89720` | `VEHICLE::IS_THIS_MODEL_A_BICYCLE` | `(Any p0) -> BOOL` | `u64->b` | `0x14213BE90` |
| `0xDEDA33888CCE42E0` | `0x04A89780` | `VEHICLE::IS_THIS_MODEL_A_BIKE` | `(Any p0) -> BOOL` | `u64->b` | `0x14213BE40` |
| `0x6241EB3F464A92E9` | `0x04A898A0` | `VEHICLE::IS_THIS_MODEL_A_CAR` | `(Any p0) -> BOOL` | `u64->b` | `0x14213BD70` |
| `0xB9874E62FB539C94` | `0x04A89900` | `VEHICLE::IS_THIS_MODEL_A_HELI` | `(Any p0) -> BOOL` | `u64->b` | `0x14213BD20` |
| `0x535078529427C5E3` | `0x04A89960` | `VEHICLE::IS_THIS_MODEL_A_PLANE` | `(Any p0) -> BOOL` | `u64->b` | `0x14213BCE0` |
| `0xEAFCEB0E8164EABF` | `0x04A899C0` | `VEHICLE::IS_THIS_MODEL_A_QUADBIKE` | `(Any p0) -> BOOL` | `u64->b` | `0x14213BCA0` |
| `0x1A15286F2D390FFA` | `0x04A80E20` | `VEHICLE::_DOES_VEHICLE_HAVE_ANY_TAG` | `(Vehicle p0, Any tags) -> BOOL` | `h,u64->b` | `0x14213D4D0` |
| `0x59FFCC19B9968A8C` | `0x04A81070` | `VEHICLE::_DOES_VEHICLE_MODEL_HAVE_ALL_TAGS` | `(Any p0, Any p1) -> BOOL` | `u64,u64->b` | `0x14213D330` |
| `0xEE98B7EB81B808CC` | `0x04A810D0` | `VEHICLE::_DOES_VEHICLE_MODEL_HAVE_ANY_TAG` | `(Any p0, Any p1) -> BOOL` | `u64,u64->b` | `0x14213D1E0` |
| `0x9069370E191C5863` | `0x04A81B90` | `VEHICLE::_GET_ALL_VEHICLE_MODEL_TAGS` | `(Any p0, Any* p1) -> void` | `u64,u64->` | `0x144AB5510` |
| `0x0E0FD900737C79F8` | `0x04A84430` | `VEHICLE::_GET_MOD_ITEMS_FOR_SLOT` | `(Vehicle p0, Hash slot, Any filter, Any* outItems) -> void` | `h,u32,u64,u64->` | `0x144AB0790` |
| `0x0655B748BDA840CC` | `0x04A85AD0` | `VEHICLE::_GET_RANDOM_VEHICLE_IN_XY_AREA` | `(float x, float y, float z, float radius, Any model) -> Vehicle` | `f32,f32,f32,f32,u64->h` | `0x144AAD180` |
| `0xD4FDD90280068F62` | `0x04A85B50` | `VEHICLE::_GET_RESULT_OF_VEHICLE_QUERY_ASYNC` | `(Vehicle p0, int p1, BOOL p2, BOOL p3, Any p4, int p5) -> Any` | `h,i32,b,b,u64,i32->u64` | `0x144AACF80` |
| `0x5339989DC27B1523` | `0x04A86020` | `VEHICLE::_GET_VEHICLE_ARCHETYPE_FROM_INDEX` | `(int index) -> Any` | `i32->u64` | `0x144AAC670` |
| `0xC25D404CF77FA2CD` | `0x04A868A0` | `VEHICLE::_GET_VEHICLE_MAKE_NAME_HASH_FROM_MODEL` | `(Any p0) -> Hash` | `u64->u32` | `0x144AAB990` |
| `0xF5794C05D9290ABC` | `0x04A86A10` | `VEHICLE::_GET_VEHICLE_MAKE_TEXTURE` | `(Vehicle p0) -> Any` | `h->u64` | `0x144AAB310` |
| `0x745232A5EAF4CDBF` | `0x04A86CA0` | `VEHICLE::_GET_VEHICLE_MODEL_FROM_ITEM` | `(int p0) -> Any` | `i32->u64` | `0x144AAAD00` |
| `0x3A3276E85EA2736E` | `0x02B78EA0` | `VEHICLE::_GET_VEHICLE_PART_PARAMETER` | `(Vehicle p0, int p1, Hash p2) -> Any` | `h,i32,u32->u64` | `0x142B7B080` |
| `0xD8BAC4EDE0891D4C` | `0x04A895F0` | `VEHICLE::_IS_ROUTE_VEHICLE_GOING_WRONG_WAY` | `(Vehicle p0, Any outMovingFast, Any outReversing) -> BOOL` | `h,u64,u64->b` | `0x144AA7DC0` |
| `0x68495DFA15517D68` | `0x04A8A4E0` | `VEHICLE::_IS_VEHICLE_PRESET_ITEM_FOR_KEY` | `(Any p0, Hash p1) -> BOOL` | `u64,u32->b` | `0x144AA7270` |
| `0xD6AEBF3B054E328C` | `0x04A8A5A0` | `VEHICLE::_IS_VEHICLE_RECORD_ITEM_FOR_KEY` | `(Any p0, Hash p1) -> BOOL` | `u64,u32->b` | `0x144AA70A0` |
| `0x1D9249664F42B3DC` | `0x03826B40` | `VEHICLE::_SET_VEHICLE_ACTION_CALLBACKS` | `(Vehicle p0, Any p1, Any p2, Any p3) -> void` | `h,u64,u64,u64->` | `0x145A82370` |
| `0xCE8D72FFBB04E340` | `0x03826AE0` | `VEHICLE::_SET_VEHICLE_CONTROL_INPUT_ENABLED` | `(Vehicle p0, Any input, BOOL toggle) -> void` | `h,u64,b->` | `0x143826C90` |
| `0x67ECBD982B3D09A5` | `0x038268E0` | `VEHICLE::_SET_VEHICLE_CONTROL_INPUT_FLOAT` | `(Vehicle p0, Any p1, float p2, int p3) -> void` | `h,u64,f32,i32->` | `0x145D96B10` |
| `0xB400FB7162A3A5BE` | `0x03826940` | `VEHICLE::_SET_VEHICLE_CONTROL_INPUT_INT` | `(Vehicle p0, Any p1, int p2, int p3) -> void` | `h,u64,i32,i32->` | `0x145D96A80` |
| `0x42BCC36F0815FE67` | `0x038269A0` | `VEHICLE::_TRY_GET_VEHICLE_CONTROL_INPUT_INT` | `(Vehicle p0, Any p1, Any* p2) -> BOOL` | `h,u64,u64->b` | `0x143826E60` |
| `0x2FB102F52A8CC950` | `0x03826A10` | `VEHICLE::_TRY_GET_VEHICLE_CONTROL_INPUT_VALUE` | `(Vehicle p0, Any p1, Vector3* p2) -> BOOL` | `h,u64,u64->b` | `0x143826D90` |
| `0xABC5EDE96572F653` | `0x04A8D6F0` | `VOLUME::REQUEST_VOLUME_LOCK_WITH_ARGS` | `(Any p0) -> Hash` | `u64->u32` | `0x141907F60` |
| `0xE9287C410F231E23` | `0x04A81130` | `VOLUME::_DOES_VOLUME_EXIST_IN_AREA` | `(Vector3 coords, float radius, Any types) -> BOOL` | `v3,f32,u64->b` | `0x141A20EA0` |
| `0x5E4F8A54789BD137` | `0x04A81200` | `VOLUME::_DOES_VOLUME_WITH_ARGS_EXIST` | `(Any p0, BOOL p1) -> BOOL` | `u64,b->b` | `0x144AB6670` |
| `0x12BD107A5DF6EB7D` | `0x04A85480` | `WEAPON::GET_PED_WEAPONTYPE_IN_SLOT` | `(Ped p0, Any p1) -> Hash` | `h,u64->u32` | `0x144AAE770` |
| `0x7EB4D8252084C7E1` | `0x04A7E7C0` | `WEAPON::_ADD_WEAPON_OBJECT_COMPONENTS` | `(Object weaponObject, Any components) -> BOOL` | `h,u64->b` | `0x144ABDAB0` |
| `0x080ED752EDC9FB6E` | `0x04A7F670` | `WEAPON::_CAN_PED_EQUIP_WEAPON_GUID` | `(Ped p0, Any p1) -> BOOL` | `h,u64->b` | `0x144ABBDB0` |
| `0x71442C4A7E303719` | `0x04A81D50` | `WEAPON::_GET_AMMO_TYPES_FOR_PED` | `(Ped p0) -> Any` | `h->u64` | `0x144AB49F0` |
| `0xD809B4AB263B9F59` | `0x04A82440` | `WEAPON::_GET_CARRIED_WEAPONS` | `(Ped p0) -> Any` | `h->u64` | `0x144AB38E0` |
| `0xC498B5E24B6DE1D7` | `0x04A828E0` | `WEAPON::_GET_CURRENT_PED_WEAPON_GUID` | `(Ped p0, Any p1) -> BOOL` | `h,u64->b` | `0x145E8C0F0` |
| `0x040A2DCCD0A3E2E6` | `0x04A82BC0` | `WEAPON::_GET_DEFAULT_AMMO_SLOT_FLAGS_FOR_WEAPON` | `(int weapon_key, Any slot) -> int` | `i32,u64->i32` | `0x144AB2F40` |
| `0x8110F5FB7875F2D7` | `0x04A84100` | `WEAPON::_GET_MAX_AMMO_IN_CLIP_BY_GUID` | `(int p0, Any p1) -> int` | `i32,u64->i32` | `0x144AB11B0` |
| `0xFE41ADD8B7FECF66` | `0x04A84220` | `WEAPON::_GET_MAX_AMMO_IN_CLIP_WITH_COMPONENTS` | `(int p0, Any p1) -> int` | `i32,u64->i32` | `0x144AB0DB0` |
| `0xDCE05283B904C370` | `0x04A87CC0` | `WEAPON::_GET_WEAPONTYPE_OF_PED_WEAPON_GUID` | `(Ped p0, Any p1) -> int` | `h,u64->i32` | `0x1410FF6F0` |
| `0x9F82522B74A82A30` | `0x03E886A0` | `WEAPON::_GET_WEAPON_OBJECT_GUID` | `(Object p0, Any p1) -> void` | `h,u64->` | `0x143EAF2D0` |
| `0xB242861C8F623782` | `0x04A88530` | `WEAPON::_HAS_WEAPON_OBJECT_FOR_GUID` | `(Ped p0, Any weaponGuid) -> BOOL` | `h,u64->b` | `0x144AA90F0` |
| `0x857FC6ADF8EBF50C` | `0x04A8BC30` | `WEAPON::_MAKE_PED_DROP_WEAPON_BY_GUID` | `(Ped p0, Any p1, BOOL p2, BOOL p3) -> Entity` | `h,u64,b,b->h` | `0x144AA6440` |
| `0xBAC7810A17F0FD26` | `0x04A8CD00` | `WEAPON::_RELOAD_PED_WEAPON_BY_GUID` | `(Ped p0, Any p1) -> BOOL` | `h,u64->b` | `0x144AA5530` |
| `0x6F96CA1470CDD36D` | `0x04A8D4A0` | `WEAPON::_REMOVE_WEAPON_OBJECT_COMPONENTS` | `(Object p0, Any p1) -> BOOL` | `h,u64->b` | `0x144AA4E60` |

## Verification

Generated deterministically from `docs/ragetools-pr-patches.json` (`vise.vi-natives-abi-audit.v1`):

```bash
python scripts/generate-ragetools-prs.py --check
python scripts/test-generate-ragetools-prs.py
python scripts/check-repo-integrity.py
```
