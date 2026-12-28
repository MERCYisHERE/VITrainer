# GTA VI Xbox Series `1.0.2.1` — Vehicle Paints (`g_PaintCatalog`), Liveries, License Plates, Wheels/Tyres, Lights/Neon & Window Tints (`VEHICLE::`) Deep Static RE

Direct static reverse-engineering reference verified against `game_scarlett_master.exe` (Xbox Series `1.0.2.1`, PE64 `ImageBase=0x140000000`, `SizeOfImage=0x0B06D000`, `TimeDateStamp=0x6AF783D4`) and [`profiles/natives.1.0.2.1.json`](../../profiles/natives.1.0.2.1.json).

Machine-readable companion catalog: [vehicle-paints-cosmetics-1.0.2.1.json](vehicle-paints-cosmetics-1.0.2.1.json).

---

## Executive Summary

1. **Complete Removal of Classic GTA V Cosmetic Natives (`58` Confirmed Absent):**
   - Exhaustive audit of all **699** `VEHICLE::` natives in `1.0.2.1` proves that GTA V's integer-indexed cosmetic setters/getters (`SET/GET_VEHICLE_COLOURS`, `SET/GET/CLEAR_VEHICLE_CUSTOM_PRIMARY/SECONDARY_COLOUR`, `SET/GET_VEHICLE_EXTRA_COLOURS`, `SET/GET_VEHICLE_MOD_COLOR_1/2`, `SET/GET_VEHICLE_LIVERY`, `GET_VEHICLE_LIVERY_COUNT`, `SET/GET_VEHICLE_WINDOW_TINT`, `SET/GET_VEHICLE_NUMBER_PLATE_TEXT`, `SET/GET_VEHICLE_NUMBER_PLATE_TEXT_INDEX`, `GET_NUMBER_OF_VEHICLE_NUMBER_PLATES`, `SET/GET_VEHICLE_WHEEL_TYPE`, `SET/GET_VEHICLE_NEON_ENABLED`, `SET/GET_VEHICLE_NEON_COLOUR`, `SET/GET_VEHICLE_XENON_LIGHT_COLOR_INDEX`, `SET/GET_VEHICLE_HEADLIGHTS_COLOUR`, `SET/GET_VEHICLE_TYRE_SMOKE_COLOR`, `SET_VEHICLE_MOD`, `TOGGLE_VEHICLE_MOD`, `SET_VEHICLE_EXTRA`, `SET_VEHICLE_ENVEFF_SCALE`) are **absent**.
   - GTA VI `1.0.2.1` replaces them with three data-driven subsystems:
     1. **Offset-Heap Shop/Mod Item & Paint Catalogs** (`g_ItemDatabaseBase` `0x0AB83EC0`, `g_ModItemCatalog` `0x0AB83EB8`, `g_ModKitCatalog` `0x0A922F20`, `g_VehiclePresetCatalog` `0x0A922F18`, `g_PaintCatalog` `0x0A922F70`, plus 5 multi-layer vehicle shader catalogs `0x08FE1148..0x08FE1190`), applied via `VEHICLE::_ADD_MOD_ITEM_TO_VEHICLE` (`0xF8D9720AB9633C40`) and `VEHICLE::_APPLY_VEHICLE_PRESET_BY_HASH` (`0x6641A3E95C5A9BCF`).
     2. **Internal Glyph-Encoded License Plate Pipeline** (`CPlateData` via `CVehicleECS_C16` `0x04EC8C40` -> `0x0037D880`, max **8** chars, font-glyph table at `plateData+0x80`, mirrored to `CVehicleModComponent + 0x508`), with `VEHICLE::_RESET_VEHICLE_NUMBER_PLATE_TEXT` (`0x627BE048D91DF1C7`) and `VEHICLE::GET_VEHICLE_PLATE_TYPE` (`0x326D86CE4371B078`) as the only remaining script plate natives — plus a fully verified C++20 direct-call path (`0x038A34C0` + `0x03D3B2B0`) to write custom 8-character plates live.
     3. **Named Light-Group Bitmask Controller (`CVehicleECS_C1C` `0x04E9DBE0`)** backed by Swiss-table `0x0763B510`/`0x0763B518` and flat reverse array `g_LightGroupHashesByBitIdx` (`0x0763B514` count / `0x0763B528` `u32*`), controlled generically via `VEHICLE::_SET_LIGHTS_STATE` (`0x322DBCF7D628E999`) and `VEHICLE::_GET_LIGHTS_STATE` (`0x67AB7A0838693A63`).

2. **Seven Critical Anomalies, Misnames & Crash Traps (Direct x64 Proof):**
   - **`VEHICLE::GET_VEHICLE_ENVEFF_SCALE` (`0xC69FD0AC27EBDCDC` @ `0x04A86640`) IS ACTUALLY ENGINE RPM:** `0x04AABE50` resolves `CVehicleECS_C12` (`0x050572A0`, Powertrain) and calls `0x0506CCF0` averaging lambda `0x02E237D0` (`float[engine+0x34] * 9.549296f`, i.e., `60 / (2*pi)` rad/s -> RPM) across `C12+0xEC` engine units (stride `0x120` at `C12+0xF0`), returning `-1.0f` on error. It never reads rust/enveff.
   - **`VEHICLE::_SET_VEHICLE_ALL_LIGHTS_ON` (`0x330984446DA4D737` @ `0x04A91C00`) IS HAZARD LIGHTS (NOT ALL LIGHTS):** `0x05BB2A30` calls `0x0006BE10` exclusively on `0xE91D4563` (`.rdata:0x06700B84`) and `0xF9C8D7FC` (`.rdata:0x066CEA30`) — the exact two indicator hashes used by `SET_VEHICLE_INDICATOR_LIGHTS` (`0x04A9D340`).
   - **`VEHICLE::_GET_VEHICLE_WINDOW_TINT` (`0x7B4F18B61EF608EC` @ `0x04A87500`) RETURNS ONLY `1` OR `-1`:** `0x04AAA4C0` tests `GlobalECS_G40` (`CVehicleModComponent`) for mod trait **`0x86`** (`typeHash = 0xF67067EF` via `0x032EA310` -> `0x00758FC0`) and returns `1` if tinted or `-1` if untinted. It does **not** return GTA V's `0..6` tint enum.
   - **`VEHICLE::IS_VEHICLE_WHEEL_DESTROYED` (`0xD1B461FC37233075` @ `0x04A8AB60`) CRASHES IF PASSED AN INTEGER WHEEL INDEX:** Its 2nd argument (`+0x10`) is an **`i32* outReason` pointer** unconditionally written at `0x011CF4B0` (`mov dword ptr [rsi], 0`) and `0x011CF4F8`. Passing `0` dereferences `NULL`. It checks `GlobalECS_G3F` (`+0xF74/+0xF7C`) and `CVehicleECS_C27` (`+0x2C4`), not a wheel index.
   - **`VEHICLE::_SET_TYRE_PRESET` (`0x26C8AB6462ED073B` @ `0x04A91850`) IS HARDCODED TO 3 VEHICLE MODELS:** `0x04A9F860` matches `CVehicleModelInfo+0x60` (MM3-64) against `0x0088A1133A093AAD`, `0xEFB66E4C27A507ED` (`.rdata:0x066CEA10`), and `0xFDA9BEA1D416F987` (`.rdata:0x066CEA20`); it is a no-op for all other models except `presetIdx == -1` (clears `CVehicleECS_C32 + 0x154 = 0`).
   - **`VEHICLE::_SET_VEHICLE_SPECIAL_LIGHTS` (`0x1B9107B9A2DDFF65` @ `0x04A94780`) IS THE EMERGENCY SIREN SWITCH (NOT NEON):** `0x01CD18D0` -> `0x019B8030` -> `0x019B8100` (same core as `_SET_EMERGENCY_VEHICLE_SIREN_STATE`) with `dl=4, r8d=toggle, r9b=1`. The siren state is `r8d`, so `1` for on and `0` for off. `dl=4` is not a siren mode; it looks like who is asking (static: both script natives pass `4`, while 32 of the 38 calls and jumps to `0x019B8030` pass `5`).
   - **`VEHICLE::_GET_PURCHASABLE_PAINT_RGB` (`0xCC9674C536710C5C` @ `0x04A858D0`) TAKES A `modItemHash` (NOT A RAW `paintHash`):** `0x04AADA80` first resolves `arg0` in `g_ModItemCatalog` (`0x0AB83EB8`), extracts trait `0x03` (`0xC679DB7E`), reads its `paintHash`, and only then queries `g_PaintCatalog` (`0x0A922F70`).

---

## 1. Vehicle Cosmetic Architecture (`1.0.2.1`)

```mermaid
flowchart TD
    V["Vehicle (16B scrGuid)<br/>CVehicle* via 0x00D35050"] --> C1E["CVehicleModComponent<br/>CVehicleECS_C1E (0x04E68150)<br/>GlobalECS_G40 (0x04E681D0)"]
    V --> C16["CVehicleECS_C16 (0x04EC8C40)<br/>Dirt (+0xA4), Interior (+0xAC), Mud (+0xBC)<br/>Shader Owner (+0x08)"]
    V --> C1C["CVehicleECS_C1C (0x04E9DBE0)<br/>Lights, Headlights, Indicators, Sirens<br/>State Bits (+0x20), Flags (+0x28)"]
    V --> C32["CVehicleECS_C32 (0x0515D910)<br/>Wheels (+0x94/+0x98), Flags (+0x10)<br/>Tyre Preset (+0x154)"]

    C1E -->|"+0x2E0 fittedModKitHash"| MK["g_ModKitCatalog (0x0A922F20)<br/>Groups -> Slots & CModItemInfo[]"]
    MK -->|"trait 0x03 (0xC679DB7E)<br/>PAINT1/2/3_COLOUR, 0x32A87BF6"| PC["g_PaintCatalog (0x0A922F70)<br/>CPaintEntry (0x98B) -> CPaintMeta+0x14 RGBA"]
    MK -->|"trait 0x86 (0xF67067EF)"| WT["Window Tint Mod Item<br/>_GET_VEHICLE_WINDOW_TINT (1 / -1)"]
    MK -->|"trait 0x49 (0xB967E648)<br/>trait 0x48 (0xEE1C7E33)"| PL["License Plate Mod Items<br/>GET_VEHICLE_PLATE_TYPE (0..3)"]
    MK -->|"Liveries, Wheels, Spoilers,<br/>Neon/Xenon Shop Items"| ADD["VEHICLE::_ADD_MOD_ITEM_TO_VEHICLE<br/>0xF8D9720AB9633C40"]

    C16 -->|"0x0037D880 -> shader+0x148"| PD["CPlateData<br/>+0x80 u8 glyphs[8], +0x88 Font*<br/>SetPlateText 0x038A34C0 -> Apply 0x03D3B2B0"]
    PD -->|"Mirrored 8B ASCII"| C1E
    C1C -->|"0x0006BEE0"| LGT["g_LightGroupTable<br/>Swiss 0x0763B510/18<br/>Flat u32[] 0x0763B514 / 0x0763B528"]
```

---

## 2. Vehicle Paints, Colors & `g_PaintCatalog` (`0x0A922F70`)

### 2.1 Offset-Heap Catalog System & Multi-Layer Shader Catalogs

All item/paint catalogs share the `CItemCatalogIndex` header (`+0x10 u32 capacity`, `+0x14 u32 count`, `+0x18 u32* offsets`, `+0x20 u8 bSorted`, `+0x21 u8 bDirty`) with byte offsets relative to `*(uintptr_t*)(gameBase + 0x0AB83EC0)` (`g_ItemDatabaseBase`).

| Global RVA | Catalog Name | Key / Index | Verified Role & Consumers |
| :--- | :--- | :--- | :--- |
| `0x0AB83EC0` | `g_ItemDatabaseBase` | *(base `uintptr_t`)* | Base pointer added to every non-zero `u32` catalog offset |
| `0x0A922F70` | **`g_PaintCatalog`** | `u32 paintHash` (`+0x20`) | Master paint catalog (type hash `0x1CD5DECE` @ `0x05B76482`, entry size `0x98`, vtable `0x063E25D0`, **23** xrefs). Fallback hash: `0x9872324C` (`joaat32("red")` @ `0x0377A299`) |
| `0x0AB83EB8` | `g_ModItemCatalog` | `u32 modItemHash` (`+0x20`) | All purchasable/installable shop items (paints, liveries, tints, plates, wheels, spoilers) |
| `0x0A922F20` | `g_ModKitCatalog` | `u32 modKitHash` (`+0x20`) | Per-vehicle mod kit groups (`+0x4C/+0x50`) keyed by `CVehicleModComponent + 0x2E0` |
| `0x0A922F18` | `g_VehiclePresetCatalog` | `u32 presetHash` (`+0x20`) | Whole-vehicle cosmetic/mod presets applied by `_APPLY_VEHICLE_PRESET_BY_HASH` (`0x03815BE0`) |
| `0x0A922F48` | `g_ModelSlotCatalog` | `u32 keyHash` (`+0x20`) | Model-level slot items queried by `_GET_VEHICLE_MODEL_SLOT_ITEMS` (`0x04AAAB00`) |
| `0x093F35B8` | `g_ModSlotCatalog` | `u32 slotHash` (`+0x20`) | Slot hash -> occupied-slot bit index `0..0x41F` (`modComp + 0x3D0`) |
| `0x0908F828` | `g_LicensePlateFormatCatalog` | `u32 formatHash` (`+0x20`) | Random plate character-range patterns (max 8 chars, `0x014F3C90`) |
| `0x08FE1148` | `g_VehicleShaderCatalog_Layer2` | `u16 idx` (`shader+0x200`) | Secondary paint / pearlescent shader layer (`0x03776899`) |
| `0x08FE1150` | `g_VehicleShaderCatalog_Layer3` | `u16 idx` (`shader+0x400`) | Clearcoat / finish shader layer (`0x03776935`) |
| `0x08FE1158` | `g_VehicleShaderCatalog_Coat` | `u32 hash` (`+0x20`) | Coat/material definitions resolved during post-load (`0x032E602E`) |
| `0x08FE1180` | `g_VehicleShaderCatalog_Layer4` | `u16 idx` (`shader+0x600`) | Base material shader layer (`0x0377671D`) |
| `0x08FE1190` | `g_VehicleShaderCatalog_Layer5` | `u16 idx` (`shader+0x800`) | Secondary material / weathering layer (`0x0377678D`) |

### 2.2 `CPaintEntry` (`0x98` Bytes) & `CPaintMeta` Memory Layout

Allocated (`0x98` bytes) and inserted into `g_PaintCatalog` at `0x032DABC0` -> constructor `0x01D8E0E0` (base `0x04F153E0`, vtable `0x063E25D0`):

| Struct | Offset | Type | Field | Binary Proof |
| :--- | :--- | :--- | :--- | :--- |
| `CPaintEntry` | `+0x00` | `void*` | `vtable` (`0x063E25D0`, scalar deleting dtor `0x032DAEC0`) | `0x01D8E0F5`, `0x01D8E10A` |
| `CPaintEntry` | `+0x08` | `u16` | `baseIndex` (init `0xFFFF` in `0x04F153ED`) | `0x04F153ED` |
| `CPaintEntry` | `+0x10` | `CPaintMeta*` | Metadata descriptor pointer | `0x01D8E0FC`, `0x04AADD4E`, `0x035E1E56` |
| `CPaintEntry` | `+0x18` | `u32` | `flags` (init `0x100` -> byte **`+0x19 == 1`** = valid entry) | `0x01D8E100`, `0x04AADD48`, `0x0377B96C` |
| `CPaintEntry` | `+0x20` | `u32` | `paintHash` (catalog search key, copied from `meta + 0x08`) | `0x01D8E0E7`, `0x01D8E107`, `0x04AADBFF` |
| `CPaintEntry` | `+0x2C` | `u32` | `cachedRGBA` (packed color, default `0xFF000000`) | `0x0377B897`, `0x0377B973` |
| `CPaintEntry` | `+0x60` | `u64` | Shader parameter 0 | `0x037769DD` -> `0x04E3BA40` |
| `CPaintEntry` | `+0x68` | `u64[]` | Per-layer shader parameter table (`[layer*3 + sub]`) | `0x03776AF0` -> `0x055BDCB0` |
| `CPaintMeta` | `+0x08` | `u32` | `paintHash` | `0x01D8E0E7` |
| `CPaintMeta` | `+0x0C` | `i32` | `staticPaletteIdx` (if `>= 0`, `0x035E1E50` indexes `.rdata:0x064716D8`; if `< 0`, uses `+0x14`) | `0x035E1E5D..0x035E1E72` |
| `CPaintMeta` | `+0x14` | `u32` | **`packedRGBA`**: `R = v & 0xFF`, `G = (v >> 8) & 0xFF`, `B = (v >> 16) & 0xFF` (`0x00019DA0` copies directly) | `0x04AADD5A..0x04AADD86`, `0x035E1919` |

### 2.3 How Paint Shop Items Connect to `g_PaintCatalog` & Paint Slots

Disassembly of `VEHICLE::_GET_PURCHASABLE_PAINT_RGB` (`0x04AADA80`) and the vehicle paint resolver (`0x035E16B0..0x035E1988`) proves the exact two-step chain:

1. A vehicle paint is installed as a **shop mod item** (`CModItemInfo*` in `g_ModItemCatalog` `0x0AB83EB8`) belonging to a paint slot:
   - `0xFDB508CB` = **`PAINT1_COLOUR`** (`0x035E16E2`, `0x01620687`)
   - `0x96853611` = **`PAINT2_COLOUR`** (`0x01620675`)
   - `0x5A3D8325` = **`PAINT3_COLOUR`** (`0x01620680`)
   - `0x32A87BF6` = *(secondary/pearlescent/accent paint slot paired with `PAINT1_COLOUR` at `0x035E17DD`)*
2. Each paint `CModItemInfo` carries **mod component trait `0x03`** (`typeHash = 0xC679DB7E`, filter ctor `0x016207C0`, found via `0x04E682E0`).
3. Inside that trait component (`0x032E9D40` validates `0xC679DB7E`):
   - `0x01620840` reads **`u32 primaryPaintHash`** at `trait + 0x14`.
   - `0x032E9D70` reads **`u32 secondaryPaintHash`** at `trait + 0x18` (used as fallback when `+0x14 == 0`, see `0x04AADB9A` and `0x035E182A`).
4. That `paintHash` is looked up in **`g_PaintCatalog` (`0x0A922F70`)**, yielding `CPaintEntry*` -> `CPaintMeta*` (`+0x10`) -> packed RGBA (`+0x14`).

### 2.4 Cosmetic Mod-Item Trait IDs (`vtable 0x063E2020`)

Scanning all `126` xrefs to the `CModComponentFilter` vtable (`0x063E2020`) reveals the exact trait IDs checked by `CVehicleModComponent + 0x260` (`CBitset`) and `0x04E682E0` (`CModItemInfo` component array at `+0x2C/+0x30` & trait-ID array at `+0x50`):

| Trait ID | Type Hash | Filter Ctor RVA | Cosmetic Role & Binary Proof |
| :---: | :--- | :--- | :--- |
| **`0x03` (`3`)** | `0xC679DB7E` | `0x016207C0` | **Paint Component** (`_GET_PURCHASABLE_PAINT_RGB` `0x04AADB68`, `0x035E1701`) |
| **`0x0A` (`10`)** | `0x3479040D` | `0x05292F10` | **Plate Attachment / Bone Component** (`GET_VEHICLE_PLATE_TYPE` `0x04AAA821`) |
| **`0x48` (`72`)** | `0xEE1C7E33` | `0x05509850` | **Custom License Plate Text Mod Component** (`_RESET_VEHICLE_NUMBER_PLATE_TEXT` `0x03D4590E`) |
| **`0x49` (`73`)** | `0xB967E648` | `0x00CFE9C0` | **License Plate Style Component** (`GET_VEHICLE_PLATE_TYPE` `0x04AAA800`) |
| **`0x86` (`134`)** | `0xF67067EF` | `0x032EA310` | **Window Tint Component** (`_GET_VEHICLE_WINDOW_TINT` `0x04AAA50E`) |

### 2.5 Paint, Mod & Preset Natives ABI (`26` Active)

All `VEHICLE::` stubs acquire `g_VehicleScriptLock` (`0x0AAD44E0`) via `0x00004B40` and release via `0x04D9DAB0`. Every `Vehicle` handle is a **16-byte `scrGuid`** (2 `scrValue` cells).

| Native | Hash | Stub RVA | Impl -> Core RVA | Exact `scrValue*` Arg Layout | Return | Notes |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `_GET_PURCHASABLE_PAINT_RGB` | `0xCC9674C536710C5C` | `0x04A858D0` | `0x04AADA80` | `+0x00 u32 modItemHash`, `+0x08 i32* r`, `+0x10 i32* g`, `+0x18 i32* b` | `BOOL` | Takes **`modItemHash`** (`g_ModItemCatalog`), resolves trait `0x03` -> `g_PaintCatalog` |
| `_ADD_MOD_ITEM_TO_VEHICLE` | `0xF8D9720AB9633C40` | `0x04A7E390` | `0x04ABE000` -> `0x03D1E490` | `+0x00 Vehicle (16B)`, `+0x10 u32 modItemHash`, `+0x18 BOOL p2` (`0`) | `void` | Primary setter for paints, liveries, tints, wheels, plates, spoilers, nitrous |
| `_REMOVE_MOD_ITEM_FROM_VEHICLE` | `0xBAF45734DD937C4E` | `0x04A8CF40` | `0x04AA5360` -> `0x03D1E200` | `+0x00 Vehicle (16B)`, `+0x10 u32 modItemHash` | `void` | Queues removal on `CVehicleModComponent + 0x290` |
| `SET_VEHICLE_MOD_KIT` | `0x3A33F4F946FA55EE` | `0x04A93DF0` | `0x04A9CCF0` | `+0x00 Vehicle (16B)`, `+0x10 i32 kitId` (`>0` sets, `-1` clears, `0` no-op) | `void` | **Not needed before `_ADD_MOD_ITEM_TO_VEHICLE`** |
| `_APPLY_VEHICLE_PRESET_BY_HASH` | `0x6641A3E95C5A9BCF` | `0x04A7E950` | `0x04ABD8E0` -> `0x03815BE0` | `+0x00 Vehicle (16B)`, `+0x10 u32 presetHash` | `void` | Applies full preset from `g_VehiclePresetCatalog` (`0x0A922F18`) |
| `_GET_POSSIBLE_PRESETS_FOR_VEHICLE` | `0xC16C62D9131B10A7` | `0x04A85620` | `0x04AAC8C0` | `+0x00 Vehicle (16B)`, `+0x10 scrArray** outPresets` | `void` | Exact binary alias of `_GET_SHOP_VEHICLE_PRESETS` |
| `_GET_SHOP_VEHICLE_PRESETS` | `0xF8E8A410C61F68B1` | `0x04A85D60` | `0x04AAC8C0` | `+0x00 Vehicle (16B)`, `+0x10 scrArray** outPresets` | `void` | Exact binary alias of `0x04AAC8C0` |
| `_GET_POSSIBLE_PRESETS_FOR_VEHICLE_ITEM` | `0x5E7295BC62A9C0D7` | `0x04A855D0` | `0x04AAE220` | `+0x00 u32 vehItemHash`, `+0x08 scrArray* p1`, `+0x10 scrArray** out` | `void` | Queries `g_ModKitCatalog` (`0x0A922F20`) |
| `_GET_VEHICLE_PRESET_MAKE_ITEM` | `0xB5F440FBEDEBC47E` | `0x04A870F0` | `0x04AAA790` -> `0x03817E20` | `+0x00 u32 presetHash` | `u32` | Resolves make item from `g_VehiclePresetCatalog` |
| `_IS_VEHICLE_PRESET_ITEM_FOR_KEY` | `0x68495DFA15517D68` | `0x04A8A4E0` | `0x04AA7270` | `+0x00 u32 presetHash`, `+0x08 u32 keyHash` | `BOOL` | Checks preset key membership in `0x0A922F18` |
| `_GET_CURRENT_MOD_ITEM_IN_SLOT_ON_VEHICLE` | `0x5F92584040AFFA8B` | `0x04A82780` | `0x04AB35E0` -> `0x01244DC0` | `+0x00 Vehicle (16B)`, `+0x10 u32 slotHash` | `u32` | Pass `PAINT1_COLOUR` / `PAINT2_COLOUR` / `PAINT3_COLOUR` / `0x32A87BF6` |
| `_IS_MOD_INSTALLED_ON_VEHICLE` | `0x2A3EF9B7C56C783A` | `0x04A89070` | `0x04AA8440` -> `0x03817CB0` | `+0x00 Vehicle (16B)`, `+0x10 u32 modItemHash` | `BOOL` | Checks installed mod list |
| `_GET_VEHICLE_MOD_CATEGORY_FROM_ITEM` | `0x40A1B1F0CA052032` | `0x04A86B80` | `0x04AAAE80` | `+0x00 u32 modItemHash` | `u32` | Reads `meta + 0x18` (`-1` invalid) |
| `_GET_VEHICLE_MOD_ITEM_SLOT` | `0xAC7E989CA0303B7A` | `0x04A86C40` | `0x04AAADF0` -> `0x03817BC0` | `+0x00 u32 modItemHash` | `u32` | Reads `meta + 0x0C` (`-1` invalid) |
| `_GET_VEHICLE_MOD_FLAG` | `0x49332DB0E89E355E` | `0x04A86BE0` | `0x04AAAE20` -> `0x03D45710` | `+0x00 Vehicle (16B)`, `+0x10 u32 slotHash` | `BOOL` | Tests occupied-slot bit in `modComp + 0x3D0` |
| `_PRELOAD_MOD_ITEM_ASSET` | `0x813BB26FB97959B2` | `0x04A8C600` | `0x04AA5870` | `+0x00 u32 modItemHash` | `void` | Preloads mod/preset streaming assets |
| `_GET_MOD_SLOTS_FOR_VEHICLE` | `0x2E5604C482904422` | `0x04A845C0` | `0x04AAFF30` -> `0x03816DB0` | `+0x00 Vehicle (16B)`, `+0x10 scrArray** outSlots` | `void` | Script-heap array (`0x00AEB590`); prefer C++ enumerator |
| `_GET_MOD_ITEMS_ON_VEHICLE` | `0xA94B764BC661FD57` | `0x04A844F0` | `0x04AB04A0` | `+0x00 Vehicle (16B)`, `+0x10 scrArray** outItems` | `void` | Script-heap array |
| `_GET_MOD_KIT_ITEMS` | `0x16622DEA083F0D14` | `0x04A84550` | `0x04AB00A0` | `+0x00 Vehicle (16B)`, `+0x10 scrArray** outItems` | `BOOL` | Script-heap array |
| `_GET_MOD_ITEMS_IN_SLOT_ON_VEHICLE` | `0xE51D7285C47A12D1` | `0x04A84490` | `0x04AB0620` | `+0x00 Vehicle (16B)`, `+0x10 u32 slotHash`, `+0x18 scrArray** out` | `void` | Script-heap array |
| `_GET_MOD_ITEMS_FOR_SLOT` | `0x0E0FD900737C79F8` | `0x04A84430` | `0x04AB0790` | `+0x00 Vehicle (16B)`, `+0x10 u32 slotHash`, `+0x18 scrArray* filter`, `+0x20 scrArray** out` | `void` | Script-heap array |
| `_GET_MOD_ITEM_LINKED_ITEMS` | `0x59D18972BBE09530` | `0x04A843D0` | `0x04AB0A20` | `+0x00 u32 modItemHash`, `+0x08 scrArray** out` | `BOOL` | Script-heap array |
| `_GET_VEHICLE_CHILD_MOD_ITEMS` | `0xA10B60B3B7652E54` | `0x04A86220` | `0x04AAC270` | `+0x00 u32 modItemHash`, `+0x08 scrArray** out` | `BOOL` | Script-heap array |
| `_GET_DEPENDENT_PARTS_FOR_VEHICLE_MOD_ITEM` | `0xD41444646B7800A2` | `0x04BF3E50` | `0x04C08A50` | `+0x00 Vehicle (16B)`, `+0x10 u32 modItemHash`, `+0x18 scrArray** o0`, `+0x20 scrArray** o1` | `BOOL` | Script-heap arrays |
| `_GET_SHOP_TYPES_FOR_MOD_ITEM` | `0xEDF4BCCE7422ED10` | `0x04A85CC0` | `0x04AACC20` | `+0x00 u32 modItemHash`, `+0x08 scrArray** out` | `void` | Script-heap array |
| `_GET_VEHICLE_MODEL_SLOT_ITEMS` | `0xC08ADF8833F50C7F` | `0x04A86D50` | `0x04AAAB00` | `+0x00 u32 keyHash`, `+0x08 u32 slotHash`, `+0x10 scrArray** out` | `BOOL` | Queries `g_ModelSlotCatalog` (`0x0A922F48`) |

---

## 3. License Plates (`CPlateData` + `CVehicleModComponent`)

### 3.1 Script Native Status (`2` Live, `5` Classic Removed)

| Native | Hash | Stub RVA | Impl -> Core RVA | Exact `scrValue*` Arg Layout | Return | Status & Exact Behavior |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `VEHICLE::GET_VEHICLE_PLATE_TYPE` | `0x326D86CE4371B078` | `0x04A87090` | `0x04AAA7A0` | `+0x00 Vehicle (16B)` | `i32 (0..3)` | **ACTIVE:** Scans `CVehicleECS_C1E` for trait `0x49` (`0xB967E648`) + sub-trait `0x0A` (`0x3479040D`), checks `[modComp+0x46C/+0x470]` via `0x032EB7C0`; returns `0` (`VPT_FRONT_AND_BACK_PLATES`), `2` (`VPT_BACK_PLATES`), or `3` (`VPT_NONE`). |
| `VEHICLE::_RESET_VEHICLE_NUMBER_PLATE_TEXT` | `0x627BE048D91DF1C7` | `0x04A8D8A0` | `0x04AA4AB0` -> `0x03D45840` | `+0x00 Vehicle (16B)` | `void` | **ACTIVE:** Resolves `CPlateData*` via `CVehicleECS_C16` (`0x04EC8C40`) -> `0x0037D880`, clears override (`0x038A34B0`), generates random plate (`0x014F3860`), uploads shader (`0x03D3B2B0`), mirrors 8B to `modComp+0x508`, removes trait `0x48` (`0xEE1C7E33`) mod item or sets `modComp+0x510 |= 1`. |
| `SET_VEHICLE_NUMBER_PLATE_TEXT` / `GET_*` / `*_INDEX` / `GET_NUMBER_OF_*` | — | — | — | — | — | **REMOVED** from `1.0.2.1` script native table. Plate styles are `trait 0x49` shop items; custom text is writable directly via internal `CPlateData::SetPlateText` (`0x038A34C0`). |

### 3.2 Complete Internal License Plate Pipeline (Direct x64 Proof)

Disassembly of `0x03D45840`, `0x0037D880`, `0x038A34C0`, `0x012941F0`/`0x01294210`, `0x014F3860`/`0x014F3C90`, and `0x03D3B2B0`/`0x035C43B0` gives the exact runtime plate text ABI:

1. **Resolve `CPlateData*` from `CVehicle*`:**
   - `void* c16 = CVehicleECS_C16(*(uint32_t*)(veh + 0x9C))` (`0x04EC8C40`)
   - `void* taggedOwner = *(void**)((uint8_t*)c16 + 0x08)`
   - `void* plateData = GetPlateData(taggedOwner)` (`0x0037D880`, masks `taggedOwner & ~0xF`, returns `shaderInst + 0x148`)
2. **Buffer Size & Glyph Encoding (`maxLen = 8`):**
   - Hard-capped at **8 characters** (`0x014F3DB2: cmp eax, 8`, `0x01294262: cmp r8, 8`).
   - `CPlateData + 0x80` stores **`uint8_t glyphIndices[8]`** (NOT raw ASCII!).
   - `CPlateData + 0x88` holds `CLicensePlateFont* font` (`meta = *(uint8_t**)(font + 0x10)`):
     - `'0'..'9'` -> `(c - '0') + meta[0x54]` (`0x038A356B..0x038A3576`)
     - `'A'..'Z'` / `'a'..'z'` -> `(upper - 'A') + meta[0x55]` (`0x038A3550..0x038A3565`, `0x038A3599..0x038A35A1`)
     - `' '` and centering padding -> `meta[0x56]` (`0x038A35AE..0x038A35B4`, `0x038A35EE`)
     - Other chars -> `(c % meta[0x58]) + meta[0x57]` (`0x038A35BB..0x038A35D5`)
3. **Write Custom Plate Text (`0x038A34C0` + `0x03D3B2B0`):**
   - `int SetPlateText(void* plateData, const char* ascii, int startIdx, int maxLen)` @ **`0x038A34C0`**: centers `ascii` inside `maxLen` (`8`) and encodes into `plateData + 0x80`.
   - `void ApplyPlateShader(void* taggedOwner, void* plateData)` @ **`0x03D3B2B0`** -> `0x035C43B0`: iterates vehicle drawable shaders with flag `0x200` and uploads glyphs via `0x038A7290`.
   - `const char* GetPlateText(void* plateData)` @ **`0x012941F0`** -> `0x01294210`: decodes `plateData + 0x80` back into TLS scratch `[gs:[0x58]->[0] + 0xA2A]` (9 bytes NUL-terminated). Mirror the 8 bytes into `*(uint64_t*)(modComp + 0x508)` and set `modComp[0x510] |= 1` to keep `CVehicleModComponent` in sync.

---

## 4. Window Tint, Dirt, Mud & Interior Dirt Colour (`11` Audited)

| Native | Hash | Stub RVA | Impl -> Core RVA | Exact `scrValue*` Arg Layout | Return | Verified Behavior & Bounds |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `_GET_VEHICLE_WINDOW_TINT` | `0x7B4F18B61EF608EC` | `0x04A87500` | `0x04AAA4C0` -> `0x00758FC0` | `+0x00 Vehicle (16B)` | `i32` | **BREAKING:** Returns **`1`** if `CVehicleModComponent` has trait `0x86` (`0xF67067EF`), else **`-1`**. To change tint, install/remove a trait-`0x86` mod item via `_ADD_MOD_ITEM_TO_VEHICLE` / `_REMOVE_MOD_ITEM_FROM_VEHICLE`. |
| `GET_VEHICLE_DIRT_LEVEL` | `0x08DEC77710F86AAA` | `0x04A863A0` | `0x04AAC0E0` | `+0x00 Vehicle (16B)` | `f32` | Reads `float [CVehicleECS_C16 + 0xA4]` (`[0.0f..1.0f]`). |
| `SET_VEHICLE_DIRT_LEVEL` | `0x116EA2F58A73CB9F` | `0x04A92AA0` | `0x05E8B700` -> `0x00967B90` | `+0x00 Vehicle (16B)`, `+0x10 f32 level [0..1]` | `void` | **BREAKING:** Rejects `< 0.0f` or `> 1.0f` (NOT `0..15`). |
| `_RESET_ALL_VEHICLE_DIRT` | `0x64F3F1110638A77E` | `0x04A8D7A0` | `0x04AA4B50` | `+0x00 Vehicle (16B)` | `void` | Full wash: zeroes exterior dirt, interior dirt, mud, and all localized dirt/decal channels on `CVehicleECS_C16`. |
| `_GET_MUD_LEVEL` | `0x0A701377E82B5CF3` | `0x04A849E0` | `0x04AAEEA0` | `+0x00 Vehicle (16B)` | `f32` | Reads `float [CVehicleECS_C16 + 0xBC]` (`[0.0f..1.0f]`). |
| `_SET_MUD_LEVEL_FOR_VEHICLE` | `0x9B34CD75B2EA1B68` | `0x04A906D0` | `0x04AA1020` -> `0x0506FEA0` | `+0x00 Vehicle (16B)`, `+0x10 f32 mud [0..1]` | `void` | Rejects `< 0.0f` or `> 1.0f`. |
| `_GET_INTERIOR_DIRT_LEVEL` | `0x5F025CB9FDEB6D7D` | `0x04A83710` | `0x04AB1F00` | `+0x00 Vehicle (16B)` | `f32` | Reads `float [CVehicleECS_C16 + 0xAC]` (`[0.0f..1.0f]`). |
| `_SET_INTERIOR_DIRT_LEVEL` | `0x5575CDEB38C8B5A0` | `0x04A90070` | `0x04AA1930` -> `0x00967B90` | `+0x00 Vehicle (16B)`, `+0x10 f32 level [0..1]` | `void` | Rejects `< 0.0f` or `> 1.0f`. |
| `_SET_INTERIOR_DIRT_COLOUR` | `0xF572D40E6E37C972` | `0x04A90010` | `0x04AA19C0` -> `0x050B6BD0` | `+0x00 Vehicle (16B)`, `+0x10 i32 r`, `+0x18 i32 g`, `+0x20 i32 b` | `void` | Rejects any component `> 255` (`cmp ecx, 0xff; ja`). Normalizes `(c+0.5)/255` to `f32[3]` at `shader+0x154..0x15C`. |
| `_TRIGGER_LOCALIZED_DIRT_AT_COORD` | `0xB9B374CC2F030170` | `0x04A96390` | `0x04A99720` -> `0x03D3B440` | `+0x00 Vehicle (16B)`, `+0x10 Vec3 pos`, `+0x20 f32 amount`, `+0x28 BOOL p3` | `void` | Applies localized dirt splash on `CVehicleECS_C16`. |
| `GET_VEHICLE_ENVEFF_SCALE` | `0xC69FD0AC27EBDCDC` | `0x04A86640` | `0x04AABE50` -> `0x0506CCF0` | `+0x00 Vehicle (16B)` | `f32` | **MISNAMED:** Returns average engine RPM (`rad/s * 9.549296f`) from `CVehicleECS_C12`, `-1.0f` on failure! |

---

## 5. Lights, Headlights, Indicators, Hazards & Neon/Underbody Architecture

### 5.1 Complete `CVehicleECS_C1C` Light Native Reference (`26` Active)

| Native | Hash | Stub RVA | Impl -> Core RVA | Exact `scrValue*` Arg Layout | Return | Verified Behavior |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `SET_VEHICLE_LIGHTS` | `0x6AD351829D60F5F1` | `0x04A93C10` | `0x058E01F0` -> `0x058E0240` | `+0x00 Vehicle (16B)`, `+0x10 i32 mode` (**`1`=off, `2`=on**) | `void` | **BREAKING:** Rejects `mode >= 3`, ignores `0`. Acts on `0xC6A2C4F2` & `0x3EDD8F5C`. |
| `SET_VEHICLE_FULLBEAM` | `0x9408EC238C9C66B2` | `0x04A93480` | `0x04A9D610` -> `0x04A9D660` | `+0x00 Vehicle (16B)`, `+0x10 BOOL on` | `void` | Calls `0x0006BE10` on fullbeam group `0xE3A0BAC9`. |
| `SET_VEHICLE_INTERIORLIGHT` | `0x0A0EB658A09199B2` | `0x04A939D0` | `0x04A9D290` -> `0x04A9D2E0` | `+0x00 Vehicle (16B)`, `+0x10 BOOL on` | `void` | Calls `0x0006BE10` on interior group `0xBD3F844B`. |
| `_SHIFT_VEHICLE_INTERIOR_LIGHT_INTENSITY` | `0xAB0EAE71BC5183FC` | `0x04A95500` | `0x04A9AF90` -> `0x01208100` | `+0x00 Vehicle (16B)`, `+0x10 f32 intensity` | `void` | Adjusts cabin light intensity via `0x04F56F90`. |
| `SET_VEHICLE_INDICATOR_LIGHTS` | `0x1561A233A564614A` | `0x04A938A0` | `0x04A9D340` -> `0x0006BE10` | `+0x00 Vehicle (16B)`, `+0x10 i32 turnSignal` (`0`=right, `!=0`=left), `+0x18 BOOL on` | `void` | `turnSignal == 0` -> `0xF9C8D7FC`; `!= 0` -> `0xE91D4563`. |
| `_SET_VEHICLE_ALL_LIGHTS_ON` | `0x330984446DA4D737` | `0x04A91C00` | `0x05BB29F0` -> `0x05BB2A30` | `+0x00 Vehicle (16B)`, `+0x10 BOOL on` | `void` | **HAZARD LIGHTS:** Calls `0x0006BE10` on BOTH `0xE91D4563` & `0xF9C8D7FC`. |
| `SET_VEHICLE_BRAKE_LIGHTS` | `0x50DA6AD7E0691AF6` | `0x04A92030` | `0x05A17BC0` -> `0x05A17C00` | `+0x00 Vehicle (16B)`, `+0x10 BOOL on` | `void` | Overrides (`0x019B8E40`) or clears (`0x0006D920`) brake group `0x6D5BC0DC`. |
| `SET_TAXI_LIGHTS` | `0x79C3A6DD968D5E7B` | `0x04A91550` | `0x04A9FC50` -> `0x0006BE10` | `+0x00 Vehicle (16B)`, `+0x10 BOOL on` | `void` | Calls `0x0006BE10` on taxi group `0x5D24F2B3`. |
| `SET_VEHICLE_SEARCHLIGHT` | `0x656F4E4D7BF52DB0` | `0x04A944E0` | `0x04A9C690` -> `0x043C0670` | `+0x00 Vehicle (16B)`, `+0x10 BOOL on`, `+0x18 BOOL aiUse`, `+0x20 BOOL p3` | `void` | Requires searchlight capability (`0x03D6A8D0`). |
| `IS_VEHICLE_SEARCHLIGHT_ON` | `0x75184D8663916D1F` | `0x04A8A6C0` | `0x04AA6F20` | `+0x00 Vehicle (16B)` | `BOOL` | Queries searchlight component (`0x0518CF10`). |
| `_DOES_VEHICLE_HAVE_A_SEARCHLIGHT` | `0xE92BFD6718D9FDC2` | `0x04A80D50` | `0x04AB68C0` | `+0x00 Vehicle (16B)` | `BOOL` | Calls `0x0518CF10` -> `0x03D6A8D0`. |
| `SET_VEHICLE_HEADLIGHT_SHADOWS` | `0x88638E3B8C6873BA` | `0x04A93780` | `0x0591B980` -> `0x0591B9D0` | `+0x00 Vehicle (16B)`, `+0x10 BOOL enable` | `void` | Toggles headlight shadow casting. |
| `SET_VEHICLE_HAS_UNBREAKABLE_LIGHTS` | `0xFD75FA0D36FC7AA1` | `0x04A93720` | `0x04A9D490` -> `0x01B2C4A0` | `+0x00 Vehicle (16B)`, `+0x10 BOOL unbreakable` | `void` | Sets bit `21` (`0x15`) of `GlobalECS_G15 + 0x10`. |
| `_GET_HEADLIGHT_STATE` | `0x869C1F4818C690F1` | `0x04A83380` | `0x04AB2360` -> `0x04EC3E20` | `+0x00 Vehicle (16B)` | `i32 (0..7)` | Reads 3-bit headlight state (`and al, 7`). |
| `_SET_HEADLIGHT_STATE_OF_VEHICLE` | `0x4F5D183C846CFE99` | `0x04A8FB40` | `0x05E8B870` -> `0x04EC4230` | `+0x00 Vehicle (16B)`, `+0x10 i32 state`, `+0x18 i32 subMode`, `+0x20 i32 flags` | `void` | Direct headlight state controller (`0xC6A2C4F2`, `0xE3A0BAC9`, `0x3EDD8F5C`, `0x82C20DEF`, `0x964DEABD`). |
| `_GET_LIGHTS_FLAG` | `0x4D649D5A69C1BD17` | `0x04A83F10` | `0x04AB1520` -> `0x010DBDA0` | `+0x00 Vehicle (16B)`, `+0x10 u32 lightGroupHash` | `BOOL` | Maps hash via `0x0006BEE0` -> tests bit in `C1C + 0x28`. |
| `_GET_LIGHTS_STATE` | `0x67AB7A0838693A63` | `0x04A83F70` | `0x04AB14C0` -> `0x0006BD00` | `+0x00 Vehicle (16B)`, `+0x10 u32 lightGroupHash` | `BOOL` | Maps hash via `0x0006BEE0` -> tests bit in `C1C + 0x20`. |
| `_SET_LIGHTS_STATE` | `0x322DBCF7D628E999` | `0x04A90310` | `0x04AA1640` -> `0x04AA1570` | `+0x00 Vehicle (16B)`, `+0x10 u32 lightGroupHash`, `+0x18 BOOL on`, `+0x20 i32 mode (0..2)`, `+0x28 i32 p4` | `void` | **Generic Light-Group Override:** Calls `0x019B8E40` on any registered `lightGroupHash`! Pass `(veh, hash, on, 0, 0)`. |
| `_SET_LIGHTS_TO_CONTROL_INPUT_STATE` | `0xE4DD7ADCA161102B` | `0x04A90380` | `0x04AA1500` -> `0x04AA1570` | `+0x00 Vehicle (16B)`, `+0x10 u32 lightGroupHash`, `+0x18 BOOL on`, `+0x20 i32 mode (0..2)`, `+0x28 i32 p4` | `void` | Releases override (`0x0006D920`) back to natural control input. |
| `_SET_VEHICLE_CAN_OPERATE_LIGHTS` | `0x1AE2DB228675D0A9` | `0x04A924B0` | `0x04A9E8A0` | `+0x00 Vehicle (16B)`, `+0x10 BOOL canOperate` | `void` | Writes bit `6` (`0x40`) of `CVehicleECS_C1C + 0x63`. |
| `_SET_VEHICLE_HAS_OVERRIDDEN_LIGHTS` | `0xF407B85AD006F6F0` | `0x04A93660` | `0x04A9D4E0` | `+0x00 Vehicle (16B)` | `void` | Sets `byte [CVehicleECS_C1C + 0x61] |= 2`. |
| `_SET_VEHICLE_HEADLIGHTS_DISABLED` | `0x815106AA134B48C1` | `0x04A937E0` | `0x04A9D440` | `+0x00 Vehicle (16B)`, `+0x10 BOOL disabled` | `void` | Writes bit `3` (`0x08`) of `CVehicleECS_C1C + 0x61`. |
| `_SET_VEHICLE_LIGHTS_FORCED_OFF` | `0xD5CB7CBD91099B78` | `0x04A93BB0` | `0x04A9CEF0` -> `0x04EC4230` | `+0x00 Vehicle (16B)`, `+0x10 BOOL forcedOff` | `void` | Forces lights off via `0x04EC4230`. |
| `_SET_VEHICLE_SPECIAL_LIGHTS` | `0x1B9107B9A2DDFF65` | `0x04A94780` | `0x05A26520` -> `0x019B8030` | `+0x00 Vehicle (16B)`, `+0x10 BOOL on` | `void` | Emergency siren on/off: calls siren controller `0x019B8100` with state `r8d = on` (`dl=4` is not the state). **NOT neon.** |
| `GET_IS_LEFT_VEHICLE_HEADLIGHT_DAMAGED` | `0x91C3DD274DB23C2B` | `0x04A838A0` | `0x04AB1AE0` | `+0x00 Vehicle (16B)` | `BOOL` | Queries headlight damage part `0x6897F5C3` (left). |
| `GET_IS_RIGHT_VEHICLE_HEADLIGHT_DAMAGED` | `0xBC956B2BF73179A5` | `0x04A83900` | `0x04AB1950` | `+0x00 Vehicle (16B)` | `BOOL` | Queries headlight damage part `0x6897F5C3` (right). |

### 5.2 All `21` Binary-Extracted Light-Group Hashes (`.rdata`) & Runtime Enumeration

All light-group hashes registered at boot via `0x024E8480` are stored in both a Swiss-table (`0x0763B510` cap / `0x0763B518` buckets, read by `0x0006BEE0`) AND a flat reverse array at **`0x0763B514`** (`u32 count`) / **`0x0763B528`** (`u32* hashes[0..count-1]`).

| Light-Group Hash | `.rdata` RVA | Role (Direct Disassembly Proof) |
| :--- | :--- | :--- |
| **`0xC6A2C4F2`** | `0x06700B88` | **Headlights / Low Beams** (`SET_VEHICLE_LIGHTS` `0x058E0240`, `0x04EC4230`, `0x04C86100`, `0x04EC17D0`) |
| **`0xE3A0BAC9`** | `0x06700B8C` | **Fullbeam / High Beams** (`SET_VEHICLE_FULLBEAM` `0x04A9D660`, `0x04EC4230`, `0x04C86100`, `0x04EC17D0`) |
| **`0x3EDD8F5C`** | `0x066CEA34` | **Headlight Aux / DRL / Parking** (`SET_VEHICLE_LIGHTS` `0x058E0240`, `0x04EC4230`, `0x04EC17D0`) |
| **`0xBD3F844B`** | `0x06700B78` | **Interior Cabin Light** (`SET_VEHICLE_INTERIORLIGHT` `0x04A9D2E0`, `0x04C86100`) |
| **`0x6D5BC0DC`** | `0x06700B7C` | **Brake Lights** (`SET_VEHICLE_BRAKE_LIGHTS` `0x05A17C00`, `0x04C86100`, `0x04EC17D0`) |
| **`0xE91D4563`** | `0x06700B84` | **Left Indicator** (`SET_VEHICLE_INDICATOR_LIGHTS[!=0]` `0x04A9D340`, `_SET_VEHICLE_ALL_LIGHTS_ON` `0x05BB2A30`) |
| **`0xF9C8D7FC`** | `0x066CEA30` | **Right Indicator** (`SET_VEHICLE_INDICATOR_LIGHTS[0]` `0x04A9D340`, `_SET_VEHICLE_ALL_LIGHTS_ON` `0x05BB2A30`) |
| **`0x5D24F2B3`** | `0x066CEA00` | **Taxi Roof Light** (`SET_TAXI_LIGHTS` `0x04A9FC50`, `0x04EC17D0`) |
| `0x45497C0D` | `0x06700B80` | Additional light group (`0x04C86100`) |
| `0x82C20DEF`, `0x964DEABD` | `0x06544B94`, `0x06544BA0` | Additional headlight state groups (`0x04EC4230`) |
| `0x557DF5F6`, `0x6AD8E078`, `0xC933E605`, `0x9A7EC23C`, `0x7D431096`, `0x46772250`, `0x2A4E5201`, `0xA9C5BA9E`, `0xE8752627`, `0x3C4FC2DA` | `0x06544B88..0x065462A4` | Additional vehicle light groups (`0x04EC17D0` master light controller — includes reverse/fog/aux/underbody groups registered in RPF metadata) |

> **Neon & Xenon Headlight Colors in `1.0.2.1`:** There are **zero** dedicated `SET_VEHICLE_NEON_*` or `SET_VEHICLE_XENON_LIGHT_COLOR_INDEX` natives in `game_scarlett_master.exe`. Both xenon headlight kits (`VMT_XENON_LIGHTS = 28` in `eVehicleModType`) and any vehicle underbody/neon light kits are equipped as **mod items** from the vehicle's `g_ModKitCatalog` via `VEHICLE::_ADD_MOD_ITEM_TO_VEHICLE` and toggled through `VEHICLE::_SET_LIGHTS_STATE` using the vehicle's registered light-group hashes from `0x0763B528`!

---

## 6. Wheels, Tyres, Convertible Roofs & Binary `parEnumData` Tables

### 6.1 Wheel, Tyre & Convertible Roof Natives (`21` Audited)

| Native | Hash | Stub RVA | Impl -> Core RVA | Exact `scrValue*` Arg Layout | Return | Status & Notes |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `_SET_TYRE_PRESET` | `0x26C8AB6462ED073B` | `0x04A91850` | `0x04A9F860` -> `0x03D6D9B0` | `+0x00 Vehicle (16B)`, `+0x10 i32 presetIdx` | `void` | **MODEL-RESTRICTED:** `-1` clears `C32+0x154 = 0`. Only models `0x0088A1133A093AAD` / `0xEFB66E4C27A507ED` (`.rdata:0x066CEA10`: `0xBF1B9506`, `0x3576EA88`, `0x926A3969`) and `0xFDA9BEA1D416F987` (`.rdata:0x066CEA20`: `0x80619C76`, `0x4617DF09`, `0`, `0x7499C93F`) apply non-zero presets. |
| `_GET_VEHICLE_WHEEL_COUNT` | `0x3FFEBA819F9FD60A` | `0x04A87440` | `0x04AAA590` | `+0x00 Vehicle (16B)` | `i32` | Reads `dword [CVehicleECS_C32 + 0x94]`. |
| `RESET_VEHICLE_WHEELS` | `0x2D591A002FDD2F1D` | `0x04A8D960` | `0x04AA4A00` -> `0x001A7390` | `+0x00 Vehicle (16B)`, `+0x10 BOOL p1` | `void` | Resets wheel physics/state on `CVehicleECS_C32`. |
| `SET_VEHICLE_CAN_DEFORM_WHEELS` | `0x62DC67671EB57C32` | `0x04A92330` | `0x04A9EA90` -> `0x01B2C4A0` | `+0x00 Vehicle (16B)`, `+0x10 BOOL canDeform` | `void` | Sets bit `3` of `G15 + 0x10` (requires `(veh+0xE8 & 0x380000) == 0x180000`). |
| `SET_VEHICLE_WHEELS_CAN_BREAK` | `0xFD8A04887C6EC83B` | `0x04A94F50` | `0x04A9B680` | `+0x00 Vehicle (16B)`, `+0x10 BOOL canBreak` | `void` | Writes inverted bit `10` (`0x400`) of `CVehicleECS_C32 + 0x10`. |
| `_GET_VEHICLE_WHEELS_CAN_BREAK` | `0xB2A7B40FB307E3DD` | `0x04A874A0` | `0x04AAA540` | `+0x00 Vehicle (16B)` | `BOOL` | Returns `(byte [C32 + 0x11] & 4) == 0`. |
| `SET_VEHICLE_WHEELS_CAN_BREAK_OFF_WHEN_BLOW_UP` | `0x8654434E3B9D386C` | `0x04A94EF0` | `0x04A9B710` -> `0x01B2C4A0` | `+0x00 Vehicle (16B)`, `+0x10 BOOL canBreakOff` | `void` | Sets bit `2` of `GlobalECS_G15 + 0x10`. |
| `_GET_WHEELS_SHIELDED` | `0x5B532239C068DB3A` | `0x04A87D20` | `0x04AA98E0` | `+0x00 Vehicle (16B)` | `BOOL` | Queries `CVehicleECS_C01`. |
| `GET_VEHICLE_TYRES_CAN_BURST` | `0x04A118052839F2CC` | `0x04A872B0` | `0x04AAA6F0` | `+0x00 Vehicle (16B)` | `BOOL` | Returns `(byte [C32 + 0x10] & 0x20) == 0`. |
| `SET_VEHICLE_TYRES_CAN_BURST` | `0xCAEF901A142F5B16` | `0x04A94D40` | `0x04A9BB90` | `+0x00 Vehicle (16B)`, `+0x10 BOOL canBurst` | `void` | Pass `false` for bulletproof tyres (`C32 + 0x10` bit `5`). |
| `SET_VEHICLE_TYRE_BURST` | `0x7EBEF0D1E7E88C8D` | `0x04A94C70` | `0x04A9BDF0` | `+0x00 Vehicle (16B)`, `+0x10 i32 tyreIdx (0..7)`, `+0x18 BOOL onRim`, `+0x20 f32 dmg` | `void` | Maps `0..7` via `.rdata:0x066CEA50` -> `0x0552ACC0`. |
| `SET_VEHICLE_TYRE_FIXED` | `0xE96DF8FD94B93678` | `0x04A94CE0` | `0x04A9BD80` | `+0x00 Vehicle (16B)`, `+0x10 i32 tyreIdx (0..7)` | `void` | Repairs tyre `0..7`. |
| `_SET_VEHICLE_TYRE_BULLETPROOF` | `0x066BB7701A1F08A3` | `0x04A94C10` | `0x04A9BEF0` | `+0x00 Vehicle (16B)`, `+0x10 i32 tyreIdx (0..7)`, `+0x18 BOOL bulletproof` | `void` | Writes `byte [CWheel + 0xBDC]`. |
| `IS_VEHICLE_TYRE_BURST` | `0x0522993D57192214` | `0x04A8AAF0` | `0x04AA6B90` | `+0x00 Vehicle (16B)`, `+0x10 i32 tyreIdx (0..7)`, `+0x18 BOOL completely` | `BOOL` | Queries tyre burst state on `CVehicleECS_C32`. |
| `_IS_VEHICLE_ANY_TYRE_BURST` | `0xF6EEA69D3C3FC26A` | `0x04A89CD0` | `0x04AA7BB0` | `+0x00 Vehicle (16B)` | `BOOL` | Iterates all wheels on `CVehicleECS_C32`. |
| `IS_VEHICLE_WHEEL_DESTROYED` | `0xD1B461FC37233075` | `0x04A8AB60` | `0x011CF470` -> `0x011CF4C0` | `+0x00 Vehicle (16B)`, **`+0x10 i32* outReason`** | `BOOL` | **CRASH TRAP:** `+0x10` is a **non-null out-pointer**, NOT a wheel index! |
| `DOES_VEHICLE_HAVE_ROOF` | `0x1D786AA96BCE2FAF` | `0x04A80F50` | `0x0213D490` -> `0x04E68080` | `+0x00 Vehicle (16B)` | `BOOL` | Checks `ROOF` (`0xBC96A7E5`) / `CONVERTIBLE_ROOF` (`0xA67FA144`) in `CVehicleModComponent + 0x324/+0x328`. |
| `IS_VEHICLE_A_CONVERTIBLE` | `0x4393C2F18484220C` | `0x04A89C00` | `0x0213BB30` -> `0x04E68080` | `+0x00 Vehicle (16B)`, `+0x10 BOOL p1` | `BOOL` | Checks convertible roof slots & `C1E + 0x4E9`. |
| `GET_CONVERTIBLE_ROOF_STATE` | `0xB0FD0B996326BA85` | `0x04A82590` | `0x04AB3730` -> `0x04EBF770` | `+0x00 Vehicle (16B)` | `i32` | `0`=raised, `1`=lowering, `2`=lowered, `3`=raising. |
| `LOWER_CONVERTIBLE_ROOF` | `0x2B04D92D74EB602D` | `0x04A8BAF0` | `0x05AD67A0` -> `0x05AD67F0` | `+0x00 Vehicle (16B)`, `+0x10 BOOL instantly` | `void` | Lowers convertible roof. |
| `RAISE_CONVERTIBLE_ROOF` | `0x7B979FB614C5499E` | `0x04A8C8C0` | `0x04AA5680` -> `0x04AA56D0` | `+0x00 Vehicle (16B)`, `+0x10 BOOL instantly` | `void` | Raises convertible roof. |

### 6.2 Binary-Extracted Cosmetic `parEnumData` Tables (`.data` / `.rdata`)

All 6 tables verified directly from `game_scarlett_master.exe` (member hashes use case-sensitive `atLiteralStringHash`):

- **`eModKitType`** (`0xE665CA48` @ `.data:0x06BB6E68` -> `.rdata:0x065030A0`, 100% verified): `0`=`MKT_STANDARD` (`0x12D1B7A3`), `1`=`MKT_SPORT` (`0xD716A57D`), `2`=`MKT_SUV` (`0x8E336D48`), `3`=`MKT_SPECIAL` (`0x8A14EE21`).
- **`eVehicleColorType`** (`0x92DA87D7` @ `.data:0x06BB7A40` -> `.rdata:0x06503A50`, 100% verified): `0`=`VCT_METALLIC`, `1`=`VCT_CLASSIC`, `2`=`VCT_PEARLESCENT`, `3`=`VCT_MATTE`, `4`=`VCT_METALS`, `5`=`VCT_CHROME`, `6`=`VCT_NONE`, `7`=`VCT_MAX`.
- **`eVehiclePlateType`** (`0xACAF8D56` @ `.data:0x06BB79E0` -> `.rdata:0x06503590`, 100% verified): `0`=`VPT_FRONT_AND_BACK_PLATES`, `1`=`VPT_FRONT_PLATES`, `2`=`VPT_BACK_PLATES`, `3`=`VPT_NONE`.
- **`eVehicleWheelType`** (`0x6ABCD159` @ `.data:0x06BB79C0` -> `.rdata:0x06503510`, 9 entries): `0`=`VWT_SPORT`, `1`=`VWT_MUSCLE`, `2`=`VWT_LOWRIDER`, `3`=`VWT_SUV`, `4`=`VWT_OFFROAD`, `5`=`VWT_TUNER`, `6`=`VWT_BIKE`, `7`=`VWT_HIEND`, `8`=`0x2BAAB8C2`.
- **`eVehicleModCameraPos`** (`0xCB7CEFF9` @ `.data:0x06BB7A00` -> `.rdata:0x06503830`, 100% verified): `0`=`VMCP_DEFAULT`, `1`=`VMCP_FRONT`, `2`=`VMCP_FRONT_LEFT`, `3`=`VMCP_FRONT_RIGHT`, `4`=`VMCP_REAR`, `5`=`VMCP_REAR_LEFT`, `6`=`VMCP_REAR_RIGHT`, `7`=`VMCP_LEFT`, `8`=`VMCP_RIGHT`, `9`=`VMCP_TOP`, `10`=`VMCP_BOTTOM`.
- **`eVehicleModType`** (`0x8CE79DF3` @ `.data:0x06BB7A20` -> `.rdata:0x065038C0`, 32 entries): `0..16`=`VMT_SPOILER..VMT_ARMOUR`, `17..22` uncracked, `23..28`=`VMT_NITROUS..VMT_XENON_LIGHTS`, `29`=`0x5B639A2C`, `30`=`VMT_WHEELS`, `31`=`VMT_WHEELS_REAR_OR_HYDRAULICS`.

---

## 7. Production-Ready C++20 Runtime Enumerators & Customizers (`vise-menu` / `vise_game.hpp`)

All offsets and function RVAs below are directly verified against `game_scarlett_master.exe` (`1.0.2.1`). Call script natives from a live script-thread hook; direct catalog reads are read-only and safe with SEH guards.

```cpp
// Verified GTA VI 1.0.2.1 Vehicle Cosmetics Toolkit (Paints, Liveries/Tints/Wheels, Plates & Lights)
#include <cstdint>
#include <cstring>
#include <string>
#include <vector>

namespace gta6_cosmetics {
    // Verified RVAs (game_scarlett_master.exe 1.0.2.1)
    constexpr uintptr_t kItemDatabaseBase         = 0x0AB83EC0;
    constexpr uintptr_t kPaintCatalog             = 0x0A922F70;
    constexpr uintptr_t kModItemCatalog           = 0x0AB83EB8;
    constexpr uintptr_t kModKitCatalog            = 0x0A922F20;
    constexpr uintptr_t kVehiclePresetCatalog     = 0x0A922F18;
    constexpr uintptr_t kLightGroupCount          = 0x0763B514;
    constexpr uintptr_t kLightGroupHashes         = 0x0763B528;

    // Verified internal functions
    constexpr uintptr_t kFnGetModCompC1E          = 0x04E68150; // CVehicleModComponent*(u32 ecsHandle)
    constexpr uintptr_t kFnGetVisualCompC16       = 0x04EC8C40; // CVehicleECS_C16*(u32 ecsHandle)
    constexpr uintptr_t kFnGetPlateData           = 0x0037D880; // CPlateData*(void* taggedShaderOwner)
    constexpr uintptr_t kFnSetPlateText           = 0x038A34C0; // int(CPlateData*, const char*, int start, int maxLen)
    constexpr uintptr_t kFnGetPlateText           = 0x012941F0; // const char*(CPlateData*) -> TLS 8-char ASCII
    constexpr uintptr_t kFnApplyPlateShader       = 0x03D3B2B0; // void(void* taggedShaderOwner, CPlateData*)

    // Verified native hashes
    constexpr uint64_t kAddModItemToVehicle       = 0xF8D9720AB9633C40ULL;
    constexpr uint64_t kRemoveModItemFromVehicle  = 0xBAF45734DD937C4EULL;
    constexpr uint64_t kApplyVehiclePresetByHash  = 0x6641A3E95C5A9BCFULL;
    constexpr uint64_t kGetPurchasablePaintRgb    = 0xCC9674C536710C5CULL;
    constexpr uint64_t kResetNumberPlateText      = 0x627BE048D91DF1C7ULL;
    constexpr uint64_t kSetLightsState            = 0x322DBCF7D628E999ULL;
    constexpr uint64_t kResetAllVehicleDirt       = 0x64F3F1110638A77EULL;

    // Verified paint slot hashes & mod trait IDs
    constexpr uint32_t kSlotPaint1                = 0xFDB508CBu; // PAINT1_COLOUR
    constexpr uint32_t kSlotPaint2                = 0x96853611u; // PAINT2_COLOUR
    constexpr uint32_t kSlotPaint3                = 0x5A3D8325u; // PAINT3_COLOUR
    constexpr uint32_t kSlotPaintSecondary        = 0x32A87BF6u; // paired secondary/accent paint slot
    constexpr uint32_t kTraitPaint                = 0x03u;       // 0xC679DB7E
    constexpr uint32_t kTraitPlateText            = 0x48u;       // 0xEE1C7E33
    constexpr uint32_t kTraitPlateStyle           = 0x49u;       // 0xB967E648
    constexpr uint32_t kTraitWindowTint           = 0x86u;       // 0xF67067EF

    // Verified light-group hashes for VEHICLE::_SET_LIGHTS_STATE(veh, hash, on, 0, 0)
    constexpr uint32_t kLightHeadlights           = 0xC6A2C4F2u;
    constexpr uint32_t kLightFullbeam             = 0xE3A0BAC9u;
    constexpr uint32_t kLightInterior             = 0xBD3F844Bu;
    constexpr uint32_t kLightBrake                = 0x6D5BC0DCu;
    constexpr uint32_t kLightIndicatorLeft        = 0xE91D4563u;
    constexpr uint32_t kLightIndicatorRight       = 0xF9C8D7FCu;
    constexpr uint32_t kLightTaxi                 = 0x5D24F2B3u;

    struct PaintDef {
        uint32_t paintHash;
        uint8_t  r, g, b;
    };

    // 1) Enumerate ALL loaded paints directly from g_PaintCatalog (0x0A922F70)
    inline std::vector<PaintDef> EnumeratePaintCatalog(uintptr_t gameBase) {
        std::vector<PaintDef> out;
        const auto* cat = *reinterpret_cast<const uint8_t* const*>(gameBase + kPaintCatalog);
        const uintptr_t dbBase = *reinterpret_cast<const uintptr_t*>(gameBase + kItemDatabaseBase);
        if (!cat || !dbBase) return out;

        const uint32_t count = *reinterpret_cast<const uint32_t*>(cat + 0x14);
        const auto* offsets  = *reinterpret_cast<const uint32_t* const*>(cat + 0x18);
        if (!offsets || count == 0 || count > 8192) return out;

        out.reserve(count);
        for (uint32_t i = 0; i < count; ++i) {
            if (!offsets[i]) continue;
            const auto* entry = reinterpret_cast<const uint8_t*>(dbBase + offsets[i]);
            if (entry[0x19] != 1) continue;
            const auto* meta = *reinterpret_cast<const uint8_t* const*>(entry + 0x10);
            if (!meta) continue;
            const uint32_t rgba = *reinterpret_cast<const uint32_t*>(meta + 0x14);
            out.push_back({
                *reinterpret_cast<const uint32_t*>(entry + 0x20),
                static_cast<uint8_t>(rgba & 0xFFu),
                static_cast<uint8_t>((rgba >> 8) & 0xFFu),
                static_cast<uint8_t>((rgba >> 16) & 0xFFu),
            });
        }
        return out;
    }

    // 2) Check whether a CModItemInfo* contains a specific trait ID (0x03 paint, 0x86 tint, 0x49 plate)
    inline bool ModItemHasTrait(const uint8_t* modItem, uint32_t traitId) {
        if (!modItem || modItem[0x19] != 1) return false;
        const uint32_t total  = *reinterpret_cast<const uint32_t*>(modItem + 0x2C);
        const uint32_t start  = modItem[0x70];
        if (total <= start || total - start > 64) return false;
        const uint32_t n      = total - start;
        const uint32_t idOff  = static_cast<uint32_t>(modItem[0x71]) * 4u;
        const auto* traitIds  = reinterpret_cast<const uint32_t*>(
            *reinterpret_cast<const uint8_t* const*>(modItem + 0x50) + idOff);
        if (!traitIds) return false;
        for (uint32_t i = 0; i < n; ++i) {
            if (traitIds[i] == traitId) return true;
        }
        return false;
    }

    // 3) Set a custom 1..8 character license plate directly on a live CVehicle*
    //    (Replaces removed SET_VEHICLE_NUMBER_PLATE_TEXT; call on game/script thread!)
    inline bool SetCustomPlateTextDirect(uintptr_t gameBase, uintptr_t vehPtr, const char* text) {
        if (!vehPtr || !text) return false;
        const uint32_t ecsHandle = *reinterpret_cast<const uint32_t*>(vehPtr + 0x9C);

        using GetCompFn   = uint8_t*(*)(uint32_t);
        using GetPlateFn  = uint8_t*(*)(void*);
        using SetTextFn   = int(*)(uint8_t*, const char*, int, int);
        using GetTextFn   = const char*(*)(uint8_t*);
        using ApplyFn     = void(*)(void*, uint8_t*);

        auto* c16 = reinterpret_cast<GetCompFn>(gameBase + kFnGetVisualCompC16)(ecsHandle);
        if (!c16) return false;
        void* owner = *reinterpret_cast<void**>(c16 + 0x08);
        if (!owner) return false;

        uint8_t* plateData = reinterpret_cast<GetPlateFn>(gameBase + kFnGetPlateData)(owner);
        if (!plateData) return false;

        // Encode ASCII -> font glyphs (centered in 8 chars) and upload to vehicle plate shaders
        reinterpret_cast<SetTextFn>(gameBase + kFnSetPlateText)(plateData, text, 0, 8);
        reinterpret_cast<ApplyFn>(gameBase + kFnApplyPlateShader)(owner, plateData);

        // Mirror decoded 8-char ASCII into CVehicleModComponent + 0x508
        if (auto* modComp = reinterpret_cast<GetCompFn>(gameBase + kFnGetModCompC1E)(ecsHandle)) {
            if (const char* decoded = reinterpret_cast<GetTextFn>(gameBase + kFnGetPlateText)(plateData)) {
                std::memcpy(modComp + 0x508, decoded, 8);
                modComp[0x510] |= 1;
            }
        }
        return true;
    }

    // 4) Enumerate ALL registered vehicle light-group hashes (0..63) for _SET_LIGHTS_STATE
    inline std::vector<uint32_t> EnumerateAllLightGroups(uintptr_t gameBase) {
        std::vector<uint32_t> out;
        const uint32_t count = *reinterpret_cast<const uint32_t*>(gameBase + kLightGroupCount);
        const auto* hashes   = *reinterpret_cast<const uint32_t* const*>(gameBase + kLightGroupHashes);
        if (!hashes || count == 0 || count > 64) return out;
        out.assign(hashes, hashes + count);
        return out;
    }
}
```
