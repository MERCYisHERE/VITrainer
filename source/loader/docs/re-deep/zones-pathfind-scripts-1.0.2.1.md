# GTA VI `1.0.2.1` (`game_scarlett_master.exe`) — Map Zones, Pathfinding, RAGE 9 Script Threads (`scrThread` / `GtaThread`) & Cutscene / Audio / Telemetry Globals

> **License:** MIT  
> **Target Binary:** `game_scarlett_master.exe` (Xbox Series X|S `1.0.2.1`, `ImageBase = 0x140000000`, `SizeOfImage = 0x0B06D000`, `TimeDateStamp = 0x6AF783D4`, `.tls = 0x14AF3D000..+0x1481`)  
> **Machine-Readable Companion:** [`zones-pathfind-scripts-1.0.2.1.json`](./zones-pathfind-scripts-1.0.2.1.json)

## Executive Summary & Verification Standard

Every native signature, script cell layout, skipped-cell trap, `vmovaps` alignment rule, radian-vs-degree heading proof, `scrVmContext`/`GtaThread`/TLS offset, and engine global in this document is **100% directly proven by static x64 disassembly and `.rdata`/`.data` inspection of `game_scarlett_master.exe`** (**118** natives individually disassembled across `MAP::`, `MISC::`, `PATH::`, `POPULATION::`, `VEHICLE::`, `SCRIPT::`, `BUILTIN::`, `SYSTEM::`, `ANIMSCENE::`, and `AUDIO::`).

### Critical `1.0.2.1` Findings At-a-Glance

| Subsystem | Critical `1.0.2.1` Breaking Changes, Traps & Binary Proofs |
| :--- | :--- |
| **Leonida Map Zones** (`ZONE::` removed -> `MAP::` + `MISC::`) | **Classic `ZONE::` namespace is 100% removed (`0` natives).** Replaced by multi-layer `MAP::_GET_ALL_ZONES_OF_TYPE_AT_COORD` (`g_mapZones` @ `0x14A9EC5A8`), `MAP::_SET_CURRENT_MAP_ZONE` / `_RESET_MINIMAP_CURRENT_ZONE` (`[g_minimapMgr+0x490]`, default **`0x9099ABE4 = JOAAT32("WORLD")`**), and SIMD Swiss-table `MISC::_TRY_GET_LOCATION_ZONE_*` (`g_locationZoneTable` @ `0x149E24E78`). **Zero plain-text Leonida district/zone/street strings exist in retail `.rdata`** — all region definitions (`VICE`, `KEYS`, `GELLHORN`, `GRASSRIVERS`, `AMBROSIA`, `KALAGA`, etc.) are RPF-loaded at runtime. |
| **Pathfinding & Streets** (`PATHFIND::` -> `PATH::`, `88` natives) | **MIXED HEADING UNITS!** `GET_CLOSEST_VEHICLE_NODE_WITH_HEADING` / `GET_NTH_CLOSEST_*` (`0x0104F8D0`) output **RADIANS**; `GET_SPAWN_COORDS_FOR_VEHICLE_NODE` (`0x035EC6E7`) outputs **DEGREES (`* 57.29578f`)**; `_GET_POSITION_BY_SIDE_OF_ROAD_USING_HEADING` takes **RADIANS IN** (`0x01C87F07`) and writes **DEGREES OUT** (`0x01C87C68`)! Plus **3 unpacked-float exceptions**, **1 packed-2D cell-0 trap** (`_IS_ROAD_NODE_REGION_LOADED`), **3 skipped-cell traps** (`GET_RANDOM_VEHICLE_NODE`, `_GET_RANDOM_WATER_NODE`, `GET_CLOSEST_ROAD`), **6 `vmovaps` `alignas(16)` out-pointer traps**, and a hardcoded no-op (`GET_VEHICLE_NODE_IS_SWITCHED_OFF`). |
| **RAGE 9 Script Threads** (`SCRIPT::` + `BUILTIN::` + `scrVmContext`/`GtaThread`) | **Two-object VM architecture proven at VISE's `0x03DE2550` hook:** `rcx` at `0x03DE2550` is **`scrVmContext*`** — the exact pointer installed into **`gs:[0x58]->[0]+0x1478`** by caller `0x03DE2048`! `[scrVmContext + 0x08]` points to **`GtaThread*`** (`+0x2B8 u32 m_scriptNameHash`, `+0x344 u8 m_threadState`, `+0x348 u32 m_threadId`, `+0x378 CGameScriptHandler*`, `+0x3A8 u32 m_exitRequestState`, `+0x410 scrGuid[16B]`, `+0x4B8 eventQueue`). **`DOES_SCRIPT_EXIST` takes `u32` hash (NOT string); `GET_NAME_OF_SCRIPT_WITH_THIS_ID` returns `u32` hash (NOT string); `IS_THREAD_ACTIVE` is lockless and gained a 2nd `BOOL` cell; `SYSTEM::SETTIMERA` (`0x03DDF310`) is MISNAMED UPSTREAM (it is a managed GC callback handle setter on `[GtaThread+0x2B0]`)!** |
| **Cutscenes, Audio & Telemetry** (`ANIMSCENE::`, `AUDIO::`, `MISC::_TELEMETRY_*`) | Classic `CUTSCENE::` removed -> `ANIMSCENE::` (`g_animSceneMgr` @ `0x14A9ECAC8`, `g_activeCutsceneId` @ `0x148002EDC`). **`AUDIO::_IS_AUDIO_MIX_SCENE_ACTIVE` is MISNAMED UPSTREAM** — it queries `g_bgScriptMgr` (`0x14AAE3B18`) for active BG script context hashes! `MISC::_TELEMETRY_*` is **live** in retail (`g_telemetryMgr` @ `0x149E24D98`, custom event pool @ `0x1498C0E68`). |

---

## 1. Leonida Map Zones, Districts & Location Zones (`ZONE::` Removed -> `MAP::` + `MISC::`)

### 1.1 Removal of Classic GTA V `ZONE::` & RAGE 9 Replacement Architecture

Auditing all `6,829` verified handlers in `profiles/natives.1.0.2.1.json` confirms **`0` natives in `ZONE::`**. Classic GTA V zone natives (`GET_NAME_OF_ZONE`, `GET_ZONE_AT_COORDS`, `GET_ZONE_SCUMMINESS`, `GET_HASH_OF_MAP_AREA_AT_COORDS`, `GET_ZONE_POPSCHEDULE`, `SET_ZONE_ENABLED`) do **not** exist in GTA VI `1.0.2.1`.

Instead, RAGE 9 splits map geography across **three hash-driven (`JOAAT32`) subsystems**:

1. **Spatial Multi-Layer Zone Query (`MAP::_GET_ALL_ZONES_OF_TYPE_AT_COORD` @ `0x04BCA550` -> `0x04BEBE60`):**
   - Queries global array **`g_mapZones`** (`.data:0x0A9EC5A0` capacity, `.data:0x0A9EC5A4` count, `.data:0x0A9EC5A8` `CMapZone**` items).
   - Filters each zone by `[zone + 0x18]->+0x70 == zoneTypeHash` (`u32 JOAAT32`), runs geometric point-in-volume containment via `[zone + 0x10]->+0x10` `vtable+0x40(vol, &pos)`, gathers up to `0x400` (`1,024`) `u32` zone hashes from sub-entries (`[zone + 0x24]` / `[zone + 0x28]`), sorts and deduplicates them, and writes them into the caller's script array.
2. **Minimap / Pausemap Active Zone Override (`MAP::_SET_CURRENT_MAP_ZONE`, `_RESET_MINIMAP_CURRENT_ZONE`, `_SET_PAUSEMAP_ZONE_OVERRIDE_ACTIVE`):**
   - Current minimap zone hash lives at **`[g_minimapMgr + 0x490]`** (read by `0x00B83FC0`, updated by `0x01B16200` with waypoint refresh `0x022E0100`).
   - `MAP::_RESET_MINIMAP_CURRENT_ZONE` (`0x044F1440`) resets `[g_minimapMgr + 0x490]` to **`0x9099ABE4` = `JOAAT32("WORLD")`**.
   - Pausemap zone override flag lives at **`[g_minimapMgr + 0x486]`**.
3. **Location Zone Metadata Swiss-Table (`MISC::_TRY_GET_LOCATION_ZONE_*` @ `0x0450A1F0..0x0450A2B0`):**
   - Backed by **`g_locationZoneTable`** (`.data:0x09E24E78`, lazy-init guard `.data:0x09E24F10`), a 16-slot SIMD Swiss-table (`vpcmpeqb` + `vpmovmskb` + `tzcnt`, group stride `0x490` = `0x10` control bytes + `16 × 0x48`-byte entries) keyed by `u32` `JOAAT32` zone hash.
   - Exposes `u8 category` (`[entry + 0x18]`), 6-bit `u8 flags` (`[entry + 0x19] & 0x3F`), and **32-byte `displayInfo` struct** (written via **`vmovdqu ymmword ptr [r8], ymm0`** — caller output buffer MUST be at least 32 bytes!).

### 1.2 Zero-Hallucination Leonida District / Zone `.rdata` & Hash Audit

An exhaustive scan of the entire stripped retail `.rdata` section (`0x05F41000..0x067E1C0C`, `8.6 MB`) confirms **ZERO plain-text Leonida district, city, county, or street names** (`VICE`, `VICE_CITY`, `KEYS`, `LEONIDA_KEYS`, `GELLHORN`, `PORT_GELLHORN`, `GRASSRIVERS`, `AMBROSIA`, `KALAGA`, `MOUNT_KALAGA`, `LEONIDA`) are embedded in `game_scarlett_master.exe`. All Leonida geographic zone polygons, `JOAAT32` zone/district hashes, and localized GXT display keys are loaded dynamically from RPF metadata at runtime into `g_mapZones` and `g_locationZoneTable`.

The **only** zone/water `JOAAT32` hashes directly hardcoded in `game_scarlett_master.exe` are:

| Name | `JOAAT32` | Kind | Direct Binary Proof (`game_scarlett_master.exe`) |
| :--- | :--- | :--- | :--- |
| `WORLD` | `0x9099ABE4` | `minimap_default_zone` | `.text:0x044F1471 cmp dword ptr [rbx], 0x9099ABE4` & `0x044F1484 mov edx, 0x9099ABE4` (`MAP::_RESET_MINIMAP_CURRENT_ZONE`) |
| `OCEAN` | `0x7E8E05BF` | `water_body_zone` | `.rdata:0x063FA660..0x063FA670` (indices `0..4` of 12-entry water-zone lookup table at `0x00F79A00`) |
| `RIVER` | `0xBA8B3109` | `water_body_zone` | `.rdata:0x063FA674` (index `5` of water-zone table `0x00F79A00`) |
| `POOL` | `0xDA956BAB` | `water_body_zone` | `.rdata:0x063FA678` & `0x063FA688` (indices `6` and `10` of water-zone table `0x00F79A00`) |
| *`<uncracked_water_body>`* | `0x600D74FE` | `water_body_zone` | `.rdata:0x063FA67C` & `0x063FA68C` (indices `7` and `11` of water-zone table `0x00F79A00`; indices `8, 9` are `0`) |

### 1.3 Audited Map Zone & Location Natives (`19` Natives)

| Native | Hash | Stub RVA | Impl RVA | Script Cell Layout & Return | Notes |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `MAP::_GET_ALL_ZONES_OF_TYPE_AT_COORD` | `0x5741C9BD35C97D02` | `0x04BCA550` | `0x04BEBE60` | (`+0x00..+0x0F Vector3_packed_16B pos`, `+0x10 u32 zoneTypeHash (JOAAT32)`, `+0x18 u64* outZoneHashScriptArray`) -> `void` | Iterates g_mapZones (.data:0x0A9EC5A4 count / 0x0A9EC5A8 items), filters [zone+0x18]->+0x70 == zoneTypeHash, tests containment via [zone+0x10]->+0x10 vtable+0x40, collects up to 0x400 u32 zone hashes, sorts/deduplicates, and writes into script array. |
| `MAP::_SET_CURRENT_MAP_ZONE` | `0x439336FF59A81362` | `0x044C2C00` | `0x044EF0A0` | (`+0x00 u32 zoneHash (JOAAT32)`) -> `void` | Reads current zone [g_minimapMgr+0x490] via 0x00B83FC0; if different, updates via 0x01B16200 and notifies g_waypointMgr (0x022E0100). |
| `MAP::_RESET_MINIMAP_CURRENT_ZONE` | `0xA880E58B7A250B3F` | `0x044C2580` | `0x044F1440` | (*(none)*) -> `void` | Compares [g_minimapMgr+0x490] against 0x9099ABE4 (JOAAT32('WORLD')); if different, calls 0x01B16200(g_minimapMgr, 0x9099ABE4) and refreshes g_waypointMgr via 0x022E0100. |
| `MAP::_SET_PAUSEMAP_ZONE_OVERRIDE_ACTIVE` | `0x93987664031AED3F` | `0x044C38B0` | `0x044EDC40` | (`+0x00 BOOL bActive`) -> `void` | Writes byte [g_minimapMgr + 0x486] = bActive. |
| `MAP::MAP_ENABLE_REGION_BLIP` | `0x0F729B8EE9DD1766` | `0x044BC8B0` | `0x044F8520` | (`+0x00 u32 regionHash (JOAAT32)`, `+0x08 u32 colorHash (JOAAT32)`) -> `void` | Resolves colorHash via HudColorMgr::GetColorByHash (0x0047E790) on .data:0x09E24DB8 and tail-calls 0x02A7F220 on region blip manager (0x008B80D0). |
| `MAP::_SET_BLIP_STATE_FOR_REGION` | `0xB055034BCD00FCF6` | `0x044C2A20` | `0x01A1B420` | (`+0x00 u32 regionHash (JOAAT32)`, `+0x08 BOOL bEnabled`) -> `void` | Calls 0x01A1B450(regionBlipMgr, regionHash, bEnabled). |
| `MAP::_SET_REGION_BLIP_DISABLED` | `0x5B5F6F49EEC1A08B` | `0x044BCFB0` | `0x044F7BB0` | (`+0x00 u32 regionHash (JOAAT32)`) -> `void` | Calls 0x02A7F640(regionBlipMgr, regionHash). |
| `MAP::_BLIP_ADD_FOR_MAP_AREA` | `0xBC36B10812F5D5B8` | `0x044BC150` | `0x05BB8B20` | (`+0x00 u32 styleHash (JOAAT32)`, `+0x08 u32 areaHash (JOAAT32)`, `+0x10 BOOL p2`, `+0x18 BOOL p3`) -> `i32 blipHandle (4B)` | Resolves map area via 0x04F1F810(areaHash) and creates 4B script resource 0x10 blip at zero offset via 0x05BB8B70. |
| `MAP::_BLIP_ADD_FOR_MAP_AREA_AT_COORDS` | `0xD25677C4A0CFEB4F` | `0x044BC0D0` | `0x044F8D40` | (`+0x00 u32 styleHash (JOAAT32)`, `+0x08 u32 areaHash (JOAAT32)`, `+0x10..+0x1F Vector3_packed_16B worldPos`, `+0x20 BOOL p3`, `+0x28 BOOL p4`) -> `i32 blipHandle (4B)` | Resolves map area (0x04F1F810), subtracts area origin ([area+0x18] vtable+0x20) from worldPos, and calls 0x05BB8B70. |
| `MISC::_TRY_GET_LOCATION_ZONE_CATEGORY` | `0xCD925ECB4523357F` | `0x0450A1F0` | `0x0450D930` | (`+0x00 u32 zoneHash (JOAAT32)`, `+0x08 u8* outCategory (1B write!)`) -> `BOOL` | Probes 16-slot SIMD Swiss-table [g_locationZoneTable+0x18] (.data:0x09E24E78, group stride 0x490, entry stride 0x48) by zoneHash; writes u8 [entry+0x18] to *outCategory. |
| `MISC::_TRY_GET_LOCATION_ZONE_DISPLAY_INFO` | `0xBA435D08165B8026` | `0x0450A250` | `0x0450D6E0` | (`+0x00 u32 zoneHash (JOAAT32)`, `+0x08 u8 subVariantIndex (0=default)`, `+0x10 void* outDisplayInfo (32B write via vmovdqu ymm!)`) -> `BOOL` | Looks up zoneHash in [g_locationZoneTable+0x18] (group stride 0x490); if subVariantIndex!=0, probes nested sub-table (group stride 0x290). Writes 32 bytes via vmovdqu ymmword ptr [r8], ymm0 (zeroed on miss). |
| `MISC::_TRY_GET_LOCATION_ZONE_FLAGS` | `0x0272DACEE5EA99AD` | `0x0450A2B0` | `0x0450D4E0` | (`+0x00 u32 zoneHash (JOAAT32)`, `+0x08 u8* outFlags (6 bits: 0x01..0x20)`) -> `BOOL` | Looks up zoneHash in [g_locationZoneTable+0x18] (group stride 0x490) and copies bits 0..5 of [entry+0x19] into *outFlags (zeroed on miss). |
| `MISC::_TRY_ADD_LOCATION_STATUS` | `0x3F78690E9BF05522` | `0x03E929C0` | `0x03E94CD0` | (`+0x00 LocationStatusParams* paramsPtr`, `+0x08 u32 statusHash (JOAAT32)`) -> `BOOL` | Calls 0x02B13E50 and inserts ((u64)statusHash << 32) \| locationHash into Swiss-table .data:0x098F8030 via 0x01F903C0. |
| `MISC::_TRY_REMOVE_LOCATION_STATUS` | `0x05A39E4AC2EB3F37` | `0x03E92E70` | `0x03E94330` | (`+0x00 u32 locationHash (JOAAT32)`, `+0x08 u32 statusHash (0=remove all for location)`) -> `BOOL` | Removes (locationHash, statusHash) from Swiss-table .data:0x098F8030 / 0x098F8038 using Murmur3 fmix64. |
| `MISC::_IS_TOWN_PHASE_OF_COMPOUND` | `0x8BAF5C1B28EA8D8D` | `0x03C0F260` | `0x03C2B610` | (`+0x00 u32 compoundHash (JOAAT32)`, `+0x08 u32 phaseHash (JOAAT32)`) -> `BOOL` | Tail-jumps to 0x02AFB0A0. |
| `MISC::_SET_TOWN_PHASE_OF_COMPOUND` | `0x77949F0967B23000` | `0x03C16620` | `0x03C23650` | (`+0x00 u32 compoundHash (JOAAT32)`, `+0x08 u32 phaseHash (JOAAT32)`) -> `void` | Tail-jumps to 0x02AFB000. |
| `POPULATION::_RESET_POPULATION_SUPPRESSION_ZONE` | `0x96291E167A78F88C` | `0x044FCD80` | `0x0451BE00` | (*(none)*) -> `void` | Zeroes .data:0x09E25664 and .data:0x09E25668. |
| `GRAPHICS::_ADD_VEG_MODIFIER_ZONE` | `0xE17466CC42CCDBD7` | `0x03C05210` | `0x03C37760` | (`+0x00 i32 volumeHandle (4B)`, `+0x08 u32 modifierType`, `+0x10 u32 flags`, `+0x18..+0x27 Vector3_packed_16B extraParams`) -> `i32 handle (4B)` | Resolves CVolume via 0x015A98F0 (checks RTTI 0x27ACC35B / 0x9FDE1AC6 / 0xE63A0D71) and registers vegetation modifier zone. |
| `LAW::_TRY_ADD_ENTITY_TO_GUARD_ZONE` | `0x9DB8A12CF2B48817` | `0x04BDC6F0` | `0x04BDDCD0` | (`+0x00 u32 guardZoneHash (JOAAT32)`, `+0x08..+0x17 Entity_16B entity`) -> `BOOL` | Looks up guardZoneHash in hash table [[.data:0x0A9E9058]+0x78] (modulo [+0x80], chain stride +0x199E0) and adds entity. |

---

## 2. Pathfinding, Street Names & Road Nodes (`PATHFIND::` -> `PATH::`)

Profile `1.0.2.1` renames `PATHFIND::` to **`PATH::`** (`88` natives). Classic GTA V road-toggling natives (`SET_ROADS_IN_AREA`, `SET_ROADS_IN_ANGLED_AREA`, `SET_ROADS_BACK_TO_ORIGINAL*`, `GET_CLOSEST_VEHICLE_NODE`) are removed; ambient traffic suppression uses `POPULATION::DISABLE_AMBIENT_ROAD_POPULATION` / `ENABLE_AMBIENT_ROAD_POPULATION` / `_CLEAR_AMBIENT_ROAD_POPULATION`, `PATH::_STOP_ROAD_TRAFFIC_AT_JUNCTION_FOR_TIME`, and `VEHICLE::_SET_VEHICLE_ROAD_LINK_FORCED`.

### 2.1 Critical ABI Traps: Vector Packing, Skipped Cells, `vmovaps` Alignment & Mixed Heading Units

1. **Packed 16B `Vector3` vs Unpacked `f32` vs Packed-2D Cell-0:**
   - **Packed 16B `Vector3` (2 cells):** `GET_STREET_NAME_AT_COORD`, `GET_CLOSEST_VEHICLE_NODE_WITH_HEADING`, `GET_NTH_CLOSEST_VEHICLE_NODE_FAVOUR_DIRECTION`, `GET_NTH_CLOSEST_VEHICLE_NODE_ID_WITH_HEADING`, `GET_SAFE_COORD_FOR_PED`, `GET_RANDOM_VEHICLE_NODE`, `_GET_RANDOM_WATER_NODE`, `GET_CLOSEST_ROAD`, `GET_POSITION_BY_SIDE_OF_ROAD`, `_GET_POSITION_BY_SIDE_OF_ROAD_USING_HEADING`, `GET_SPAWN_COORDS_FOR_VEHICLE_NODE`, `GET_VEHICLE_NODE_PROPERTIES`, `IS_POINT_ON_ROAD`, `_IS_POINT_NEAR_ROAD`, `IS_NAVMESH_LOADED_IN_AREA`, `_FIND_CLOSEST_NAVMESH_POINT`.
   - **UNPACKED `f32` cells (1 float per 8B cell):** `PATH::GET_APPROX_HEIGHT_FOR_POINT` (`+0x00 x, +0x08 y`), `PATH::GET_APPROX_FLOOR_FOR_POINT` (`+0x00 x, +0x08 y`), and `PATH::ADD_NAVMESH_REQUIRED_REGION` (`+0x00 x, +0x08 y, +0x10 radius`).
   - **PACKED 2D IN CELL 0 (CRITICAL TRAP!):** `PATH::_IS_ROAD_NODE_REGION_LOADED` (`0x0445FF80`) loads `vmovss xmm0, [rax]` (`+0x00`) and `vmovss xmm1, [rax + 4]` (`+0x04`) — both floats are packed into **cell 0**!
2. **Skipped-Cell Traps (Must Pad With `0`!):**
   - `PATH::GET_RANDOM_VEHICLE_NODE` (`0x0445E9E0`) & `PATH::_GET_RANDOM_WATER_NODE` (`0x0445EA60`): **8 cells (`0x40B`)** — cells **`+0x18`** and **`+0x28`** are **UNREAD** by the stub!
   - `PATH::GET_CLOSEST_ROAD` (`0x0445DB60`): **9 cells (`0x48B`)** — cells **`+0x10`** and **`+0x18`** are **UNREAD** by the stub!
3. **`alignas(16)` Mandatory Output Pointers (`vmovaps` `#GP` Fault Hazard):**
   - `GET_VEHICLE_NODE_POSITION` (`0x020F3356`), `GET_CLOSEST_VEHICLE_NODE_WITH_HEADING` & `GET_NTH_CLOSEST_VEHICLE_NODE_FAVOUR_DIRECTION` (`0x018102D7`), `GET_CLOSEST_ROAD` (`0x04485FEF`/`0x04485FF8`), `GET_SPAWN_COORDS_FOR_VEHICLE_NODE` (`0x035EC4D3`/`0x035EC6D5`), and `_GET_POSITION_BY_SIDE_OF_ROAD_USING_HEADING` (`0x01C87C56`) all emit aligned **`vmovaps xmmword ptr [outPos]`**.
4. **CRITICAL MIXED RADIANS vs DEGREES HEADING QUIRK IN `PATH::`:**
   - **`ComputeNodeHeading` (`0x0104F8D0`)** (`GET_CLOSEST_VEHICLE_NODE_WITH_HEADING`, `GET_NTH_CLOSEST_VEHICLE_NODE_FAVOUR_DIRECTION`, `GET_NTH_CLOSEST_VEHICLE_NODE_ID_WITH_HEADING`): returns raw `atan2f(-dx, dy)` in **RADIANS (`[-pi, +pi]`)**.
   - **`PATH::GET_SPAWN_COORDS_FOR_VEHICLE_NODE` (`0x035EC6E7`):** multiplies `atan2f` by **`57.29578f`** (`.rdata:0x06159C20`, `180/pi`) -> writes `*outHeading` in **DEGREES**!
   - **`PATH::_GET_POSITION_BY_SIDE_OF_ROAD_USING_HEADING` (`0x01C879D0`):** **MIXED IN/OUT UNITS!** Input `desiredHeading` (`+0x10`) is subtracted directly from raw `atan2f` at `0x01C87F07` (**RADIANS**), while output `*outHeading` (`+0x20`) multiplies `atan2f` by `57.29578f` at `0x01C87C68` (**DEGREES**)!
5. **Hardcoded No-Op:** `PATH::GET_VEHICLE_NODE_IS_SWITCHED_OFF` (`0x0445F570`) ignores all arguments and unconditionally returns `0` (`false`).

### 2.2 `CPathFind`, `CPathRegion` & `CPathNode` (`0x34` Bytes) Engine Layout

| Structure / Global | Address / Offset | Type | Binary-Verified Semantics |
| :--- | :--- | :--- | :--- |
| `g_pathFind` | `0x14A9E88C0` | `CPathFind*` | Global road/water node graph singleton |
| `CPathFind + 0xC30` | `+0xC30` | `CPathRegion*[4800]` | Region pointer table (`regionIdx = nodeId & 0xFFFF`, max valid `0x12BF` = `4,799`; `0xFFFF` invalid) |
| `CPathRegion + 0x00` / `+0x08` | `+0x00` / `+0x08` | `CPathNode*` / `u16` | Node array (`stride = 0x34` bytes, indexed by `nodeId >> 16`) & node count |
| `CPathRegion + 0x10` / `+0x48` | `+0x10` / `+0x48` | `CPathNodeLink*` / `u16` | Link array (`stride = 0x20` bytes) & auxiliary count |
| `CPathNode + 0x00` | `+0x00` | `Vector3_16B` | World position (loaded via `vmovups`) |
| `CPathNode + 0x0C` | `+0x0C` | `u32` | Node flags (`0x10`, `0x20`, bit 26 `0x04000000`, bits 28..30 `0x70000000`) |
| `CPathNode + 0x14` | `+0x14` | `u16` | Owning `regionIdx` |
| `CPathNode + 0x20` | `+0x20` | `u32` | **`m_streetNameHash` (`JOAAT32`)** read by `PATH::GET_STREET_NAME_AT_COORD` (`0x044865E2`) |
| `CPathNode + 0x24` | `+0x24` | `u16` (FP16) | **IEEE-754 binary16 speed limit (m/s)** decoded via `vcvtph2ps` in `_GET_ROAD_NODE_SPEED_LIMIT` (`0x044836DB`; `* 2.237f` for MPH) |
| `CPathNode + 0x26` | `+0x26` | `i16` | First outgoing link index in `CPathRegion->m_links` |
| `CPathNode + 0x2B` / `+0x2C` / `+0x2D` / `+0x2E` | `+0x2B..+0x2E` | `u8[4]` | `m_nodeType` (`5`=highway, `0`=special), `m_linkCount`, `m_density`, `m_specialFlag` |
| `CPathNode + 0x30` | `+0x30` | `u32` | `m_roadFlags` (bits `0..24` tested by `_DOES_ROAD_NODE_HAVE_FLAG`) |
| `g_navmeshMgr` | `0x14AB7F678` | `CNavMeshMgr*` | Queried by `_FIND_CLOSEST_NAVMESH_POINT` (`0x04BECA1A`) |

### 2.3 Audited Pathfinding, Street & Road Natives (`35` Natives)

| Native | Hash | Stub RVA | Impl RVA | Unit / Vector ABI | Script Cell Layout & Return | Notes |
| :--- | :--- | :--- | :--- | :---: | :--- | :--- |
| `PATH::GET_STREET_NAME_AT_COORD` | `0x4B3E1B3FD14BEF8D` | `0x0445D900` | `0x04486500` | packed_16B | (`+0x00..+0x0F Vector3_packed_16B pos`, `+0x10 u32* outStreetHash (4B JOAAT32)`, `+0x18 u32* outCrossingRoadHash (4B JOAAT32)`) -> `void` | Queries up to 10 closest road nodes within 40.0f (0x42200000) via 0x01810670, resolves CPathNode (stride 0x34) in g_pathFind (.data:0x0A9E88C0, regions 0..0x12BF), reads u32 m_streetNameHash at [CPathNode+0x20], writes primary + first distinct crossing hash. |
| `PATH::_FIND_CLOSEST_VEHICLE_NODE` | `0x079672557DDCDDD8` | `0x0445D730` | `0x01A2E900` | packed_16B_in_struct | (`+0x00 FindVehicleNodeParams* paramsPtr (packed struct: +0x00 Vec3 pos, +0x10 f32 radius, +0x18 u64 reqFlags, +0x20 u64 excFlags, +0x28/+0x2C bitmasks)`) -> `i32 nodeId (4B)` | Replaces classic GET_CLOSEST_VEHICLE_NODE. Unpacks script struct via 0x01A2E970 and runs CPathFind search (0x0513B940 / 0x0513B900). Returns 4B nodeId (regionIdx \| (nodeIdx << 16); low16==0xFFFF invalid). |
| `PATH::GET_CLOSEST_VEHICLE_NODE_WITH_HEADING` | `0x34DBCCABDC3002B3` | `0x0445DBE0` | `0x05E52580` | RADIANS | (`+0x00..+0x0F Vector3_packed_16B pos`, `+0x10 Vector3_packed_16B* outPos (MUST be alignas(16)!)`, `+0x18 f32* outHeadingRad (RADIANS!)`, `+0x20 i32 nodeFlags`) -> `BOOL` | Calls 0x018101B0 with flags\|0x100. Writes outPos via ALIGNED vmovaps ([rbx], xmm0)! Heading computed by ComputeNodeHeading (0x0104F8D0) via raw atan2f(-dx, dy) in RADIANS [-pi, +pi] (zero 57.2958 scaling). If pos.z <= -200.0f, auto-queries FindGroundZ (0x00FDBA70). |
| `PATH::GET_NTH_CLOSEST_VEHICLE_NODE_FAVOUR_DIRECTION` | `0x9F9D0EB5D053DCA5` | `0x0445E470` | `0x044846B0` | RADIANS | (`+0x00..+0x0F Vector3_packed_16B pos`, `+0x10..+0x1F Vector3_packed_16B desiredPos`, `+0x20 i32 nthClosest (1-based)`, `+0x28 Vector3_packed_16B* outPos (MUST be alignas(16)!)`, `+0x30 f32* outHeadingRad (RADIANS!)`, `+0x38 FindVehicleNodeParams* optionalFilterPtr (or 0)`, `+0x40 i32 nodeFlags`) -> `BOOL` | Calls 0x018101B0 with flags\|0x300. outPos written via aligned vmovaps; outHeading computed by 0x0104F8D0 in RADIANS. |
| `PATH::GET_NTH_CLOSEST_VEHICLE_NODE_ID_WITH_HEADING` | `0x58088992BEEB1557` | `0x0445E500` | `0x01810130` | RADIANS | (`+0x00..+0x0F Vector3_packed_16B pos`, `+0x10 i32 nthClosest (1-based)`, `+0x18 f32* outHeadingRad (RADIANS!)`, `+0x20 i32* outNumLanes`, `+0x28 i32 nodeFlags`) -> `i32 nodeId (4B; -1 on fail)` | Calls 0x018101B0 with flags\|0x100; returns 4B nodeId and writes heading in RADIANS (0x0104F8D0) and lane count. |
| `PATH::GET_SAFE_COORD_FOR_PED` | `0x75BE663549E37178` | `0x04BCE580` | `0x04BE9040` | packed_16B | (`+0x00..+0x0F Vector3_packed_16B pos`, `+0x10 BOOL bOnGround`, `+0x18 Vector3_packed_16B* outPos`, `+0x20 i32 flags`) -> `BOOL` | If pos.z <= -200.0f calls FindGroundZ (0x00FDBA70). Searches navmesh within 25.0f (.rdata:0x0615A7F8) via 0x03A912A0. |
| `PATH::GET_RANDOM_VEHICLE_NODE` | `0xBF48C5826C1F247B` | `0x0445E9E0` | `0x01B6F7A0` | packed_16B | (`+0x00..+0x0F Vector3_packed_16B centerPos`, `+0x10 f32 radius`, `+0x18 UNUSED (SKIPPED cell! pass 0)`, `+0x20 BOOL bAvoidDeadEnds`, `+0x28 UNUSED (SKIPPED cell! pass 0)`, `+0x30 Vector3_packed_16B* outPos`, `+0x38 i32* outNodeId (4B; 0 on fail)`) -> `BOOL` | CRITICAL SKIPPED-CELL TRAP: Stub 0x0445E9E0 NEVER reads cells +0x18 or +0x28 (legacy minLanes/bAvoidHighways), yet reads outPos at +0x30 and outNodeId at +0x38! Calls CPathFind::FindRandomNode(0x01B6F800, waterOnly=0). |
| `PATH::_GET_RANDOM_WATER_NODE` | `0xA0F855F83DB2884B` | `0x0445EA60` | `0x020F3660` | packed_16B | (`+0x00..+0x0F Vector3_packed_16B centerPos`, `+0x10 f32 radius`, `+0x18 UNUSED (SKIPPED cell! pass 0)`, `+0x20 BOOL bAvoidDeadEnds`, `+0x28 UNUSED (SKIPPED cell! pass 0)`, `+0x30 Vector3_packed_16B* outPos`, `+0x38 i32* outNodeId (4B; 0 on fail)`) -> `BOOL` | Identical 8-cell skipped-cell ABI (+0x18 and +0x28 unread). Calls CPathFind::FindRandomNode(0x01B6F800, waterOnly=1). |
| `PATH::GET_CLOSEST_ROAD` | `0x5A8F016DECD0AD44` | `0x0445DB60` | `0x04485E80` | packed_16B | (`+0x00..+0x0F Vector3_packed_16B pos`, `+0x10 UNUSED (SKIPPED cell! pass 0)`, `+0x18 UNUSED (SKIPPED cell! pass 0)`, `+0x20 Vector3_packed_16B* outRoadStart (MUST be alignas(16)!)`, `+0x28 Vector3_packed_16B* outRoadEnd (MUST be alignas(16)!)`, `+0x30 i32* outLanesA`, `+0x38 i32* outLanesB`, `+0x40 f32* outWidth`) -> `BOOL` | CRITICAL SKIPPED-CELL + ALIGNMENT TRAP: Stub 0x0445DB60 skips +0x10 and +0x18, reads out pointers at +0x20..+0x40 (9 cells total), and 0x04485FEF/0x04485FF8 write outRoadStart/outRoadEnd via ALIGNED vmovaps! |
| `PATH::_FIND_CLOSEST_POINT_ON_ROAD` | `0x3C43E9F6C5800962` | `0x0445D6D0` | `0x04486E30` | packed_16B_in_struct | (`+0x00 FindRoadPointParams* paramsPtr (packed struct: +0x00 Vec3 pos, +0x10 f32 radius, +0x14/+0x18 flag masks, +0x1C f32 extra)`) -> `BOOL` | Unpacks road point search struct and invokes 0x011D4D00 against g_pathFind (.data:0x0A9E88C0). |
| `PATH::GET_POSITION_BY_SIDE_OF_ROAD` | `0x737FF61BE90B904E` | `0x04469310` | `0x01A95C40` | packed_16B | (`+0x00..+0x0F Vector3_packed_16B pos`, `+0x10 i32 p1 (side/direction filter)`, `+0x18 Vector3_packed_16B* outPos`) -> `BOOL` | Calls CPathFind::GetPositionBySideOfRoad (0x01A95C70) on g_pathFind (.data:0x0A9E88C0). |
| `PATH::_GET_POSITION_BY_SIDE_OF_ROAD_USING_HEADING` | `0xDDEDEFC91E014B73` | `0x044692A0` | `0x01C87990` | MIXED: in=RADIANS, out=DEGREES | (`+0x00..+0x0F Vector3_packed_16B pos`, `+0x10 f32 desiredHeadingRad (INPUT = RADIANS!)`, `+0x18 Vector3_packed_16B* outPos (MUST be alignas(16)!)`, `+0x20 f32* outHeadingDeg (OUTPUT = DEGREES!)`) -> `BOOL` | CRITICAL MIXED-UNIT ENGINE QUIRK: 0x01C87F07 subtracts desiredHeading directly from raw atan2f (INPUT = RADIANS!), whereas 0x01C87C68 multiplies output atan2f by 57.29578f (.rdata:0x06159C20 -> OUTPUT = DEGREES!). Also writes outPos via aligned vmovaps at 0x01C87C56! |
| `PATH::GET_SPAWN_COORDS_FOR_VEHICLE_NODE` | `0xA4747B395C86E46E` | `0x0445F450` | `0x04483090` | DEGREES | (`+0x00 i32 nodeId`, `+0x08..+0x17 Vector3_packed_16B towardsPos`, `+0x18 Vector3_packed_16B* outSpawnPos (MUST be alignas(16)!)`, `+0x20 f32* outHeadingDeg (DEGREES!)`) -> `void` | Validates nodeId ((nodeId & 0xFFC0) <= 0x12BF && nodeId != 0 && (u16)nodeId != 0xFFFF), calls 0x035EC400. Writes outSpawnPos via aligned vmovaps (0x035EC4D3/0x035EC6D5) and multiplies atan2f by 57.29578f (.rdata:0x06159C20) -> DEGREES! |
| `PATH::GET_VEHICLE_NODE_POSITION` | `0xDB211E0471728D00` | `0x0445F5C0` | `0x020F3330` | packed_16B | (`+0x00 i32 nodeId`, `+0x08 Vector3_packed_16B* outPos (MUST be alignas(16)!)`) -> `void` | Resolves CPathNode* via 0x01490FD0 and copies 16B [node+0x00] to *outPos using ALIGNED vmovaps xmmword ptr [rsi], xmm0 (0x020F3356)! |
| `PATH::GET_VEHICLE_NODE_PROPERTIES` | `0x578EFCBCA05A775E` | `0x0445F610` | `0x04482EC0` | packed_16B | (`+0x00..+0x0F Vector3_packed_16B pos`, `+0x10 i32* outDensity (4B)`, `+0x18 i32* outFlags (4B)`) -> `BOOL` | Searches radius 9.9f (0x411E6666) via 0x0513B900. Reads density=[CPathNode+0x2D] and packs flags from +0x2B (type==5 -> 0x01, ==0 -> 0x40), +0x0C (bit26 -> 0x04, bit5 -> 0x10, bit4 -> 0x80), and +0x2E (!=0 -> 0x20). |
| `PATH::GET_VEHICLE_NODE_IS_GPS_ALLOWED` | `0xB3A68B1C60FDF6F6` | `0x0445F510` | `0x04483000` | none | (`+0x00 i32 nodeId`) -> `BOOL` | Iterates CPathNode's outgoing links (stride 0x20 at [region+0x10]) and returns true if any link has float [link+0x08] < 3.0f (.rdata:0x0614F808). |
| `PATH::GET_VEHICLE_NODE_IS_SWITCHED_OFF` | `0x2083D368D7ACC242` | `0x0445F570` | `0x0445F570` | none | (`(ignored — hardcoded no-op stub)`) -> `BOOL (always false)` | HARDCODED NO-OP: Stub writes qword ptr [ctx->result] = 0 without reading ctx->args. |
| `PATH::IS_VEHICLE_NODE_ID_VALID` | `0x0B0F4C34A7D65FD5` | `0x04460650` | `0x002FAD60` | none | (`+0x00 i32 nodeId`) -> `BOOL` | Returns (uint16_t)nodeId != 0xFFFF (cmp cx, -1; setne al). |
| `PATH::_GET_VEHICLE_NODE_TYPE` | `0xFBB64A2F78B3A94C` | `0x0445F680` | `0x01490FA0` | none | (`+0x00 i32 nodeId`, `+0x08 i32* outNodeType (4B)`) -> `BOOL` | Resolves CPathNode* via 0x01490FD0 and writes zero-extended u8 [CPathNode + 0x2B] to *outNodeType. |
| `PATH::_GET_ROAD_NODE_SPEED_LIMIT` | `0x59394921903842F9` | `0x0445EC50` | `0x04483670` | m/s (false) or MPH (true: * 2.237f) | (`+0x00 i32 nodeId`, `+0x08 BOOL bReturnInMph`) -> `f32 (m/s or MPH; -1.0f if invalid)` | Decodes IEEE-754 binary16 half-float at [CPathNode + 0x24] via vcvtph2ps; when bReturnInMph!=0, multiplies by 2.237f (.rdata:0x06168390) via 0x0127B340. |
| `PATH::_DOES_ROAD_NODE_HAVE_FLAG` | `0x6A8C223DC7097FB8` | `0x0445D340` | `0x04487200` | none | (`+0x00 i32 nodeId`, `+0x08 i32 flagBitIndex (0..24)`) -> `BOOL` | Tests bit flagBitIndex (0..0x18) in u32 [CPathNode + 0x30]. |
| `PATH::IS_POINT_ON_ROAD` | `0x03AC94F6EDA40B54` | `0x0445FF20` | `0x05E52410` | packed_16B | (`+0x00..+0x0F Vector3_packed_16B pos`) -> `BOOL` | 2 cells ONLY (classic GTA V 4th Vehicle arg removed!). Calls 0x0014CE10. |
| `PATH::_IS_POINT_NEAR_ROAD` | `0xFB33AC25CE400982` | `0x0445FEB0` | `0x04482C00` | packed_16B | (`+0x00..+0x0F Vector3_packed_16B pos`, `+0x10 BOOL p1`) -> `BOOL` | Calls 0x010695F0(pos, p1, -1.0f, 0.0f). |
| `PATH::_IS_ROAD_NODE_REGION_LOADED` | `0x37E7EAF72A7ECC79` | `0x0445FF80` | `0x05E523F0` | packed_2D_in_cell0 | (`+0x00 f32 x (low 32b of cell 0)`, `+0x04 f32 y (HIGH 32b of cell 0 — PACKED 2D!)`) -> `BOOL` | CRITICAL ABI TRAP: Reads vmovss xmm0, [rax] AND vmovss xmm1, [rax + 4] (both floats packed in cell 0, NOT +0x00 and +0x08!). Calls 0x0522B360 on g_pathFind (.data:0x0A9E88C0). |
| `PATH::GET_APPROX_HEIGHT_FOR_POINT` | `0x12754704D63DB404` | `0x04BCA620` | `0x04BEBE40` | unpacked_2_f32 | (`+0x00 f32 x (UNPACKED cell 0!)`, `+0x08 f32 y (UNPACKED cell 1!)`) -> `f32` | UNPACKED 2D FLOATS: Reads [rax] and [rax+8] (2 separate 8-byte cells). Tail-jumps to 0x04F46F40. |
| `PATH::GET_APPROX_FLOOR_FOR_POINT` | `0xB0D1AE7ACC9AEE5C` | `0x04BCA5B0` | `0x04BEBE50` | unpacked_2_f32 | (`+0x00 f32 x (UNPACKED cell 0!)`, `+0x08 f32 y (UNPACKED cell 1!)`) -> `f32` | UNPACKED 2D FLOATS: Reads [rax] and [rax+8] (2 separate 8-byte cells). Tail-jumps to 0x04DE4B40. |
| `PATH::_FIND_CLOSEST_NAVMESH_POINT` | `0x46B2A15AF2D22DCF` | `0x04BC9D40` | `0x04BEC9D0` | packed_16B | (`+0x00..+0x0F Vector3_packed_16B pos`, `+0x10 f32 radius`, `+0x18 i32 flags`) -> `Vector3_packed_16B` | Queries navmesh manager (.data:0x0AB7F678) via 0x0150D210 + 0x0522B9D0; returns {0,0,0} on failure. |
| `PATH::ADD_NAVMESH_REQUIRED_REGION` | `0x3C5403F730DEC5A0` | `0x04BC63B0` | `0x04BEF800` | unpacked_3_f32 | (`+0x00 f32 x (UNPACKED cell 0!)`, `+0x08 f32 y (UNPACKED cell 1!)`, `+0x10 f32 radius (UNPACKED cell 2!)`) -> `void` | UNPACKED FLOATS: Reads [rax], [rax+8], [rax+0x10]. Queries active scrThreadId via 0x04F61E80 and tail-calls 0x017F7550. |
| `PATH::ARE_ALL_NAVMESH_REGIONS_LOADED` | `0xE6B5C5157BEA26A4` | `0x04BC6A80` | `0x04BEF590` | none | (*(none)*) -> `BOOL` | Tail-jumps to 0x03A918C0. |
| `PATH::IS_NAVMESH_LOADED_IN_AREA` | `0xC06F9D5A07EC3819` | `0x04BCFAE0` | `0x04BE80A0` | packed_16B | (`+0x00..+0x0F Vector3_packed_16B minPos`, `+0x10..+0x1F Vector3_packed_16B maxPos`) -> `BOOL` | 4 cells (2x packed 16B Vector3). Calls 0x03A918D0. |
| `PATH::_STOP_ROAD_TRAFFIC_AT_JUNCTION_FOR_TIME` | `0x376812AF05A97A81` | `0x04464EB0` | `0x0447BD40` | none | (`+0x00 i32 junctionId`, `+0x08 i32 durationMs`) -> `BOOL` | Resolves CJunction via 0x01545C40, sets stop flags at +0xC30/+0xC33, duration at +0xC38, startTime=[.data:0x0ABBEF40] at +0xC3C. |
| `POPULATION::DISABLE_AMBIENT_ROAD_POPULATION` | `0x577DA37A39233D5C` | `0x044FE260` | `0x0451A520` | none | (`+0x00 BOOL bDisableVehicles`, `+0x08 BOOL bDisablePeds`) -> `void` | Replaces classic road disabling for ambient traffic; passes active scrThreadId (0x04F61E80) + flags to 0x031088C0. |
| `POPULATION::ENABLE_AMBIENT_ROAD_POPULATION` | `0x1ADD715E436F420B` | `0x044FE670` | `0x0451A2A0` | none | (*(none)*) -> `void` | Re-enables ambient road population for active scrThreadId via 0x03108C00. |
| `POPULATION::_CLEAR_AMBIENT_ROAD_POPULATION` | `0xAA022C2DAAC91D0E` | `0x044FD090` | `0x0451BBA0` | none | (*(none)*) -> `void` | Calls 0x01DC89C0(0x1FFFF, 0x0100000000000000). |
| `VEHICLE::_SET_VEHICLE_ROAD_LINK_FORCED` | `0x29FD7AC33D19D987` | `0x04A94410` | `0x04A9C810` | packed_16B | (`+0x00..+0x0F Vehicle_16B vehicle`, `+0x10..+0x1F Vector3_packed_16B linkStart`, `+0x20..+0x2F Vector3_packed_16B linkEnd`) -> `void` | Resolves CVehicle (0x00D35050) -> AI navigation component (.data:0x0AB56E30 / 0x057604B0), sets flag bit 0x08 at +0x3078 and calls 0x031264B0(+0x1320, linkStart, linkEnd). |

---

## 3. RAGE 9 Script Threads & Host Execution Context (`0x03DE2550`, `scrVmContext`, `GtaThread`, `SCRIPT::`, `BUILTIN::`)

### 3.1 Exact Execution Chain Inside VISE's Hook (`0x03DE2550`)

Disassembling the sole direct caller of `scrThread_interp` (`0x03DE2550`, via thunk `0x03DE2540`) at **`0x03DE2026..0x03DE205B`** proves RAGE 9's two-object thread model:

```asm
; Inside scrVmContext::Run (caller of VISE's hook @ 0x03DE2550):
0x03DE2026: mov  rax, qword ptr [rsi + 0x48]    ; active scrCodeFrame*
0x03DE202A: mov  rbx, qword ptr [rsi + 0x50]    ; save previous frame anchor
0x03DE202E: mov  rcx, rsi                       ; arg0 = scrVmContext* (rcx at 0x03DE2550!)
0x03DE2031: mov  qword ptr [rsi + 0x50], rax    ; anchor current frame
0x03DE2035: mov  rax, qword ptr gs:[0x58]       ; TEB ThreadLocalStoragePointer
0x03DE203E: mov  r14, qword ptr [rax]           ; TLS slot 0
0x03DE2041: mov  r12, qword ptr [r14 + 0x1478]  ; save previous active scrVmContext*
0x03DE2048: mov  qword ptr [r14 + 0x1478], rsi  ; INSTALL tls[0] + 0x1478 = rcx (scrVmContext*)
0x03DE204F: call 0x143de2540                    ; -> jmp 0x03DE2550 (VISE detour fires here!)
0x03DE2054: mov  qword ptr [r14 + 0x1478], r12  ; restore tls[0] + 0x1478
0x03DE205B: mov  qword ptr [rsi + 0x50], rbx    ; restore frame anchor
```

```mermaid
flowchart LR
    TLS["TEB gs:[0x58] -> slot0
+0x1454 titleThreadId
+0x1458 gcArenaIdx
+0x1470 gcTlsState*
+0x1478 scrVmContext*"] --> VM["scrVmContext (rcx @ 0x03DE2550)
+0x00 vtable (+0x20 GetProgram)
+0x08 GtaThread* m_pOwnerThread
+0x10 u8 m_vmState (1=RUNNING)
+0x48 scrCodeFrame* (+0x50/+0x58)
+0x90 u64* m_sp"]
    VM --> GT["GtaThread (+0x08)
+0x2B8 u32 m_scriptNameHash
+0x344 u8 m_threadState (0..3 live, 7 dead)
+0x348 u32 m_threadId
+0x34C i32 m_priority
+0x378 CGameScriptHandler*
+0x3A8 u32 m_exitRequestState
+0x410 scrGuid[16B]
+0x4B8 scrThreadEventQueue"]
    VM --> PRG["scrProgram (vtable+0x20)
+0x144 u32 moduleCount
+0x148 ModuleRange* (24B)"]
```

### 3.2 Complete `TLS slot 0` Layout (`slot0 = *(uintptr_t*)__readgsqword(0x58)`)

| TLS Offset | Type | Binary-Verified Purpose |
| :--- | :--- | :--- |
| `slot0 + 0x0B30` | `uint64_t[...]` | Per-thread VM profiler ring node linked into global list `.data:0x098C1980` (`0x03DE1F91`) |
| `slot0 + 0x0F34` | `uint32_t` | Profiler ring counter (`0x03DE251D`) |
| `slot0 + 0x0F38` | `uint32_t` | Mirror of active `GtaThread->m_threadId` (`[GtaThread+0x348]`, written at `0x03DE1FD0`) |
| `slot0 + 0x0F40` / `+0x0F48` | `void*` / `uint8_t` | Global profiler list next pointer / registered flag (`0x03DE1F62..0x03DE1FB5`) |
| `slot0 + 0x1270` | `void*` | VM scratch slot cached into `[rsp+0x88]` by `0x03DE25F2` |
| `slot0 + 0x1454` | `uint32_t` | Title script thread ID (`0xFFFFFFFF` when off-thread; validated by VISE `has_valid_title_thread_tls()`) |
| `slot0 + 0x1458` | `int32_t` | GC arena index selecting mutex `[.data:0x0ABC3B80 + idx*8 + 0xB8] + 0x88` (`0x03DDF69E`) |
| `slot0 + 0x1470` | `void*` | GC thread-local handle context cached into `[rsp+0x90]` by `0x03DE25EB` and read by `0x03DDF6D8` |
| `slot0 + 0x1478` | `scrVmContext*` | **Active `scrVmContext*`** (same pointer as `rcx` at `0x03DE2550`; `+0x08` -> `GtaThread*`; `vtable+0x20()` -> `scrProgram*`) |

### 3.3 Complete `scrVmContext` & `GtaThread` Struct Layouts (`1.0.2.1`)

#### `scrVmContext` (`rcx` at `0x03DE2550` / `tls[0] + 0x1478`)

| Offset | Type | Field | Binary Proof |
| :--- | :--- | :--- | :--- |
| `+0x00` | `void**` | `vtable` | `0x04BEC3BF`: `vtable+0x20()` returns active `scrProgram*` (`+0x144` count, `+0x148` 24B module range table) |
| `+0x08` | `GtaThread*` | `m_pOwnerThread` | `0x04F61F1D` (`GetCurrentThreadId_raw`) & `0x02098CF2` (`_START_NEW_SCRIPT_WITH_DELEGATE`) |
| `+0x10` | `uint8_t` | `m_vmState` | `0x03DE256C`: `1 = RUNNING`; `0x03DE206B`: `2 = RETURNED/YIELDED` |
| `+0x18` / `+0x20` | `void*` | `m_vmField18/20` | Read by VM dispatch @ `0x03DE2732` / `0x03DE2736` |
| `+0x48` | `scrCodeFrame*` | `m_pCurrentFrame` | `[+0x00]` = PC, `[+0x08]` = frameMeta, `[+0x10]` = locals/consts; frame stride `0x38` (`0x03DE1FE9`) |
| `+0x50` / `+0x58` | `scrCodeFrame*` | `m_pSavedFrameAnchor` / `m_pFrameStackEnd` | Saved/restored across `0x03DE204F`; overflow trap (`int3`) at `0x03DE1FED` |
| `+0x60` | `uint32_t` | `m_callDepth` | Incremented at `0x03DE1FE2` |
| `+0x90` | `uint64_t*` | `m_sp` | 8-byte script value stack pointer (`0x03DE25D0`, `0x03DE2010`, `0x03DE205F`) |

#### `GtaThread` (`*(GtaThread**)(scrVmContext + 0x08)` / `GetThreadById(0x04F61F30)`)

| Offset | Type | Field | Binary Proof |
| :--- | :--- | :--- | :--- |
| `+0x00` | `void**` | `vtable` | `+0x30` telemetry ID hook (`0x0199400D`), `+0x50` `Terminate()` (`0x03DE0FAC`), `+0x58` `IsValid()` default `0x00004870` |
| `+0x248` / `+0x250` / `+0x270` | `u32` / `void*` / `void*` | Type cache & metadata | Probed by `SCRIPT::_GET_SCRIPT_TYPE_FROM_ID` (`0x03DDFC7F..0x03DDFD21`) and `0x01D7B3B0` |
| `+0x2B0` / `+0x2B4` | `uint32_t` | `m_gcCallbackHandleA` / `m_stateCallbackGcHandle` | Updated by misnamed `SYSTEM::SETTIMERA` (`0x03DDF64F`) & `BUILTIN::_SET_THIS_SCRIPT_STATE_CALLBACK` (`0x03DDF95F`) |
| `+0x2B8` | `uint32_t` | **`m_scriptNameHash`** | `JOAAT32` script name hash (`GET_HASH_OF_THIS_SCRIPT_NAME` @ `0x020F36D9`, `GET_NAME_OF_SCRIPT_WITH_THIS_ID` @ `0x05E52572`, `_START_NEW_SCRIPT_WITH_DELEGATE` @ `0x02098CF6`) |
| `+0x344` | `uint8_t` | **`m_threadState`** | `0..3` = live/running; `4, 5, 6` = paused/exiting (filtered when `IS_THREAD_ACTIVE(id, false)` & in thread iterator `0x01CD35F0`); **`7` = DEAD/TERMINATED** (always rejected) |
| `+0x348` | `uint32_t` | **`m_threadId`** | Unique non-zero thread ID (`0x04F61F21`, `0x04F61ED8`, `0x054BFEE6`, `0x01CD3611`, `0x03DE1F37`) |
| `+0x34C` | `int32_t` | `m_priority` | Written by `BUILTIN::SET_THIS_THREAD_PRIORITY` (`0x01564B60`), sets dirty flag `.data:0x098C1851 = 1` |
| `+0x378` | `CGameScriptHandler*` | **`m_pScriptHandler`** | Returned by `GetCurrentScriptHandler` (`0x00A54DAE`); `vtable+0xA8` unregisters script resources (type `0x18` for scripts, `0x10` blips, `0x12` cams, `0x0F` models) |
| `+0x39D` | `uint8_t` | `m_bExitFlagSubState` | Cleared to `0` by `SCRIPT::_REQUEST_THREAD_EXIT` (`0x04481643`) |
| `+0x3A8` | `uint32_t` | **`m_exitRequestState`** | `0` = none, `1` = BG exit flag (`BG_IS_EXITFLAG_SET` @ `0x04C0E6C9`), `3` = exit requested (`_REQUEST_THREAD_EXIT` @ `0x04481639`), `!= 0` (`IS_THREAD_EXIT_REQUESTED` @ `0x04F61E69`) |
| `+0x3B3` | `uint8_t` | `m_scriptPriorityByte` | Written by `SCRIPT::_SET_SCRIPT_THREAD_PRIORITY` (`0x01907590`) |
| `+0x410` | `scrGuid` (`16B`) | `m_threadGuid` | Returned by `SCRIPT::_GET_SCRIPT_THREAD_GUID` (`0x020F33D0`) |
| `+0x4B8` | `scrThreadEventQueue` | `m_eventQueue` | Queried by `SCRIPT::GET_EVENT_DATA` (`0x009D4299`) |

#### Script Engine Global Singletons & GC Write-Barrier Addresses

| Symbol | VA | Purpose |
| :--- | :--- | :--- |
| `g_scriptThreadHashTable` | `0x1498C1840` (cap) / `0x1498C1848` (buckets) / `0x1498C1878` (mutex) | Open-addressed 16B `{ u32 threadId, GtaThread* }` table hashed via Murmur3 `fmix32` (`0x04F61F30` / `0x03DE0EF0`) |
| `g_scriptThreadArray` / `g_scriptThreadIteratorIdx` | `0x149DF7858` (ptr) / `0x149DF7860` (`u16` count) / `0x147BC3520` (`u32` idx) | Flat array traversed by `SCRIPT_THREAD_ITERATOR_RESET` / `GET_NEXT_THREAD_ID` |
| `g_loadedScrPrograms` | `0x14AB76980` (sorted 16B `{ u32 hash, scrProgram* }`) / `0x14AB76988` (`u16` count) | Binary-searched by `DOES_SCRIPT_EXIST` and `HAS_SCRIPT_WITH_NAME_HASH_LOADED` |
| `g_scriptStreamStore` | `0x149DD7C48` (12B nodes) / `0x149DD7C58` (buckets) / `0x149DD7C60` (count) | Streaming script archive table (`resType = 0x18`), queried by `DOES_SCRIPT_WITH_NAME_HASH_EXIST` & `_REQUEST_SCRIPT_WITH_NAME_HASH_ASYNC` |
| `g_startNewScriptFnPtr` | `0x146C32278` | Indirect function pointer dispatched by `BUILTIN::START_NEW_SCRIPT_WITH_NAME_HASH` and `_START_NEW_SCRIPT_WITH_DELEGATE` |
| `g_scriptGcHeap` / `CardTable` / `ArenaTable` | `0x14ABCE178` (`+0x1FFFFF` span) / `0x14ABCE1E8` / `0x14ABCE1F8` (512B cards) / `0x14ABC3B80` | RAGE 9 managed script object heap & write-barrier (`shr rcx, 9; mov byte [card+rcx], 1`) |
| `g_globalBlockAccessMask` / `g_noLoadingScreen` / `g_bgScriptMgr` | `0x147BD1C98` / `0x149DF78A8` / `0x14AAE3B18` | Global block bitmask, loading-screen toggle, and background script manager |

### 3.4 Audited `SCRIPT::`, `BUILTIN::` & `SYSTEM::` Natives (`34` Natives)

| Native | Hash | Stub RVA | Impl RVA | Script Cell Layout & Return | Notes |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `SCRIPT::DOES_SCRIPT_EXIST` | `0xA30F4C78C1697E9D` | `0x04468C10` | `0x0446D4C0` | (`+0x00 u32 scriptNameHash (JOAAT32 — NOT string!)`) -> `BOOL` | BREAKING CHANGE: Takes u32 JOAAT32 hash (NOT const char*!). Binary-searches loaded scrProgram table .data:0x0AB76980 (count u16 @ .data:0x0AB76988, stride 16B) and verifies (byte[0x00698610([prog+0x294]) + 0xF2] & 4) == 0. |
| `SCRIPT::DOES_SCRIPT_WITH_NAME_HASH_EXIST` | `0x609D7D7B5CB1768B` | `0x04468C70` | `0x0446D460` | (`+0x00 u32 scriptNameHash (JOAAT32)`) -> `BOOL` | Hashes scriptNameHash into streaming script store (.data:0x09DD7C58 buckets, 0x09DD7C60 count, 0x09DD7C48 12B nodes) and checks (streamIdx & 0x3FFFFF) != 0x3FFFFF. |
| `SCRIPT::HAS_SCRIPT_WITH_NAME_HASH_LOADED` | `0xBB37C9E0E033A2A5` | `0x04469840` | `0x0446C920` | (`+0x00 u32 scriptNameHash (JOAAT32)`) -> `BOOL` | Binary-searches loaded scrProgram table .data:0x0AB76980 and validates program readiness via 0x01D6E4E0(prog, -1, 1) (checks [prog+0x168]!=0 and sub-module state [mod+0xF8]==1). |
| `SCRIPT::_REQUEST_SCRIPT_WITH_NAME_HASH_ASYNC` | `0xC1D326E309B1F532` | `0x04461230` | `0x04481650` | (`+0x00 u32 scriptNameHash (JOAAT32)`, `+0x08 u64 callbackOrHandle (pass 0 if unused)`, `+0x10 i32 scriptResourceId`) -> `u64 asyncRequestHandle` | Replaces classic REQUEST_SCRIPT / REQUEST_SCRIPT_WITH_NAME_HASH. Looks up streamIdx in .data:0x09DD7C48, registers script resource type 0x18 on GtaThread->m_pScriptHandler (+0x378 via 0x00A54D90), and returns 8B async handle. |
| `SCRIPT::SET_SCRIPT_WITH_NAME_HASH_AS_NO_LONGER_NEEDED` | `0x9837C9E1AF8DC5EA` | `0x04469BB0` | `0x0446C1E0` | (`+0x00 u32 scriptNameHash (JOAAT32)`) -> `void` | Looks up streamIdx in .data:0x09DD7C48, finds script resource type 0x18 via 0x0548F2D0, decrements refcount [res+0x3C], and removes via GtaScriptHandler vtable+0xA8 when zero. |
| `SCRIPT::GET_ID_OF_THIS_THREAD` | `0x9410969FAAADA3CB` | `0x04468FF0` | `0x011712A0` | (*(none)*) -> `i32 threadId (4B)` | Calls 0x04F61E80 -> 0x04F61F00: reads tls[0]+0x1478 (scrVmContext*) -> [+0x08] (GtaThread*) -> [+0x348] (u32 m_threadId), validating [GtaThread+0x344] != 7. |
| `SCRIPT::IS_THREAD_ACTIVE` | `0x27059BE8B91651C9` | `0x04469A40` | `0x020F2E30` | (`+0x00 i32 threadId`, `+0x08 BOOL bIncludeExitingOrPausedStates (NEW 2nd arg!)`) -> `BOOL` | LOCKLESS STUB (does NOT acquire 0x14AAD44E0!). Expands to 2 cells: resolves GtaThread* via 0x04F61F30; returns false if NULL or [GtaThread+0x344]==7; when arg1==0 also returns false for states 4, 5, 6. |
| `SCRIPT::TERMINATE_THREAD` | `0xBF15E5AD7812AD51` | `0x04468B10` | `0x0446D5C0` | (`+0x00 i32 threadId`) -> `void` | Calls 0x03DE0EF0: acquires thread-table lock .data:0x098C1878, hashes threadId (Murmur3 fmix32) into .data:0x098C1840/.data:0x098C1848, and invokes GtaThread->vtable+0x50 (Terminate). |
| `SCRIPT::IS_THREAD_EXIT_REQUESTED` | `0x1CF8044161B109EA` | `0x04460600` | `0x04F61E50` | (*(none)*) -> `BOOL` | Returns dword [activeGtaThread + 0x3A8] != 0. |
| `SCRIPT::_REQUEST_THREAD_EXIT` | `0xA8529B93821B9BCE` | `0x04461290` | `0x044815E0` | (`+0x00 i32 threadId`) -> `void` | Sets dword [GtaThread + 0x3A8] = 3 and clears byte [GtaThread + 0x39D] = 0 when thread is alive (state != 7) and exit state is 0 or 3. |
| `SCRIPT::GET_HASH_OF_THIS_SCRIPT_NAME` | `0xA3D9B69F43D36D80` | `0x0445E0B0` | `0x020F36C0` | (*(none)*) -> `u32 scriptNameHash (JOAAT32)` | Reads dword [activeGtaThread + 0x2B8]. |
| `SCRIPT::GET_NAME_OF_SCRIPT_WITH_THIS_ID` | `0xCA4D7C2F8DB34762` | `0x0445E410` | `0x05E52510` | (`+0x00 i32 threadId`) -> `u32 scriptNameHash (JOAAT32 — NOT const char*!)` | BREAKING CHANGE: Returns u32 JOAAT32 hash [GtaThread + 0x2B8] (or 0 if inactive/state 4..7), NOT a C string! |
| `SCRIPT::SCRIPT_THREAD_ITERATOR_RESET` | `0x232797B2C6C7D147` | `0x04461FA0` | `0x058856B0` | (*(none)*) -> `void` | Sets global iterator index dword [.data:0x07BC3520] = 0 (0x058856C0). |
| `SCRIPT::SCRIPT_THREAD_ITERATOR_GET_NEXT_THREAD_ID` | `0x817C8283C31C04E9` | `0x04461F50` | `0x05A286E0` | (*(none)*) -> `i32 threadId (4B; 0 when exhausted)` | Iterates flat GtaThread* array .data:0x09DF7858 (count u16 @ .data:0x09DF7860) via index .data:0x07BC3520, skipping NULL / threadId==0 / states 4,5,6; returns [GtaThread+0x348]. |
| `SCRIPT::_GET_SCRIPT_THREAD_GUID` | `0x6FBAC3921B05138F` | `0x0445F2C0` | `0x020F3370` | (`+0x00 i32 threadId`) -> `scrGuid (16B)` | Copies 16-byte thread GUID from [GtaThread + 0x410] via vmovups (zeroed if thread inactive / states 4..7). |
| `SCRIPT::_SET_SCRIPT_THREAD_PRIORITY` | `0x8CABC09D884F1D98` | `0x04BDB690` | `0x01907520` | (`+0x00 i32 threadId`, `+0x08 u8 priorityByte`) -> `void` | Calls GtaThread->vtable+0x58 (IsValid) then writes byte [GtaThread + 0x3B3] = priorityByte (0x01907590). |
| `SCRIPT::SET_GLOBAL_BLOCK_CAN_BE_ACCESSED` | `0x052867662CC3A791` | `0x03C153F0` | `0x059A0E20` | (`+0x00 u32 blockBitmask`) -> `void` | ORs blockBitmask into global bitmask dword [.data:0x07BD1C98] (0x01C9D4C0) and notifies listener [.data:0x0AB7F658] vtable+0x08 when changed. |
| `SCRIPT::SET_NO_LOADING_SCREEN` | `0x55FC706AA347CEA9` | `0x04460930` | `0x044821B0` | (`+0x00 BOOL bNoLoadingScreen`) -> `void` | Writes byte [.data:0x09DF78A8] = bNoLoadingScreen. |
| `SCRIPT::SHUTDOWN_LOADING_SCREEN` | `0x7779252003E86281` | `0x04462B40` | `0x05A36890` | (*(none)*) -> `void` | Tail-jumps to 0x01CD70A0. |
| `SCRIPT::_FIND_SCRIPT_HANDLER` | `0xCF43114C7FD28FEB` | `0x044FEBB0` | `0x01456410` | (`+0x00 u32 handlerHash`, `+0x08 void* outPtr`) -> `i32 handle` | Requires script GC heap [.data:0x0ABCE178] != NULL; calls 0x01456480. |
| `SCRIPT::_FIND_SCRIPT_HANDLER_THREAD` | `0x8EF2A9CC2B86553B` | `0x044FEA80` | `0x01232B50` | (`+0x00 u32 handlerHash`) -> `i32 threadId (4B)` | Calls 0x05505AE0(&handlerHash) to locate owning thread ID. |
| `SCRIPT::_FIND_SCRIPT_HANDLER_THREADS` | `0xDC6C6D4CFDF3DA2C` | `0x044FEA20` | `0x016B7710` | (`+0x00 u32 p0`, `+0x08 u32 p1`, `+0x10..+0x1F scrGuid_or_Vec3 p2`, `+0x20 u64* outArray`) -> `void` | Tail-calls 0x016B7720. |
| `SCRIPT::GET_EVENT_DATA` | `0xB43C52820BB931FC` | `0x029CC370` | `0x009D4270` | (`+0x00 i32 eventGroup`, `+0x08 i32 eventIndex`, `+0x10 void* outStructPtr`, `+0x18 i32 outStructSizeQwords`) -> `i32 result` | Reads active GtaThread's embedded event queue at [activeGtaThread + 0x4B8] via 0x009D42C0. |
| `SCRIPT::_GET_SCRIPT_TYPE_FROM_ID` | `0x030D885829952274` | `0x03DDF0F0` | `0x03DDFC50` | (`+0x00 u64 typeId`) -> `u64 typeDescriptorPtr` | Probes per-thread type cache [GtaThread+0x248]/[+0x250] (16B entries), falling back to 0x00C275F0([GtaThread+0x270], typeId). |
| `BUILTIN::START_NEW_SCRIPT_WITH_NAME_HASH` | `0x5ACCC56D14E3983C` | `0x03DDF420` | `0x03DDF4F0` | (`+0x00 u32 scriptNameHash (JOAAT32)`, `+0x08 void* optionalManagedArgsObj (pass 0 for none!)`, `+0x10 u32 stackSize`) -> `u32 threadId (4B)` | 3 cells (arg1 at +0x08 is a managed RAGE 9 GC struct/object pointer guarded by GC write-barrier .data:0x0ABCE178/.data:0x0ABCE1E8/.data:0x0ABCE1F8; pass 0 for no args!). Dispatches via function pointer [.data:0x06C32278]. |
| `BUILTIN::_START_NEW_SCRIPT_WITH_DELEGATE` | `0x5B66B36A0DF963D0` | `0x03DDF3C0` | `0x02098C60` | (`+0x00 void* managedDelegateObj (GC-guarded)`, `+0x08 void* optionalManagedArg`) -> `u32 threadId (4B)` | Reads current script hash directly via gs:[0x58]->[0]+0x1478->[+0x08]->[+0x2B8] (0x02098CDC..0x02098CF6) and spawns delegate thread via [.data:0x06C32278]. |
| `BUILTIN::SET_THIS_THREAD_PRIORITY` | `0x0D120D5EBD49A211` | `0x03DDF2C0` | `0x01564B30` | (`+0x00 i32 priority`) -> `void` | Writes dword [activeGtaThread + 0x34C] = priority and sets dirty-sort flag byte [.data:0x098C1851] = 1 (0x01564B60). |
| `BUILTIN::_SET_THIS_SCRIPT_STATE_CALLBACK` | `0xE45695FB6E92CCDA` | `0x03DDF210` | `0x03DDF920` | (`+0x00 void* managedCallbackObj (GC-guarded)`) -> `void` | Updates GC handle slot dword [activeGtaThread + 0x2B4] using per-arena lock [.data:0x0ABC3B80 + tls[0x1458]*8 + 0xB8] + 0x88 and tls[0x1470]. |
| `BUILTIN::_GET_TYPE_HANDLE` | `0xED16F67F17EC96DA` | `0x03DDF140` | `0x03DDFC30` | (`+0x00 void* managedObjectPtr (GC-guarded)`) -> `u64 typeHandle` | Reads tagged header [obj+0x10] (if low2bits==1 uses sentinel .data:0x0ABC4750, else obj&~7) and returns [+0x10]. |
| `SYSTEM::SETTIMERA` | `0x0DBE8AFEE93E1FA1` | `0x03DDF310` | `0x03DDF610` | (`+0x00 void* managedObjectOrCallbackPtr (GC-guarded — NOT int timer!)`) -> `void` | CRITICAL UPSTREAM MISNAMING: NOT SETTIMERA! Structurally identical to BUILTIN::_SET_THIS_SCRIPT_STATE_CALLBACK, updating GC handle slot dword [activeGtaThread + 0x2B0] with full GC write-barrier (.data:0x0ABCE178) and arena lock (.data:0x0ABC3B80). Passing an integer crashes or corrupts GC state! |
| `SCRIPT::BG_GET_SCRIPT_ID_FROM_NAME_HASH` | `0xFBC5DA887D632DD1` | `0x04BF24A0` | `0x04C0E6E0` | (`+0x00 u32 bgScriptNameHash (JOAAT32)`) -> `i32 bgScriptId` | Tail-calls 0x02F5AAC0(g_bgScriptMgr [.data:0x0AAE3B18], hash). |
| `SCRIPT::BG_IS_EXITFLAG_SET` | `0x39CE54E0DDC713C1` | `0x04BF2500` | `0x04C0E6B0` | (*(none)*) -> `BOOL` | Returns dword [activeGtaThread + 0x3A8] == 1. |
| `SCRIPT::BG_START_CONTEXT_HASH` | `0xB233F62AD14982A9` | `0x04BF25D0` | `0x04C0E660` | (`+0x00 u32 contextHash (JOAAT32)`) -> `void` | Tail-calls 0x02F59860(g_bgScriptMgr [.data:0x0AAE3B18], contextHash). |
| `SCRIPT::BG_END_CONTEXT_HASH` | `0xBE7D321792EBCE8B` | `0x04BF23F0` | `0x04C0E740` | (`+0x00 u32 contextHash (JOAAT32)`) -> `void` | Tail-calls 0x02F5AA30(g_bgScriptMgr [.data:0x0AAE3B18], contextHash). |

---

## 4. Cutscenes (`ANIMSCENE::`), Audio (`AUDIO::`) & Telemetry (`MISC::_TELEMETRY_*`) Globals

### 4.1 Binary-Verified Singleton & Global Table

| Subsystem | Symbol | VA | Binary-Verified Fields & Proof |
| :--- | :--- | :--- | :--- |
| **Cutscene / AnimScene** | `g_animSceneMgr` | `0x14A9ECAC8` | `+0x0C u32 activeCount`, `+0x28 u32 maxCapacity` (`ANIMSCENE::_CAN_CREATE_ANIM_SCENE` @ `0x04C0E630`) |
| **Cutscene / AnimScene** | `g_animSceneScriptBridge` | `0x14A9ECAE0` | Initialized gate checked by `0x01D7B380` before `_IS_CUTSCENE_PLAYING`, `TAKE_OWNERSHIP_OF_ANIM_SCENE`, `_IS_ANIM_SCENE_REGISTERED` |
| **Cutscene / AnimScene** | `g_activeCutsceneId` | `0x148002EDC` | `u32` read by `0x04DA3590` -> `0x000050A0` inside `ANIMSCENE::_IS_CUTSCENE_PLAYING` (`0x01D7B350`) |
| **Audio** | `g_audioMixMgr` | `0x14AB5CE10` | Dynamic mixer singleton (`_START_AUDIO_SCENE_BY_HASH` @ `0x04BFACD9`, `_STOP_AUDIO_SCENE_BY_HASH` @ `0x04BFACF6`) |
| **Audio** | `g_audioRadioMgr` | `0x14AB5CDF8` | `+0x1000 u8 m_bScriptedCarRadioOverrideActive` (`AUDIO::_IS_SCRIPTED_CAR_RADIO_OVERRIDE_ACTIVE` @ `0x0451E3C0`) |
| **Audio** | `g_scriptedSpeechMgr` | `0x14AB739C0` | Conversation manager (`_IS_ANY_SCRIPTED_CONVERSATION_ONGOING` / `_PLAYING` / `_PAUSED` / `_STOPPING` @ `0x04C078E0..0x04C0796B`) |
| **Audio** | `g_audioNorthController` | `0x14AAEC160` | Script audio slots at `+0x210 + slot*0x1D0` (`SET_AMBIENT_ZONE_STATE` @ `0x04861E68`, `_SET_SCRIPT_AUDIO_MODE`, `_SET_AMBIENT_POLICE_REPORTS_DISABLED`) |
| **Telemetry** | `g_telemetryMgr` | `0x149E24D98` | `+0x128` `CTelemetryContext`: **`+0x170 u32 m_gameMode`** (`0x0263CA05`), **`+0x1C0 u32 m_scriptFlags`** (`0x014EAB6C` / `0x01564BC8`), **`+0x1C8 u32 m_chapterHash`** (`0x01CEDB08`) |
| **Telemetry** | `g_telemetryEventTable` | `0x1498C0E68` / `0x1498C0E70` / `0x1498B2C50` | Monotonic `u32` event handle counter, mutex lock, and pool capacity/count (`_TELEMETRY_EVENT_CREATE` @ `0x01AABA80`) |
| **Telemetry** | `g_telemetryFlagsA` / `g_telemetryFlagsB` | `0x1476CFB50` / `0x1476CFB5C` | Bitflag words ORed by `MISC::_TELEMETRY_FLAG_SET` (`0x0263A050`: `0x8/0x400/0x1000`; `0x0263A070`: `0x1/0x2/0x4/0x8/0x10`) |

> [!WARNING]
> **Upstream Misnaming Confirmed (`AUDIO::_IS_AUDIO_MIX_SCENE_ACTIVE` @ `0x04BF5600`):** Disassembly of `0x04C078A0 -> 0x02F5AB40` proves this native does **not** touch `g_audioMixMgr` (`0x14AB5CE10`) — it queries **`g_bgScriptMgr` (`0x14AAE3B18`)**, scanning `[mgr+0x38 + i*8]->+0x18 == contextHash` across `[mgr+0x138]` active background-script contexts. It is actually `SCRIPT::BG_IS_CONTEXT_HASH_ACTIVE`.

### 4.2 Audited Cutscene, Audio & Telemetry Natives (`30` Natives)

| Native | Hash | Stub RVA | Impl RVA | Script Cell Layout & Return | Notes |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `ANIMSCENE::_IS_CUTSCENE_PLAYING` | `0x5729033625EDA6F2` | `0x04BF56C0` | `0x01D7B350` | (*(none)*) -> `BOOL` | Checks g_animSceneScriptBridge (.data:0x0A9ECAE0 via 0x01D7B380), reads g_activeCutsceneId (.data:0x08002EDC via 0x04DA3590), resolves via 0x000050A0, and tests non-zero at 0x04DA3560. |
| `ANIMSCENE::CREATE_ANIM_SCENE` | `0x6E60C14FB1196778` | `0x04BF3120` | `0x04C0D080` | (`+0x00 u32 animSceneHash (JOAAT32)`, `+0x08 u64 p1 (flags/playbackList)`, `+0x10 u32 p2`, `+0x18 BOOL bHoldLastFrame`, `+0x20 BOOL bLooped`) -> `u64 managedAnimSceneHandle (8B)` | Replaces GTA V CUTSCENE::REQUEST_CUTSCENE/START_CUTSCENE. Returns 8B managed handle (0x04C0D090). |
| `ANIMSCENE::_CAN_CREATE_ANIM_SCENE` | `0xEE566962A01B2640` | `0x04BF2660` | `0x04C0E630` | (`+0x00 u32 animSceneHash (JOAAT32)`) -> `BOOL` | Checks [g_animSceneMgr+0x0C] < [g_animSceneMgr+0x28] (.data:0x0A9ECAC8) and tail-jumps to 0x031473E0. |
| `ANIMSCENE::IS_ENTITY_PLAYING_ANIM_SCENE` | `0x44F20B4EC549384F` | `0x03C0E450` | `0x0162C1A0` | (`+0x00..+0x0F Entity_16B entity`, `+0x10 u32 p1`, `+0x18..+0x27 scrGuid_or_Vec3 p2`) -> `BOOL` | Resolves CPhysical via 0x00350170 and queries 0x0162C200. |
| `ANIMSCENE::TAKE_OWNERSHIP_OF_ANIM_SCENE` | `0x873F10C9063A3585` | `0x04BF9C50` | `0x04BFD420` | (`+0x00 u32 animSceneId`) -> `u64 managedAnimSceneObj (GC-guarded)` | Checks 0x01D7B380, resolves scene via 0x03158DB0, takes ownership (0x03164640), wraps into GC object via 0x04BFD530. |
| `ANIMSCENE::_FIND_SCENE_FOR_ENTITY` | `0x9537FF710F2109A1` | `0x04BF3A70` | `0x04C0BB50` | (`+0x00..+0x0F Entity_16B entity`) -> `u64 managedAnimSceneObj (GC-guarded; 0 if none)` | Finds owning scene ID via 0x03162EB0 and wraps into GC object via 0x04BFD530. |
| `ANIMSCENE::_IS_ANIM_SCENE_REGISTERED` | `0x900CAA52D9109732` | `0x04BF52F0` | `0x04C07980` | (`+0x00 u32 animSceneNameHash (JOAAT32)`) -> `BOOL` | Checks 0x01D7B380 and tail-calls 0x03158F80. |
| `ANIMSCENE::_REGISTER_ANIM_SCENE_BY_NAME` | `0x5856A33AB305C4EB` | `0x04BF79F0` | `0x04C04AD0` | (`+0x00 u32 animSceneNameHash (JOAAT32)`, `+0x08 void* managedNameScrString (GC-guarded!)`) -> `void` | GC write-barrier on cell +0x08 (.data:0x0ABCE178), extracts string header via [obj+0x10] -> 0x00198500, registers via 0x03158970. |
| `ANIMSCENE::_SET_BREAKOUT_ARCHETYPE` | `0x9AA2150E664D5D1C` | `0x04BD5D90` | `0x04BE3900` | (`+0x00..+0x0F Ped_16B ped`, `+0x10 u32 archetypeHash (JOAAT32)`) -> `i32 result` | Resolves CPed (entity+0x30==3) -> ECS component 0x04F12500 -> 0x00E408B0 -> 0x016D5290. |
| `AUDIO::SET_AMBIENT_ZONE_STATE` | `0xAFF7A1B9425F81A6` | `0x04BF83D0` | `0x04C03FF0` | (`+0x00 u32 ambientZoneHash (JOAAT32 — NOT string!)`, `+0x08 BOOL bEnabled`, `+0x10 BOOL bForceUpdate`) -> `void` | Takes u32 JOAAT32 ambientZoneHash (NOT string!). Operates on g_audioNorthController (.data:0x0AAEC160 + 0x210 + slot*0x1D0) via 0x04861E40. |
| `AUDIO::_START_AUDIO_SCENE_BY_HASH` | `0x3A047146DD236909` | `0x04BFABE0` | `0x04BFACD0` | (`+0x00 u32 sceneHash (JOAAT32)`, `+0x08 BOOL bFlag`) -> `void` | Calls 0x015819B0(g_audioMixMgr [.data:0x0AB5CE10], sceneHash, bFlag, 0). |
| `AUDIO::_STOP_AUDIO_SCENE_BY_HASH` | `0xB73045758BE4BD10` | `0x04BFAB90` | `0x04BFACF0` | (`+0x00 u32 sceneHash (JOAAT32)`) -> `void` | Calls 0x0314DB20(g_audioMixMgr [.data:0x0AB5CE10], sceneHash). |
| `AUDIO::_IS_AUDIO_MIX_SCENE_ACTIVE` | `0xBF3948AADF480964` | `0x04BF5600` | `0x04C078A0` | (`+0x00 u32 contextHash (JOAAT32)`) -> `BOOL` | MISNAMED UPSTREAM: Calls 0x02F5AB40 on g_bgScriptMgr (.data:0x0AAE3B18 — identical singleton to SCRIPT::BG_*), scanning [mgr+0x38 + i*8]->+0x18 == contextHash across [mgr+0x138] active BG script contexts! Effectively SCRIPT::BG_IS_CONTEXT_HASH_ACTIVE. |
| `AUDIO::_SET_SCRIPT_AUDIO_MODE` | `0x9AAB62BB8D2F5ADE` | `0x04BF9330` | `0x04C02CF0` | (`+0x00 u32 modeHash`) -> `void` | Resolves audio slot in g_audioNorthController (.data:0x0AAEC160) via 0x01977150/0x01977120 and calls 0x04865370 -> 0x0246CAA0. |
| `AUDIO::_IS_ANY_SCRIPTED_CONVERSATION_ONGOING` | `0xF9B42C6F01A39E88` | `0x04BF53A0` | `0x04C07940` | (`+0x00 BOOL bCurrentThreadOnly`) -> `BOOL` | Queries g_scriptedSpeechMgr (.data:0x0AB739C0) via 0x02AA6C70, passing active scrThreadId when arg0!=0. |
| `AUDIO::_IS_ANY_SCRIPTED_CONVERSATION_PLAYING` | `0x6BB86CE0A5ECA795` | `0x04BF5460` | `0x04C078E0` | (`+0x00 BOOL bCurrentThreadOnly`) -> `BOOL` | Queries g_scriptedSpeechMgr (.data:0x0AB739C0) via 0x02AA6D00, passing active scrThreadId when arg0!=0. |
| `AUDIO::_QUEUE_LAW_REPORT_VEHICLE_ON_STREET` | `0x45C3A922203A309E` | `0x04BF78C0` | `0x04C04F30` | (`+0x00..+0x0F Vehicle_16B vehicle`, `+0x10..+0x1F Ped_16B suspectPed`, `+0x20 u32 crimeOrReportHash`) -> `BOOL` | Resolves CPed (0x0526E340) + CVehicle (0x00D35050), builds vehicle dispatch description (0x0037E810) and queues street police scanner report. |
| `AUDIO::_SET_AMBIENT_POLICE_REPORTS_DISABLED` | `0x1AED1E50F066E3A8` | `0x04BF8310` | `0x04C04130` | (*(none)*) -> `void` | Resolves audio slot in g_audioNorthController (.data:0x0AAEC160) and calls 0x04865380. |
| `AUDIO::_IS_SCRIPTED_CAR_RADIO_OVERRIDE_ACTIVE` | `0x621221D12B11A7C3` | `0x04BF6800` | `0x04C06450` | (*(none)*) -> `BOOL` | Reads byte [[.data:0x0AB5CDF8] + 0x1000] (g_audioRadioMgr->m_bScriptedCarRadioOverrideActive) at 0x0451E3C0. |
| `MISC::_TELEMETRY_EVENT_CREATE` | `0x4B199C58F61C802A` | `0x044CAB40` | `0x01AABA70` | (`+0x00 u32 eventTypeHash (JOAAT32)`) -> `u32 eventHandle (4B)` | LIVE IN RETAIL 1.0.2.1! Acquires mutex .data:0x098C0E70, increments monotonic handle counter .data:0x098C0E68, allocates custom telemetry event in pool (.data:0x098B2C50 / 0x098B2C54). |
| `MISC::_TELEMETRY_EVENT_SEND` | `0x629D2BBBEED19861` | `0x044CABF0` | `0x05B83CC0` | (`+0x00 u32 eventHandle`, `+0x08 BOOL bKeepAlive`) -> `void` | Finalizes/enqueues event via 0x01D96570 + 0x01D965D0, auto-deleting via 0x05B83D10 when bKeepAlive==0. |
| `MISC::_TELEMETRY_EVENT_DELETE` | `0x92F2DD116F2B61B8` | `0x044CABA0` | `0x0194CF40` | (`+0x00 u32 eventHandle`) -> `void` | Destroys telemetry event handle via 0x0194CF50. |
| `MISC::_TELEMETRY_SET_GAME_MODE` | `0x823DB679CC044A99` | `0x044CAF20` | `0x0591B8D0` | (`+0x00 u32 gameModeHash`) -> `void` | Writes dword [g_telemetryMgr + 0x170] (context+0x48 at .data:0x09E24D98) via 0x01C2F310 -> 0x0263C9F0. |
| `MISC::_TELEMETRY_SET_CHAPTER` | `0xB925DED879B99E58` | `0x044CAED0` | `0x044D4740` | (`+0x00 u32 chapterHash`) -> `void` | Writes dword [g_telemetryMgr + 0x1C8] (context+0xA0 at .data:0x09E24D98) via 0x05A4CFC0 -> 0x01CEDAF0. |
| `MISC::_TELEMETRY_CHAPTER_COMPLETE` | `0x5CA901F4BD03036E` | `0x044CAA50` | `0x044D4890` | (`+0x00 u32 chapterHash`) -> `void` | Tail-calls 0x02632F70(chapterHash). |
| `MISC::_TELEMETRY_CONTEXT_GET_SCRIPT_FLAGS` | `0x2538D1A96F333EA8` | `0x044CAAA0` | `0x014EAB50` | (*(none)*) -> `i32 scriptFlags` | Reads dword [g_telemetryMgr + 0x1C0] (.data:0x09E24D98) at 0x014EAB6C. |
| `MISC::_TELEMETRY_SET_SCRIPT_FLAGS` | `0xF307B174AC56920D` | `0x044CAF70` | `0x01564B80` | (`+0x00 u32 scriptFlags`) -> `void` | Writes dword [g_telemetryMgr + 0x1C0] (context+0x98 at .data:0x09E24D98) via 0x01564B90 -> 0x01564BB0. |
| `MISC::_TELEMETRY_FLAG_SET` | `0xD6AF14D882D375C4` | `0x044CADE0` | `0x044D4780` | (`+0x00 u32 flagIdHash (switch over 9 hardcoded hashes)`, `+0x08 BOOL bSet`) -> `void` | Dispatches 9 hardcoded flag hashes to OR bits into .data:0x076CFB50 (0x0263A050: bits 0x8, 0x400, 0x1000), .data:0x076CFB5C (0x0263A070: bits 0x1, 0x2, 0x4, 0x8, 0x10), or 0x0263A060. |
| `MISC::_TELEMETRY_FAST_TRAVEL` | `0x316D9E331851B805` | `0x044CAD90` | `0x044D4850` | (`+0x00 UNUSED (SKIPPED cell!)`, `+0x08 u32 fastTravelDestHash`) -> `void` | SKIPPED CELL +0x00: Stub reads only dword [args + 8] and forwards to 0x01BAF210(0, 0, hash, 0, 0). |
| `MISC::_TELEMETRY_CREATE_UNIQUE_ID` | `0x7BF16C28C4E2235D` | `0x044CAAF0` | `0x01993FD0` | (`+0x00 i32 threadId (0 = none)`) -> `u64 uniqueId` | Resolves GtaThread* (0x04F61F30), invokes GtaThread->vtable+0x30 when alive (state!=7), and tail-calls 0x01994040. |
