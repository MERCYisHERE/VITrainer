# GTA VI Xbox Series 1.0.2.1 — Final 25-Namespace Native Disassembly Sweep (`MISC` & Remaining)

Direct x64 handler stub disassembly of `game_scarlett_master.exe` (Xbox Series `1.0.2.1`, `ImageBase = 0x140000000`, read-only) cross-referenced against `handlers.tsv` and `ragetools/vi-natives`, completing **100.0% (6,829 / 6,829)** binary disassembly verification of the entire GTA VI `1.0.2.1` native table.

## Audit Summary & 100.0% Milestone

- **Net-new disassembly-verified natives:** **1,534** (`0` overlap with prior shards or peer sweeps)
- **Global `1.0.2.1` native table completion:** **6,829 / 6,829 (100.0%)** (`5,295` prior shards + peer sweeps + `1,534` this sweep)
- **Embedded 64-bit hash verification (`cmp dword ptr [rcx+10h], 0` + `js` + `movabs`):** **1,534 / 1,534 (100.0%)**
- **Function bounds:** **1,528** exact `.pdata` `RUNTIME_FUNCTION` bounds + **6** frameless x64 leaf stubs bounded cleanly at `int3` (`MISC::IS_PROSPERO_VERSION`, `MISC::_STRING_TO_TEXT_LABEL`, and 4 `ANIMSCRIPT::_ANIMSCRIPT_SET_*_LIMITS` tail-call thunks)
- **Confidence upgrades to `verified_disasm`:** **1,534**
- **Independent MSVC `dumpbin /disasm /range:...` verification:** **35 / 35 PASS (100.0%)**
- **Structured discrepancies vs `ragetools/vi-natives`:** **332** findings across **267** unique natives in **18** categories
- **Shared `impl_va` alias groups:** **3** (`9` natives sharing `3` implementations)

### 25-Namespace Coverage Breakdown (100.0% Complete)

| Namespace | Prior Shards | This Sweep | Combined Verified | `1.0.2.1` Total | Coverage |
| :--- | ---: | ---: | ---: | ---: | ---: |
| `MISC` | 141 | **726** | 867 | 867 | 100.0% |
| `TASK` | 257 | **219** | 476 | 476 | 100.0% |
| `NETWORK` | 0 | **102** | 102 | 102 | 100.0% |
| `AUDIO` | 184 | **97** | 281 | 281 | 100.0% |
| `SCRIPT` | 217 | **70** | 287 | 287 | 100.0% |
| `COLLECTABLE` | 0 | **43** | 43 | 43 | 100.0% |
| `VOLUME` | 0 | **43** | 43 | 43 | 100.0% |
| `EVENT` | 0 | **40** | 40 | 40 | 100.0% |
| `CLOCK` | 10 | **36** | 46 | 46 | 100.0% |
| `MOBILE` | 0 | **30** | 30 | 30 | 100.0% |
| `ANIMSCRIPT` | 0 | **22** | 22 | 22 | 100.0% |
| `DATABINDING` | 0 | **20** | 20 | 20 | 100.0% |
| `AITRANSPORT` | 0 | **17** | 17 | 17 | 100.0% |
| `SOCIALCLUB` | 0 | **14** | 14 | 14 | 100.0% |
| `DEBUG` | 0 | **9** | 9 | 9 | 100.0% |
| `PROPSET` | 0 | **9** | 9 | 9 | 100.0% |
| `ANIMSCENE` | 1 | **8** | 9 | 9 | 100.0% |
| `ITEMSETS` | 0 | **7** | 7 | 7 | 100.0% |
| `UNLOCK` | 0 | **7** | 7 | 7 | 100.0% |
| `FLOCK` | 0 | **4** | 4 | 4 | 100.0% |
| `IK` | 0 | **4** | 4 | 4 | 100.0% |
| `ATTRIBUTE` | 0 | **3** | 3 | 3 | 100.0% |
| `DLC` | 0 | **2** | 2 | 2 | 100.0% |
| `AICOVERPOINT` | 0 | **1** | 1 | 1 | 100.0% |
| `LOCALIZATION` | 0 | **1** | 1 | 1 | 100.0% |
| **Total (25 namespaces)** | **810** | **1534** | **2344** | **2344** | **100.0%** |

### Discrepancy Summary vs `ragetools/vi-natives`

| Category | Count | Impact / Description |
| :--- | ---: | :--- |
| `any_resolved_concrete` | **131** | `Any` parameter or return slot resolved to exact x64 width/type (`u64`, `i32`, `u32`, `f32`, `b`, `u8`, `v2`) |
| `param_type_mismatch` | **42** | Concrete parameter width/type mismatch (`u8`/`u16` narrow loads, `f32`/`BOOL` vs `int`, or 16B `xmmword` span merges) |
| `unused_trailing_params` | **26** | Trailing declared argument slot(s) never read by the 1.0.2.1 x64 handler stub |
| `skipped_internal_slot` | **24** | Internal argument slot(s) completely unread while later slots ARE unpacked |
| `noop_const_stub` | **20** | Dead stub with zero impl call; writes hardcoded constant (`0`, `1`, or `255`) directly to `[ctx+8]` |
| `param_width_64bit_mismatch` | **18** | `vi-natives` lists 32-bit `Hash`/`int`, but x64 loads full 64-bit `qword` (e.g. MurmurHash3 model hashes / 64-bit IDs) |
| `noop_void_stub` | **11** | Pure 57B void NOOP stub (profiler lock/unlock only, zero impl call, all args ignored) |
| `handle_16b_low_qword_abi` | **11** | 2-cell (16B) `ScenarioPoint` handle where stub reads only low 8B `qword [args+0x0]` |
| `const_return_after_call` | **10** | Stub calls real `impl_va`, discards return register, and overwrites `[ctx+8]` with hardcoded `0`, `1`, or `-1` |
| `return_type_mismatch` | **9** | Return type mismatch (`BOOL` `movzx eax, al` vs `int`, or `u32` vs `BOOL`) |
| `avx2_struct_by_value` | **9** | By-value struct arguments copied via AVX2 `vmovups ymm` (`32B` to `128B` / `4` to `16` script cells) |
| `return_width_64bit_mismatch` | **5** | `vi-natives` lists 32-bit `Hash`/`int`, but x64 writes full 64-bit `qword` (`mov qword [ret], rax`) |
| `return_unzeroed_sub64` | **4** | Return writes `mov word [ret], ax` (16-bit) or `mov dword [ret], eax` (32-bit) WITHOUT zeroing upper bits of `[ctx+8]` |
| `return_multi_cell_struct` | **4** | **High crash/overflow risk:** returns `32B` (4-cell) or `48B` (6-cell) struct to `[ctx+8]` while `vi-natives` declares `-> Any` |
| `signature_differs_resolved` | **2** | Definitively resolves `rage.tools exe-behaviour+list-signature-differs` entries |
| `param_float_is_vec2` | **2** | Parameter declared as `float` is unpacked via `vmovsd` as a packed 64-bit `Vector2` (`2x f32`) |
| `return_any_is_16byte` | **2** | **Overflow risk:** `-> Any` return writes a full `16B` (2-cell) `xmmword` to `[ctx+8]` |
| `return_12b_partial_struct` | **2** | Return writes `12B` (`qword [ret] + dword [ret+8]`) into 2-cell `[ctx+8]`, leaving bytes `12..15` untouched |

## 1. High-Priority ABI & Crash-Risk Discrepancies (PR-Ready)

### 1.1 Multi-Cell Struct Returns (`48B` / `32B` / `16B` / `12B`) & Unzeroed Sub-64 Returns

| Native | Hash | RVA | `vi-natives` Sig | Verified `1.0.2.1` Sig | Disassembly Proof | `dumpbin` |
| :--- | :--- | :--- | :--- | :--- | :--- | :---: |
| `MISC::_TRANSFORM_INVERT` | `0x7E150FA21ADC5E1F` | `0x04D027B0` | `(Vector3 p0, Entity p1) -> Any` | `v3,h->s32B` | **return_multi_cell_struct**: Return writes 32B (4 cells) struct to `[ctx+8]` (`struct32B`), whereas vi-natives lists `-> Any` (high buffer-overflow crash risk if caller allocates 1 cell). | PASS |
| `MISC::_TRANSFORM_MULTIPLY` | `0xD48FDE10275D4C71` | `0x04D02820` | `(Vector3 p0, Vector3 p1, Vector3 p2, Vector3 p3) -> Any` | `v3,v3,v3,v3->s32B` | **return_multi_cell_struct**: Return writes 32B (4 cells) struct to `[ctx+8]` (`struct32B`), whereas vi-natives lists `-> Any` (high buffer-overflow crash risk if caller allocates 1 cell). | PASS |
| `MISC::_TRANSFORM_MULTIPLY_INVERSE` | `0xC6DF776D9053B4A3` | `0x04D02930` | `(Vector3 p0, Vector3 p1, Vector3 p2, Vector3 p3) -> Any` | `v3,v3,v3,v3->s32B` | **return_multi_cell_struct**: Return writes 32B (4 cells) struct to `[ctx+8]` (`struct32B`), whereas vi-natives lists `-> Any` (high buffer-overflow crash risk if caller allocates 1 cell). | PASS |
| `MISC::_TRANSFORM_WITH_SCALE_MULTIPLY` | `0xB58652BD3DB0AEAE` | `0x04D02A40` | `(Vector3 p0, Any p1, Any p2, Entity p3, Any p4, Any p5, Any p6, Any p7, Entity p8) -> Any` | `s48B,s48B->s48B` | **return_multi_cell_struct**: Return writes 48B (6 cells) struct to `[ctx+8]` (`struct48B`), whereas vi-natives lists `-> Any` (high buffer-overflow crash risk if caller allocates 1 cell). | PASS |
| `MISC::_GET_REAL_ESTATE_ACTIVATION_HASHES` | `0x5113626BDE76A7FC` | `0x0445EAE0` | `(Hash estateHash) -> Any` | `u32->xmm16` | **return_any_is_16byte**: Return (`Any`) writes a full 16B (2-cell) `xmmword` to `[ctx+8]` (overflow risk if caller provides 1-cell return buffer). | PASS |
| `SCRIPT::_TAG_GET_OWNED_GROUPS` | `0xA6519DD076800888` | `0x04467310` | `() -> Any` | `->xmm16` | **return_any_is_16byte**: Return (`Any`) writes a full 16B (2-cell) `xmmword` to `[ctx+8]` (overflow risk if caller provides 1-cell return buffer). | PASS |
| `MISC::_GET_APPEARANCE_OF_OUTFIT_COLLECTION` | `0xAFA09F8BEEEE7FB7` | `0x03E84BB0` | `(int outfitCollection) -> Entity` | `i32->s12B` | **return_12b_partial_struct**: Return writes 12B (`qword [ret] + dword [ret+8]`, leaving bytes 12..15 untouched) to 2-cell `[ctx+8]`, whereas vi-natives lists `-> Entity`. | - |
| `MISC::_REQUEST_OUTFIT_PRELOAD` | `0xF2713A2FA9ED06EC` | `0x03E8F780` | `(int outfitHash) -> Entity` | `i32->s12B` | **return_12b_partial_struct**: Return writes 12B (`qword [ret] + dword [ret+8]`, leaving bytes 12..15 untouched) to 2-cell `[ctx+8]`, whereas vi-natives lists `-> Entity`. | PASS |
| `MISC::_GET_DEFAULT_OUTFIT_COLLECTION_FOR_PERSCHAR` | `0x9FB536C1F4096ED3` | `0x03E85170` | `(Hash perschar, Hash outfit, Any* outEntryHash) -> int` | `u32,u32,u64->u32` | **return_unzeroed_sub64**: Return executes `mov dword ptr [ret], eax` (32-bit store) WITHOUT zero-clearing upper 32 bits of `[ctx+8]`; vi-natives declares `int`. | - |
| `MISC::_GET_LOT_INDEX_OF_ESTATE` | `0x89DBDF4C7826D5EE` | `0x0445E2F0` | `(Hash p0, BOOL p1) -> int` | `u32,b->u16` | **return_unzeroed_sub64**: Return executes `mov word ptr [ret], ax` (16-bit store) WITHOUT clearing upper 48 bits of `[ctx+8]`; vi-natives declares `int`. | PASS |
| `MISC::_REQUEST_OUTFIT_COLLECTION` | `0xF3C87E2F9F2FF6B1` | `0x03E8F4A0` | `() -> int` | `->u32` | **return_unzeroed_sub64**: Return executes `mov dword ptr [ret], eax` (32-bit store) WITHOUT zero-clearing upper 32 bits of `[ctx+8]`; vi-natives declares `int`. | - |
| `MISC::_START_POOL_TABLE_SIMULATION` | `0x55BA386B4D608246` | `0x03E92560` | `() -> int` | `->u32` | **return_unzeroed_sub64**: Return executes `mov dword ptr [ret], eax` (32-bit store) WITHOUT zero-clearing upper 32 bits of `[ctx+8]`; vi-natives declares `int`. | PASS |
| `ANIMSCENE::TAKE_OWNERSHIP_OF_ANIM_SCENE` | `0x873F10C9063A3585` | `0x04BF9C50` | `(int p0) -> Any` | `i32->u64` | **signature_differs_resolved**: Resolves `rage.tools exe-behaviour+list-signature-differs`: 1.0.2.1 x64 stub confirmed as `i32->u64` calling impl `0x144BFD420` (1 arg cells, 1 return cells). | PASS |
| `NETWORK::NETWORK_BAIL` | `0x12B59CE98E74147F` | `0x04C14800` | `(Any p0) -> void` | `_->` | **signature_differs_resolved**: Resolves `rage.tools exe-behaviour+list-signature-differs`: 1.0.2.1 handler is a pure 57B NOOP stub (no impl call, 1 arg cells ignored, ret=void). | PASS |

### 1.2 AVX2 `vmovups ymm` By-Value Struct Arguments (9) & Packed `Vector2` (`vmovsd`) (2)

| Native | Hash | RVA | `vi-natives` Sig | Verified `1.0.2.1` Sig | Disassembly Proof | `dumpbin` |
| :--- | :--- | :--- | :--- | :--- | :--- | :---: |
| `AICOVERPOINT::TASK_ENTER_COVER` | `0x5192505EB68D5FDD` | `0x04BF9EF0` | `(Any p0, Any p1, Any p2, Any p3, Any* p4, Any p5, Any p6, Any p7, Any* p8, Any p9, Any p10, Any p11, Any* p12, Any p13, Any p14, Any p15) -> void` | `s128B->` | **avx2_struct_by_value**: 1.0.2.1 stub unpacks by-value struct via AVX2 `vmovups ymm`: +0x0..+0x80 (128B / 16 cells). | PASS |
| `CLOCK::_GET_DIFFERENCE_BETWEEN_TIMESTAMPS` | `0x96963E57B68D659A` | `0x03CD1760` | `(int p0, int p1, Any p2, Any p3, Any p4, Any p5, Any p6, Any p7) -> void` | `i32,i32,u64,u64,s32B->` | **avx2_struct_by_value**: 1.0.2.1 stub unpacks by-value struct via AVX2 `vmovups ymm`: +0x20..+0x40 (32B / 4 cells). | PASS |
| `MISC::_TRANSFORM_WITH_SCALE_MULTIPLY` | `0xB58652BD3DB0AEAE` | `0x04D02A40` | `(Vector3 p0, Any p1, Any p2, Entity p3, Any p4, Any p5, Any p6, Any p7, Entity p8) -> Any` | `s48B,s48B->s48B` | **avx2_struct_by_value**: 1.0.2.1 stub unpacks by-value struct via AVX2 `vmovups ymm`: +0x0..+0x30 (48B / 6 cells), +0x30..+0x60 (48B / 6 cells). | PASS |
| `MISC::_TRANSFORM_WITH_SCALE_POINT` | `0x28BFE725421EEFC9` | `0x04D02AE0` | `(Any p0, Any p1, Any p2, Any p3, Entity p4, Vector3 p5) -> Vector3` | `s48B,v3->v3` | **avx2_struct_by_value**: 1.0.2.1 stub unpacks by-value struct via AVX2 `vmovups ymm`: +0x0..+0x30 (48B / 6 cells). | - |
| `NETWORK::_NETWORK_RESURRECT_LOCAL_PLAYER_2` | `0x38A1A230BEAB4827` | `0x04C152F0` | `(Any p0, Any p1, Any p2, Any p3, Any* p4, Any p5, Any p6, Any p7, Any* p8, Any p9, Any p10, Any p11) -> void` | `s96B->` | **avx2_struct_by_value**: 1.0.2.1 stub unpacks by-value struct via AVX2 `vmovups ymm`: +0x0..+0x60 (96B / 12 cells). | PASS |
| `SCRIPT::_TAG_GET_ALL_OF_TYPE_WITH_FILTER` | `0xDC541B712B2C9D03` | `0x04466360` | `(unsigned int p0, Any p1, Any p2, Any p3, Any p4) -> Any` | `i32,s32B->u64` | **avx2_struct_by_value**: 1.0.2.1 stub unpacks by-value struct via AVX2 `vmovups ymm`: +0x8..+0x28 (32B / 4 cells). | - |
| `TASK::TASK_FOLLOW_PAVEMENT_TO_COORD` | `0xB18F2271E4EB8ABE` | `0x044C5780` | `(Ped p0, Any p1, Any p2, Any p3, Any* p4) -> void` | `h,s32B->` | **avx2_struct_by_value**: 1.0.2.1 stub unpacks by-value struct via AVX2 `vmovups ymm`: +0x10..+0x30 (32B / 4 cells). | - |
| `TASK::TASK_LEAD_AND_CONVERSE` | `0xCC398F7355E68EE2` | `0x044C7070` | `(Entity p0, Ped p1, Any* p2, Any p3, Any p4, Any p5, Any* p6, Any p7, Any p8, Any p9, Any* p10, Any p11, Any p12, Any p13, Any* p14, Any p15, Any p16, Any p17, BOOL p18, float p19, float p20, float p21, float p22, float p23) -> void` | `h,h,s128B,b,f32,f32,f32,f32,f32->` | **avx2_struct_by_value**: 1.0.2.1 stub unpacks by-value struct via AVX2 `vmovups ymm`: +0x20..+0xA0 (128B / 16 cells). | PASS |
| `TASK::_UPDATE_TASK_LEAD_AND_CONVERSE_DATA` | `0xC554E190C71CC675` | `0x044CBE70` | `(Entity p0, Any p1, Any p2, Any p3, Any p4, int p5, Any p6, Any p7, Any p8, Any p9, Any p10, Any p11, Any p12, Any p13, Any p14, Any p15, Any p16, BOOL p17) -> void` | `h,s128B,b->` | **avx2_struct_by_value**: 1.0.2.1 stub unpacks by-value struct via AVX2 `vmovups ymm`: +0x10..+0x90 (128B / 16 cells). | - |
| `MISC::_HIT_POOL_CUE_BALL` | `0x18CF65CAE4C1D544` | `0x03E891B0` | `(int table, float angle, float power, float spin, Ped p4) -> void` | `i32,f32,f32,v2,h->` | **param_float_is_vec2**: p3 (`float spin` @ +0x18) is loaded via `vmovsd` as 64-bit packed Vector2 (`v2`), not `float`. | PASS |
| `MISC::_SET_POOL_BALL_POSITION` | `0x70B8F3167CBC667E` | `0x03E910C0` | `(int p0, int p1, float p2) -> void` | `i32,i32,v2->` | **param_float_is_vec2**: p2 (`float p2` @ +0x10) is loaded via `vmovsd` as 64-bit packed Vector2 (`v2`), not `float`. | PASS |

## 2. 64-Bit Width Mismatches (23) & Return Type Mismatches (9)

| Native | Hash | RVA | `vi-natives` Sig (`conf`) | Verified `1.0.2.1` Sig | Disassembly Proof | `dumpbin` |
| :--- | :--- | :--- | :--- | :--- | :--- | :---: |
| `COLLECTABLE::_COLLECTABLE_GET_SPAWN_MODEL` | `0xB1C45259EB284998` | `0x03CCF340` | `(Hash p0) -> Hash` (`rage.tools iter2-medium`) | `u32->u64` | **return_width_64bit_mismatch**: Return writes full 64-bit `qword` (`mov qword [ret], rax`, no `cdqe`/`movzx`/`mov eax,eax`), whereas vi-natives declares 32-bit `Hash`. | PASS |
| `MISC::_GET_DYNAMIC_PRIORITY_FOR_GUID` | `0x88F0FDBEF5048BA8` | `0x04A82EE0` | `(Entity p0) -> int` (`rage.tools estimate low`) | `h->u64` | **return_width_64bit_mismatch**: Return writes full 64-bit `qword` (`mov qword [ret], rax`, no `cdqe`/`movzx`/`mov eax,eax`), whereas vi-natives declares 32-bit `int`. | - |
| `MISC::_GET_OVERRIDE_ITEM_ID` | `0x144D456E691F7AD6` | `0x03C0BD90` | `(Hash p0) -> Hash` (`rage.tools estimate low`) | `u64->u64` | **return_width_64bit_mismatch**: Return writes full 64-bit `qword` (`mov qword [ret], rax`, no `cdqe`/`movzx`/`mov eax,eax`), whereas vi-natives declares 32-bit `Hash`. | PASS |
| `MISC::_GET_TABLE_INDEX_OF_HASH` | `0x78C1E91A6EC215A7` | `0x0445F4B0` | `(Hash p0) -> int` (`rage.tools exe-ghidra-consensus`) | `u32->u64` | **return_width_64bit_mismatch**: Return writes full 64-bit `qword` (`mov qword [ret], rax`, no `cdqe`/`movzx`/`mov eax,eax`), whereas vi-natives declares 32-bit `int`. | - |
| `MOBILE::_GET_MOBILE_PHONE_MODEL_FOR_PED` | `0xC9C4698B309482AE` | `0x04C18300` | `(Ped p0) -> Hash` (`rage.tools exe-ghidra-medium`) | `h->u64` | **return_width_64bit_mismatch**: Return writes full 64-bit `qword` (`mov qword [ret], rax`, no `cdqe`/`movzx`/`mov eax,eax`), whereas vi-natives declares 32-bit `Hash`. | PASS |
| `EVENT::_ADD_OBJECT_MODEL_MONITOR` | `0x9BB568019F752C95` | `0x03C04A70` | `(Hash p0, BOOL p1, BOOL p2) -> void` (`rage.tools iter1-medium`) | `u64,b,b->` | **param_width_64bit_mismatch**: p0 (`Hash p0` @ +0x0) is loaded as full 64-bit `qword` (`u64` pointer/64-bit hash/ID), not 32-bit `Hash`. | - |
| `MISC::GET_MODEL_DIMENSIONS` | `0x2FAB58182347222A` | `0x03E867B0` | `(Hash p0, Vector3* p1, Vector3* p2) -> void` (`corroborated`) | `u64,u64,u64->` | **param_width_64bit_mismatch**: p0 (`Hash p0` @ +0x0) is loaded as full 64-bit `qword` (`u64` pointer/64-bit hash/ID), not 32-bit `Hash`. | PASS |
| `MISC::_GET_OVERRIDE_ITEM_ID` | `0x144D456E691F7AD6` | `0x03C0BD90` | `(Hash p0) -> Hash` (`rage.tools estimate low`) | `u64->u64` | **param_width_64bit_mismatch**: p0 (`Hash p0` @ +0x0) is loaded as full 64-bit `qword` (`u64` pointer/64-bit hash/ID), not 32-bit `Hash`. | PASS |
| `MISC::_IS_ESTATE_ENTRY_ENTITY_MODEL` | `0x525936EE924FE9ED` | `0x0445F890` | `(Hash p0, Hash p1) -> BOOL` (`rage.tools estimate low`) | `u32,u64->b` | **param_width_64bit_mismatch**: p1 (`Hash p1` @ +0x8) is loaded as full 64-bit `qword` (`u64` pointer/64-bit hash/ID), not 32-bit `Hash`. | - |
| `MISC::_SYNC_GET_DATA_FOR_MODEL` | `0xDBE365C142E3A6C4` | `0x04465680` | `(Hash p0, Hash p1, Hash* p2) -> BOOL` (`rage.tools estimate low`) | `u32,u64,u64->b` | **param_width_64bit_mismatch**: p1 (`Hash p1` @ +0x8) is loaded as full 64-bit `qword` (`u64` pointer/64-bit hash/ID), not 32-bit `Hash`. | - |
| `MISC::_TRY_GET_LOCATION_ASSET` | `0x69BA2F8A74D8585D` | `0x03E92AE0` | `(int p0, Any* p1) -> BOOL` (`rage.tools estimate low`) | `u64,u64->b` | **param_width_64bit_mismatch**: p0 (`int p0` @ +0x0) is loaded as full 64-bit `qword` (`u64` pointer/64-bit hash/ID), not 32-bit `int`. | - |
| `NETWORK::NETWORK_HANDLE_FROM_MEMBER_ID` | `0x29E1A3B35F02DE41` | `0x04C14D40` | `(const char* p0, int p1) -> void` (`corroborated`) | `u64,u64->` | **param_width_64bit_mismatch**: p1 (`int p1` @ +0x8) is loaded as full 64-bit `qword` (`u64` pointer/64-bit hash/ID), not 32-bit `int`. | - |
| `NETWORK::NETWORK_HANDLE_FROM_USER_ID` | `0x078513A3232AE227` | `0x04C14E70` | `(const char* p0, int p1) -> void` (`corroborated`) | `u64,u64->` | **param_width_64bit_mismatch**: p1 (`int p1` @ +0x8) is loaded as full 64-bit `qword` (`u64` pointer/64-bit hash/ID), not 32-bit `int`. | - |
| `NETWORK::_NETWORK_SPAWN_CONFIG_SET_UNIT_SIZE_FROM_ITEM` | `0x086F87AEE620131E` | `0x04C15BA0` | `(Hash p0) -> void` (`rage.tools iter2-medium`) | `u64->` | **param_width_64bit_mismatch**: p0 (`Hash p0` @ +0x0) is loaded as full 64-bit `qword` (`u64` pointer/64-bit hash/ID), not 32-bit `Hash`. | - |
| `PROPSET::_GET_ENTITIES_FROM_PROP_SET` | `0x9F01F96A8C7D8E49` | `0x044FF160` | `(Entity p0, ItemSet p1, Hash p2, BOOL p3, BOOL p4) -> int` (`rage.tools listing-guess`) | `h,i32,u64,b,b->i32` | **param_width_64bit_mismatch**: p2 (`Hash p2` @ +0x18) is loaded as full 64-bit `qword` (`u64` pointer/64-bit hash/ID), not 32-bit `Hash`. | - |
| `TASK::GET_PROP_FOR_SCENARIO_POINT` | `0x7B50C4B17652077A` | `0x0445E920` | `(Entity scenarioPoint, Hash modelHash) -> Entity` (`rage.tools exe-ghidra-official`) | `h,u64->h` | **param_width_64bit_mismatch**: p1 (`Hash modelHash` @ +0x10) is loaded as full 64-bit `qword` (`u64` pointer/64-bit hash/ID), not 32-bit `Hash`. | PASS |
| `TASK::TASK_CONFRONT` | `0x20A33A96C5D5DF8E` | `0x044C4A10` | `(Ped p0, int p1) -> BOOL` (`corroborated`) | `h,u64->b` | **param_width_64bit_mismatch**: p1 (`int p1` @ +0x10) is loaded as full 64-bit `qword` (`u64` pointer/64-bit hash/ID), not 32-bit `int`. | - |
| `TASK::TASK_FLEE_COORD` | `0x40B49B1BA7BD7DB7` | `0x044C5010` | `(Ped p0, Vector3 p1, int p2, int p3) -> void` (`corroborated`) | `h,v3,i32,u64->` | **param_width_64bit_mismatch**: p3 (`int p3` @ +0x28) is loaded as full 64-bit `qword` (`u64` pointer/64-bit hash/ID), not 32-bit `int`. | - |
| `TASK::TASK_FLEE_PED` | `0x9202831602BAE8A5` | `0x044C5260` | `(Ped p0, Ped p1, int p2, int p3) -> void` (`corroborated`) | `h,h,i32,u64->` | **param_width_64bit_mismatch**: p3 (`int p3` @ +0x28) is loaded as full 64-bit `qword` (`u64` pointer/64-bit hash/ID), not 32-bit `int`. | - |
| `TASK::TASK_GRAPPLE` | `0x310515848865D005` | `0x044C67F0` | `(int p0) -> int` (`corroborated`) | `u64->i32` | **param_width_64bit_mismatch**: p0 (`int p0` @ +0x0) is loaded as full 64-bit `qword` (`u64` pointer/64-bit hash/ID), not 32-bit `int`. | - |
| `TASK::TASK_PUT_PED_DIRECTLY_INTO_GRAPPLE` | `0x776285A45FA0C0DF` | `0x044C7D80` | `(int p0) -> void` (`corroborated`) | `u64->` | **param_width_64bit_mismatch**: p0 (`int p0` @ +0x0) is loaded as full 64-bit `qword` (`u64` pointer/64-bit hash/ID), not 32-bit `int`. | - |
| `TASK::TASK_PUT_PED_DIRECTLY_INTO_MELEE` | `0x789001C6E3932EB5` | `0x044C7DD0` | `(int p0) -> void` (`corroborated`) | `u64->` | **param_width_64bit_mismatch**: p0 (`int p0` @ +0x0) is loaded as full 64-bit `qword` (`u64` pointer/64-bit hash/ID), not 32-bit `int`. | - |
| `TASK::_GET_PED_FLAG_FOR_ITEM_INTERACTION` | `0xD081442414BA38CE` | `0x04BF4680` | `(int item_interaction, int flag) -> BOOL` (`rage.tools exe-ghidra-consensus-3`) | `i32,u64->b` | **param_width_64bit_mismatch**: p1 (`int flag` @ +0x8) is loaded as full 64-bit `qword` (`u64` pointer/64-bit hash/ID), not 32-bit `int`. | - |
| `MISC::_GET_ACTIVE_GUID_TYPE` | `0x5EDFE108B19BE3E9` | `0x04A81A90` | `(Entity p0) -> int` (`rage.tools estimate low`) | `h->b` | **return_type_mismatch**: Return is normalized `BOOL` (`movzx eax, al`), whereas vi-natives declares `int`. | - |
| `MISC::_GET_CONTENT_LOCATION_STATE` | `0xAD99F2BEBF0B1BA8` | `0x03CD1190` | `(int location) -> int` (`rage.tools exe-ghidra-consensus-3`) | `i32->b` | **return_type_mismatch**: Return is normalized `BOOL` (`movzx eax, al`), whereas vi-natives declares `int`. | - |
| `MISC::_GET_ESCALATION_CHARACTERS` | `0x6FE0A6811EB17395` | `0x03C0ABF0` | `(Hash p0) -> int` (`rage.tools estimate low`) | `u32->b` | **return_type_mismatch**: Return is normalized `BOOL` (`movzx eax, al`), whereas vi-natives declares `int`. | - |
| `MISC::_GET_LOOTED_FLAGS_OF_COMPOUND` | `0x58257ED08C62A66A` | `0x03C0B860` | `(Hash p0) -> int` (`rage.tools iter2-medium`) | `u32->b` | **return_type_mismatch**: Return is normalized `BOOL` (`movzx eax, al`), whereas vi-natives declares `int`. | - |
| `MISC::_GET_PAUSE_STATE_FLAGS` | `0x720E1FEEB8C2F549` | `0x03E86BE0` | `() -> int` (`rage.tools estimate low`) | `->b` | **return_type_mismatch**: Return is normalized `BOOL` (`movzx eax, al`), whereas vi-natives declares `int`. | PASS |
| `MISC::_LAUNCH_GAME_MODE` | `0xEC53DB2D723600CC` | `0x03C0F4D0` | `(Hash gameModeHash) -> int` (`rage.tools exe-ghidra-adjudicated`) | `u32->b` | **return_type_mismatch**: Return is normalized `BOOL` (`movzx eax, al`), whereas vi-natives declares `int`. | PASS |
| `NETWORK::_GET_LIST_OF_ONLINE_ITEMS` | `0x2721C52BC1154ECB` | `0x04C134F0` | `(Any* p0) -> int` (`rage.tools estimate low`) | `u64->b` | **return_type_mismatch**: Return is normalized `BOOL` (`movzx eax, al`), whereas vi-natives declares `int`. | - |
| `NETWORK::_GET_SUBSCRIPTION_STATUS` | `0x895D8AE7D61C50ED` | `0x04C13D20` | `() -> int` (`rage.tools estimate low`) | `->b` | **return_type_mismatch**: Return is normalized `BOOL` (`movzx eax, al`), whereas vi-natives declares `int`. | - |
| `SOCIALCLUB::_SC_INBOX_GET_MESSAGES_MARKED` | `0x0C0E746EFC703F7D` | `0x04C16610` | `(Hash p0) -> BOOL` (`rage.tools iter2-medium`) | `u32->u32` | **return_type_mismatch**: Return is 32-bit integer `u32` (no `movzx al` / `vmovss`), whereas vi-natives declares `BOOL`. | PASS |

## 3. Dead NOOP Stubs (31) & Hardcoded Constant-After-Call Stubs (10)

Notice that in offline/single-player Xbox Series `1.0.2.1`, **26** `NETWORK::` stubs are compiled out into pure 57B void NOOPs or 73B hardcoded-constant returns (`0`, `1`, or `255` = invalid player index). `MISC::IS_PROSPERO_VERSION` is a frameless 36B leaf returning `0` (Scarlett build), `TASK::IS_PED_BEING_ARRESTED` resolves the `CPed*` handle via `0x14526E340` and discards it to return `0`, and `VOLUME::_CREATE_SPEED_VOLUME` calls `0x1422106E0` and unconditionally returns `-1`.

| Native | Hash | RVA | Category | `vi-natives` Sig | Verified `1.0.2.1` Sig | Detail |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `NETWORK::NETWORK_BAIL` | `0x12B59CE98E74147F` | `0x04C14800` | `noop_void_stub` | `(Any p0) -> void` | `_->` | 1.0.2.1 handler (57B) is a pure NOOP (profiler lock/unlock only, zero impl call, all 1 arg cell(s) ignored). |
| `NETWORK::NETWORK_HANDLE_FROM_FRIEND` | `0x281E882D2BA347E8` | `0x04C14D00` | `noop_void_stub` | `(int p0, Any* p1) -> void` | `_,_->` | 1.0.2.1 handler (57B) is a pure NOOP (profiler lock/unlock only, zero impl call, all 2 arg cell(s) ignored). |
| `NETWORK::NETWORK_REQUEST_CONTROL_OF_NETWORK_ID` | `0xD050042F598F4C99` | `0x04C152B0` | `noop_void_stub` | `(Entity p0) -> void` | `h->` | 1.0.2.1 handler (57B) is a pure NOOP (profiler lock/unlock only, zero impl call, all 2 arg cell(s) ignored). |
| `NETWORK::NETWORK_UNREGISTER_NETWORKED_ENTITY` | `0x446FC7298C97197C` | `0x04C15EC0` | `noop_void_stub` | `(Entity p0) -> void` | `h->` | 1.0.2.1 handler (57B) is a pure NOOP (profiler lock/unlock only, zero impl call, all 2 arg cell(s) ignored). |
| `NETWORK::REMOVE_ALL_STICKY_BOMBS_FROM_ENTITY` | `0x47D536F28EAECA0B` | `0x04C16250` | `noop_void_stub` | `(Any p0, Any p1) -> void` | `_,_->` | 1.0.2.1 handler (57B) is a pure NOOP (profiler lock/unlock only, zero impl call, all 2 arg cell(s) ignored). |
| `NETWORK::SET_NETWORK_ID_EXISTS_ON_ALL_MACHINES` | `0x77059C371FA17E57` | `0x04C16F00` | `noop_void_stub` | `(Entity p0, BOOL p1) -> void` | `h,_->` | 1.0.2.1 handler (57B) is a pure NOOP (profiler lock/unlock only, zero impl call, all 3 arg cell(s) ignored). |
| `NETWORK::_NETWORK_SET_REPLICATED_OBJECT_FLAGS` | `0xB84489C0821288C7` | `0x04C15430` | `noop_void_stub` | `(Any p0, BOOL flag1, BOOL flag2) -> void` | `_,_,_->` | 1.0.2.1 handler (57B) is a pure NOOP (profiler lock/unlock only, zero impl call, all 3 arg cell(s) ignored). |
| `NETWORK::_SET_LOCAL_PED_NETWORK_VISIBLE` | `0x0A928622DD3031B6` | `0x04C16E00` | `noop_void_stub` | `(Ped p0, BOOL p1) -> void` | `h,_->` | 1.0.2.1 handler (57B) is a pure NOOP (profiler lock/unlock only, zero impl call, all 3 arg cell(s) ignored). |
| `NETWORK::_UNREGISTER_REPLICATED_OBJECT` | `0xE62A9E552D9C4407` | `0x04C180E0` | `noop_void_stub` | `(Any p0) -> void` | `_->` | 1.0.2.1 handler (57B) is a pure NOOP (profiler lock/unlock only, zero impl call, all 1 arg cell(s) ignored). |
| `SCRIPT::_TAG_INIT` | `0xDC67136955DC0E13` | `0x04467D60` | `noop_void_stub` | `(Any p0) -> void` | `_->` | 1.0.2.1 handler (57B) is a pure NOOP (profiler lock/unlock only, zero impl call, all 1 arg cell(s) ignored). |
| `TASK::SET_COVER_TASK_TARGET` | `0x32EE013EC1515AEE` | `0x044C2BC0` | `noop_void_stub` | `(Any p0, Any p1, Any p2, Any p3, Any p4, Any p5, Any p6, Any p7) -> void` | `_,_,_,_,_,_,_,_->` | 1.0.2.1 handler (57B) is a pure NOOP (profiler lock/unlock only, zero impl call, all 8 arg cell(s) ignored). |
| `MISC::IS_PROSPERO_VERSION` | `0xA45AD5720492E7C4` | `0x03E8C580` | `noop_const_stub` | `() -> int` | `->i32` | 1.0.2.1 handler (36B) makes no impl call and writes hardcoded constant `0` directly to `[ctx+8]`. |
| `MISC::_IS_FRONTEND_FADING` | `0x128B4AF1E366DE4D` | `0x03E8BCB0` | `noop_const_stub` | `() -> BOOL` | `->b` | 1.0.2.1 handler (73B) makes no impl call and writes hardcoded constant `0` directly to `[ctx+8]`. |
| `NETWORK::NETWORK_CAN_BAIL` | `0x7B86339EA7F31BBC` | `0x04C148A0` | `noop_const_stub` | `() -> int` | `->i32` | 1.0.2.1 handler (73B) makes no impl call and writes hardcoded constant `0` directly to `[ctx+8]`. |
| `NETWORK::NETWORK_CHECK_ACCESS_AND_ALERT_IF_FAIL` | `0x8B21E109D57EED56` | `0x04C14960` | `noop_const_stub` | `() -> int` | `->i32` | 1.0.2.1 handler (73B) makes no impl call and writes hardcoded constant `0` directly to `[ctx+8]`. |
| `NETWORK::NETWORK_GET_ENTITY_IS_NETWORKED` | `0xB8623387387D86A6` | `0x04C14A70` | `noop_const_stub` | `(Entity p0) -> int` | `h->i32` | 1.0.2.1 handler (73B) makes no impl call and writes hardcoded constant `0` directly to `[ctx+8]`. |
| `NETWORK::NETWORK_GET_PLAYER_FROM_GAMER_HANDLE` | `0x0A5F5B6231A09763` | `0x04C14BB0` | `noop_const_stub` | `(Any* p0) -> int` | `_->i32` | 1.0.2.1 handler (73B) makes no impl call and writes hardcoded constant `255` directly to `[ctx+8]`. |
| `NETWORK::NETWORK_GET_THIS_SCRIPT_IS_NETWORK_SCRIPT` | `0x9616ACA1D6EF9966` | `0x04C14CB0` | `noop_const_stub` | `() -> int` | `->i32` | 1.0.2.1 handler (73B) makes no impl call and writes hardcoded constant `0` directly to `[ctx+8]`. |
| `NETWORK::NETWORK_HAS_CONTROL_OF_NETWORK_ID` | `0x1FDEAE79B2C9F8F0` | `0x04C14EE0` | `noop_const_stub` | `(Entity p0) -> int` | `h->i32` | 1.0.2.1 handler (73B) makes no impl call and writes hardcoded constant `1` directly to `[ctx+8]`. |
| `NETWORK::NETWORK_IS_HOST_OF_THIS_SCRIPT` | `0x19F9E54A7C32665E` | `0x04C15040` | `noop_const_stub` | `() -> int` | `->i32` | 1.0.2.1 handler (73B) makes no impl call and writes hardcoded constant `1` directly to `[ctx+8]`. |
| `NETWORK::NETWORK_IS_IN_TUTORIAL_SESSION` | `0x3BCD389ECE902BE9` | `0x04C15090` | `noop_const_stub` | `() -> int` | `->i32` | 1.0.2.1 handler (73B) makes no impl call and writes hardcoded constant `0` directly to `[ctx+8]`. |
| `NETWORK::NETWORK_IS_SIGNED_ONLINE` | `0x68F3A3FA45CE9514` | `0x04C15260` | `noop_const_stub` | `() -> int` | `->i32` | 1.0.2.1 handler (73B) makes no impl call and writes hardcoded constant `0` directly to `[ctx+8]`. |
| `NETWORK::_CAN_ACCESS_MULTIPLAYER` | `0x6DB0EED6AECC307E` | `0x04C12540` | `noop_const_stub` | `() -> BOOL` | `->b` | 1.0.2.1 handler (73B) makes no impl call and writes hardcoded constant `0` directly to `[ctx+8]`. |
| `NETWORK::_GET_LOCAL_ID_OF_REPLICATED_OBJECT` | `0xF4E94F908573B33D` | `0x04C13550` | `noop_const_stub` | `(Any p0) -> int` | `_->i32` | 1.0.2.1 handler (73B) makes no impl call and writes hardcoded constant `0` directly to `[ctx+8]`. |
| `NETWORK::_GET_PHYSICAL_ENTITY_OWNER_PLAYER` | `0x3DF2532E5ACD9A72` | `0x03C0BFE0` | `noop_const_stub` | `(Entity p0) -> Player` | `h->i32` | 1.0.2.1 handler (73B) makes no impl call and writes hardcoded constant `255` directly to `[ctx+8]`. |
| `NETWORK::_HAS_CONTROL_OF_REPLICATED_OBJECT` | `0x3B2296A3689A826F` | `0x04C13E90` | `noop_const_stub` | `(Any p0) -> BOOL` | `_->b` | 1.0.2.1 handler (73B) makes no impl call and writes hardcoded constant `1` directly to `[ctx+8]`. |
| `NETWORK::_IS_REPLICATED_OBJECT_LOCAL` | `0x92C37C7C312577E2` | `0x04C14390` | `noop_const_stub` | `(Any p0) -> BOOL` | `_->b` | 1.0.2.1 handler (73B) makes no impl call and writes hardcoded constant `1` directly to `[ctx+8]`. |
| `NETWORK::_IS_REPLICATED_OBJECT_REGISTERED` | `0x217B4D9EE3A7E6BB` | `0x04C143E0` | `noop_const_stub` | `(Any p0) -> BOOL` | `_->b` | 1.0.2.1 handler (73B) makes no impl call and writes hardcoded constant `0` directly to `[ctx+8]`. |
| `NETWORK::_NETWORK_GET_ENTITY_OWNER` | `0xBC36A7C1593F878B` | `0x04C14AC0` | `noop_const_stub` | `(Entity p0) -> int` | `h->i32` | 1.0.2.1 handler (73B) makes no impl call and writes hardcoded constant `255` directly to `[ctx+8]`. |
| `NETWORK::_NETWORK_GET_FRIEND_COUNT` | `0xFABC43C22287F902` | `0x04C14B10` | `noop_const_stub` | `() -> int` | `->i32` | 1.0.2.1 handler (73B) makes no impl call and writes hardcoded constant `0` directly to `[ctx+8]`. |
| `TASK::IS_PED_BEING_ARRESTED` | `0xBA0129776F5F60C5` | `0x044C0500` | `noop_const_stub` | `(Ped p0) -> int` | `h->i32` | 1.0.2.1 handler (107B) makes no impl call and writes hardcoded constant `0` directly to `[ctx+8]`. |
| `MISC::_CONDITION_GET_DATA` | `0xCF7B019CE3A92DC9` | `0x03CCF760` | `const_return_after_call` | `(Hash p0, Any* p1) -> BOOL` | `u32,u64->b` | 1.0.2.1 handler calls impl `0x143CE9CB0`, discards its return value, and unconditionally writes hardcoded constant `1` to `[ctx+8]`. |
| `MISC::_GET_PROGRESS_DATA_OF_COMPOUND` | `0xF775795FF626DC2A` | `0x03C0C150` | `const_return_after_call` | `(Hash compound, Any* outData) -> BOOL` | `u32,u64->b` | 1.0.2.1 handler calls impl `0x143C2DEB0`, discards its return value, and unconditionally writes hardcoded constant `1` to `[ctx+8]`. |
| `MISC::_GET_SPAWN_TIMINGS_OF_COMPOUNDS` | `0x8F3A432BAA08CFCE` | `0x03C0C700` | `const_return_after_call` | `(Any* p0) -> BOOL` | `u64->b` | 1.0.2.1 handler calls impl `0x145EFBCF0`, discards its return value, and unconditionally writes hardcoded constant `1` to `[ctx+8]`. |
| `MISC::_REMOVE_AREA` | `0x375442F85CEAD890` | `0x03C1A390` | `const_return_after_call` | `(int area) -> int` | `i32->i32` | 1.0.2.1 handler calls impl `0x141397590`, discards its return value, and unconditionally writes hardcoded constant `0` to `[ctx+8]`. |
| `MISC::_UNAPPLY_LOCATION_GROUP` | `0x9DBD999782D7B7F1` | `0x03CD9950` | `const_return_after_call` | `(Hash p0, Any* p1, int p2) -> int` | `u32,xmm16->i32` | 1.0.2.1 handler calls impl `0x143CDB790`, discards its return value, and unconditionally writes hardcoded constant `0` to `[ctx+8]`. |
| `NETWORK::_NETWORK_GET_DISPLAY_NAME_FROM_HANDLE` | `0xE469432E8083F500` | `0x04C14A10` | `const_return_after_call` | `(Any* gamerHandle, Any* outName) -> int` | `u64,u64->i32` | 1.0.2.1 handler calls impl `0x144C1DF70`, discards its return value, and unconditionally writes hardcoded constant `0` to `[ctx+8]`. |
| `TASK::TASK_GRAPPLE` | `0x310515848865D005` | `0x044C67F0` | `const_return_after_call` | `(int p0) -> int` | `u64->i32` | 1.0.2.1 handler calls impl `0x1444E5030`, discards its return value, and unconditionally writes hardcoded constant `1` to `[ctx+8]`. |
| `TASK::TASK_MELEE` | `0x4C72E4F5B7D3662F` | `0x044C7610` | `const_return_after_call` | `(Any p0) -> int` | `u64->i32` | 1.0.2.1 handler calls impl `0x1444E1560`, discards its return value, and unconditionally writes hardcoded constant `1` to `[ctx+8]`. |
| `TASK::_MARK_ANIM_ITEM_USED` | `0x2EBDAACF261592AA` | `0x04952DB0` | `const_return_after_call` | `(int p0, Vector3 p1) -> int` | `i32,v3->i32` | 1.0.2.1 handler calls impl `0x145820430`, discards its return value, and unconditionally writes hardcoded constant `1` to `[ctx+8]`. |
| `VOLUME::_CREATE_SPEED_VOLUME` | `0x51891F834418971C` | `0x04A801A0` | `const_return_after_call` | `(Any p0, Vector3 p1, Vector3 p2, Vector3 p3, Any p4, Any p5, Any p6, BOOL p7, BOOL p8) -> Volume` | `_,v3,v3,v3,_,_,_,_,_->i32` | 1.0.2.1 handler calls impl `0x1422106E0`, discards its return value, and unconditionally writes hardcoded constant `-1` to `[ctx+8]`. |

## 4. Skipped Internal Slots (24), Unused Trailing Params (26) & `ScenarioPoint` Low-Qword ABI (11)

### 4.1 Skipped Internal Argument Slots (24)

| Native | Hash | RVA | Verified `1.0.2.1` Sig | Skipped Internal Slot(s) |
| :--- | :--- | :--- | :--- | :--- |
| `ANIMSCRIPT::_ANIMSCRIPT_APPLY_ENTITY_ANIM_PARAM` | `0x433592D1FAC6828F` | `0x03182750` | `u32,u64,_,u64,_,_,u64->b` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x10 (Any p2), +0x20 (Any p4), +0x28 (BOOL p5). |
| `EVENT::_FIRE_GAME_EVENT_WITH_PARAMS` | `0x17B3E5EBDB922FB6` | `0x044BE350` | `u32,_,h,_,i32,u64,i32,_,b,h,i32->` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x8 (int p1), +0x20 (Any p3), +0x40 (BOOL p7). |
| `MISC::_FIND_BEST_RESPAWN_POINT_ASYNC` | `0xC362C39E29C959CE` | `0x03C18EB0` | `i32,f32,i32,v3,_,u64,i32->u64` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x28 (int kind). |
| `MISC::_TELEMETRY_FAST_TRAVEL` | `0x316D9E331851B805` | `0x044CAD90` | `_,u32->` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x0 (Hash p0). |
| `MISC::_TRY_GET_MATCHING_DISPLAY_MEDIA_WITH_FILTER` | `0x8B0CFD21E25B51C4` | `0x03E92D90` | `u64,u64,_,u32,i32,i32,u64,b->b` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x10 (Any p2). |
| `MOBILE::_CREATE_MOBILE_PHONE_FOR_PED` | `0x2EFDEBB5CEDC5AA1` | `0x04C12940` | `h,_,i32,f32,b,u64,b->` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x10 (BOOL p1). |
| `NETWORK::NETWORK_HANDLE_FROM_PLAYER` | `0x938C494CC7714D47` | `0x04C14DB0` | `_,u64->` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x0 (Any p0). |
| `NETWORK::NETWORK_RESURRECT_LOCAL_PLAYER` | `0x557C530415DC3B61` | `0x04C15360` | `v3,f32,i32,_,h,b->` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x20 (BOOL p3). |
| `NETWORK::_NETWORK_CAN_USE_ONLINE_PRIVILEGE` | `0x5FC24D5E36ADEC2C` | `0x04C148F0` | `_,u64,i32->b` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x0 (BOOL p0). |
| `NETWORK::_REGISTER_REPLICATED_OBJECT_ASYNC` | `0xDD0A6164C4CC9BD9` | `0x04C161B0` | `_,_,_,u64,i32->u64` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x0 (Any p0), +0x8 (Hash p1), +0x10 (Any p2). |
| `TASK::CREATE_SCENARIO_POINT_HASH_ATTACHED_TO_ENTITY` | `0x658BF9B286B54EC8` | `0x0445D0D0` | `h,h,u32,v3,f32,_,f32,b->h` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x40 (Any p5). |
| `TASK::TASK_FOLLOW_AND_CONVERSE_WITH_PED` | `0x18C6D4AAB7600333` | `0x044C5450` | `h,h,_,_,f32,f32,u64,f32,f32,f32,f32,i32,h->` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x20 (BOOL p2), +0x28 (BOOL p3). |
| `TASK::TASK_INVESTIGATE` | `0xF2D80404A37AEBAB` | `0x044C6D90` | `h,v3,_,i32->` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x20 (Any p2). |
| `TASK::TASK_PUT_PED_DIRECTLY_INTO_COVER` | `0x941E0131BE8DC6C1` | `0x044C7CF0` | `h,v3,i32,b,_,_,_,i32,_,b,_->` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x30 (float p4), +0x38 (BOOL p5), +0x40 (BOOL p6), +0x50 (BOOL p8). |
| `TASK::TASK_TURN_PED_TO_FACE_ENTITY` | `0xEEACAC53A52DC2BF` | `0x044C87F0` | `h,h,i32,_,f32,_->` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x28 (float p3). |
| `TASK::_FIND_SCENARIO_POINTS_IN_SCRIPT_AREA` | `0x654F5B4D56EE660C` | `0x0445D820` | `i32,u64,u32,b,_,_,b->` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x20 (BOOL p4), +0x28 (BOOL p5). |
| `TASK::_FIND_SCENARIO_POINTS_IN_VOLUME` | `0xD0C86B82471DEC2F` | `0x0445D890` | `i32,u64,u32,b,_,_,b->` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x20 (BOOL p4), +0x28 (BOOL p5). |
| `TASK::_TASK_PED_REMOVE_HELMET` | `0x03660B6150CC4169` | `0x04BFA170` | `h,b,_,i32,b->b` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x18 (BOOL p2). |
| `TASK::_TASK_PUT_PED_DIRECTLY_INTO_COVER_FROM_TARGET` | `0x460656842075A7AA` | `0x044C7C10` | `h,h,h,v3,v3,i32,b,_,_,_,i32,_,b,_->` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x60 (float p7), +0x68 (BOOL p8), +0x70 (BOOL p9), +0x80 (BOOL p11). |
| `TASK::_TASK_RAPPEL_DOWN_WALL` | `0x8F32D78F7BC2CA1D` | `0x044C7E20` | `h,v3,v3,_,h->` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x10 (Vector3 p1), +0x18, +0x20 (Vector3 p2), +0x28, +0x30 (float p3). |
| `VOLUME::_RESET_VOLUME_RESTRICTION_FLAG` | `0xE1B0BCC79A07F917` | `0x0446A030` | `i32,i32,_,b->u32` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x10 (Any unused). |
| `VOLUME::_RESET_VOLUME_RESTRICTION_TYPE` | `0x1C5FD52FA5B1E5BE` | `0x0446A090` | `i32,i32,_,b->u32` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x10 (BOOL p2). |
| `VOLUME::_SET_VOLUME_RESTRICTION_FLAG` | `0x6879640220779097` | `0x0446A4C0` | `i32,i32,_,b->u32` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x10 (Any unused). |
| `VOLUME::_SET_VOLUME_RESTRICTION_TYPE` | `0x8028CA454FC6BBFA` | `0x0446A520` | `i32,i32,_,b->u32` | Internal arg slot(s) completely unread by 1.0.2.1 stub while later slots ARE read: +0x10 (BOOL p2). |

### 4.2 Unused Trailing Parameters (26)

| Native | Hash | RVA | Verified `1.0.2.1` Sig | Ignored Trailing Slot(s) |
| :--- | :--- | :--- | :--- | :--- |
| `ANIMSCRIPT::_GET_ANIM_SCRIPT_DATA` | `0xC4B8BF0E06733F78` | `0x02BB2D30` | `u32,_->u64` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x8 (BOOL p1). |
| `MISC::_HAS_MAP_STATE_PENDING_CHANGE` | `0x6D433D5A67282592` | `0x03C19C00` | `u32,_->b` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x8 (BOOL p1). |
| `MISC::_TELEMETRY_CREATE_UNIQUE_ID` | `0x7BF16C28C4E2235D` | `0x044CAAF0` | `i32,_,_,_->u64` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x8 (Any p1), +0x10 (Any p2), +0x18 (BOOL p3). |
| `MISC::_TELEMETRY_EVENT_CREATE` | `0x4B199C58F61C802A` | `0x044CAB40` | `u32,_->u32` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x8 (BOOL p1). |
| `MISC::_TEXT_LABEL_TO_STRING` | `0x1DB1E7D1420C2FDB` | `0x03E928F0` | `u64,_->u64` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x8 (Any p1). |
| `NETWORK::NETWORK_SET_VEHICLE_DRIVEN_LOCATION` | `0x07B414C1EA578383` | `0x04C154C0` | `_->` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x0 (BOOL p0). |
| `NETWORK::_NETWORK_ACTIVITY_REPORT_RESULT` | `0x58BECE7D02A750A7` | `0x04C14700` | `u32,_,_,_->` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x8 (int p1), +0x10 (BOOL p2), +0x18 (int p3). |
| `NETWORK::_NETWORK_CHECK_PRIVILEGE_FOR_GAMER_HANDLE` | `0x7CA254F9DFD62ED1` | `0x04C149B0` | `u64,_->u32` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x8 (int p1). |
| `PROPSET::_DELETE_PROP_SET` | `0xAA26284BA753E8C5` | `0x044FE200` | `h,b,_->` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x18 (BOOL p2). |
| `TASK::GET_SCRIPT_TASK_STATUS` | `0x79CD772A880E4147` | `0x044BF470` | `h,u32,_->i32` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x18 (BOOL unused). |
| `TASK::TASK_CLIMB` | `0xBCAEED0E7626033D` | `0x044C4720` | `h,_->` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x10 (BOOL p1). |
| `TASK::TASK_COMBAT_ANIMAL_CHARGE_PED` | `0x30660C9711C55BEB` | `0x044C4780` | `h,h,_,_->` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x20 (Any p2), +0x28 (BOOL p3). |
| `TASK::TASK_JUMP` | `0xFB1F984EF51BF79E` | `0x044C6EF0` | `h,_->` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x10 (BOOL p1). |
| `TASK::TASK_PARACHUTE` | `0x68117E542D0E3AC3` | `0x044C7670` | `h,_,_->` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x10 (BOOL p1), +0x18 (BOOL p2). |
| `TASK::TASK_POLICE` | `0xA3F46D34A1C2DB17` | `0x04BFA1E0` | `h,_->b` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x10 (BOOL p1). |
| `TASK::TASK_PUT_PED_DIRECTLY_INTO_COVER` | `0x941E0131BE8DC6C1` | `0x044C7CF0` | `h,v3,i32,b,_,_,_,i32,_,b,_->` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x60 (BOOL p10). |
| `TASK::TASK_RELOAD_WEAPON` | `0xA94632D29D2D6E90` | `0x044C7F90` | `h,_->` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x10 (BOOL p1). |
| `TASK::TASK_SHOCKING_EVENT_REACT` | `0x27C7F9A4BADBE634` | `0x044C83B0` | `h,i32,_->` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x18 (BOOL p2). |
| `TASK::TASK_SKY_DIVE` | `0x1AC94F5F9FE8C930` | `0x044C8480` | `h,_->` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x10 (BOOL p1). |
| `TASK::TASK_TURN_PED_TO_FACE_ENTITY` | `0xEEACAC53A52DC2BF` | `0x044C87F0` | `h,h,i32,_,f32,_->` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x38 (float p5). |
| `TASK::_GET_SCENARIO_POINT_TIME_TILL_PED_LEAVES` | `0x4A471F8B5A8B1353` | `0x0445F110` | `u64,_->f32` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x8 (Any p1). |
| `TASK::_GET_VEHICLE_SCRIPT_TASK_STATUS` | `0x4A9663B789EF56CA` | `0x044BF750` | `h,i32,_->u32` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x18 (BOOL unused). |
| `TASK::_SELECT_ANIM_ITEM` | `0x3CF3A8C6822394F8` | `0x04952B90` | `i32,v3,i32,i32,i32,i32,f32,u64,i32,i32,i32,i32,i32,i32,i32,i32,u64,i32,_,_->i32` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x98 (Any p18), +0xA0 (BOOL p19). |
| `TASK::_TASK_PUT_PED_DIRECTLY_INTO_COVER_FROM_TARGET` | `0x460656842075A7AA` | `0x044C7C10` | `h,h,h,v3,v3,i32,b,_,_,_,i32,_,b,_->` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x90 (BOOL p13). |
| `VOLUME::_CREATE_ANTI_GRIEF_VOLUME` | `0xEA99CA4EF14873D4` | `0x04A800C0` | `u32,v3,v3,v3,_->i32` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x38 (BOOL p4). |
| `VOLUME::_CREATE_SPEED_VOLUME` | `0x51891F834418971C` | `0x04A801A0` | `_,v3,v3,v3,_,_,_,_,_->i32` | Trailing arg slot(s) completely unread/ignored by 1.0.2.1 stub: +0x0 (Any p0), +0x8 (Vector3 p1), +0x10, +0x18 (Vector3 p2), +0x20, +0x28 (Vector3 p3), +0x30, +0x38 (Any p4), +0x40 (Any p5), +0x48 (Any p6), +0x50 (BOOL p7), +0x58 (BOOL p8). |

### 4.3 `ScenarioPoint` 16-Byte Handle Low-Qword ABI (11)

All 11 remaining `TASK::*SCENARIO*` stubs take a 2-cell (16B) `ScenarioPoint` handle on the script stack while reading only the low 8-byte `qword [args+0x0]` (matching the 8 scenario-point stubs documented in `graphics-script-tasks-1.0.2.1.md`):

| Native | Hash | RVA | `vi-natives` Sig | Verified `1.0.2.1` Sig |
| :--- | :--- | :--- | :--- | :--- |
| `TASK::DOES_SCENARIO_POINT_EXIST` | `0x69186B2E7BEB8A53` | `0x04461EF0` | `(Entity p0) -> BOOL` | `h->b` |
| `TASK::GET_PROP_FOR_SCENARIO_POINT` | `0x7B50C4B17652077A` | `0x0445E920` | `(Entity scenarioPoint, Hash modelHash) -> Entity` | `h,u64->h` |
| `TASK::_GET_ATTACHED_ENTITY_ID_OF_SCENARIO_POINT` | `0x48F99BB6E9DD9D4D` | `0x0445DB00` | `(Entity p0) -> unsigned int` | `h->u32` |
| `TASK::_GET_SCENARIO_POINT_ATTACHED_MODEL_SET` | `0xDA0E3E5D29E9B856` | `0x0445EED0` | `(Entity scenarioPoint) -> Hash` | `h->i32` |
| `TASK::_GET_SCENARIO_POINT_DIRECTION` | `0xB4557A3C46C158E7` | `0x0445EFB0` | `(Entity p0, BOOL p1) -> float` | `h,b->f32` |
| `TASK::_GET_SCENARIO_POINT_ENTITY` | `0x1682C3978B98E9A1` | `0x0445F020` | `(Entity scenarioPoint) -> Entity` | `h->h` |
| `TASK::_IS_SCENARIO_INFO_FLAG_SET` | `0xCAE602E79CABC8C5` | `0x044601D0` | `(Entity p0, int p1) -> BOOL` | `h,i32->b` |
| `TASK::_IS_SCENARIO_OCCUPIED` | `0x33332A5EA41F82F3` | `0x04460230` | `(Entity scenarioPoint, BOOL onlyUsersActuallyAtScenario) -> BOOL` | `h,b->b` |
| `TASK::_SET_SCENARIO_POINT_MISSION_CRITICAL` | `0x43E850F1523BAFEF` | `0x04462890` | `(Entity p0, BOOL p1) -> void` | `h,b->` |
| `TASK::_SET_SCENARIO_POINT_PED_SPAWNING` | `0x9AC9E12458B86049` | `0x044628E0` | `(Entity p0, BOOL p1) -> void` | `h,b->` |
| `TASK::_SET_SCENARIO_POINT_RADIUS` | `0xA8D808BA0CA20D9C` | `0x04462930` | `(Entity scenarioPoint, float radius) -> void` | `h,f32->` |

## 5. Parameter Width & Type Mismatches (42)

Includes narrow 8-bit (`u8`) and 16-bit (`u16`) integer unpacks, `BOOL` vs `int`, `float` vs `int`, and 16-byte `xmmword` span/struct merges (`ANIMSCRIPT::_ANIMSCRIPT_SET_VECTOR_PARAMS`, `MISC::_SET_PERSISTENT_HASH_LIST_ACTIVE`, `MISC::_UNAPPLY_LOCATION_GROUP`):

| Native | Hash | RVA | `vi-natives` Sig | Verified `1.0.2.1` Sig | Detail |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `ANIMSCRIPT::_ANIMSCRIPT_SET_VECTOR2_PARAMS` | `0xC42E612F78EF8E8D` | `0x03182A60` | `(Any* p0, Any* p1, int p2) -> void` | `u64,xmm16->` | p1 (`Any* p1` @ +0x8) is loaded as 16-byte `xmmword`, not `Any*`. |
| `ANIMSCRIPT::_ANIMSCRIPT_SET_VECTOR_PARAMS` | `0x25AB2756110D7FD8` | `0x03182AB0` | `(Any* p0, Any* p1, int p2) -> void` | `u64,xmm16->` | p1 (`Any* p1` @ +0x8) is loaded as 16-byte `xmmword`, not `Any*`. |
| `ANIMSCRIPT::_DECLARE_BLACKBOARD_KEY` | `0xCE97EBA619D25DA6` | `0x02BB2CE0` | `(int p0, int p1, int p2, int p3, int p4, BOOL p5) -> void` | `i32,i32,u8,i32,u8,b->` | p2 (`int p2` @ +0x10) is loaded as single low byte `u8`, not `int`. |
| `ANIMSCRIPT::_DECLARE_BLACKBOARD_KEY` | `0xCE97EBA619D25DA6` | `0x02BB2CE0` | `(int p0, int p1, int p2, int p3, int p4, BOOL p5) -> void` | `i32,i32,u8,i32,u8,b->` | p4 (`int p4` @ +0x20) is loaded as single low byte `u8`, not `int`. |
| `FLOCK::_ALLOW_ANIMAL_WILD_BEHAVIOUR` | `0x320C3FF45146827B` | `0x03C05330` | `(Ped p0, BOOL toggle) -> void` | `h,i32->` | p1 (`BOOL toggle` @ +0x10) is loaded as 32-bit `u32`, not `BOOL`. |
| `MISC::_DOES_KIT_EXIST` | `0xE1E167B6AC1CD34E` | `0x03E83CF0` | `(int database, int kitHash) -> BOOL` | `u8,i32->b` | p0 (`int database` @ +0x0) is loaded as single low byte `u8`, not `int`. |
| `MISC::_DOES_OUTFIT_EXIST` | `0x28E82D6395957260` | `0x03E83D50` | `(int database, int outfitHash) -> BOOL` | `u8,i32->b` | p0 (`int database` @ +0x0) is loaded as single low byte `u8`, not `int`. |
| `MISC::_GET_EXPANDED_KIT_HASHES` | `0x8A7A172421D89484` | `0x03E856A0` | `(int kitTable, int kit) -> Any` | `u8,i32->u64` | p0 (`int kitTable` @ +0x0) is loaded as single low byte `u8`, not `int`. |
| `MISC::_GET_NEXT_NEWS_ITEM_TO_DELIVER` | `0xB4AE3238384F9D22` | `0x03CD26C0` | `(Any* p0, int p1) -> Hash` | `xmm16->u32` | p0 (`Any* p0` @ +0x0) is loaded as 16-byte `xmmword`, not `Any*`. |
| `MISC::_GET_NEXT_SOCIAL_MEDIA_POST_TO_DELIVER` | `0xA536E843692D1ABF` | `0x03CD2730` | `(Any* p0, int p1) -> int` | `xmm16->i32` | p0 (`Any* p0` @ +0x0) is loaded as 16-byte `xmmword`, not `Any*`. |
| `MISC::_GET_OPEN_ACTIVITIES_OF_TYPE` | `0xAE0CB4A1F40EDF81` | `0x04A84EF0` | `(int p0, Entity p1) -> int` | `u8,h->i32` | p0 (`int p0` @ +0x0) is loaded as single low byte `u8`, not `int`. |
| `MISC::_GET_PERSISTENT_HASH_ACTIVE` | `0x8E1A2837A38068D9` | `0x04C13AC0` | `(Hash p0, int p1) -> BOOL` | `u32,u8->b` | p1 (`int p1` @ +0x8) is loaded as single low byte `u8`, not `int`. |
| `MISC::_PROCESS_GAME_MODE_REQUEST` | `0x505C1435D0F8B556` | `0x03C0FE80` | `(Hash p0, BOOL p1) -> int` | `u32,u8->u32` | p1 (`BOOL p1` @ +0x8) is loaded as single low byte `u8`, not `BOOL`. |
| `MISC::_QUATERNION_LOOK_AT` | `0x61E0D6465AD78AFB` | `0x04D02240` | `(Entity p0, Entity p1, int p2, int p3, Entity p4) -> Entity` | `h,h,u8,u8,h->h` | p2 (`int p2` @ +0x20) is loaded as single low byte `u8`, not `int`. |
| `MISC::_QUATERNION_LOOK_AT` | `0x61E0D6465AD78AFB` | `0x04D02240` | `(Entity p0, Entity p1, int p2, int p3, Entity p4) -> Entity` | `h,h,u8,u8,h->h` | p3 (`int p3` @ +0x28) is loaded as single low byte `u8`, not `int`. |
| `MISC::_QUATERNION_LOOK_AT_UP_FROM_QUATERNION` | `0x7640533B8ABF1655` | `0x04D022C0` | `(Entity p0, Vector3 p1, Entity p2, int p3, int p4, int p5) -> Vector3` | `h,v3,h,u8,u8,u8->v3` | p3 (`int p3` @ +0x30) is loaded as single low byte `u8`, not `int`. |
| `MISC::_QUATERNION_LOOK_AT_UP_FROM_QUATERNION` | `0x7640533B8ABF1655` | `0x04D022C0` | `(Entity p0, Vector3 p1, Entity p2, int p3, int p4, int p5) -> Vector3` | `h,v3,h,u8,u8,u8->v3` | p4 (`int p4` @ +0x38) is loaded as single low byte `u8`, not `int`. |
| `MISC::_QUATERNION_LOOK_AT_UP_FROM_QUATERNION` | `0x7640533B8ABF1655` | `0x04D022C0` | `(Entity p0, Vector3 p1, Entity p2, int p3, int p4, int p5) -> Vector3` | `h,v3,h,u8,u8,u8->v3` | p5 (`int p5` @ +0x40) is loaded as single low byte `u8`, not `int`. |
| `MISC::_REQUEST_OUTFIT_FOR_BODY_TYPE_FROM_KIT` | `0x3917CCB414B4228D` | `0x03E8F500` | `(int bodyType, int kit, int kitState, BOOL flag, Any cancellationToken, int taskType) -> Any` | `u8,i32,i32,b,u64,i32->u64` | p0 (`int bodyType` @ +0x0) is loaded as single low byte `u8`, not `int`. |
| `MISC::_REQUEST_OUTFIT_HASH_FOR_BODY_TYPE` | `0xAC4EF8F92E5C040C` | `0x03E8F6B0` | `(int bodyType, int outfitHash, BOOL flag, Any cancellationToken, int taskType) -> Any` | `u8,i32,b,u64,i32->u64` | p0 (`int bodyType` @ +0x0) is loaded as single low byte `u8`, not `int`. |
| `MISC::_SET_ACTIVITY_TYPE_ENABLED` | `0xE92A63AAFC1B8176` | `0x04A8DD10` | `(int p0, BOOL p1) -> void` | `u8,b->` | p0 (`int p0` @ +0x0) is loaded as single low byte `u8`, not `int`. |
| `MISC::_SET_CHARACTER_LEVEL_OF_COMPOUND` | `0x31786E57AA97969D` | `0x03C12B10` | `(int p0, int p1, int p2) -> void` | `i32,u8,u8->` | p1 (`int p1` @ +0x8) is loaded as single low byte `u8`, not `int`. |
| `MISC::_SET_CHARACTER_LEVEL_OF_COMPOUND` | `0x31786E57AA97969D` | `0x03C12B10` | `(int p0, int p1, int p2) -> void` | `i32,u8,u8->` | p2 (`int p2` @ +0x10) is loaded as single low byte `u8`, not `int`. |
| `MISC::_SET_CONTENT_LOCATION_DEFAULT_STATE` | `0x33F3AD9A608AC56E` | `0x03CD6A60` | `(Hash location, int state) -> void` | `u32,u8->` | p1 (`int state` @ +0x8) is loaded as single low byte `u8`, not `int`. |
| `MISC::_SET_DYNAMIC_PRIORITY_FOR_GUID` | `0x2476D3254738006C` | `0x04A8F300` | `(Entity p0, int p1) -> void` | `h,u16->` | p1 (`int p1` @ +0x10) is loaded as 16-bit `u16`, not `int`. |
| `MISC::_SET_LOCATION_CONTENT_RESTRICTED_UNTIL` | `0x2FD5AD18F566B6A4` | `0x04A903F0` | `(int p0, int p1, int p2) -> void` | `i32,u8,i32->` | p1 (`int p1` @ +0x8) is loaded as single low byte `u8`, not `int`. |
| `MISC::_SET_LOCATION_POPULATION_RESTRICTED_UNTIL` | `0x664FF060F67AC7ED` | `0x04A90440` | `(int p0, int p1, int p2) -> void` | `i32,u8,i32->` | p1 (`int p1` @ +0x8) is loaded as single low byte `u8`, not `int`. |
| `MISC::_SET_LOOTED_FLAGS_OF_COMPOUND` | `0xBC2126ECAD47C890` | `0x03C15830` | `(Hash p0, int p1) -> void` | `u32,u8->` | p1 (`int p1` @ +0x8) is loaded as single low byte `u8`, not `int`. |
| `MISC::_SET_PERSISTENT_HASH_LIST_ACTIVE` | `0x3A5FF20611E0852E` | `0x04C17750` | `(Hash* p0, int p1, int p2) -> void` | `xmm16,u8->` | p0 (`Hash* p0` @ +0x0) is loaded as 16-byte `xmmword`, not `Hash*`. |
| `MISC::_SET_PERSISTENT_HASH_LIST_ACTIVE` | `0x3A5FF20611E0852E` | `0x04C17750` | `(Hash* p0, int p1, int p2) -> void` | `xmm16,u8->` | p2 (`int p2` @ +0x10) is loaded as single low byte `u8`, not `int`. |
| `MISC::_SET_PERSISTENT_HASH_LIST_INACTIVE` | `0x95B2FC8B4221753B` | `0x04C177B0` | `(Hash* p0, int p1, int p2) -> void` | `xmm16,u8->` | p0 (`Hash* p0` @ +0x0) is loaded as 16-byte `xmmword`, not `Hash*`. |
| `MISC::_SET_PERSISTENT_HASH_LIST_INACTIVE` | `0x95B2FC8B4221753B` | `0x04C177B0` | `(Hash* p0, int p1, int p2) -> void` | `xmm16,u8->` | p2 (`int p2` @ +0x10) is loaded as single low byte `u8`, not `int`. |
| `MISC::_SET_SCRIPT_HASH_STATE` | `0x22975C2F98FC759A` | `0x04A91220` | `(Hash p0, int p1) -> void` | `u32,u8->` | p1 (`int p1` @ +0x8) is loaded as single low byte `u8`, not `int`. |
| `MISC::_TRY_CHECK_VOLUME_LOCKS_FOR_GUID` | `0x264BF4E193553E32` | `0x04A96700` | `(Entity p0, int p1, BOOL p2, Any* p3) -> BOOL` | `h,u16,b,u64->b` | p1 (`int p1` @ +0x10) is loaded as 16-bit `u16`, not `int`. |
| `MISC::_TRY_GET_LOCATION_DISPLAY_INFO` | `0x6C86541175C8A400` | `0x04509C50` | `(int p0, int p1, Any* p2) -> BOOL` | `i32,u8,u64->b` | p1 (`int p1` @ +0x8) is loaded as single low byte `u8`, not `int`. |
| `MISC::_TRY_GET_LOCATION_ZONE_DISPLAY_INFO` | `0xBA435D08165B8026` | `0x0450A250` | `(int p0, int p1, Any* p2) -> BOOL` | `i32,u8,u64->b` | p1 (`int p1` @ +0x8) is loaded as single low byte `u8`, not `int`. |
| `MISC::_TRY_GET_RESTRICTION_EXPIRY_TIME` | `0x50C39669FE3B360B` | `0x04A96900` | `(int p0, int p1, Any* p2) -> BOOL` | `i32,u8,u64->b` | p1 (`int p1` @ +0x8) is loaded as single low byte `u8`, not `int`. |
| `MISC::_UNAPPLY_LOCATION_GROUP` | `0x9DBD999782D7B7F1` | `0x03CD9950` | `(Hash p0, Any* p1, int p2) -> int` | `u32,xmm16->i32` | p1 (`Any* p1` @ +0x8) is loaded as 16-byte `xmmword`, not `Any*`. |
| `NETWORK::NETWORK_IS_PLAYER_ACTIVE` | `0x968C1ECA47202CF2` | `0x04C15140` | `(int p0) -> BOOL` | `u8->b` | p0 (`int p0` @ +0x0) is loaded as single low byte `u8`, not `int`. |
| `NETWORK::NETWORK_IS_PLAYER_A_PARTICIPANT` | `0x4834287BC35A7093` | `0x04C150E0` | `(int p0) -> BOOL` | `u8->b` | p0 (`int p0` @ +0x0) is loaded as single low byte `u8`, not `int`. |
| `NETWORK::NETWORK_IS_PLAYER_INDEX_VALID` | `0xA1256E98DAA5A109` | `0x04C151A0` | `(int p0) -> BOOL` | `u8->b` | p0 (`int p0` @ +0x0) is loaded as single low byte `u8`, not `int`. |
| `NETWORK::_NETWORK_SPAWN_CONFIG_SET_PLAYER` | `0x6C9D7ED984C00D2E` | `0x04C15A60` | `(int p0) -> void` | `u8->` | p0 (`int p0` @ +0x0) is loaded as single low byte `u8`, not `int`. |

## 6. Shared `impl_va` Alias Groups (3) & Concrete `Any` Resolutions (131)

| Shared `impl_va` | Aliased Natives |
| :--- | :--- |
| `0x14081B9A0` | `ANIMSCRIPT::_CREATE_BLACKBOARD_VECTOR2_LISTENER` (`0x0644E68779ADDFB5` @ `0x02BB2BA0`), `ANIMSCRIPT::_CREATE_BLACKBOARD_FLOAT_LISTENER` (`0x07951F625AC95F4E` @ `0x02BB2A60`), `ANIMSCRIPT::_CREATE_BLACKBOARD_QUATERNION_LISTENER` (`0x43B7B995FD682F72` @ `0x02BB2B00`), `ANIMSCRIPT::_CREATE_BLACKBOARD_BOOL_LISTENER` (`0x9278B505EEAE400F` @ `0x02BB29C0`), `ANIMSCRIPT::_CREATE_BLACKBOARD_VECTOR_LISTENER` (`0xA64EB6AE4C2C9799` @ `0x02BB2C40`) |
| `0x1421469C0` | `NETWORK::GET_NETWORK_TIME` (`0x605594B785AB7801` @ `0x04C13730`), `NETWORK::GET_NETWORK_TIME_ACCURATE` (`0x06DFF16076FDC044` @ `0x04C136E0`) |
| `0x144C1DEB0` | `NETWORK::NETWORK_GET_LOCAL_HANDLE` (`0x94993271179FAE87` @ `0x04C14B60`), `NETWORK::NETWORK_HANDLE_FROM_PLAYER` (`0x938C494CC7714D47` @ `0x04C14DB0`) |

In addition, **131** `Any` parameter and return slots across **101** natives were upgraded to concrete x64 widths/types in `F:\temp\gta6_re\shards\re_sweep_misc_remaining.json` (`MISC`: 66, `ANIMSCRIPT`: 20, `TASK`: 10, `SCRIPT`: 7, `DATABINDING`: 6, `ANIMSCENE`: 4, `NETWORK`: 4, `COLLECTABLE`: 3, `VOLUME`: 3, `CLOCK`: 3, `EVENT`: 2, `SOCIALCLUB`: 2, `MOBILE`: 1).

## 7. Independent MSVC `dumpbin /disasm /range:...` Spot-Check Log (35 / 35 PASS)

Every high-impact discrepancy class above was independently cross-checked against MSVC `dumpbin.exe /nologo /disasm /range:<start>,<end>` on `game_scarlett_master.exe` (read-only):

| # | Native | Hash | VA Range | Verified Sig | `impl_va` | Status |
| ---: | :--- | :--- | :--- | :--- | :--- | :---: |
| 1 | `NETWORK::NETWORK_BAIL` | `0x12B59CE98E74147F` | `0x144C14800-0x144C14839` | `_->` | *NOOP* | **PASS** |
| 2 | `ANIMSCENE::TAKE_OWNERSHIP_OF_ANIM_SCENE` | `0x873F10C9063A3585` | `0x144BF9C50-0x144BF9CAE` | `i32->u64` | `0x144BFD420` | **PASS** |
| 3 | `MISC::_TRANSFORM_WITH_SCALE_MULTIPLY` | `0xB58652BD3DB0AEAE` | `0x144D02A40-0x144D02AE0` | `s48B,s48B->s48B` | `0x144D02F90` | **PASS** |
| 4 | `MISC::_TRANSFORM_INVERT` | `0x7E150FA21ADC5E1F` | `0x144D027B0-0x144D0281E` | `v3,h->s32B` | `0x144D03300` | **PASS** |
| 5 | `MISC::_TRANSFORM_MULTIPLY` | `0xD48FDE10275D4C71` | `0x144D02820-0x144D028B9` | `v3,v3,v3,v3->s32B` | `0x144D03230` | **PASS** |
| 6 | `MISC::_TRANSFORM_MULTIPLY_INVERSE` | `0xC6DF776D9053B4A3` | `0x144D02930-0x144D029C9` | `v3,v3,v3,v3->s32B` | `0x144D030F0` | **PASS** |
| 7 | `MISC::_GET_REAL_ESTATE_ACTIVATION_HASHES` | `0x5113626BDE76A7FC` | `0x14445EAE0-0x14445EB3E` | `u32->xmm16` | `0x144483770` | **PASS** |
| 8 | `SCRIPT::_TAG_GET_OWNED_GROUPS` | `0xA6519DD076800888` | `0x144467310-0x144467369` | `->xmm16` | `0x144473910` | **PASS** |
| 9 | `MISC::_REQUEST_OUTFIT_PRELOAD` | `0xF2713A2FA9ED06EC` | `0x143E8F780-0x143E8F7E2` | `i32->s12B` | `0x143E975A0` | **PASS** |
| 10 | `MISC::_GET_LOT_INDEX_OF_ESTATE` | `0x89DBDF4C7826D5EE` | `0x14445E2F0-0x14445E346` | `u32,b->u16` | `0x144484880` | **PASS** |
| 11 | `MISC::_START_POOL_TABLE_SIMULATION` | `0x55BA386B4D608246` | `0x143E92560-0x143E925A9` | `->u32` | `0x143E94FF0` | **PASS** |
| 12 | `TASK::TASK_LEAD_AND_CONVERSE` | `0xCC398F7355E68EE2` | `0x1444C7070-0x1444C71EB` | `h,h,s128B,b,f32,f32,f32,f32,f32->` | `0x1444E2BF0` | **PASS** |
| 13 | `AICOVERPOINT::TASK_ENTER_COVER` | `0x5192505EB68D5FDD` | `0x144BF9EF0-0x144BF9F6A` | `s128B->` | `0x144BFC4A0` | **PASS** |
| 14 | `NETWORK::_NETWORK_RESURRECT_LOCAL_PLAYER_2` | `0x38A1A230BEAB4827` | `0x144C152F0-0x144C15360` | `s96B->` | `0x144C1DB30` | **PASS** |
| 15 | `CLOCK::_GET_DIFFERENCE_BETWEEN_TIMESTAMPS` | `0x96963E57B68D659A` | `0x143CD1760-0x143CD17C1` | `i32,i32,u64,u64,s32B->` | `0x1413D9C70` | **PASS** |
| 16 | `MISC::_HIT_POOL_CUE_BALL` | `0x18CF65CAE4C1D544` | `0x143E891B0-0x143E89229` | `i32,f32,f32,v2,h->` | `0x143EAEA90` | **PASS** |
| 17 | `MISC::_SET_POOL_BALL_POSITION` | `0x70B8F3167CBC667E` | `0x143E910C0-0x143E9111F` | `i32,i32,v2->` | `0x143E95BF0` | **PASS** |
| 18 | `MISC::IS_PROSPERO_VERSION` | `0xA45AD5720492E7C4` | `0x143E8C580-0x143E8C5A4` | `->i32` | *NOOP* | **PASS** |
| 19 | `TASK::IS_PED_BEING_ARRESTED` | `0xBA0129776F5F60C5` | `0x1444C0500-0x1444C056B` | `h->i32` | *NOOP* | **PASS** |
| 20 | `NETWORK::_GET_PHYSICAL_ENTITY_OWNER_PLAYER` | `0x3DF2532E5ACD9A72` | `0x143C0BFE0-0x143C0C029` | `h->i32` | *NOOP* | **PASS** |
| 21 | `VOLUME::_CREATE_SPEED_VOLUME` | `0x51891F834418971C` | `0x144A801A0-0x144A801EE` | `_,v3,v3,v3,_,_,_,_,_->i32` | `0x1422106E0` | **PASS** |
| 22 | `TASK::SET_COVER_TASK_TARGET` | `0x32EE013EC1515AEE` | `0x1444C2BC0-0x1444C2BF9` | `_,_,_,_,_,_,_,_->` | *NOOP* | **PASS** |
| 23 | `MISC::GET_MODEL_DIMENSIONS` | `0x2FAB58182347222A` | `0x143E867B0-0x143E86801` | `u64,u64,u64->` | `0x1420A1740` | **PASS** |
| 24 | `COLLECTABLE::_COLLECTABLE_GET_SPAWN_MODEL` | `0xB1C45259EB284998` | `0x143CCF340-0x143CCF38F` | `u32->u64` | `0x14208DE80` | **PASS** |
| 25 | `MOBILE::_GET_MOBILE_PHONE_MODEL_FOR_PED` | `0xC9C4698B309482AE` | `0x144C18300-0x144C18373` | `h->u64` | `0x144C18550` | **PASS** |
| 26 | `MISC::_GET_OVERRIDE_ITEM_ID` | `0x144D456E691F7AD6` | `0x143C0BD90-0x143C0BDE0` | `u64->u64` | `0x143C2E220` | **PASS** |
| 27 | `SOCIALCLUB::_SC_INBOX_GET_MESSAGES_MARKED` | `0x0C0E746EFC703F7D` | `0x144C16610-0x144C16661` | `u32->u32` | `0x144C1C470` | **PASS** |
| 28 | `MISC::_GET_PAUSE_STATE_FLAGS` | `0x720E1FEEB8C2F549` | `0x143E86BE0-0x143E86C2D` | `->b` | `0x143EB0870` | **PASS** |
| 29 | `MISC::_LAUNCH_GAME_MODE` | `0xEC53DB2D723600CC` | `0x143C0F4D0-0x143C0F522` | `u32->b` | `0x143C2B030` | **PASS** |
| 30 | `MISC::_SET_DYNAMIC_PRIORITY_FOR_GUID` | `0x2476D3254738006C` | `0x144A8F300-0x144A8F357` | `h,u16->` | `0x144AA2720` | **PASS** |
| 31 | `MISC::_SET_PERSISTENT_HASH_LIST_ACTIVE` | `0x3A5FF20611E0852E` | `0x144C17750-0x144C177A6` | `xmm16,u8->` | `0x144C19360` | **PASS** |
| 32 | `ANIMSCRIPT::_ANIMSCRIPT_SET_VECTOR_PARAMS` | `0x25AB2756110D7FD8` | `0x143182AB0-0x143182AF2` | `u64,xmm16->` | `0x144E58610` | **PASS** |
| 33 | `TASK::_TASK_RAPPEL_DOWN_WALL` | `0x8F32D78F7BC2CA1D` | `0x1444C7E20-0x1444C7E81` | `h,v3,v3,_,h->` | `0x1444DFB60` | **PASS** |
| 34 | `EVENT::_FIRE_GAME_EVENT_WITH_PARAMS` | `0x17B3E5EBDB922FB6` | `0x1444BE350-0x1444BE3DE` | `u32,_,h,_,i32,u64,i32,_,b,h,i32->` | `0x1444F6650` | **PASS** |
| 35 | `TASK::GET_PROP_FOR_SCENARIO_POINT` | `0x7B50C4B17652077A` | `0x14445E920-0x14445E983` | `h,u64->h` | `0x145BBD3C0` | **PASS** |
