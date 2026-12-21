# Phase 1 — Critical Crash Hazards (45 Natives)

> **Suggested PR Title:** `fix(abi): correct 45 critical multi-cell struct return and out-pointer/handle ABI hazards (1.0.2.1)`
> **Target Repository:** `ragetools/vi-natives`
> **Machine-Readable Patch File:** [`phase1-critical-45.json`](phase1-critical-45.json) (`vise.vi-natives-pr-phase.v1`)
> **Verified Build:** `xboxsx-930 (1.0.2.1)` — `game_scarlett_master.exe` (ImageBase `0x140000000`, 6,829 / 6,829 handlers audited, `0` hash/RVA mismatches)

## Summary

Fixes 45 binary-verified crash hazards in GTA VI `xboxsx-930 (1.0.2.1)`: 28 multi-cell struct returns (`16B`–`80B`) misdeclared as 1-cell `-> Any` (causing return-buffer stack corruption) and 17 out-pointer vs. by-value / split-merged 16-byte handle ABI mismatches.

### Why This Phase Matters

Invoking any native in this phase using the current upstream signature either overflows a 1-cell `scrNativeCallContext` return buffer (`16B`–`80B` written into an 8-byte slot) or dereferences/corrupts a mismatched pointer or 16-byte handle slot. Merge this PR first so downstream script extenders and binding generators immediately eliminate hard crash vectors.

## Breakdown by Primary Category

| Primary Category | Description | Patch Count |
| :--- | :--- | ---: |
| `multi_cell_struct_return` | Multi-Cell Struct Return (`16B`–`80B` declared as 1-cell `Any`) | 28 |
| `out_ptr_or_split_handle_mismatch` | Out-Pointer / Split-Handle ABI Mismatch | 17 |
| **Total** | **All patches in Phase 1** | **45** |

## Breakdown by Namespace

| Namespace | Patches |
| :--- | ---: |
| `ANIMSCRIPT` | 2 |
| `ENTITY` | 1 |
| `ITEMDATABASE` | 4 |
| `MISC` | 27 |
| `OBJECT` | 1 |
| `PATH` | 1 |
| `SCRIPT` | 3 |
| `SHAPETEST` | 1 |
| `STREAMING` | 1 |
| `TASK` | 4 |

## Patch Details

### `multi_cell_struct_return` — Multi-Cell Struct Return (`16B`–`80B` declared as 1-cell `Any`) (28)

| Hash | RVA | Native | Upstream Signature | Verified x64 Signature | Impl VA | Evidence |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `0xC2CD1FDE5F355294` | `0x04A846C0` | `ITEMDATABASE::_GET_MODEL_PART_OFFSET` | `(Any p0, int p1) -> Any` | `u64,i32->struct(24B)` | `0x144AAF910` | vi-natives declares 1-cell `Any` return, but x64 writes a 24-byte (3-cell) struct (`xmmword [rax]` + `qword [rax+0x10]`) to [rsi+8] (scripts allocate 3 return cells). Upgrades vi-natives `Any` slot(s) to concrete x64 types: p0 (p0)@+0x0: Any -> u64 (mov rdx, qword ptr [rax]). |
| `0x2A34841C4E7BC6BE` | `0x04A84790` | `ITEMDATABASE::_GET_MODIFICATION_ITEM_LIST` | `(Hash p0) -> Any` | `u32->h` | `0x144AAF800` | vi-natives declares 1-cell `Any` return, but x64 writes a 16-byte (2-cell) handle/GUID (`vmovups xmmword [rax], xmm0`) to [rsi+8] (scripts allocate 2 return cells). |
| `0x5A40EA054C33F259` | `0x03E8DA00` | `ITEMDATABASE::_ITEMDATABASE_GET_ITEM_SET_ENTRIES` | `(Hash p0, Hash p1, int p2) -> Any` | `u32,u32,i32->h` | `0x143E9BF10` | vi-natives declares 1-cell `Any` return, but x64 writes a 16-byte (2-cell) handle/GUID (`vmovups xmmword [rax], xmm0`) to [rsi+8] (scripts allocate 2 return cells). |
| `0xD6970931B37304B3` | `0x03E8DCC0` | `ITEMDATABASE::_ITEMDATABASE_GET_ITEM_SUBSET_ENTRIES` | `(Hash p0, Any* p1, int p2) -> Any` | `u32,u64,i32->h` | `0x143E9B7A0` | vi-natives declares 1-cell `Any` return, but x64 writes a 16-byte (2-cell) handle/GUID (`vmovups xmmword [rax], xmm0`) to [rsi+8] (scripts allocate 2 return cells). |
| `0x01A9E2B2E1441547` | `0x03C08B70` | `MISC::_GET_ALL_FACTION_TERRITORIES` | `(Hash p0) -> Any` | `u32->h` | `0x143C32100` | Return (`Any`) writes a full 16-byte `xmmword` (2 return cells = 16B handle/GUID/struct) via `vmovups xmmword [rcx], xmm0`, not a single 8-byte cell. |
| `0x204BCBA2DC0FB235` | `0x03C090D0` | `MISC::_GET_COMPOUND_ITEM_DATA` | `(Hash p0, int p1) -> Any` | `u32,i32->h` | `0x143C31440` | Return (`Any`) writes a full 16-byte `xmmword` (2 return cells = 16B handle/GUID/struct) via `vmovups xmmword [rcx], xmm0`, not a single 8-byte cell. |
| `0x6220A49297974C21` | `0x0445DE40` | `MISC::_GET_ESTATE_ENTRY_ENTITIES` | `(Hash p0) -> Any` | `u32->h` | `0x144484CE0` | Return (`Any`) writes a full 16-byte `xmmword` (2 return cells = 16B handle/GUID/struct) via `vmovups xmmword [rcx], xmm0`, not a single 8-byte cell. |
| `0x38C1AF6813EE286F` | `0x0445DEA0` | `MISC::_GET_ESTATE_GUID` | `(Hash p0) -> Any` | `u32->h` | `0x144484CB0` | Return (`Any`) writes a full 16-byte `xmmword` (2 return cells = 16B handle/GUID/struct) via `vmovups xmmword [rcx], xmm0`, not a single 8-byte cell. |
| `0x42941DA5FAB0C91A` | `0x03C0B730` | `MISC::_GET_LEVEL_LIST_OF_COMPOUND` | `(Hash p0) -> Any` | `u32->h` | `0x143C2E700` | Return (`Any`) writes a full 16-byte `xmmword` (2 return cells = 16B handle/GUID/struct) via `vmovups xmmword [rcx], xmm0`, not a single 8-byte cell. |
| `0x11B15EEA1371A386` | `0x04500800` | `MISC::_GET_NUM_LOCATION_TAG_VALUES` | `(int p0) -> Any` | `i32->h` | `0x144517540` | Return (`Any`) writes a full 16-byte `xmmword` (2 return cells = 16B handle/GUID/struct) via `vmovups xmmword [rcx], xmm0`, not a single 8-byte cell. |
| `0x5113626BDE76A7FC` | `0x0445EAE0` | `MISC::_GET_REAL_ESTATE_ACTIVATION_HASHES` | `(Hash estateHash) -> Any` | `u32->xmm16` | `0x144483770` | Return (`Any`) writes a full 16B (2-cell) `xmmword` to `[ctx+8]` (overflow risk if caller provides 1-cell return buffer). |
| `0x7054A6E64AD67658` | `0x0445EB40` | `MISC::_GET_REAL_ESTATE_ENTRIES` | `(Hash p0) -> Any` | `u32->h` | `0x144483730` | Return (`Any`) writes a full 16-byte `xmmword` (2 return cells = 16B handle/GUID/struct) via `vmovups xmmword [rcx], xmm0`, not a single 8-byte cell. |
| `0xD87F2B4C6BC8E907` | `0x0445EBF0` | `MISC::_GET_REAL_ESTATE_LOTS` | `(Hash p0) -> Any` | `u32->h` | `0x1444836F0` | Return (`Any`) writes a full 16-byte `xmmword` (2 return cells = 16B handle/GUID/struct) via `vmovups xmmword [rcx], xmm0`, not a single 8-byte cell. |
| `0x7BD20023EF9828A2` | `0x04501A30` | `MISC::_GET_ROUTE_NODE_LINK_ENTRY_VALUES` | `(int p0, Hash p1, int p2) -> Any` | `i32,u32,i32->h` | `0x1445168A0` | Return (`Any`) writes a full 16-byte `xmmword` (2 return cells = 16B handle/GUID/struct) via `vmovups xmmword [rcx], xmm0`, not a single 8-byte cell. |
| `0x310E70095B7F69CA` | `0x04501AA0` | `MISC::_GET_ROUTE_NODE_LINK_LOOKUP_VALUES` | `(int p0, Hash p1) -> Any` | `i32,u32->h` | `0x144516850` | Return (`Any`) writes a full 16-byte `xmmword` (2 return cells = 16B handle/GUID/struct) via `vmovups xmmword [rcx], xmm0`, not a single 8-byte cell. |
| `0xAFEFEECB03608D2A` | `0x04501B10` | `MISC::_GET_ROUTE_NODE_LINK_TARGETS` | `(int p0, Hash p1) -> Any` | `i32,u32->h` | `0x144516800` | Return (`Any`) writes a full 16-byte `xmmword` (2 return cells = 16B handle/GUID/struct) via `vmovups xmmword [rcx], xmm0`, not a single 8-byte cell. |
| `0x4F82B1292711B1BA` | `0x04501B80` | `MISC::_GET_ROUTE_NODE_LINK_VALUE_PAIRS` | `(int p0, Hash p1) -> Any` | `i32,u32->h` | `0x1445167B0` | Return (`Any`) writes a full 16-byte `xmmword` (2 return cells = 16B handle/GUID/struct) via `vmovups xmmword [rcx], xmm0`, not a single 8-byte cell. |
| `0xEA6B439C08E995B1` | `0x03C0C970` | `MISC::_GET_TARGETS_OF_COMPOUND` | `(Hash p0) -> Any` | `u32->h` | `0x143C2DC60` | Return (`Any`) writes a full 16-byte `xmmword` (2 return cells = 16B handle/GUID/struct) via `vmovups xmmword [rcx], xmm0`, not a single 8-byte cell. |
| `0x8F268E053AB28017` | `0x03CD3600` | `MISC::_GET_TRACKED_CONTENT_COLLECTION_ITEMS` | `(Hash p0) -> Any` | `u32->h` | `0x143CE17D0` | Return (`Any`) writes a full 16-byte `xmmword` (2 return cells = 16B handle/GUID/struct) via `vmovups xmmword [rcx], xmm0`, not a single 8-byte cell. |
| `0xAC82BA573EF4F584` | `0x03C0CA80` | `MISC::_GET_UNITS_OF_COMPOUND` | `(Hash p0) -> Any` | `u32->h` | `0x143C2DC00` | Return (`Any`) writes a full 16-byte `xmmword` (2 return cells = 16B handle/GUID/struct) via `vmovups xmmword [rcx], xmm0`, not a single 8-byte cell. |
| `0x7E150FA21ADC5E1F` | `0x04D027B0` | `MISC::_TRANSFORM_INVERT` | `(Vector3 p0, Entity p1) -> Any` | `v3,h->s32B` | `0x144D03300` | Return writes 32B (4 cells) struct to `[ctx+8]` (`struct32B`), whereas vi-natives lists `-> Any` (high buffer-overflow crash risk if caller allocates 1 cell). |
| `0xD48FDE10275D4C71` | `0x04D02820` | `MISC::_TRANSFORM_MULTIPLY` | `(Vector3 p0, Vector3 p1, Vector3 p2, Vector3 p3) -> Any` | `v3,v3,v3,v3->s32B` | `0x144D03230` | Return writes 32B (4 cells) struct to `[ctx+8]` (`struct32B`), whereas vi-natives lists `-> Any` (high buffer-overflow crash risk if caller allocates 1 cell). |
| `0xC6DF776D9053B4A3` | `0x04D02930` | `MISC::_TRANSFORM_MULTIPLY_INVERSE` | `(Vector3 p0, Vector3 p1, Vector3 p2, Vector3 p3) -> Any` | `v3,v3,v3,v3->s32B` | `0x144D030F0` | Return writes 32B (4 cells) struct to `[ctx+8]` (`struct32B`), whereas vi-natives lists `-> Any` (high buffer-overflow crash risk if caller allocates 1 cell). |
| `0xB58652BD3DB0AEAE` | `0x04D02A40` | `MISC::_TRANSFORM_WITH_SCALE_MULTIPLY` | `(Vector3 p0, Any p1, Any p2, Entity p3, Any p4, Any p5, Any p6, Any p7, Entity p8) -> Any` | `s48B,s48B->s48B` | `0x144D02F90` | 1.0.2.1 stub unpacks by-value struct via AVX2 `vmovups ymm`: +0x0..+0x30 (48B / 6 cells), +0x30..+0x60 (48B / 6 cells). Return writes 48B (6 cells) struct to `[ctx+8]` (`struct48B`), whereas vi-natives lists `-> Any` (high buffer-overflow crash risk if caller allocates 1 cell). |
| `0xFCE6DF4CC56FA9C8` | `0x04C12850` | `OBJECT::_COMPUTE_OBJECT_PATH_POINT` | `(Entity p0, float p1) -> Any` | `h,f32->struct(80B)` | `0x144C224F0` | return writes 80-byte (10-cell) struct via AVX2 vmovups ymm to [rsi+8] (vi-natives declares -> Any; 1-cell caller buffer risks 72B overflow). |
| `0xA6519DD076800888` | `0x04467310` | `SCRIPT::_TAG_GET_OWNED_GROUPS` | `() -> Any` | `->xmm16` | `0x144473910` | Return (`Any`) writes a full 16B (2-cell) `xmmword` to `[ctx+8]` (overflow risk if caller provides 1-cell return buffer). |
| `0xA7C8BB82E66EA20D` | `0x04467370` | `SCRIPT::_TAG_GET_OWNED_SCOPES` | `() -> Any` | `->h` | `0x144473750` | Upgrades vi-natives Any slot(s) to concrete x64 types: return: Any -> h (impl 0x144473750 returns 16-byte script-tag scope handle/GUID via vmovups xmmword ptr [rax], xmm0). |
| `0x30C707A4C482EF90` | `0x044679F0` | `SCRIPT::_TAG_GET_TAG_HASHES` | `(int tag, int scope) -> Any` | `i32,i32->h` | `0x144472290` | Return (`Any`) writes a full 16-byte `xmmword` (2 return cells = 16B handle/GUID/struct) via `vmovups xmmword [rcx], xmm0`, not a single 8-byte cell. |

### `out_ptr_or_split_handle_mismatch` — Out-Pointer / Split-Handle ABI Mismatch (17)

| Hash | RVA | Native | Upstream Signature | Verified x64 Signature | Impl VA | Evidence |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `0xC42E612F78EF8E8D` | `0x03182A60` | `ANIMSCRIPT::_ANIMSCRIPT_SET_VECTOR2_PARAMS` | `(Any* p0, Any* p1, int p2) -> void` | `u64,xmm16->` | `0x143182B00` | p1 (`Any* p1` @ +0x8) is loaded as 16-byte `xmmword`, not `Any*`. |
| `0x25AB2756110D7FD8` | `0x03182AB0` | `ANIMSCRIPT::_ANIMSCRIPT_SET_VECTOR_PARAMS` | `(Any* p0, Any* p1, int p2) -> void` | `u64,xmm16->` | `0x144E58610` | p1 (`Any* p1` @ +0x8) is loaded as 16-byte `xmmword`, not `Any*`. |
| `0x5E9BCB7E49D65BC3` | `0x03C05B30` | `ENTITY::ATTACH_ENTITY_TO_ENTITY_PHYSICALLY` | `(Entity p0, int p1) -> void` | `h,u64->` | `0x145DAB340` | arg@+0x10: disasm=u64 (mov rdx, qword ptr [rax + 0x10]) vs vn=int p1 (64-bit pointer/handle, NOT 32-bit int). |
| `0xE217F6D11336F48E` | `0x03CCDAA0` | `MISC::_BUILD_DATA_FIELD_ARRAY` | `(Any* p0, Any p1, Any p2, Any p3, int p4) -> Any` | `u64,u64,h,i32->u64` | `0x143CEAC10` | p1 (`Any p1` @ +0x8) confirmed as 64-bit `u64` (u64(q64)). p2+p3 (`Any p2, Any p3` @ +0x10..+0x1F) are unpacked as ONE 16-byte `xmmword` (`vmovups xmm*, [rax+0x10]`), not two separate 8-byte scalars. 1.0.2.1 stub never reads p4 (`int p4` @ +0x20) even though scripts pass 5 arg cell(s). Return (`Any`) confirmed as full 64-bit `u64` (`mov qword [rcx], rax`). |
| `0xB4AE3238384F9D22` | `0x03CD26C0` | `MISC::_GET_NEXT_NEWS_ITEM_TO_DELIVER` | `(Any* p0, int p1) -> Hash` | `xmm16->u32` | `0x143CE1DD0` | p0 (`Any* p0` @ +0x0) is loaded as 16-byte `xmmword`, not `Any*`. |
| `0xA536E843692D1ABF` | `0x03CD2730` | `MISC::_GET_NEXT_SOCIAL_MEDIA_POST_TO_DELIVER` | `(Any* p0, int p1) -> int` | `xmm16->i32` | `0x143CE1DC0` | p0 (`Any* p0` @ +0x0) is loaded as 16-byte `xmmword`, not `Any*`. |
| `0x3A5FF20611E0852E` | `0x04C17750` | `MISC::_SET_PERSISTENT_HASH_LIST_ACTIVE` | `(Hash* p0, int p1, int p2) -> void` | `xmm16,u8->` | `0x144C19360` | p0 (`Hash* p0` @ +0x0) is loaded as 16-byte `xmmword`, not `Hash*`. p2 (`int p2` @ +0x10) is loaded as single low byte `u8`, not `int`. |
| `0x95B2FC8B4221753B` | `0x04C177B0` | `MISC::_SET_PERSISTENT_HASH_LIST_INACTIVE` | `(Hash* p0, int p1, int p2) -> void` | `xmm16,u8->` | `0x144C192A0` | p0 (`Hash* p0` @ +0x0) is loaded as 16-byte `xmmword`, not `Hash*`. p2 (`int p2` @ +0x10) is loaded as single low byte `u8`, not `int`. |
| `0x9DBD999782D7B7F1` | `0x03CD9950` | `MISC::_UNAPPLY_LOCATION_GROUP` | `(Hash p0, Any* p1, int p2) -> int` | `u32,xmm16->i32` | `0x143CDB790` | 1.0.2.1 handler calls impl `0x143CDB790`, discards its return value, and unconditionally writes hardcoded constant `0` to `[ctx+8]`. p1 (`Any* p1` @ +0x8) is loaded as 16-byte `xmmword`, not `Any*`. |
| `0x2018D503E01EC7B9` | `0x04A96C70` | `MISC::_UPDATE_SCRIPT_INSTANCE_POSITION` | `(Any p0, Any p1, Vector3 p2) -> void` | `h,v3->` | `0x145B3B7C0` | p0+p1 (`Any p0, Any p1` @ +0x0..+0xF) are unpacked as ONE 16-byte `xmmword` (`vmovups xmm*, [rax+0x0]`), not two separate 8-byte scalars. |
| `0x9F9D0EB5D053DCA5` | `0x0445E470` | `PATH::GET_NTH_CLOSEST_VEHICLE_NODE_FAVOUR_DIRECTION` | `(Vector3 p0, Vector3 p1, int p2, int p3, Entity p4, int p5) -> BOOL` | `v3,v3,i32,u64,h,i32->b` | `0x1444846B0` | arg@+0x28: disasm=u64 (mov r9, qword ptr [rax + 0x28]) vs vn=int p3 (64-bit pointer/handle, NOT 32-bit int). |
| `0xCB8BC0376085ADD5` | `0x0445F320` | `SHAPETEST::GET_SHAPE_TEST_RESULT_INCLUDING_MATERIAL` | `(int p0, Any* p1, Any* p2, Vector3* p3, Entity p4) -> Hash` | `i32,u64,u64,u64,u64,u64->u32` | `0x144483120` | vi-natives collapses +0x20..+0x2F into a single 16B `Entity p4` by value; 1.0.2.1 executes `vmovups xmm0, [rax+0x20]; vmovups [rsp+0x20], xmm0` (vectorized outgoing stack pair-copy of TWO 64-bit out-pointers: `Hash* materialHash` @ +0x20 and `Entity* entityHit` @ +0x28). |
| `0xCA35EE86ED344EC8` | `0x03C067E0` | `STREAMING::_CONFIGURE_PREFETCH_FRUSTUM` | `(int p0, int p1) -> void` | `u64,i32->` | `0x143C35F10` | arg@+0x0: disasm=u64 (mov rcx, qword ptr [rax]) vs vn=int p0 (64-bit pointer/handle, NOT 32-bit int). |
| `0x36EB3900A8A0EB2F` | `0x0445CCF0` | `TASK::_CLEAR_HANDOFF_OBJECT_FOR_POINT` | `(Any p0, Any p1, Object p2, int p3, BOOL p4) -> BOOL` | `h,h,i32,b->b` | `0x144487B80` | p0+p1 (`Any p0, Any p1` @ +0x0..+0xF) form a single 16-byte `ScenarioPoint` script handle (stub loads low qword [rax+0x0] into scenario table lookup; +0x8 is unused handle padding). |
| `0xAC964F1DA459A66A` | `0x0445E6D0` | `TASK::_GET_PED_USING_SCENARIO_POINT` | `(Any p0, int p1) -> Ped` | `h->h` | `0x144483F50` | p0+p1 (`Any p0, int p1` @ +0x0..+0xF) form a single 16-byte `ScenarioPoint` script handle (stub loads low qword [rax+0x0] into scenario table lookup; +0x8 is unused handle padding). |
| `0x5197855056DBAF4A` | `0x0445F260` | `TASK::_GET_SCENARIO_TYPE_OF_POINT` | `(Any p0, int p1) -> Hash` | `h->u32` | `0x145B55100` | p0+p1 (`Any p0, int p1` @ +0x0..+0xF) form a single 16-byte `ScenarioPoint` script handle (stub loads low qword [rax+0x0] into scenario table lookup; +0x8 is unused handle padding). |
| `0xD047F9AF7A963C72` | `0x044602F0` | `TASK::_IS_SCENARIO_POINT_FLAG_SET` | `(Any p0, int p1, int p2) -> BOOL` | `h,i32->b` | `0x1444826A0` | p0+p1 (`Any p0, int p1` @ +0x0..+0xF) form a single 16-byte `ScenarioPoint` script handle (stub loads low qword [rax+0x0] into scenario table lookup; +0x8 is unused handle padding). |

## Verification

Generated deterministically from `docs/ragetools-pr-patches.json` (`vise.vi-natives-abi-audit.v1`):

```bash
python scripts/generate-ragetools-prs.py --check
python scripts/test-generate-ragetools-prs.py
python scripts/check-repo-integrity.py
```
