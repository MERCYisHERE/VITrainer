# GTA VI Xbox Series 1.0.2.1 — Binary-Verified Explosions, Radio & Weapons/Ammo RE Catalog

MIT-licensed deep static reverse-engineering catalog verified directly against `game_scarlett_master.exe` (Xbox Series `1.0.2.1`, PE64 `ImageBase=0x140000000`, `SizeOfImage=0x0B06D000`, `TimeDateStamp=0x6AF783D4`) and `profiles/natives.1.0.2.1.json`.

> **Zero-Hallucination Standard:** Every enum value, hash, RVA, singleton address, and native ABI below is proven directly from `game_scarlett_master.exe` (`.pdata` function boundaries, Capstone x64 disassembly, `.data` `parEnumData` descriptors, and dual-hash 64-bit `joaat32_cs` + `joaat32_lower` verification). Uncracked hashes in stripped tables are explicitly labeled `BINARY_HASH_ONLY` with their exact RVAs and raw binary hashes—never guessed.

Machine-readable companion file: [explosions-radio-weapons-1.0.2.1.json](explosions-radio-weapons-1.0.2.1.json).

## Executive Summary

- **`eExplosionTag` Complete Table (`parEnumData` @ `.data:0x06DED4F0`):**
  - Exact valid range proven by `lea eax, [rcx + 1]; cmp eax, 0x44; ja` at `0x01B3D750`, `0x03C2BCB4`, `0x03C2BD14`, `0x03C2BDD4`: **`[-1, 67]`** (**69 entries**: `-1 = EXP_TAG_DONTCARE` + `0..67`).
  - **59 / 69** entries are **dual-hash verified** (both case-sensitive `joaat32_cs` in `.rdata:0x061FA8F0` AND lowercase `joaat32` in `.rdata:0x061FC9D0`, false-positive probability $2^{-64}$), including **all 50 consecutive entries `-1..48`** plus `52..58`, `61`, `63`.
  - **CRITICAL GTA V Compatibility Warning:** GTA VI `1.0.2.1` forked `eExplosionTag` from RDR2 and completely renumbered tags after `0`: `EXP_TAG_STICKYBOMB = 1`, `EXP_TAG_MOLOTOV = 2`, `EXP_TAG_SMOKEGRENADE = 13`, `EXP_TAG_ROCKET = 38` (NOT `4`!), `EXP_TAG_TANK_SHELL = 40`, `EXP_TAG_FLASHBANG = 53`, `EXP_TAG_PROXIMITY_MINE = 54`, `EXP_TAG_BREACHING_CHARGE = 58`, `EXP_TAG_CAR_ELECTRIC = 61`.
  - **CRITICAL `FIRE::ADD_EXPLOSION` ABI Change (`0x6256DACF8290A709` @ `0x03C04930`):** Takes **7 cells (`0x38` bytes)** with a **packed 16-byte `Vector3`** at `+0x00..+0x0F` (NOT 3 separate float cells as in GTA V) and `explosionTag` at `+0x10` (no 9th `noDamage` arg).
- **Radio Stations & `AUDIO::` Control Architecture (`1.0.2.1`):**
  - Classic GTA V string-based radio natives (`SET_VEH_RADIO_STATION`, `SET_RADIO_TO_STATION_NAME`, `GET_PLAYER_RADIO_STATION_NAME`, `SET_MOBILE_RADIO_ENABLED_DURING_GAMEPLAY`) **do not exist** in `1.0.2.1`. All radio natives take/return **32-bit lowercase JOAAT hashes** (`u32`) and operate on `audRadioAudioEntity` (`0x0AB5CDF8`) or entity radio emitters (`AUDIO::_CHANGE_ENTITY_RADIO_STATION` `0xBB4785FF35F169D8`, `AUDIO::_GET_PLAYER_RADIO_STATION_HASH` `0x0329D4DB2FC4C2D5`).
  - `audRadioAudioEntity::Init` (`0x01DFF060`) proves radio station lists are **100% data-driven** from external Audio GameObjects `.dat151` packs (`RADIO_STATIONS_01`..`RADIO_STATIONS_16`, format string @ `.rdata:0x0677972C`, type `0x0E`, referencing `RadioStationSettings` type `0x36`). Zero individual `RADIO_01..` station names are hardcoded in `game_scarlett_master.exe` (only `"OFF"` @ `.rdata:0x0678790E` = `0x077E9145` is hardcoded).
  - Extracted the complete **`RadioGenre` `parEnumData`** table at `.data:0x06D9E440` -> `.rdata:0x061D8A10` (**79 entries**, **51 / 79 dual-hash verified** including `Radio_Genre_All`, `Radio_Genre_Off` `0x14AEB456`, `Radio_Genre_Unspecified` `0x52286504`, `Radio_Genre_Haitian`, `Radio_Genre_Latin_Hip_Hop`, `Radio_Genre_Club_Edm`, etc.) and verified `AUDIO::SKIP_RADIO_FORWARD` (`0x71D163DA92244226`) skips exactly **`300.0` seconds** (`.rdata:0x06184B70`).
- **Weapons, Attachments/Components & Ammo Architecture (`1.0.2.1`):**
  - Classic GTA V natives (`GIVE_WEAPON_TO_PED`, `GIVE_WEAPON_COMPONENT_TO_PED`, `REMOVE_WEAPON_COMPONENT_FROM_PED`, `SET_PED_AMMO`, `GET_AMMO_IN_PED_WEAPON`) are replaced by RDR2-evolved **Inventory GUID + `CWeaponObject` + 32-bit JOAAT hash** APIs backed by `CItemInfoManager` (`0x0A922F88`), `CAmmoInfoManager` (`0x0A922F80`), and `CInventoryManager` (`0x0A922BD8`).
  - Disassembly-verified **15** hardcoded `WEAPON_*` `.text` immediate hashes, **14** hardcoded `GROUP_*` weapon group hashes (including the full switch at `0x0049F170`), plus complete binary `parEnumData` tables for **`eWeaponAttachPoint`** (21 entries @ `0x063953D0`, including GTA VI's `WEAPON_ATTACH_POINT_WAISTBAND = 13`), **`eDamageType`** (19 entries @ `0x061FA7B0`), and **`eFireType`** (5/5 verified @ `0x061FA8A0`).
  - Zero `COMPONENT_*` or `AMMO_*` literals are hardcoded in the stripped master `.exe`—both are data-driven in external catalog/PSO metadata and **enumerable at runtime** via `WEAPON::_GET_MODIFICATIONS_OF_WEAPON_ITEM` (`0xEA6BBD45D8A1E164`) and `WEAPON::_GET_AMMO_TYPES_FOR_WEAPON_TYPE` (`0x0333B71EC5ECD7C7`).

---

## 1. Binary-Verified `eExplosionTag` & `FIRE::ADD_EXPLOSION` ABI (`1.0.2.1`)

### 1.1 `FIRE::ADD_EXPLOSION` (`0x6256DACF8290A709`) Exact Call Layout

- **Stub RVA:** `0x03C04930` | **Impl RVA:** `0x0593BE00` | **CExplosionArgs ctor:** `0x01C58060` | **CExplosionManager::AddExplosion:** `0x01C581A0`
- **Valid `eExplosionTag` Range:** **`[-1, 67]`** (proven by `lea eax, [rcx + 1]; cmp eax, 0x44; ja` in `0x01B3D750`, `0x03C2BCB4`, `0x03C2BD14`, `0x03C2BDD4`).
- **Special Handling in `0x0593BE6A`:** `cmp esi, 0xd` (`EXP_TAG_SMOKEGRENADE`) constructs a smoke-hazard object (`0x0B903927` via `0x00216C50` / `0x00887C30`) before queuing into the 8-slot lock-free explosion queue at `0x076458C0` (counter `0x076462C0`).

| Cell | Offset | Size | Type | Disassembly Proof (`0x03C0494E..0x03C04985`) |
| ---: | :--- | :--- | :--- | :--- |
| 0..1 | `+0x00` | 16B | `Vector3 pos` (packed `f32 x, y, z, pad`) | `vmovups xmm1, xmmword ptr [rax]` -> `CExplosionArgs+0x10` |
| 2 | `+0x10` | 8B | `i32 explosionTag` (`eExplosionTag`, `-1..67`) | `mov edx, dword ptr [rax + 0x10]` -> `CExplosionArgs+0x00` |
| 3 | `+0x18` | 8B | `f32 damageScale` | `vmovss xmm2, dword ptr [rax + 0x18]` -> `CExplosionArgs+0x3C` |
| 4 | `+0x20` | 8B | `BOOL isAudible` | `cmp dword ptr [rax + 0x20], 0; setne r9b` -> `CExplosionArgs+0x54` |
| 5 | `+0x28` | 8B | `BOOL isInvisible` | `mov r8d, dword ptr [rax + 0x28]; test r8d, r8d; setne [rsp+0x20]` -> `CExplosionArgs+0x55` |
| 6 | `+0x30` | 8B | `f32 cameraShake` | `vmovss xmm0, dword ptr [rax + 0x30]` -> `CExplosionArgs+0x48` |

### 1.2 All Verified `FIRE::` Explosion Natives (`1.0.2.1`)

| Native | Hash | Stub RVA | Impl RVA | Exact Script Cells | Return | Notes |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `FIRE::ADD_EXPLOSION` | `0x6256DACF8290A709` | `0x03C04930` | `0x0593BE00` | 7 cells (0x38B): +0x00 Vector3 pos (packed 16B: f32 x,y,z,pad), +0x10 i32 explosionTag (-1..67), +0x18 f32 damageScale, +0x20 BOOL isAudible, +0x28 BOOL isInvisible, +0x30 f32 cameraShake | `void` | CRITICAL ABI CHANGE vs GTA V: Vector3 is packed 16B (2 cells), NOT 3 separate float cells (no 9th noDamage arg). Calls CExplosionArgs ctor (0x01C58060) and CExplosionManager::AddExplosion (0x01C581A0). Special-cases tag == 0xD (EXP_TAG_SMOKEGRENADE) at 0x0593BE6A. |
| `FIRE::ADD_EXPLOSION_WITH_USER_VFX` | `0xC5985661AC45DA60` | `0x03C048A0` | `0x03C388D0` | 8 cells (0x40B): +0x00 Vector3 pos (packed 16B), +0x10 i32 explosionTag (-1..67), +0x18 u32 explosionFxHash, +0x20 f32 damageScale, +0x28 BOOL isAudible, +0x30 BOOL isInvisible, +0x38 f32 cameraShake | `void` | Packed 16B Vector3; overrides VFX with 32-bit JOAAT explosionFxHash. |
| `FIRE::ADD_OWNED_EXPLOSION` | `0x9B2B2FE927B56E85` | `0x03C04BB0` | `0x03C38540` | 9 cells (0x48B): +0x00 Entity/Ped owner (16B handle), +0x10 Vector3 pos (packed 16B), +0x20 i32 explosionTag (-1..67), +0x28 f32 damageScale, +0x30 BOOL isAudible, +0x38 BOOL isInvisible, +0x40 f32 cameraShake | `void` | 16B GTA VI Entity handle + 16B packed Vector3; sets owner via 0x05302DC0 before CExplosionManager::AddExplosion (0x01C581A0). |
| `FIRE::IS_EXPLOSION_ACTIVE_IN_AREA` | `0x4005500F26917D51` | `0x03C0E890` | `0x03C2BDD0` | 5 cells (0x28B): +0x00 i32 explosionTag (-1..67), +0x08 Vector3 min (packed 16B), +0x18 Vector3 max (packed 16B) | `BOOL` | Bounds-checks (u32)(explosionTag + 1) <= 0x44 (tag in [-1, 67]); passes activeOnly=false to 0x03C2BD50. |
| `FIRE::IS_EXPLOSION_IN_AREA` | `0xEC5DA52C7C6E45BC` | `0x03C0E900` | `0x03C2BD10` | 5 cells (0x28B): +0x00 i32 explosionTag (-1..67), +0x08 Vector3 min (packed 16B), +0x18 Vector3 max (packed 16B) | `BOOL` | Bounds-checks (u32)(explosionTag + 1) <= 0x44 (tag in [-1, 67]); passes flag=true to 0x03C2BD50. |
| `FIRE::IS_EXPLOSION_IN_SPHERE` | `0x27D3446F29D227B9` | `0x03C0E9D0` | `0x03C2BCB0` | 4 cells (0x20B): +0x00 i32 explosionTag (-1..67), +0x08 Vector3 center (packed 16B), +0x18 f32 radius | `BOOL` | Bounds-checks (u32)(explosionTag + 1) <= 0x44 (tag in [-1, 67]); forwards to 0x025499C0. |
| `FIRE::_IS_EXPLOSION_IN_SCRIPT_AREA` | `0x49C2A82A199DB28E` | `0x03C0E970` | `0x03C2BCE0` | 2 cells (0x10B): +0x00 i32 explosionTag, +0x08 i32 scriptAreaHandle | `BOOL` | Resolves script area via 0x04F1F810 and checks explosions via 0x02549B80. |
| `FIRE::_IS_EXPLOSION_IN_VOLUME` | `0x3036EF851DB7DD5B` | `0x03C0EA40` | `0x03C2BC80` | 2 cells (0x10B): +0x00 i32 explosionTag, +0x08 i32 volumeHandle | `BOOL` | Resolves volume via 0x015A98F0 and checks explosions via 0x02549AB0. |

### 1.3 Complete `eExplosionTag` Table (`69` Entries: `-1..67`, `59` Dual-Hash Verified)

Source: `parEnumData` @ `.data:0x06DED4F0` (`m_NameHash = 0x8AE262D6 = joaat32_cs("eExplosionTag")`, `m_NumEnums = 69`), `parEnumValueData` @ `.rdata:0x061FA8F0` (stride 12B: `{u32 cs_hash, i64 value}`), and lowercase JOAAT32 lookup array @ `.rdata:0x061FC9D0` (indexed by `0x01B3D750`).

| ID | Name | Verification | Lower JOAAT32 (`0x061FC9D0`) | Case-Sensitive JOAAT32 (`0x061FA8F0`) | Table Entry RVA |
| ---: | :--- | :--- | :--- | :--- | :--- |
| `-1` | `EXP_TAG_DONTCARE` | `DUAL_HASH_VERIFIED` | `0xE3433327` | `0xD3D74313` | `0x061FA8F0` |
| `0` | `EXP_TAG_GRENADE` | `DUAL_HASH_VERIFIED` | `0x8A81EE87` | `0x13DC33EC` | `0x061FA8FC` |
| `1` | `EXP_TAG_STICKYBOMB` | `DUAL_HASH_VERIFIED` | `0x00776EE2` | `0xF0F69706` | `0x061FA908` |
| `2` | `EXP_TAG_MOLOTOV` | `DUAL_HASH_VERIFIED` | `0xF06FF2EA` | `0x0B578639` | `0x061FA914` |
| `3` | `EXP_TAG_MOLOTOV_VOLATILE` | `DUAL_HASH_VERIFIED` | `0x2EC815C6` | `0x237AD6D1` | `0x061FA920` |
| `4` | `EXP_TAG_HI_OCTANE` | `DUAL_HASH_VERIFIED` | `0x06A02001` | `0xA457C2C3` | `0x061FA92C` |
| `5` | `EXP_TAG_CAR` | `DUAL_HASH_VERIFIED` | `0x873EFA90` | `0xC032807F` | `0x061FA938` |
| `6` | `EXP_TAG_PLANE` | `DUAL_HASH_VERIFIED` | `0x1EFAECAF` | `0xEEB11903` | `0x061FA944` |
| `7` | `EXP_TAG_PETROL_PUMP` | `DUAL_HASH_VERIFIED` | `0xF9C8CA18` | `0x9CCE071A` | `0x061FA950` |
| `8` | `EXP_TAG_DIR_STEAM` | `DUAL_HASH_VERIFIED` | `0xA1DCCBA6` | `0x82BD573A` | `0x061FA95C` |
| `9` | `EXP_TAG_DIR_FLAME` | `DUAL_HASH_VERIFIED` | `0x68AB5E33` | `0x05AA20BF` | `0x061FA968` |
| `10` | `EXP_TAG_DIR_WATER_HYDRANT` | `DUAL_HASH_VERIFIED` | `0x1FD48F6A` | `0x391F09A0` | `0x061FA974` |
| `11` | `EXP_TAG_BOAT` | `DUAL_HASH_VERIFIED` | `0x78C99422` | `0x18E5B027` | `0x061FA980` |
| `12` | `EXP_TAG_BULLET` | `DUAL_HASH_VERIFIED` | `0xC10B20E5` | `0xFAFFC1FB` | `0x061FA98C` |
| `13` | `EXP_TAG_SMOKEGRENADE` | `DUAL_HASH_VERIFIED` | `0xF910656E` | `0x451CADB6` | `0x061FA998` |
| `14` | `EXP_TAG_BZGAS` | `DUAL_HASH_VERIFIED` | `0x69BBC23A` | `0x7AA9D62E` | `0x061FA9A4` |
| `15` | `EXP_TAG_GAS_CANISTER` | `DUAL_HASH_VERIFIED` | `0xC946D0BE` | `0xEC9102E1` | `0x061FA9B0` |
| `16` | `EXP_TAG_EXTINGUISHER` | `DUAL_HASH_VERIFIED` | `0x9D23C3A1` | `0xEC985201` | `0x061FA9BC` |
| `17` | `EXP_TAG_TRAIN` | `DUAL_HASH_VERIFIED` | `0x6DC5550C` | `0xA4971D91` | `0x061FA9C8` |
| `18` | `EXP_TAG_DIR_FLAME_EXPLODE` | `DUAL_HASH_VERIFIED` | `0xFFE56FF4` | `0xC1BB7242` | `0x061FA9D4` |
| `19` | `EXP_TAG_VEHICLE_BULLET` | `DUAL_HASH_VERIFIED` | `0x64DB13C9` | `0x757DBF78` | `0x061FA9E0` |
| `20` | `EXP_TAG_BIRD_CRAP` | `DUAL_HASH_VERIFIED` | `0x9659A344` | `0xC72B5AC2` | `0x061FA9EC` |
| `21` | `EXP_TAG_FIREWORK` | `DUAL_HASH_VERIFIED` | `0x41479092` | `0x6A4FC63B` | `0x061FA9F8` |
| `22` | `EXP_TAG_TORPEDO` | `DUAL_HASH_VERIFIED` | `0x9B90DFE7` | `0x86A27D05` | `0x061FAA04` |
| `23` | `EXP_TAG_TORPEDO_UNDERWATER` | `DUAL_HASH_VERIFIED` | `0x4E2AE8C4` | `0x69249A54` | `0x061FAA10` |
| `24` | `EXP_TAG_LANTERN` | `DUAL_HASH_VERIFIED` | `0x46C9117F` | `0x1CED662C` | `0x061FAA1C` |
| `25` | `EXP_TAG_DYNAMITE` | `DUAL_HASH_VERIFIED` | `0x1A5C656F` | `0xCD997887` | `0x061FAA28` |
| `26` | `EXP_TAG_DYNAMITESTACK` | `DUAL_HASH_VERIFIED` | `0x5D8C4E64` | `0x6135BCBC` | `0x061FAA34` |
| `27` | `EXP_TAG_DYNAMITE_VOLATILE` | `DUAL_HASH_VERIFIED` | `0xF07232C4` | `0x7C2E0CA8` | `0x061FAA40` |
| `28` | `EXP_TAG_AIR_TANK` | `DUAL_HASH_VERIFIED` | `0x2E39481A` | `0xC3BC304A` | `0x061FAA4C` |
| `29` | `EXP_TAG_PLACED_DYNAMITE` | `DUAL_HASH_VERIFIED` | `0x005FD230` | `0x8EEA5F84` | `0x061FAA58` |
| `30` | `EXP_TAG_FIRE_ARROW` | `DUAL_HASH_VERIFIED` | `0xFA6679A9` | `0x97149C4E` | `0x061FAA64` |
| `31` | `EXP_TAG_DYNAMITE_ARROW` | `DUAL_HASH_VERIFIED` | `0x5C71F1DB` | `0x76A0F58C` | `0x061FAA70` |
| `32` | `EXP_TAG_PHOSPHOROUS_BULLET` | `DUAL_HASH_VERIFIED` | `0xEC8B6636` | `0x76F8F7EC` | `0x061FAA7C` |
| `33` | `EXP_TAG_LIGHTNING_STRIKE` | `DUAL_HASH_VERIFIED` | `0xA17FF181` | `0x9B8FFD7A` | `0x061FAA88` |
| `34` | `EXP_TAG_TRACKING_ARROW` | `DUAL_HASH_VERIFIED` | `0x35515F33` | `0x50225055` | `0x061FAA94` |
| `35` | `EXP_TAG_MOTORBIKE` | `DUAL_HASH_VERIFIED` | `0x152179D4` | `0x6084AD35` | `0x061FAAA0` |
| `36` | `EXP_TAG_DIR_GAS_CANISTER` | `DUAL_HASH_VERIFIED` | `0xD26A85F8` | `0x346ECC21` | `0x061FAAAC` |
| `37` | `EXP_TAG_FLARE` | `DUAL_HASH_VERIFIED` | `0x5E2703F4` | `0x477DBDA0` | `0x061FAAB8` |
| `38` | `EXP_TAG_ROCKET` | `DUAL_HASH_VERIFIED` | `0x6E26E617` | `0x98D5FD8F` | `0x061FAAC4` |
| `39` | `EXP_TAG_TANKER` | `DUAL_HASH_VERIFIED` | `0x2FA09A72` | `0x4F9AE76B` | `0x061FAAD0` |
| `40` | `EXP_TAG_TANK_SHELL` | `DUAL_HASH_VERIFIED` | `0x019B810D` | `0x57FF5A9D` | `0x061FAADC` |
| `41` | `EXP_TAG_GAS_CANISTER_SMALL` | `DUAL_HASH_VERIFIED` | `0x778212F4` | `0xF97843DB` | `0x061FAAE8` |
| `42` | `EXP_TAG_GAS_CANISTER_MEDIUM` | `DUAL_HASH_VERIFIED` | `0xB01363D5` | `0xC2814CB7` | `0x061FAAF4` |
| `43` | `EXP_TAG_GAS_CANISTER_LARGE` | `DUAL_HASH_VERIFIED` | `0x4447B630` | `0x180963D0` | `0x061FAB00` |
| `44` | `EXP_TAG_PETROL_CAN` | `DUAL_HASH_VERIFIED` | `0x9B8A5FF0` | `0x1779E5DB` | `0x061FAB0C` |
| `45` | `EXP_TAG_TRUCK` | `DUAL_HASH_VERIFIED` | `0x38C51930` | `0xAA609650` | `0x061FAB18` |
| `46` | `EXP_TAG_EXTINGUISHER_FOAM` | `DUAL_HASH_VERIFIED` | `0x8D3DF560` | `0x65B7AAD8` | `0x061FAB24` |
| `47` | `EXP_TAG_EXTINGUISHER_POWDER` | `DUAL_HASH_VERIFIED` | `0x8B3FEF78` | `0x5F4132F1` | `0x061FAB30` |
| `48` | `EXP_TAG_EXTINGUISHER_WATER` | `DUAL_HASH_VERIFIED` | `0xD5C6D499` | `0xD1C0C6D6` | `0x061FAB3C` |
| `49` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0x1A829392` | `0x475AD1C1` | `0x061FAB48` |
| `50` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0xB1ACF251` | `0xB63E4B51` | `0x061FAB54` |
| `51` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0xFB5ADD8A` | `0x3A7CFE47` | `0x061FAB60` |
| `52` | `EXP_TAG_DIR_AIR` | `DUAL_HASH_VERIFIED` | `0x1C21D624` | `0x62F7B621` | `0x061FAB6C` |
| `53` | `EXP_TAG_FLASHBANG` | `DUAL_HASH_VERIFIED` | `0x58399629` | `0x1A2E46BF` | `0x061FAB78` |
| `54` | `EXP_TAG_PROXIMITY_MINE` | `DUAL_HASH_VERIFIED` | `0x80BB0799` | `0x6A47E497` | `0x061FAB84` |
| `55` | `EXP_TAG_GAS_BARREL` | `DUAL_HASH_VERIFIED` | `0x229EEB43` | `0x2F842C20` | `0x061FAB90` |
| `56` | `EXP_TAG_HELI` | `DUAL_HASH_VERIFIED` | `0x3E28884E` | `0x632E41DD` | `0x061FAB9C` |
| `57` | `EXP_TAG_CAR_ENGINE` | `DUAL_HASH_VERIFIED` | `0x0087AC29` | `0x9404087A` | `0x061FABA8` |
| `58` | `EXP_TAG_BREACHING_CHARGE` | `DUAL_HASH_VERIFIED` | `0x92C7F1EB` | `0x9068E8A8` | `0x061FABB4` |
| `59` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0x6D53FDCB` | `0x23D52DD2` | `0x061FABC0` |
| `60` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0x8ED6D1B6` | `0x2941D592` | `0x061FABCC` |
| `61` | `EXP_TAG_CAR_ELECTRIC` | `DUAL_HASH_VERIFIED` | `0xAE4BC719` | `0xB8B9F601` | `0x061FABD8` |
| `62` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0x0FBE62EC` | `0xD3DAA86D` | `0x061FABE4` |
| `63` | `EXP_TAG_DIR_WATER_HYDRANT_LOW` | `DUAL_HASH_VERIFIED` | `0x9112497A` | `0xA844C0E2` | `0x061FABF0` |
| `64` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0xB0FB6EC3` | `0x0AC8A943` | `0x061FABFC` |
| `65` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0x3FB25D92` | `0x9501B90A` | `0x061FAC08` |
| `66` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0x6BCCCE1F` | `0xD14700A6` | `0x061FAC14` |
| `67` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0xE5C71B54` | `0x77B301F8` | `0x061FAC20` |

---

## 2. Binary-Verified Radio Stations, `RadioGenre` & `AUDIO::` Control Natives (`1.0.2.1`)

### 2.1 Radio Architecture & Data-Driven Station Loading Proof

1. **Audio Singleton:** `audRadioAudioEntity*` is stored at `.data:0x0AB5CDF8` (station array pointer `+0x08`, count `+0x10`).
2. **Data-Driven Station Lists (`0x01DFF060`):** `audRadioAudioEntity::Init` formats `.rdata:0x0677972C` (`"RADIO_STATIONS_%02u"`) for `i = 1..16` (`RADIO_STATIONS_01` through `RADIO_STATIONS_16`), hashes each via `0x04FC21D0`, and loads `RadioStationList` objects (Audio GameObjects type **`0x0E`**) via `0x04E7E0F0`. Each list references `RadioStationSettings` objects (type **`0x36`**, `m_NameHash` at `+0x08`).
3. **Only Hardcoded Station Identifier in `.exe`:** `"OFF"` @ `.rdata:0x0678790E` (`joaat32 = 0x077E9145`, also embedded in 8 `.text` immediates such as `0x00055C13`). Individual `RADIO_*` station IDs live in external audio `.dat151` metadata packs, NOT in `game_scarlett_master.exe`.
4. **Runtime Station Discovery for VISE Trainer / Luau:**
   - Call `N = AUDIO::GET_NUM_UNLOCKED_RADIO_STATIONS()` (`0xAF1FE2180E9DF134`).
   - For `i = 0 .. N-1`, call `stationHash = AUDIO::GET_RADIO_STATION_NAME(i)` (`0xFB9357464D7135EA`, returns `u32` JOAAT32 hash!).
   - Tune any vehicle/entity with `AUDIO::_CHANGE_ENTITY_RADIO_STATION(entity, stationHash, true, false)` (`0xBB4785FF35F169D8`).
   - Skip forward by `300.0` seconds via `AUDIO::SKIP_RADIO_FORWARD()` (`0x71D163DA92244226`) or custom seconds via `AUDIO::_SKIP_RADIO_STATION_FORWARD(stationHash, seconds)` (`0x26B0B99597630CA0`).

### 2.2 Disassembly-Verified `AUDIO::` Radio Control Natives (`1.0.2.1`)

| Native | Hash | Stub RVA | Impl RVA | Exact Script Cells | Return | Notes |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `AUDIO::SKIP_RADIO_FORWARD` | `0x71D163DA92244226` | `0x04BF9810` | `0x04C02A40` | 0 cells | `void` | Loads double 300.0s from .rdata:0x06184B70 and tail-calls 0x0243D270(audRadioAudioEntity @ 0x0AB5CDF8, 300.0). |
| `AUDIO::_SKIP_RADIO_STATION_FORWARD` | `0x26B0B99597630CA0` | `0x04BF9850` | `0x04C029F0` | 2 cells (0x10B): +0x00 u32 stationHash (JOAAT32), +0x08 f32 skipSeconds | `BOOL` | Resolves station by 32-bit JOAAT hash via 0x009C9040(audRadioAudioEntity, stationHash), converts f32->f64, calls 0x0243D2D0. |
| `AUDIO::_SKIP_RADIO_CURRENT_TRACK_TO_TIME` | `0xB5F36A8274590B89` | `0x04BF97B0` | `0x04C02A60` | 2 cells (0x10B): +0x00 u32 stationHash (JOAAT32), +0x08 f32 targetTimeSec | `BOOL` | Resolves station via 0x009C9040 and seeks current track via 0x02460B30. |
| `AUDIO::GET_RADIO_STATION_NAME` | `0xFB9357464D7135EA` | `0x04BF4A40` | `0x04C07DD0` | 1 cell (0x08B): +0x00 i32 stationIndex | `u32 (JOAAT32 station hash)` | CRITICAL ABI CHANGE vs GTA V: returns u32 JOAAT32 hash (NOT const char*!). Reads [audRadioStation+0x360]->+0x08; returns joaat32('OFF') (0x077E9145 from .rdata:0x0678790E) if index invalid. |
| `AUDIO::_GET_RADIO_STATION_INFO` | `0x677FF584DDFB6EF5` | `0x04BF49F0` | `0x04C07E20` | 2 cells (0x10B): +0x00 u32 stationHash, +0x08 void* outStructPtr | `void` | Populates station metadata struct via 0x02462970 from audRadioAudioEntity->stations[+0x08], count [+0x10]. |
| `AUDIO::GET_PLAYER_RADIO_STATION_INDEX` | `0x3F95236C1750883B` | `0x04BF4920` | `0x04C07EA0` | 0 cells | `i32 (station index, or 0xFF = 255 if OFF)` | Queries active player radio station via 0x00127200 / 0x017F1FF0; returns 0xFF when no station active. |
| `AUDIO::_GET_PLAYER_RADIO_STATION_HASH` | `0x0329D4DB2FC4C2D5` | `0x04BF48C0` | `0x04C07EE0` | 0 cells | `u32 (JOAAT32 station hash, or 0 if OFF)` | Replaces GTA V GET_PLAYER_RADIO_STATION_NAME. Reads [playerEmitter+0x1C0]->[+0x360]->+0x08. |
| `AUDIO::GET_PLAYER_RADIO_STATION_GENRE` | `0x94CF96E6CE45C1FD` | `0x04BF4810` | `0x04C07F70` | 0 cells | `u32 (RadioGenre JOAAT32 hash)` | Returns RadioGenre lowercase JOAAT32 hash from 0x0245C070; defaults to 0x52286504 (Radio_Genre_Unspecified) when no active station. |
| `AUDIO::GET_NUM_UNLOCKED_RADIO_STATIONS` | `0xAF1FE2180E9DF134` | `0x04BF4630` | `0x04C08390` | 0 cells | `i32` | Returns count of currently unlocked stations in audRadioAudioEntity. Use with GET_RADIO_STATION_NAME(0..N-1) at runtime to enumerate every live station hash! |
| `AUDIO::_CHANGE_ENTITY_RADIO_STATION` | `0xBB4785FF35F169D8` | `0x04BF27C0` | `0x04C0E3F0` | 5 cells (0x28B): +0x00 Entity entity (16B handle), +0x10 u32 stationHash (JOAAT32), +0x18 BOOL p2, +0x20 BOOL p3 | `BOOL` | Replaces GTA V SET_VEH_RADIO_STATION. Resolves CPhysical (0x00350170), looks up RadioStationSettings (GameObjects type 0x36 via 0x04E7E0F0), tunes either Radio emitter (0x01977810) or vehicle audio entity (0x0183B4C0). |
| `AUDIO::_CHANGE_AMBIENT_EMITTER_RADIO_STATION` | `0xF5FA75CD1DB37E7D` | `0x04BF2760` | `0x04C0E530` | 3 cells (0x18B): +0x00 u32 emitterHash, +0x08 u32 stationHash (JOAAT32), +0x10 BOOL p2 | `BOOL` | Tunes a static/ambient world radio emitter by hash to a RadioStationSettings (type 0x36) hash. |
| `AUDIO::_GET_ENTITY_RADIO_STATION` | `0x383462BD52AD0E50` | `0x04BF40D0` | `0x04C08790` | 2 cells (0x10B): +0x00 Entity entity (16B handle) | `u32 (JOAAT32 station hash, or 0)` | Reads active RadioStationSettings->m_NameHash (+0x08) for a vehicle or object radio emitter. |
| `AUDIO::_GET_ENTITY_TUNED_RADIO_STATION` | `0x54A9D57ABE784094` | `0x04BF4140` | `0x04C08720` | 2 cells (0x10B): +0x00 Entity entity (16B handle) | `u32 (JOAAT32 station hash, or 0)` | Reads the tuned station hash on an entity's radio emitter. |
| `AUDIO::_GET_VEHICLE_RADIO_STATION_INDEX` | `0x33D8038EC5429B60` | `0x04BF50E0` | `0x017F1F60` | 2 cells (0x10B): +0x00 Vehicle veh (16B handle) | `i32 (station index)` | Returns numeric station index for a vehicle. |
| `AUDIO::_TURN_PLAYER_RADIO_ON` | `0x5F757FE3CEA9DC72` | `0x04BFA6D0` | `0x04BFB050` | 1 cell (0x08B): +0x00 BOOL forceOrImmediate | `BOOL` | Enables player radio playback. |
| `AUDIO::_TURN_PLAYER_RADIO_OFF` | `0xCCF4C8D984F88D22` | `0x04BFA680` | `0x04BFB0B0` | 1 cell (0x08B): +0x00 BOOL forceOrImmediate | `void` | Disables player radio playback. |
| `AUDIO::_TURN_LOCAL_PLAYER_RADIO_OFF` | `0x40AAB1CCD2216464` | `0x04BFA630` | `0x04BFB100` | 1 cell (0x08B): +0x00 BOOL forceOrImmediate | `void` | Disables local player radio playback. |
| `AUDIO::_TURN_ENTITY_RADIO_ON` | `0x31B01D2DA84EFE7B` | `0x04BFA5C0` | `0x04BFB160` | 3 cells (0x18B): +0x00 Entity entity (16B handle), +0x10 BOOL flag | `BOOL` | Turns on an entity's (vehicle/object) radio. |
| `AUDIO::_TURN_ENTITY_RADIO_OFF` | `0xE762788D92177600` | `0x04BFA550` | `0x04BFB230` | 3 cells (0x18B): +0x00 Entity entity (16B handle), +0x10 BOOL flag | `BOOL` | Turns off an entity's (vehicle/object) radio. |
| `AUDIO::_GET_LOCAL_PLAYER_RADIO_IS_ON` | `0x5B3F2FC4B516FABC` | `0x04BF4590` | `0x04C083B0` | 0 cells | `BOOL` | Returns true if local player radio is currently on. |
| `AUDIO::_GET_ENTITY_RADIO_IS_ON` | `0x2D6C7D8A73506B74` | `0x04BF3FF0` | `0x058CBD30` | 3 cells (0x18B): +0x00 Entity entity (16B handle), +0x10 BOOL checkAudibleOrActive | `BOOL` | Checks entity Radio emitter state (0x0245D380 == 1) or vehicle audio entity +0x3D7. |
| `AUDIO::_GET_ENTITY_RADIO_GENRE` | `0x4566140E698983A5` | `0x04BF3F90` | `0x04C088C0` | 2 cells (0x10B): +0x00 Entity entity (16B handle) | `u32 (RadioGenre JOAAT32 hash)` | Returns RadioGenre hash of an entity's active station. |
| `AUDIO::_SET_ENTITY_RADIO_VOLUME` | `0x3ABE57D595F9AD3F` | `0x04BF8A10` | `0x04C03A80` | 4 cells (0x20B): +0x00 Entity entity (16B handle), +0x10 f32 volume, +0x18 BOOL flag | `BOOL` | Sets radio volume on an entity emitter. |
| `AUDIO::DOES_PLAYER_VEH_HAVE_RADIO` | `0x0045375EEF69681D` | `0x04BF3610` | `0x04C0C360` | 0 cells | `BOOL` | Returns true if player's current vehicle has a radio. |
| `AUDIO::IS_RADIO_RETUNING` | `0xB5DEB19A5EAE58C6` | `0x04BF66A0` | `0x04C064C0` | 0 cells | `BOOL` | Returns true while radio is retuning. |
| `AUDIO::FREEZE_RADIO_STATION` | `0xEC7A2C2F79854901` | `0x04BF3B30` | `0x04C0BAE0` | 1 cell (0x08B): +0x00 u32 stationHash (JOAAT32) | `void` | Takes u32 JOAAT32 stationHash (NOT const char* as in GTA V!). |
| `AUDIO::UNFREEZE_RADIO_STATION` | `0xC84DC8F4AF232CC2` | `0x04BFA730` | `0x04BFB020` | 1 cell (0x08B): +0x00 u32 stationHash (JOAAT32) | `void` | Unfreezes station by u32 JOAAT32 stationHash. |
| `AUDIO::LOCK_RADIO_STATION` | `0x4F4A39ADD16BF546` | `0x04BF6DC0` | `0x04C05DC0` | 1 cell (0x08B): +0x00 u32 stationHash (JOAAT32) | `void` | Locks station by u32 JOAAT32 stationHash. |
| `AUDIO::_UNLOCK_RADIO_STATION` | `0xEE3CB3E2D33ED8E3` | `0x04BFA820` | `0x04BFAFB0` | 1 cell (0x08B): +0x00 u32 stationHash (JOAAT32) | `void` | Unlocks station by u32 JOAAT32 stationHash. |
| `AUDIO::_SET_RADIO_STATION_MUSIC_ONLY` | `0xFD2745E884486216` | `0x04BF92E0` | `0x04C02D20` | 2 cells (0x10B): +0x00 u32 stationHash (JOAAT32), +0x08 BOOL musicOnly | `void` | Toggles music-only mode for a station hash. |
| `AUDIO::_FORCE_RADIO_STATION_TRACK` | `0x998A94AA11CD5714` | `0x04BF3AE0` | `0x04C0BB20` | 2 cells (0x10B): +0x00 u32 stationHash (JOAAT32), +0x08 u32 trackHash (JOAAT32) | `void` | Forces a specific track hash on a station. |
| `AUDIO::GET_CURRENT_TRACK_SOUND_NAME` | `0x82C12348BE8EF532` | `0x04BF3D20` | `0x04C08F20` | 1 cell (0x08B): +0x00 u32 stationHash (JOAAT32) | `u32 (JOAAT32 track sound hash)` | Returns u32 JOAAT32 hash of current playing track sound on stationHash. |
| `AUDIO::_GET_CURRENT_TRACK_DURATION` | `0xBD161DCEA2827A85` | `0x04BF3CC0` | `0x04C08F70` | 1 cell (0x08B): +0x00 u32 stationHash (JOAAT32) | `f32 (seconds)` | Returns duration of current track. |
| `AUDIO::_GET_CURRENT_TRACK_TIME` | `0x9F04FC8DDB7DC4CA` | `0x04BF3DF0` | `0x04C08E80` | 1 cell (0x08B): +0x00 u32 stationHash (JOAAT32) | `f32 (seconds)` | Returns elapsed time of current track. |
| `AUDIO::_GET_CURRENT_TRACK_TIME_REMAINING` | `0xC5B48E0FBDE625BF` | `0x04BF3D90` | `0x04C08ED0` | 1 cell (0x08B): +0x00 u32 stationHash (JOAAT32) | `f32 (seconds)` | Returns remaining time of current track. |
| `AUDIO::_FIND_ENTITY_RADIO_ARTIST_TEXT` | `0x4561E0BA4D1CE9CA` | `0x04BF39B0` | `0x04C0BD00` | 2 cells (0x10B): +0x00 Entity entity (16B handle) | `const char* (or text key ptr)` | Resolves artist localization label for entity's active radio track. |
| `AUDIO::_FIND_ENTITY_RADIO_SONG_TEXT` | `0x2698153DBC2B0B9A` | `0x04BF3A10` | `0x04C0BBD0` | 2 cells (0x10B): +0x00 Entity entity (16B handle) | `const char* (or text key ptr)` | Resolves song localization label for entity's active radio track. |
| `AUDIO::_PUSH_ENTITY_RADIO_OVERRIDE` | `0x334FA1E99A0A0520` | `0x04BF73E0` | `0x01976EC0` | 3 cells (0x18B): +0x00 Entity entity (16B handle), +0x10 void* overrideStructPtr | `BOOL` | Pushes a scripted radio override struct onto an entity. |
| `AUDIO::_REMOVE_ENTITY_RADIO_OVERRIDE` | `0xA39D75E25DCB8010` | `0x04BF7DB0` | `0x04C046B0` | 2 cells (0x10B): +0x00 Entity entity (16B handle) | `BOOL` | Removes an active scripted radio override from an entity. |
| `AUDIO::_PUSH_PLAYER_RADIO_OVERRIDE` | `0x9D27516D9F8BE4F7` | `0x04BF7570` | `0x04C05760` | 1 cell (0x08B): +0x00 void* overrideStructPtr | `BOOL` | Pushes a player radio override struct (replaces mobile/scripted radio override patterns). |
| `AUDIO::_PUSH_LOCAL_PLAYER_RADIO_OVERRIDE` | `0x9204CFC4E4C4BC4B` | `0x04BF74B0` | `0x04C057B0` | 1 cell (0x08B): +0x00 void* overrideStructPtr | `BOOL` | Pushes a local-player radio override struct. |

### 2.3 Complete `RadioGenre` Enum Table (`79` Entries, `51` Dual-Hash Verified)

Source: `parEnumData` @ `.data:0x06D9E440` (`m_NameHash = 0xBF2FA113 = joaat32_cs("RadioGenre")`, `m_NumEnums = 79`), values @ `.rdata:0x061D8A10`. Each entry stores `(u32 cs_hash, i64 lower_joaat32)`—providing 64-bit dual-hash verification. Returned directly by `AUDIO::GET_PLAYER_RADIO_STATION_GENRE` (`0x94CF96E6CE45C1FD`) and `AUDIO::_GET_ENTITY_RADIO_GENRE` (`0x4566140E698983A5`).

| Index | Name | Verification | Lower JOAAT32 (Runtime Value) | Case-Sensitive JOAAT32 | Entry RVA |
| ---: | :--- | :--- | :--- | :--- | :--- |
| `0` | `Radio_Genre_All` | `DUAL_HASH_VERIFIED` | `0x73BBEA9C` | `0x2B65838D` | `0x061D8A10` |
| `1` | `Radio_Genre_Off` | `DUAL_HASH_VERIFIED` | `0x14AEB456` | `0x12D21258` | `0x061D8A1C` |
| `2` | `Radio_Genre_Unspecified` | `DUAL_HASH_VERIFIED` | `0x52286504` | `0x7C1817CF` | `0x061D8A28` |
| `3` | `Radio_Genre_African` | `DUAL_HASH_VERIFIED` | `0xF7B02389` | `0x1A98C5ED` | `0x061D8A34` |
| `4` | `Radio_Genre_African_Dance` | `DUAL_HASH_VERIFIED` | `0xA635C48A` | `0x21724619` | `0x061D8A40` |
| `5` | `Radio_Genre_African_Jazz` | `DUAL_HASH_VERIFIED` | `0x0C79A4AE` | `0x447538D6` | `0x061D8A4C` |
| `6` | `Radio_Genre_African_Pop` | `DUAL_HASH_VERIFIED` | `0xD3F0A8A0` | `0x3DCF6515` | `0x061D8A58` |
| `7` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0xD2EBA728` | `0x76F7B281` | `0x061D8A64` |
| `8` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0xDC34647B` | `0xC305EA1D` | `0x061D8A70` |
| `9` | `Radio_Genre_Classical` | `DUAL_HASH_VERIFIED` | `0xCAEEAEBF` | `0x30BCD62D` | `0x061D8A7C` |
| `10` | `Radio_Genre_Country` | `DUAL_HASH_VERIFIED` | `0x2D0C4EB1` | `0x13991B55` | `0x061D8A88` |
| `11` | `Radio_Genre_Country_Classic` | `DUAL_HASH_VERIFIED` | `0xC43774D7` | `0x69D4DAD5` | `0x061D8A94` |
| `12` | `Radio_Genre_Country_Modern` | `DUAL_HASH_VERIFIED` | `0xAE6E2C34` | `0xEC98A25B` | `0x061D8AA0` |
| `13` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0x0A4E655F` | `0xBA97AC67` | `0x061D8AAC` |
| `14` | `Radio_Genre_Club_Dance` | `DUAL_HASH_VERIFIED` | `0x4C2174B5` | `0xE5872686` | `0x061D8AB8` |
| `15` | `Radio_Genre_Club_Edm` | `DUAL_HASH_VERIFIED` | `0x623F38ED` | `0x400C927B` | `0x061D8AC4` |
| `16` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0xA3626275` | `0x27B3772F` | `0x061D8AD0` |
| `17` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0xA5DD9468` | `0xC34541C1` | `0x061D8ADC` |
| `18` | `Radio_Genre_Club_House` | `DUAL_HASH_VERIFIED` | `0x9F2C4DEA` | `0xA1ECE58E` | `0x061D8AE8` |
| `19` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0xC845D7DC` | `0x50FAEA17` | `0x061D8AF4` |
| `20` | `Radio_Genre_Club_Pop` | `DUAL_HASH_VERIFIED` | `0x65CF0800` | `0x0CE1CE49` | `0x061D8B00` |
| `21` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0xFC829842` | `0x0F7B0C5E` | `0x061D8B0C` |
| `22` | `Radio_Genre_Club_Techno` | `DUAL_HASH_VERIFIED` | `0x5477924D` | `0x45464C17` | `0x061D8B18` |
| `23` | `Radio_Genre_Dance` | `DUAL_HASH_VERIFIED` | `0xE15C9B4A` | `0x243325F6` | `0x061D8B24` |
| `24` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0x4A395F4B` | `0x14532F13` | `0x061D8B30` |
| `25` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0x4398AF73` | `0xA6F0D538` | `0x061D8B3C` |
| `26` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0xE91E96DE` | `0xAF8BA33D` | `0x061D8B48` |
| `27` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0x6DAA8C3E` | `0x49F9B3F6` | `0x061D8B54` |
| `28` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0x8AE4532B` | `0xD71E2C31` | `0x061D8B60` |
| `29` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0x0E66A188` | `0x809BD2D0` | `0x061D8B6C` |
| `30` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0xC3BBC327` | `0xB3709441` | `0x061D8B78` |
| `31` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0xBB0BC742` | `0x02D570B7` | `0x061D8B84` |
| `32` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0xB38EE443` | `0x4F4A3D43` | `0x061D8B90` |
| `33` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0xF755C6C3` | `0xC0AAF161` | `0x061D8B9C` |
| `34` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0xD47370DF` | `0x3C4C8716` | `0x061D8BA8` |
| `35` | `Radio_Genre_Haitian` | `DUAL_HASH_VERIFIED` | `0x11A9CE3C` | `0xBBF8387B` | `0x061D8BB4` |
| `36` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0x265567B1` | `0x6F9EDA6A` | `0x061D8BC0` |
| `37` | `Radio_Genre_Hip_Hop` | `DUAL_HASH_VERIFIED` | `0x7EF6AFBD` | `0xC0A79CEB` | `0x061D8BCC` |
| `38` | `Radio_Genre_Classic_Hip_Hop` | `DUAL_HASH_VERIFIED` | `0x547760A4` | `0x8CFFFE57` | `0x061D8BD8` |
| `39` | `Radio_Genre_Grime` | `DUAL_HASH_VERIFIED` | `0xB7682C6D` | `0x76F4B491` | `0x061D8BE4` |
| `40` | `Radio_Genre_Latin_Hip_Hop` | `DUAL_HASH_VERIFIED` | `0x2EDBDDD1` | `0xF08E5646` | `0x061D8BF0` |
| `41` | `Radio_Genre_Modern_Hip_Hop` | `DUAL_HASH_VERIFIED` | `0x241714B8` | `0xE26673C1` | `0x061D8BFC` |
| `42` | `Radio_Genre_Jazz` | `DUAL_HASH_VERIFIED` | `0xEB1B49B9` | `0x12ECC754` | `0x061D8C08` |
| `43` | `Radio_Genre_Smooth_Jazz` | `DUAL_HASH_VERIFIED` | `0x4209C69B` | `0x78E50BEB` | `0x061D8C14` |
| `44` | `Radio_Genre_Latin` | `DUAL_HASH_VERIFIED` | `0x82396758` | `0x7582F6C4` | `0x061D8C20` |
| `45` | `Radio_Genre_Latin_Dance` | `DUAL_HASH_VERIFIED` | `0xE2D7512E` | `0x16EE238C` | `0x061D8C2C` |
| `46` | `Radio_Genre_Latin_Pop` | `DUAL_HASH_VERIFIED` | `0xDDA4991E` | `0x4847F5F1` | `0x061D8C38` |
| `47` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0xAEAE0B0F` | `0x4BFCF32C` | `0x061D8C44` |
| `48` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0x896EB522` | `0xC776B205` | `0x061D8C50` |
| `49` | `Radio_Genre_Mexican` | `DUAL_HASH_VERIFIED` | `0x2D432FA1` | `0x479D6A20` | `0x061D8C5C` |
| `50` | `Radio_Genre_Meditation` | `DUAL_HASH_VERIFIED` | `0xFE6547ED` | `0xFFD9865C` | `0x061D8C68` |
| `51` | `Radio_Genre_Metal` | `DUAL_HASH_VERIFIED` | `0x8B8B5E49` | `0x6CCED73C` | `0x061D8C74` |
| `52` | `Radio_Genre_Hair_Metal` | `DUAL_HASH_VERIFIED` | `0xFE0E93E3` | `0xF30B162C` | `0x061D8C80` |
| `53` | `Radio_Genre_Nu_Metal` | `DUAL_HASH_VERIFIED` | `0x72FE4021` | `0xA4BC681D` | `0x061D8C8C` |
| `54` | `Radio_Genre_Thrash_Metal` | `DUAL_HASH_VERIFIED` | `0x41C99DB0` | `0x66BFA64F` | `0x061D8C98` |
| `55` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0x25D5B5C3` | `0x6BA8F996` | `0x061D8CA4` |
| `56` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0x75C86B0D` | `0x79381380` | `0x061D8CB0` |
| `57` | `Radio_Genre_Pop` | `DUAL_HASH_VERIFIED` | `0xEAECC0F3` | `0x458AEA74` | `0x061D8CBC` |
| `58` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0x53FE388B` | `0x119C144A` | `0x061D8CC8` |
| `59` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0x8C62913F` | `0xCDF81E41` | `0x061D8CD4` |
| `60` | `Radio_Genre_Pop_Rnb` | `DUAL_HASH_VERIFIED` | `0xDAB80268` | `0x243BAC1F` | `0x061D8CE0` |
| `61` | `Radio_Genre_Synth_Pop` | `DUAL_HASH_VERIFIED` | `0x4253A0F1` | `0xE9A8D048` | `0x061D8CEC` |
| `62` | `Radio_Genre_Reggae` | `DUAL_HASH_VERIFIED` | `0x6136008B` | `0xEE83EB52` | `0x061D8CF8` |
| `63` | `Radio_Genre_Reggae_Classic` | `DUAL_HASH_VERIFIED` | `0x83FEB67E` | `0xFFF9D6A4` | `0x061D8D04` |
| `64` | `Radio_Genre_Reggae_Modern` | `DUAL_HASH_VERIFIED` | `0x1B1F9E31` | `0x32A58369` | `0x061D8D10` |
| `65` | `Radio_Genre_Rhythm_And_Blues` | `DUAL_HASH_VERIFIED` | `0xF5577068` | `0x28F91158` | `0x061D8D1C` |
| `66` | `Radio_Genre_Blues` | `DUAL_HASH_VERIFIED` | `0x7CEE4BB4` | `0x46F7AB2A` | `0x061D8D28` |
| `67` | `Radio_Genre_Funk` | `DUAL_HASH_VERIFIED` | `0x5E6AEF53` | `0xFFA5FEBE` | `0x061D8D34` |
| `68` | `Radio_Genre_Motown` | `DUAL_HASH_VERIFIED` | `0x4627B06F` | `0x3E163438` | `0x061D8D40` |
| `69` | `Radio_Genre_Soul` | `DUAL_HASH_VERIFIED` | `0xEF83B31C` | `0xF88E59B9` | `0x061D8D4C` |
| `70` | `Radio_Genre_Rock` | `DUAL_HASH_VERIFIED` | `0xAF640CA0` | `0x133D378B` | `0x061D8D58` |
| `71` | `Radio_Genre_Classic_Rock` | `DUAL_HASH_VERIFIED` | `0x6BB58AB6` | `0xB22640DF` | `0x061D8D64` |
| `72` | `Radio_Genre_Modern_Rock` | `DUAL_HASH_VERIFIED` | `0x30A883E3` | `0x0CFF8165` | `0x061D8D70` |
| `73` | `Radio_Genre_Punk` | `DUAL_HASH_VERIFIED` | `0xF2BC7C80` | `0x09B16CDA` | `0x061D8D7C` |
| `74` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0xF89AAAAF` | `0x5F46F360` | `0x061D8D88` |
| `75` | `Radio_Genre_Surf` | `DUAL_HASH_VERIFIED` | `0x2769A6D3` | `0xDDC9CA61` | `0x061D8D94` |
| `76` | `Radio_Genre_Talk_Radio` | `DUAL_HASH_VERIFIED` | `0xFE786C30` | `0x6FB05077` | `0x061D8DA0` |
| `77` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0xAFF7D68A` | `0x49450136` | `0x061D8DAC` |
| `78` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0x8EFFB84C` | `0xDA7E8515` | `0x061D8DB8` |

---

## 3. Binary-Verified Weapons, Attachments/Components & Ammo (`1.0.2.1`)

### 3.1 Weapon / Component / Ammo Registry Architecture

- **Hash Width:** All `WEAPON_*`, `COMPONENT_*`, `AMMO_*`, and `GROUP_*` identifiers in `1.0.2.1` are **32-bit lowercase JOAAT hashes** (`u32`).
- **Engine Registries:**
  - `CItemInfoManager` (weapons & item mods): **`.data:0x0A922F88`** (pool base `.data:0x0AB83EC0`, key at `+0x20`, type tag `byte[+0x19] == 1`).
  - `CAmmoInfoManager`: **`.data:0x0A922F80`** (lookup helper `0x01A1FCE0`; validated by `WEAPON::IS_AMMO_VALID` @ `0x04AA8FC0`).
  - `CInventoryManager`: **`.data:0x0A922BD8`** (used by `WEAPON::_CAN_WEAPON_GUID_ACCEPT_COMPONENT` @ `0x04ABBC80`).
  - `CPedInventory` ECS component: resolved via `0x004DD470` (mut) / `0x050AB0D0` (const); `CAmmoInventory` is at **`+0x190`**.
  - `CWeaponObject` ECS component: resolved via `0x0133BBD0` -> `0x04F39FD0`; components applied via `0x03B16CB0` -> `0x00534050`.
- **No Hardcoded `COMPONENT_*` / `AMMO_*` Lists in Stripped `.exe`:** Exhaustive scanning of `.rdata`, `.data`, and disassembled `.text` immediates confirms `COMPONENT_*` and `AMMO_*` catalogs live in external PSO/catalog data packs. Use `WEAPON::_GET_MODIFICATIONS_OF_WEAPON_ITEM` (`0xEA6BBD45D8A1E164`) and `WEAPON::_GET_AMMO_TYPES_FOR_WEAPON_TYPE` (`0x0333B71EC5ECD7C7`) at runtime to enumerate every valid component and ammo hash for any weapon.

### 3.2 Binary-Verified Hardcoded `WEAPON_*` Hashes (`15` Disassembly-Proven `.text` Immediates)

| Weapon Name | JOAAT32 | `.text` Imm Hits | Example Instruction RVA | Enclosing Func | Disassembly Proof | `.rdata` RVAs |
| :--- | :--- | ---: | :--- | :--- | :--- | :--- |
| `WEAPON_UNARMED` | `0xA2719263` | 11 | `0x00C171B5` | `0x00C170C0` | `cmp eax, 0xa2719263` | `0x0616F718` |
| `WEAPON_MELEE_KNIFE` | `0xDB21AC8C` | 1 | `0x0468293E` | `0x046827F0` | `mov edx, 0xdb21ac8c` | — |
| `WEAPON_FIREEXTINGUISHER` | `0x060EC506` | 2 | `0x00A390AF` | `0x00A38ED0` | `cmp dword ptr [r12 + 0x20], 0x60ec506` | — |
| `WEAPON_PETROLCAN` | `0x34A67B97` | 2 | `0x03AFF35C` | `0x03AFF220` | `mov edx, 0x34a67b97` | — |
| `WEAPON_MINIGUN` | `0x42BF8A85` | 1 | `0x0251F97C` | `0x0251F450` | `cmp esi, 0x42bf8a85` | — |
| `WEAPON_SNOWBALL` | `0x0787F0BB` | 3 | `0x01AC167A` | `0x01AC1460` | `cmp ebp, 0x787f0bb` | — |
| `WEAPON_THROWN_POISONBOTTLE` | `0xDD8E0D05` | 1 | `0x01C06CA0` | `0x01C06840` | `cmp dword ptr [rbx], 0xdd8e0d05` | — |
| `WEAPON_BLEEDING` | `0x8B7333FB` | 1 | `0x00D1C4A8` | `0x00D1C240` | `cmp ebp, 0x8b7333fb` | — |
| `WEAPON_DROWNING` | `0xFF58C4FB` | 1 | `0x00D1C5E7` | `0x00D1C240` | `cmp ebp, 0xff58c4fb` | — |
| `WEAPON_DROWNING_IN_VEHICLE` | `0x736F5990` | 1 | `0x00D1C5F3` | `0x00D1C240` | `cmp ebp, 0x736f5990` | — |
| `WEAPON_EXHAUSTION` | `0x364A29EC` | 2 | `0x0184C302` | `0x0184BAB0` | `cmp eax, 0x364a29ec` | — |
| `WEAPON_FALL` | `0xCDC174B0` | 1 | `0x00D1C4EC` | `0x00D1C240` | `cmp ebp, 0xcdc174b0` | — |
| `WEAPON_FIRE` | `0xDF8E89EB` | 1 | `0x00D1C5DB` | `0x00D1C240` | `cmp ebp, 0xdf8e89eb` | — |
| `WEAPON_RAMMED_BY_CAR` | `0x07FC7D7A` | 1 | `0x00D1C4B4` | `0x00D1C240` | `cmp ebp, 0x7fc7d7a` | — |
| `WEAPON_RUN_OVER_BY_CAR` | `0xA36D413E` | 1 | `0x0332AAAA` | `0x0332A8F0` | `cmp dword ptr [r14 + 0x20], 0xa36d413e` | — |

### 3.3 Binary-Verified Hardcoded `GROUP_*` Weapon Group Hashes (`14` Proven, Switch @ `0x0049F170`)

| Group Name | JOAAT32 | Switch Index (`0x0049F170`) | `.text` Imm Hits | Example Instruction RVA | Disassembly Proof | `.rdata` RVAs |
| :--- | :--- | ---: | ---: | :--- | :--- | :--- |
| `GROUP_MG` | `0x451B04BC` | `0` | 3 | `0x0049F1E6` | `cmp ecx, 0x451b04bc` | — |
| `GROUP_PISTOL` | `0x18D5FA97` | `1` | 9 | `0x0049F194` | `cmp ecx, 0x18d5fa97` | `0x066CEA3C` |
| `GROUP_REPEATER` | `0xDC8FB3E9` | `2` | 2 | `0x0049F1CD` | `cmp ecx, 0xdc8fb3e9` | — |
| `GROUP_REVOLVER` | `0xBE5B8969` | `3` | 8 | `0x0049F207` | `cmp ecx, 0xbe5b8969` | `0x066CEA38` |
| `GROUP_RIFLE` | `0x39D5C192` | `4` | 11 | `0x0049F1DE` | `cmp ecx, 0x39d5c192` | — |
| `GROUP_SHOTGUN` | `0x33431399` | `5` | 15 | `0x00194D41` | `cmp eax, 0x33431399` | `0x06720F10` |
| `GROUP_SMG` | `0xC6E9A5C5` | `6` | 5 | `0x0049F1BD` | `cmp ecx, 0xc6e9a5c5` | — |
| `GROUP_SNIPER` | `0xB7BBD827` | `7` | 21 | `0x000B2D42` | `cmp dword ptr [rcx + 0x2c], 0xb7bbd827` | — |
| `GROUP_MELEE` | `0xD49321D4` | `8` | 4 | `0x0049F1C5` | `cmp ecx, 0xd49321d4` | — |
| `GROUP_THROWN` | `0x5C4C5883` | `10` | 4 | `0x0049F1EE` | `cmp ecx, 0x5c4c5883` | `0x066CEA40` |
| `GROUP_HEAVY` | `0xA27A4F9F` | — | 4 | `0x00194D3A` | `cmp eax, 0xa27a4f9f` | — |
| `GROUP_LAUNCHER` | `0x992827F7` | — | 8 | `0x00194D33` | `cmp eax, 0x992827f7` | — |
| `GROUP_STUNGUN` | `0x29268262` | — | 2 | `0x026BCD07` | `cmp dword ptr [rax + 0x2c], 0x29268262` | — |
| `GROUP_UNARMED` | `0xA00FC1E4` | — | 4 | `0x015B9AFC` | `cmp ebx, 0xa00fc1e4` | `0x06722C90` |

*(Note: Switch index `9` in `0x0049F170` compares against `0xDCE4BB7D`, currently uncracked `BINARY_HASH_ONLY`.)*

### 3.4 Binary-Verified Weapon `parEnumData` Tables (`eWeaponAttachPoint`, `eDamageType`, `eFireType`)

#### `eWeaponAttachPoint` (`parEnumData` @ `0x06DED5F0`, table @ `0x063953D0`, `21` entries)

| Index | Value | Name | Verification | Case-Sensitive JOAAT32 | Entry RVA |
| ---: | ---: | :--- | :--- | :--- | :--- |
| `0` | `-1` | `WEAPON_ATTACH_POINT_INVALID` | `CS_HASH_VERIFIED` | `0x9ACBE8A0` | `0x063953D0` |
| `1` | `0` | `WEAPON_ATTACH_POINT_HAND_PRIMARY` | `CS_HASH_VERIFIED` | `0x7D2A64F4` | `0x063953DC` |
| `2` | `1` | `WEAPON_ATTACH_POINT_HAND_SECONDARY` | `CS_HASH_VERIFIED` | `0xC1120329` | `0x063953E8` |
| `3` | `2` | `WEAPON_ATTACH_POINT_PISTOL_R` | `CS_HASH_VERIFIED` | `0x6C9CE41A` | `0x063953F4` |
| `4` | `2` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0xDE667595` | `0x06395400` |
| `5` | `3` | `WEAPON_ATTACH_POINT_PISTOL_L` | `CS_HASH_VERIFIED` | `0xC43A9394` | `0x0639540C` |
| `6` | `4` | `WEAPON_ATTACH_POINT_KNIFE` | `CS_HASH_VERIFIED` | `0xA30CEB03` | `0x06395418` |
| `7` | `5` | `WEAPON_ATTACH_POINT_LASSO` | `CS_HASH_VERIFIED` | `0x7F8C5936` | `0x06395424` |
| `8` | `6` | `WEAPON_ATTACH_POINT_THROWER` | `CS_HASH_VERIFIED` | `0xD771BCA9` | `0x06395430` |
| `9` | `7` | `WEAPON_ATTACH_POINT_BOW` | `CS_HASH_VERIFIED` | `0x1F362A02` | `0x0639543C` |
| `10` | `8` | `WEAPON_ATTACH_POINT_BOW_ALTERNATE` | `CS_HASH_VERIFIED` | `0xC6DAB7DB` | `0x06395448` |
| `11` | `9` | `WEAPON_ATTACH_POINT_RIFLE` | `CS_HASH_VERIFIED` | `0xE5943420` | `0x06395454` |
| `12` | `10` | `WEAPON_ATTACH_POINT_RIFLE_ALTERNATE` | `CS_HASH_VERIFIED` | `0xB296625D` | `0x06395460` |
| `13` | `11` | `WEAPON_ATTACH_POINT_LANTERN` | `CS_HASH_VERIFIED` | `0x7BAF0A70` | `0x0639546C` |
| `14` | `12` | `WEAPON_ATTACH_POINT_MELEE` | `CS_HASH_VERIFIED` | `0xEF133C2A` | `0x06395478` |
| `15` | `13` | `WEAPON_ATTACH_POINT_WAISTBAND` | `CS_HASH_VERIFIED` | `0xD9D8CD1B` | `0x06395484` |
| `16` | `14` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0xE3ACA1D9` | `0x06395490` |
| `17` | `15` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0x1EA03AA8` | `0x0639549C` |
| `18` | `16` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0xE0F33AF0` | `0x063954A8` |
| `19` | `17` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0x89D101CB` | `0x063954B4` |
| `20` | `18` | `MAX_WEAPON_ATTACH_POINTS` | `CS_HASH_VERIFIED` | `0xB71C312C` | `0x063954C0` |

#### `eDamageType` (`parEnumData` @ `0x06D9E3E0`, table @ `0x061FA7B0`, `19` entries)

| Index | Value | Name | Verification | Case-Sensitive JOAAT32 | Entry RVA |
| ---: | ---: | :--- | :--- | :--- | :--- |
| `0` | `0` | `UNKNOWN` | `CS_HASH_VERIFIED` | `0xA421F17E` | `0x061FA7B0` |
| `1` | `1` | `NONE` | `CS_HASH_VERIFIED` | `0xCBB56BF2` | `0x061FA7BC` |
| `2` | `2` | `MELEE` | `CS_HASH_VERIFIED` | `0xFBBC2EBC` | `0x061FA7C8` |
| `3` | `3` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0x81043E8E` | `0x061FA7D4` |
| `4` | `4` | `BULLET` | `CS_HASH_VERIFIED` | `0x0A8AE350` | `0x061FA7E0` |
| `5` | `5` | `BULLET_RUBBER` | `CS_HASH_VERIFIED` | `0xC5403EC0` | `0x061FA7EC` |
| `6` | `6` | `ARROW` | `CS_HASH_VERIFIED` | `0x992622CA` | `0x061FA7F8` |
| `7` | `7` | `EXPLOSIVE` | `CS_HASH_VERIFIED` | `0xA4D24E6E` | `0x061FA804` |
| `8` | `8` | `FIRE` | `CS_HASH_VERIFIED` | `0x1147345D` | `0x061FA810` |
| `9` | `9` | `COLLISION` | `CS_HASH_VERIFIED` | `0xA869C908` | `0x061FA81C` |
| `10` | `10` | `FALL` | `CS_HASH_VERIFIED` | `0x21354626` | `0x061FA828` |
| `11` | `11` | `DROWN` | `CS_HASH_VERIFIED` | `0xCAE075C0` | `0x061FA834` |
| `12` | `12` | `ELECTRIC` | `CS_HASH_VERIFIED` | `0x578009E3` | `0x061FA840` |
| `13` | `13` | `BARBED_WIRE` | `CS_HASH_VERIFIED` | `0x5590F3E0` | `0x061FA84C` |
| `14` | `14` | `FIRE_EXTINGUISHER` | `CS_HASH_VERIFIED` | `0x488C9DBA` | `0x061FA858` |
| `15` | `15` | `SMOKE` | `CS_HASH_VERIFIED` | `0x6317B786` | `0x061FA864` |
| `16` | `16` | `WATER_CANNON` | `CS_HASH_VERIFIED` | `0xCD379715` | `0x061FA870` |
| `17` | `17` | `<UNCRACKED>` | `BINARY_HASH_ONLY` | `0xD10788C7` | `0x061FA87C` |
| `18` | `18` | `POISON` | `CS_HASH_VERIFIED` | `0xD6339CD2` | `0x061FA888` |

#### `eFireType` (`parEnumData` @ `0x06B0D208`, table @ `0x061FA8A0`, `5` entries)

| Index | Value | Name | Verification | Case-Sensitive JOAAT32 | Entry RVA |
| ---: | ---: | :--- | :--- | :--- | :--- |
| `0` | `0` | `FIRE_TYPE_NONE` | `CS_HASH_VERIFIED` | `0xEFD5C3C6` | `0x061FA8A0` |
| `1` | `1` | `FIRE_TYPE_MELEE` | `CS_HASH_VERIFIED` | `0xBAE51864` | `0x061FA8AC` |
| `2` | `2` | `FIRE_TYPE_BULLET` | `CS_HASH_VERIFIED` | `0x531FE434` | `0x061FA8B8` |
| `3` | `3` | `FIRE_TYPE_PROJECTILE` | `CS_HASH_VERIFIED` | `0x3BEA5540` | `0x061FA8C4` |
| `4` | `4` | `FIRE_TYPE_VOLUMETRIC_PARTICLE` | `CS_HASH_VERIFIED` | `0x55A72643` | `0x061FA8D0` |

### 3.5 Disassembly-Verified `WEAPON::` Component, Ammo & Equip Natives (`1.0.2.1`)

| Native | Hash | Stub RVA | Impl RVA | Exact Script Cells | Return | Notes |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `WEAPON::_ADD_WEAPON_OBJECT_COMPONENTS` | `0x7EB4D8252084C7E1` | `0x04A7E7C0` | `0x04ABDAB0` | 3 cells (0x18B): +0x00 Object weaponObj (16B handle), +0x10 ScriptArray* componentHashArray (count@+0x08, stride@+0x10, u32 hashes@+0x28) | `BOOL` | Resolves CObject (0x0133BBD0) -> CWeaponObject (0x04F39FD0), loops u32 component hashes via 0x02551070 and applies via 0x03B16CB0 -> 0x00534050. |
| `WEAPON::_REMOVE_WEAPON_OBJECT_COMPONENT` | `0x097C22FBD51D88D4` | `0x04A8D440` | `0x04AA4F10` | 3 cells (0x18B): +0x00 Object weaponObj (16B handle), +0x10 u32 componentHash (JOAAT32) | `BOOL` | Removes a single u32 JOAAT32 component hash from a CWeaponObject via 0x02551150 -> 0x03B16CB0. |
| `WEAPON::_REMOVE_WEAPON_OBJECT_COMPONENTS` | `0x6F96CA1470CDD36D` | `0x04A8D4A0` | `0x04AA4E60` | 3 cells (0x18B): +0x00 Object weaponObj (16B handle), +0x10 ScriptArray* componentHashArray | `BOOL` | Batch-removes an array of u32 JOAAT32 component hashes from a CWeaponObject. |
| `WEAPON::_CAN_WEAPON_GUID_ACCEPT_COMPONENT` | `0xD7FA81D97726E299` | `0x04A7F750` | `0x04ABBC80` | 3 cells (0x18B): +0x00 i32 inventoryId, +0x08 Guid* weaponGuid, +0x10 u32 componentHash (JOAAT32) | `BOOL` | Queries CInventoryManager (0x0A922BD8) via 0x00B44D50 -> 0x00C59A70 -> 0x02EE4050 to check component compatibility for an inventory weapon GUID. |
| `WEAPON::_GET_MODIFICATIONS_OF_WEAPON_ITEM` | `0xEA6BBD45D8A1E164` | `0x04A847F0` | `0x04AAF690` | 2 cells (0x10B): +0x00 u32 weaponItemHash (JOAAT32), +0x08 ScriptArray** outModHashesPtr | `BOOL` | Binary-searches CItemInfoManager (0x0A922F88, pool base 0x0AB83EC0) by u32 weaponItemHash and populates ScriptArray with all valid u32 JOAAT32 component/modification hashes at runtime! |
| `WEAPON::_IS_WEAPON_MOD_ON_WEAPON_OBJECT` | `0x0BBE7D0D80981DB3` | `0x04A8B2B0` | `0x04AA68C0` | 3 cells (0x18B): +0x00 Object weaponObj (16B handle), +0x10 u32 componentHash (JOAAT32) | `BOOL` | Returns true if componentHash is currently attached to weaponObj. |
| `WEAPON::_IS_FLASHLIGHT_ON_WEAPON_OBJECT` | `0x0EDAF24C4F42011D` | `0x04A88E90` | `0x04AA8610` | 2 cells (0x10B): +0x00 Object weaponObj (16B handle) | `BOOL` | Returns true if weaponObj's flashlight attachment is turned on. |
| `WEAPON::_SET_FLASHLIGHT_ON_WEAPON_OBJECT` | `0xF293FF178DF6CD4B` | `0x04A8F6D0` | `0x04AA2170` | 3 cells (0x18B): +0x00 Object weaponObj (16B handle), +0x10 BOOL toggle | `void` | Toggles flashlight on a CWeaponObject. |
| `WEAPON::IS_FLASH_LIGHT_ON` | `0x338BA50A44ED0EE7` | `0x04A88E10` | `0x04AA8680` | 2 cells (0x10B): +0x00 Ped ped (16B handle) | `BOOL` | Checks whether the ped's currently equipped weapon flashlight is active. |
| `WEAPON::_IS_PED_CURRENT_WEAPON_SILENCED` | `0x272EFAD142263DCA` | `0x04A89310` | `0x04AA7F40` | 2 cells (0x10B): +0x00 Ped ped (16B handle) | `BOOL` | Checks whether the ped's currently equipped weapon has a suppressor/silencer attached. |
| `WEAPON::SET_PED_AMMO_BY_TYPE` | `0xEE189281A02E1E0F` | `0x04A90910` | `0x05BEBE90` | 5 cells (0x28B): +0x00 Ped ped (16B handle), +0x10 u32 ammoHash (JOAAT32), +0x18 i32 amount, +0x20 u32 addReasonHash | `void` | Replaces GTA V SET_PED_AMMO. Validates ammoHash in CAmmoInfoManager (0x0A922F80) via 0x01A1FCE0, then updates CPedInventory+0x190 via 0x01DE4920. |
| `WEAPON::GET_PED_AMMO_BY_TYPE` | `0xAA86B93EC62DDFCE` | `0x04A84F50` | `0x05E8BEC0` | 3 cells (0x18B): +0x00 Ped ped (16B handle), +0x10 u32 ammoHash (JOAAT32) | `i32` | Replaces GTA V GET_AMMO_IN_PED_WEAPON. Validates ammoHash in 0x0A922F80 and reads CPedInventory+0x190 via 0x00D15860. |
| `WEAPON::GET_PED_AMMO_TYPE_FROM_WEAPON` | `0xCD94608B80152C74` | `0x04A84FB0` | `0x05A8C8D0` | 3 cells (0x18B): +0x00 Ped ped (16B handle), +0x10 u32 weaponHash (JOAAT32) | `u32 (JOAAT32 ammoHash)` | Returns active u32 JOAAT32 ammo type hash currently selected for weaponHash on ped. |
| `WEAPON::_GET_AMMO_COUNT_FOR_PED_WEAPON_GUID` | `0xDE0AE69BB7DC0EC5` | `0x04A81C40` | `0x012E8440` | 3 cells (0x18B): +0x00 Ped ped (16B handle), +0x10 Guid* weaponGuid | `i32` | Returns reserve ammo count for a specific ped weapon inventory GUID. |
| `WEAPON::GET_AMMO_IN_CLIP_BY_INVENTORY_UID` | `0x767F0AE99870FF7A` | `0x04A81CC0` | `0x04AB5220` | 4 cells (0x20B): +0x00 Ped ped (16B handle), +0x10 i32* outClipAmmo, +0x18 Guid* weaponGuid | `BOOL` | Reads current magazine/clip ammo count for a weapon inventory GUID. |
| `WEAPON::SET_AMMO_IN_CLIP` | `0x29A34B68232D56CB` | `0x04A8E1C0` | `0x04AA3F50` | 4 cells (0x20B): +0x00 Ped ped (16B handle), +0x10 Guid* weaponGuid (8B ptr), +0x18 i32 ammoCount | `BOOL` | CRITICAL ABI CHANGE vs GTA V: arg2 (+0x10) is a 64-bit Guid* pointer (mov rbx, qword ptr [rax + 0x10]), NOT a u32 weaponHash! |
| `WEAPON::_SET_AMMO_TYPE_FOR_PED_WEAPON` | `0xADC7CC1D3363BC6C` | `0x04A8E2C0` | `0x04AA3CB0` | 4 cells (0x20B): +0x00 Ped ped (16B handle), +0x10 u32 weaponHash (JOAAT32), +0x18 u32 ammoHash (JOAAT32) | `void` | Looks up CWeaponInfo (0x011FFE60), finds ammoHash index in weapon's supported ammo list (0x032EFAA0), switches active ammo via 0x04AA3D30. |
| `WEAPON::_SET_AMMO_TYPE_FOR_PED_WEAPON_OBJECT` | `0x1EEE791FC7DFAD5E` | `0x04A8E250` | `0x04AA3E00` | 5 cells (0x28B): +0x00 Ped ped (16B handle), +0x10 Object weaponObj (16B handle), +0x20 u32 ammoHash (JOAAT32) | `void` | Switches ammo type on a ped's specific weapon object. |
| `WEAPON::_REFILL_AMMO_IN_CURRENT_PED_WEAPON` | `0x543FAA0BF5D54848` | `0x04A8CA20` | `0x04AA5560` | 2 cells (0x10B): +0x00 Ped ped (16B handle) | `BOOL` | Refills ammo in ped's currently equipped weapon. |
| `WEAPON::_REMOVE_ALL_PED_AMMO` | `0x14344DEBE47C3F21` | `0x04A8CD80` | `0x04AA54E0` | 2 cells (0x10B): +0x00 Ped ped (16B handle) | `void` | Clears all reserve ammo from ped's inventory. |
| `WEAPON::SET_PED_INFINITE_AMMO` | `0x293DE5FCF74F740B` | `0x04A90B70` | `0x04AA08E0` | 4 cells (0x20B): +0x00 Ped ped (16B handle), +0x10 BOOL toggle, +0x18 u32 weaponOrAmmoHash (JOAAT32) | `void` | Toggles infinite reserve ammo for a specific weapon/ammo hash on CPedInventory+0x190. |
| `WEAPON::_SET_PED_INFINITE_AMMO_ALL` | `0xB97496400434A90C` | `0x04A90BD0` | `0x04AA0880` | 3 cells (0x18B): +0x00 Ped ped (16B handle), +0x10 BOOL toggle | `void` | Toggles infinite reserve ammo for ALL weapons on ped via 0x01DB4130(CPedInventory+0x190, toggle). |
| `WEAPON::_SET_PED_INFINITE_AMMO_CLIP` | `0x494358BE0455E1F9` | `0x04A90C30` | `0x04AA0800` | 3 cells (0x18B): +0x00 Ped ped (16B handle), +0x10 BOOL toggle | `void` | Toggles bottomless clip via 0x02EE5150(CPedInventory+0x190, toggle) AND sets bit 11 (0x800) at CPedWeaponComponent+0x15D4. |
| `WEAPON::IS_AMMO_VALID` | `0xA2E21E7BB392A436` | `0x04A886A0` | `0x04AA8FC0` | 1 cell (0x08B): +0x00 u32 ammoHash (JOAAT32) | `BOOL` | Binary-searches CAmmoInfoManager (0x0A922F80) and tests byte[+0x19]==1 && ((byte[info->0x10+0x20] & 2) != 0). |
| `WEAPON::GET_MAX_AMMO` | `0x85DF36CC23E9EDD3` | `0x04A842E0` | `0x0149E3F0` | 4 cells (0x20B): +0x00 Ped ped (16B handle), +0x10 i32* outMaxAmmo, +0x18 u32 weaponHash (JOAAT32) | `BOOL` | Note parameter order: (ped, &outMaxAmmo, weaponHash) -> BOOL. |
| `WEAPON::GET_MAX_AMMO_BY_TYPE` | `0x8CB2BC12796D1755` | `0x04A84070` | `0x04AB12B0` | 4 cells (0x20B): +0x00 Ped ped (16B handle), +0x10 i32* outMaxAmmo, +0x18 u32 ammoHash (JOAAT32) | `BOOL` | Note parameter order: (ped, &outMaxAmmo, ammoHash) -> BOOL. |
| `WEAPON::GET_MAX_AMMO_IN_CLIP` | `0x15769D055C723003` | `0x04A84280` | `0x05E8BF40` | 3 cells (0x18B): +0x00 Ped ped (16B handle), +0x10 u32 weaponHash (JOAAT32) | `i32` | Returns max magazine capacity for weaponHash on ped. |
| `WEAPON::_GET_MAX_AMMO_IN_CLIP_WITH_COMPONENTS` | `0xFE41ADD8B7FECF66` | `0x04A84220` | `0x04AB0DB0` | 2 cells (0x10B): +0x00 u32 weaponHash (JOAAT32), +0x08 ScriptArray* componentHashes | `i32` | Computes max magazine capacity taking extended-mag component hashes into account. |
| `WEAPON::_GET_DEFAULT_AMMO_TYPE_FOR_WEAPON` | `0x70CEED7D1368EFE5` | `0x04A82C20` | `0x04AB2EC0` | 1 cell (0x08B): +0x00 u32 weaponHash (JOAAT32) | `u32 (JOAAT32 ammoHash)` | Resolves weaponHash via 0x00081790 and returns default ammo JOAAT32 hash. |
| `WEAPON::_GET_AMMO_TYPES_FOR_WEAPON_TYPE` | `0x0333B71EC5ECD7C7` | `0x04A81E10` | `0x04AB4650` | 2 cells (0x10B): +0x00 u32 weaponHash (JOAAT32), +0x08 ScriptArray** outAmmoHashesPtr | `BOOL` | Enumerates all supported u32 JOAAT32 ammo hashes for weaponHash at runtime! |
| `WEAPON::GET_CURRENT_PED_WEAPON` | `0x465FE2ABC5781BB4` | `0x04A82950` | `0x0213CCD0` | 5 cells (0x28B): +0x00 Ped ped (16B handle), +0x10 u32* outWeaponHash, +0x18 i32 attachPoint (eWeaponAttachPoint), +0x20 BOOL unusedOrFlag | `BOOL` | Writes active u32 JOAAT32 weaponHash at attachPoint (0 = HAND_PRIMARY) into outWeaponHash. |
| `WEAPON::SET_CURRENT_PED_WEAPON` | `0xAB6883F352096D4D` | `0x04A8ECA0` | `0x04AA2E50` | 8 cells (0x40B): +0x00 Ped ped (16B handle), +0x10 u32 weaponHash, +0x18 BOOL equipNow, +0x20 i32 attachPoint, +0x28 BOOL p4, +0x30 BOOL p5, +0x38 i32 p6 | `void` | Equips weaponHash on ped at attachPoint. |
| `WEAPON::_GET_CURRENT_PED_WEAPON_GUID` | `0xC498B5E24B6DE1D7` | `0x04A828E0` | `0x05E8C0F0` | 3 cells (0x18B): +0x00 Ped ped (16B handle), +0x10 Guid* outWeaponGuid | `BOOL` | Retrieves inventory GUID of ped's currently equipped weapon (needed for SET_AMMO_IN_CLIP and component GUID APIs). |
| `WEAPON::_GIVE_WEAPON_TO_PED_WITH_OPTIONS` | `0xF6B90B9A3B4F8493` | `0x04A87F20` | `0x0192CE10` | 10 cells (0x50B): +0x00 Ped ped (16B handle), +0x10..+0x3F 48B weapon options struct (copied via 2x vmovups ymm), +0x40 Guid* outGuid, +0x48 i32 flags | `BOOL` | Primary 1.0.2.1 weapon-grant native (classic GIVE_WEAPON_TO_PED does not exist in 1.0.2.1). |
| `WEAPON::GIVE_LOADOUT_TO_PED` | `0xCAC8B3FE410DB19E` | `0x04A87E00` | `0x04AA9650` | 6 cells (0x30B): +0x00 Ped ped (16B handle), +0x10 u32 loadoutHash, +0x18 BOOL equipNow, +0x20 void* p3, +0x28 i32 p4 | `BOOL` | Grants a predefined weapon loadout hash to ped. |
| `WEAPON::HAS_PED_GOT_WEAPON` | `0x770BD74372134FD0` | `0x04A881D0` | `0x01AEE780` | 5 cells (0x28B): +0x00 Ped ped (16B handle), +0x10 u32 weaponHash, +0x18 i32 attachPointOrFlags, +0x20 BOOL p3 | `BOOL` | Returns true if ped owns weaponHash. |
| `WEAPON::GET_PED_WEAPON_GUID_AT_ATTACH_POINT` | `0xA71ADD9A96D61DDE` | `0x04A853E0` | `0x01079670` | 5 cells (0x28B): +0x00 Ped ped (16B handle), +0x10 Guid* outGuid, +0x18 i32 attachPoint (eWeaponAttachPoint), +0x20 i32 p3 | `BOOL` | Retrieves weapon inventory GUID mounted at an eWeaponAttachPoint slot (0..17). |
