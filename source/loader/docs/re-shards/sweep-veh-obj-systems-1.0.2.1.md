# GTA VI Xbox Series 1.0.2.1 — Complete x64 Disassembly Sweep (`VEHICLE`, `OBJECT`, `WEAPON`, `LAW`, `PERSCHAR`, `ITEMDATABASE`, `INVENTORY`, `STATS`)

Full x64 binary disassembly verification of all **1,066** remaining unaudited natives across **`VEHICLE`, `OBJECT`, `WEAPON`, `LAW`, `PERSCHAR`, `ITEMDATABASE`, `INVENTORY`, and `STATS`** in `game_scarlett_master.exe` (GTA VI Xbox Series `1.0.2.1`, read-only static analysis), bringing all 8 namespaces to **100.0% binary disassembly coverage (1,619 / 1,619)**. Cross-referenced against `ragetools/vi-natives` and `handlers.tsv`, with 35 top discrepancies independently spot-verified via Microsoft `dumpbin /disasm /range:...`.

## Executive Summary

- **Natives verified in this sweep:** **1,066** (`100.0%` exact `.pdata` `RUNTIME_FUNCTION` bounds; `100.0%` embedded 64-bit hash match via `cmp dword ptr [rcx+10h], 0` + `js` + `movabs r64, imm64` vs `handlers.tsv`; **0** hash mismatches; **0** unhandled instructions)
- **Combined 8-namespace completion:** **1,619 / 1,619 (100.0%)** across all 8 namespaces
- **PR-ready discrepancies vs `ragetools/vi-natives`:** **127** concrete ABI/stub discrepancies across **117** unique natives (**35** top discrepancies independently verified via `dumpbin /disasm /range:...`)
- **Identical-implementation alias groups:** **2** (`0x1420A0680` in `ITEMDATABASE`, `0x143330540` in `STATS`)
- **Companion structured shard:** `F:\temp\gta6_re\shards\re_sweep_veh_obj_sys.json`

## 100.0% Namespace Completion Matrix

| Namespace | `vi-natives` Total | Prior Shards | This Sweep | Combined Verified | Coverage |
| :--- | ---: | ---: | ---: | ---: | ---: |
| `VEHICLE` | 699 | 336 | **363** | **699** | **100.0%** |
| `OBJECT` | 196 | 39 | **157** | **196** | **100.0%** |
| `WEAPON` | 169 | 90 | **79** | **169** | **100.0%** |
| `LAW` | 158 | 38 | **120** | **158** | **100.0%** |
| `PERSCHAR` | 107 | 0 | **107** | **107** | **100.0%** |
| `ITEMDATABASE` | 85 | 0 | **85** | **85** | **100.0%** |
| `INVENTORY` | 97 | 22 | **75** | **97** | **100.0%** |
| `STATS` | 108 | 28 | **80** | **108** | **100.0%** |
| **Total** | **1619** | **553** | **1066** | **1619** | **100.0%** |

### Confidence Upgrades Promoted to `verified_disasm`

| Prior `vi-natives` Confidence | Count |
| :--- | ---: |
| `rage.tools estimate low` | 187 |
| `rage.tools iter2-medium` | 126 |
| `rage.tools exe-ghidra-consensus-3` | 109 |
| `rage.tools exe-behaviour-medium` | 104 |
| `corroborated` | 99 |
| `rage.tools exe-ghidra-medium` | 80 |
| `rage.tools exe-ghidra-consensus` | 68 |
| `rage.tools listing-guess` | 54 |
| `rage.tools iter1-medium` | 41 |
| `rage.tools model-verified-medium` | 27 |
| `rage.tools model-verified` | 22 |
| `rage.tools exe-ghidra-adjudicated` | 17 |
| `verified-medium` | 17 |
| `rage.tools exe-behaviour` | 14 |
| `rage.tools iter1-high` | 12 |
| `inferred-high` | 11 |
| `rage.tools exe-behaviour+list-medium` | 8 |
| `rage.tools exe-behaviour+list` | 6 |
| `rage.tools context+layout` | 6 |
| `rage.tools r1-high` | 6 |
| `rage.tools iter2-stub` | 6 |
| `verified-high` | 6 |
| `rage.tools exe-ghidra-medium-official` | 5 |
| `rage.tools iter1-official` | 5 |
| `rage.tools layout` | 4 |
| `rage.tools layout+scripthook-vi` | 4 |
| `rage.tools r1-medium` | 4 |
| `rage.tools exe-ghidra-official` | 3 |
| `rage.tools iter2-high` | 3 |
| `rage.tools hash-proven` | 3 |
| `verified-descriptive` | 3 |
| `rage.tools r2-official` | 2 |
| `rage.tools context+layout+model` | 2 |
| `rage.tools iter1-stub` | 1 |
| `rage.tools r3-medium` | 1 |

> Note: All `signature-differs` natives in these 8 namespaces were already resolved in prior deep shards (`signature_differs_resolved = 0` in the remaining 1,066).

## Key Binary & ABI Findings (100% Disassembly-Verified)

### 1. AVX2 `vmovups ymm` Struct-by-Value ABIs & Multi-Cell Returns (High Crash-Risk)

- **`OBJECT::_COMPUTE_OBJECT_PATH_POINT` (`0xFCE6DF4CC56FA9C8` @ `0x04C12850`, `dumpbin`-verified):** Unpacks `(Entity p0 [16B], float p1)` -> calls `0x144C224F0` and writes an **80-byte (10-cell!) struct** directly to `[rsi+8]` via three overlapping AVX2 stores (`vmovups ymmword ptr [rax], ymm0`, `[rax+20h], ymm1`, `[rax+30h], ymm2`). `vi-natives` declares `-> Any` (1 cell); any caller supplying a single 8-byte return slot overflows 72 bytes past the return buffer.
- **`OBJECT::_APPLY_PICKUP_DATA_TO_OBJECT` (`0x6A3EE91456A88ADE` @ `0x04C124B0`, `dumpbin`-verified):** Unpacks `Entity p0` (`[rax+0x00]`) plus a **112-byte (14-cell) pickup data struct by value** (`[rax+0x10..+0x7F]`) copied onto `[rsp+0x30]` via four overlapping AVX2 loads (`vmovups ymm0..3` at `+0x10, +0x30, +0x50, +0x60`) before calling `0x144C22D70`. `vi-natives` splits this into 14 separate `Any p1..p14` args.
- **`ITEMDATABASE::_ITEMDATABASE_CREATE_ITEM_COLLECTION` (`0x65186BF78E105866` @ `0x03E8C990`, `dumpbin`-verified):** Copies a **48-byte (6-cell) filter struct by value** (`[rax+0x00..+0x2F]`) via overlapping `vmovups ymm0 [rax]` + `ymm1 [rax+0x10]`, followed by a 9-byte struct (`qword [rax+0x30]` + `byte [rax+0x38]`), `qword [rax+0x40]`, `dword [rax+0x48]`, `dword [rax+0x50]` -> calls `0x143E9F360`, returns `i32` (`cdqe`).
- **`ITEMDATABASE::_GET_MODEL_PART_OFFSET` (`0xC2CD1FDE5F355294` @ `0x04A846C0`, `dumpbin`-verified):** Returns a **24-byte (3-cell) struct** (`vmovups xmmword [rax], xmm0` + `mov qword [rax+0x10], rcx`), whereas `vi-natives` declares `-> Any`.
- **16-byte (2-cell) `Any` returns in `ITEMDATABASE`:** `_GET_MODIFICATION_ITEM_LIST` (`0x2A34841C4E7BC6BE` @ `0x04A84790`), `_ITEMDATABASE_GET_ITEM_SET_ENTRIES` (`0x5A40EA054C33F259` @ `0x03E8DA00`), and `_ITEMDATABASE_GET_ITEM_SUBSET_ENTRIES` (`0xD6970931B37304B3` @ `0x03E8DCC0`) all store 16 bytes via `vmovups xmmword ptr [rax], xmm0` (2 return cells in `handlers.tsv`), while `vi-natives` declares 1-cell `-> Any`.

### 2. Pure Stub-Level NOOPs (5) & Hardcoded Constant-`1` Returns (3)

- **5 Pure Void NOOP Stubs (all `dumpbin`-verified):** `INVENTORY::_APPLY_INVENTORY_UPDATES` (`0x1CBAF3CD83359F0E` @ `0x03E82AB0`), `OBJECT::_FORCE_PICKUP_ROTATE_FACE_UP` (`0x7ACB8F8EAA69A1D7` @ `0x04C130D0`), `OBJECT::_ADD_OBJECT_CLEANUP_HANDLE` (`0xE37599FCCF24AC1C` @ `0x04A7E3F0`), `STATS::_STAT_SET_GOAL_CONTEXT_ACTIVE` (`0x22844F89B113115E` @ `0x04464980`), and `STATS::_FENCE_STOLEN_VEHICLES_METRIC` (`0xD718021CFCC036E7` @ `0x0445D690`). Each stub only acquires (`0x140004B40`) and immediately releases (`0x144D9DAB0`) the profiler lock with zero implementation call and zero arg reads.
- **3 Hardcoded Constant-`1` Return Stubs (all `dumpbin`-verified):** `ITEMDATABASE::_ITEMDATABASE_FILLOUT_UI_DATA` (`0x2398539F4790833D` @ `0x03E8CF70`), `ITEMDATABASE::_ITEMDATABASE_FILLOUT_BUNDLE_UI_DATA` (`0xC8D72D9C8B3C4EF6` @ `0x03E8CC70`), and `OBJECT::_SET_ENABLE_EXTRA_OBJECT_FLAGS` (`0x2F6158CF3B9BB53C` @ `0x03CD7050`) call their `impl_va`, ignore the return register, and execute `mov qword ptr [rax], 1` into `[rsi+8]`.

### 3. 64-Bit Door Handles, Currency Amounts, Item Quantities & Model Hashes (`u64` vs 32-bit `Hash`/`int`)

- **64-bit `OBJECT` Door System (`5` natives):** `_GET_DOOR_ENTITY_FLAG` (`0x4F3FC8D791D557F4`), `_GET_SUB_ENTITY_OF_DOOR` (`0xCE5A199ACE0F5739`), `_OVERRIDE_DOOR_SPEED` (`0xBF05E2EF908F9B47`), `_REGISTER_ON_DOOR_EVENT` (`0x8D486C72956C89A0`), and `_REGISTER_ON_DOOR_ENTITY_CHANGED` (`0xF0959BCF3DE80019`) all load `p0` via 64-bit `mov r64, qword ptr [rax]` (`vi-natives` lists 32-bit `Hash`/`int`).
- **64-bit `STATS` Currency / Sale Values (`4` natives):** `_STAT_HUNTER_PED_SOLD` (`0x0D26F145E9363803`), `_STAT_HUNTER_ITEM_SOLD` (`0x64582A4F8B3D4155`), `_STAT_PAID_VALUE` (`0x54A63D96614B0E50`), and `_STAT_PAID_FOR_ITEM` (`0xC9DF3FBD9F04C379`) load the monetary amount parameter as 64-bit `qword`.
- **64-bit `INVENTORY` Quantities (`2` natives):** `_INVENTORY_GET_ITEM_QUANTITY_IN_PATHSET` (`0xF130826A5222E183`) and `_INVENTORY_GET_ITEM_QUANTITY_WITH_GUID` (`0xFDC7DDEE3681F2DC`) store raw 64-bit `rax` into `[rsi+8]` (`vi-natives` lists 32-bit `int`).
- **64-bit Model Hash Returns (`2` natives):** `PERSCHAR::_GET_PERSCHAR_MODEL_NAME` (`0x39FE8C2E5FF208F9`) and `VEHICLE::_GET_BOXCAR_MODEL_FROM_TRAIN_CONFIG` (`0x60660F2A720A095E`) return full 64-bit `MurmurHash3_x64_128` model hashes via raw `mov qword ptr [rcx], rax` (`vi-natives` lists 32-bit `Hash`).
- **64-bit `ITEMDATABASE` Bundle Param (`1` native):** `ITEMDATABASE::_ITEMDATABASE_GET_BUNDLE_ITEM_INFO` (`0xB49974A8A2B75881`) loads `p2` (`+0x10`) as 64-bit `mov r8, qword ptr [rax+0x10]` (`vi-natives` lists `int p2`).

### 4. Skipped Internal Slots (7), Ignored Trailing Parameters (4), and `u8` / `i32` Param Mismatches (14)

- **All 6 `LAW::_GET_RECOGNITION_*` natives** (`0x030E16E5AB6D70F9`, `0x10C356DB91BC37FE`, `0x13862361F7FDA81F`, `0x6D33F1CC8C1FB6A6`, `0xB436A07F7A99227E`, `0xC89881405AB31556`) skip an internal middle slot (`+0x20` on 7-cell variants, `+0x28` on 8-cell variants), reading the remaining two `BOOL` cells after the gap. Similarly, **`VEHICLE::_SET_ALL_VEHICLE_GENERATORS_ACTIVE_IN_VOLUME`** (`0x72BB4D8B509D51E6`) skips middle slot `+0x10` (`p2`) while reading `+0x00`, `+0x08`, and `+0x18`.
- **4 Ignored Trailing-Param Stubs (all `dumpbin`-verified):** `WEAPON::SET_PED_DROPS_INVENTORY_WEAPON` (`0xFF803F19DF75E777`) ignores `Vector3 p2` and `BOOL p3` (3 trailing cells); `LAW::_CLEAR_PED_LAW_RECORDS_FOR_FACTION` (`0xA69A47FF7FACE4E7`) ignores `p2, p3`; `LAW::_SET_FOUND_FACTION_TIME_CLEARED` (`0xC3939178C5E11AA9`) ignores `p1`; `OBJECT::_OVERRIDE_DOOR_SPEED` (`0xBF05E2EF908F9B47`) ignores `p1` (speed) completely.
- **Non-`setne` `BOOL` & Byte-Width `u8` Parameters:** `STATS::_STAT_DRONE_RACE_RESULT` (`0x5EE48C3A7C3DDCE6`) loads `BOOL completed` (`+0x18`) as a raw 32-bit `dword` (`r9d`, no `cmp/setne`). `VEHICLE::_EQUIP_VEHICLE_SETUP_FORCED` (`0x0BD67FB8D7739376`) and `_EQUIP_VEHICLE_SETUP_IF_VALID` (`0x0C9944B00BBAAA5B`) load `BOOL p3` via `mov r9b, byte ptr [rax+0x20]` (low byte only; any non-zero multiple of `0x100` evaluates false). Eleven additional natives across `PERSCHAR`, `OBJECT`, `LAW`, `ITEMDATABASE`, and `VEHICLE` load `int` slots as single-byte `u8` values.
- **Dirty Upper-32-Bit Out-Struct Return:** `PERSCHAR::_GET_HANDLE_OF_PERSCHAR_OUTFIT` (`0x0E21C2761D0FB0EB` @ `0x03E85A00`) stores `mov dword ptr [rcx], eax` without zero-clearing `[rsi+8]` first (unlike all 9 sibling out-struct `u32` stubs).
- **Compiler-Coalesced Stack-Arg Verification Note:** `INVENTORY::_INVENTORY_IS_ITEM_KIT_ENTRY_AT_INDEX` (`0x0B88DA9E042A8057` @ `0x03E8AAB0`) emits `vmovups xmm0, xmmword ptr [rax+20h]; vmovups xmmword ptr [rsp+20h], xmm0` — verified via callee disassembly (`0x143EA7230`: `mov rdx, [rsp+0x60]; mov r8, [rsp+0x68]`) to be a compiler-vectorized copy of two independent 64-bit out-pointers (`Any* flagsA` and `Any* flagsB`), NOT a 16B handle. Correctly modeled as `i32,i32,i32,u64,u64,u64->b`.

### 5. Identical-Implementation Alias Groups (2)

| Resolved `impl_va` | Aliased Natives |
| :--- | :--- |
| `0x1420A0680` | `ITEMDATABASE::_ITEMDATABASE_GET_ACQUIRE_COSTS_COUNT` (`0x6D2FBEBBFE02252C` @ `0x03E8D040`), `ITEMDATABASE::_ITEMDATABASE_GET_BUNDLE_ACQUIRE_COSTS_COUNT` (`0x96D4162485CA58D5` @ `0x03E8D340`) |
| `0x143330540` | `STATS::_STAT_MISSION_START` (`0xDC31B251A004317E` @ `0x04464300`), `STATS::_STAT_MISSION_STOP` (`0x0A5431A08E00733E` @ `0x04464340`) |

## PR-Ready Discrepancies vs `ragetools/vi-natives`

Total discrepancies recorded: **127** across **117** unique natives.

| Discrepancy Type | Count |
| :--- | ---: |
| `any_concrete_type_upgrade` | 72 |
| `param_type_mismatch` | 14 |
| `u64_hash_vs_32bit` | 14 |
| `skipped_internal_slot` | 7 |
| `noop_stub` | 5 |
| `return_type_mismatch` | 5 |
| `unused_trailing_params` | 4 |
| `avx2_struct_by_value` | 3 |
| `const_return` | 3 |

### High-Priority Structural, Type, Width & Stub Discrepancies (55)

| Hash | RVA | Name | Type | `dumpbin` | Upstream Sig | Verified Disasm Sig | Details |
| :--- | :--- | :--- | :--- | :---: | :--- | :--- | :--- |
| `0x65186BF78E105866` | `0x03E8C990` | `ITEMDATABASE::_ITEMDATABASE_CREATE_ITEM_COLLECTION` | `avx2_struct_by_value` | YES | `(Any p0, Any p1, Any* p2, Any p3, Any p4, Any p5, Any p6, int p7, int* p8, int p9, int p10) -> int` | `struct(48B),u64,u8,u64,i32,i32->i32` | arg@+0x0 copies 48-byte (6-cell) struct by value via AVX2 vmovups ymm (vmovups ymm0, ymmword ptr [rax]; vmovups ymm1, ymmword ptr [rax + 0x10]). |
| `0x6A3EE91456A88ADE` | `0x04C124B0` | `OBJECT::_APPLY_PICKUP_DATA_TO_OBJECT` | `avx2_struct_by_value` | YES | `(Entity p0, Any p1, Any p2, Any p3, Any p4, Any p5, Any p6, Any p7, Any p8, Any p9, Any p10, Any p11, Any p12, Any p13, Any p14) -> void` | `h,struct(112B)->` | arg@+0x10 copies 112-byte (14-cell) struct by value via AVX2 vmovups ymm (vmovups ymm0, ymmword ptr [rax + 0x10]; vmovups ymm1, ymmword ptr [rax + 0x30]; vmovups ymm2, ymmword ptr [rax + 0x50]; vmovups ymm3, ymmword ptr [rax + 0x60]). |
| `0xFCE6DF4CC56FA9C8` | `0x04C12850` | `OBJECT::_COMPUTE_OBJECT_PATH_POINT` | `avx2_struct_by_value` | YES | `(Entity p0, float p1) -> Any` | `h,f32->struct(80B)` | return writes 80-byte (10-cell) struct via AVX2 vmovups ymm to [rsi+8] (vi-natives declares -> Any; 1-cell caller buffer risks 72B overflow). |
| `0xC8D72D9C8B3C4EF6` | `0x03E8CC70` | `ITEMDATABASE::_ITEMDATABASE_FILLOUT_BUNDLE_UI_DATA` | `const_return` | YES | `(Hash p0, Any* p1, int p2) -> int` | `u32,u64,i32->const(1)` | Calls impl 0x143E9EAF0, ignores return register, and unconditionally writes hardcoded 1 (mov qword ptr [rax], 1) to [rsi+8] (vi-natives declares -> int). |
| `0x2398539F4790833D` | `0x03E8CF70` | `ITEMDATABASE::_ITEMDATABASE_FILLOUT_UI_DATA` | `const_return` | YES | `(Hash p0, Any* p1, int p2) -> int` | `u32,u64,i32->const(1)` | Calls impl 0x141A87A70, ignores return register, and unconditionally writes hardcoded 1 (mov qword ptr [rax], 1) to [rsi+8] (vi-natives declares -> int). |
| `0x2F6158CF3B9BB53C` | `0x03CD7050` | `OBJECT::_SET_ENABLE_EXTRA_OBJECT_FLAGS` | `const_return` | YES | `(BOOL p0) -> int` | `b->const(1)` | Calls impl 0x143CDDF20, ignores return register, and unconditionally writes hardcoded 1 (mov qword ptr [rax], 1) to [rsi+8] (vi-natives declares -> int). |
| `0x1CBAF3CD83359F0E` | `0x03E82AB0` | `INVENTORY::_APPLY_INVENTORY_UPDATES` | `noop_stub` | YES | `() -> void` | `->` | Pure void NOOP in 1.0.2.1: stub acquires/releases profiler lock (0x140004B40 -> 0x144D9DAB0) and calls NO implementation (scripts pass 0 arg cell(s)). |
| `0xE37599FCCF24AC1C` | `0x04A7E3F0` | `OBJECT::_ADD_OBJECT_CLEANUP_HANDLE` | `noop_stub` | YES | `(Any p0) -> void` | `->` | Pure void NOOP in 1.0.2.1: stub acquires/releases profiler lock (0x140004B40 -> 0x144D9DAB0) and calls NO implementation (scripts pass 1 arg cell(s)). |
| `0x7ACB8F8EAA69A1D7` | `0x04C130D0` | `OBJECT::_FORCE_PICKUP_ROTATE_FACE_UP` | `noop_stub` | YES | `() -> void` | `->` | Pure void NOOP in 1.0.2.1: stub acquires/releases profiler lock (0x140004B40 -> 0x144D9DAB0) and calls NO implementation (scripts pass 0 arg cell(s)). |
| `0xD718021CFCC036E7` | `0x0445D690` | `STATS::_FENCE_STOLEN_VEHICLES_METRIC` | `noop_stub` | YES | `(int p0) -> void` | `->` | Pure void NOOP in 1.0.2.1: stub acquires/releases profiler lock (0x140004B40 -> 0x144D9DAB0) and calls NO implementation (scripts pass 1 arg cell(s)). |
| `0x22844F89B113115E` | `0x04464980` | `STATS::_STAT_SET_GOAL_CONTEXT_ACTIVE` | `noop_stub` | YES | `(BOOL p0) -> void` | `->` | Pure void NOOP in 1.0.2.1: stub acquires/releases profiler lock (0x140004B40 -> 0x144D9DAB0) and calls NO implementation (scripts pass 1 arg cell(s)). |
| `0x65186BF78E105866` | `0x03E8C990` | `ITEMDATABASE::_ITEMDATABASE_CREATE_ITEM_COLLECTION` | `param_type_mismatch` | YES | `(Any p0, Any p1, Any* p2, Any p3, Any p4, Any p5, Any p6, int p7, int* p8, int p9, int p10) -> int` | `struct(48B),u64,u8,u64,i32,i32->i32` | p7 (int p7)@+0x38: vi-natives declares 32-bit int, x64 reads single low byte u8 (mov cl, byte ptr [rax + 0x38]). |
| `0xFC0CDB7461436D3E` | `0x03C15030` | `LAW::_SET_ESCALATION_CHARACTERS` | `param_type_mismatch` | - | `(Hash p0, int p1) -> void` | `u32,u8->` | p1 (int p1)@+0x8: vi-natives declares 32-bit int, x64 reads single low byte u8 (mov dl, byte ptr [rax + 8]). |
| `0x3A20BEF482A4EB87` | `0x03CD6EB0` | `OBJECT::_SET_DOOR_RATIO_AWAY_FROM_POSITION` | `param_type_mismatch` | - | `(Any p0, float p1, BOOL p2, Vector3 p3, int p4) -> void` | `u64,f32,b,v3,u8->` | p4 (int p4)@+0x28: vi-natives declares 32-bit int, x64 reads single low byte u8 (mov dl, byte ptr [rax + 0x28]). |
| `0x74747C1F19CCFE39` | `0x03CD6F20` | `OBJECT::_SET_DOOR_RATIO_CLOCKWISE` | `param_type_mismatch` | - | `(Any p0, float p1, BOOL p2, int p3) -> void` | `u64,f32,b,u8->` | p3 (int p3)@+0x18: vi-natives declares 32-bit int, x64 reads single low byte u8 (mov r9b, byte ptr [rax + 0x18]). |
| `0x63A4C87D28A78ABD` | `0x03CD6F80` | `OBJECT::_SET_DOOR_RATIO_COUNTERCLOCKWISE` | `param_type_mismatch` | - | `(Any p0, float p1, BOOL p2, int p3) -> void` | `u64,f32,b,u8->` | p3 (int p3)@+0x18: vi-natives declares 32-bit int, x64 reads single low byte u8 (mov r9b, byte ptr [rax + 0x18]). |
| `0x5FADB2F0AE3EEE7D` | `0x03CD6FE0` | `OBJECT::_SET_DOOR_RATIO_TOWARDS_POSITION` | `param_type_mismatch` | - | `(Any door, float ratio, BOOL requestDoor, Vector3 coords, int flags) -> void` | `u64,f32,b,v3,u8->` | p4 (int flags)@+0x28: vi-natives declares 32-bit int, x64 reads single low byte u8 (mov dl, byte ptr [rax + 0x28]). |
| `0xCFA7227120B4BF6D` | `0x04BC7490` | `PERSCHAR::_CAN_PERSCHAR_OWNERSHIP_BE_CLAIMED` | `param_type_mismatch` | - | `(Entity p0, int p1) -> BOOL` | `h,u8->b` | p1 (int p1)@+0x10: vi-natives declares 32-bit int, x64 reads single low byte u8 (mov dl, byte ptr [rax + 0x10]). |
| `0x9AD9ECF1F2C77EED` | `0x04BC98A0` | `PERSCHAR::_DOES_THREAD_OWN_PERSCHAR` | `param_type_mismatch` | - | `(Entity p0, int p1, int p2) -> BOOL` | `h,i32,u8->b` | p2 (int p2)@+0x18: vi-natives declares 32-bit int, x64 reads single low byte u8 (mov r8b, byte ptr [rax + 0x18]). |
| `0x56F4844DF08DFD65` | `0x04BD3D00` | `PERSCHAR::_RELEASE_PERSCHAR_OWNERSHIP` | `param_type_mismatch` | - | `(Entity p0, int p1, int p2, int p3, int p4) -> BOOL` | `h,i32,u8,i32,u8->b` | p2 (int p2)@+0x18: vi-natives declares 32-bit int, x64 reads single low byte u8 (mov r8b, byte ptr [rax + 0x18]); p4 (int p4)@+0x28: vi-natives declares 32-bit int, x64 reads single low byte u8 (mov r10b, byte ptr [rax + 0x28]). |
| `0x57C323B6CFB9608F` | `0x04BDC750` | `PERSCHAR::_TRY_TO_CLAIM_PERSCHAR_OWNERSHIP` | `param_type_mismatch` | - | `(Entity p0, int p1, int p2) -> BOOL` | `h,i32,u8->b` | p2 (int p2)@+0x18: vi-natives declares 32-bit int, x64 reads single low byte u8 (mov r8b, byte ptr [rax + 0x18]). |
| `0x5EE48C3A7C3DDCE6` | `0x04463630` | `STATS::_STAT_DRONE_RACE_RESULT` | `param_type_mismatch` | YES | `(int race, Hash medal, int time, BOOL completed) -> void` | `i32,u32,i32,i32->` | p3 (BOOL completed)@+0x18: vi-natives declares BOOL, x64 reads i32 without cmp/setne (mov r9d, dword ptr [rax + 0x18]). |
| `0x14E5F2782BB15189` | `0x04A8DA00` | `VEHICLE::RETURN_TRAIN_INFO_FROM_HANDLE` | `param_type_mismatch` | - | `(Vehicle p0, int p1, int p2) -> BOOL` | `h,i32,u8->b` | p2 (int p2)@+0x18: vi-natives declares 32-bit int, x64 reads single low byte u8 (mov r8b, byte ptr [rax + 0x18]). |
| `0x0BD67FB8D7739376` | `0x04A814A0` | `VEHICLE::_EQUIP_VEHICLE_SETUP_FORCED` | `param_type_mismatch` | YES | `(Vehicle p0, int setupId, int bakedSetup, BOOL p3) -> BOOL` | `h,i32,i32,u8->b` | p3 (BOOL p3)@+0x20: vi-natives declares BOOL, x64 reads u8 without cmp/setne (mov r9b, byte ptr [rax + 0x20]). |
| `0x0C9944B00BBAAA5B` | `0x04A81510` | `VEHICLE::_EQUIP_VEHICLE_SETUP_IF_VALID` | `param_type_mismatch` | YES | `(Vehicle p0, int p1, int p2, BOOL p3) -> BOOL` | `h,i32,i32,u8->b` | p3 (BOOL p3)@+0x20: vi-natives declares BOOL, x64 reads u8 without cmp/setne (mov r9b, byte ptr [rax + 0x20]). |
| `0xC2CD1FDE5F355294` | `0x04A846C0` | `ITEMDATABASE::_GET_MODEL_PART_OFFSET` | `return_type_mismatch` | YES | `(Any p0, int p1) -> Any` | `u64,i32->struct(24B)` | vi-natives declares 1-cell `Any` return, but x64 writes a 24-byte (3-cell) struct (`xmmword [rax]` + `qword [rax+0x10]`) to [rsi+8] (scripts allocate 3 return cells). |
| `0x2A34841C4E7BC6BE` | `0x04A84790` | `ITEMDATABASE::_GET_MODIFICATION_ITEM_LIST` | `return_type_mismatch` | YES | `(Hash p0) -> Any` | `u32->h` | vi-natives declares 1-cell `Any` return, but x64 writes a 16-byte (2-cell) handle/GUID (`vmovups xmmword [rax], xmm0`) to [rsi+8] (scripts allocate 2 return cells). |
| `0x5A40EA054C33F259` | `0x03E8DA00` | `ITEMDATABASE::_ITEMDATABASE_GET_ITEM_SET_ENTRIES` | `return_type_mismatch` | - | `(Hash p0, Hash p1, int p2) -> Any` | `u32,u32,i32->h` | vi-natives declares 1-cell `Any` return, but x64 writes a 16-byte (2-cell) handle/GUID (`vmovups xmmword [rax], xmm0`) to [rsi+8] (scripts allocate 2 return cells). |
| `0xD6970931B37304B3` | `0x03E8DCC0` | `ITEMDATABASE::_ITEMDATABASE_GET_ITEM_SUBSET_ENTRIES` | `return_type_mismatch` | - | `(Hash p0, Any* p1, int p2) -> Any` | `u32,u64,i32->h` | vi-natives declares 1-cell `Any` return, but x64 writes a 16-byte (2-cell) handle/GUID (`vmovups xmmword [rax], xmm0`) to [rsi+8] (scripts allocate 2 return cells). |
| `0x0E21C2761D0FB0EB` | `0x03E85A00` | `PERSCHAR::_GET_HANDLE_OF_PERSCHAR_OUTFIT` | `return_type_mismatch` | YES | `(Hash perschar, Hash outfit) -> int` | `u32,u32->u32` | Stub stores 32-bit out-struct result via `mov dword ptr [rcx], eax` WITHOUT zero-clearing upper 32 bits of `[rsi+8]` (unlike all 9 sibling out-u32 stubs). |
| `0x10C356DB91BC37FE` | `0x03E87490` | `LAW::_GET_RECOGNITION_BY_LAW_OF_PED_WITH_OUTFIT` | `skipped_internal_slot` | YES | `(Ped ped, int outfitHandle, Hash lawFaction, BOOL incidentActive, Any unused, BOOL p5, BOOL p6) -> int` | `h,i32,u32,b,b,b->u32` | Stub skips internal arg cell(s) +0x28 (p4: Any unused) while reading later cells up to +0x38 (scripts pass 8 cells). |
| `0x13862361F7FDA81F` | `0x03E871C0` | `LAW::_GET_RECOGNITION_STATE_FOR_PED_APPEARANCE` | `skipped_internal_slot` | YES | `(Ped ped, int lawFaction, BOOL incidentActive, BOOL unused, BOOL p4, BOOL p5) -> int` | `h,i32,b,b,b->u32` | Stub skips internal arg cell(s) +0x20 (p3: BOOL unused) while reading later cells up to +0x30 (scripts pass 7 cells). |
| `0xB436A07F7A99227E` | `0x03E87270` | `LAW::_GET_RECOGNITION_STATE_FOR_PED_IDENTITY` | `skipped_internal_slot` | YES | `(Ped p0, int lawFaction, BOOL incidentActive, BOOL p3, BOOL p4, BOOL p5) -> int` | `h,i32,b,b,b->u32` | Stub skips internal arg cell(s) +0x20 (p3: BOOL p3) while reading later cells up to +0x30 (scripts pass 7 cells). |
| `0x030E16E5AB6D70F9` | `0x03E87320` | `LAW::_GET_RECOGNITION_STATE_FOR_PED_VEHICLE` | `skipped_internal_slot` | YES | `(Ped p0, int lawFaction, BOOL incidentActive, BOOL p3, BOOL p4, BOOL p5) -> int` | `h,i32,b,b,b->u32` | Stub skips internal arg cell(s) +0x20 (p3: BOOL p3) while reading later cells up to +0x30 (scripts pass 7 cells). |
| `0x6D33F1CC8C1FB6A6` | `0x03E873D0` | `LAW::_GET_RECOGNITION_STATE_FOR_PED_WITH_OUTFIT_BY_LAW` | `skipped_internal_slot` | YES | `(Ped ped, int outfitCollection, int lawFaction, BOOL incidentActive, Any p4, BOOL p5, BOOL p6) -> int` | `h,i32,i32,b,b,b->u32` | Stub skips internal arg cell(s) +0x28 (p4: Any p4) while reading later cells up to +0x38 (scripts pass 8 cells). |
| `0xC89881405AB31556` | `0x03E87550` | `LAW::_GET_RECOGNITION_VALUE_FOR_PED_KIT` | `skipped_internal_slot` | YES | `(Ped ped, int kit, int lawFaction, BOOL incidentActive, BOOL p4, BOOL p5, BOOL p6) -> float` | `h,i32,i32,b,b,b->f32` | Stub skips internal arg cell(s) +0x28 (p4: BOOL p4) while reading later cells up to +0x38 (scripts pass 8 cells). |
| `0x72BB4D8B509D51E6` | `0x04A8DE90` | `VEHICLE::_SET_ALL_VEHICLE_GENERATORS_ACTIVE_IN_VOLUME` | `skipped_internal_slot` | YES | `(int p0, BOOL p1, BOOL p2, BOOL p3) -> void` | `i32,b,b->` | Stub skips internal arg cell(s) +0x10 (p2: BOOL p2) while reading later cells up to +0x18 (scripts pass 4 cells). |
| `0xF130826A5222E183` | `0x03E8A700` | `INVENTORY::_INVENTORY_GET_ITEM_QUANTITY_IN_PATHSET` | `u64_hash_vs_32bit` | - | `(int p0, Hash p1, Hash p2) -> int` | `i32,u32,u32->u64` | return (int): vi-natives declares 32-bit int, x64 stores full raw 64-bit rax (`mov qword ptr [rcx], rax`). |
| `0xFDC7DDEE3681F2DC` | `0x03E8A760` | `INVENTORY::_INVENTORY_GET_ITEM_QUANTITY_WITH_GUID` | `u64_hash_vs_32bit` | YES | `(int p0, Any* p1, BOOL p2) -> int` | `i32,u64,b->u64` | return (int): vi-natives declares 32-bit int, x64 stores full raw 64-bit rax (`mov qword ptr [rcx], rax`). |
| `0xB49974A8A2B75881` | `0x03E8D760` | `ITEMDATABASE::_ITEMDATABASE_GET_BUNDLE_ITEM_INFO` | `u64_hash_vs_32bit` | YES | `(int p0, Any* p1, int p2, int p3) -> BOOL` | `i32,u64,u64,i32->b` | p2 (int p2)@+0x10: vi-natives declares 32-bit int, x64 loads full 64-bit u64 (mov r8, qword ptr [rax + 0x10]). |
| `0x4F3FC8D791D557F4` | `0x03CD1970` | `OBJECT::_GET_DOOR_ENTITY_FLAG` | `u64_hash_vs_32bit` | YES | `(Hash p0, int p1) -> BOOL` | `u64,i32->b` | p0 (Hash p0)@+0x0: vi-natives declares 32-bit Hash, x64 loads full 64-bit u64 (mov rcx, qword ptr [rax]). |
| `0xCE5A199ACE0F5739` | `0x03CD3440` | `OBJECT::_GET_SUB_ENTITY_OF_DOOR` | `u64_hash_vs_32bit` | - | `(Hash p0) -> Entity` | `u64->h` | p0 (Hash p0)@+0x0: vi-natives declares 32-bit Hash, x64 loads full 64-bit u64 (mov rdx, qword ptr [rax]). |
| `0xBF05E2EF908F9B47` | `0x03CD4CD0` | `OBJECT::_OVERRIDE_DOOR_SPEED` | `u64_hash_vs_32bit` | YES | `(int p0, int p1) -> void` | `u64->` | p0 (int p0)@+0x0: vi-natives declares 32-bit int, x64 loads full 64-bit u64 (mov rcx, qword ptr [rax]). |
| `0xF0959BCF3DE80019` | `0x03CD5960` | `OBJECT::_REGISTER_ON_DOOR_ENTITY_CHANGED` | `u64_hash_vs_32bit` | - | `(int p0, Any p1) -> void` | `u64,u64->` | p0 (int p0)@+0x0: vi-natives declares 32-bit int, x64 loads full 64-bit u64 (mov rcx, qword ptr [rax]). |
| `0x8D486C72956C89A0` | `0x03CD59B0` | `OBJECT::_REGISTER_ON_DOOR_EVENT` | `u64_hash_vs_32bit` | - | `(int p0, Any p1) -> void` | `u64,u64->` | p0 (int p0)@+0x0: vi-natives declares 32-bit int, x64 loads full 64-bit u64 (mov rcx, qword ptr [rax]). |
| `0x39FE8C2E5FF208F9` | `0x04BCDF30` | `PERSCHAR::_GET_PERSCHAR_MODEL_NAME` | `u64_hash_vs_32bit` | YES | `(Hash p0) -> Hash` | `u32->u64` | return (Hash): vi-natives declares 32-bit Hash, x64 stores full raw 64-bit rax (`mov qword ptr [rcx], rax`). |
| `0x64582A4F8B3D4155` | `0x04463BA0` | `STATS::_STAT_HUNTER_ITEM_SOLD` | `u64_hash_vs_32bit` | - | `(Hash p0, Ped p1, int p2, int p3) -> void` | `u32,h,u64,i32->` | p2 (int p2)@+0x18: vi-natives declares 32-bit int, x64 loads full 64-bit u64 (mov r8, qword ptr [rax + 0x18]). |
| `0x0D26F145E9363803` | `0x04463C00` | `STATS::_STAT_HUNTER_PED_SOLD` | `u64_hash_vs_32bit` | - | `(Ped p0, Ped p1, int p2, int p3) -> void` | `h,h,u64,i32->` | p2 (int p2)@+0x20: vi-natives declares 32-bit int, x64 loads full 64-bit u64 (mov r8, qword ptr [rax + 0x20]). |
| `0xC9DF3FBD9F04C379` | `0x04464420` | `STATS::_STAT_PAID_FOR_ITEM` | `u64_hash_vs_32bit` | YES | `(Hash p0, int p1, int p2) -> void` | `u32,u64,i32->` | p1 (int p1)@+0x8: vi-natives declares 32-bit int, x64 loads full 64-bit u64 (mov rdx, qword ptr [rax + 8]). |
| `0x54A63D96614B0E50` | `0x044644C0` | `STATS::_STAT_PAID_VALUE` | `u64_hash_vs_32bit` | - | `(Hash p0, int p1) -> void` | `u32,u64->` | p1 (int p1)@+0x8: vi-natives declares 32-bit int, x64 loads full 64-bit u64 (mov rdx, qword ptr [rax + 8]). |
| `0x60660F2A720A095E` | `0x04A82370` | `VEHICLE::_GET_BOXCAR_MODEL_FROM_TRAIN_CONFIG` | `u64_hash_vs_32bit` | YES | `(Hash trainConfig, int carIndex) -> Hash` | `u32,i32->u64` | return (Hash): vi-natives declares 32-bit Hash, x64 stores full raw 64-bit rax (`mov qword ptr [rcx], rax`). |
| `0xA69A47FF7FACE4E7` | `0x03C06570` | `LAW::_CLEAR_PED_LAW_RECORDS_FOR_FACTION` | `unused_trailing_params` | YES | `(Ped p0, Hash faction, int p2, BOOL p3) -> void` | `h,u32->` | Stub reads only 3 of 5 passed script arg cells; completely ignores trailing p2 (int p2)@+0x18, p3 (BOOL p3)@+0x20. |
| `0xC3939178C5E11AA9` | `0x03C15300` | `LAW::_SET_FOUND_FACTION_TIME_CLEARED` | `unused_trailing_params` | YES | `(Hash faction, int unused) -> void` | `u32->` | Stub reads only 1 of 2 passed script arg cells; completely ignores trailing p1 (int unused)@+0x8. |
| `0xBF05E2EF908F9B47` | `0x03CD4CD0` | `OBJECT::_OVERRIDE_DOOR_SPEED` | `unused_trailing_params` | YES | `(int p0, int p1) -> void` | `u64->` | Stub reads only 1 of 2 passed script arg cells; completely ignores trailing p1 (int p1)@+0x8. |
| `0xFF803F19DF75E777` | `0x04A8C470` | `WEAPON::SET_PED_DROPS_INVENTORY_WEAPON` | `unused_trailing_params` | YES | `(Ped p0, Hash p1, Vector3 p2, BOOL p3) -> void` | `h,u32->` | Stub reads only 3 of 6 passed script arg cells; completely ignores trailing p2 (Vector3 p2)@+0x18, cell@+0x20, p3 (BOOL p3)@+0x28. |

### Concrete x64 Type Upgrades for `Any` Slots (72)

| Hash | RVA | Name | Upstream Confidence | Upstream Sig | Verified Disasm Sig | Upgraded Slots |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `0xF1FDDA92A0A0FE0D` | `0x03E893F0` | `INVENTORY::_INVENTORY_CHANGE_LISTENER_CREATE` | `rage.tools exe-ghidra-consensus-3` | `(int inventoryId, Any callback1, Any callback2, Any callback3, Any callback4, Any callback5, Any callback6) -> int` | `i32,u64,u64,u64,u64,u64,u64->i32` | p1 (callback1)@+0x8: Any -> u64 (mov rdx, qword ptr [rax + 8]); p2 (callback2)@+0x10: Any -> u64 (mov rdx, qword ptr [rax + 0x10]); p3 (callback3)@+0x18: Any -> u64 (mov rdx, qword ptr [rax + 0x18]); p4 (callback4)@+0x20: Any -> u64 (mov rdx, qword ptr [rax + 0x20]); p5 (callback5)@+0x28: Any -> u64 (mov rdx, qword ptr [rax + 0x28]); p6 (callback6)@+0x30: Any -> u64 (mov rdx, qword ptr [rax + 0x30]). |
| `0x8494376A48A2BF5C` | `0x03E89F00` | `INVENTORY::_INVENTORY_GET_ALL_ITEM_DATA_WITH_ITEMID` | `rage.tools exe-ghidra-adjudicated` | `(int inventoryId, int itemId) -> Any` | `i32,i32->u64` | return: Any -> u64 (raw q64 -> [rsi+8]). |
| `0xEEE1A7927BDBDDFD` | `0x03E8AF20` | `INVENTORY::_INVENTORY_LOOKUP_ITEMS_ASYNC` | `rage.tools exe-ghidra-consensus-3` | `(int inventoryId, Any items, BOOL p2, BOOL p3, Any p4, int resultType) -> Any` | `i32,u64,b,b,u64,i32->u64` | p1 (items)@+0x8: Any -> u64 (mov rdx, qword ptr [rax + 8]); p4 (p4)@+0x20: Any -> u64 (mov r11, qword ptr [rax + 0x20]); return: Any -> u64 (raw q64 -> [rsi+8]). |
| `0xDB7F6CAE1493F80E` | `0x03E8B970` | `INVENTORY::_INVENTORY_VALIDATE_ITEM_LIST` | `rage.tools exe-ghidra-consensus` | `(int inventoryId, Any items) -> int` | `i32,u64->i32` | p1 (items)@+0x8: Any -> u64 (mov rdx, qword ptr [rax + 8]). |
| `0x0307BB72CAD44418` | `0x03E8CB50` | `ITEMDATABASE::ITEMDATABASE_FILLOUT_ACQUIRE_COST` | `rage.tools exe-behaviour+list-medium` | `(int p0, Any p1, int p2) -> BOOL` | `i32,u64,i32->b` | p1 (p1)@+0x8: Any -> u64 (mov rdx, qword ptr [rax + 8]). |
| `0xAE754FE0CAE78C11` | `0x04A836C0` | `ITEMDATABASE::_GET_INSTANCE_ITEMS` | `rage.tools iter2-medium` | `() -> Any` | `->u64` | return: Any -> u64 (raw q64 -> [rsi+8]). |
| `0x0681EF3CF8D7BDD6` | `0x04A84670` | `ITEMDATABASE::_GET_MODEL_ITEMS` | `rage.tools estimate low` | `(Any p0, Any* p1) -> void` | `u64,u64->` | p0 (p0)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]). |
| `0x4FB74118B6329EAD` | `0x04A84620` | `ITEMDATABASE::_GET_MODEL_ITEM_KEYS` | `rage.tools estimate low` | `(Any p0, Any* p1) -> void` | `u64,u64->` | p0 (p0)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]). |
| `0xC2CD1FDE5F355294` | `0x04A846C0` | `ITEMDATABASE::_GET_MODEL_PART_OFFSET` | `rage.tools estimate low` | `(Any p0, int p1) -> Any` | `u64,i32->struct(24B)` | p0 (p0)@+0x0: Any -> u64 (mov rdx, qword ptr [rax]). |
| `0x464CBA94B8F82BF2` | `0x04A84730` | `ITEMDATABASE::_GET_MODEL_PART_SCALE` | `rage.tools estimate low` | `(Any p0) -> float` | `u64->f32` | p0 (p0)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]). |
| `0x65186BF78E105866` | `0x03E8C990` | `ITEMDATABASE::_ITEMDATABASE_CREATE_ITEM_COLLECTION` | `rage.tools listing-guess` | `(Any p0, Any p1, Any* p2, Any p3, Any p4, Any p5, Any p6, int p7, int* p8, int p9, int p10) -> int` | `struct(48B),u64,u8,u64,i32,i32->i32` | p6 (p6)@+0x30: Any -> u64 (mov rcx, qword ptr [rax + 0x30]). |
| `0xCD3C022E858E82B5` | `0x03E8D3A0` | `ITEMDATABASE::_ITEMDATABASE_GET_BUNDLE_INFO` | `rage.tools exe-behaviour-medium` | `(int p0, Any p1, int p2) -> BOOL` | `i32,u64,i32->b` | p1 (p1)@+0x8: Any -> u64 (mov rdx, qword ptr [rax + 8]). |
| `0xFFE079C8E451C6C2` | `0x03E8DD30` | `ITEMDATABASE::_ITEMDATABASE_GET_ITEM_SUBSETS` | `rage.tools iter1-medium` | `(Hash p0, Any p1, int p2) -> Any` | `u32,u64,i32->u64` | p1 (p1)@+0x8: Any -> u64 (mov rdx, qword ptr [rax + 8]); return: Any -> u64 (raw q64 -> [rsi+8]). |
| `0xCF65B110D1B61FD3` | `0x03C1B220` | `LAW::_REGISTER_LAW_RECORD_CALLBACK` | `rage.tools estimate low` | `(Any p0) -> void` | `u64->` | p0 (p0)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]). |
| `0x2979BE146454AA8E` | `0x03C1B270` | `LAW::_REGISTER_LAW_RECORD_UPDATE_CALLBACK` | `rage.tools estimate low` | `(Any p0) -> void` | `u64->` | p0 (p0)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]). |
| `0xC97EB5637561E5B9` | `0x03C1B540` | `LAW::_UNREGISTER_LAW_RECORD_CALLBACK` | `rage.tools estimate low` | `(Any p0) -> void` | `u64->` | p0 (p0)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]). |
| `0x931FB9A64F52A3C5` | `0x03C1B590` | `LAW::_UNREGISTER_LAW_RECORD_UPDATE_CALLBACK` | `rage.tools estimate low` | `(Any p0) -> void` | `u64->` | p0 (p0)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]). |
| `0x03F702CB2068322B` | `0x03CD02B0` | `OBJECT::DOOR_SYSTEM_GET_IS_PHYSICS_LOADED` | `corroborated` | `(Any p0) -> BOOL` | `u64->b` | p0 (p0)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]). |
| `0xB7D41A12927A624F` | `0x03CCD880` | `OBJECT::_ASSOCIATE_DOOR_FLAGS_REQUEST_WITH_SCRIPT` | `rage.tools exe-behaviour-medium` | `(Any p0, BOOL p1, BOOL p2) -> void` | `u64,b,b->` | p0 (p0)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]). |
| `0xADC134C21B0AB75D` | `0x03CCE120` | `OBJECT::_CLEAR_DOOR_FLAGS_REQUEST` | `rage.tools exe-behaviour-medium` | `(Any p0, BOOL p1) -> void` | `u64,b->` | p0 (p0)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]). |
| `0x38DF8677F06E106C` | `0x03E838F0` | `OBJECT::_CREATE_KIT_OBJECT_ASYNC` | `rage.tools exe-ghidra-consensus` | `(int item, Vector3 coords, Vector3 rotation, BOOL p3, Any p4, int typeHandle) -> Any` | `i32,v3,v3,b,u64,i32->u64` | p4 (p4)@+0x30: Any -> u64 (mov r11, qword ptr [rax + 0x30]); return: Any -> u64 (raw q64 -> [rsi+8]). |
| `0x5ABD65B978E27958` | `0x03CD0A50` | `OBJECT::_GET_ARE_DOOR_UNLOCK_OVERRIDE_SET` | `rage.tools estimate low` | `(Any p0) -> BOOL` | `u64->b` | p0 (p0)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]). |
| `0x19C74A0B460288D6` | `0x03CD1C70` | `OBJECT::_GET_DOORS_IN_GROUP` | `rage.tools exe-ghidra-consensus` | `(Hash group) -> Any` | `u32->u64` | return: Any -> u64 (raw q64 -> [rsi+8]). |
| `0xC4502554656C40E2` | `0x03CD19D0` | `OBJECT::_GET_DOOR_ENTITY_GROUP` | `rage.tools exe-ghidra-consensus-3` | `(Any door) -> int` | `u64->u32` | p0 (door)@+0x0: Any -> u64 (mov rdx, qword ptr [rax]). |
| `0x582304C39FD40485` | `0x03CD1B50` | `OBJECT::_GET_DOOR_IS_FLAG_SET` | `rage.tools exe-behaviour-medium` | `(Any p0, Any p1) -> BOOL` | `u64,u64->b` | p0 (p0)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]); p1 (p1)@+0x8: Any -> u64 (mov rdx, qword ptr [rax + 8]). |
| `0xA35FFAE3A19190C1` | `0x03CD1C10` | `OBJECT::_GET_DOOR_TARGET_OPEN_RATIO` | `rage.tools exe-behaviour-medium` | `(Any p0) -> float` | `u64->f32` | p0 (p0)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]). |
| `0x0BA017E7BE1AA375` | `0x04C13780` | `OBJECT::_GET_OBJECT_EFFECT_PARAM_FLOAT` | `rage.tools exe-behaviour-medium` | `(Entity p0, int p1, int p2, Any p3) -> BOOL` | `h,i32,i32,u64->b` | p3 (p3)@+0x20: Any -> u64 (mov r9, qword ptr [rax + 0x20]). |
| `0xD74DEAB640ACE9DC` | `0x044BF220` | `OBJECT::_GET_OBJECT_ITEM_ID` | `rage.tools exe-ghidra-consensus-3` | `(Entity p0) -> Any` | `h->u64` | return: Any -> u64 (raw q64 -> [rsi+8]). |
| `0xFE4F0AC3A113154B` | `0x03CD37E0` | `OBJECT::_HAS_DOOR_BEEN_REGISTERED` | `rage.tools exe-ghidra-consensus-3` | `(Any doorId) -> BOOL` | `u64->b` | p0 (doorId)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]). |
| `0x6412EED4713A26E5` | `0x03CD39C0` | `OBJECT::_IS_BARRED_DOOR` | `rage.tools estimate low` | `(Any p0) -> BOOL` | `u64->b` | p0 (p0)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]). |
| `0xFB6559CAAF4BB56B` | `0x03CD3A20` | `OBJECT::_IS_BREACHABLE_DOOR` | `rage.tools estimate low` | `(Any p0) -> BOOL` | `u64->b` | p0 (p0)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]). |
| `0xDD4AA653EA2F8271` | `0x03CD3A80` | `OBJECT::_IS_BROKEN_DOOR` | `rage.tools exe-ghidra-consensus-3` | `(Any doorId) -> BOOL` | `u64->b` | p0 (doorId)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]). |
| `0xAFA6B4522B4C26F0` | `0x03CD47B0` | `OBJECT::_IS_PED_USING_DOOR` | `rage.tools exe-ghidra-consensus-3` | `(Any doorId) -> BOOL` | `u64->b` | p0 (doorId)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]). |
| `0xB6A97E8EE814A32A` | `0x03CD4B20` | `OBJECT::_IS_STUCK_DOOR` | `rage.tools exe-ghidra-consensus-3` | `(Any doorId) -> BOOL` | `u64->b` | p0 (doorId)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]). |
| `0xD9EA3C9383EA2D5F` | `0x03CD5910` | `OBJECT::_REGISTER_ON_ANY_DOOR_EVENT` | `rage.tools exe-ghidra-consensus-3` | `(Any callback) -> void` | `u64->` | p0 (callback)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]). |
| `0xF0959BCF3DE80019` | `0x03CD5960` | `OBJECT::_REGISTER_ON_DOOR_ENTITY_CHANGED` | `rage.tools estimate low` | `(int p0, Any p1) -> void` | `u64,u64->` | p1 (p1)@+0x8: Any -> u64 (mov rdx, qword ptr [rax + 8]). |
| `0x8D486C72956C89A0` | `0x03CD59B0` | `OBJECT::_REGISTER_ON_DOOR_EVENT` | `rage.tools iter2-medium` | `(int p0, Any p1) -> void` | `u64,u64->` | p1 (p1)@+0x8: Any -> u64 (mov rdx, qword ptr [rax + 8]). |
| `0x399E0B206844DDFF` | `0x03CD5A00` | `OBJECT::_REGISTER_ON_DOOR_FLAG_CHANGED` | `rage.tools exe-behaviour-medium` | `(Any p0, Any p1) -> void` | `u64,u64->` | p0 (p0)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]); p1 (p1)@+0x8: Any -> u64 (mov rdx, qword ptr [rax + 8]). |
| `0x313A665390F9BECD` | `0x03CD5A50` | `OBJECT::_REGISTER_ON_DOOR_OPEN_RATIO_CHANGED` | `rage.tools exe-ghidra-medium` | `(Any door, Any callback) -> void` | `u64,u64->` | p0 (door)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]); p1 (callback)@+0x8: Any -> u64 (mov rdx, qword ptr [rax + 8]). |
| `0x395269F19E3F424E` | `0x03CD5FF0` | `OBJECT::_REQUEST_SET_DOOR_FLAGS` | `rage.tools exe-ghidra-medium` | `(Any door, BOOL scripted, int flagsToSet, int flagsMask, int flagsExtra) -> void` | `u64,b,i32,i32,i32->` | p0 (door)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]). |
| `0xA2A64F95E82383DD` | `0x03CD6170` | `OBJECT::_RESET_DOOR_ACCESS_GROUP` | `rage.tools estimate low` | `(Any p0) -> void` | `u64->` | p0 (p0)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]). |
| `0x3B63083E829E8335` | `0x03CD61C0` | `OBJECT::_RESET_DOOR_ACCESS_TYPE` | `rage.tools estimate low` | `(Any p0) -> void` | `u64->` | p0 (p0)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]). |
| `0xCC07BD2C9EB2F4BA` | `0x03CD6120` | `OBJECT::_RESET_DOOR_ENTITY_FLAG` | `rage.tools exe-ghidra-adjudicated` | `(Any door) -> void` | `u64->` | p0 (door)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]). |
| `0x0D3F1ADC72DBF7CB` | `0x03CD6CB0` | `OBJECT::_SET_DOOR_ACCESS_TYPE` | `rage.tools estimate low` | `(Any p0, Hash p1) -> void` | `u64,u32->` | p0 (p0)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]). |
| `0xDD9AF6E8DA22B212` | `0x03CD6D00` | `OBJECT::_SET_DOOR_AUTOMATIC_DISTANCE` | `rage.tools exe-ghidra-medium` | `(Any door, float distance) -> void` | `u64,f32->` | p0 (door)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]). |
| `0xCFF9370180BA74AB` | `0x03CD6DB0` | `OBJECT::_SET_DOOR_FLAGS` | `rage.tools exe-behaviour-medium` | `(Any p0, Any p1) -> void` | `u64,u64->` | p0 (p0)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]); p1 (p1)@+0x8: Any -> u64 (mov rdx, qword ptr [rax + 8]). |
| `0x1DE879FD25AF2169` | `0x03CD6E00` | `OBJECT::_SET_DOOR_LOCK_STATE` | `rage.tools exe-ghidra-consensus-3` | `(Any door, int state) -> void` | `u64,i32->` | p0 (door)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]). |
| `0x3A20BEF482A4EB87` | `0x03CD6EB0` | `OBJECT::_SET_DOOR_RATIO_AWAY_FROM_POSITION` | `rage.tools iter1-medium` | `(Any p0, float p1, BOOL p2, Vector3 p3, int p4) -> void` | `u64,f32,b,v3,u8->` | p0 (p0)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]). |
| `0x74747C1F19CCFE39` | `0x03CD6F20` | `OBJECT::_SET_DOOR_RATIO_CLOCKWISE` | `rage.tools iter1-medium` | `(Any p0, float p1, BOOL p2, int p3) -> void` | `u64,f32,b,u8->` | p0 (p0)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]). |
| `0x63A4C87D28A78ABD` | `0x03CD6F80` | `OBJECT::_SET_DOOR_RATIO_COUNTERCLOCKWISE` | `rage.tools iter1-medium` | `(Any p0, float p1, BOOL p2, int p3) -> void` | `u64,f32,b,u8->` | p0 (p0)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]). |
| `0x5FADB2F0AE3EEE7D` | `0x03CD6FE0` | `OBJECT::_SET_DOOR_RATIO_TOWARDS_POSITION` | `rage.tools exe-ghidra-consensus-3` | `(Any door, float ratio, BOOL requestDoor, Vector3 coords, int flags) -> void` | `u64,f32,b,v3,u8->` | p0 (door)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]). |
| `0x47ED6DBD9052004A` | `0x03CD8F50` | `OBJECT::_START_DOOR_SWING_AWAY_FROM_PLAYER` | `rage.tools exe-behaviour-medium` | `(Any p0, float p1, BOOL p2) -> void` | `u64,f32,b->` | p0 (p0)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]). |
| `0x560B2C8F98982057` | `0x03CD8FB0` | `OBJECT::_START_DOOR_SWING_AWAY_FROM_POSITION` | `rage.tools exe-behaviour-medium` | `(Any p0, float p1, BOOL p2, Vector3 p3) -> void` | `u64,f32,b,v3->` | p0 (p0)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]). |
| `0x20EC7702F599BCE0` | `0x03CD9020` | `OBJECT::_START_DOOR_SWING_CLOCKWISE` | `rage.tools exe-ghidra-medium` | `(Any door, float speed, BOOL toggle) -> void` | `u64,f32,b->` | p0 (door)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]). |
| `0x3CE0D06D17E5230F` | `0x03CD9080` | `OBJECT::_START_DOOR_SWING_COUNTERCLOCKWISE` | `rage.tools exe-ghidra-medium` | `(Any door, float speed, BOOL toggle) -> void` | `u64,f32,b->` | p0 (door)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]). |
| `0x5372511E1F717AFE` | `0x03CD90E0` | `OBJECT::_START_DOOR_SWING_TOWARDS_POSITION` | `rage.tools exe-ghidra-consensus` | `(Any door, float speed, BOOL toggle, Vector3 coords) -> void` | `u64,f32,b,v3->` | p0 (door)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]). |
| `0xEAD93914F4F2AE6F` | `0x04A96890` | `OBJECT::_TRY_GET_OBJECT_GUID` | `rage.tools exe-behaviour-medium` | `(Object p0, Any p1) -> BOOL` | `h,u64->b` | p1 (p1)@+0x10: Any -> u64 (mov rdx, qword ptr [rax + 0x10]). |
| `0x8508E2CB3193B91F` | `0x03CD9CC0` | `OBJECT::_UNREGISTER_DOOR_ENTITY_HANDLER` | `rage.tools exe-ghidra-consensus-3` | `(Any door) -> void` | `u64->` | p0 (door)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]). |
| `0xCBD31FB762AAE2C8` | `0x03CD9D10` | `OBJECT::_UNREGISTER_DOOR_EVENT_HANDLER` | `rage.tools exe-ghidra-consensus-3` | `(Any door) -> void` | `u64->` | p0 (door)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]). |
| `0x281B084452BF53D8` | `0x03CD9D60` | `OBJECT::_UNREGISTER_DOOR_FLAG_CHANGED_HANDLER` | `rage.tools exe-behaviour-medium` | `(Any p0) -> void` | `u64->` | p0 (p0)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]). |
| `0x7D23A5EF4A67E1DF` | `0x03CD9DB0` | `OBJECT::_UNREGISTER_DOOR_OPEN_RATIO_HANDLER` | `rage.tools exe-behaviour-medium` | `(Any p0) -> void` | `u64->` | p0 (p0)@+0x0: Any -> u64 (mov rcx, qword ptr [rax]). |
| `0x6938061DC7C7076C` | `0x04BCA2A0` | `PERSCHAR::_FORCE_SPAWN_PERSCHAR_ASYNC` | `rage.tools exe-behaviour-medium` | `(Entity p0, Any p1, int p2) -> Any` | `h,u64,i32->u64` | p1 (p1)@+0x10: Any -> u64 (mov rdx, qword ptr [rax + 0x10]); return: Any -> u64 (raw q64 -> [rsi+8]). |
| `0xDA5A36CE85898F68` | `0x04BCDD30` | `PERSCHAR::_GET_PERSCHAR_DISPLAY_NAME` | `rage.tools exe-ghidra-medium` | `(Hash perscharHash) -> Any` | `u32->u64` | return: Any -> u64 (raw q64 -> [rsi+8]). |
| `0x3879AA499D7513C7` | `0x04BCDEE0` | `PERSCHAR::_GET_PERSCHAR_LOCALIZED_NAME` | `rage.tools exe-ghidra-medium` | `(Hash perscharHash) -> Any` | `u32->u64` | return: Any -> u64 (raw q64 -> [rsi+8]). |
| `0x4A36708A59FA5270` | `0x03E8FA80` | `PERSCHAR::_RESET_SPECIFIC_PERSCHAR_DIRT_ZONES` | `rage.tools exe-behaviour-medium` | `(Hash perscharHash, Any zoneHashes) -> void` | `u32,u64->` | p1 (zoneHashes)@+0x8: Any -> u64 (mov rdx, qword ptr [rax + 8]). |
| `0xB776F68AB1521E6B` | `0x04461C60` | `PERSCHAR::_SAVEGAME_AWAIT_PERSCHAR` | `rage.tools exe-ghidra-medium` | `(int characterHash, int timeoutMs, Any cancellationToken, int callerLine) -> Any` | `i32,i32,u64,i32->u64` | p2 (cancellationToken)@+0x10: Any -> u64 (mov r8, qword ptr [rax + 0x10]); return: Any -> u64 (raw q64 -> [rsi+8]). |
| `0x6616897E9C93C20C` | `0x04461E20` | `PERSCHAR::_SAVEGAME_WAIT_FOR_PLAYER_PERSCHAR` | `rage.tools exe-ghidra-medium` | `(int timeoutMs, Any cancellationToken, int callerLine) -> Any` | `i32,u64,i32->u64` | p1 (cancellationToken)@+0x8: Any -> u64 (mov rdx, qword ptr [rax + 8]); return: Any -> u64 (raw q64 -> [rsi+8]). |
| `0xB5A5A173743AAAFC` | `0x04BDADF0` | `PERSCHAR::_SET_PERSCHAR_MODEL` | `rage.tools exe-behaviour-medium` | `(Hash p0, Any p1) -> void` | `u32,u64->` | p1 (p1)@+0x8: Any -> u64 (mov rdx, qword ptr [rax + 8]). |
| `0xB8BE88D853EF6F30` | `0x04BDB050` | `PERSCHAR::_SET_PERSCHAR_VEHICLE_MODEL` | `rage.tools exe-behaviour-medium` | `(int p0, Any p1) -> void` | `i32,u64->` | p1 (p1)@+0x8: Any -> u64 (mov rdx, qword ptr [rax + 8]). |
| `0x3AC50C3C66808414` | `0x04463C70` | `STATS::_STAT_HUSTLE_RESULT` | `rage.tools iter1-medium` | `(int p0, int p1, Any p2) -> void` | `i32,i32,u64->` | p2 (p2)@+0x10: Any -> u64 (mov r8, qword ptr [rax + 0x10]). |
| `0x040A2DCCD0A3E2E6` | `0x04A82BC0` | `WEAPON::_GET_DEFAULT_AMMO_SLOT_FLAGS_FOR_WEAPON` | `rage.tools exe-ghidra-consensus-3` | `(int weapon_key, Any slot) -> int` | `i32,u64->i32` | p1 (slot)@+0x8: Any -> u64 (mov rdx, qword ptr [rax + 8]). |
| `0x9F82522B74A82A30` | `0x03E886A0` | `WEAPON::_GET_WEAPON_OBJECT_GUID` | `rage.tools exe-behaviour-medium` | `(Object p0, Any p1) -> void` | `h,u64->` | p1 (p1)@+0x10: Any -> u64 (mov rdx, qword ptr [rax + 0x10]). |

## Complete Verified Native Index (1,066 Natives)

### `VEHICLE` (363 Newly Verified -> 699/699 = 100.0%)

| Hash | RVA | Name | Verified Sig | `impl_va` | Prior Confidence |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `0x3A60943E38F056FC` | `0x04A7E760` | `ADD_VEHICLE_UPSIDEDOWN_CHECK` | `h->` | `0x144ABDB60` | `rage.tools exe-behaviour+list` |
| `0xA5E49BD65F5BDBAF` | `0x04A7EBF0` | `ARE_ANY_VEHICLE_SEATS_FREE` | `h,b->b` | `0x144ABD680` | `corroborated` |
| `0x4563A26F481C4259` | `0x04A7ECC0` | `ARE_WINGS_OF_PLANE_INTACT` | `h->b` | `0x144ABD5E0` | `rage.tools r2-official` |
| `0x3834F382E4AF4596` | `0x04A7EDD0` | `ATTACH_CONTAINER_TO_HANDLER_FRAME_WHEN_LINED_UP` | `h,h->` | `0x144ABD2D0` | `inferred-high` |
| `0x239E7047ECACEBD3` | `0x04A7EF50` | `ATTACH_VEHICLE_ON_TO_TRAILER` | `h,h,i32->` | `0x144ABD0C0` | `rage.tools exe-ghidra-medium-official` |
| `0x7423906E9A963923` | `0x04A7F030` | `ATTACH_VEHICLE_TO_TRAILER` | `h,h,f32->` | `0x144ABCF70` | `inferred-high` |
| `0x17BBFE4ACBF7D4FB` | `0x04A7F470` | `CAN_ANCHOR_BOAT_HERE` | `h->b` | `0x144ABC180` | `rage.tools model-verified-medium` |
| `0x8220BB95272A44A8` | `0x04A7FAF0` | `CLEAR_LAST_DRIVEN_VEHICLE` | `->` | `0x144ABB940` | `rage.tools model-verified-medium` |
| `0xC4AD19D8F7614287` | `0x04A7FCA0` | `CLEAR_VEHICLE_GENERATOR_AREA_OF_INTEREST` | `->` | `0x144ABB7A0` | `rage.tools model-verified-medium` |
| `0xD7BA8774BEA96B8F` | `0x04A7FD40` | `CLEAR_VEHICLE_ROUTE_HISTORY` | `h->` | `0x144ABB710` | `rage.tools model-verified-medium` |
| `0x7A0E80085CEDF5EC` | `0x04A804A0` | `DELETE_ALL_TRAINS` | `->` | `0x144AB71D0` | `corroborated` |
| `0xF8174A8FF2C9CF04` | `0x04A804E0` | `DELETE_MISSION_TRAIN` | `u64->` | `0x144AB7140` | `corroborated` |
| `0x91753F641F5D1848` | `0x04A80620` | `DETACH_ENTITY_FROM_CARGOBOB` | `h,h->` | `0x144AB7050` | `rage.tools exe-ghidra-medium-official` |
| `0xFDC3FF6D4426BD55` | `0x04A80690` | `DETACH_VEHICLE_FROM_ANY_CARGOBOB` | `h->b` | `0x144AB6FF0` | `rage.tools model-verified-medium` |
| `0x52217E13FD005437` | `0x04A807A0` | `DETACH_VEHICLE_FROM_TOW_TRUCK` | `h,h->` | `0x144AB6F30` | `rage.tools model-verified-medium` |
| `0xC2AA01AE86445C34` | `0x04A80810` | `DETACH_VEHICLE_FROM_TRAILER` | `h->` | `0x144AB6EF0` | `rage.tools model-verified` |
| `0x73ECAFC5B85FCEBB` | `0x04A81010` | `DOES_VEHICLE_HAVE_WEAPONS` | `h->b` | `0x144AB66F0` | `rage.tools exe-behaviour+list-medium` |
| `0x46BF6C6691559A1D` | `0x04A823D0` | `GET_BREAKABLE_VEHICLE_LOCK_OBJECT` | `h,i32->h` | `0x144AB3F20` | `rage.tools context+layout` |
| `0x6F01E9E1DD20E629` | `0x04A82F40` | `GET_ENTITY_ATTACHED_TO_CARGOBOB` | `h->h` | `0x145E8C060` | `rage.tools iter1-official` |
| `0xC0A55E5736330E13` | `0x04A82FB0` | `GET_ENTITY_ATTACHED_TO_TOW_TRUCK` | `h->h` | `0x144AB2880` | `rage.tools model-verified-medium` |
| `0xEE4205B1CDCE0A87` | `0x04A83840` | `GET_IS_BOAT_CAPSIZED` | `h->b` | `0x144AB1C70` | `rage.tools model-verified-medium` |
| `0xD33613CFE552CF8A` | `0x04A839C0` | `GET_IS_VEHICLE_ENGINE_RUNNING` | `h->b` | `0x144AB1900` | `rage.tools model-verified` |
| `0xED2A9000E44053EB` | `0x04A84D60` | `GET_NUM_BREAKABLE_VEHICLE_LOCK_OBJECTS` | `h->i32` | `0x144AAEBD0` | `rage.tools exe-behaviour+list` |
| `0xB3246CD32F04F6C5` | `0x04A85F50` | `GET_TRAIN_CARRIAGE` | `h,i32->h` | `0x144AAC710` | `corroborated` |
| `0xA6C187F86AE53D5F` | `0x04A86070` | `GET_VEHICLE_ATTACHED_TO_CARGOBOB` | `h->h` | `0x144AAC5C0` | `inferred-high` |
| `0x0B586D9EFBE0BE69` | `0x04A861C0` | `GET_VEHICLE_CAUSE_OF_DESTRUCTION` | `h->u32` | `0x144AAC480` | `rage.tools model-verified` |
| `0xB9A1D69F41F0839E` | `0x04A862E0` | `GET_VEHICLE_CLASS` | `h->u32` | `0x144AAC1F0` | `rage.tools model-verified` |
| `0x098A5D55219FEBD4` | `0x04A86410` | `GET_VEHICLE_DOOR_ANGLE_RATIO` | `h,i32->f32` | `0x144AAC040` | `rage.tools model-verified` |
| `0xC69FD0AC27EBDCDC` | `0x04A86640` | `GET_VEHICLE_ENVEFF_SCALE` | `h->f32` | `0x144AABE50` | `inferred-high` |
| `0xE972168150B97EF6` | `0x04A86790` | `GET_VEHICLE_INDIVIDUAL_DOOR_LOCK_STATUS` | `h,i32->i32` | `0x144AABCA0` | `rage.tools model-verified` |
| `0xB9DE77E58B70307F` | `0x04A867F0` | `GET_VEHICLE_LAYOUT_HASH` | `h->u32` | `0x144AABC50` | `rage.tools exe-behaviour+list-medium` |
| `0x613CF8BE307985DC` | `0x04A87240` | `GET_VEHICLE_TRAILER_VEHICLE` | `h,u64->b` | `0x145E8BD40` | `corroborated` |
| `0xA1E703CED8FE2FE2` | `0x04A88060` | `HAS_INSTANT_FILL_VEHICLE_POPULATION_FINISHED` | `->b` | `0x144AA9590` | `corroborated` |
| `0xCFD94ED0E00FF24B` | `0x04A88660` | `INSTANTLY_FILL_VEHICLE_POPULATION` | `->` | `0x145A74100` | `corroborated` |
| `0x3C606152DC93FBC2` | `0x04A887C0` | `IS_ANY_PED_RAPPELLING_FROM_HELI` | `h->b` | `0x144AA8D10` | `rage.tools exe-behaviour+list-medium` |
| `0x3B8DE6D73078E050` | `0x04A88940` | `IS_BIG_VEHICLE` | `h->b` | `0x144AA8BD0` | `rage.tools model-verified-medium` |
| `0x9189233313C710AC` | `0x04A889A0` | `IS_BOAT_ANCHORED` | `h->b` | `0x144AA8B50` | `rage.tools model-verified` |
| `0x0B5C14A87F22334D` | `0x04A88D10` | `IS_ENTRY_POINT_FOR_SEAT_CLEAR` | `h,h,i32,b,b->b` | `0x144AA8700` | `corroborated` |
| `0x573F05454566636A` | `0x04A88EF0` | `IS_HELI_PART_BROKEN` | `h,b,b,b->b` | `0x144AA8570` | `rage.tools model-verified` |
| `0xB24186B0315E971B` | `0x04A896C0` | `IS_SEAT_WARP_ONLY` | `h,i32->b` | `0x144AA7D70` | `rage.tools layout` |
| `0x8E42F445123DFA25` | `0x04A89AE0` | `IS_TURRET_SEAT` | `h,i32->b` | `0x144AA7CD0` | `rage.tools model-verified` |
| `0xCF8C9C9D77880E7A` | `0x04A89D30` | `IS_VEHICLE_ATTACHED_TO_TOW_TRUCK` | `h,h->b` | `0x140D34FC0` | `rage.tools model-verified-medium` |
| `0xC427798F0A4DD78D` | `0x04A89DA0` | `IS_VEHICLE_ATTACHED_TO_TRAILER` | `h->b` | `0x145E8BC10` | `rage.tools model-verified-medium` |
| `0xFC25F193BFBAD843` | `0x04A89E60` | `IS_VEHICLE_BEING_BROUGHT_TO_HALT` | `h->b` | `0x144AA7AE0` | `rage.tools iter1-official` |
| `0x1CCF9BB8A9653CFA` | `0x04A89F80` | `IS_VEHICLE_DOOR_DAMAGED` | `h,i32->b` | `0x144AA79A0` | `rage.tools model-verified` |
| `0xC3856EF8851E6EEB` | `0x04A89FE0` | `IS_VEHICLE_DOOR_FULLY_OPEN` | `h,i32->b` | `0x144AA78D0` | `corroborated` |
| `0x219079AB3CB207EC` | `0x04A8A1C0` | `IS_VEHICLE_HIGH_DETAIL` | `h->b` | `0x144AA76F0` | `rage.tools model-verified-medium` |
| `0x03F9F3B7C0AFD657` | `0x04A8A220` | `IS_VEHICLE_IN_BURNOUT` | `h->b` | `0x144AA76A0` | `corroborated` |
| `0xD69AB11FF2A2EE6A` | `0x04A8A420` | `IS_VEHICLE_ON_ALL_WHEELS` | `h->b` | `0x144AA74A0` | `corroborated` |
| `0xAC4B03AA1BBE659C` | `0x04BF6C50` | `IS_VEHICLE_ON_FIRE` | `h->b` | `0x144C06050` | `rage.tools context+layout` |
| `0x14E9193CDDCCA2CF` | `0x04A8A8A0` | `IS_VEHICLE_STOLEN` | `h->b` | `0x144AA6DE0` | `rage.tools model-verified-medium` |
| `0x8CECADBE873CCEE5` | `0x04A8A960` | `IS_VEHICLE_STOPPED` | `h->b` | `0x144AA6D50` | `corroborated` |
| `0x7A7FC329F4A12926` | `0x04A8A9C0` | `IS_VEHICLE_STUCK_ON_ROOF` | `h->b` | `0x144AA6D00` | `inferred-high` |
| `0x6C6AFC3AE54568AC` | `0x04A8AA20` | `IS_VEHICLE_STUCK_TIMER_UP` | `h,i32,i32->b` | `0x144AA6C80` | `corroborated` |
| `0xD1B461FC37233075` | `0x04A8AB60` | `IS_VEHICLE_WHEEL_DESTROYED` | `h,u64->b` | `0x1411CF470` | `rage.tools layout` |
| `0xC1FA4ED3F186EF59` | `0x04A8ABD0` | `IS_VEHICLE_WINDOW_INTACT` | `h,i32->b` | `0x144AA6B30` | `corroborated` |
| `0x3F617F44825B0699` | `0x04A8AC90` | `IS_VEHICLE_WRECKED` | `h->b` | `0x145E8BB00` | `rage.tools layout+scripthook-vi` |
| `0x5B0D1BD10525D76C` | `0x04A8BB50` | `LOWER_FORKLIFT_FORKS` | `h->` | `0x144AA6580` | `rage.tools exe-behaviour+list-medium` |
| `0x90DCE48DDC4A0657` | `0x04A8D270` | `REMOVE_VEHICLE_UPSIDEDOWN_CHECK` | `h->` | `0x144AA50F0` | `rage.tools model-verified-medium` |
| `0xEA0D220E8BA0EA5D` | `0x04A8D2D0` | `REMOVE_VEHICLE_WINDOW` | `h,i32->` | `0x144AA5090` | `corroborated` |
| `0x742DDCA87B47E108` | `0x04A8D690` | `REQUEST_VEHICLE_HIGH_DETAIL_MODEL` | `h->` | `0x144AA4C80` | `corroborated` |
| `0x70827749DCD674B9` | `0x04A8D900` | `RESET_VEHICLE_STUCK_TIMER` | `h,i32->` | `0x144AA4A50` | `corroborated` |
| `0x2D591A002FDD2F1D` | `0x04A8D960` | `RESET_VEHICLE_WHEELS` | `h,b->` | `0x144AA4A00` | `rage.tools context+layout+model` |
| `0x14E5F2782BB15189` | `0x04A8DA00` | `RETURN_TRAIN_INFO_FROM_HANDLE` | `h,i32,u8->b` | `0x144AA4990` | `rage.tools layout` |
| `0x295C2A6C00FD3840` | `0x04A8DA70` | `ROLL_DOWN_WINDOW` | `h,i32->` | `0x145AAC740` | `rage.tools model-verified` |
| `0x96BAA334B9DDFC73` | `0x04A8DAD0` | `ROLL_DOWN_WINDOWS` | `h->` | `0x14576A680` | `rage.tools model-verified` |
| `0xDA11EA31D6B94BA3` | `0x04A8DB30` | `ROLL_UP_WINDOW` | `h,i32->` | `0x144AA4950` | `rage.tools model-verified` |
| `0x15A8D414E7A35DC4` | `0x04A8DDC0` | `SET_AIRCRAFT_PILOT_SKILL_NOISE_SCALAR` | `h,f32->` | `0x144AA4610` | `rage.tools context+layout` |
| `0x12821C6072CDCF5F` | `0x04A8DFF0` | `SET_ALLOW_VEHICLE_EXPLODES_ON_CONTACT` | `h,b->` | `0x144AA4470` | `corroborated` |
| `0x775FD3DBC2A69191` | `0x04A8DF50` | `SET_ALL_VEHICLE_GENERATORS_ACTIVE` | `->` | `0x144AA4520` | `corroborated` |
| `0x4BC5A54C77EE34E7` | `0x04A8E500` | `SET_BIKE_EASY_TO_LAND` | `h,b->` | `0x144AA3AC0` | `rage.tools iter1-official` |
| `0x796B354617DD1CEB` | `0x04A8E560` | `SET_BIKE_ON_STAND` | `h,f32,f32->` | `0x144AA3A30` | `rage.tools context+layout+model` |
| `0xFA46D9A65154FBB0` | `0x04A8E620` | `SET_BOAT_ANCHOR` | `h,b->` | `0x145E8B8E0` | `corroborated` |
| `0xC680D1B468E61AB3` | `0x04A8E680` | `SET_BOAT_DISABLE_AVOIDANCE` | `h,b->` | `0x144AA3980` | `inferred-high` |
| `0x5CFCF7E3AD0088ED` | `0x04A8E6E0` | `SET_BOAT_IGNORE_LAND_PROBES` | `h,b->` | `0x144AA38F0` | `rage.tools exe-ghidra-official` |
| `0xAAF295601CD9EACD` | `0x04A8E740` | `SET_BOAT_LOW_LOD_ANCHOR_DISTANCE` | `h,f32->` | `0x144AA3890` | `corroborated` |
| `0xFA65C858D7988E0C` | `0x04A8E7A0` | `SET_BOAT_REMAINS_ANCHORED_WHILE_PLAYER_IS_DRIVER` | `h,b,b->` | `0x144AA37E0` | `corroborated` |
| `0x5FEE15E29D592CE8` | `0x04A8E810` | `SET_BOAT_SINKS_WHEN_WRECKED` | `h,b->` | `0x144AA3760` | `corroborated` |
| `0x12BF570B582320B2` | `0x04A8E8C0` | `SET_CAN_ADJUST_GROUND_CLEARANCE` | `h,b->` | `0x144AA36F0` | `corroborated` |
| `0x83EC5DAEB55542D8` | `0x04A8E980` | `SET_CAN_RESPRAY_VEHICLE` | `h,b->` | `0x144AA35F0` | `rage.tools exe-behaviour+list-medium` |
| `0xBAFAA7F73ED6833B` | `0x04A8EF50` | `SET_DISABLE_PRETEND_OCCUPANTS` | `h,b->` | `0x144AA2B70` | `rage.tools model-verified-medium` |
| `0x2646BDFDE8E92878` | `0x04A8EFF0` | `SET_DISABLE_SUPERDUMMY` | `h,b->` | `0x144AA2B10` | `corroborated` |
| `0xD4F946A12EB911A0` | `0x04A80870` | `SET_DISABLE_VEHICLE_ENGINE_FIRES` | `h,b->` | `0x144AB6E90` | `corroborated` |
| `0x36FC48F69C23E0DD` | `0x04A8F050` | `SET_DONT_ALLOW_PLAYER_TO_ENTER_VEHICLE_IF_LOCKED_FOR_PLAYER` | `h,b->` | `0x144AA2AC0` | `corroborated` |
| `0xBDD07FB3F7E04629` | `0x04A8F100` | `SET_DOOR_ALLOWED_TO_BE_BROKEN_OFF` | `h,i32,b->` | `0x144AA2920` | `corroborated` |
| `0x20D901CF8C0E1B09` | `0x04A8F420` | `SET_ENABLE_VEHICLE_SLIPSTREAMING` | `b->` | `0x144AA2630` | `corroborated` |
| `0xAD1D7BF5EC838174` | `0x044C30D0` | `SET_FLEEING_VEHICLES_USE_SWITCHED_OFF_NODES` | `b->` | `0x145F183B0` | `rage.tools context+layout` |
| `0xEDCA3A43F7A24C2B` | `0x04A8F790` | `SET_FORCE_HD_VEHICLE` | `h,b->` | `0x144AA20A0` | `rage.tools model-verified-medium` |
| `0xE1E235938071D4EC` | `0x04A8F7F0` | `SET_FORCE_VEHICLE_ENGINE_DAMAGE_BY_BULLET` | `h,b->` | `0x144AA2050` | `corroborated` |
| `0xA44FA5AF6C1D21B8` | `0x04A8F990` | `SET_FORKLIFT_FORK_HEIGHT` | `h,f32->` | `0x144AA1E20` | `rage.tools r2-official` |
| `0xEF04CB3267A60B06` | `0x04A8FC00` | `SET_HELI_BLADES_FULL_SPEED` | `h->` | `0x145A529F0` | `rage.tools model-verified` |
| `0xA8495F4E84092CC4` | `0x04A8FC60` | `SET_HELI_BLADES_SPEED` | `h,f32->` | `0x144AA1CE0` | `rage.tools model-verified` |
| `0xC29302BCC12E9057` | `0x04A8FCC0` | `SET_HELI_RESIST_TO_EXPLOSION` | `h,b->` | `0x144AA1B90` | `rage.tools model-verified-medium` |
| `0xADCBB200795B4854` | `0x04A90660` | `SET_MISSION_TRAIN_COORDS` | `h,v3,f32->` | `0x144AA10A0` | `inferred-high` |
| `0x7BD652D27F35005D` | `0x04A90ED0` | `SET_PLANE_TURBULENCE_MULTIPLIER` | `h,f32,b->` | `0x144AA0550` | `rage.tools exe-ghidra-medium-official` |
| `0xB1C924780BB2BB92` | `0x04A90F30` | `SET_RANDOM_BOATS` | `b->` | `0x144AA0540` | `corroborated` |
| `0x817D5675EEA93911` | `0x04A90F80` | `SET_RANDOM_TRAINS` | `b->` | `0x144AA0530` | `corroborated` |
| `0x79C3A6DD968D5E7B` | `0x04A91550` | `SET_TAXI_LIGHTS` | `h,b->` | `0x144A9FC50` | `rage.tools iter1-official` |
| `0x2CA2B25AA4F2F072` | `0x04A915B0` | `SET_TRAILER_LEGS_RAISED` | `h->` | `0x144A9FC10` | `rage.tools exe-ghidra-medium-official` |
| `0x169486C3FEFDE14D` | `0x04A91610` | `SET_TRAIN_CRUISE_SPEED` | `h,f32->` | `0x144A9FB80` | `corroborated` |
| `0x0833504420459440` | `0x04A916D0` | `SET_TRAIN_SPEED` | `h,f32->` | `0x144A9FAB0` | `corroborated` |
| `0xA6EC0A6FABFA920B` | `0x04A91910` | `SET_VEHICLE_ACTIVE_FOR_PED_NAVIGATION` | `h,b->` | `0x144A9F800` | `rage.tools model-verified-medium` |
| `0x0598EEF1F76C2504` | `0x04A919C0` | `SET_VEHICLE_AI_CAN_USE_EXCLUSIVE_SEATS` | `h,b->` | `0x144A9F780` | `corroborated` |
| `0x957CF746EDBF17A6` | `0x04A91C60` | `SET_VEHICLE_ALLOW_HOMING_MISSLE_LOCKON` | `h,b->` | `0x144A9F510` | `corroborated` |
| `0xE326BD21AFECAB6A` | `0x04A91F60` | `SET_VEHICLE_AUTOMATICALLY_ATTACHES` | `h,b,b->` | `0x144A9EE70` | `corroborated` |
| `0x4BB523E9FADAB45F` | `0x04A921B0` | `SET_VEHICLE_CAN_BE_TARGETTED` | `h,b->` | `0x144A9EC00` | `corroborated` |
| `0x1BB2A2C634077DA9` | `0x04A92210` | `SET_VEHICLE_CAN_BE_USED_BY_FLEEING_PEDS` | `h,b->` | `0x144A9EBA0` | `inferred-high` |
| `0x4B9B99EE3A1262A6` | `0x04A922D0` | `SET_VEHICLE_CAN_BREAK` | `h,b->` | `0x144A9EAF0` | `corroborated` |
| `0xAD41E5E73182066B` | `0x04A92630` | `SET_VEHICLE_CHEAT_POWER_INCREASE` | `h,f32->` | `0x144A9E620` | `rage.tools iter1-official` |
| `0x10BB3CFC3250A9D5` | `0x04A927B0` | `SET_VEHICLE_DAMAGE_SCALES` | `h,b,b,b,b->` | `0x144A9E430` | `rage.tools context+layout` |
| `0x4BBD850EEB898E4A` | `0x04A92B00` | `SET_VEHICLE_DISABLE_HEIGHT_MAP_AVOIDANCE` | `h,b->` | `0x144A9E1B0` | `rage.tools model-verified` |
| `0x3D4DCE627CB666A2` | `0x04A92B60` | `SET_VEHICLE_DISABLE_TOWING` | `h,b->` | `0x144A9E130` | `rage.tools context+layout` |
| `0x5E39287F699930DF` | `0x04A92BC0` | `SET_VEHICLE_DOOR_BROKEN` | `h,i32,b->` | `0x144A9E090` | `corroborated` |
| `0x457EB1302A80EF14` | `0x04A92C20` | `SET_VEHICLE_DOOR_CONTROL` | `h,i32,i32,f32->` | `0x144A9DF90` | `corroborated` |
| `0x14CED5C3F9075DFD` | `0x04A92D40` | `SET_VEHICLE_DOOR_LATCHED` | `h,i32,b,b,b->` | `0x144A9DD60` | `corroborated` |
| `0x58E3D977B71B3EC8` | `0x04A930A0` | `SET_VEHICLE_ENGINE_CAN_DEGRADE` | `h,b->` | `0x144A9D950` | `corroborated` |
| `0xC46B9C49394640ED` | `0x04A931D0` | `SET_VEHICLE_EXCLUSIVE_DRIVER` | `h,h,i32->` | `0x144A9D860` | `corroborated` |
| `0x989E1E5C5BFD6C63` | `0x04A93240` | `SET_VEHICLE_EXPLODES_ON_HIGH_EXPLOSION_DAMAGE` | `h,b->` | `0x144A9D810` | `corroborated` |
| `0xDC8C912209CD9763` | `0x04A932A0` | `SET_VEHICLE_EXTENDED_REMOVAL_RANGE` | `h,i32->` | `0x144A9D7C0` | `rage.tools model-verified` |
| `0x080B82B65DBB2DCF` | `0x04A93420` | `SET_VEHICLE_FRICTION_OVERRIDE` | `h,f32->` | `0x144A9D6C0` | `inferred-high` |
| `0x9408EC238C9C66B2` | `0x04A93480` | `SET_VEHICLE_FULLBEAM` | `h,b->` | `0x144A9D610` | `rage.tools model-verified` |
| `0x12C6863A44A5C057` | `0x04A935A0` | `SET_VEHICLE_HAS_BEEN_OWNED_BY_PLAYER` | `h,b->` | `0x14213B6F0` | `corroborated` |
| `0x5BA55E03DADDAC37` | `0x04A936C0` | `SET_VEHICLE_HAS_STRONG_AXLES` | `h,b->` | `0x145E8B660` | `corroborated` |
| `0xFD75FA0D36FC7AA1` | `0x04A93720` | `SET_VEHICLE_HAS_UNBREAKABLE_LIGHTS` | `h,b->` | `0x144A9D490` | `corroborated` |
| `0x251E01C350C5B397` | `0x04A93840` | `SET_VEHICLE_INACTIVE_DURING_PLAYBACK` | `h,b->` | `0x144A9D3E0` | `rage.tools model-verified-medium` |
| `0x02AFE25D3E7BD0BF` | `0x04A93970` | `SET_VEHICLE_INFLUENCES_WANTED_LEVEL` | `h,b->` | `0x14213B5B0` | `corroborated` |
| `0x93A7DA1AAB7FF2C7` | `0x04A93A30` | `SET_VEHICLE_IS_CONSIDERED_BY_PLAYER` | `h,b->` | `0x144A9D230` | `corroborated` |
| `0x8B9E8081D61EC556` | `0x04A93A90` | `SET_VEHICLE_IS_RACING` | `h,b->` | `0x144A9D1A0` | `inferred-high` |
| `0x200DA36593CD037E` | `0x04A93AF0` | `SET_VEHICLE_IS_STOLEN` | `h,b->` | `0x144A9CFF0` | `corroborated` |
| `0x61DEA2C9752A9062` | `0x03C1ABA0` | `SET_VEHICLE_IS_WANTED` | `h,b->` | `0x143C1C010` | `rage.tools model-verified-medium` |
| `0x79114035708A6BE3` | `0x04A93C70` | `SET_VEHICLE_LIMIT_SPEED_WHEN_PLAYER_INACTIVE` | `h,b->` | `0x144A9CE80` | `corroborated` |
| `0x615133F0A0A1D4E4` | `0x04A93CD0` | `SET_VEHICLE_LOD_MULTIPLIER` | `h,f32->` | `0x144A9CE30` | `corroborated` |
| `0xD264EE6C33562751` | `0x04A93D30` | `SET_VEHICLE_MAX_SPEED` | `h,f32->` | `0x144A9CDC0` | `rage.tools model-verified` |
| `0xA654094DF6368F51` | `0x04A93FC0` | `SET_VEHICLE_NOT_STEALABLE_AMBIENTLY` | `h,b->` | `0x144A9CB40` | `corroborated` |
| `0x6F3C6EA75E7D4D13` | `0x04A94090` | `SET_VEHICLE_OUT_OF_CONTROL` | `h,b,b,h->` | `0x144A9CA90` | `rage.tools exe-ghidra-official` |
| `0x70E8DE0B9AD8EDB8` | `0x04A94290` | `SET_VEHICLE_PROVIDES_COVER` | `h,b,b->` | `0x145E8B3B0` | `corroborated` |
| `0x99A4C19248641873` | `0x04A945B0` | `SET_VEHICLE_SHOOT_AT_TARGET` | `h,h,h,b,b->` | `0x144A9C5A0` | `corroborated` |
| `0x1F7F88DEDC5C5479` | `0x04A948A0` | `SET_VEHICLE_STAYS_FROZEN_WHEN_CLEANED_UP` | `h,b->` | `0x144A9C2B0` | `corroborated` |
| `0x1611B03C7B2551EE` | `0x04A94900` | `SET_VEHICLE_STEER_BIAS` | `h,f32->` | `0x144A9C210` | `corroborated` |
| `0xB7AF8A9837B1EC7B` | `0x04A94960` | `SET_VEHICLE_STOP_INSTANTLY_WHEN_PLAYER_INACTIVE` | `h,b->` | `0x144A9C1B0` | `corroborated` |
| `0x175210AED6D16017` | `0x04A94A90` | `SET_VEHICLE_TOW_TRUCK_ARM_POSITION` | `h,f32->` | `0x144A9C0E0` | `rage.tools exe-behaviour+list` |
| `0x9D56A17DE82BD0C7` | `0x04A94BB0` | `SET_VEHICLE_TURRET_SPEED_THIS_FRAME` | `h,f32->` | `0x144A9BF60` | `rage.tools model-verified` |
| `0xFD8A04887C6EC83B` | `0x04A94F50` | `SET_VEHICLE_WHEELS_CAN_BREAK` | `h,b->` | `0x144A9B680` | `corroborated` |
| `0x8654434E3B9D386C` | `0x04A94EF0` | `SET_VEHICLE_WHEELS_CAN_BREAK_OFF_WHEN_BLOW_UP` | `h,b->` | `0x144A9B710` | `corroborated` |
| `0x45EDAF98C943DDED` | `0x04A94FB0` | `SET_VEHICLE_WILL_FORCE_OTHER_VEHICLES_TO_STOP` | `h,b->` | `0x144A9B5E0` | `rage.tools model-verified-medium` |
| `0xF912E34CC5C474BD` | `0x04A95010` | `SET_VEHICLE_WILL_TELL_OTHERS_TO_HURRY` | `h,b->` | `0x144A9B580` | `rage.tools model-verified-medium` |
| `0x6E20D1C36CF323AE` | `0x04A95660` | `SMASH_VEHICLE_WINDOW` | `h,i32->` | `0x144A9ABB0` | `rage.tools model-verified` |
| `0x0225E7D183F9CCF4` | `0x04A958C0` | `STOP_BRINGING_VEHICLE_TO_HALT` | `h->` | `0x144A9A8B0` | `corroborated` |
| `0x9CA33D4D301EDD13` | `0x04A964D0` | `TRIGGER_TRAIN_WHISTLE` | `h,i32,b,b->` | `0x144A99580` | `rage.tools exe-behaviour+list` |
| `0xADABD80B915ED8C2` | `0x04A7E1C0` | `_ACTIVATE_VEHICLE_FLAG_OVERRIDE` | `h,i32,b->` | `0x144ABE190` | `rage.tools exe-behaviour-medium` |
| `0x097595D7B800F25D` | `0x04A7E2B0` | `_ADD_ENTITY_CLEARANCE_RADIUS` | `h,f32->` | `0x144ABE0C0` | `rage.tools iter2-medium` |
| `0xE620810A20AB3B7E` | `0x04A7E430` | `_ADD_PART_DAMAGE_CALLBACK_TO_VEHICLE` | `h->` | `0x144ABDFB0` | `rage.tools exe-ghidra-consensus-3` |
| `0xB06B500DCD937238` | `0x04A7E690` | `_ADD_VEHICLE_TO_STORED_STATES` | `h,b->u32` | `0x144ABDC30` | `rage.tools exe-ghidra-adjudicated` |
| `0x7C4A420DE0927E91` | `0x04A7E700` | `_ADD_VEHICLE_TO_STORED_VEHICLES` | `h->u32` | `0x144ABDBB0` | `rage.tools exe-ghidra-consensus-3` |
| `0x07E9C92EEC14D8A4` | `0x04A7E830` | `_ALLOW_AUTOPILOT_FOR_VEHICLE` | `h,b->` | `0x144ABDA50` | `rage.tools iter1-medium` |
| `0x11ECF43F24F334C0` | `0x04A7E8F0` | `_ALLOW_TOW_TRUCK_ENTITY_DETACH` | `h,b->` | `0x144ABD930` | `rage.tools exe-ghidra-consensus-3` |
| `0xF775565A7369F548` | `0x04A7E9B0` | `_ARE_ALL_AILERONS_BROKEN` | `h->b` | `0x144ABD890` | `rage.tools r1-high` |
| `0x1D91856CFCC36D71` | `0x04A7EA10` | `_ARE_ALL_ELEVATORS_BROKEN` | `h->b` | `0x144ABD840` | `rage.tools r1-high` |
| `0x79CE36F6A8616FA2` | `0x04A7EA70` | `_ARE_ALL_VEHICLE_PARTS_INTACT_IN_GROUP` | `h,u32->b` | `0x144ABD7D0` | `rage.tools exe-ghidra-consensus-3` |
| `0x21198AC5880B28AC` | `0x04A7EB30` | `_ARE_ALL_VEHICLE_WINDOWS_UNBROKEN` | `h->b` | `0x144ABD740` | `rage.tools exe-ghidra-consensus` |
| `0xDF5BB823580520A2` | `0x04A7EED0` | `_ATTACH_ENTITY_TO_TOW_TRUCK` | `h,h,b,i32,i32->` | `0x144ABD150` | `rage.tools exe-behaviour-medium` |
| `0x07F708582FFBA237` | `0x04A7F120` | `_BAKE_VEHICLE_SETUP_FROM_DATA` | `i32,u32,u64->u32` | `0x144ABCD10` | `rage.tools iter2-medium` |
| `0xECAB6CD21D966CC2` | `0x04A7F180` | `_BAKE_VEHICLE_SETUP_FROM_STORED_STATE` | `i32->u32` | `0x144ABCCC0` | `rage.tools iter2-medium` |
| `0x0BE9ACFC940DE496` | `0x04A7F4D0` | `_CAN_ATTACH_HOOK_TO_VEHICLE` | `h->b` | `0x144ABC0C0` | `rage.tools exe-ghidra-consensus-3` |
| `0xF6534AAD44D4B5D5` | `0x04A7F5A0` | `_CAN_CARGOBOB_USE_HOOK` | `h->b` | `0x145E8C340` | `rage.tools exe-ghidra-consensus-3` |
| `0xBFF4BED033D87F63` | `0x04A7F860` | `_CLEAR_AI_VEHICLE_FLAG` | `h,i32->` | `0x144ABBBB0` | `rage.tools exe-ghidra-consensus` |
| `0xC94FBBCAD4B9A1F2` | `0x04A7F8C0` | `_CLEAR_ALLOW_VEHICLE_FLAG` | `h,i32->` | `0x144ABBB20` | `rage.tools exe-ghidra-consensus` |
| `0xDDC1721536129101` | `0x03CCE090` | `_CLEAR_AMBIENT_VEHICLE_POPULATION` | `->` | `0x143CEA980` | `rage.tools iter1-medium` |
| `0x573F8825B35ADF1C` | `0x04A7F960` | `_CLEAR_CARGO_FROM_VEHICLE` | `h,b->` | `0x144ABBA30` | `rage.tools exe-ghidra-consensus-3` |
| `0xBF4D48DAFE1A0EC1` | `0x04A7F9C0` | `_CLEAR_CUSTOM_VEHICLE_ACCESS_FLAGS` | `h->` | `0x144ABB9E0` | `rage.tools r1-medium` |
| `0x07D64BA4BED55C55` | `0x04A7FA20` | `_CLEAR_DRIVING_WAYPOINT_LATERAL_OFFSET` | `h->` | `0x144ABB9B0` | `rage.tools iter2-high` |
| `0x7DA10FE89C13A666` | `0x04A7FB30` | `_CLEAR_NAMED_VEHICLE_CONTROL_INPUT` | `h,u32,i32,i32->` | `0x144ABB890` | `rage.tools exe-ghidra-consensus-3` |
| `0xCF82A1E0E40A9013` | `0x02B78AE0` | `_CLEAR_VEHICLE_DAMAGE_HISTORY` | `h->` | `0x142B7BB80` | `rage.tools exe-ghidra-consensus` |
| `0x114F718A70422197` | `0x04BF2AA0` | `_CLEAR_VEHICLE_SEAT_RESERVATIONS` | `h->` | `0x144C0E1E0` | `rage.tools exe-ghidra-consensus-3` |
| `0x4DE55F6043573D55` | `0x04A7FDA0` | `_CLEAR_VEHICLE_SMOULDERING` | `h,b->` | `0x144ABB6A0` | `rage.tools estimate low` |
| `0x3CED96829F482E23` | `0x04A80060` | `_COUNT_TRAIN_CARRIAGES` | `h->i32` | `0x144AB9E60` | `rage.tools exe-behaviour-medium` |
| `0x6619251BCEC81237` | `0x04A80440` | `_DEACTIVATE_VEHICLE_FLAG_OVERRIDE` | `h,i32->` | `0x144AB71E0` | `rage.tools exe-behaviour-medium` |
| `0xC4E16243430F7907` | `0x03CD0070` | `_DEFER_SET_VEHICLE_ON_GROUND_PROPERLY` | `h,b,i32,b->` | `0x143CE3C50` | `rage.tools iter1-high` |
| `0xC6FD67CD328ED51C` | `0x04A806F0` | `_DETACH_VEHICLE_FROM_ANY_CARRIER` | `h->` | `0x144AB6FB0` | `rage.tools exe-ghidra-consensus` |
| `0xDCDA5E7A5BF07361` | `0x044BDAC0` | `_DISABLE_VEHICLE_BEHAVIOUR_FLAG` | `h,i32->` | `0x1444F70A0` | `rage.tools iter1-medium` |
| `0xA27BA470752F9564` | `0x04A80990` | `_DISABLE_VEHICLE_PILOT_ASSIST` | `h,b->` | `0x144AB6D40` | `rage.tools estimate low` |
| `0x3DC6DBB87789B026` | `0x04A80A50` | `_DISABLE_VEHICLE_STATES_IN_RANGE` | `h,f32->` | `0x144AB6C70` | `rage.tools estimate low` |
| `0xAAE34B2F8AF34C8E` | `0x04BF3660` | `_DOES_VEHICLE_ALLOW_PED` | `h,h,b,b->b` | `0x144C0C2E0` | `rage.tools iter1-medium` |
| `0x3FAFC54A40461B2E` | `0x04A80DB0` | `_DOES_VEHICLE_HAVE_ALL_TAGS` | `h,u64->b` | `0x145A30550` | `rage.tools exe-behaviour` |
| `0xEF99580478F91280` | `0x04A80E90` | `_DOES_VEHICLE_HAVE_DAMAGE_DECALS` | `h->b` | `0x144AB6830` | `rage.tools exe-ghidra-consensus-3` |
| `0x668E1BDBC2DA5019` | `0x04A80EF0` | `_DOES_VEHICLE_HAVE_DOOR` | `h,i32->b` | `0x144AB67D0` | `rage.tools exe-behaviour` |
| `0x68DE53D66EC185BE` | `0x04A81320` | `_EJECT_VEHICLE_WINDOW` | `h,i32->` | `0x144AB6480` | `rage.tools exe-ghidra-consensus` |
| `0x12200912444685B0` | `0x04A81380` | `_ENABLE_VEHICLE_DIRECT_CONTROL` | `h,b->` | `0x144AB63F0` | `rage.tools exe-ghidra-consensus` |
| `0x5EACBDEB0F91A9D4` | `0x04A813E0` | `_ENABLE_VEHICLE_GADGET_FLAG` | `h,i32,b->` | `0x144AB6360` | `rage.tools exe-ghidra-consensus` |
| `0x0BD67FB8D7739376` | `0x04A814A0` | `_EQUIP_VEHICLE_SETUP_FORCED` | `h,i32,i32,u8->b` | `0x144AB6070` | `rage.tools exe-ghidra-consensus-3` |
| `0x0C9944B00BBAAA5B` | `0x04A81510` | `_EQUIP_VEHICLE_SETUP_IF_VALID` | `h,i32,i32,u8->b` | `0x144AB6010` | `rage.tools iter2-medium` |
| `0x696CF6284BD35199` | `0x04A81670` | `_FLAG_VEHICLE_FOR_DELETION` | `u64->` | `0x144AB5E20` | `rage.tools exe-behaviour-medium` |
| `0x6C3A3CC588007F74` | `0x04A81840` | `_FORCE_VEHICLE_DOORS_CLOSED` | `h->` | `0x144AB5BD0` | `rage.tools exe-ghidra-consensus-3` |
| `0xDC987046E61C3B9E` | `0x04A81900` | `_FORCE_VEHICLE_HOLD_POSITION` | `h,b->` | `0x144AB5B10` | `rage.tools estimate low` |
| `0x9057E2A16DD88D98` | `0x04A81960` | `_FORCE_VEHICLE_STAY_ACTIVE` | `h,b->` | `0x144AB5AB0` | `rage.tools estimate low` |
| `0x2CC5F65D18384C09` | `0x04A819C0` | `_FORCE_VEHICLE_THEFT_BY_PED` | `h,h,b->` | `0x144AB5A20` | `rage.tools exe-ghidra-consensus-3` |
| `0xFDD11D31045E5532` | `0x04A81B40` | `_GET_ALL_STORED_VEHICLE_STATES` | `u64,b->` | `0x144AB5700` | `rage.tools iter2-medium` |
| `0x6701043B76F92249` | `0x04A81BE0` | `_GET_ALL_VEHICLE_TAGS` | `h,u64->` | `0x144AB5390` | `rage.tools exe-behaviour-medium` |
| `0xF15B520E5BC58EDA` | `0x04A81EE0` | `_GET_AUTOPILOT_ACTIVE` | `h->b` | `0x144AB43E0` | `rage.tools exe-ghidra-medium` |
| `0x0CB72C05680C2188` | `0x04A82310` | `_GET_BOARDING_ALLOWED_FOR_VEHICLE` | `h->b` | `0x144AB3FF0` | `rage.tools estimate low` |
| `0x60660F2A720A095E` | `0x04A82370` | `_GET_BOXCAR_MODEL_FROM_TRAIN_CONFIG` | `u32,i32->u64` | `0x144AB3FB0` | `rage.tools exe-ghidra-medium` |
| `0x482590AB1FA75036` | `0x04A83020` | `_GET_ENTITY_ATTACHED_TO_VEHICLE_GADGET` | `h->h` | `0x144AB2740` | `rage.tools exe-ghidra-medium` |
| `0x1AAE56AB524CF015` | `0x04A83780` | `_GET_INVENTORY_ITEMS_OF_VEHICLE` | `h,u64->` | `0x144AB1D70` | `rage.tools exe-ghidra-consensus-3` |
| `0x97C581BE878EAE8C` | `0x03CD22E0` | `_GET_IS_VEHICLE_ELIGIBLE_FOR_TRACKED_TYPE` | `h,u32->b` | `0x143CE1F00` | `rage.tools estimate low` |
| `0x27E7B33B0CC9215F` | `0x04A83A20` | `_GET_IS_VEHICLE_GROUNDED` | `h->b` | `0x144AB18C0` | `rage.tools exe-ghidra-consensus-3` |
| `0x37092468DD860B52` | `0x04A83AE0` | `_GET_IS_VEHICLE_PARKED` | `h->b` | `0x144AB1810` | `rage.tools iter2-medium` |
| `0x55884961C95B8932` | `0x04A83A80` | `_GET_IS_VEHICLE_PARKED_AND_UNCLAIMED` | `h->b` | `0x144AB1870` | `rage.tools estimate low` |
| `0x2FB2FA06BE5442A1` | `0x04A83B40` | `_GET_IS_VEHICLE_SCRIPT_CONTROLLED` | `h->b` | `0x144AB17C0` | `rage.tools estimate low` |
| `0x3B68CCEB6494CEB8` | `0x04A83D10` | `_GET_ITEM_VARIANT` | `u32->i32` | `0x14213C900` | `rage.tools estimate low` |
| `0x9816D9FFE7914407` | `0x04A97B10` | `_GET_METRO_TRAIN_PROXIMITY_STATE` | `->u32` | `0x144A98080` | `rage.tools iter2-medium` |
| `0x2E5604C482904422` | `0x04A845C0` | `_GET_MOD_SLOTS_FOR_VEHICLE` | `h,u64->` | `0x144AAFF30` | `rage.tools iter2-medium` |
| `0x0A701377E82B5CF3` | `0x04A849E0` | `_GET_MUD_LEVEL` | `h->f32` | `0x144AAEEA0` | `rage.tools exe-ghidra-consensus` |
| `0x46E82A5954F3ADAE` | `0x04A84AB0` | `_GET_NAVIGATION_MAX_DISTANCE_FOR_VEHICLE` | `h->f32` | `0x144AAED60` | `rage.tools estimate low` |
| `0xCD28527820488E8B` | `0x04A84B20` | `_GET_NAVIGATION_POSITION_AHEAD_OF_VEHICLE` | `h,f32->v3` | `0x145B06CC0` | `rage.tools exe-ghidra-medium` |
| `0x6B577B79D6CBA4DA` | `0x04A84E80` | `_GET_NUMBER_OF_VEHICLES_BETWEEN_LINKED_VEHICLES` | `h,h,i32->i32` | `0x144AAEA40` | `rage.tools iter2-medium` |
| `0x5480F51BCA4DD119` | `0x04A84C90` | `_GET_NUM_AVAILABLE_VEHICLE_GEARS` | `h->i32` | `0x144AAEC10` | `rage.tools exe-ghidra-consensus-3` |
| `0xFE34BDA9FCF6B6B6` | `0x04A85500` | `_GET_PHYSICAL_HOOK_OF_TOW_TRUCK` | `h,i32->h` | `0x144AAE6D0` | `rage.tools exe-ghidra-medium` |
| `0x30781299D6C7DCAA` | `0x04A85680` | `_GET_PREDEFINED_VEHICLE_HASH` | `h,b->i32` | `0x144AAE1A0` | `rage.tools estimate low` |
| `0xD5388D88F2465FEB` | `0x04A85E80` | `_GET_STORED_VEHICLE_STATE_DETAILED` | `i32->b` | `0x144AAC800` | `rage.tools iter2-medium` |
| `0x5E32AF5A98E5F836` | `0x04A85EE0` | `_GET_TRAIN_BY_CARRIAGE` | `h->h` | `0x144AAC790` | `rage.tools exe-ghidra-medium` |
| `0x6FB8352B1760566E` | `0x03826A80` | `_GET_VEHICLE_ACTIONS` | `h,u64->` | `0x143826CF0` | `rage.tools iter2-medium` |
| `0xD4D958DC886674C1` | `0x04A860E0` | `_GET_VEHICLE_AXIS_POSITION` | `h,i32->f32` | `0x144AAC4F0` | `rage.tools estimate low` |
| `0xC2A9EC39C422A806` | `0x02B78CE0` | `_GET_VEHICLE_BODY_DAMAGE_LEVEL` | `h->f32` | `0x142B7B4D0` | `rage.tools exe-ghidra-consensus-3` |
| `0x9CD285459F2C40F9` | `0x04A86340` | `_GET_VEHICLE_DIMENSIONS` | `h,u64,u64->` | `0x144AAC130` | `rage.tools exe-behaviour-medium` |
| `0xC26C7E69CF94CBB1` | `0x02B78D50` | `_GET_VEHICLE_ENGINE_DAMAGE_LEVEL` | `h->f32` | `0x142B7B470` | `rage.tools exe-ghidra-consensus-3` |
| `0xC5FDA9F7CD48D9FF` | `0x04A86720` | `_GET_VEHICLE_FITTED_MAKE_ITEM` | `h->u32` | `0x144AABD10` | `rage.tools iter2-medium` |
| `0x987CB4E695EEC1BF` | `0x04A86E10` | `_GET_VEHICLE_NAME_HASH` | `h->u32` | `0x144AAA8C0` | `rage.tools exe-behaviour-medium` |
| `0x1A7C08EC2F2AD549` | `0x04A86E70` | `_GET_VEHICLE_PED_WOULD_STEAL` | `h,h->b` | `0x14213C4B0` | `rage.tools estimate low` |
| `0xB2A7B40FB307E3DD` | `0x04A874A0` | `_GET_VEHICLE_WHEELS_CAN_BREAK` | `h->b` | `0x144AAA540` | `rage.tools exe-behaviour` |
| `0x3090BE32D0316550` | `0x04A87FA0` | `_HAS_ALL_CARRIAGES_ATTACHED` | `h->b` | `0x144AA95E0` | `rage.tools estimate low` |
| `0x2406FA358778EF86` | `0x04A88000` | `_HAS_ATTACHED_OBJECTS_LATCHED` | `h->b` | `0x144AA95A0` | `rage.tools estimate low` |
| `0xFC9D0AD97D30A03C` | `0x04A88110` | `_HAS_NAMED_VEHICLE_CONTROL_INPUT` | `h,u32->b` | `0x144AA9530` | `rage.tools iter2-medium` |
| `0x45D0C48719C61BB6` | `0x04A88310` | `_HAS_SPACE_FOR_MISSION_TRAIN` | `i32->b` | `0x144AA9400` | `rage.tools exe-ghidra-medium` |
| `0x13D369A3CA56FC2B` | `0x04A884D0` | `_HAS_VEHICLE_SETTLED` | `h->b` | `0x144AA91B0` | `rage.tools exe-ghidra-medium` |
| `0x22DE892D5313DC2E` | `0x04A88700` | `_IS_ANY_AILERON_BROKEN` | `h->b` | `0x144AA8F70` | `rage.tools exe-ghidra-consensus-3` |
| `0x07B4887FF02E094C` | `0x04A88760` | `_IS_ANY_ELEVATOR_BROKEN` | `h->b` | `0x144AA8F20` | `rage.tools exe-ghidra-consensus-3` |
| `0x8753EB13DE77F4FC` | `0x04A88820` | `_IS_ANY_PROPELLER_BROKEN` | `h->b` | `0x144AA8CC0` | `rage.tools exe-ghidra-consensus-3` |
| `0xBA26F0546829725B` | `0x04A88880` | `_IS_ANY_RUDDER_BROKEN` | `h->b` | `0x144AA8C70` | `rage.tools exe-ghidra-consensus-3` |
| `0x4F69C0F97CCD0A35` | `0x04A88A00` | `_IS_BOAT_FREE_TO_ANCHOR` | `h->b` | `0x144AA8AD0` | `rage.tools exe-ghidra-medium` |
| `0x6CD4873A6CEDFAC5` | `0x04A88AD0` | `_IS_BOAT_SINKING` | `h->b` | `0x144AA89D0` | `rage.tools exe-ghidra-consensus` |
| `0x481800777FFB3580` | `0x04502A70` | `_IS_CAR_FLAG_SET` | `h->b` | `0x145E53DA0` | `rage.tools estimate low` |
| `0x1248DF544D54C642` | `0x04A88CA0` | `_IS_ENTITY_ATTACHED_TO_VEHICLE` | `h,h->b` | `0x144AA87D0` | `rage.tools exe-behaviour-medium` |
| `0x3E044C412BDF60C5` | `0x04A88DC0` | `_IS_FILL_VEHICLE_POPULATION_FINISHED` | `->b` | `0x144AA86F0` | `rage.tools exe-ghidra-medium` |
| `0x1A222320871FDED3` | `0x04A89010` | `_IS_LAW_ENFORCEMENT_VEHICLE` | `h->b` | `0x144AA8490` | `rage.tools exe-behaviour-medium` |
| `0x5410392A22E7E34D` | `0x04BF6640` | `_IS_PLATFORM_VEHICLE` | `h->b` | `0x144C064F0` | `rage.tools iter2-medium` |
| `0x29F5E41241BF2B67` | `0x04A97B60` | `_IS_PLAYER_NEAR_BOARDABLE_METRO_TRAIN` | `->b` | `0x144A97E70` | `rage.tools iter2-medium` |
| `0x1595C752D7F33290` | `0x04A89A80` | `_IS_TRAILER_ATTACHED` | `h->b` | `0x144AA7D30` | `rage.tools exe-ghidra-consensus` |
| `0x9A0C5429826FCC3C` | `0x04A89E00` | `_IS_VEHICLE_BEAT_UP` | `h->b` | `0x144AA7B60` | `rage.tools exe-ghidra-medium` |
| `0x3C78FFBE0EB10A9B` | `0x04A89EC0` | `_IS_VEHICLE_CAPSIZED` | `h->b` | `0x144AA7AA0` | `rage.tools exe-ghidra-consensus-3` |
| `0xFD52CBFD168644A9` | `0x04A89F20` | `_IS_VEHICLE_DOOR_BROKEN` | `h,i32->b` | `0x144AA7A30` | `rage.tools iter1-high` |
| `0x065EEE33E7F82B83` | `0x04A8A0A0` | `_IS_VEHICLE_GOING_BACKWARDS` | `h->b` | `0x144AA7820` | `rage.tools exe-behaviour-medium` |
| `0x070E39257F4E0EF0` | `0x04A8A100` | `_IS_VEHICLE_GRAPHICS_READY` | `h->b` | `0x144AA7790` | `rage.tools estimate low` |
| `0x2BDACD959D4223F0` | `0x04A8A160` | `_IS_VEHICLE_HANDBRAKE_ON` | `h->b` | `0x144AA7740` | `rage.tools exe-behaviour` |
| `0xC6283BF84E39FF5B` | `0x04A8A360` | `_IS_VEHICLE_NAMED_ITEM` | `h->b` | `0x144AA7560` | `rage.tools exe-ghidra-consensus` |
| `0x9C80E5122448EE26` | `0x04A8A3C0` | `_IS_VEHICLE_OF_HIGH_CLASS` | `h->b` | `0x144AA7510` | `rage.tools exe-ghidra-medium` |
| `0x2A7DC0588CE58015` | `0x04A8A540` | `_IS_VEHICLE_READY_FOR_USE` | `h->b` | `0x144AA7190` | `rage.tools exe-ghidra-consensus-3` |
| `0xE8C4A6C5DC9806C9` | `0x04A8A600` | `_IS_VEHICLE_ROLLED_OVER` | `h->b` | `0x144AA7040` | `rage.tools exe-ghidra-consensus-3` |
| `0x72A056E47F0055EC` | `0x04A8A840` | `_IS_VEHICLE_SLIDING` | `h->b` | `0x144AA6E30` | `rage.tools iter1-medium` |
| `0x8153E3B13D5ED0D2` | `0x04A8AA90` | `_IS_VEHICLE_TIPPED_OVER` | `h->b` | `0x144AA6C40` | `rage.tools estimate low` |
| `0x12AA8DACC19C47DC` | `0x044C0D80` | `_IS_VEHICLE_TREATED_AS_MISSION` | `h->b` | `0x1444F3A90` | `rage.tools iter2-medium` |
| `0xA647587907CCC565` | `0x04A8C3B0` | `_OVERRIDE_VEHICLE_MAX_SPEED` | `h,f32->` | `0x144AA5AD0` | `rage.tools iter1-high` |
| `0x6508903FCB3FEE66` | `0x04BF7050` | `_OVERRIDE_VEHICLE_SEAT_RESERVATION` | `h,i32->` | `0x144C05B50` | `rage.tools exe-ghidra-consensus-3` |
| `0x73018455AC002583` | `0x04A8C540` | `_PLAY_VEHICLE_HORN_FOR_DURATION` | `h,i32->` | `0x144AA5940` | `rage.tools iter1-high` |
| `0x78E49D9AE5D899D9` | `0x04A8C5A0` | `_PLAY_VEHICLE_HORN_PATTERN` | `h,u32->` | `0x144AA5880` | `rage.tools iter1-high` |
| `0x06F21BD7CCDA4770` | `0x04A8C650` | `_PROCESS_VEHICLE_DUMMY_CONVERSION` | `h,b->` | `0x14213B910` | `rage.tools iter1-medium` |
| `0x3D56226E656A4724` | `0x04A8C770` | `_PROTECT_VEHICLE_PLATFORM_STATE` | `h,b->` | `0x144AA57A0` | `rage.tools iter1-medium` |
| `0xED60C59FF0F96510` | `0x04A8C7D0` | `_PROTECT_VEHICLE_SIMULATION_FLAGS` | `h,i32->` | `0x144AA5710` | `rage.tools estimate low` |
| `0xFDDB022B453E91AD` | `0x04A8C830` | `_RACE_CLEAR_GLOBAL_RUBBER_BANDING` | `->` | `0x144AA5700` | `rage.tools iter1-high` |
| `0xF79B7B595908D70B` | `0x04A8C870` | `_RACE_SET_GLOBAL_RUBBER_BANDING` | `f32,f32->` | `0x144AA56F0` | `rage.tools iter1-high` |
| `0x11DFF31D77ECA3F6` | `0x03CD5BE0` | `_REGISTER_TRACKED_VEHICLE_TYPE` | `u32->` | `0x143CDF4A0` | `rage.tools estimate low` |
| `0x399E0CA5841E1407` | `0x04A8CAF0` | `_REGISTER_VEHICLE_AI_FLAG` | `h,b->` | `0x145E8BA40` | `rage.tools estimate low` |
| `0x18E5C2204FFA7A1F` | `0x04A8CC00` | `_RELEASE_KEPT_VEHICLE_STATE` | `i32->` | `0x144AA5540` | `rage.tools exe-ghidra-adjudicated` |
| `0x5A75DDC1186C4668` | `0x04A8CE90` | `_REMOVE_ENTITY_CLEARANCE_RADIUS` | `h,f32->` | `0x144AA53C0` | `rage.tools exe-ghidra-medium` |
| `0xAFF59058E3078CB7` | `0x04A8D330` | `_REMOVE_VEHICLES_FROM_GENERATORS_IN_VOLUME` | `i32->` | `0x144AA5070` | `rage.tools exe-ghidra-medium` |
| `0xBCFFB9AACDAD9EAE` | `0x04A8D160` | `_REMOVE_VEHICLE_CACHED_STATE` | `i32->` | `0x144AA51A0` | `rage.tools exe-ghidra-adjudicated` |
| `0x0FD5071A3B9FCF98` | `0x04A8D510` | `_REQUEST_BOAT_MOTION_RESET` | `h->` | `0x144AA4E00` | `rage.tools exe-ghidra-consensus-3` |
| `0x72BB4D8B509D51E6` | `0x04A8DE90` | `_SET_ALL_VEHICLE_GENERATORS_ACTIVE_IN_VOLUME` | `i32,b,b->` | `0x144AA4570` | `rage.tools exe-behaviour-medium` |
| `0x0F2D2B4ABDB00346` | `0x04A8DEF0` | `_SET_ALL_VEHICLE_GENERATORS_ACTIVE_WITHIN_VOLUME` | `i32,b,b->` | `0x144AA4530` | `rage.tools exe-ghidra-medium` |
| `0xAA47986C76046EAA` | `0x04A8E0B0` | `_SET_AMBIENT_VEHICLE_AI_FLAG` | `h,i32->` | `0x144AA4190` | `rage.tools exe-ghidra-consensus` |
| `0x9329D1192BF3BB2D` | `0x04A8E110` | `_SET_AMBIENT_VEHICLE_BEHAVIOUR_FLAG` | `h,i32->` | `0x141755CC0` | `rage.tools exe-ghidra-consensus` |
| `0xF226BDE7A9A50C8F` | `0x04A8E320` | `_SET_ANCHOR_DRIFT_DISTANCE` | `h,f32->` | `0x14597D260` | `rage.tools exe-ghidra-consensus-3` |
| `0x54C380911DBA2857` | `0x04A8E3E0` | `_SET_AUTHORIZED_VEHICLE_ACCESS_FLAGS` | `h,i32->` | `0x145E8B980` | `rage.tools estimate low` |
| `0xBA00E44BE991C666` | `0x04A8E440` | `_SET_AUTOPILOT_ACTIVE` | `h,b->` | `0x144AA3BB0` | `rage.tools exe-behaviour-medium` |
| `0xBEDBDBFD91A69E2E` | `0x04A8EE90` | `_SET_DETAILED_STORED_VEHICLE_STATE` | `i32,b->b` | `0x144AA2C60` | `rage.tools iter2-medium` |
| `0x545A532061BB3115` | `0x04A8F240` | `_SET_DRIVING_WAYPOINT_FORWARD_OFFSET` | `h,f32->` | `0x144AA27C0` | `rage.tools exe-ghidra-consensus` |
| `0xE692876F0EBD24C2` | `0x04A8F2A0` | `_SET_DRIVING_WAYPOINT_LATERAL_OFFSET` | `h,f32->` | `0x144AA2760` | `rage.tools exe-behaviour-medium` |
| `0xFA465116B7A4FA10` | `0x04A8F3C0` | `_SET_ENABLE_BOAT_DAMAGE` | `h,b->` | `0x144AA2640` | `rage.tools exe-ghidra-consensus-3` |
| `0xCCCFF4730001EA4B` | `0x04A8C180` | `_SET_ENTITY_ACCESS_TO_VEHICLE` | `h,h,i32->` | `0x144AA5DA0` | `rage.tools iter1-medium` |
| `0x54D905CE96338FCF` | `0x044C3170` | `_SET_FLYING_VEHICLE_FACE_TARGET` | `h,b,f32,v3,h,f32,f32->` | `0x1444EE800` | `rage.tools estimate low` |
| `0xB45E11C68DBF9030` | `0x04A8F9F0` | `_SET_GENERIC_VEHICLE_FLAG` | `h,b->` | `0x144AA1DC0` | `rage.tools estimate low` |
| `0x214452E3787C9FCD` | `0x04A8FBA0` | `_SET_HELI_AVOIDANCE_ENABLED` | `h,b->` | `0x144AA1D00` | `rage.tools exe-ghidra-consensus-3` |
| `0xC4FFB93352332618` | `0x044C3210` | `_SET_HELI_CONTROL_SCALAR` | `h,f32->` | `0x1444EE7A0` | `rage.tools estimate low` |
| `0xE94D8ED728CDA515` | `0x044C3270` | `_SET_HELI_DESIRED_HEADING` | `h,f32->` | `0x1444EE660` | `rage.tools exe-ghidra-medium` |
| `0x1003CB0EF3DBFA1A` | `0x044C32D0` | `_SET_HELI_WAYPOINT_PLAYBACK_OVERRIDE` | `h,f32->` | `0x1444EE5C0` | `rage.tools estimate low` |
| `0x004EEA922F2370BD` | `0x044C3330` | `_SET_HELI_WAYPOINT_SPEED_MULTIPLIER` | `h,f32->` | `0x1444EE4F0` | `rage.tools exe-ghidra-consensus` |
| `0x9C072E35609D58C4` | `0x04A900D0` | `_SET_IS_SCRIPT_CONTROLLED_VEHICLE` | `h,b->` | `0x144AA18A0` | `rage.tools estimate low` |
| `0xC4988093EB9C438F` | `0x04A90130` | `_SET_LANE_INDEX_FOR_WAYPOINT_PLAYBACK` | `h,i32->` | `0x144AA1870` | `rage.tools estimate low` |
| `0xA8021EF79500BB16` | `0x04A90190` | `_SET_LAW_IGNORE_VEHICLE` | `h,b->` | `0x144AA17E0` | `rage.tools estimate low` |
| `0x40522ACF0F6C96B9` | `0x04A90250` | `_SET_LEVEL_CROSSINGS_DISABLED` | `b->` | `0x144AA1740` | `rage.tools iter1-medium` |
| `0x1B34698A7F7E8794` | `0x04A90550` | `_SET_MAX_HELI_WEAPON_BURST` | `h,i32->` | `0x144AA13A0` | `rage.tools estimate low` |
| `0x9B34CD75B2EA1B68` | `0x04A906D0` | `_SET_MUD_LEVEL_FOR_VEHICLE` | `h,f32->` | `0x144AA1020` | `rage.tools exe-ghidra-medium` |
| `0x6670D09317835129` | `0x044C37F0` | `_SET_OVERRIDE_HELI_TARGET_HEIGHT` | `h,f32->` | `0x1444EDCB0` | `rage.tools estimate low` |
| `0x7A846B2858D4E40C` | `0x04A90810` | `_SET_OVERRIDE_TRAIN_STATION_STOP` | `h,b->` | `0x144AA0EA0` | `rage.tools exe-ghidra-consensus-3` |
| `0x92D2F165D48A28BA` | `0x04A91020` | `_SET_RANDOM_VEHICLE_WANDER_ENABLED` | `h,b->` | `0x144AA0470` | `rage.tools estimate low` |
| `0xADDC96400AE6FA7A` | `0x04A91080` | `_SET_RESPAWN_TIME_FOR_VEHICLE_GENERATOR` | `u32,i32->b` | `0x144AA0430` | `rage.tools estimate low` |
| `0x587DBD5A922CB14D` | `0x04A91270` | `_SET_SCRIPTED_VEHICLE_BEHAVIOUR_FLAG` | `h,b->` | `0x144AA0160` | `rage.tools estimate low` |
| `0xD5DF19643D726C73` | `0x04A912D0` | `_SET_SCRIPTED_VEHICLE_DRIVER_FLAG` | `h,b->` | `0x144AA00D0` | `rage.tools estimate low` |
| `0x9FD6C1648663E139` | `0x04A914B0` | `_SET_SUPPRESS_VEHICLE_INTERACTIONS` | `b->` | `0x144A9FCE0` | `rage.tools estimate low` |
| `0x1440C81C22EFF31E` | `0x04A91730` | `_SET_TRAIN_STATION_DOORS_ENABLED` | `h,b->` | `0x144A9FA40` | `rage.tools exe-ghidra-consensus-3` |
| `0x99464807E038E5FF` | `0x04A917F0` | `_SET_TRAIN_WAIT_TIME` | `h,f32->` | `0x144A9F940` | `rage.tools exe-ghidra-consensus` |
| `0x128FB78EEF05D67F` | `0x03826BA0` | `_SET_VEHICLE_ACTION_STATE` | `h,i32,i32,i32->` | `0x143826C00` | `rage.tools estimate low` |
| `0xF93F240A8AF21800` | `0x04A91970` | `_SET_VEHICLE_ACTIVITY_RESTRICTED_UNTIL` | `i32,i32->` | `0x144A9F7D0` | `rage.tools estimate low` |
| `0xCEE10C4718B0D4AD` | `0x04A91AE0` | `_SET_VEHICLE_AIR_CONTROL_ENABLED` | `h,b->` | `0x144A9F680` | `rage.tools estimate low` |
| `0x94B68849B4AE98AD` | `0x04A91D20` | `_SET_VEHICLE_ALLOW_SCRIPTED_INPUT` | `h,b->` | `0x144A9F2A0` | `rage.tools estimate low` |
| `0x330984446DA4D737` | `0x04A91C00` | `_SET_VEHICLE_ALL_LIGHTS_ON` | `h,b->` | `0x145BB29F0` | `rage.tools exe-ghidra-consensus` |
| `0xE385B1084ABE6B63` | `0x04A91DE0` | `_SET_VEHICLE_ARTICULATED_JOINT_ANGLE` | `h,i32,f32->` | `0x144A9F140` | `rage.tools iter2-medium` |
| `0xC8BFEBB65D78B4E6` | `0x04A91D80` | `_SET_VEHICLE_ARTICULATED_JOINT_ANGLE_SPEED` | `h,i32,f32->` | `0x144A9F1F0` | `rage.tools exe-ghidra-consensus-3` |
| `0xE6589CA2122D5D42` | `0x04A91E40` | `_SET_VEHICLE_ARTICULATED_JOINT_CONTROL_ENABLED` | `h,b->` | `0x144A9F0B0` | `rage.tools iter2-medium` |
| `0x44910DF88ADCA835` | `0x04A91EA0` | `_SET_VEHICLE_ARTICULATED_JOINT_LIMITS` | `h,i32,f32,f32->` | `0x144A9EFC0` | `rage.tools exe-behaviour-medium` |
| `0x2EC822AA99C53D68` | `0x04A91F00` | `_SET_VEHICLE_ARTICULATED_JOINT_USE_TARGET` | `h,i32,b->` | `0x144A9EF20` | `rage.tools iter2-medium` |
| `0x59D3075D3CDA5945` | `0x04A92150` | `_SET_VEHICLE_CAN_BE_COMMANDEERED` | `h,b->` | `0x144A9ED00` | `rage.tools estimate low` |
| `0x644FAD83099BCA80` | `0x04A92510` | `_SET_VEHICLE_CAN_PULL_OVER` | `h,b->` | `0x144A9E810` | `rage.tools estimate low` |
| `0x50A8695BA4DD157D` | `0x04A925D0` | `_SET_VEHICLE_CAN_USE_TARGETING` | `h,b->` | `0x144A9E6B0` | `rage.tools exe-ghidra-consensus-3` |
| `0x7B82813A5F4CB43F` | `0x04A92690` | `_SET_VEHICLE_CRIME_RESPONSE_DISABLED` | `h,b->` | `0x144A9E5C0` | `rage.tools estimate low` |
| `0x0EF09C0BCE05C4AD` | `0x04A929E0` | `_SET_VEHICLE_DESTRUCTION_MODE` | `h,b->` | `0x144A9E300` | `rage.tools iter1-medium` |
| `0xD1C9210493224FBF` | `0x04A92A40` | `_SET_VEHICLE_DIGGER_ARM_POSITION` | `h,f32->` | `0x144A9E230` | `rage.tools exe-behaviour-medium` |
| `0xF130C437FD58B580` | `0x04A92C80` | `_SET_VEHICLE_DOOR_HELD_SHUT` | `h,i32,b->` | `0x144A9DEE0` | `rage.tools exe-ghidra-consensus-3` |
| `0x148D253A58F70D6A` | `0x04A92CE0` | `_SET_VEHICLE_DOOR_KEEP_OPEN` | `h,i32,b->` | `0x144A9DE30` | `rage.tools exe-ghidra-consensus` |
| `0xF8AF6C4B3908C2AD` | `0x03CD8B40` | `_SET_VEHICLE_IS_REGISTERED_FOR_EVENTS` | `h,b->` | `0x145DAD160` | `rage.tools estimate low` |
| `0xE0EF4FFB6A7C23C7` | `0x04A93EA0` | `_SET_VEHICLE_NEEDS_KEYS` | `h,b->` | `0x145E8B530` | `rage.tools estimate low` |
| `0x25E1A7CCE49C0CF5` | `0x04A94110` | `_SET_VEHICLE_OVERRIDE_CONTROL_INPUTS` | `h,b->` | `0x145E8B450` | `rage.tools exe-ghidra-consensus-3` |
| `0xD525D75318B2353C` | `0x02B791F0` | `_SET_VEHICLE_PARAMETER_TO_DEFAULT` | `h,u32,u32->b` | `0x142B79F40` | `rage.tools exe-ghidra-consensus` |
| `0xB38E458478468B1A` | `0x04508F50` | `_SET_VEHICLE_PARKED` | `h,b->` | `0x145E539C0` | `rage.tools estimate low` |
| `0x5B8FBCE89C08F648` | `0x04A941D0` | `_SET_VEHICLE_PICKUP_ARM_LOCKED` | `h,b->` | `0x144A9C9D0` | `rage.tools exe-ghidra-consensus` |
| `0x112FE25D2FF11EC7` | `0x04A94230` | `_SET_VEHICLE_PITCH_BIAS` | `h,f32->` | `0x144A9C970` | `rage.tools exe-behaviour-medium` |
| `0xD377B03B40FA2AC5` | `0x04A94300` | `_SET_VEHICLE_RANDOM_DAMAGE_ENABLED` | `b->` | `0x144A9C8F0` | `rage.tools exe-ghidra-consensus-3` |
| `0x045FA25F3C663376` | `0x04A943B0` | `_SET_VEHICLE_REMOVE_ON_CLEANUP` | `h,b->` | `0x145E8B360` | `rage.tools estimate low` |
| `0x67096786675FFCB9` | `0x04A94480` | `_SET_VEHICLE_ROLL_BIAS` | `h,f32->` | `0x144A9C7B0` | `rage.tools exe-behaviour-medium` |
| `0xFA91C563F03ADBB8` | `0x04A94550` | `_SET_VEHICLE_SECONDARY_PREFETCH_COORDS` | `v3,i32->` | `0x1418B4C30` | `rage.tools estimate low` |
| `0x93B1AD06A957D264` | `0x04A946C0` | `_SET_VEHICLE_SLOW_AT_CORNERS` | `h,b->` | `0x144A9C480` | `rage.tools estimate low` |
| `0x1B9107B9A2DDFF65` | `0x04A94780` | `_SET_VEHICLE_SPECIAL_LIGHTS` | `h,b->` | `0x145A26520` | `rage.tools exe-ghidra-consensus` |
| `0x3DF58423E9949391` | `0x04A947E0` | `_SET_VEHICLE_STATIONARY_AI` | `h,b->` | `0x144A9C360` | `rage.tools exe-ghidra-consensus-3` |
| `0x422CD0CBFB0FA862` | `0x04A94840` | `_SET_VEHICLE_STAY_ALIVE_TIMEOUT` | `h->` | `0x144A9C310` | `rage.tools iter2-medium` |
| `0x965BAB901B3D392E` | `0x04A94AF0` | `_SET_VEHICLE_TRACKED_FOR_PLAYER` | `h,b->` | `0x144A9C040` | `rage.tools exe-ghidra-consensus` |
| `0xA7EA74E43F9AD851` | `0x04A94E00` | `_SET_VEHICLE_WEAPON_AIM_AT_COORD` | `h,i32,u32,v3,b,b,b->` | `0x144A9B810` | `rage.tools exe-behaviour-medium` |
| `0x653CCE72EB25BF95` | `0x04A95070` | `_SET_VEHICLE_WILL_USE_SHORTCUTS` | `h,b->` | `0x144A9B520` | `rage.tools estimate low` |
| `0xBD344EA606A608E5` | `0x04A956C0` | `_START_FOLLOW_VEHICLE_OFFSET` | `h,h,f32,f32,f32,f32,f32,f32,f32,f32,f32,b,b,b->` | `0x144A9AA20` | `rage.tools iter2-medium` |
| `0xD37DE96EBD7E76AF` | `0x03808310` | `_START_VEHICLE_CONTROL_INPUT_MODIFIER` | `h,u32->` | `0x143808460` | `rage.tools iter2-medium` |
| `0x0261F9CB4CC307DC` | `0x044BD050` | `_STOP_ALL_VEHICLE_BEHAVIOURS` | `h->` | `0x1444F7B10` | `rage.tools estimate low` |
| `0x528B413D75A2E3E8` | `0x04A95920` | `_STOP_FOLLOW_VEHICLE_OFFSET` | `h->` | `0x144A9A850` | `rage.tools iter2-medium` |
| `0x559F02CA6A239557` | `0x044BD0F0` | `_STOP_HELI_WAYPOINT_PLAYBACK_OVERRIDE` | `h->` | `0x1444F7A60` | `rage.tools estimate low` |
| `0x2D3301DFFC5A2B99` | `0x04A959E0` | `_STOP_VEHICLE_ALARM` | `h,b->` | `0x144A9A7B0` | `rage.tools exe-ghidra-consensus-3` |
| `0xA6B7FAA17851B238` | `0x03808370` | `_STOP_VEHICLE_CONTROL_INPUT_MODIFIER` | `h,u32->` | `0x1438083D0` | `rage.tools iter2-medium` |
| `0xF11E7CCD193A47CC` | `0x04A95A40` | `_STOP_VEHICLE_HORN` | `h->` | `0x144A9A770` | `rage.tools exe-behaviour` |
| `0x22F74E670A7452D6` | `0x04A95AA0` | `_STORE_VEHICLE_STATE` | `h->u32` | `0x144A9A720` | `rage.tools exe-behaviour-medium` |
| `0xD7975CEE62DF45D9` | `0x04A95B00` | `_SUPPORTS_VEHICLE_KEYS` | `h->b` | `0x144A9A6D0` | `rage.tools estimate low` |
| `0xB48B18AC6B115480` | `0x04A96270` | `_TRACK_VEHICLE_POSITION` | `h,b->` | `0x144A99870` | `rage.tools exe-ghidra-consensus` |
| `0x88B978908781BCB8` | `0x04A962D0` | `_TRAIN_LEAVE_STATION` | `h->` | `0x144A997F0` | `rage.tools exe-behaviour-medium` |
| `0xDC8C88C37BC1E494` | `0x04A96470` | `_TRIGGER_SCRIPTED_VEHICLE_SWERVE` | `h,b->` | `0x144A99610` | `rage.tools exe-ghidra-consensus` |
| `0xA47B83E466CA7A14` | `0x03CD9A00` | `_UNDO_ALL_TRACKED_VEHICLE_TYPES` | `->` | `0x143CDB770` | `rage.tools estimate low` |
| `0x9B1C7A04C6E4296C` | `0x03CD9AF0` | `_UNLINK_TRACKED_VEHICLE_TYPE` | `u32->` | `0x143CDB6D0` | `rage.tools estimate low` |
| `0x2D38D84FA78DE555` | `0x04A96C00` | `_UPDATE_KEPT_VEHICLE_STATE` | `h,i32,b->b` | `0x144A98D00` | `rage.tools iter2-medium` |
| `0xD972C27B2C02FCC7` | `0x04A96DC0` | `_VEHICLE_IS_TOW_TRUCK` | `h->b` | `0x144A98BB0` | `rage.tools exe-behaviour-medium` |

### `OBJECT` (157 Newly Verified -> 196/196 = 100.0%)

| Hash | RVA | Name | Verified Sig | `impl_va` | Prior Confidence |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `0x8F449242470AF9DF` | `0x04C17810` | `BLOCK_PICKUP_FROM_PLAYER_COLLECTION` | `h,b->` | `0x144C19250` | `rage.tools hash-proven` |
| `0x0825515C26104924` | `0x04C12F80` | `DOES_PICKUP_OBJECT_EXIST` | `h->b` | `0x144C20320` | `corroborated` |
| `0x03F702CB2068322B` | `0x03CD02B0` | `DOOR_SYSTEM_GET_IS_PHYSICS_LOADED` | `u64->b` | `0x143CE3B40` | `corroborated` |
| `0xB83742EA063E97EC` | `0x04C15F60` | `FIX_OBJECT_FRAGMENT` | `h->` | `0x144C1D070` | `corroborated` |
| `0x6472FA69490402F8` | `0x04C13860` | `GET_OBJECT_FRAGMENT_DAMAGE_HEALTH` | `h,b,b->f32` | `0x144C1F730` | `corroborated` |
| `0x04745BDC452B1AF1` | `0x04C13950` | `GET_OBJECT_TINT_INDEX` | `h->i32` | `0x144C1F660` | `rage.tools model-verified` |
| `0x1FCA5ECCE9C1DAD2` | `0x04C139B0` | `GET_OFFSET_FROM_COORD_AND_HEADING_IN_WORLD_COORDS` | `v3,f32,v3->v3` | `0x144C1F5C0` | `corroborated` |
| `0xB633BC1D754048F3` | `0x04C13EE0` | `HAS_OBJECT_BEEN_BROKEN` | `h,b->b` | `0x144C1EB80` | `corroborated` |
| `0x72B6A7519D066200` | `0x04C17870` | `HIDE_PORTABLE_PICKUP_WHEN_DETACHED` | `h,b->` | `0x144C191D0` | `rage.tools model-verified-medium` |
| `0xFC9F28BE7220A67E` | `0x04C14230` | `IS_PICKUP_WEAPON_OBJECT_VALID` | `h->b` | `0x144C1E9C0` | `rage.tools model-verified-medium` |
| `0x77C1B37ED58F4517` | `0x04C14290` | `IS_POINT_IN_ANGLED_AREA` | `h,v3,v3,f32,b,b->b` | `0x144C1E5E0` | `corroborated` |
| `0x0E606D855241B7F6` | `0x04C16020` | `ONLY_CLEAN_UP_OBJECT_WHEN_OUT_OF_RANGE` | `h->` | `0x144C1D030` | `corroborated` |
| `0x91D6BFDC6D5104A0` | `0x04C160F0` | `PREVENT_COLLECTION_OF_PORTABLE_PICKUP` | `h,b,b->` | `0x144C1CFD0` | `corroborated` |
| `0xE5A04550431A6AC8` | `0x04C16DA0` | `SET_CUTSCENES_WEAPON_FLASHLIGHT_ON_THIS_FRAME` | `h,b->` | `0x144C1A430` | `rage.tools hash-proven` |
| `0x022B466821EE9130` | `0x04C16BA0` | `SET_ENTITY_FLAG_SUPPRESS_SHADOW` | `h,b->` | `0x144C1A5B0` | `rage.tools exe-behaviour+list` |
| `0x791B61620AC7F7E6` | `0x04C16CC0` | `SET_FORCE_OBJECT_THIS_FRAME` | `v3,f32->` | `0x144C1A510` | `corroborated` |
| `0x34C22E2DB27629F8` | `0x04C16F40` | `SET_OBJECT_ALLOW_LOW_LOD_BUOYANCY` | `h,b->` | `0x144C1A1F0` | `corroborated` |
| `0x309B4C55880CC0D3` | `0x04C17250` | `SET_OBJECT_FORCE_VEHICLES_TO_AVOID` | `h,b->` | `0x144C19CD0` | `corroborated` |
| `0xAAEF5A2D1490E564` | `0x04C17A70` | `SET_OBJECT_TAKES_DAMAGE_FROM_COLLIDING_WITH_BUILDINGS` | `h,b->` | `0x144C19000` | `corroborated` |
| `0xF0A5027E758C6E96` | `0x04C17690` | `SET_OBJECT_TARGETTABLE` | `h,b->` | `0x144C19420` | `corroborated` |
| `0xACDB2FCC68E25FFA` | `0x04C176F0` | `SET_OBJECT_TINT_INDEX` | `h,i32->` | `0x144C193A0` | `corroborated` |
| `0x9EA506425251CEF5` | `0x04C178D0` | `SET_PICKUP_HIDDEN_WHEN_UNCOLLECTABLE` | `h,b->` | `0x144C19180` | `rage.tools exe-ghidra-medium-official` |
| `0x0DE5F3C56D17809F` | `0x04C17930` | `SET_PICKUP_NOT_LOOTABLE` | `h,b->` | `0x144C19110` | `corroborated` |
| `0xE37599FCCF24AC1C` | `0x04A7E3F0` | `_ADD_OBJECT_CLEANUP_HANDLE` | `->` | `NOOP` | `rage.tools iter2-stub` |
| `0x6A3EE91456A88ADE` | `0x04C124B0` | `_APPLY_PICKUP_DATA_TO_OBJECT` | `h,struct(112B)->` | `0x144C22D70` | `rage.tools exe-ghidra-adjudicated` |
| `0xB7D41A12927A624F` | `0x03CCD880` | `_ASSOCIATE_DOOR_FLAGS_REQUEST_WITH_SCRIPT` | `u64,b,b->` | `0x143CEAFA0` | `rage.tools exe-behaviour-medium` |
| `0x1DAF9AF03C1C9880` | `0x04A7F410` | `_CALCULATE_OBJECT_PATH` | `h,u64->` | `0x144ABC1C0` | `rage.tools estimate low` |
| `0xADC134C21B0AB75D` | `0x03CCE120` | `_CLEAR_DOOR_FLAGS_REQUEST` | `u64,b->` | `0x143CEA910` | `rage.tools exe-behaviour-medium` |
| `0x93AB182059BE0264` | `0x03CCE210` | `_CLEAR_EXTRA_OBJECT_FLAG` | `h,i32->b` | `0x143CEA890` | `rage.tools exe-ghidra-consensus` |
| `0xB80152FBA17FCA26` | `0x04BC86C0` | `_CLEAR_PENDING_OBJECT_STATE` | `h->` | `0x144BEE270` | `rage.tools estimate low` |
| `0x14F139BAADCF40CB` | `0x03CCE4E0` | `_CLEAR_PLAYER_FORCED_OPEN_DOOR` | `u64->` | `0x143CEA760` | `rage.tools exe-ghidra-medium` |
| `0xFCE6DF4CC56FA9C8` | `0x04C12850` | `_COMPUTE_OBJECT_PATH_POINT` | `h,f32->struct(80B)` | `0x144C224F0` | `rage.tools exe-ghidra-consensus-3` |
| `0x38DF8677F06E106C` | `0x03E838F0` | `_CREATE_KIT_OBJECT_ASYNC` | `i32,v3,v3,b,u64,i32->u64` | `0x143EB6980` | `rage.tools exe-ghidra-consensus` |
| `0x406466F555530CC3` | `0x04C12D80` | `_DAMAGE_OBJECT_FRAGMENT_BY_INDEX` | `h,i32->` | `0x144C20410` | `rage.tools iter1-high` |
| `0xE46A622DC81984BA` | `0x044FE460` | `_DOES_ENTITY_HAVE_OBJECT_JOINTS` | `h->b` | `0x14451A380` | `rage.tools exe-ghidra-consensus-3` |
| `0x59E344EF18B41429` | `0x044FE4C0` | `_DOES_ENTITY_SUPPORT_OBJECT_JOINTS` | `h->b` | `0x14451A340` | `rage.tools exe-behaviour-medium` |
| `0xE72C15645374D90C` | `0x04A80CF0` | `_DOES_OBJECT_EXIST` | `h->b` | `0x144AB6920` | `rage.tools exe-behaviour-medium` |
| `0x7ACB8F8EAA69A1D7` | `0x04C130D0` | `_FORCE_PICKUP_ROTATE_FACE_UP` | `->` | `NOOP` | `rage.tools iter1-stub` |
| `0x5ABD65B978E27958` | `0x03CD0A50` | `_GET_ARE_DOOR_UNLOCK_OVERRIDE_SET` | `u64->b` | `0x143CE3210` | `rage.tools estimate low` |
| `0x2E1C42EE7BB4BCA2` | `0x044FEF60` | `_GET_CURRENT_OBJECT_JOINT_OPEN_RATIO` | `h,i32->f32` | `0x144518AA0` | `rage.tools exe-ghidra-medium` |
| `0x874FA571DF2E3C4B` | `0x03CD1520` | `_GET_DEFAULT_DOOR_AUTOMATIC_DISTANCE` | `i32->f32` | `0x143CE2CE0` | `rage.tools iter2-medium` |
| `0x19C74A0B460288D6` | `0x03CD1C70` | `_GET_DOORS_IN_GROUP` | `u32->u64` | `0x143CE28B0` | `rage.tools exe-ghidra-consensus` |
| `0x4F3FC8D791D557F4` | `0x03CD1970` | `_GET_DOOR_ENTITY_FLAG` | `u64,i32->b` | `0x143CE2AF0` | `rage.tools exe-behaviour-medium` |
| `0xC4502554656C40E2` | `0x03CD19D0` | `_GET_DOOR_ENTITY_GROUP` | `u64->u32` | `0x143CE2AB0` | `rage.tools exe-ghidra-consensus-3` |
| `0x1A2EA62463046E17` | `0x03CD1A40` | `_GET_DOOR_ENTITY_HEALTH` | `u64->f32` | `0x143CE2A70` | `rage.tools estimate low` |
| `0x582304C39FD40485` | `0x03CD1B50` | `_GET_DOOR_IS_FLAG_SET` | `u64,u64->b` | `0x143CE2990` | `rage.tools exe-behaviour-medium` |
| `0xA35FFAE3A19190C1` | `0x03CD1C10` | `_GET_DOOR_TARGET_OPEN_RATIO` | `u64->f32` | `0x143CE2930` | `rage.tools exe-behaviour-medium` |
| `0xF7ADED1969731342` | `0x044FF080` | `_GET_DRIVE_ARTICULATED_JOINT_MAX_SPEED` | `h,i32->f32` | `0x144518A40` | `rage.tools exe-ghidra-consensus-3` |
| `0x1BBAD5B14554E7F0` | `0x044FF0F0` | `_GET_DRIVE_ARTICULATED_JOINT_SPEED_STRENGTH` | `h,i32->f32` | `0x1445189E0` | `rage.tools exe-behaviour-medium` |
| `0x6EEF8131DFB05192` | `0x04C133C0` | `_GET_ENTITY_ITEM_USE_COUNT` | `h->u32` | `0x144C1FFD0` | `rage.tools exe-behaviour-medium` |
| `0x25CD72995F2B7D30` | `0x04C13420` | `_GET_ENTITY_ITEM_USE_LIMIT` | `h->u32` | `0x144C1FF80` | `rage.tools exe-behaviour-medium` |
| `0x454346F206AFD13A` | `0x04C13480` | `_GET_ENTITY_ITEM_USE_RATIO` | `h->f32` | `0x144C1FEF0` | `rage.tools exe-behaviour-medium` |
| `0xE0F77EF5F108143D` | `0x04A830F0` | `_GET_FISHING_LINE_DATA` | `h,u64->b` | `0x144AB2670` | `rage.tools estimate low` |
| `0xE18BBEDBDDCB13CC` | `0x04A831D0` | `_GET_FISHING_ROD_STATE_FLAG` | `h->b` | `0x144AB25C0` | `rage.tools estimate low` |
| `0x516CCA3A3FB37DC3` | `0x04A83230` | `_GET_FISHING_TACKLE_ENTITY` | `h->h` | `0x144AB2470` | `rage.tools iter2-medium` |
| `0xCDAED99FBCB2B2F2` | `0x044FFF00` | `_GET_LOCKABLE_JOINT_MAX_TORQUE` | `h,i32->f32` | `0x144517900` | `rage.tools iter2-medium` |
| `0x1E2C169EA3892D5A` | `0x044FFF70` | `_GET_LOCKABLE_JOINT_STATE` | `h,i32->u32` | `0x1445178A0` | `rage.tools estimate low` |
| `0xAA9383B0DA81FB6C` | `0x04C13670` | `_GET_MODEL_EXTENSION_HASH` | `u64->u32` | `0x144C1FC70` | `rage.tools estimate low` |
| `0x0BA017E7BE1AA375` | `0x04C13780` | `_GET_OBJECT_EFFECT_PARAM_FLOAT` | `h,i32,i32,u64->b` | `0x144C1FBA0` | `rage.tools exe-behaviour-medium` |
| `0x04D5B3652DDC5779` | `0x04C137F0` | `_GET_OBJECT_EFFECT_PARAM_INT` | `h,i32,i32,u64->b` | `0x144C1FAD0` | `rage.tools exe-ghidra-medium` |
| `0xD74DEAB640ACE9DC` | `0x044BF220` | `_GET_OBJECT_ITEM_ID` | `h->u64` | `0x1444F58D0` | `rage.tools exe-ghidra-consensus-3` |
| `0x24F3F576C9731D15` | `0x04C138E0` | `_GET_OBJECT_ITEM_TYPE_HASH` | `u64->u32` | `0x144C1F6E0` | `rage.tools exe-ghidra-consensus` |
| `0x1D4245553D40C914` | `0x04A85860` | `_GET_PROP_WORLD_POSITION` | `h,u64->b` | `0x144AADDA0` | `rage.tools exe-ghidra-adjudicated` |
| `0x3667B44F0B027E92` | `0x04501ED0` | `_GET_STATE_OF_OBJECT_JOINT` | `h,i32->f32` | `0x144516410` | `rage.tools exe-ghidra-consensus` |
| `0xCE5A199ACE0F5739` | `0x03CD3440` | `_GET_SUB_ENTITY_OF_DOOR` | `u64->h` | `0x143CE1850` | `rage.tools estimate low` |
| `0xA080DE528DD57632` | `0x04C13DD0` | `_GET_TOTAL_PATH_LENGTH_OF_OBJECT` | `h->f32` | `0x144C1EBE0` | `rage.tools iter2-medium` |
| `0xFE4F0AC3A113154B` | `0x03CD37E0` | `_HAS_DOOR_BEEN_REGISTERED` | `u64->b` | `0x143CE16F0` | `rage.tools exe-ghidra-consensus-3` |
| `0x4E8B8FB65B80AA74` | `0x04C18120` | `_HAS_ENTITY_ITEM_BEEN_USED` | `h->b` | `0x144C18600` | `rage.tools iter2-medium` |
| `0x36281907A619C964` | `0x04502670` | `_HAS_ENTITY_OBJECT_JOINT` | `h,i32->b` | `0x144515EE0` | `rage.tools exe-ghidra-consensus` |
| `0x025CAFF2ACF09065` | `0x04C13F50` | `_HAS_OBJECT_BEEN_DAMAGED` | `h->b` | `0x144C1EB40` | `rage.tools exe-ghidra-consensus-3` |
| `0x99AA091336E23A77` | `0x04C13FB0` | `_HAS_PROP_STORAGE` | `h->b` | `0x144C1EB10` | `rage.tools iter1-medium` |
| `0x832176EF02C98921` | `0x04C14070` | `_HIDE_OBJECT_WHEN_DETACHED` | `h,b->` | `0x144C1EA70` | `rage.tools estimate low` |
| `0x6412EED4713A26E5` | `0x03CD39C0` | `_IS_BARRED_DOOR` | `u64->b` | `0x143CE15C0` | `rage.tools estimate low` |
| `0xFB6559CAAF4BB56B` | `0x03CD3A20` | `_IS_BREACHABLE_DOOR` | `u64->b` | `0x143CE1590` | `rage.tools estimate low` |
| `0xDD4AA653EA2F8271` | `0x03CD3A80` | `_IS_BROKEN_DOOR` | `u64->b` | `0x143CE1560` | `rage.tools exe-ghidra-consensus-3` |
| `0x6289CDECA0F87635` | `0x04502C70` | `_IS_GROUP_JOINT_BROKEN` | `h,i32->b` | `0x144515C30` | `rage.tools estimate low` |
| `0xC7AE675388554FF1` | `0x04502CD0` | `_IS_GROUP_JOINT_LATCHED` | `h,i32->b` | `0x144515BD0` | `rage.tools exe-ghidra-medium` |
| `0xAFA6B4522B4C26F0` | `0x03CD47B0` | `_IS_PED_USING_DOOR` | `u64->b` | `0x143CE1030` | `rage.tools exe-ghidra-consensus-3` |
| `0xB462B7D1CCF5FD3E` | `0x03CD4860` | `_IS_PROP_A_DOOR` | `h->b` | `0x145DAD5C0` | `rage.tools iter2-medium` |
| `0xFEF0D2BC94A9ADF9` | `0x04C14330` | `_IS_PROP_STORAGE_BUSY` | `h->b` | `0x144C1E560` | `rage.tools iter2-medium` |
| `0xB6A97E8EE814A32A` | `0x03CD4B20` | `_IS_STUCK_DOOR` | `u64->b` | `0x143CE0FE0` | `rage.tools exe-ghidra-consensus-3` |
| `0xF8BC94CEA4A8CD35` | `0x044C0E30` | `_IS_WORLD_ITEM_CARRIED` | `h->b` | `0x1444F3A40` | `rage.tools exe-ghidra-consensus-3` |
| `0x744F16C49CD74411` | `0x044C0E90` | `_IS_WORLD_ITEM_IN_USE` | `h->b` | `0x1444F39F0` | `rage.tools estimate low` |
| `0x5C99C16D0BAD88EF` | `0x04503DA0` | `_LATCH_OBJECT_JOINT` | `h,i32->` | `0x144515360` | `rage.tools exe-behaviour-medium` |
| `0xBF05E2EF908F9B47` | `0x03CD4CD0` | `_OVERRIDE_DOOR_SPEED` | `u64->` | `0x143CE0F60` | `rage.tools iter2-stub` |
| `0xD9EA3C9383EA2D5F` | `0x03CD5910` | `_REGISTER_ON_ANY_DOOR_EVENT` | `u64->` | `0x143CDF8E0` | `rage.tools exe-ghidra-consensus-3` |
| `0xF0959BCF3DE80019` | `0x03CD5960` | `_REGISTER_ON_DOOR_ENTITY_CHANGED` | `u64,u64->` | `0x143CDF8C0` | `rage.tools estimate low` |
| `0x8D486C72956C89A0` | `0x03CD59B0` | `_REGISTER_ON_DOOR_EVENT` | `u64,u64->` | `0x143CDF8A0` | `rage.tools iter2-medium` |
| `0x399E0B206844DDFF` | `0x03CD5A00` | `_REGISTER_ON_DOOR_FLAG_CHANGED` | `u64,u64->` | `0x143CDF880` | `rage.tools exe-behaviour-medium` |
| `0x313A665390F9BECD` | `0x03CD5A50` | `_REGISTER_ON_DOOR_OPEN_RATIO_CHANGED` | `u64,u64->` | `0x143CDF860` | `rage.tools exe-ghidra-medium` |
| `0x5B9DDC114B38F026` | `0x04C16210` | `_REMOVE_ALL_PORTABLE_PICKUPS` | `->` | `0x144C1CD10` | `rage.tools iter1-medium` |
| `0x214E627E7B9B21F8` | `0x04C16370` | `_REMOVE_STORED_PROPS_FROM_ALL_ENTITIES` | `b->` | `0x144C1CBC0` | `rage.tools iter2-medium` |
| `0x37FAB8C8CE7F39E4` | `0x04C16430` | `_REQUEST_OBJECT_HIGH_DETAIL_MODEL` | `h->` | `0x144C1CAA0` | `rage.tools iter2-stub` |
| `0x7564A64B94C1FF5E` | `0x03C11A90` | `_REQUEST_PROPS_VISIBILITY` | `u64,b->` | `0x143C29170` | `rage.tools iter2-medium` |
| `0x395269F19E3F424E` | `0x03CD5FF0` | `_REQUEST_SET_DOOR_FLAGS` | `u64,b,i32,i32,i32->` | `0x1417CA540` | `rage.tools exe-ghidra-medium` |
| `0x7B825B109C4BF96D` | `0x03C11C90` | `_RESET_CARRIABLE_PROPS_VISIBILITY` | `u64->` | `0x143C28D60` | `rage.tools iter2-medium` |
| `0xA2A64F95E82383DD` | `0x03CD6170` | `_RESET_DOOR_ACCESS_GROUP` | `u64->` | `0x143CDF040` | `rage.tools estimate low` |
| `0x3B63083E829E8335` | `0x03CD61C0` | `_RESET_DOOR_ACCESS_TYPE` | `u64->` | `0x143CDF010` | `rage.tools estimate low` |
| `0xCC07BD2C9EB2F4BA` | `0x03CD6120` | `_RESET_DOOR_ENTITY_FLAG` | `u64->` | `0x143CDF070` | `rage.tools exe-ghidra-adjudicated` |
| `0x13BA7A0C119878CD` | `0x04A8DBF0` | `_SET_ACTIVE_FISHING_LINE_TARGET` | `h,h,f32,f32->` | `0x144AA46F0` | `rage.tools iter2-medium` |
| `0x0D3F1ADC72DBF7CB` | `0x03CD6CB0` | `_SET_DOOR_ACCESS_TYPE` | `u64,u32->` | `0x143CDE410` | `rage.tools estimate low` |
| `0xDD9AF6E8DA22B212` | `0x03CD6D00` | `_SET_DOOR_AUTOMATIC_DISTANCE` | `u64,f32->` | `0x143CDE3D0` | `rage.tools exe-ghidra-medium` |
| `0xCFF9370180BA74AB` | `0x03CD6DB0` | `_SET_DOOR_FLAGS` | `u64,u64->` | `0x143CDE060` | `rage.tools exe-behaviour-medium` |
| `0x1DE879FD25AF2169` | `0x03CD6E00` | `_SET_DOOR_LOCK_STATE` | `u64,i32->` | `0x143CDE040` | `rage.tools exe-ghidra-consensus-3` |
| `0x3A20BEF482A4EB87` | `0x03CD6EB0` | `_SET_DOOR_RATIO_AWAY_FROM_POSITION` | `u64,f32,b,v3,u8->` | `0x143CDDFE0` | `rage.tools iter1-medium` |
| `0x74747C1F19CCFE39` | `0x03CD6F20` | `_SET_DOOR_RATIO_CLOCKWISE` | `u64,f32,b,u8->` | `0x145BE71A0` | `rage.tools iter1-medium` |
| `0x63A4C87D28A78ABD` | `0x03CD6F80` | `_SET_DOOR_RATIO_COUNTERCLOCKWISE` | `u64,f32,b,u8->` | `0x143CDDF90` | `rage.tools iter1-medium` |
| `0x5FADB2F0AE3EEE7D` | `0x03CD6FE0` | `_SET_DOOR_RATIO_TOWARDS_POSITION` | `u64,f32,b,v3,u8->` | `0x143CDDF30` | `rage.tools exe-ghidra-consensus-3` |
| `0x40BAB5B3BF4A5426` | `0x04506760` | `_SET_DRIVE_ARTICULATED_JOINT` | `h,b,i32,f32,f32->` | `0x144512600` | `rage.tools iter1-medium` |
| `0x2DE77B7763A8DBB0` | `0x045065E0` | `_SET_DRIVE_ARTICULATED_JOINT_ANGLE_STRENGTH` | `h,i32,f32->` | `0x144512850` | `rage.tools iter1-medium` |
| `0x4EC4A0C4EDAF53C4` | `0x04506640` | `_SET_DRIVE_ARTICULATED_JOINT_MAX_TORQUE` | `h,i32,f32->` | `0x1445127C0` | `rage.tools iter1-medium` |
| `0xF5D69687CA910266` | `0x045066A0` | `_SET_DRIVE_ARTICULATED_JOINT_SPEED_STRENGTH` | `h,i32,f32->` | `0x144512730` | `rage.tools iter1-medium` |
| `0x1A909A105245CF7D` | `0x04506700` | `_SET_DRIVE_ARTICULATED_JOINT_UNLOCKED` | `h,i32->` | `0x1445126D0` | `rage.tools iter1-medium` |
| `0x2F6158CF3B9BB53C` | `0x03CD7050` | `_SET_ENABLE_EXTRA_OBJECT_FLAGS` | `b->const(1)` | `0x143CDDF20` | `rage.tools estimate low` |
| `0xD83F573FD2C90F1C` | `0x045067D0` | `_SET_ENTITY_ARTICULATED_JOINT_TARGET_RATIO` | `h,i32,f32->` | `0x144512550` | `rage.tools iter2-medium` |
| `0x2324453AD86839CC` | `0x04C16A80` | `_SET_ENTITY_BURN_LEVEL` | `h,f32,b->` | `0x144C1A5E0` | `rage.tools exe-ghidra-medium` |
| `0x1CA2A6463CAA602A` | `0x04C16B40` | `_SET_ENTITY_FLAG_PICKUP_PLACED` | `h,b->` | `0x1459AC1D0` | `rage.tools estimate low` |
| `0x2C5AF4C43264E58B` | `0x04C16C60` | `_SET_ENTITY_PICKUP_REGISTERED` | `h,b->` | `0x144C1A560` | `rage.tools estimate low` |
| `0xCE912BD152B1B563` | `0x03CD73B0` | `_SET_EXTRA_OBJECT_FLAG` | `h,i32->b` | `0x143CDDBF0` | `rage.tools iter2-medium` |
| `0x778A1EDA835E6355` | `0x04A8F550` | `_SET_FISHING_ROD_LINE_DISABLED` | `h,b->` | `0x144AA24F0` | `rage.tools iter1-medium` |
| `0x73406ED11F4030B6` | `0x04A8F5B0` | `_SET_FISHING_ROD_LINE_TENSION` | `h,f32->` | `0x144AA2480` | `rage.tools exe-ghidra-medium` |
| `0x0F456975F69039B3` | `0x04A8F610` | `_SET_FISHING_ROD_STATE_FLAGS` | `h,i32,b->` | `0x144AA22D0` | `rage.tools exe-ghidra-medium` |
| `0xE7F6642277E42D09` | `0x044C3390` | `_SET_INTERACTION_ENTITY_VARIANT` | `h,u32->` | `0x1444EE3B0` | `rage.tools estimate low` |
| `0x95D7E0D259589299` | `0x044C3450` | `_SET_ITEM_COLOUR_TINT` | `h,u32->` | `0x1444EE2F0` | `rage.tools exe-ghidra-adjudicated` |
| `0x5CDA93460596EBD1` | `0x044C3560` | `_SET_ITEM_INTERACTION_CARRY_HASH` | `h,u32->` | `0x1444EE0F0` | `rage.tools estimate low` |
| `0xE9ED1A8859FB5412` | `0x044C3620` | `_SET_ITEM_INTERACTION_OBJECT_READY` | `h->` | `0x1444EDFB0` | `rage.tools estimate low` |
| `0xA63E7E095D355162` | `0x04C17BD0` | `_SET_MODEL_EXTENSION_HASH` | `u64,u32,b->` | `0x144C18940` | `rage.tools iter2-medium` |
| `0x86136ED3E98E15B0` | `0x04C16FA0` | `_SET_OBJECT_CAN_BE_STOLEN` | `h,b->` | `0x144C1A0B0` | `rage.tools exe-ghidra-consensus` |
| `0x5E4DAB1B523144E7` | `0x04C17A10` | `_SET_OBJECT_DIRT_LEVEL` | `h,f32->` | `0x144C19050` | `rage.tools iter2-medium` |
| `0xF96D5A8E41EFEA9D` | `0x04C17000` | `_SET_OBJECT_EFFECT_PARAM_BOOL` | `h,u32,u32,b->` | `0x144C19FE0` | `rage.tools exe-ghidra-medium` |
| `0x95D8CC32BFAFCE0B` | `0x04C17070` | `_SET_OBJECT_EFFECT_PARAM_FLOAT` | `h,u32,u32,f32->` | `0x144C19EF0` | `rage.tools exe-ghidra-medium` |
| `0x76F4E17736ADDD93` | `0x04C170D0` | `_SET_OBJECT_EFFECT_PARAM_INT` | `h,u32,u32,i32->` | `0x144C19E20` | `rage.tools exe-ghidra-medium` |
| `0x263424AFBCBFBE12` | `0x04C17130` | `_SET_OBJECT_ENABLE_DAMAGE` | `h,b->` | `0x144C19DC0` | `rage.tools estimate low` |
| `0x010C80883550D433` | `0x04C171F0` | `_SET_OBJECT_FLAGS_WITH_EXPIRY` | `h,i32->` | `0x144C19D10` | `rage.tools exe-ghidra-adjudicated` |
| `0x9CD391093154AB0B` | `0x04C17310` | `_SET_OBJECT_FRAG_DAMAGE_SCALE` | `h,f32->` | `0x144C19C10` | `rage.tools exe-ghidra-consensus-3` |
| `0x2B67D96048FE825B` | `0x04C17370` | `_SET_OBJECT_KICKABLE` | `h,b->` | `0x144C19BB0` | `rage.tools listing-guess` |
| `0xADD7D9C0205EDC80` | `0x04C173D0` | `_SET_OBJECT_OWNED_BY_PED` | `h,h->` | `0x144C19A40` | `rage.tools exe-ghidra-medium` |
| `0xCC3E4B57B7CE42AB` | `0x04C17500` | `_SET_OBJECT_SCALE` | `h,f32->` | `0x144C19710` | `rage.tools exe-behaviour-medium` |
| `0xB8E55F715DD8ED17` | `0x04C17560` | `_SET_OBJECT_TARGETTABLE_FOCUS` | `h,b,b->` | `0x144C195E0` | `rage.tools listing-guess` |
| `0x59989637210610E8` | `0x04C175D0` | `_SET_OBJECT_TARGETTABLE_OPTION_6` | `h,b->` | `0x144C19590` | `rage.tools estimate low` |
| `0x2B4E089BA69A7F64` | `0x04C17630` | `_SET_OBJECT_TARGETTABLE_OPTION_8` | `h,b->` | `0x144C19540` | `rage.tools estimate low` |
| `0xF6BA60FB7DFB224A` | `0x04A95380` | `_SET_WORLD_OBJECT_STATE` | `h,i32->b` | `0x144A9B1D0` | `rage.tools estimate low` |
| `0xE0D1FF3D2AB4AA5C` | `0x04509170` | `_SNAP_OBJECT_JOINT_TO_RATIO` | `h,i32,f32->` | `0x14450F720` | `rage.tools exe-ghidra-medium` |
| `0x47ED6DBD9052004A` | `0x03CD8F50` | `_START_DOOR_SWING_AWAY_FROM_PLAYER` | `u64,f32,b->` | `0x143CDC4F0` | `rage.tools exe-behaviour-medium` |
| `0x560B2C8F98982057` | `0x03CD8FB0` | `_START_DOOR_SWING_AWAY_FROM_POSITION` | `u64,f32,b,v3->` | `0x143CDC490` | `rage.tools exe-behaviour-medium` |
| `0x20EC7702F599BCE0` | `0x03CD9020` | `_START_DOOR_SWING_CLOCKWISE` | `u64,f32,b->` | `0x143CDC440` | `rage.tools exe-ghidra-medium` |
| `0x3CE0D06D17E5230F` | `0x03CD9080` | `_START_DOOR_SWING_COUNTERCLOCKWISE` | `u64,f32,b->` | `0x143CDC3F0` | `rage.tools exe-ghidra-medium` |
| `0x5372511E1F717AFE` | `0x03CD90E0` | `_START_DOOR_SWING_TOWARDS_POSITION` | `u64,f32,b,v3->` | `0x143CDC390` | `rage.tools exe-ghidra-consensus` |
| `0xEAD93914F4F2AE6F` | `0x04A96890` | `_TRY_GET_OBJECT_GUID` | `h,u64->b` | `0x144A99350` | `rage.tools exe-behaviour-medium` |
| `0xF9576EEE796A546A` | `0x0450A310` | `_UNLATCH_OBJECT_JOINT` | `h,i32->` | `0x14450D3B0` | `rage.tools exe-behaviour-medium` |
| `0xF003D3B9496D287E` | `0x03CD9C80` | `_UNREGISTER_DOOR_ANY_EVENT_HANDLER` | `->` | `0x143CDB3D0` | `rage.tools iter2-medium` |
| `0x8508E2CB3193B91F` | `0x03CD9CC0` | `_UNREGISTER_DOOR_ENTITY_HANDLER` | `u64->` | `0x143CDB3C0` | `rage.tools exe-ghidra-consensus-3` |
| `0xCBD31FB762AAE2C8` | `0x03CD9D10` | `_UNREGISTER_DOOR_EVENT_HANDLER` | `u64->` | `0x143CDB3B0` | `rage.tools exe-ghidra-consensus-3` |
| `0x281B084452BF53D8` | `0x03CD9D60` | `_UNREGISTER_DOOR_FLAG_CHANGED_HANDLER` | `u64->` | `0x143CDB3A0` | `rage.tools exe-behaviour-medium` |
| `0x7D23A5EF4A67E1DF` | `0x03CD9DB0` | `_UNREGISTER_DOOR_OPEN_RATIO_HANDLER` | `u64->` | `0x143CDB390` | `rage.tools exe-behaviour-medium` |
| `0xD24BF2C8F2E87588` | `0x04A96B40` | `_UPDATE_FISHING_ROD_FISH_ACTIVITY` | `h,f32->` | `0x144A98E70` | `rage.tools estimate low` |
| `0x13271B19192BEE83` | `0x04A96BA0` | `_UPDATE_FISHING_ROD_FISH_STRENGTH` | `h,f32->` | `0x144A98D90` | `rage.tools estimate low` |

### `WEAPON` (79 Newly Verified -> 169/169 = 100.0%)

| Hash | RVA | Name | Verified Sig | `impl_va` | Prior Confidence |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `0xA8D6909BDF987ECD` | `0x04A7F6F0` | `CAN_USE_WEAPON_ON_PARACHUTE` | `i32->b` | `0x144ABBD10` | `rage.tools model-verified-medium` |
| `0x2A22DD533106013E` | `0x04A81580` | `EXPLODE_PROJECTILES` | `h,u32->` | `0x144AB5F80` | `rage.tools exe-ghidra-official` |
| `0xB83308C90AD426B4` | `0x04A81F40` | `GET_BEST_PED_SHORTARM_GUID` | `h,u64,b,b->` | `0x144AB4300` | `corroborated` |
| `0x32C7CD23EFE8A7D4` | `0x04A827E0` | `GET_CURRENT_PED_VEHICLE_WEAPON` | `h,u64->b` | `0x144AB3570` | `corroborated` |
| `0x8CB2BC12796D1755` | `0x04A84070` | `GET_MAX_AMMO_BY_TYPE` | `h,u64,i32->b` | `0x144AB12B0` | `rage.tools exe-behaviour+list-medium` |
| `0x6C87037D8038A882` | `0x04A85180` | `GET_PED_LAST_WEAPON_IMPACT_COORD` | `h,i32->b` | `0x1414F1FB0` | `rage.tools layout` |
| `0xB82FF7B0B35A7223` | `0x04A88430` | `HAS_VEHICLE_GOT_PROJECTILE_ATTACHED` | `h,h,u32,i32->b` | `0x144AA9200` | `rage.tools layout+scripthook-vi` |
| `0x68F53F867A8BBED0` | `0x04A88600` | `HIDE_PED_WEAPON_FOR_SCRIPTED_CUTSCENE` | `h,i32->` | `0x144AA9090` | `rage.tools layout+scripthook-vi` |
| `0x2BD74AAD0D65E791` | `0x04A892B0` | `IS_PED_CARRYING_WEAPON` | `h,u32->b` | `0x144AA7F90` | `corroborated` |
| `0x0D0D98B647F35D6B` | `0x04A89470` | `IS_PED_WEAPON_READY_TO_SHOOT` | `h->b` | `0x144AA7ED0` | `corroborated` |
| `0x114246A28FA41D68` | `0x04A8AE30` | `IS_WEAPON_A_GUN` | `u32->b` | `0x14213BAD0` | `corroborated` |
| `0x2BDFBF256A6C7C23` | `0x04A8B250` | `IS_WEAPON_MELEE_WEAPON` | `u32->b` | `0x145E8BAB0` | `corroborated` |
| `0xCE1125492239B0A1` | `0x04A8B550` | `IS_WEAPON_PISTOL` | `u32->b` | `0x144AA67A0` | `corroborated` |
| `0x4FF564622CF523FA` | `0x04A8B5B0` | `IS_WEAPON_REPEATER` | `u32->b` | `0x144AA6760` | `rage.tools layout+scripthook-vi` |
| `0xA57DCD443DED0E2F` | `0x04A8B610` | `IS_WEAPON_REVOLVER` | `u32->b` | `0x144AA6750` | `corroborated` |
| `0x81403BDFF57DCE84` | `0x04A8B670` | `IS_WEAPON_RIFLE` | `u32->b` | `0x144AA6740` | `corroborated` |
| `0xB1316A2A38AC79E8` | `0x04A8B790` | `IS_WEAPON_SHOTGUN` | `u32->b` | `0x145E8BAA0` | `corroborated` |
| `0x3D3C62558A3AA67C` | `0x04A8EB60` | `SET_CURRENT_PED_VEHICLE_WEAPON` | `h,u32->b` | `0x144AA3250` | `corroborated` |
| `0xC2A86DC7ED046A01` | `0x04A8EBE0` | `SET_CURRENT_PED_WEAPON_BY_GUID` | `h,u64,b,i32,b,b,i32->` | `0x144AA3160` | `corroborated` |
| `0x6DD4FCE4589628AC` | `0x04A90970` | `SET_PED_CHANCE_OF_FIRING_BLANKS` | `h,f32,f32->` | `0x144AA0E20` | `inferred-high` |
| `0x0212658FF8DA5B33` | `0x04A90A10` | `SET_PED_CURRENT_WEAPON_VISIBLE` | `h,b,b,b->` | `0x144AA0AC0` | `corroborated` |
| `0xFF803F19DF75E777` | `0x04A8C470` | `SET_PED_DROPS_INVENTORY_WEAPON` | `h,u32->` | `0x144AA5990` | `corroborated` |
| `0x78E8893BD9BFBF72` | `0x04A7F530` | `_CAN_ENABLE_PED_WEAPON_GUID` | `h,u64,u64->b` | `0x144ABC020` | `rage.tools exe-ghidra-consensus` |
| `0xC19A80D20BE2AE9D` | `0x04A7F600` | `_CAN_PED_DROP_WEAPON_GUID` | `h,u64->b` | `0x144ABBE40` | `rage.tools exe-ghidra-consensus-3` |
| `0xFA8A33A686CE9E58` | `0x04A80B70` | `_DISCHARGE_PED_WEAPON` | `h->b` | `0x144AB6B40` | `rage.tools iter2-medium` |
| `0xC1250C5A07910E4B` | `0x04A81260` | `_DOES_WEAPON_ITEM_HAVE_ANY_CATEGORY` | `i32,u64,i32->b` | `0x144AB6580` | `rage.tools estimate low` |
| `0x053DFCF9204C3328` | `0x04A812C0` | `_DOES_WEAPON_ITEM_INFO_HAVE_ANY_CATEGORY` | `i32,u64,i32->b` | `0x144AB6500` | `rage.tools estimate low` |
| `0xCAFAF0FE05C5742D` | `0x04A81DB0` | `_GET_AMMO_TYPES_FOR_WEAPON_ITEM` | `u32,u64->b` | `0x144AB4890` | `rage.tools exe-ghidra-consensus` |
| `0x0333B71EC5ECD7C7` | `0x04A81E10` | `_GET_AMMO_TYPES_FOR_WEAPON_TYPE` | `u32,u64->b` | `0x144AB4650` | `rage.tools exe-ghidra-consensus` |
| `0x7F0389929C8724FE` | `0x04A81E70` | `_GET_AVAILABLE_VEHICLE_WEAPONS_FOR_PED` | `h,h,u64->b` | `0x144AB4450` | `rage.tools exe-ghidra-medium` |
| `0xEB3717478467AFF9` | `0x04A82110` | `_GET_BEST_PED_WEAPON_IN_INVENTORY` | `h,b,u64,b->` | `0x144AB40F0` | `rage.tools listing-guess` |
| `0x5BA70317CD6A8746` | `0x04A82070` | `_GET_BEST_PED_WEAPON_IN_INVENTORY_BY_GROUP` | `h,u64,u32,b,b->` | `0x144AB41D0` | `rage.tools exe-ghidra-medium` |
| `0xCAA011EC8184E65B` | `0x04A82650` | `_GET_CURRENT_AMMO_TYPE_OF_PED_WEAPON_OBJECT` | `h,h->i32` | `0x144AB3690` | `rage.tools exe-ghidra-medium` |
| `0xE7792AAFEEF5A851` | `0x04A82720` | `_GET_CURRENT_AMMO_TYPE_OF_WEAPON_OBJECT` | `h->u32` | `0x14133BB70` | `rage.tools exe-behaviour-medium` |
| `0x635344FA7BEFA8BF` | `0x04A826C0` | `_GET_CURRENT_AMMO_TYPE_OF_WEAPON_OBJECT_INDEX` | `h->u32` | `0x144AB3640` | `rage.tools exe-behaviour-medium` |
| `0x9149E478C9BDF1F4` | `0x04A82AF0` | `_GET_DEFAULT_AMMO_LIST_FOR_INVENTORY_ITEM` | `i32,u64,u64->b` | `0x144AB33E0` | `rage.tools iter2-medium` |
| `0x27977681D72C2E0B` | `0x04A82B50` | `_GET_DEFAULT_AMMO_LIST_FOR_WEAPON_OBJECT` | `h,u64->b` | `0x144AB32D0` | `rage.tools exe-ghidra-consensus` |
| `0x040A2DCCD0A3E2E6` | `0x04A82BC0` | `_GET_DEFAULT_AMMO_SLOT_FLAGS_FOR_WEAPON` | `i32,u64->i32` | `0x144AB2F40` | `rage.tools exe-ghidra-consensus-3` |
| `0xD682BA28A7788719` | `0x04A83300` | `_GET_HAS_PED_GOT_WEAPON` | `h,i32->b` | `0x144AB23C0` | `rage.tools exe-behaviour-medium` |
| `0x27D6B757C9F687D8` | `0x04A841C0` | `_GET_MAX_AMMO_IN_CLIP_FOR_ITEM` | `i32,u64->b` | `0x144AB0F00` | `rage.tools exe-ghidra-adjudicated` |
| `0xEA6BBD45D8A1E164` | `0x04A847F0` | `_GET_MODIFICATIONS_OF_WEAPON_ITEM` | `i32,u64->b` | `0x144AAF690` | `rage.tools estimate low` |
| `0xA090BB4E508ADB54` | `0x04A848B0` | `_GET_MODIFIER_KEYS_OF_OBJECT` | `h,u64->b` | `0x144AAF1D0` | `rage.tools estimate low` |
| `0x4507AB24F1A1BD0E` | `0x04A85010` | `_GET_PED_EQUIPPED_WEAPON_GUID` | `h,u64->` | `0x14213C840` | `rage.tools exe-ghidra-consensus` |
| `0xD1850149DD0BAE01` | `0x04A85090` | `_GET_PED_HAS_SPACE_FOR_WEAPON_GUID` | `h,u64->b` | `0x144AAE990` | `rage.tools iter1-medium` |
| `0x790B3ACEB11C5D0E` | `0x04A856F0` | `_GET_PREDEFINED_WEAPON_AMMO_ITEMS` | `u32,u64->` | `0x144AADF40` | `rage.tools estimate low` |
| `0x9BAAB367846C7BE1` | `0x04A85740` | `_GET_PREFERRED_PED_WEAPON_GUID_IN_GROUP` | `h,u64,u32,b->` | `0x144AADE80` | `rage.tools exe-ghidra-medium` |
| `0x9A7476CB0B95515E` | `0x04A87A70` | `_GET_WEAPON_CATEGORY_FROM_GUID` | `i32,u64->u32` | `0x144AA9CA0` | `rage.tools estimate low` |
| `0xC09B62A1DA9B69FB` | `0x04A87AD0` | `_GET_WEAPON_GUID_EQUIPPED_IN_INVENTORY` | `i32,u64->` | `0x144AA9C50` | `rage.tools exe-ghidra-consensus-3` |
| `0x5908565E92A7BEBF` | `0x04A87B20` | `_GET_WEAPON_LINKED_ITEMS` | `u32,u64->` | `0x144AA9B00` | `rage.tools estimate low` |
| `0x9F82522B74A82A30` | `0x03E886A0` | `_GET_WEAPON_OBJECT_GUID` | `h,u64->` | `0x143EAF2D0` | `rage.tools exe-behaviour-medium` |
| `0xCBF8B37FBB89EB79` | `0x04A87C00` | `_GET_WEAPON_TYPE_FROM_OBJECT` | `h->i32` | `0x144AA9930` | `rage.tools exe-behaviour-medium` |
| `0x16960EE3286DA07D` | `0x04A87D80` | `_GET_WIELDED_PED_WEAPON` | `h,b->i32` | `0x144AA9850` | `rage.tools estimate low` |
| `0xB9F2DF547214DCD0` | `0x044C0360` | `_HAS_WEAPON_ASSETS_LOADED_FOR_PED` | `h,u32->b` | `0x1444F4230` | `rage.tools iter1-medium` |
| `0x0EDAF24C4F42011D` | `0x04A88E90` | `_IS_FLASHLIGHT_ON_WEAPON_OBJECT` | `h->b` | `0x144AA8610` | `rage.tools exe-behaviour-medium` |
| `0x1BBEF7CF5A536B85` | `0x04A8ADD0` | `_IS_WEAPON_A_FISHING_ROD` | `i32->b` | `0x14213BB00` | `rage.tools exe-behaviour` |
| `0x895EAD2037ACDCF1` | `0x04A8AFB0` | `_IS_WEAPON_BINOCULARS` | `u32->b` | `0x144AA6A10` | `rage.tools listing-guess` |
| `0x23E46AC6F4B2895F` | `0x04A8B010` | `_IS_WEAPON_CAMERA` | `i32->b` | `0x144AA69E0` | `rage.tools exe-behaviour` |
| `0x86E1DE5EAF482B6F` | `0x04A8B070` | `_IS_WEAPON_CONCEALABLE` | `i32->b` | `0x144AA69B0` | `rage.tools exe-behaviour` |
| `0x0D4F891477B49152` | `0x04A8B0D0` | `_IS_WEAPON_FIRE_TYPE_PROJECTILE` | `u32->b` | `0x144AA6980` | `rage.tools estimate low` |
| `0xC0BFA362BBC41735` | `0x04A8B130` | `_IS_WEAPON_HEAVY` | `i32->b` | `0x144AA6950` | `rage.tools exe-behaviour` |
| `0xC6F47CEF4B193234` | `0x04A8B1F0` | `_IS_WEAPON_LAUNCHER` | `i32->b` | `0x14213BA80` | `rage.tools exe-behaviour` |
| `0x0BBE7D0D80981DB3` | `0x04A8B2B0` | `_IS_WEAPON_MOD_ON_WEAPON_OBJECT` | `h,i32->b` | `0x144AA68C0` | `rage.tools exe-behaviour-medium` |
| `0x57AB07049545284F` | `0x04A8B370` | `_IS_WEAPON_NON_LETHAL` | `u32->b` | `0x144AA6860` | `rage.tools exe-behaviour` |
| `0xD1DAA875D0BA4118` | `0x04A8B430` | `_IS_WEAPON_NON_THROWN` | `i32->b` | `0x14213BA50` | `rage.tools exe-ghidra-consensus-3` |
| `0x6B750F9DB61BFB7C` | `0x04A8B490` | `_IS_WEAPON_NON_VIOLENT` | `u32->b` | `0x144AA67E0` | `rage.tools exe-behaviour` |
| `0xF5C837D4A7F62435` | `0x04A8B7F0` | `_IS_WEAPON_SILENT` | `u32->b` | `0x144AA6690` | `rage.tools listing-guess` |
| `0x7BFB8D1A95299AB7` | `0x04A8B850` | `_IS_WEAPON_SNIPER` | `u32->b` | `0x144AA6680` | `rage.tools listing-guess` |
| `0xDC355DE13BB7DFB8` | `0x04A8B970` | `_IS_WEAPON_TASER` | `u32->b` | `0x144AA6620` | `rage.tools exe-ghidra-consensus` |
| `0x95FBCAB45144FE29` | `0x044C1160` | `_LOWER_PED_WEAPON` | `h->` | `0x1444F35D0` | `rage.tools iter2-medium` |
| `0x230E8BDB5C8E9588` | `0x04A8E050` | `_SET_ALLOW_WEAPON_FOR_PED` | `h,u32,b->` | `0x144AA4200` | `rage.tools exe-ghidra-consensus` |
| `0x1EEE791FC7DFAD5E` | `0x04A8E250` | `_SET_AMMO_TYPE_FOR_PED_WEAPON_OBJECT` | `h,h,u32->` | `0x144AA3E00` | `rage.tools exe-behaviour-medium` |
| `0x2EC787B5B6839B3A` | `0x04A8EDD0` | `_SET_DEPLOYED_WEAPON_AMMO_INDEX` | `h,i32->b` | `0x144AA2D60` | `rage.tools exe-ghidra-medium` |
| `0xDE70272384A816A7` | `0x04A8EE30` | `_SET_DEPLOYED_WEAPON_AMMO_TYPE` | `h,u32->b` | `0x144AA2CF0` | `rage.tools exe-ghidra-medium` |
| `0x6B7AB5B6B0A7B729` | `0x04A8F1C0` | `_SET_DRAW_WEAPONS_FOR_PED` | `h,u32,u32->` | `0x144AA2870` | `rage.tools estimate low` |
| `0xFC28595CA0088AF6` | `0x044C2650` | `_SET_ENTITY_WEAPON_STORAGE` | `h,h,u64->b` | `0x1444EF440` | `rage.tools estimate low` |
| `0x2D1DB6A23A7663B3` | `0x04A90A80` | `_SET_PED_DEFAULT_WEAPON_STATE` | `h->` | `0x144AA0A90` | `rage.tools estimate low` |
| `0x77C9FD563BA89632` | `0x04A95560` | `_SHIFT_WEAPON_OBJECT_TO_PROJECTILE` | `h->` | `0x144A9AEA0` | `rage.tools estimate low` |
| `0x9AC287AEF48E7994` | `0x04A955C0` | `_SHOULD_WEAPON_HIDE_AMMO_DISPLAY` | `u32->b` | `0x14213B530` | `rage.tools exe-ghidra-medium` |
| `0x6C2584EC05513F56` | `0x03E93070` | `_WEAPON_GET_OBJECT_FROM_INVENTORY_ITEM` | `i32,u64->h` | `0x143E940C0` | `rage.tools exe-ghidra-adjudicated` |

### `LAW` (120 Newly Verified -> 158/158 = 100.0%)

| Hash | RVA | Name | Verified Sig | `impl_va` | Prior Confidence |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `0xD7790B74961E7E88` | `0x03E82BD0` | `ARE_WITNESSES_ACTIVE` | `h->b` | `0x140FC5FB0` | `corroborated` |
| `0x6E0B837F3F717FB3` | `0x03E8E710` | `NUM_CRIMES_SUPPRESSED` | `h,u32->i32` | `0x143E9A4E0` | `corroborated` |
| `0xF617195306751EC8` | `0x03C04080` | `_ABSOLVE_PED_BY_FACTION` | `h,i32,b->` | `0x143C396E0` | `rage.tools exe-ghidra-consensus-3` |
| `0x18C604751D80CE34` | `0x03C04150` | `_ABSOLVE_PED_FROM_WITNESSES` | `h,i32,b->` | `0x143C39620` | `rage.tools exe-behaviour-medium` |
| `0x765EEACC6CBCDD50` | `0x03C041B0` | `_ABSOLVE_PED_RECOGNITION` | `h,u32,h->` | `0x143C395B0` | `rage.tools iter2-medium` |
| `0xD317566F3DD50699` | `0x044BCBF0` | `_APPLY_APPEARANCE_HEAT` | `i32,i32,b->` | `0x145806270` | `verified-medium` |
| `0xCCDE4ED762A365A5` | `0x03E82AF0` | `_ARE_ANY_LAW_PEDS_AWARE_OF_PED` | `h->b` | `0x143EB8F60` | `rage.tools exe-ghidra-consensus-3` |
| `0x6FD10A05F266475D` | `0x03E82B70` | `_ARE_LAW_AWARE_OF_INCIDENT_SUSPECT` | `i32,b->b` | `0x143EB8F10` | `rage.tools estimate low` |
| `0x9CA6B8E35DD3B90E` | `0x03E82C50` | `_ARE_WITNESSES_ENABLED_FOR_PED` | `h->b` | `0x143EB8EC0` | `rage.tools exe-ghidra-consensus-3` |
| `0x8E362010C40045F2` | `0x03C05D70` | `_BLOCK_ENTITY_CRIMES_FOR_FACTION` | `h,u32,b->` | `0x143C36730` | `rage.tools iter2-medium` |
| `0xDE5E897C76041647` | `0x03E82FA0` | `_CLEAR_CRIME_RECORD_FOR_PED` | `h,b->` | `0x143EB8810` | `rage.tools exe-behaviour-medium` |
| `0x0E31A388B1913533` | `0x03E831F0` | `_CLEAR_PED_LAW_JURISDICTION` | `h,u32->` | `0x143EB86D0` | `rage.tools exe-ghidra-consensus-3` |
| `0xA69A47FF7FACE4E7` | `0x03C06570` | `_CLEAR_PED_LAW_RECORDS_FOR_FACTION` | `h,u32->` | `0x143C35FE0` | `rage.tools exe-ghidra-medium` |
| `0x08C4045CB9167622` | `0x044BD980` | `_CONFIGURE_CLOTHING_HEAT` | `i32,i32,b->` | `0x145806260` | `verified-medium` |
| `0x3C94A39B6A9AEF07` | `0x03E83770` | `_CREATE_INCIDENT_FOR_ENTITY_FIRE` | `h,i32,u32->i32` | `0x143EB81F0` | `rage.tools iter1-high` |
| `0x4E6568CC610F8304` | `0x03E83800` | `_CREATE_INCIDENT_WITH_PED` | `h,i32,i32->i32` | `0x143EB8160` | `rage.tools exe-behaviour-medium` |
| `0x6BB683296837DCDB` | `0x03E83BA0` | `_DISABLE_INCIDENTS_THIS_FRAME` | `->` | `0x143EB6330` | `rage.tools exe-behaviour-medium` |
| `0x65A35CABEDA0A9B5` | `0x03C07650` | `_DOES_FACTION_EXIST` | `i32->b` | `0x142085200` | `rage.tools exe-behaviour-medium` |
| `0x9016459C981FF906` | `0x03E824F0` | `_END_LAW_RESPONSE_FOR_PED` | `h->` | `0x143EB9720` | `rage.tools exe-ghidra-consensus-3` |
| `0xC7EEFE169F131B1B` | `0x03E83F50` | `_ESCALATE_INCIDENT_RESPONSE` | `i32,b->` | `0x143EB60C0` | `rage.tools exe-behaviour-medium` |
| `0x308436E3C5EA8917` | `0x03E84870` | `_FORGET_PED_MEMORY_OF_ENTITY` | `h,h->` | `0x143EB3760` | `rage.tools iter2-medium` |
| `0x920EFDFEADD08B9C` | `0x03E84950` | `_GET_ALL_LAW_WITNESSES_OF_PED` | `h,i32->` | `0x143EB36C0` | `rage.tools exe-ghidra-medium` |
| `0x43D99B6876AB6B17` | `0x03E84C70` | `_GET_ARE_LAW_IGNORING_PED_APPEARANCE` | `h->b` | `0x143EB3150` | `rage.tools iter1-medium` |
| `0x69AA41189543AF68` | `0x03E84E00` | `_GET_CHARGE_REPORT_FOR_PED` | `h,u64,b->` | `0x143EB2F10` | `rage.tools estimate low` |
| `0x285428D440A82814` | `0x03E84F40` | `_GET_COP_POPULATION_SET_FOR_JURISDICTION` | `i32,u32->i32` | `0x1418BE9A0` | `rage.tools iter2-medium` |
| `0xEBE3619BEB718537` | `0x03E84FA0` | `_GET_CRIME_DISPATCH_TYPE_FOR_PLAYER` | `h,i32,b->i32` | `0x143EB2E10` | `rage.tools listing-guess` |
| `0x0278580BE56C28AC` | `0x03E931A0` | `_GET_CRIME_SEVERITY` | `u32,h,h,h->i32` | `0x145B91C60` | `rage.tools exe-ghidra-medium` |
| `0x81699B9B6375D40C` | `0x03E85290` | `_GET_DISPATCHED_LAW_PEDS_FOR_PED` | `h,i32->` | `0x143EB2B70` | `rage.tools exe-ghidra-consensus-3` |
| `0x6EB039853E3CE8B9` | `0x03E853D0` | `_GET_ENTITIES_INVOLVED_IN_INCIDENT` | `i32,i32->` | `0x143EB27B0` | `rage.tools iter2-medium` |
| `0x336FF3B161B9577A` | `0x03E85610` | `_GET_EVASION_STATE_FOR_PED` | `h,i32,b->i32` | `0x14135A820` | `rage.tools exe-ghidra-consensus-3` |
| `0x1DF6322485C715F2` | `0x03C0ACB0` | `_GET_FACTION_STANDING_FOR_ENTITY` | `h,u32,h,b->u32` | `0x14155A430` | `rage.tools iter2-medium` |
| `0xEF280E0ED5DFF234` | `0x03E85F00` | `_GET_IS_PED_SPOTTED_BY_LAW` | `h,i32->b` | `0x145A144A0` | `rage.tools estimate low` |
| `0x59419E5A4F5129FB` | `0x03E860C0` | `_GET_JURISDICTION_AT_COORDS` | `v3->u32` | `0x1456F4350` | `rage.tools exe-ghidra-medium` |
| `0xFB7FCD582A0EF376` | `0x03E86180` | `_GET_JURISDICTION_ENTRY` | `i32,i32,i32->v3` | `0x1420A1790` | `rage.tools iter2-medium` |
| `0x0679B1B4C9972BAE` | `0x03E86120` | `_GET_JURISDICTION_ENTRY_COUNT` | `i32,i32->i32` | `0x1420A1820` | `rage.tools iter2-medium` |
| `0xDF23DD34C99FFEF8` | `0x03E861F0` | `_GET_JURISDICTION_OF_PED` | `h->u32` | `0x1420A1780` | `rage.tools exe-behaviour-medium` |
| `0x1526D90058E77B0B` | `0x03E86450` | `_GET_LAW_ALERT_VEHICLE` | `h,u32->h` | `0x143EB0DE0` | `rage.tools estimate low` |
| `0x9AB9EA8A6F0865EC` | `0x03C1AC50` | `_GET_LAW_FACTION_OF_PED` | `h->i32` | `0x145DAA490` | `rage.tools exe-ghidra-consensus-3` |
| `0xF956E9F9C834CCDA` | `0x03E864E0` | `_GET_LAW_PED_THAT_LAST_SAW_PED` | `h,i32,b->h` | `0x143EB0D50` | `rage.tools estimate low` |
| `0x6A19993CF58EAD74` | `0x03C0B800` | `_GET_LIST_ENTRY_OF_FACTION` | `u32,i32,u64->b` | `0x143C2E690` | `rage.tools estimate low` |
| `0x6CD3654A4EA32D06` | `0x03E868C0` | `_GET_NUM_LAW_PURSUERS` | `h->u32` | `0x143EB0CB0` | `rage.tools exe-ghidra-consensus-3` |
| `0x5637C66490F80792` | `0x03C1ACD0` | `_GET_PED_CRIMES_AT_POSITION_BY_FACTION_TYPE` | `h,i32,h,u64->i32` | `0x142082660` | `rage.tools iter2-medium` |
| `0x6FA1A1E83DD2C8BE` | `0x03C1AE40` | `_GET_PED_CRIMES_BY_FACTION_TYPE` | `h,i32,h,u64->i32` | `0x141DCCDE0` | `rage.tools iter2-medium` |
| `0x1B177E3B8759EB29` | `0x03C1AF30` | `_GET_PED_CRIMES_FOR_FACTION` | `h,u32,h,u64->i32` | `0x145DAA150` | `rage.tools iter2-medium` |
| `0x10C356DB91BC37FE` | `0x03E87490` | `_GET_RECOGNITION_BY_LAW_OF_PED_WITH_OUTFIT` | `h,i32,u32,b,b,b->u32` | `0x143EB0150` | `verified-descriptive` |
| `0x13862361F7FDA81F` | `0x03E871C0` | `_GET_RECOGNITION_STATE_FOR_PED_APPEARANCE` | `h,i32,b,b,b->u32` | `0x143EB0310` | `verified-descriptive` |
| `0xB436A07F7A99227E` | `0x03E87270` | `_GET_RECOGNITION_STATE_FOR_PED_IDENTITY` | `h,i32,b,b,b->u32` | `0x143EB02F0` | `rage.tools exe-ghidra-medium` |
| `0x030E16E5AB6D70F9` | `0x03E87320` | `_GET_RECOGNITION_STATE_FOR_PED_VEHICLE` | `h,i32,b,b,b->u32` | `0x143EB02D0` | `rage.tools exe-ghidra-medium` |
| `0x6D33F1CC8C1FB6A6` | `0x03E873D0` | `_GET_RECOGNITION_STATE_FOR_PED_WITH_OUTFIT_BY_LAW` | `h,i32,i32,b,b,b->u32` | `0x143EB0210` | `verified-medium` |
| `0xC89881405AB31556` | `0x03E87550` | `_GET_RECOGNITION_VALUE_FOR_PED_KIT` | `h,i32,i32,b,b,b->f32` | `0x143EB0070` | `verified-medium` |
| `0xB64F9880642AC1D1` | `0x03E87680` | `_GET_RESPONSE_POSITION_OF_INCIDENT` | `i32,u64,b->b` | `0x143EAFCF0` | `rage.tools estimate low` |
| `0xD12B57E626BBC4B2` | `0x03E87EA0` | `_GET_THREAT_STATE_OF_PED` | `h->i32` | `0x143EAF5C0` | `rage.tools exe-ghidra-consensus-3` |
| `0xE206F7AA8E825DD7` | `0x03E87F20` | `_GET_TIME_SINCE_LAST_SEEN_BY_LAW` | `h,i32,b->f32` | `0x145DC3940` | `rage.tools listing-guess` |
| `0xA738577037841648` | `0x03E88250` | `_GET_WANTED_INCIDENT_RADIUS` | `i32->f32` | `0x1420A15D0` | `rage.tools exe-behaviour-medium` |
| `0xCBFBC5628262AF10` | `0x03E882B0` | `_GET_WANTED_INCIDENT_RESPONSE_RADIUS` | `i32,b,b,b->f32` | `0x145DC3930` | `rage.tools exe-ghidra-consensus` |
| `0xCB05E36A4C6A877F` | `0x03E88330` | `_GET_WANTED_INCIDENT_SEARCH_RADIUS` | `i32->f32` | `0x141397360` | `rage.tools exe-behaviour-medium` |
| `0x920A74A242761CEA` | `0x03E88390` | `_GET_WANTED_INCIDENT_TYPE_SEARCH_RADIUS` | `i32,b,b,b->f32` | `0x143EAF470` | `rage.tools exe-behaviour-medium` |
| `0xB26AD661DC03CFB8` | `0x03E88410` | `_GET_WANTED_LAW_INCIDENT_OWNER_THREAD` | `i32,b->i32` | `0x143EAF420` | `rage.tools exe-behaviour-medium` |
| `0x7889750644D82A6E` | `0x03E884E0` | `_GET_WANTED_LAW_INCIDENT_RADIUS_FLAG` | `i32,b->b` | `0x143EAF370` | `rage.tools exe-ghidra-consensus-3` |
| `0xC10B2518DEDEC47C` | `0x03E88B70` | `_GET_WITNESS_INFO_FOR_PED` | `h,u64->` | `0x143EAEF00` | `rage.tools exe-ghidra-consensus-3` |
| `0xE387A5FDBE0D5C96` | `0x0445F740` | `_GIVE_FACTION_NOTORIETY` | `u32,i32->` | `0x144482EA0` | `rage.tools exe-ghidra-consensus-3` |
| `0xAD75FD1766BA5C1D` | `0x03E88D40` | `_HAS_BULLET_IMPACTED_FOUND_BY_LAW` | `h,u32,b->b` | `0x143EAEE00` | `rage.tools exe-ghidra-consensus-3` |
| `0x723168B594433AC4` | `0x03C0D3C0` | `_HAS_ENTITY_CRIMES_FOR_FACTION` | `h,u32,b->b` | `0x145DAACE0` | `rage.tools exe-ghidra-consensus` |
| `0x15FA506FF1BA23FF` | `0x03C1B020` | `_HAS_ENTITY_CRIMES_FOR_FACTION_TYPE` | `h,i32,h,b->b` | `0x140D36890` | `rage.tools iter2-medium` |
| `0xF0A0B942B6F71A39` | `0x03E88F40` | `_HAS_LAW_WANTED_INCIDENT_FOR_PED` | `h,u32->b` | `0x1420A1510` | `rage.tools exe-ghidra-consensus` |
| `0xA63AF79C781BB541` | `0x03E88FC0` | `_HAS_LAW_WANTED_INCIDENT_LOCATION` | `i32,i32->b` | `0x143EAED00` | `rage.tools iter2-medium` |
| `0x2C0DA863D96CBF7C` | `0x03E89090` | `_HAS_PED_RECENT_LAW_DISPATCH_NEARBY` | `h->b` | `0x143EAEC10` | `rage.tools exe-ghidra-consensus-3` |
| `0x075570F6E288FDC5` | `0x03E825E0` | `_IMMEDIATELY_REPORT_INCIDENT` | `i32->` | `0x143EB9680` | `rage.tools iter2-medium` |
| `0x8575899695989DB0` | `0x03E827B0` | `_INSERT_INCIDENT_LOCATION` | `i32,u64->u32` | `0x143EB95A0` | `rage.tools exe-ghidra-adjudicated` |
| `0xDF2317713B018019` | `0x03C1B0A0` | `_IS_ENTITY_IN_ANY_CRIME_AREA_OF_FACTION_TYPE` | `h,i32->b` | `0x145DAA110` | `rage.tools iter2-medium` |
| `0x5AF525F1D06C8F78` | `0x03C1B100` | `_IS_ENTITY_IN_CRIME_AREA_OF_FACTION` | `h,u32->b` | `0x142081F50` | `rage.tools iter2-medium` |
| `0x59C5FD2519E6ADD4` | `0x03C0EAA0` | `_IS_FACTION_OF_TYPE` | `i32,i32->b` | `0x142083A30` | `rage.tools exe-behaviour-medium` |
| `0xB1753F84B3925BEB` | `0x03C1B160` | `_IS_POINT_IN_ANY_CRIME_AREA_OF_FACTION_TYPE` | `v3,i32->b` | `0x140B1FF20` | `rage.tools iter2-medium` |
| `0x81FC72D73621E286` | `0x03C1B1C0` | `_IS_POINT_IN_CRIME_AREA_OF_FACTION` | `v3,u32->b` | `0x143C1BBD0` | `rage.tools iter2-medium` |
| `0xC0B8505228BC3BD6` | `0x04BD2150` | `_IS_REGISTERED_WITH_LAW_INCIDENT` | `h,b->b` | `0x141AACD30` | `rage.tools exe-ghidra-adjudicated` |
| `0xD9B76CBFB7A7D4EB` | `0x04BD2310` | `_IS_SUSPECT_VISIBLE` | `h->b` | `0x144BE6C20` | `rage.tools estimate low` |
| `0x6B0928717A6B6325` | `0x04BD2390` | `_IS_THREATENED` | `h->b` | `0x142144870` | `rage.tools estimate low` |
| `0xC5A271146D698CDF` | `0x04BD2410` | `_IS_TRESPASSING_IN_ANY_AREA` | `h,i32->b` | `0x141523D60` | `rage.tools estimate low` |
| `0x36BEC24606253710` | `0x04BD2490` | `_IS_TRESPASSING_IN_AREA` | `h,i32,i32->b` | `0x144BE6B20` | `rage.tools estimate low` |
| `0xF700889224CEC3F4` | `0x03E8C750` | `_IS_WANTED_BY_FACTION` | `h,u32,b->b` | `0x143E9F8F0` | `rage.tools exe-ghidra-consensus` |
| `0xCF65B110D1B61FD3` | `0x03C1B220` | `_REGISTER_LAW_RECORD_CALLBACK` | `u64->` | `0x143C1BBC0` | `rage.tools estimate low` |
| `0x2979BE146454AA8E` | `0x03C1B270` | `_REGISTER_LAW_RECORD_UPDATE_CALLBACK` | `u64->` | `0x143C1BBB0` | `rage.tools estimate low` |
| `0xAEF2ADBC05DF3388` | `0x03E8F050` | `_REMOVE_INCIDENT_LOCATION` | `i32,i32->b` | `0x143E99F40` | `rage.tools iter2-high` |
| `0x40EE23F48CCDCC65` | `0x03E8F7F0` | `_REQUEST_POLICE_SPAWN_AT_COORDS` | `v3,v3,u32,h,i32,b->b` | `0x143E974A0` | `rage.tools iter2-medium` |
| `0x26641DC33E7A3E2C` | `0x03C1B3A0` | `_RESET_ENTITY_LAW_RECORD_TIMERS_FOR_FACTION` | `h,u32->` | `0x143C1B820` | `rage.tools iter2-medium` |
| `0xE6A54FA37EBEEFF1` | `0x03E8FB70` | `_RESET_WANTED_ESCAPE_TIME` | `i32,b->i32` | `0x143E97220` | `rage.tools exe-behaviour-medium` |
| `0xA3DD97FFE6B3D281` | `0x03C1B400` | `_REVOKE_PED_TIMED_LAW_EXEMPTION` | `h,u32->` | `0x143C1B760` | `rage.tools estimate low` |
| `0xA60F156AFF14261A` | `0x03E900B0` | `_SET_ALLOW_LAW_INCIDENT` | `i32,b->` | `0x143E96E40` | `rage.tools exe-ghidra-consensus-3` |
| `0xC1633965659D7DBA` | `0x03E8FEF0` | `_SET_ALL_PEDS_IGNORE_PED_CRIMES` | `h,b->` | `0x143E96EE0` | `rage.tools iter1-medium` |
| `0xE34DDDDEB5DCE9F9` | `0x03E90100` | `_SET_AMBIENT_LAW_IGNORE_PED` | `h,b->` | `0x143E96DD0` | `rage.tools exe-ghidra-consensus` |
| `0x8A31B74018B9ED44` | `0x03E90290` | `_SET_CRIME_INCIDENT_DISPATCH_ALLOWED` | `i32,b->` | `0x143E96890` | `rage.tools estimate low` |
| `0xC62EB7180D2D9B96` | `0x03E902E0` | `_SET_CRIME_INCIDENT_DISPATCH_ALWAYS` | `i32,b->` | `0x143E96840` | `rage.tools estimate low` |
| `0x4095C5D4D9C37B64` | `0x03E90330` | `_SET_CRIME_INCIDENT_DISPATCH_DELAY` | `i32,f32->` | `0x143E96800` | `rage.tools exe-ghidra-consensus` |
| `0xC728BBA9810D5D01` | `0x03E90380` | `_SET_CRIME_INCIDENT_DISPATCH_FLAGS` | `i32,i32,b,b->` | `0x143E96790` | `rage.tools iter2-medium` |
| `0xAD448C4FA59E71C8` | `0x03C14FE0` | `_SET_ESCALATION_AREA` | `u32,u32->` | `0x143C25990` | `rage.tools r3-medium` |
| `0xFC0CDB7461436D3E` | `0x03C15030` | `_SET_ESCALATION_CHARACTERS` | `u32,u8->` | `0x143C25980` | `rage.tools estimate low` |
| `0x4390F967CB756C77` | `0x03C15080` | `_SET_ESCALATION_TIME` | `u32,i32->` | `0x143C25970` | `rage.tools estimate low` |
| `0xBB220F6518A9D70E` | `0x03C15210` | `_SET_FACTION_STANDING_FOR_ENTITY` | `h,u32,h,u32,b,b,f32,b->` | `0x143C250A0` | `rage.tools iter2-medium` |
| `0x8A9EF83DB9739893` | `0x03E90560` | `_SET_FORCE_LAW_IGNORE_PED` | `h,b->` | `0x143E96510` | `rage.tools estimate low` |
| `0xC6C58556C9D87144` | `0x03C15350` | `_SET_FOUND_FACTION` | `u32->` | `0x143C25070` | `rage.tools iter2-medium` |
| `0xC3939178C5E11AA9` | `0x03C15300` | `_SET_FOUND_FACTION_TIME_CLEARED` | `u32->` | `0x143C25080` | `rage.tools exe-ghidra-consensus-3` |
| `0xF851225DB2846A9D` | `0x03E90880` | `_SET_INCIDENT_LAST_SEEN_COORDS` | `i32,v3->` | `0x143E96290` | `rage.tools exe-behaviour-medium` |
| `0x3C5C1656AED113D2` | `0x03E90A40` | `_SET_LAW_IGNORE_PED` | `h,b->` | `0x143E960E0` | `rage.tools exe-ghidra-consensus-3` |
| `0xD7E57470B7F6F964` | `0x03E90C70` | `_SET_MISSION_DISPATCH_ENABLED` | `i32,b->` | `0x143E95FF0` | `rage.tools estimate low` |
| `0x0E8BD0B87E6522A1` | `0x03E90CC0` | `_SET_MISSION_ENTITY_BEHAVIOUR` | `h,i32->` | `0x143E95F80` | `rage.tools iter1-medium` |
| `0x2353393EF86BDFC2` | `0x03C1B460` | `_SET_PED_TIMED_LAW_EXEMPTION` | `h,u32,f32->` | `0x143C1B680` | `rage.tools estimate low` |
| `0xA5A37B524A8B714E` | `0x03C1B4C0` | `_SET_RECOGNITION_FOR_PED` | `h,u32,h,b,b->` | `0x143C1B600` | `rage.tools iter2-medium` |
| `0x83959D5574D7F0BE` | `0x03E917C0` | `_SET_USE_DISPATCH_RESPONSE` | `i32,b->` | `0x143E95740` | `rage.tools estimate low` |
| `0xC359E06DA2A87B62` | `0x03E919B0` | `_SET_WANTED_AI_COMBAT_INFO` | `i32,u32->` | `0x143E955C0` | `rage.tools r1-medium` |
| `0xFF6F18C5F9E9CDA0` | `0x03E91A50` | `_SET_WANTED_ALERTED` | `i32->` | `0x143E95560` | `rage.tools estimate low` |
| `0xC2F0F59F0FE34DE2` | `0x03E91A00` | `_SET_WANTED_ALERT_SUPPRESSION_BLOCKED` | `i32,b->` | `0x143E95590` | `rage.tools estimate low` |
| `0x21BDB85D84375015` | `0x03E91B00` | `_SET_WANTED_CHASE_ENABLED` | `i32,b->` | `0x143E954E0` | `rage.tools estimate low` |
| `0xDE3A98CC00C0AD3D` | `0x03E91BD0` | `_SET_WANTED_DISPATCH_RESPONSE_FLAG` | `i32,b->` | `0x143E953F0` | `rage.tools estimate low` |
| `0xD92913E9176047D0` | `0x03E91C20` | `_SET_WANTED_DISPATCH_SEARCH_ENABLED` | `i32,b->` | `0x143E953C0` | `rage.tools estimate low` |
| `0x701688175A848643` | `0x03CD8C60` | `_SET_WANTED_RESPONSE_MODE` | `i32->` | `0x143CDC730` | `rage.tools estimate low` |
| `0x6F76FDF36D014BBC` | `0x03E922E0` | `_SHOULD_LAW_SEARCH_POSITION` | `h,v3,b,b->b` | `0x140ECC100` | `rage.tools exe-ghidra-medium` |
| `0xD8FBD72A131C3CB4` | `0x03E92770` | `_SUPPRESS_LAW_DETECTION_FOR_PED` | `h,b->` | `0x143E94EE0` | `rage.tools iter1-medium` |
| `0x9DB8A12CF2B48817` | `0x04BDC6F0` | `_TRY_ADD_ENTITY_TO_GUARD_ZONE` | `i32,h->b` | `0x144BDDCD0` | `rage.tools exe-ghidra-consensus-3` |
| `0xC97EB5637561E5B9` | `0x03C1B540` | `_UNREGISTER_LAW_RECORD_CALLBACK` | `u64->` | `0x143C1B5F0` | `rage.tools estimate low` |
| `0x931FB9A64F52A3C5` | `0x03C1B590` | `_UNREGISTER_LAW_RECORD_UPDATE_CALLBACK` | `u64->` | `0x143C1B5E0` | `rage.tools estimate low` |

### `PERSCHAR` (107 Newly Verified -> 107/107 = 100.0%)

| Hash | RVA | Name | Verified Sig | `impl_va` | Prior Confidence |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `0xC6A930DA49A1808C` | `0x04BC6700` | `_ALLOW_PERSCHAR_AMBIENT_CONTROL` | `h->` | `0x145E8F5A0` | `rage.tools exe-ghidra-consensus-3` |
| `0xE0D39E36D16A8557` | `0x04BC6760` | `_ALLOW_PERSCHAR_GLOBAL_SPAWNING` | `->` | `0x144BEF700` | `rage.tools iter2-medium` |
| `0x22C463A247D0F0B6` | `0x04BC67A0` | `_ALLOW_PERSCHAR_SPAWN` | `u32->` | `0x144BEF6D0` | `rage.tools exe-ghidra-consensus-3` |
| `0xBF1073DBCB86FCB9` | `0x04BC67F0` | `_ALLOW_PERSCHAR_STREAMING` | `u32->` | `0x144BEF6A0` | `rage.tools exe-ghidra-consensus-3` |
| `0x21705E64B07E152E` | `0x04BC6840` | `_ALLOW_PERSISTENT_CHARACTER_SPAWN` | `h->` | `0x14589D4B0` | `rage.tools iter2-medium` |
| `0xCFA7227120B4BF6D` | `0x04BC7490` | `_CAN_PERSCHAR_OWNERSHIP_BE_CLAIMED` | `h,u8->b` | `0x142145D90` | `rage.tools exe-behaviour-medium` |
| `0xE57D5A7C8314EA1C` | `0x0445C610` | `_CLAIM_FORCED_EVENT_PERSCHAR` | `i32,h,b,b,b->` | `0x144488100` | `rage.tools estimate low` |
| `0x2D409706ACA59955` | `0x04BC8720` | `_CLEAR_PERSCHAR_OUTFIT` | `i32,i32->` | `0x145884700` | `verified-high` |
| `0x9A7C26AEB0891C98` | `0x04BC9120` | `_CREATE_PERSISTENT_CHARACTER` | `u32->h` | `0x1458F67F0` | `rage.tools listing-guess` |
| `0xBC7A23E46395D471` | `0x03E83A50` | `_DECREASE_PERSCHAR_DIRT_LEVELS` | `u32,i32->b` | `0x143EB66E0` | `verified-high` |
| `0xB2A0083F03883A4B` | `0x04BC92D0` | `_DELETE_PERSCHAR` | `h->` | `0x144BED4B0` | `rage.tools listing-guess` |
| `0x1A5345CF00FBC741` | `0x04BC95A0` | `_DISABLE_INDEXED_PERSISTENT_CHARACTER` | `i32,u32->` | `0x144BED1D0` | `rage.tools exe-ghidra-medium` |
| `0x06270AD55E098FD2` | `0x04BC96D0` | `_DISABLE_PERSISTENT_CHARACTER` | `u32->` | `0x144BED0F0` | `rage.tools exe-behaviour-medium` |
| `0x99AD1AF85893C271` | `0x03E83E10` | `_DOES_PERSCHAR_MATCH_OUTFIT_CONDITION` | `i32,i32->b` | `0x143EB6240` | `verified-descriptive` |
| `0xB92BEDE7C6CCDCA1` | `0x03E83E70` | `_DOES_PERSCHAR_RECORD_HAVE_FLAG` | `u32->b` | `0x143EB6230` | `rage.tools estimate low` |
| `0x9AD9ECF1F2C77EED` | `0x04BC98A0` | `_DOES_THREAD_OWN_PERSCHAR` | `h,i32,u8->b` | `0x141310340` | `rage.tools exe-behaviour-medium` |
| `0x3E8F3BB39AFBBFDF` | `0x04BC9B00` | `_ENABLE_INDEXED_PERSISTENT_CHARACTER` | `i32,u32->` | `0x144BECB80` | `rage.tools exe-ghidra-medium` |
| `0x3329A2F9532FE6AC` | `0x04BC9B50` | `_ENABLE_PERSISTENT_CHARACTER` | `u32->` | `0x144BECB50` | `rage.tools exe-behaviour-medium` |
| `0x1C1C58030AAA1665` | `0x03E83FA0` | `_EVOLVE_PERSCHAR_DIRT_LEVELS` | `u32,i32,i32->b` | `0x143EB60B0` | `verified-medium` |
| `0x093C2D7884DFB077` | `0x04BC9DC0` | `_FLAG_PERSCHAR_FOR_DESPAWN` | `h->` | `0x144BEC9A0` | `rage.tools exe-ghidra-medium` |
| `0x88668B8DF3523C56` | `0x04BCA310` | `_FORCE_SPAWN_PERSCHAR` | `h->h` | `0x1416C3EC0` | `rage.tools listing-guess` |
| `0x6938061DC7C7076C` | `0x04BCA2A0` | `_FORCE_SPAWN_PERSCHAR_ASYNC` | `h,u64,i32->u64` | `0x144BEC250` | `rage.tools exe-behaviour-medium` |
| `0xFC813BA1F986431C` | `0x04BCA380` | `_FREE_PERSCHAR_VEHICLE` | `u32->` | `0x144BEC220` | `rage.tools exe-ghidra-consensus` |
| `0x191BF9A5317725A0` | `0x03E848E0` | `_GET_ACTIVE_PERSCHAR_OUTFIT_HASH` | `u32,b->u32` | `0x143EB3750` | `verified-medium` |
| `0x0E21C2761D0FB0EB` | `0x03E85A00` | `_GET_HANDLE_OF_PERSCHAR_OUTFIT` | `u32,u32->u32` | `0x143EB1980` | `verified-medium` |
| `0xC50B713D7C403882` | `0x04BCB870` | `_GET_OWNING_THREAD_OF_PERSCHAR` | `h,u64,u64->b` | `0x141310390` | `rage.tools exe-behaviour-medium` |
| `0xDECA532CA1D5FD7E` | `0x04BCE250` | `_GET_PERSCHARS_IN_ITEMSET` | `i32->` | `0x144BE92E0` | `rage.tools exe-behaviour-medium` |
| `0xDA5A36CE85898F68` | `0x04BCDD30` | `_GET_PERSCHAR_DISPLAY_NAME` | `u32->u64` | `0x144BE9490` | `rage.tools exe-ghidra-medium` |
| `0xC2AFEF69CD5E1C47` | `0x04BCDD80` | `_GET_PERSCHAR_INDEX_FROM_PED_INDEX` | `h->h` | `0x1406AFCB0` | `verified-medium` |
| `0xE14D40F7F7B2B95D` | `0x04BCDE10` | `_GET_PERSCHAR_INFO_HASH` | `h->i32` | `0x142145360` | `verified-medium` |
| `0x48DD2B067C5F1F11` | `0x04BCDE70` | `_GET_PERSCHAR_LAST_HEADING` | `h->f32` | `0x144BE9450` | `rage.tools iter2-medium` |
| `0x3879AA499D7513C7` | `0x04BCDEE0` | `_GET_PERSCHAR_LOCALIZED_NAME` | `u32->u64` | `0x144BE9430` | `rage.tools exe-ghidra-medium` |
| `0x39FE8C2E5FF208F9` | `0x04BCDF30` | `_GET_PERSCHAR_MODEL_NAME` | `u32->u64` | `0x145887170` | `rage.tools listing-guess` |
| `0x45651669594B90BA` | `0x04BCDF80` | `_GET_PERSCHAR_NAME` | `i32->i32` | `0x145E8F210` | `rage.tools exe-behaviour-medium` |
| `0x8213FCAC2369AA2B` | `0x04BCDFE0` | `_GET_PERSCHAR_OUTFIT` | `u32->i32` | `0x144BE9410` | `verified-medium` |
| `0x9351E011CE38F58E` | `0x04BCE040` | `_GET_PERSCHAR_PED_INDEX` | `h->h` | `0x140445590` | `rage.tools listing-guess` |
| `0x637CD35DA1190333` | `0x04BCE0B0` | `_GET_PERSCHAR_POSITION` | `h->v3` | `0x145E8F1C0` | `rage.tools exe-behaviour-medium` |
| `0x71BFC8A6314BF498` | `0x04BCE120` | `_GET_PERSCHAR_SCHEDULE` | `i32->i32` | `0x1421452E0` | `rage.tools exe-behaviour` |
| `0x383FE10E9DA2DA5C` | `0x04BCE180` | `_GET_PERSCHAR_TYPE` | `i32->i32` | `0x144BE93F0` | `rage.tools exe-ghidra-consensus-3` |
| `0x082EBA7007218EAB` | `0x04BCE1E0` | `_GET_PERSCHAR_VEHICLE` | `h->h` | `0x144BE9380` | `rage.tools exe-behaviour-medium` |
| `0x7F8ADB0301DBABC2` | `0x03E86D40` | `_GET_PLAYER_PERSCHAR_DIRT_INFO_FOR_ZONE` | `u32,u32,u64->b` | `0x143EB0680` | `rage.tools r1-high` |
| `0xD3772573BB676DDD` | `0x03E86DA0` | `_GET_PLAYER_PERSCHAR_DIRT_INTENSITY` | `i32->f32` | `0x143EB0670` | `verified-high` |
| `0xB6A912351184D06A` | `0x03E86E00` | `_GET_PLAYER_PERSCHAR_INCLUDED_KIT` | `u32,u64,u64,u64->b` | `0x143EB0600` | `rage.tools estimate low` |
| `0xCAD84A37FF790367` | `0x045015F0` | `_GET_PRESET_MODELS_WITH_ALL_TAGS` | `u64,u64->` | `0x144516A90` | `rage.tools iter2-medium` |
| `0x50D6F38557EDF141` | `0x04BCE5F0` | `_GET_SCHEDULE_ACTIVE_OF_PERSCHAR` | `h->b` | `0x144BE8FF0` | `rage.tools exe-ghidra-consensus` |
| `0x36D5CFBB96879B6A` | `0x04BCE6D0` | `_GET_SCHEDULE_CURRENT_ENTRY_OF_PERSCHAR` | `h->i32` | `0x144BE8F80` | `rage.tools exe-behaviour-medium` |
| `0x11246020E3745561` | `0x04BCE730` | `_GET_SCHEDULE_ENTRY_IS_SCENARIO_OF_PERSCHAR` | `h,i32->b` | `0x144BE8F10` | `rage.tools exe-ghidra-consensus` |
| `0x55F1D23C9ED49CB5` | `0x04BCE790` | `_GET_SCHEDULE_ENTRY_POSITION_OF_PERSCHAR` | `h,i32->v3` | `0x144BE8DF0` | `rage.tools exe-behaviour-medium` |
| `0x941D764977A4B9B6` | `0x04BCF330` | `_IS_ALIVE_PERSISTENT_CHARACTER` | `u32->b` | `0x144BE84C0` | `rage.tools exe-ghidra-consensus-3` |
| `0xDC5C6EEADB8B5D41` | `0x04BCF390` | `_IS_ALLOWED_PERSISTENT_CHARACTER` | `i32->b` | `0x144BE84A0` | `rage.tools exe-ghidra-consensus-3` |
| `0x388DC74CB5038D77` | `0x04BCF3F0` | `_IS_AMBIENT_CHARACTER_SPAWNED` | `h->b` | `0x144BE8430` | `rage.tools exe-ghidra-medium` |
| `0x948B09AA2AC2853C` | `0x04BCF740` | `_IS_ENABLED_PERSISTENT_CHARACTER` | `i32->b` | `0x1421450B0` | `rage.tools exe-behaviour-medium` |
| `0x7A514E53A338357C` | `0x03E8C230` | `_IS_PERSCHAR_TIMESTAMP_VALID` | `i32,u64,u64->b` | `0x143EA0220` | `rage.tools exe-behaviour-medium` |
| `0x59F8BD2814674C73` | `0x04BD1E10` | `_IS_PERSISTENT_CHARACTER_DEAD` | `h->b` | `0x145E8F070` | `rage.tools listing-guess` |
| `0xCD0642905E055F22` | `0x04BD1E70` | `_IS_PERSISTENT_CHARACTER_ENTITY_READY` | `u32->b` | `0x144BE6D70` | `rage.tools estimate low` |
| `0x39740738427EBD93` | `0x04BD1F30` | `_IS_PERSISTENT_CHARACTER_PERMANENTLY_DEAD` | `h->b` | `0x144BE6D00` | `rage.tools r1-high` |
| `0x16DF3E8BC4D96160` | `0x04BD1ED0` | `_IS_PERSISTENT_CHARACTER_PERMANENTLY_DEAD_BY_HASH` | `u32->b` | `0x144BE6D40` | `rage.tools r1-high` |
| `0x6ECCAA0C7FF20C03` | `0x04BD1F90` | `_IS_PERSISTENT_CHARACTER_VALID` | `h->b` | `0x1421448C0` | `rage.tools listing-guess` |
| `0x89D1EBF498A64119` | `0x04BD2B40` | `_OVERRIDE_PERSCHAR_AMBIENT_CONTROL` | `h->` | `0x1457EFDD0` | `rage.tools iter2-medium` |
| `0xF1F46645103A3998` | `0x04BD2BA0` | `_PAUSE_ALL_PERSCHAR_SPAWNING` | `->` | `0x144BE67B0` | `rage.tools iter2-medium` |
| `0x42C4796C12979D28` | `0x04BD2BE0` | `_PAUSE_PERSCHAR_SPAWN` | `u32->` | `0x144BE6780` | `rage.tools iter2-medium` |
| `0x5B6ECB8753541626` | `0x04BD2C30` | `_PAUSE_PERSCHAR_STREAMING` | `u32->` | `0x144BE6750` | `rage.tools r1-medium` |
| `0x418F643703392472` | `0x04BD2C80` | `_PAUSE_PERSISTENT_CHARACTER_SPAWN` | `h->` | `0x144BE6710` | `rage.tools iter2-medium` |
| `0xFDDFBFA4BF97F79E` | `0x04BD33C0` | `_PERSCHAR_FREEZE_SCHEDULE` | `h->` | `0x14594AFF0` | `rage.tools iter2-medium` |
| `0x2C6092785D4E7007` | `0x04BD3420` | `_PERSCHAR_UNFREEZE_SCHEDULE` | `h->` | `0x144BE6080` | `rage.tools iter2-medium` |
| `0xCFF4391AEED220A9` | `0x04BD3B00` | `_QUERY_PERSCHAR_INDEX_FROM_HASH` | `u32->h` | `0x144BE5C70` | `verified-medium` |
| `0x01668BE528FB3042` | `0x03E8EBD0` | `_REGISTER_PERSCHAR_OUTFIT_CHANGED_CALLBACK` | `u64->` | `0x1459497C0` | `rage.tools iter2-medium` |
| `0xB31A695CA55825E5` | `0x03E8EC80` | `_REGISTER_PERSCHAR_OUTFIT_ITEMS_CHANGED_CALLBACK` | `u64->` | `0x1459495F0` | `rage.tools iter2-medium` |
| `0x56F4844DF08DFD65` | `0x04BD3D00` | `_RELEASE_PERSCHAR_OWNERSHIP` | `h,i32,u8,i32,u8->b` | `0x145750B40` | `rage.tools exe-behaviour-medium` |
| `0xD3D194E53D8A2876` | `0x04BD5220` | `_RESET_PERSCHAR_DEAD_STATE` | `h->` | `0x144BE4300` | `rage.tools exe-ghidra-consensus` |
| `0xB97DFBC724BFCF47` | `0x03E8F8B0` | `_RESET_PERSCHAR_DIRT` | `u32->` | `0x143E97490` | `rage.tools exe-behaviour-medium` |
| `0x0AAD7B58C8BA092A` | `0x04BD5280` | `_RESET_PERSCHAR_FOR_RESPAWN` | `u32->` | `0x144BE42F0` | `rage.tools iter1-medium` |
| `0xF7502F4A60B3D0A0` | `0x04BD52D0` | `_RESET_PERSCHAR_GROUP` | `u32->` | `0x144BE42E0` | `rage.tools exe-ghidra-consensus-3` |
| `0x26786801348803FD` | `0x04BD5320` | `_RESET_PERSCHAR_POOL` | `->` | `0x144BE42D0` | `rage.tools exe-ghidra-consensus-3` |
| `0x2EE5142344976F73` | `0x04BD5360` | `_RESET_PERSCHAR_ROUTINE_STATE` | `h->` | `0x1458DA3B0` | `rage.tools exe-ghidra-consensus` |
| `0x6D32BF9374BBD8C5` | `0x04BD53C0` | `_RESET_PERSCHAR_SCHEDULE` | `u32->` | `0x144BE42B0` | `rage.tools listing-guess` |
| `0x4A36708A59FA5270` | `0x03E8FA80` | `_RESET_SPECIFIC_PERSCHAR_DIRT_ZONES` | `u32,u64->` | `0x143E97300` | `rage.tools exe-behaviour-medium` |
| `0x1BEBB141206D576B` | `0x03E8FA30` | `_RESET_SPECIFIC_PERSCHAR_DIRT_ZONE_BY_HASH` | `u32,u32->` | `0x143E97430` | `rage.tools exe-ghidra-medium` |
| `0xA70D7ED4A603BE28` | `0x03E8FB10` | `_RESET_STORED_PERSCHAR_OUTFIT` | `u32,u32,u64->b` | `0x143E97280` | `verified-medium` |
| `0x8023FCE99CE32D28` | `0x04BD55B0` | `_RETASK_PERSISTENT_CHARACTER` | `h->` | `0x144BE3F70` | `rage.tools listing-guess` |
| `0x687EADEAB6573D32` | `0x04BD56F0` | `_REVIVE_PERSCHAR` | `h->b` | `0x144BE3E70` | `rage.tools listing-guess` |
| `0xB776F68AB1521E6B` | `0x04461C60` | `_SAVEGAME_AWAIT_PERSCHAR` | `i32,i32,u64,i32->u64` | `0x14447F0E0` | `rage.tools exe-ghidra-medium` |
| `0x81AEDAEBE1CCA948` | `0x04461CC0` | `_SAVEGAME_HAS_PERSCHAR_LOADED` | `i32->b` | `0x145944C10` | `rage.tools exe-ghidra-medium` |
| `0x6616897E9C93C20C` | `0x04461E20` | `_SAVEGAME_WAIT_FOR_PLAYER_PERSCHAR` | `i32,u64,i32->u64` | `0x14447F090` | `rage.tools exe-ghidra-medium` |
| `0xD6F4C201E1AFE58E` | `0x03E8FDA0` | `_SET_ACTIVE_PERSCHAR_OUTFIT_HASH` | `i32,u32,b->` | `0x143E96F60` | `verified-high` |
| `0xBCDD1890C94DD6E5` | `0x03E90780` | `_SET_HANDLE_OF_PERSCHAR_OUTFIT` | `u32,i32,u32->b` | `0x143E96300` | `rage.tools exe-behaviour-medium` |
| `0x74F8B4CEE63F4C87` | `0x04BDACD0` | `_SET_PERSCHAR_CAN_BE_KILLED` | `u32,b->` | `0x144BDFC80` | `rage.tools exe-ghidra-consensus` |
| `0x28F4896160DE2579` | `0x04BDAD20` | `_SET_PERSCHAR_COORDS` | `h,h->` | `0x144BDFC10` | `rage.tools exe-ghidra-consensus` |
| `0x98EC55ADF4C56654` | `0x04BDAD90` | `_SET_PERSCHAR_DEAD` | `h->` | `0x144BDFBD0` | `rage.tools iter2-medium` |
| `0x8F569CB89CA9B778` | `0x03E90E90` | `_SET_PERSCHAR_DIRT_INTENSITY` | `i32,f32->` | `0x143E95DC0` | `verified-high` |
| `0x5599F0AA2537F0C7` | `0x03E90EE0` | `_SET_PERSCHAR_DIRT_ZONE_LEVEL` | `u32,u32,f32->` | `0x143E95DB0` | `verified-medium` |
| `0xB5A5A173743AAAFC` | `0x04BDADF0` | `_SET_PERSCHAR_MODEL` | `u32,u64->` | `0x144BDFB80` | `rage.tools exe-behaviour-medium` |
| `0x12E2F421D207632D` | `0x04BDAE40` | `_SET_PERSCHAR_OUTFIT` | `u32,u32->` | `0x144BDFAD0` | `verified-medium` |
| `0xA21A9B863500F9D0` | `0x04BDAEE0` | `_SET_PERSCHAR_PERMANENTLY_DEAD` | `h->` | `0x144BDFA60` | `rage.tools iter2-medium` |
| `0x4B39FA852F2923A8` | `0x04BDAE90` | `_SET_PERSCHAR_PERMANENTLY_DEAD_BY_HASH` | `u32->` | `0x144BDFAA0` | `rage.tools iter2-medium` |
| `0x15D53BB6A6385290` | `0x04BDAF40` | `_SET_PERSCHAR_POSITION` | `h,v3->` | `0x141843D60` | `rage.tools exe-behaviour-medium` |
| `0x33D253FD995F1CE2` | `0x04507090` | `_SET_PERSCHAR_RELATIONSHIP_SCORE` | `u32,i32->` | `0x144511A70` | `rage.tools estimate low` |
| `0x513A2986E7829A0C` | `0x04BDAFB0` | `_SET_PERSCHAR_SCHEDULE` | `u32,i32->` | `0x145A2EC90` | `rage.tools listing-guess` |
| `0x6878AF0098D7DBAE` | `0x04BDB000` | `_SET_PERSCHAR_SCRIPT_SCHEDULE_SET` | `u32,u32->` | `0x145926120` | `rage.tools exe-ghidra-medium` |
| `0xF390851D9963DA7B` | `0x04BDB0A0` | `_SET_PERSCHAR_VEHICLE` | `h,h->` | `0x144BDF9C0` | `rage.tools exe-behaviour-medium` |
| `0xB8BE88D853EF6F30` | `0x04BDB050` | `_SET_PERSCHAR_VEHICLE_MODEL` | `i32,u64->` | `0x144BDFA10` | `rage.tools exe-behaviour-medium` |
| `0x5DEA1F1A979DE4FB` | `0x03E91590` | `_SET_SAVED_PERSCHAR_OUTFIT_SOURCE` | `u32,u32,i32->` | `0x143E958F0` | `verified-medium` |
| `0xF33E27C8D1F03DC0` | `0x03E915E0` | `_SET_SAVED_PERSCHAR_OUTFIT_TYPE` | `u32,u32,i32->` | `0x143E958E0` | `verified-high` |
| `0x1EACA8EBBB21066A` | `0x04BDBFC0` | `_SHOULD_PERSCHAR_USE_SCHEDULE` | `u32,u32->b` | `0x144BDE9B0` | `rage.tools exe-ghidra-consensus` |
| `0xB21EAEECFFE1B337` | `0x03E92970` | `_TRIGGER_PERSCHAR_MAKEUP_DEGRADATION` | `u32,i32->` | `0x143E94D50` | `rage.tools iter2-medium` |
| `0x57C323B6CFB9608F` | `0x04BDC750` | `_TRY_TO_CLAIM_PERSCHAR_OWNERSHIP` | `h,i32,u8->b` | `0x144BDDBD0` | `rage.tools exe-behaviour-medium` |
| `0x6432F9AB2B49EBE8` | `0x04BDCC80` | `_UPDATE_PERSCHAR_FROM_PED` | `h->` | `0x1459D8980` | `rage.tools exe-ghidra-consensus-3` |

### `ITEMDATABASE` (85 Newly Verified -> 85/85 = 100.0%)

| Hash | RVA | Name | Verified Sig | `impl_va` | Prior Confidence |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `0x0307BB72CAD44418` | `0x03E8CB50` | `ITEMDATABASE_FILLOUT_ACQUIRE_COST` | `i32,u64,i32->b` | `0x143E9EE30` | `rage.tools exe-behaviour+list-medium` |
| `0x82CBE33BD59EF411` | `0x03E8CE50` | `ITEMDATABASE_FILLOUT_ITEM_BY_NAME` | `u32,u64,i32->b` | `0x141D1D9F0` | `rage.tools hash-proven` |
| `0xD802E54030D2C9F2` | `0x03E8CDF0` | `ITEMDATABASE_FILLOUT_ITEM_EFFECT_ID_INFO` | `u32,u64,i32->b` | `0x14194E730` | `corroborated` |
| `0x4023EC4D016F5443` | `0x03E8CF10` | `ITEMDATABASE_FILLOUT_ITEM_INFO` | `u32,u64,i32->b` | `0x1420A0750` | `verified-medium` |
| `0xC05BDDEBB318ACDF` | `0x03E8DF10` | `ITEMDATABASE_IS_BUYABLE_AWARD_VALID` | `i32,u32->b` | `0x1419A2FB0` | `corroborated` |
| `0xC2FB115B1654CE7E` | `0x04A82540` | `_GET_CONTENT_ITEM_FLAGS` | `h->u32` | `0x14213D020` | `rage.tools iter2-medium` |
| `0xCF9E785D13044A44` | `0x04A834A0` | `_GET_INSTANCE_GUID` | `i32->h` | `0x144AB21E0` | `rage.tools iter2-medium` |
| `0x2C6B60F41C27E554` | `0x04A83450` | `_GET_INSTANCE_GUID_FROM_KEY` | `i32->h` | `0x144AB2230` | `rage.tools estimate low` |
| `0xAE754FE0CAE78C11` | `0x04A836C0` | `_GET_INSTANCE_ITEMS` | `->u64` | `0x14213CB00` | `rage.tools iter2-medium` |
| `0xD5EB6B16E95E5493` | `0x04A834F0` | `_GET_INSTANCE_ITEM_DATABASE_KEY` | `i32->u32` | `0x144AB2190` | `rage.tools estimate low` |
| `0x15A1B2441A62C3A7` | `0x04A83580` | `_GET_INSTANCE_ITEM_HASH` | `i32->u32` | `0x144AB1FE0` | `rage.tools estimate low` |
| `0xAABEA727DE03C1ED` | `0x04A83540` | `_GET_INSTANCE_ITEM_HAS_SPAWN_POINT` | `i32->b` | `0x144AB2020` | `rage.tools estimate low` |
| `0xC61CC6A37AB3C49F` | `0x04A835C0` | `_GET_INSTANCE_ITEM_STATUS` | `i32->i32` | `0x144AB1FA0` | `rage.tools estimate low` |
| `0xD9BCAEDBF52DD574` | `0x04A83600` | `_GET_INSTANCE_ITEM_VISIBLE` | `i32->b` | `0x144AB1F60` | `rage.tools estimate low` |
| `0x84DF289BC5755C43` | `0x04A83C50` | `_GET_ITEM_CATEGORY` | `u32->i32` | `0x145E8C010` | `rage.tools estimate low` |
| `0xE3D22B2FE484F784` | `0x04A83CB0` | `_GET_ITEM_PARENT_KEY` | `u32->i32` | `0x144AB16D0` | `rage.tools estimate low` |
| `0x0681EF3CF8D7BDD6` | `0x04A84670` | `_GET_MODEL_ITEMS` | `u64,u64->` | `0x144AAF920` | `rage.tools estimate low` |
| `0x4FB74118B6329EAD` | `0x04A84620` | `_GET_MODEL_ITEM_KEYS` | `u64,u64->` | `0x144AAFC20` | `rage.tools estimate low` |
| `0xC2CD1FDE5F355294` | `0x04A846C0` | `_GET_MODEL_PART_OFFSET` | `u64,i32->struct(24B)` | `0x144AAF910` | `rage.tools estimate low` |
| `0x464CBA94B8F82BF2` | `0x04A84730` | `_GET_MODEL_PART_SCALE` | `u64->f32` | `0x144AAF900` | `rage.tools estimate low` |
| `0x2A34841C4E7BC6BE` | `0x04A84790` | `_GET_MODIFICATION_ITEM_LIST` | `u32->h` | `0x144AAF800` | `rage.tools estimate low` |
| `0x8C34ACCDBCC0A7F5` | `0x04A84850` | `_GET_MODIFIER_ITEM_KEYS` | `u32,u64->b` | `0x144AAF4A0` | `rage.tools iter2-medium` |
| `0x505F442D9B201ACE` | `0x04A84980` | `_GET_MODIFIER_TAGS` | `u32,u64->b` | `0x144AAEEF0` | `rage.tools iter2-medium` |
| `0xA88BD51A7A9006D3` | `0x03E8C930` | `_ITEMDATABASE_CAN_EQUIP_ITEM_ON_CATEGORY` | `i32,u32,u32,u32->b` | `0x143E9F890` | `rage.tools listing-guess` |
| `0x65186BF78E105866` | `0x03E8C990` | `_ITEMDATABASE_CREATE_ITEM_COLLECTION` | `struct(48B),u64,u8,u64,i32,i32->i32` | `0x143E9F360` | `rage.tools listing-guess` |
| `0x3B4847F6025E2FB2` | `0x03E8CA20` | `_ITEMDATABASE_DOES_ITEM_HAVE_ANY_TAG` | `i32,h,u64,i32->b` | `0x143E9F2F0` | `rage.tools exe-behaviour` |
| `0xA52A97A900A04A9F` | `0x03E8CA90` | `_ITEMDATABASE_DOES_ITEM_HAVE_TAG` | `u32,u32,u32->b` | `0x143E9F290` | `rage.tools listing-guess` |
| `0xD60FBEFE15804600` | `0x03E8CAF0` | `_ITEMDATABASE_DOES_PRICE_MODIFIER_APPLY` | `u32,i32,i32->b` | `0x145867BA0` | `rage.tools exe-ghidra-medium` |
| `0x229BB694EDE2DFFA` | `0x03E8CBB0` | `_ITEMDATABASE_FILLOUT_AWARD_ITEM_INFO` | `u32,i32,u64,i32->b` | `0x143E9EDC0` | `verified-medium` |
| `0x35D6BF6472FD66B7` | `0x03E8CC10` | `_ITEMDATABASE_FILLOUT_AWARD_UNLOCK_FLAG` | `u32,i32,u64,i32->b` | `0x1420A07A0` | `rage.tools listing-guess` |
| `0xC8D72D9C8B3C4EF6` | `0x03E8CC70` | `_ITEMDATABASE_FILLOUT_BUNDLE_UI_DATA` | `u32,u64,i32->const(1)` | `0x143E9EAF0` | `rage.tools listing-guess` |
| `0x8985F65D4AD1DF09` | `0x03E8CCD0` | `_ITEMDATABASE_FILLOUT_BUY_AWARD_ACQUIRE_COSTS` | `u32,u64,i32->b` | `0x143E9E6A0` | `rage.tools listing-guess` |
| `0x3ACEE1955E2D7A53` | `0x03E8CD30` | `_ITEMDATABASE_FILLOUT_BUY_AWARD_PRICE_MODIFIERS` | `u32,u64,i32->b` | `0x145DC3640` | `rage.tools exe-ghidra-medium` |
| `0x319E2840072F6107` | `0x03E8CD90` | `_ITEMDATABASE_FILLOUT_BUY_AWARD_UI_DATA` | `u32,u64,i32->b` | `0x143E9E3B0` | `rage.tools listing-guess` |
| `0x23AA44196C86419F` | `0x03E8CEB0` | `_ITEMDATABASE_FILLOUT_ITEM_EFFECT_IDS` | `u32,u64,i32->b` | `0x143E9DE50` | `rage.tools listing-guess` |
| `0x2398539F4790833D` | `0x03E8CF70` | `_ITEMDATABASE_FILLOUT_UI_DATA` | `u32,u64,i32->const(1)` | `0x141A87A70` | `rage.tools listing-guess` |
| `0x6D2FBEBBFE02252C` | `0x03E8D040` | `_ITEMDATABASE_GET_ACQUIRE_COSTS_COUNT` | `i32,u32->u32` | `0x1420A0680` | `rage.tools listing-guess` |
| `0x985DA88A988D57C3` | `0x03E8CFD0` | `_ITEMDATABASE_GET_ACQUIRE_COST_BY_INDEX` | `u32,i32,u64,i32,i32->b` | `0x141906B70` | `rage.tools exe-ghidra-medium` |
| `0x47B8464CA68E127D` | `0x03E8D1C0` | `_ITEMDATABASE_GET_AWARD_ITEMS` | `u32,u64,i32->b` | `0x141CEB8F0` | `rage.tools exe-ghidra-consensus-3` |
| `0x86A6E89EC0556D75` | `0x03E8D0A0` | `_ITEMDATABASE_GET_AWARD_ITEM_COUNT` | `u32,i32->u32` | `0x143E9DE20` | `rage.tools exe-ghidra-medium` |
| `0x8F4C0D000EAB7E44` | `0x03E8D100` | `_ITEMDATABASE_GET_AWARD_POOL_ITEM_AT_INDEX` | `u32,i32,i32->i32` | `0x1420A0710` | `rage.tools exe-ghidra-consensus-3` |
| `0xCBAAABFE40F0766F` | `0x03E8D160` | `_ITEMDATABASE_GET_AWARD_POOL_ITEM_COUNT` | `u32,i32->u32` | `0x1416265C0` | `rage.tools exe-ghidra-consensus-3` |
| `0x5C7B18AA17E2FC87` | `0x03E8D220` | `_ITEMDATABASE_GET_AWARD_PRICE_MODIFIERS` | `u32,u64,i32->b` | `0x143E9DDF0` | `rage.tools exe-ghidra-medium` |
| `0x386C7DC8B7DD631F` | `0x03E8D280` | `_ITEMDATABASE_GET_AWARD_UNLOCK_FLAG_COUNT` | `i32,u32->u32` | `0x145DC3610` | `rage.tools listing-guess` |
| `0x96D4162485CA58D5` | `0x03E8D340` | `_ITEMDATABASE_GET_BUNDLE_ACQUIRE_COSTS_COUNT` | `i32,u32->u32` | `0x143E9DAC0` | `rage.tools listing-guess` |
| `0x40078091C5F49985` | `0x03E8D2E0` | `_ITEMDATABASE_GET_BUNDLE_ACQUIRE_COST_BY_INDEX` | `u32,i32,u64,i32->b` | `0x143E9DAD0` | `rage.tools exe-ghidra-medium` |
| `0xF494897576E5BA69` | `0x03E8D7C0` | `_ITEMDATABASE_GET_BUNDLE_ID` | `i32,u32->i32` | `0x143E9C0E0` | `rage.tools listing-guess` |
| `0xCD3C022E858E82B5` | `0x03E8D3A0` | `_ITEMDATABASE_GET_BUNDLE_INFO` | `i32,u64,i32->b` | `0x143E9D090` | `rage.tools exe-behaviour-medium` |
| `0xFEFEA206CCCD96A4` | `0x03E8D700` | `_ITEMDATABASE_GET_BUNDLE_ITEM_COUNT` | `i32,u64,i32->i32` | `0x143E9C470` | `rage.tools listing-guess` |
| `0xA3D6688E35566E81` | `0x03E8D400` | `_ITEMDATABASE_GET_BUNDLE_ITEM_DATA` | `u32,i32,u64,i32->b` | `0x143E9C4F0` | `rage.tools exe-ghidra-medium` |
| `0xB49974A8A2B75881` | `0x03E8D760` | `_ITEMDATABASE_GET_BUNDLE_ITEM_INFO` | `i32,u64,u64,i32->b` | `0x143E9C100` | `rage.tools listing-guess` |
| `0x3FBA615FA8BDD24A` | `0x03E8D460` | `_ITEMDATABASE_GET_BUNDLE_PRICE_MODIFIERS` | `u32,u64,i32->b` | `0x143E9C4C0` | `rage.tools iter2-high` |
| `0x8DF3D1BE78AF0965` | `0x03E8D880` | `_ITEMDATABASE_GET_COMPONENT_ITEM` | `i32,i32,u64->b` | `0x143E9BFE0` | `rage.tools listing-guess` |
| `0xA827E8BD9BAD4E2C` | `0x03E8D4C0` | `_ITEMDATABASE_GET_DEFAULT_ITEM_SLOT` | `u32,u32,i32->i32` | `0x141A4A9D0` | `rage.tools exe-ghidra-medium` |
| `0x403064B9D68F2E29` | `0x03E8D520` | `_ITEMDATABASE_GET_FITS_SLOT_COUNT` | `i32,u32->u32` | `0x145DC35E0` | `rage.tools listing-guess` |
| `0x9312AD9E88DEF3EB` | `0x03E8D580` | `_ITEMDATABASE_GET_FITS_SLOT_INFO` | `u32,i32,u64,i32->b` | `0x1420A0630` | `rage.tools listing-guess` |
| `0xA86288EFBB6EAF97` | `0x03E8D5E0` | `_ITEMDATABASE_GET_HAS_SLOT_COUNT` | `i32,u32->u32` | `0x145DC35B0` | `rage.tools listing-guess` |
| `0x817C893075642F24` | `0x03E8D640` | `_ITEMDATABASE_GET_HAS_SLOT_INFO` | `u32,i32,u64,i32->b` | `0x1420A05D0` | `rage.tools listing-guess` |
| `0x6F84BBD7653AC349` | `0x03E8D8E0` | `_ITEMDATABASE_GET_ITEM_COMPATIBLE_SLOTS` | `u32,u64,i32->b` | `0x1420A04F0` | `rage.tools exe-ghidra-medium` |
| `0x90507B02466E01E9` | `0x03E8D820` | `_ITEMDATABASE_GET_ITEM_FITS_SLOTS` | `u32,u64,i32->b` | `0x143E9C020` | `rage.tools iter1-high` |
| `0x1D895AB517F1AF41` | `0x03E8D940` | `_ITEMDATABASE_GET_ITEM_MAX_COUNT_IN_SLOT` | `i32,u32,u32->i32` | `0x141729700` | `rage.tools exe-ghidra-medium` |
| `0xCEE738C70BBAD317` | `0x03E8D6A0` | `_ITEMDATABASE_GET_ITEM_PATHSET` | `i32,u32,u32->i32` | `0x14138C560` | `rage.tools listing-guess` |
| `0x8654F3B7B14C8554` | `0x03E8D9A0` | `_ITEMDATABASE_GET_ITEM_PRICE_MODIFIERS` | `u32,u64,i32->b` | `0x141868FC0` | `rage.tools listing-guess` |
| `0x5A40EA054C33F259` | `0x03E8DA00` | `_ITEMDATABASE_GET_ITEM_SET_ENTRIES` | `u32,u32,i32->h` | `0x143E9BF10` | `rage.tools iter2-medium` |
| `0xD69755B93B2427DE` | `0x03E8DA70` | `_ITEMDATABASE_GET_ITEM_SHOP_COST` | `u32,i32,u64,i32,i32,u32->b` | `0x141906B90` | `rage.tools iter2-medium` |
| `0xF84A314BE7F31CCE` | `0x03E8DAE0` | `_ITEMDATABASE_GET_ITEM_SHOP_MODIFIER_INFO` | `u32,u64,i32->b` | `0x143E9BC80` | `rage.tools r1-medium` |
| `0x007D089A5F4A8CBA` | `0x03E8DBA0` | `_ITEMDATABASE_GET_ITEM_SHOP_OVERRIDES_COUNT` | `u32,i32->u32` | `0x143E9B950` | `rage.tools iter1-medium` |
| `0xF1F90ECDD790EABF` | `0x03E8DB40` | `_ITEMDATABASE_GET_ITEM_SHOP_OVERRIDE_INFO` | `u32,i32,u64,i32->b` | `0x143E9B9E0` | `rage.tools iter1-medium` |
| `0x8BFBFDE2CEE11699` | `0x03E8DC00` | `_ITEMDATABASE_GET_ITEM_SOURCE_LIST` | `u32,u64,i32->b` | `0x143E9B900` | `rage.tools estimate low` |
| `0xA5E78ACDE0708B78` | `0x03E8DC60` | `_ITEMDATABASE_GET_ITEM_SOURCE_RULES` | `u32,u64,i32->b` | `0x143E9B890` | `rage.tools estimate low` |
| `0xFFE079C8E451C6C2` | `0x03E8DD30` | `_ITEMDATABASE_GET_ITEM_SUBSETS` | `u32,u64,i32->u64` | `0x143E9B500` | `rage.tools iter1-medium` |
| `0xD6970931B37304B3` | `0x03E8DCC0` | `_ITEMDATABASE_GET_ITEM_SUBSET_ENTRIES` | `u32,u64,i32->h` | `0x143E9B7A0` | `rage.tools iter2-medium` |
| `0x0EDEAC7A7A8ED961` | `0x03E8DD90` | `_ITEMDATABASE_GET_ITEM_TINT_INDEX` | `i32,i32->i32` | `0x143E9B4C0` | `rage.tools exe-behaviour-medium` |
| `0x3E2BAA92DAD86190` | `0x03E8DDF0` | `_ITEMDATABASE_IS_AWARD_DISABLED` | `u32,i32->b` | `0x1420A04C0` | `rage.tools estimate low` |
| `0xB3F7481910DAB0E5` | `0x03E8DE50` | `_ITEMDATABASE_IS_AWARD_VALID` | `u32,i32->b` | `0x1420A04A0` | `rage.tools r1-high` |
| `0x916359D1BCF77ED5` | `0x03E8DEB0` | `_ITEMDATABASE_IS_BUNDLE_VALID` | `u32,i32->b` | `0x143E9B4A0` | `rage.tools listing-guess` |
| `0x5F9C66A1CC80771C` | `0x03E8DF70` | `_ITEMDATABASE_IS_INTRINSIC_ITEM` | `i32,u32->b` | `0x143E9B470` | `rage.tools listing-guess` |
| `0x5244C93E0454924A` | `0x03E8DFD0` | `_ITEMDATABASE_IS_ITEM_BLOCKED` | `u32->b` | `0x143E9B440` | `rage.tools iter1-medium` |
| `0x77CCC02E92A2AE4E` | `0x03E8E030` | `_ITEMDATABASE_IS_KEY_VALID` | `u32,i32->b` | `0x1420A0480` | `rage.tools listing-guess` |
| `0xD790C2F4B1F419C5` | `0x03E8E090` | `_ITEMDATABASE_IS_SOURCE_LIST_ITEM` | `u32,u32,u32,i32,i32->b` | `0x143E9B220` | `rage.tools estimate low` |
| `0x76EFB79531395BE1` | `0x03E8E100` | `_ITEMDATABASE_LOCALIZATION_GET_NUM_LABEL_TYPES` | `i32,i32->u32` | `0x143E9B190` | `rage.tools listing-guess` |
| `0x5EC11515B677A27D` | `0x03E8E160` | `_ITEMDATABASE_LOCALIZATION_GET_NUM_VALUES` | `i32,i32,i32->u32` | `0x143E9B0E0` | `rage.tools listing-guess` |
| `0x2FF8C2B53540A2BE` | `0x03E8E1C0` | `_ITEMDATABASE_LOCALIZATION_GET_TYPE` | `i32,i32,i32->i32` | `0x143E9B030` | `rage.tools listing-guess` |
| `0x23129158651A9EF0` | `0x03E8E220` | `_ITEMDATABASE_LOCALIZATION_GET_VALUE` | `i32,i32,u32,i32->i32` | `0x143E9AF60` | `rage.tools listing-guess` |
| `0x056CC52134484912` | `0x03E8E280` | `_ITEMDATABASE_RELEASE_ITEM_COLLECTION` | `i32->b` | `0x143E9AF30` | `rage.tools listing-guess` |

### `INVENTORY` (75 Newly Verified -> 97/97 = 100.0%)

| Hash | RVA | Name | Verified Sig | `impl_va` | Prior Confidence |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `0x60C53ABAFCC11B47` | `0x03E8A0D0` | `INVENTORY_GET_CHILDREN_IN_SLOT_COUNT` | `i32,u64,u32->i32` | `0x143EA83F0` | `corroborated` |
| `0xE7A37576779202C1` | `0x03E8A200` | `INVENTORY_GET_GUID_FROM_ITEMID` | `i32,u64,u32,u32,u64->b` | `0x143EA81B0` | `corroborated` |
| `0x5D62B2105F6B4819` | `0x03E8AB80` | `INVENTORY_IS_PLAYER_INVENTORY_MIRRORING_TRANSACTIONS` | `->b` | `0x1414F6BC0` | `rage.tools exe-behaviour+list-medium` |
| `0x1CBAF3CD83359F0E` | `0x03E82AB0` | `_APPLY_INVENTORY_UPDATES` | `->` | `NOOP` | `rage.tools iter2-stub` |
| `0xF67692D39CA33C5A` | `0x03E82E60` | `_CHECK_MISSION_INVENTORY_ACTIVE` | `b->b` | `0x143EB8870` | `rage.tools estimate low` |
| `0x700BF7CCD29D042B` | `0x03E849D0` | `_GET_ALL_INVENTORY_ITEMS_FOR_SLOT` | `i32,i32,i32,i32,u64->b` | `0x143EB3420` | `rage.tools exe-ghidra-consensus-3` |
| `0x63D7BB8E3FF9C42E` | `0x04A84920` | `_GET_MODIFIER_KEYS_OF_WEAPON` | `i32,u64,u64->b` | `0x144AAF0E0` | `rage.tools estimate low` |
| `0xB5861D31A27F7772` | `0x03E87610` | `_GET_ROLE_ITEMS_IN_INVENTORY` | `i32,i32,i32,i32,u64->b` | `0x143EAFDD0` | `rage.tools exe-ghidra-consensus-3` |
| `0xE349AAF564B186C4` | `0x03E89230` | `_INVALIDATE_ITEM_PROMPT_INFO_REQUESTS` | `->` | `0x141518330` | `rage.tools iter2-medium` |
| `0x89A26B655BE4EE2C` | `0x03E89270` | `_INVENTORY_ADD_ITEM_BY_GUID` | `i32,u64->i32` | `0x143EAE9C0` | `rage.tools exe-ghidra-consensus-3` |
| `0x0F6ED769F4BE5742` | `0x03E896A0` | `_INVENTORY_APPLY_ITEM_COLLECTION` | `i32->i32` | `0x143EAE0F0` | `rage.tools exe-ghidra-consensus` |
| `0x35495A6A573B5D01` | `0x03E89330` | `_INVENTORY_CAN_OBJECT_HAVE_INVENTORY` | `h->b` | `0x143EAE970` | `rage.tools exe-ghidra-consensus-3` |
| `0x3BA6786D32DAC86E` | `0x03E89390` | `_INVENTORY_CAN_VEHICLE_HAVE_INVENTORY` | `h->b` | `0x143EAE920` | `rage.tools exe-ghidra-consensus-3` |
| `0xF1FDDA92A0A0FE0D` | `0x03E893F0` | `_INVENTORY_CHANGE_LISTENER_CREATE` | `i32,u64,u64,u64,u64,u64,u64->i32` | `0x143EAE190` | `rage.tools exe-ghidra-consensus-3` |
| `0x97EF00AE2929FDB1` | `0x03E89700` | `_INVENTORY_CHECK_HAS_AWARD` | `i32,u32->b` | `0x143EAE0B0` | `rage.tools exe-ghidra-consensus-3` |
| `0x805257DB900F3DE4` | `0x03E89760` | `_INVENTORY_COMMIT_BUY_AWARD` | `i32,u64->i32` | `0x143EADF70` | `rage.tools iter2-medium` |
| `0x33A0BCDC3D828DE9` | `0x03E899A0` | `_INVENTORY_COMMIT_ITEMS` | `i32,u64->i32` | `0x143EADBD0` | `rage.tools estimate low` |
| `0xFE42D314AE5BFD32` | `0x03E89820` | `_INVENTORY_COMMIT_ITEM_CHANGE` | `i32,u64->i32` | `0x143EADE30` | `rage.tools exe-ghidra-consensus` |
| `0xC9EDCC5CD8AED9FD` | `0x03E898E0` | `_INVENTORY_COMMIT_ITEM_REQUEST` | `i32,u64->i32` | `0x143EADCF0` | `rage.tools exe-ghidra-consensus` |
| `0x01E80CB455F4D57A` | `0x03E89BE0` | `_INVENTORY_CREATE_ITEM_COLLECTION_BY_REQUEST` | `i32,u64->i32` | `0x143EABEC0` | `rage.tools exe-ghidra-consensus-3` |
| `0x63DA4F4BDF9233AA` | `0x03E89CA0` | `_INVENTORY_CREATE_ITEM_COLLECTION_BY_SLOT` | `i32,i32,i32->i32` | `0x143EABD20` | `rage.tools exe-behaviour-medium` |
| `0xC1A5C0029BF076F3` | `0x03E89D00` | `_INVENTORY_CREATE_ITEM_COLLECTION_WITH_FILTER` | `i32,u64,u64->i32` | `0x143EABBD0` | `rage.tools listing-guess` |
| `0x9BD7612F1564857B` | `0x03E89D60` | `_INVENTORY_DESTROY_ITEM_COLLECTION` | `i32->b` | `0x143EABB70` | `rage.tools exe-ghidra-medium` |
| `0xAAD84E6D43647EEB` | `0x03E89E90` | `_INVENTORY_FIND_GUID_FROM_ITEMID` | `i32,i32->h` | `0x143EABA00` | `rage.tools exe-behaviour-medium` |
| `0x8494376A48A2BF5C` | `0x03E89F00` | `_INVENTORY_GET_ALL_ITEM_DATA_WITH_ITEMID` | `i32,i32->u64` | `0x143EA85F0` | `rage.tools exe-ghidra-adjudicated` |
| `0x3F096D50335764C0` | `0x03E89FC0` | `_INVENTORY_GET_ASYNC_COLLECTION_STATE` | `i32->i32` | `0x143EA8530` | `rage.tools exe-ghidra-consensus` |
| `0x1D700EA3D8997483` | `0x03E8A020` | `_INVENTORY_GET_CHARACTER_INVENTORY_ID` | `i32->i32` | `0x143EA84F0` | `rage.tools iter2-medium` |
| `0x3A4F8A203A40DC55` | `0x03E8A080` | `_INVENTORY_GET_CHARACTER_ROOT_GUID` | `i32,u64->` | `0x143EA84A0` | `rage.tools exe-ghidra-consensus` |
| `0x4DA0A53541FEDA8E` | `0x03E8A130` | `_INVENTORY_GET_CHILDREN_IN_SLOT_ITEM` | `i32,u64,u32,i32,u64->b` | `0x143EA8280` | `rage.tools exe-behaviour-medium` |
| `0x8F1FD60C134D4A0C` | `0x03E8A1A0` | `_INVENTORY_GET_COLLECTION_INVENTORY_ID` | `i32->i32` | `0x143EA8250` | `rage.tools iter2-medium` |
| `0x370F26D5ED02CF31` | `0x03E8A390` | `_INVENTORY_GET_INVENTORY_ITEM_CATEGORY` | `i32,i32->i32` | `0x143EA8110` | `rage.tools exe-ghidra-adjudicated` |
| `0xD4C7C4BB3265B7A0` | `0x03E8A3F0` | `_INVENTORY_GET_INVENTORY_ITEM_CHILD` | `i32,u64,i32,u64->b` | `0x143EA7FC0` | `rage.tools exe-ghidra-medium` |
| `0xE31904351FEC1B2A` | `0x03E8A510` | `_INVENTORY_GET_INVENTORY_OF_CHARACTER` | `u32->i32` | `0x143EA7E60` | `rage.tools exe-behaviour-medium` |
| `0xBEE0057C21BA7283` | `0x03E8A570` | `_INVENTORY_GET_IS_ITEM_TAGGED` | `i32,i32,u32->b` | `0x143EA7E00` | `rage.tools exe-ghidra-medium` |
| `0x2C0326487D05DB3C` | `0x03E8A640` | `_INVENTORY_GET_ITEM_FROM_COLLECTION_INDEX` | `i32,i32,u64->b` | `0x143EA7AD0` | `rage.tools listing-guess` |
| `0x0AAC99DD4E228B5E` | `0x03E8A6A0` | `_INVENTORY_GET_ITEM_IS_NEW` | `i32,u64->b` | `0x143EA7A50` | `rage.tools exe-ghidra-consensus-3` |
| `0xF130826A5222E183` | `0x03E8A700` | `_INVENTORY_GET_ITEM_QUANTITY_IN_PATHSET` | `i32,u32,u32->u64` | `0x143EA7A00` | `rage.tools iter1-high` |
| `0xFDC7DDEE3681F2DC` | `0x03E8A760` | `_INVENTORY_GET_ITEM_QUANTITY_WITH_GUID` | `i32,u64,b->u64` | `0x143EA7960` | `rage.tools exe-ghidra-medium` |
| `0xCB42F8FF25FC62F2` | `0x03E8A880` | `_INVENTORY_GET_MISSION_INVENTORY_ID` | `i32->i32` | `0x143EA75A0` | `rage.tools exe-ghidra-consensus` |
| `0x5CC9FBE1A2B8EE20` | `0x03E8A8E0` | `_INVENTORY_GET_MISSION_INVENTORY_OF_CHARACTER` | `u32->i32` | `0x143EA7570` | `rage.tools exe-ghidra-consensus-3` |
| `0xD3DDBD29249CD056` | `0x03E8A9A0` | `_INVENTORY_IS_INVENTORY_ROOT_GUID` | `i32,u64->` | `0x143EA73C0` | `rage.tools exe-ghidra-consensus-3` |
| `0xE041D5177BD5F2F5` | `0x03E8A9F0` | `_INVENTORY_IS_ITEM_BUNDLE_ITEM_COUNT` | `i32,u32->i32` | `0x143EA7360` | `rage.tools exe-ghidra-consensus` |
| `0x223487AAD381956F` | `0x03E8AA50` | `_INVENTORY_IS_ITEM_BUNDLE_ITEM_ID_AT_INDEX` | `i32,i32,i32->i32` | `0x143EA72D0` | `rage.tools iter2-medium` |
| `0x0B88DA9E042A8057` | `0x03E8AAB0` | `_INVENTORY_IS_ITEM_KIT_ENTRY_AT_INDEX` | `i32,i32,i32,u64,u64,u64->b` | `0x143EA7230` | `rage.tools exe-ghidra-consensus-3` |
| `0x59AA21A0E6CDE74E` | `0x03E8AB20` | `_INVENTORY_IS_MISSION_INVENTORY_ID_VALID` | `i32->b` | `0x140604E00` | `rage.tools estimate low` |
| `0x4C1CEDAD1A068D83` | `0x03E8ABD0` | `_INVENTORY_IS_RESERVED_INVENTORY_ID` | `i32->b` | `0x1420A0CF0` | `rage.tools exe-ghidra-adjudicated` |
| `0xB565F6212F904127` | `0x03E8AC30` | `_INVENTORY_IS_RESTRICTED_INVENTORY_ID` | `i32->b` | `0x143EA7220` | `rage.tools estimate low` |
| `0xDD3CEDB4D0457EDD` | `0x03E8AC90` | `_INVENTORY_IS_SCRIPT_INVENTORY_ID` | `i32->b` | `0x1420A0CE0` | `rage.tools estimate low` |
| `0xDFD713058BEEB473` | `0x03E8ACF0` | `_INVENTORY_IS_UNRESTRICTED_INVENTORY_ID` | `i32->b` | `0x1420A0CD0` | `rage.tools estimate low` |
| `0xE34EDF9C15A49831` | `0x03E8ADB0` | `_INVENTORY_LISTENER_CREATE` | `u64,u64->i32` | `0x143EA6F30` | `rage.tools iter2-medium` |
| `0x54BBBDF3456E23C5` | `0x03E8AED0` | `_INVENTORY_LISTENER_DESTROY` | `i32->` | `0x143EA6EE0` | `rage.tools iter2-medium` |
| `0xEEE1A7927BDBDDFD` | `0x03E8AF20` | `_INVENTORY_LOOKUP_ITEMS_ASYNC` | `i32,u64,b,b,u64,i32->u64` | `0x143EA6750` | `rage.tools exe-ghidra-consensus-3` |
| `0x6B17F62D4AAF7658` | `0x03E8AFA0` | `_INVENTORY_MOVE_INVENTORY_ITEM` | `i32,u64->i32` | `0x143EA6630` | `rage.tools exe-behaviour-medium` |
| `0xE6BD179ABD5D0CC5` | `0x03E8B060` | `_INVENTORY_RELEASE_ITEM_COLLECTION` | `i32->b` | `0x143EA65F0` | `rage.tools listing-guess` |
| `0xBDAD82FDFA0F51C5` | `0x03E8B0C0` | `_INVENTORY_RELEASE_ITEM_LISTENER` | `i32->` | `0x143EA65A0` | `rage.tools exe-ghidra-consensus` |
| `0xBA84388F35C64927` | `0x03E8B110` | `_INVENTORY_SELL_ITEM` | `i32,u64->i32` | `0x143EA64A0` | `rage.tools iter2-medium` |
| `0xCF585BE8C3E5AD49` | `0x03E8B1D0` | `_INVENTORY_SET_ITEM_CHANGED_CALLBACK` | `i32,i32,u64->b` | `0x143EA6060` | `rage.tools exe-ghidra-consensus-3` |
| `0xB48FBC6D23CF4507` | `0x03E8B290` | `_INVENTORY_SET_TRANSACTION_INFO` | `i32,i32,u64->b` | `0x143EA5FD0` | `rage.tools iter2-medium` |
| `0xDBEAF62AAB3C57DD` | `0x03E8B350` | `_INVENTORY_SET_TRANSACTION_ITEM_COLLECTION_INFO` | `i32,u64->b` | `0x143EA5F50` | `rage.tools iter2-medium` |
| `0x7974A009B6EC32E0` | `0x03E8B410` | `_INVENTORY_SET_TRANSFER_CALLBACK` | `u64,u64->` | `0x143EA5930` | `rage.tools exe-ghidra-consensus` |
| `0xC18C6FA3D796192A` | `0x03E8B4D0` | `_INVENTORY_SPEND_ITEM` | `i32,u64->i32` | `0x143EA5800` | `rage.tools iter2-medium` |
| `0xE4325CEB0D8AC296` | `0x03E8B590` | `_INVENTORY_SWAP_INVENTORY_ITEM` | `i32,u64->i32` | `0x143EA56F0` | `rage.tools listing-guess` |
| `0x3804B0766C7C3C45` | `0x03E8B730` | `_INVENTORY_TRY_GET_ITEMS_BY_PATHSET` | `i32,i32,u32,u64->b` | `0x143EA4EE0` | `rage.tools exe-ghidra-consensus-3` |
| `0x516AB3462C14431D` | `0x03E8B6D0` | `_INVENTORY_TRY_GET_ITEMS_BY_PATHSET_DEEP` | `i32,i32,u32,u64->b` | `0x143EA5120` | `rage.tools iter2-medium` |
| `0x14CF9C31606769B5` | `0x03E8B790` | `_INVENTORY_UNEQUIP_ITEM` | `i32,u64->i32` | `0x143EA4C40` | `rage.tools exe-ghidra-consensus` |
| `0x57630A15EAAA0AC4` | `0x03E8B8B0` | `_INVENTORY_USE_STACKABLE_ITEM` | `i32,u64->i32` | `0x143EA4A50` | `rage.tools exe-ghidra-consensus` |
| `0xDB7F6CAE1493F80E` | `0x03E8B970` | `_INVENTORY_VALIDATE_ITEM_LIST` | `i32,u64->i32` | `0x143EA0790` | `rage.tools exe-ghidra-consensus` |
| `0xC64DB284D4D105EB` | `0x03E8E650` | `_MIRRORED_INVENTORY_HAS_PENDING_TRANSACTION` | `i32->b` | `0x143E9A530` | `rage.tools estimate low` |
| `0xD7510256C5C1AE15` | `0x04A8BF40` | `_REMOVE_INVENTORY_GUID_FOR_MOVE` | `i32,u64->i32` | `0x1457C19A0` | `rage.tools estimate low` |
| `0x462AB879AFF3BBB1` | `0x04A8C000` | `_REMOVE_INVENTORY_ITEMS_BY_GUID` | `i32,u64->i32` | `0x144AA5F50` | `rage.tools iter1-medium` |
| `0xE099B0504524EC04` | `0x04A8D840` | `_RESET_LONGARM_CARRY_LIMIT` | `i32->b` | `0x144AA4B00` | `rage.tools estimate low` |
| `0x9B10D2F10DC7C11E` | `0x03E90980` | `_SET_ITEM_FOR_ENTITY` | `i32,h,u64->` | `0x143E96110` | `rage.tools exe-ghidra-adjudicated` |
| `0xCAF09BEC02BE2E2B` | `0x03E909E0` | `_SET_ITEM_PROMPT_INFO_REQUEST` | `h,u64->` | `0x14183AFB0` | `rage.tools listing-guess` |
| `0x8534B36C6846E0EF` | `0x04A90490` | `_SET_LONGARM_CARRY_LIMIT` | `i32,i32->b` | `0x144AA1460` | `rage.tools estimate low` |
| `0xFCB571B66B36854D` | `0x03E92290` | `_SHOULD_INVENTORY_USE_MISSION_INVENTORY` | `->b` | `0x142EDB690` | `rage.tools estimate low` |

### `STATS` (80 Newly Verified -> 108/108 = 100.0%)

| Hash | RVA | Name | Verified Sig | `impl_va` | Prior Confidence |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `0x68691478FB253C6D` | `0x03CCDF30` | `CHAL_IS_GOAL_ACTIVE` | `u32,u32->b` | `0x143CEA9A0` | `corroborated` |
| `0x1AAAD5644BD46B02` | `0x03CD28F0` | `GET_PACKED_STAT_BOOL_CODE` | `i32,i32->u32` | `0x143CE1D80` | `rage.tools model-verified-medium` |
| `0x89E617DC04FBE9CF` | `0x03CD2960` | `GET_PACKED_STAT_INT_CODE` | `i32,i32->u32` | `0x143CE1D60` | `rage.tools model-verified-medium` |
| `0xFB5814D79144F589` | `0x04464940` | `STAT_SET_CHEAT_IS_ACTIVE` | `->` | `0x14447BF60` | `rage.tools exe-behaviour+list` |
| `0x33451AC70E83BC37` | `0x03CCDE30` | `_CHAL_BLOCK_PROGRESS` | `b->` | `0x143CEAA60` | `rage.tools iter2-medium` |
| `0xFF8FFA4D56ABFA09` | `0x03CCDE80` | `_CHAL_DISABLE_ALL_GOALS` | `b->` | `0x143CEA9F0` | `rage.tools exe-behaviour-medium` |
| `0x5CCA85C227C32007` | `0x03CCDED0` | `_CHAL_DISABLE_GOAL` | `u32,i32,b->` | `0x143CEA9C0` | `rage.tools exe-behaviour-medium` |
| `0x964F8E147088502A` | `0x03CCDF90` | `_CHAL_IS_GOAL_COMPLETE` | `u32,u32->b` | `0x141494F30` | `rage.tools exe-behaviour-medium` |
| `0xF59D5BEF7D6BF7CB` | `0x0445D280` | `_DELIVER_STATS_SERVICE_EVENT` | `->` | `0x1444872B0` | `rage.tools estimate low` |
| `0x3DEF4CA9E27DFDD0` | `0x0445D300` | `_DISABLE_STAT_TRACKING` | `->` | `0x144487290` | `rage.tools iter2-medium` |
| `0x90A63DCA0338789C` | `0x0445D570` | `_ENABLE_STAT_TRACKING` | `->` | `0x1444870A0` | `rage.tools iter2-medium` |
| `0xEA14A239DDF47B1B` | `0x0445D960` | `_FACTION_COMPOUND_METRIC_COMPLETED` | `u32,u32->` | `0x1444864F0` | `rage.tools iter2-medium` |
| `0x56AB15273612967B` | `0x0445D5F0` | `_FACTION_COMPOUND_METRIC_EVENT` | `u32,u32,i32->` | `0x144487070` | `rage.tools iter1-medium` |
| `0x95A9533DC8877A64` | `0x0445D9B0` | `_FACTION_COMPOUND_METRIC_PROGRESS` | `u32,u32->` | `0x1444864E0` | `rage.tools estimate low` |
| `0xA1CFFEF1A3F42846` | `0x04468D20` | `_FACTION_COMPOUND_METRIC_RESET` | `u32,u32->` | `0x14446D450` | `rage.tools estimate low` |
| `0x84A07D673D6789C5` | `0x0445DA00` | `_FACTION_COMPOUND_METRIC_TARGET` | `u32,u32,i32->` | `0x1444864D0` | `rage.tools iter2-medium` |
| `0xEC879BE0CF4540DF` | `0x0445D640` | `_FACTION_COMPOUND_METRIC_UPDATE` | `u32,u32,i32->` | `0x144487060` | `rage.tools iter1-medium` |
| `0xD718021CFCC036E7` | `0x0445D690` | `_FENCE_STOLEN_VEHICLES_METRIC` | `->` | `NOOP` | `rage.tools iter2-stub` |
| `0x2942C9D941FA1070` | `0x03CD29D0` | `_GET_PACKED_STAT_TYPE_3_CODE` | `i32,i32->u32` | `0x143CE1D40` | `rage.tools estimate low` |
| `0x189AD3A2FDAB671C` | `0x04460350` | `_IS_STAT_TRACKING_ENABLED` | `->b` | `0x144482690` | `rage.tools iter2-medium` |
| `0x76FBA45596FE5776` | `0x04460AB0` | `_PASS_STAT_EVENT` | `->` | `0x1444820A0` | `rage.tools estimate low` |
| `0x94A74E5AE05FE832` | `0x03C152B0` | `_SET_FACTION_TELEMETRY_EVENT` | `u32->` | `0x143C25090` | `rage.tools estimate low` |
| `0xC4388B49EE7538BA` | `0x04464CC0` | `_STATSTRACKER_INVENTORY_ITEM_COUNT` | `i32->` | `0x14447BEB0` | `rage.tools exe-ghidra-adjudicated` |
| `0x5A5DB0DB968C7379` | `0x04464D70` | `_STATSTRACKER_LOG_VEHICLE` | `u64->` | `0x14447BDF0` | `rage.tools estimate low` |
| `0x201C89D2F95C87FB` | `0x04464D10` | `_STATSTRACKER_LOG_VEHICLE_ITEMS` | `u64->` | `0x14447BE50` | `rage.tools estimate low` |
| `0x7EE09EF84C7AF587` | `0x044649C0` | `_STATS_CHALLENGE_CANCEL` | `->` | `0x14447BF50` | `rage.tools iter2-medium` |
| `0x16F835B4613DC2DA` | `0x04464A00` | `_STATS_CHALLENGE_END_WITH_SCORE` | `i32,i32->` | `0x14447BF40` | `rage.tools iter2-medium` |
| `0xF964E54E33F24502` | `0x04464A50` | `_STATS_CHALLENGE_END_WITH_TIME` | `i32,i32->` | `0x14447BF30` | `rage.tools iter2-medium` |
| `0x185C7A594EA92E29` | `0x04464AA0` | `_STATS_CHALLENGE_NEW_BEST` | `i32,i32,i32->` | `0x14447BF20` | `rage.tools estimate low` |
| `0x98D4E85898651331` | `0x04464AF0` | `_STATS_CHALLENGE_START` | `i32,i32,i32->` | `0x14447BF10` | `rage.tools iter2-medium` |
| `0x02F2A0E141F18198` | `0x04464B40` | `_STATS_CHALLENGE_UNLOCKED` | `i32,i32,i32->` | `0x14447BF00` | `rage.tools estimate low` |
| `0xE2A6E72E9658F6D8` | `0x04464B90` | `_STATS_UPDATE_COMPLETION_PERCENTAGE` | `i32,f32->` | `0x140F96EF0` | `rage.tools exe-behaviour-medium` |
| `0x0C32ECC43A566964` | `0x04464BE0` | `_STATS_UPDATE_OVERALL_COMPLETION_PERCENTAGE` | `f32->` | `0x1420F30B0` | `rage.tools exe-behaviour-medium` |
| `0xBF3069C76266230D` | `0x04464C30` | `_STATS_UPDATE_PLAYER_CHARACTER` | `->` | `0x14447BEF0` | `rage.tools estimate low` |
| `0x47BE20CE2B844077` | `0x04464C70` | `_STATS_UPDATE_RECORD_VEHICLE_ITEM` | `i32->` | `0x14447BEE0` | `rage.tools exe-ghidra-consensus-3` |
| `0x096670BC462BAF50` | `0x04463350` | `_STAT_ADD_AREA_EVENT` | `i32->` | `0x14447D220` | `rage.tools exe-ghidra-consensus` |
| `0xD7D9EBB90AF11F8F` | `0x044633A0` | `_STAT_BASKETBALL_MISSED_SHOT` | `->` | `0x14447D210` | `rage.tools iter2-medium` |
| `0xE5F42E6CF2823D3F` | `0x044633E0` | `_STAT_BASKETBALL_SHOT_MADE` | `u32,u32,f32->` | `0x14447D200` | `rage.tools iter1-high` |
| `0xBCB8D01730405DC9` | `0x04463430` | `_STAT_BLOCK_PED_TRACKING` | `h->` | `0x14447D190` | `rage.tools exe-ghidra-consensus-3` |
| `0xED60569A15B2AFAD` | `0x044634E0` | `_STAT_CLEAR_ELAPSED_TIME_START` | `->` | `0x14447D170` | `rage.tools exe-behaviour-medium` |
| `0x9153EDBE7629FB58` | `0x044635E0` | `_STAT_DRONE_RACE_BEGIN` | `i32->` | `0x14447CE40` | `rage.tools exe-ghidra-consensus-3` |
| `0x5EE48C3A7C3DDCE6` | `0x04463630` | `_STAT_DRONE_RACE_RESULT` | `i32,u32,i32,i32->` | `0x14447CE30` | `rage.tools exe-ghidra-consensus` |
| `0x023176B41DE41F5D` | `0x04463690` | `_STAT_ELAPSED_TIME_START` | `i32->` | `0x14447CDF0` | `rage.tools exe-behaviour-medium` |
| `0x9C0B22273BD19545` | `0x044636E0` | `_STAT_EQUIPMENT_USED` | `u32,i32->` | `0x14447CDE0` | `rage.tools exe-ghidra-medium` |
| `0x214712413F4F66B0` | `0x04463730` | `_STAT_FISH_CAUGHT` | `h,u32,f32->` | `0x14447CD50` | `rage.tools iter2-medium` |
| `0xF43F1E4BF0A2108C` | `0x04463790` | `_STAT_FISH_WEIGHED` | `u32,i32,f32->` | `0x14447CD40` | `rage.tools exe-ghidra-medium` |
| `0x27AE1A7DF77AC763` | `0x044637E0` | `_STAT_GOLF_HOLE_COMPLETE` | `u32,u32,b,i32,i32,i32->` | `0x14447CD30` | `rage.tools iter2-medium` |
| `0x488C21F73A69C576` | `0x04463850` | `_STAT_GOLF_ROUND_COMPLETE` | `u32->` | `0x14447CD20` | `rage.tools estimate low` |
| `0x0EC0B5A6047BD465` | `0x044638A0` | `_STAT_GOLF_ROUND_ENDED` | `b,b->` | `0x14447CD10` | `rage.tools exe-ghidra-medium` |
| `0x1EBA27D032078FA0` | `0x04463900` | `_STAT_GOLF_ROUND_STARTED` | `u32,u32->` | `0x14447CD00` | `rage.tools exe-ghidra-medium` |
| `0x2A136AFB59D3DF0C` | `0x04463950` | `_STAT_GOLF_SHOT_DISTANCE` | `u32,f32->` | `0x14447CCF0` | `rage.tools iter2-medium` |
| `0x76FB2BE168F4C794` | `0x044639A0` | `_STAT_GOLF_STROKES_FOR_HOLE` | `u32,u32,b,i32,i32->` | `0x14447CCE0` | `rage.tools estimate low` |
| `0x85681B14BD101642` | `0x04463A00` | `_STAT_GYM_ENTERED` | `u32->` | `0x14447CCD0` | `rage.tools estimate low` |
| `0xE5DA754A18F1D809` | `0x04463A50` | `_STAT_GYM_EXERCISE_RESULT` | `u32,u32,i32,b->` | `0x14447CCC0` | `rage.tools iter2-medium` |
| `0x2D863BDBD9D067A5` | `0x04463AB0` | `_STAT_GYM_EXERCISE_STARTED` | `u32,u32->` | `0x14447CCB0` | `rage.tools iter2-medium` |
| `0x9B600506AF390D26` | `0x04463B00` | `_STAT_GYM_EXITED` | `u32->` | `0x14447CCA0` | `rage.tools estimate low` |
| `0x64582A4F8B3D4155` | `0x04463BA0` | `_STAT_HUNTER_ITEM_SOLD` | `u32,h,u64,i32->` | `0x14447CC30` | `rage.tools iter2-medium` |
| `0x0D26F145E9363803` | `0x04463C00` | `_STAT_HUNTER_PED_SOLD` | `h,h,u64,i32->` | `0x14447CA90` | `rage.tools iter2-medium` |
| `0x3AC50C3C66808414` | `0x04463C70` | `_STAT_HUSTLE_RESULT` | `i32,i32,u64->` | `0x14447CA80` | `rage.tools iter1-medium` |
| `0xFE12A1B36E5B0A71` | `0x04464060` | `_STAT_ID_SET_GREATER_INT` | `u64,u32->` | `0x14447C690` | `rage.tools iter1-medium` |
| `0x6A74796B707524B6` | `0x04464170` | `_STAT_LOG_ELAPSED_TIME` | `u32->` | `0x14447C4D0` | `rage.tools exe-behaviour-medium` |
| `0xAC5A626F2003C20A` | `0x04464260` | `_STAT_LOG_SCRIPT_EVENT` | `u32->` | `0x14447C4A0` | `rage.tools estimate low` |
| `0x82858323ADB3CCB8` | `0x044642B0` | `_STAT_MINIGAME_AWARD` | `u32->` | `0x14447C490` | `rage.tools iter2-medium` |
| `0xDC31B251A004317E` | `0x04464300` | `_STAT_MISSION_START` | `->` | `0x14447C480` | `rage.tools iter1-medium` |
| `0x0A5431A08E00733E` | `0x04464340` | `_STAT_MISSION_STOP` | `->` | `0x14447C480` | `rage.tools iter1-medium` |
| `0xA0384CDFEE91C91E` | `0x04464840` | `_STAT_MODE_ACTIVATE` | `u32->` | `0x1459AE4F0` | `rage.tools exe-ghidra-medium` |
| `0x382F441F14BAC41F` | `0x04464890` | `_STAT_MODE_DEACTIVATE` | `u32->` | `0x14447BF70` | `rage.tools exe-ghidra-medium` |
| `0x964673CA0A45364F` | `0x044648E0` | `_STAT_MODE_IS_ACTIVE` | `u32->b` | `0x145E51950` | `rage.tools exe-ghidra-medium` |
| `0xB3482A05B38622A2` | `0x044643D0` | `_STAT_OBJECTIVE_SUCCEEDED` | `u32->` | `0x14447C460` | `rage.tools estimate low` |
| `0xC9DF3FBD9F04C379` | `0x04464420` | `_STAT_PAID_FOR_ITEM` | `u32,u64,i32->` | `0x14447C450` | `rage.tools estimate low` |
| `0x54A63D96614B0E50` | `0x044644C0` | `_STAT_PAID_VALUE` | `u32,u64->` | `0x14447C430` | `rage.tools estimate low` |
| `0x8391FDAE5B27208F` | `0x04464510` | `_STAT_PARTNER_ACTIVITY_START` | `->` | `0x14447C420` | `rage.tools iter1-medium` |
| `0x92401802BD470FED` | `0x04464600` | `_STAT_POOL_GAME_EXIT` | `u32->` | `0x14447C3E0` | `rage.tools iter2-medium` |
| `0xFB870C704E8CBA5D` | `0x04464650` | `_STAT_POOL_GAME_RESET` | `->` | `0x14447C3D0` | `rage.tools iter1-medium` |
| `0x23F90D5DC9C26249` | `0x04464690` | `_STAT_POOL_SOLO_GAME_ENDED` | `i32->` | `0x14447C3A0` | `rage.tools estimate low` |
| `0xDF17B6D96DBA3049` | `0x044646E0` | `_STAT_RACE_FINISHED` | `u32,i32,i32,i32,f32->` | `0x14447C390` | `rage.tools estimate low` |
| `0xE62D59A309DD7787` | `0x04464740` | `_STAT_RECORD_VEHICLE_RACE_RESULT` | `u32,i32,b,i32,i32->` | `0x14447BFA0` | `rage.tools estimate low` |
| `0x9B59BE8D75811EA2` | `0x044647F0` | `_STAT_SET_ACTIVITY_ACTIVE` | `b->` | `0x14447BF80` | `rage.tools estimate low` |
| `0x22844F89B113115E` | `0x04464980` | `_STAT_SET_GOAL_CONTEXT_ACTIVE` | `->` | `NOOP` | `rage.tools iter2-stub` |
| `0xF6859C24D3C8B80B` | `0x04464F10` | `_STOP_STAT_TRACKING` | `->` | `0x14447BD30` | `rage.tools estimate low` |
