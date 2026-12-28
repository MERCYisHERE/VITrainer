# GTA VI Xbox Series 1.0.2.1 — Deep Static RE Asset, Ped, Vehicle & Map Catalog

Direct static reverse-engineering catalog verified against `game_scarlett_master.exe` (Xbox Series `1.0.2.1`, PE64 `ImageBase=0x140000000`, `SizeOfImage=0x0B06D000`, `TimeDateStamp=0x6AF783D4`) and `profiles/natives.1.0.2.1.json`.

## Executive Summary

- **64-bit Model Hash Algorithm Verified (`0x144F66DE0`):** Case-insensitive `MurmurHash3_x64_128` (seed `0`, lookup table `0x1465B23B0` mapping `A-Z -> a-z` and `\ -> /`, returning low 64 bits `(fmix64(h1) + fmix64(h2)) & 0xFFFFFFFFFFFFFFFF`). Dispatched via `0x144F66800` with namespace `ecx = 5`. Verified with `0 / 329` hash mismatches.
- **Ped Models & Model Swap / Spawning Audit:**
  - Confirmed GTA VI `1.0.2.1` protagonists (`player_jason` = `0xC0000003` / `0x072B3FF4`, `player_lucia` = `0xC0000002` / `0xD058819F`) and hardcoded wildlife models (`a_c_alligator_01` MM3-64 `0xE16499EB1B7A6734`, `a_c_sharktiger` JOAAT `0x06C3F072`).
  - **Flagged INVALID GTA V Leftovers:** `player_zero`, `player_one`, `player_two`, `player_three` at `.rdata:0x0615EE00..0x0615EE18` belong exclusively to legacy `audSpeech` audio-slot checks (`0x1425A55C0` / `0x140AD6C00`) and MUST NOT be used for GTA VI ped spawning. Prior `a_m_y_skater_01` raw-byte JOAAT match at `.text:0x0480758B` is refuted as `ja` + VEX opcode bytes (`77 66 C4 C1`).
  - **CRITICAL `SET_PLAYER_MODEL` Discovery:** `PLAYER::SET_PLAYER_MODEL` (`0x895CEAF912BFC7FF` @ `0x044FCDC0`, impl `0x14451BDA0`) writes into a 16-slot ring buffer at `0x146D31698..0x146D31820` that has **zero consumers in `game_scarlett_master.exe`**. Real player swaps in `1.0.2.1` use `PLAYER::CHANGE_PLAYER_PED` (`0xF4F8302A9720DDC6`), `PLAYER::_CHANGE_PLAYER_TO_PED` (`0x0AB768C90340657C`), or `PLAYER::_CHANGE_PLAYER_PERSCHAR_ASYNC` (`0xA0A1CFBB9A79C349`).
  - **`PED::_CREATE_PED_OUTFIT` (`0xC3A8018F37C83A00` @ `0x04BC8DC0`):** Full 13-cell (`0x68`-byte) ABI, packed 16-byte `Vector3`, **RADIANS** heading (`[-pi, +pi]`), ignored `+0x30` slot, 12-byte outfit struct, `scrThread` TLS requirement, and `u64` async handle return documented.
- **Complete Verified Vehicle Catalog (`1.0.2.1`):** **329** categorized vehicles (**86** directly confirmed inside `game_scarlett_master.exe` via `.text` `movabs` 64-bit hashes, `.rdata` 64-bit constants, or `.rdata` ASCII strings hashed via `0x144F66800(5, ...)`), plus **5** legacy/extra `.text`-only vehicle hashes (`comet`, `fbi`, `hydra`, `insurgent`, `insurgent2`).
- **`VEHICLE::` Customization Natives (`1.0.2.1`):** All **1,042** natives in the `VEHICLE` TU (`0x04A7E000..0x04A98000`) are named (`0` unnamed), proving **32** classic GTA V integer customization natives (paint RGB, mod slots, neon, xenon, plate text, window tint setter, livery, extra setter) are genuinely removed and replaced by the **57** disassembled shop-item / lighting / dirt / siren / tyre / nitrous natives documented below.
- **Verified Leonida Map Bounds & Coordinates (`1.0.2.1`):** Zero plain-text debug warp tables exist in the stripped `master` binary; **3** hard-proven world bounding sets (including the playable Leonida XY clamp `X ∈ [-10156, +4712]`, `Y ∈ [-8574, +10742]`, `14.87 × 19.32 km`) and **20** binary-proven `.rdata`/`.text` Leonida 3D coordinates/volumes are cataloged with exact RVAs and x64 proof.

Machine-readable companion file: [scarlett-1.0.2.1-assets.json](scarlett-1.0.2.1-assets.json).

---

## 1. Verified Ped Models, Protagonists & Spawning ABI (`1.0.2.1`)

### 1.1 Valid GTA VI `1.0.2.1` Ped Models & Protagonist Identifiers

| Name | Role | 64-bit MurmurHash3 (`0x144F66DE0`) | 32-bit JOAAT | Binary Proof (`game_scarlett_master.exe`) |
| :--- | :--- | :--- | :--- | :--- |
| `player_jason` | `protagonist_identifier` | `0xB7431D4F0C0A634F` | `0x072B3FF4` | 0x140A28898: cmp edi, 0xC0000003; mov ecx, 0x072B3FF4 (joaat32('player_jason')). Companion ASCII 'Jason' at .rdata:0x0677ED64 hashed via 0x144FC2180 in 0x142851DF0 / 0x142851E60 and compared as 0x257E5BAC at 0x14052EB34. |
| `player_lucia` | `protagonist_identifier` | `0xA6B910D64A400959` | `0xD058819F` | 0x140A288AA: cmp edi, 0xC0000002; mov edi, 0xD058819F (joaat32('player_lucia')). Companion ASCII 'Lucia' at .rdata:0x06785EB9 hashed via 0x144FC2180 in 0x142851E29 / 0x142851EA5 and compared as 0x2FE5AF54 at 0x14052EB42. |
| `a_c_alligator_01` | `wildlife_ped_model` | `0xE16499EB1B7A6734` | `0x8F361781` | 0x145B1D3E0: movabs rdx, 0xE16499EB1B7A6734; call 0x141293BE0 (PSO 'initHashValue' 64-bit model hash default). |
| `a_c_sharktiger` | `wildlife_ped_model` | `0xD5F0871D393437EF` | `0x06C3F072` | 0x1459C54EC and 0x145DA1A90: mov edx, 0x06C3F072; call 0x141293BE0 (PSO 'initHashValue' 32-bit JOAAT default). |

### 1.2 Flagged INVALID GTA V Leftovers & Refuted False Positives

| Name | Status | 64-bit MurmurHash3 | Binary Proof & Reason Flagged INVALID |
| :--- | :--- | :--- | :--- |
| `player_zero` | **INVALID_GTAV_LEFTOVER** | `0xC2EF4E3028B7EF11` | .rdata:0x0615EE00 copied to 0x1499FC740 by audSpeech init (0x1425A55C0, strings 'SpeechAnimal'/'SpeechScanner'/'SpeechSFX') and checked at 0x140AD6C61 for legacy GTA V player slot 1; 128-bit pair also at .rdata:0x061D7360. Do NOT use for GTA VI 1.0.2.1 spawning. |
| `player_one` | **INVALID_GTAV_LEFTOVER** | `0x0D55AC9A19F4487A` | .rdata:0x0615EE08 -> 0x1499FC748 (audSpeech slot 2 check @ 0x140AD6C74); 128-bit pair @ .rdata:0x061D7370. Legacy GTA V leftover. |
| `player_two` | **INVALID_GTAV_LEFTOVER** | `0x86537EC76F8A2C28` | .rdata:0x0615EE10 -> 0x1499FC750 (audSpeech slot 3 check @ 0x140AD6C87); 128-bit pair @ .rdata:0x061D7380. Legacy GTA V leftover. |
| `player_three` | **INVALID_GTAV_LEFTOVER** | `0xB0B9B0861AB8A109` | .rdata:0x0615EE18 -> 0x1499FC758 (audSpeech slot 4 check @ 0x140AD6C9A). Legacy GTA V/RDR2 leftover. |
| `a_m_y_skater_01` | **FALSE_POSITIVE_OPCODE_BYTES** | `0x4BEC7AD8E68C98D3` | Prior raw-byte JOAAT hit at .text:0x0480758B (0xC1C46677) disassembles to 'ja +0x66; vucomiss xmm4, xmm14' (opcode bytes 77 66 C4 C1). NOT a ped model reference. |

### 1.3 `PLAYER::SET_PLAYER_MODEL` (`0x895CEAF912BFC7FF`) — Write-Only Dead Queue Finding

- **Stub RVA:** `0x044FCDC0` | **Impl VA:** `0x14451BDA0`
- **Exact 1.0.2.1 Script Cells (`3` cells, `0x18` bytes):**
  - `+0x00` (`u8` / `i32`): `playerIndex` (`mov cl, byte ptr [rax]`)
  - `+0x08` (`u64`): `modelHash` (full 64-bit `MurmurHash3_x64_128`, `mov rdx, qword ptr [rax + 8]`)
  - `+0x10` (`BOOL`): `flag` (`cmp dword ptr [rax + 0x10], 0; setne r8b`)
  - **Return:** `void`
- **Internal Ring Buffer (`0x146D31698`, 16 entries × `0x18` bytes):**
  - `+0x00`: `u8 playerIndex`, `+0x04`: `u32 pedSlot` (hardcoded `0x1FFFF`), `+0x08`: `u64 modelHash`, `+0x10`: `u8 flag`
  - Control words: `writeIdx` @ `0x146D31818`, `readIdx` @ `0x146D3181C`, `count` @ `0x146D31820`. Drops writes once `count > 15`.
- **Binary Proof of Dead Queue:** Scanning all RIP-relative instructions (`imm=0..4`) and 32-bit RVAs across the full `.text` section finds **only** the two producers (`0x14451BDA0` and unreferenced `0x14451D160`) touching `0x146D31698..0x146D31820`. No tick consumer exists in `game_scarlett_master.exe`.

**Working 1.0.2.1 Player Swap Natives (Use Instead of `SET_PLAYER_MODEL`):**

| Native | Hash | RVA | Impl VA | Exact Script Cell Layout | Return | Notes |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `PLAYER::CHANGE_PLAYER_PED` | `0xF4F8302A9720DDC6` | `0x0445C5A0` | `0x144488250` | `+0x00` i32 playerIndex, `+0x08` Ped (16B handle, resolved via 0x14526E340), `+0x18` BOOL bKeepScriptedTasks, `+0x20` BOOL bClearDamagedRelationship | `void` | Live implementation calls 0x142DE6450(playerId, {0xE7A8CDF1, keepTasks, clearRel}, CPed*). |
| `PLAYER::_CHANGE_PLAYER_TO_PED` | `0x0AB768C90340657C` | `0x044FCEA0` | `0x14451BC50` | `+0x00` u8 playerIndex, `+0x08` Ped (16B handle), `+0x18` BOOL p2, `+0x20` BOOL p3, `+0x28` BOOL p4 (read in stub, unused by 0x14451BC50) | `BOOL` | Resolves CPlayerInfo (0x1404B0330) + CPed (0x14526E340), fetches CPlayerSwitchMgr (0x145506990) and tail-calls 0x14284A940. |
| `PLAYER::_CHANGE_PLAYER_PERSCHAR_ASYNC` | `0xA0A1CFBB9A79C349` | `0x044FCE20` | `0x14451BCD0` | `+0x00` u32 persCharHash, `+0x08` BOOL p1, `+0x10` BOOL p2, `+0x18` BOOL p3, `+0x20` u64 callbackOrHandle, `+0x28` i32 scriptResourceId | `u64 (async request handle via 0x14192D3C0)` | Asynchronous persistent-character swap (e.g. Jason <-> Lucia) via 0x14284AA10. |

### 1.4 `PED::_CREATE_PED_OUTFIT` (`0xC3A8018F37C83A00`) — Exact Call Convention & Struct Layout

Classic `PED::CREATE_PED` does not exist in `1.0.2.1`. The primary model+outfit ped spawner is `PED::_CREATE_PED_OUTFIT` (`0xC3A8018F37C83A00` @ `0x04BC8DC0` -> thunk `0x142145CF0` -> core `0x14115B2F0` -> validator `0x144BED600` -> handle wrapper `0x14192D3C0`).

| Cell | Offset | Size | Type | Disassembly Proof & Semantics |
| :--- | :--- | :--- | :--- | :--- |
| 0 | `+0x00` | 8B | `u64 modelHash` | 64-bit MurmurHash3_x64_128 ped model hash; validated via 0x1400BF810 with (byte[modelInfo+0x99] & 7) == 6 (MI_TYPE_PED). |
| 1..2 | `+0x08` | 16B | `Vector3 (packed 16B: float x, y, z, pad)` | Loaded via vmovups xmm1, [rax+8]. Validated |x|<32768, |y|<32768; if z <= -200.0f, calls FindGroundZ (0x140FDBA70). |
| 3 | `+0x18` | 8B | `f32 headingRadians` | RADIANS (not degrees!). Wrapped to [-pi, +pi] using -3.1415927 / +3.1415927 / 6.2831855 in 0x144BED74E. |
| 4 | `+0x20` | 8B | `BOOL bIsNetwork` | Passed to creationParams[+0x60]; ANDed with bScriptHostPed. |
| 5 | `+0x28` | 8B | `BOOL bScriptHostPed` | Passed to creationParams[+0x158] / network mission flag. |
| 6 | `+0x30` | 8B | `UNUSED (ignored by 0x144BC8DC0)` | Legacy slot unread by 1.0.2.1 stub; pass 0. |
| 7 | `+0x38` | 8B | `u64 outfitHashOrAsset` | First 8 bytes of 12-byte outfit struct copied into creationParams[+0x54..+0x5B]. |
| 8 | `+0x40` | 4B | `u32 outfitFlagsOrVariant` | Trailing 4 bytes of 12-byte outfit struct copied into creationParams[+0x5C..+0x5F]. |
| 9 | `+0x48` | 8B | `BOOL bApplyPedHeightZOffset` | If true, 0x144BED6FF looks up [modelInfo+0x22C] in 0x14A9E88F0 and adds capsule offset [entry+0x28] to pos.z. |
| 10 | `+0x50` | 8B | `u64 optionalOutfitItemArrayPtr` | Optional script array pointer (count at +0x08 max 16, stride at +0x10, u32 item hashes at +0x28). Pass 0/NULL if unused. |
| 11 | `+0x58` | 8B | `u64 ownerOrCallbackHandle` | Passed via rdx to 0x14192D3C0 handle wrapper; pass 0 if unused. |
| 12 | `+0x60` | 8B | `i32 scriptResourceId` | Passed as r8d to 0x14192D3C0 / 0x144BEC380 (binary-searched in tls[0]->0x1478->0x148; negative/invalid uses fallback table). |

- **Return Value:** Single **8-byte `u64`** async/script ped handle written to `[rsi+8]` (`mov qword ptr [rcx], rax`), NOT a 16-byte `Ped` handle (`PLAYER_PED_ID` returns 16B via `vmovups`).
- **Runtime Requirements for `vise-menu`:**
  - Classic PED::CREATE_PED does not exist in 1.0.2.1; ped spawning uses PED::_CREATE_PED_OUTFIT (0xC3A8018F37C83A00), _CREATE_PED_OUTFIT_VARIANT (0x84FAC91ED5FE7B56), _CREATE_PED_VARIANT (0xCF902F3C2A90438D), _CREATE_PED_WITH_FLAGS (0x0565F19B487129C6), or _CREATE_PED_POPULATION_SET (0x2871A7B6560A108E).
  - 0x14115B51A calls 0x144F61E80/0x144F61F30 requiring an active RAGE scrThread (state != 7), and 0x14192D3C0 requires script TLS at gs:[0x58]->[0]+0x1478. Must be invoked from a live script-thread native hook, never an external render thread.
  - Model must pass CModelInfo::GetBaseModelInfoFromHashKey (0x1400BF810) with MI_TYPE_PED == 6 and be streamed in first.

---

## 2. Complete Verified Vehicle Catalog (`1.0.2.1`) & Customization Natives

### 2.1 Category Breakdown (`329` Catalog Vehicles, `86` Directly Proven in `game_scarlett_master.exe`)

| Category | Count | Directly Proven in `.exe` |
| :--- | ---: | ---: |
| `bicycles` | 10 | 2 |
| `boats_watercraft` | 31 | 11 |
| `commercial` | 8 | 5 |
| `compacts` | 6 | 0 |
| `coupes` | 4 | 0 |
| `emergency` | 6 | 2 |
| `helicopters` | 8 | 2 |
| `industrial` | 8 | 6 |
| `military` | 6 | 4 |
| `motorcycles` | 18 | 1 |
| `muscle` | 28 | 1 |
| `off_road` | 19 | 7 |
| `pickups_trucks` | 19 | 16 |
| `planes` | 11 | 9 |
| `sedans` | 16 | 2 |
| `service` | 5 | 4 |
| `sports` | 30 | 1 |
| `sports_classics` | 9 | 0 |
| `super` | 8 | 0 |
| `suvs` | 21 | 0 |
| `trailers` | 28 | 4 |
| `trains` | 8 | 4 |
| `utility` | 11 | 3 |
| `vans` | 9 | 0 |
| `variants_damage` | 2 | 2 |
| **Total** | **329** | **86** |

### 2.2 Complete Categorized Vehicle Table (`329` Verified `1.0.2.1` Models)

#### `bicycles` (10)

| Model | Display Name | 64-bit MurmurHash3 (`0x144F66DE0`) | 32-bit JOAAT | Binary Proof (`game_scarlett_master.exe`) |
| :--- | :--- | :--- | :--- | :--- |
| `bmx` | Tuff BMX | `0x70D54E4D43616BCB` | `0x43779C54` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `cruiser` | Walter Cruiser | `0xC90B5928E300DA7F` | `0x1ABA13B5` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `crusher` | Walter Crusher | `0x475005FA83394E3E` | `0x20898AFF` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `eboost` | Shift-E FAN-E | `0x8EA8FC103C513F9A` | `0x015E402D` | .text movabs `0x013BF015` |
| `erode` | Del Perro Erode | `0x80E3E11FE143AFD4` | `0x7324E3D9` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `lombike` | Walter Lombike | `0x51FE21298AB08763` | `0x4EC25B53` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `mobilityscooter` | Boomazoom | `0x3CBD42C50F146E14` | `0xA9CD7AA5` | .text movabs `0x00512E50` |
| `scorcher` | Del Perro Scorcher | `0xB8A9409BD69C586C` | `0xF4E1AA15` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `tribike` | Endurex Aerobike | `0xC6886898E7AAE4AF` | `0x4339CD69` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `wheelchair` | Wheelchair | `0x7F6580222551992E` | `0xB9C8D333` | MM3-64 verified (`vehicles.tsv` / GXT spec) |

#### `boats_watercraft` (31)

| Model | Display Name | 64-bit MurmurHash3 (`0x144F66DE0`) | 32-bit JOAAT | Binary Proof (`game_scarlett_master.exe`) |
| :--- | :--- | :--- | :--- | :--- |
| `airgator` | Airgator Airboat 09 | `0x10880FEC5B245C35` | `0x32E37F93` | .text movabs `0x002EAB79` |
| `azure` | Seashark Azure | `0x56A1339AB42CC155` | `0xB66EAD61` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `bombora` | Bombora S23 CCS | `0xC82C4ABAAC7897A2` | `0x270B486F` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `calder` | Calder CB69 | `0x7929BE798B1D0469` | `0x6C2BB75F` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `crake` | Decker Crake | `0x785D0AEFE4DFABBB` | `0xAAE49679` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `cretacean` | Rugger Cretacean | `0xEB823EA1DAEE0460` | `0x68874308` | .text movabs `0x00844C41` |
| `dibnah` | Calder Dibnah | `0x253F459366E7DC59` | `0x50F2D941` | .text movabs `0x00844C7A` |
| `dinghy` | Dingus Como | `0xCA0D7CD291657C2A` | `0x3D961290` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `flatdeck` | Hulls Flatdeck | `0xC5BD523449A93C6F` | `0x0273C534` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `fortune` | Rugger Fortune | `0x14B868D41CBF2B96` | `0x255FC509` | .text movabs `0x00251F28` (+1) |
| `hemming` | Rugger Hemming | `0x743D62FABE07D567` | `0x4912DA6A` | ASCII `0x0678110F` |
| `inflatableflamingo` | Inflatable Flamingo | `0x3B2B126772B99471` | `0xB91F76B2` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `inflatabletowring` | Inflatable Towring | `0xB65A13C589DAA389` | `0xC2CFE624` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `jetmax` | jetmax | `0x71C465A140565342` | `0x33581161` | .text movabs `0x0301338A` |
| `kayak` | Crest Kayak | `0x590417B30B283C70` | `0xE593F7E3` | .text movabs `0x024E2B99` |
| `lurepredator` | L35P | `0x4788466D317AC90C` | `0x8332A49A` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `marquis` | Calder Marquis | `0xBACEFD457E065833` | `0xC1CE1183` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `nepa` | Dingus Nepa | `0x32C29D59D28ACF7A` | `0x8C308D16` | .text movabs `0x00813EA7` |
| `pontoon` | Hulls Pontoon | `0x786497C08FD081F8` | `0x220B7718` | .text movabs `0x00251F61` (+1) |
| `rhode` | Rugger Rhode | `0x9B5FFA9D722EF2D7` | `0xF219AF13` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `seacab` | Hulls Seacab | `0x00408EADCA42BEF4` | `0x9A0DC77F` | .text movabs `0x040F2C8E` (+1) |
| `seaenchantress` | Sea Enchantress | `0x1D607A69053F1E1D` | `0x65EC9656` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `seashark` | Hydroblast | `0x22E9AE3CD4DC5EFF` | `0xC2974024` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `sedna` | Seashark Sedna | `0x5C11A6E01395A464` | `0xE36B87A2` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `shasa` | Calder Shasa | `0x59428F74A4FF74E6` | `0x5F677EC0` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `skivvy` | Lure Predator L20S | `0xAF87F68524660D3C` | `0x928C8BBC` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `speeder700gt` | Speeder 700 GT | `0xEED924E131E0F119` | `0x7C0D5FBD` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `squalo` | Shitzu Squalo | `0x1894B0C683E7E218` | `0x17DF5EC2` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `torlan` | Calder Torlan | `0x132AA45AE110FEDB` | `0xAA8E730D` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `voyager` | Voyager | `0x2D3AD15FD56BCBC0` | `0x443AEFB6` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `yakuruna` | Calder Yakuruna | `0x13BE53D008CE965F` | `0xC50E1FDC` | .text movabs `0x00844C50` |

#### `commercial` (8)

| Model | Display Name | 64-bit MurmurHash3 (`0x144F66DE0`) | 32-bit JOAAT | Binary Proof (`game_scarlett_master.exe`) |
| :--- | :--- | :--- | :--- | :--- |
| `benson` | '97 Interstate Benson | `0xB1AABBE379E6C06B` | `0x7A61B330` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `biff` | Cartright Biff | `0xDDEF8843112B2F92` | `0x32B91AE8` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `hauler` | Cartright Hauler | `0xA2D98D0BFF75BABB` | `0x5A82F9AE` | .text movabs `0x004549B0` (+1) |
| `mb210` | JoBuilt MB2-10 | `0x449A8943A9DA8B26` | `0x9C46D824` | ASCII `0x06789697` |
| `mule` | Maibatsu Mule | `0x2E5F37F8732E594F` | `0x35ED670B` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `packer` | MTL Packer | `0xD9DFB2A33DCC6CD0` | `0x21EEE87D` | .text movabs `0x004549BF` |
| `phantom3` | '81 JoBuilt Phantom Custom | `0xEFA16C1FC306C197` | `0x0A90ED5C` | .text movabs `0x004549CE` |
| `stockade` | '99 Interstate Stockade | `0xBD6121AD56729DC4` | `0x6827CF72` | .text movabs `0x03A50A9A` (+1) |

#### `compacts` (6)

| Model | Display Name | 64-bit MurmurHash3 (`0x144F66DE0`) | 32-bit JOAAT | Binary Proof (`game_scarlett_master.exe`) |
| :--- | :--- | :--- | :--- | :--- |
| `aphid` | Bravado Aphid | `0x64C00B97DCD65192` | `0xAFCA1A4F` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `greta` | BF Greta | `0x1A57DBC37E9F7092` | `0xEDB3AEBD` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `iota` | Maibatsu Iota | `0x585D8E38D55ED8B4` | `0x2954A08A` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `lowline` | Vapid Lowline | `0xE72C86983FEF4C16` | `0x57A536C6` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `tao` | Nagasaki Tao | `0xFA7E8F53297907DC` | `0xBDFEA41A` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `vivanite` | Karin Vivanite | `0xBCAF15C845737BDD` | `0xAE2CC02A` | MM3-64 verified (`vehicles.tsv` / GXT spec) |

#### `coupes` (4)

| Model | Display Name | 64-bit MurmurHash3 (`0x144F66DE0`) | 32-bit JOAAT | Binary Proof (`game_scarlett_master.exe`) |
| :--- | :--- | :--- | :--- | :--- |
| `pmp700` | Schyster PMP 700 | `0x3907B800D6180FB1` | `0x20FE4623` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `shifter` | Vapid Shifter | `0x72B512241F9BB986` | `0xAE679517` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `windsor2` | Buckingham Windsor Drop | `0xE35F4C932B2E9C3F` | `0x8CF5CAE1` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `zion2` | Übermacht APOC | `0x460AE9E4BC7992D1` | `0xB8E2AE18` | MM3-64 verified (`vehicles.tsv` / GXT spec) |

#### `emergency` (6)

| Model | Display Name | 64-bit MurmurHash3 (`0x144F66DE0`) | 32-bit JOAAT | Binary Proof (`game_scarlett_master.exe`) |
| :--- | :--- | :--- | :--- | :--- |
| `ambulance` | Declasse Ambulance | `0x3B0670BEA7102573` | `0x45D56ADA` | .text movabs `0x03A50A90` (+1) |
| `ambulance2` | Interstate Ambulance | `0x4987C27AFC041E6D` | `0xD09E6BCD` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `coastguard` | Dingus Garda | `0x12AD0BECCB5DE87C` | `0xF0E46AEE` | .text movabs `0x02F43A84` |
| `firetruk2` | MTL Pumper | `0x9F174535F0776A5B` | `0x65BCA221` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `polmav` | Buckingham Police Maverick | `0x58FC7079F9A30ABA` | `0x1517D4D9` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `riot` | Brute Police Riot | `0x0BB9FDEFC4BDE3DB` | `0xB822A1AA` | MM3-64 verified (`vehicles.tsv` / GXT spec) |

#### `helicopters` (8)

| Model | Display Name | 64-bit MurmurHash3 (`0x144F66DE0`) | 32-bit JOAAT | Binary Proof (`game_scarlett_master.exe`) |
| :--- | :--- | :--- | :--- | :--- |
| `annihilator` | annihilator | `0x1D2791CEE56C976B` | `0x31F0B376` | .text movabs `0x03011D0A` (+1) |
| `buzzard` | Bottcher Buzzard | `0x964E35F77D2E6F77` | `0x2F03547B` | .text movabs `0x0144DBE4` |
| `cargobob` | Hauners Cargobob | `0x27169B29EB40B641` | `0xFCFCB68B` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `maverick` | Buckingham Maverick | `0x7261F9EAA39B720E` | `0x9D0450CA` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `seasparrow` | Nagasaki Sea Sparrow | `0xA71A14DE62ABC578` | `0xD4AE63D9` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `supervolito` | SuperVolito | `0x1B71D2901009EB57` | `0x2A54C47D` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `swift` | Buckingham Swift | `0x82DB2B6C2C21A79A` | `0xEBC24DF2` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `volatus` | Buckingham Volatus | `0xD1AC77F0E14DBC67` | `0x920016F1` | MM3-64 verified (`vehicles.tsv` / GXT spec) |

#### `industrial` (8)

| Model | Display Name | 64-bit MurmurHash3 (`0x144F66DE0`) | 32-bit JOAAT | Binary Proof (`game_scarlett_master.exe`) |
| :--- | :--- | :--- | :--- | :--- |
| `bulldozer` | HVY Bulldozer | `0xDB4399E43A1C19DE` | `0x7074F39D` | ASCII `0x06786E31`; batchlod `0x06783EA6` |
| `crane` | MTL CR5013 | `0xF93024C990FA5BEE` | `0x5E2E6CB6` | .text movabs `0x024E2B79` (+2); ASCII `0x067828B9`; batchlod `0x06783ED7` |
| `digger` | B3000 Excavator | `0xC5D7B9CD1CA9D5DE` | `0x0BEE388D` | ASCII `0x0677E024`; batchlod `0x06783EB9` |
| `dump` | Dump | `0x14A504B2366C4081` | `0x810369E2` | ASCII `0x0677E4B4`; batchlod `0x06783EC9` |
| `forklift` | Lifta | `0x1E24E10BAA8F013A` | `0x58E49664` | .text movabs `0x000834C0` |
| `rubble` | JoBuilt Rubble | `0xA8E5B3B75595F855` | `0x9A5B1DCC` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `telehandler` | TH42 Telehandler | `0xE335F1738A073FEB` | `0x5DBBF4BA` | .text movabs `0x0165EA69` (+1) |
| `tiptruck` | Declasse D7700 | `0x81641535832FBD74` | `0x02E19879` | MM3-64 verified (`vehicles.tsv` / GXT spec) |

#### `military` (6)

| Model | Display Name | 64-bit MurmurHash3 (`0x144F66DE0`) | 32-bit JOAAT | Binary Proof (`game_scarlett_master.exe`) |
| :--- | :--- | :--- | :--- | :--- |
| `apc` | Hauners APC | `0x3E44C05A19E2EBBD` | `0x2189D250` | .text movabs `0x008EEF50` |
| `brigade` | Hauners Brigade | `0x813B4B530E463889` | `0x5A9EC131` | .text movabs `0x0521DD60` |
| `lazer` | Hauners P-996 LAZER | `0x6C0088BE0B1440A1` | `0xB39B0AE6` | .text movabs `0x00E8C712` (+1) |
| `rhino` | Hauners Rhino Tank | `0x833F7939ECB6A4E3` | `0x2EA68690` | .text movabs `0x0332CA80` (+1) |
| `ridgway` | Hauners Ridgway | `0x4F0A932DE35A0E73` | `0x45990315` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `valkyrie` | Buckingham Valkyrie | `0x8BE72B3190F3264E` | `0xA09E15FD` | MM3-64 verified (`vehicles.tsv` / GXT spec) |

#### `motorcycles` (18)

| Model | Display Name | 64-bit MurmurHash3 (`0x144F66DE0`) | 32-bit JOAAT | Binary Proof (`game_scarlett_master.exe`) |
| :--- | :--- | :--- | :--- | :--- |
| `alvinov1` | Principe Alvino V1 | `0x303FCE14BF767611` | `0x2D6D913B` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `avarus` | LCC Avarus | `0x94A0AD092C470C9D` | `0x81E38F7F` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `blade500` | Blade 500 | `0x0AF5430C4343839E` | `0x3C7261B2` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `carbonrs` | Nagasaki Carbon RS | `0x736D06980A834213` | `0x00ABB0C0` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `cliffhanger` | '72 Western Cliffhanger | `0x0664E3ECEF2012C2` | `0x17420102` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `double` | Dinka Double-T | `0xBBE573F0B7DA49A8` | `0x9C669788` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `enduro` | '72 Dinka Enduro | `0xC63881012176A9D4` | `0x6882FA73` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `esskey` | Principe Esskey | `0x87B6C9B709DD0B2F` | `0x794CB30C` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `fcr` | Übermacht FCR 1000 | `0xC7F646CD87F9A2F4` | `0x25676EAF` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `lectro` | Principe Lectro | `0x3E6C5CF47EB6609D` | `0x26321E67` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `manchez` | Maibatsu Manchez | `0x502184DCCEADEC47` | `0xA5325278` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `nightblade2` | Western Nightblade | `0xA31EFFE428B7274C` | `0x4B70D427` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `nimbe` | Nagasaki Nimbe | `0xA4E829B7E368EF47` | `0xA91F52D1` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `pulsebike` | Pulsebike | `0x036FE6FD0A3959A0` | `0x0535315E` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `sanchez` | Maibatsu Sanchez | `0x10D323D555AC74DB` | `0x2EF89E46` | .text movabs `0x03013474` |
| `sfb1000` | Nagasaki SFB 1000 | `0x074C429DDE950BC5` | `0x4E4EFE36` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `sovereign107` | Western Sovereign 107 | `0x9E726DFFC8D22DEC` | `0x0AAA8B43` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `zombieb` | Western Zombie Bobber | `0xABC6A0AF403D7B74` | `0xDE05FB87` | MM3-64 verified (`vehicles.tsv` / GXT spec) |

#### `muscle` (28)

| Model | Display Name | 64-bit MurmurHash3 (`0x144F66DE0`) | 32-bit JOAAT | Binary Proof (`game_scarlett_master.exe`) |
| :--- | :--- | :--- | :--- | :--- |
| `bogan` | Bravado Bogan | `0xF2AE22B4FF884488` | `0xFF2CD77B` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `buccaneer` | '65 Albany Buccaneer | `0x5E9E7A5F19DC7A1A` | `0xD756460C` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `buffalo` | '07 Bravado Buffalo | `0x4A107770FE63D53A` | `0xEDD516C6` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `buffalo6` | '19 Bravado Buffalo | `0x006FB8715D528CAE` | `0x36F2D2CF` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `chino` | '65 Dundreary Chino | `0x6B51DDE796318472` | `0x14D69010` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `devanity` | '59 Albany Devanity | `0xE0E74980BEB45423` | `0xFA9D4065` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `deviant` | '72 Schyster Deviant | `0xA6476A758597B199` | `0x4C3FFF49` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `dominator` | Vapid Dominator | `0x01A1AE9AB2380F78` | `0x04CE68AC` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `dominator7` | Vapid Dominator ASP | `0xC9B18CF6B7CCF553` | `0x196F9418` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `dominator9` | Vapid Dominator GT | `0x72D7BF7ED381CA0C` | `0xE5B3ACA1` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `dominatorclassic` | '65 Vapid Dominator | `0x5C47104599AA0B25` | `0xE2234987` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `gauntlet4` | Bravado Gauntlet Hellfire | `0x1E4C5B339626C217` | `0x734C5E50` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `gauntlet5` | '69 Bravado Gauntlet Custom | `0x89A0FB6C8537830E` | `0x817AFAAD` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `hermes` | '50 Albany Hermes | `0xD15B07BA93B816BD` | `0x00E83C17` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `hustler` | '32 Vapid Hustler | `0x2F81C06CC0A606B0` | `0x23CA25F2` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `impaler5` | '95 Declasse Impaler SZ | `0xA8F68CE7E46E0D83` | `0xE3788BB1` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `impaler6` | '80 Declasse Impaler | `0x263BED25BE0A4AFA` | `0xF55D2F7A` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `manana` | '77 Albany Manana | `0x3FF96578A9E94CCE` | `0x81634188` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `phoenix` | '77 Imponte Phoenix | `0x7D409A35DAD5745B` | `0x831A21D5` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `picador` | '72 Declasse Picador | `0x0BF60E4074345147` | `0x59E0FBF3` | ASCII `0x0677D6ED` |
| `ruiner` | '82 Imponte Ruiner | `0xFD7543F31248CA3A` | `0xF26CEFF9` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `slamvan` | '56 Vapid Slamvan | `0xC5101D817A676095` | `0x2B7F9DE3` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `stallion` | '68 Classique Stallion | `0x48AE8B3AD2BCF538` | `0xA6A7128A` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `stanier55` | '55 Vapid Stanier | `0xE5735C4129014981` | `0x2BD3B846` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `tulip` | '72 Declasse Tulip | `0x3D45E1E69EC09232` | `0x56D42971` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `tulip2` | '78 Declasse Tulip M-100 | `0x606B327520962239` | `0x1004EDA4` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `vamos` | '74 Declasse Vamos | `0x4D2A4F546914F0A4` | `0xFD128DFD` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `vigero3` | Declasse Vigero ZX Convertible | `0x30034415462A23E1` | `0x1635C007` | MM3-64 verified (`vehicles.tsv` / GXT spec) |

#### `off_road` (19)

| Model | Display Name | 64-bit MurmurHash3 (`0x144F66DE0`) | 32-bit JOAAT | Binary Proof (`game_scarlett_master.exe`) |
| :--- | :--- | :--- | :--- | :--- |
| `bandito` | '77 BF Bandito | `0xAE4C6DB4025AB2FE` | `0x0B6CD7A4` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `bfinjection4` | '73 Injection | `0xE1548070616D0EAA` | `0x44546439` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `blast` | Mer-Can Blast | `0xFDA9BEA1D416F987` | `0x194C4397` | .text movabs `0x04A9F901` |
| `blazer4` | Nagasaki Street Blazer | `0xF72D33977C9E3BBB` | `0xE5BA6858` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `crawler` | '82 Canis Crawler | `0xAEBBE86DFF3FAC68` | `0xCF37BCC3` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `dominatorbuggy` | '67 Dominator Buggy | `0x10B562DEC1E138AA` | `0xFE6D9E0B` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `dzy200` | DZY 200 | `0xA63BAA8E11CBBCFF` | `0xC9C60901` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `dzy80` | DZY 80 | `0x82626DC593D0A997` | `0x635D0E90` | .text movabs `0x024E2BD0` |
| `hellion` | '95 Annis Hellion | `0xFDF0D712CD97F52C` | `0xEA6A047F` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `kamacho` | Canis Kamacho | `0x42DC813EB4C33611` | `0xF8C2E0E7` | ASCII `0x0677EA43` |
| `marshall` | Vapid Marshall | `0x218ED6596DF2B209` | `0x49863E9C` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `outlaw` | Mer-Can Outlaw | `0x047F7E807B407545` | `0x185E2FF3` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `rancher` | '86 Declasse Rancher | `0xFDC2384703533C75` | `0x52DB01E0` | ASCII `0x0677E010` |
| `rebel` | '84 Karin Rebel | `0xE6D023B848F1A02C` | `0xB802DD46` | ASCII `0x067801C0` |
| `riata` | Vapid Riata | `0x1798B68C10F9C5D6` | `0xA4A4E453` | ASCII `0x06785CA6` |
| `riataclassic` | '70 Vapid Riata | `0xFD9FB6022CD2E727` | `0x457926D1` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `swamp` | Bravado Swamp Blaster | `0x1064EA864C37F874` | `0x12516AEC` | .text movabs `0x038573E3`; ASCII `0x0677E4F7` |
| `verus` | Dinka Verus | `0x4B82320CC5293143` | `0x11CBC051` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `wastelander` | HVY Wastelander | `0x37BBC46694970469` | `0x8E08EC82` | MM3-64 verified (`vehicles.tsv` / GXT spec) |

#### `pickups_trucks` (19)

| Model | Display Name | 64-bit MurmurHash3 (`0x144F66DE0`) | 32-bit JOAAT | Binary Proof (`game_scarlett_master.exe`) |
| :--- | :--- | :--- | :--- | :--- |
| `bison` | Bravado Bison | `0x81BDC927EE9C8D03` | `0xFEFD644F` | ASCII `0x0677ED5E` |
| `bison1800` | Bravado Bison 1800 | `0x090032E09079F6FE` | `0x17B17BF8` | ASCII `0x067896B5` |
| `bison3800` | Bravado Bison 3800 | `0x8F3AF4A6D6096AE5` | `0x50A8BEE2` | ASCII `0x067896AB` |
| `bison4` | '95 Bravado Bison | `0x6034E585C058FD02` | `0xA5BE6C3C` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `bison900` | '95 Bravado Bison 900 | `0x9F29DF31FB88898F` | `0xAB092C04` | ASCII `0x067896A2` |
| `bobcatxl` | '84 Declasse Bobcat XL | `0x5003005B5D442414` | `0x3FC5D440` | ASCII `0x0677FC82` |
| `caracara4x4` | Vapid Caracara 4x4 | `0x72FF33CB56CBAFCB` | `0xF3A5F200` | ASCII `0x06788FB6` |
| `contender` | Karin Contender | `0xDEAC79748CD8CB2C` | `0x28B67ACA` | ASCII `0x0677E152` |
| `declasse500` | '55 Declasse Bobcat 500 | `0xB9B9435DF4F32CE5` | `0x0443B4F4` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `ganado` | '70 Vapid Ganado | `0x65A46D35B8A9CFAD` | `0xCB84DF29` | ASCII `0x0677EB4A` |
| `guardiantx2` | Vapid Guardian TX2 | `0xA3BA78A119B73731` | `0x70CB15B3` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `montagnepu` | Vapid Montagne Pickup | `0xF8725D4D916C3935` | `0x4E393796` | ASCII `0x06779687` |
| `reclaimer` | Vapid Reclaimer | `0x2C53994D504CB073` | `0x39DD8BB8` | ASCII `0x0677DE8B` |
| `reclaimerclassic` | '70 Vapid Reclaimer | `0x272CFEA2B47C0A26` | `0xB9AB1496` | ASCII `0x067858DF` |
| `sandking_4dr` | Vapid Sandking XL | `0x5414B212485DF7C9` | `0xDDC0337E` | ASCII `0x0677E281` |
| `sandkingxt` | Vapid Sandking XT | `0x0BC314DB3E5FF14F` | `0x5255A737` | ASCII `0x067798D2` |
| `walton` | '81 Declasse Walton | `0xB74B3DC9EF39491E` | `0x62D848C4` | ASCII `0x0677ED36` |
| `yosemite` | '67 Declasse Yosemite | `0x3A3B70BC9FAEDEE9` | `0x6F946279` | ASCII `0x06781B7C` |
| `yosemite1500` | Declasse Yosemite 1500 | `0x896C98E9E590C2EB` | `0x8EF5E388` | ASCII `0x067896BF` |

#### `planes` (11)

| Model | Display Name | 64-bit MurmurHash3 (`0x144F66DE0`) | 32-bit JOAAT | Binary Proof (`game_scarlett_master.exe`) |
| :--- | :--- | :--- | :--- | :--- |
| `216cstreamer` | Streamer 216-C | `0xA10BB1F7EDA7D841` | `0x8316534F` | .text movabs `0x00E8B852` |
| `airmule` | Airmule | `0x36D5B35F2DB4DECF` | `0x6BDDD83C` | .text movabs `0x018B923F` (+2) |
| `dodo` | Mammoth Dodo | `0xAFBE251620DAF34D` | `0xCA495705` | .text movabs `0x00E65756` |
| `duster` | Bottcher Duster | `0xA44599A225B944EE` | `0x39D6779E` | .text movabs `0x0178D747` |
| `duster2` | Lapwing 300-H | `0x01707A893E970344` | `0x05071B2D` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `jet` | Bottcher 020 | `0x719E595BD68E4625` | `0x3F119114` | .text movabs `0x00C5E878` (+1) |
| `jet2` | Bottcher 015A | `0xC4B9356855245200` | `0x8E6971D3` | .text movabs `0x00C5E868` (+1) |
| `mallard` | Lapwing Mallard | `0xF9C61F0E90752BED` | `0x8C0B8052` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `mammatus` | Lapwing Mammatus | `0x67A1CBFE0ADDFD54` | `0x97E55D11` | .rdata mm3 `0x0634D2F0` |
| `nimbus` | Lapwing Nimbus | `0xE083106878133705` | `0xB2CF7250` | .text movabs `0x00C5E887` (+1) |
| `shamal` | Buckingham Shamal | `0xA12D0ADFB58E0BC1` | `0xB79C1BF5` | .text movabs `0x00C5E859` (+1) |

#### `sedans` (16)

| Model | Display Name | 64-bit MurmurHash3 (`0x144F66DE0`) | 32-bit JOAAT | Binary Proof (`game_scarlett_master.exe`) |
| :--- | :--- | :--- | :--- | :--- |
| `arcturus` | '93 Dundreary Arcturus | `0x6CA96923A869BA29` | `0x32F45821` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `asterope2` | Karin Asterope GZ | `0x3E06C57806FDECD2` | `0xD3D366B1` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `clarion` | Clarion | `0xE8C66FF6F335D9C2` | `0x69F61675` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `emperor` | '85 Albany Emperor | `0x8DB3B5E206EACA67` | `0xD7278283` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `feroci` | '98 Karin Feroci | `0x096412BE222F408B` | `0x3A196CEA` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `intruder` | Karin Intruder | `0xF859BABFBA9680C7` | `0x34DD8AA1` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `lasso` | '90 Willard Lasso | `0xEBFC100021CE01E2` | `0x2A083060` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `meritlx` | '20 Declasse Impaler | `0xD955DFF62D34D472` | `0x8A6354B8` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `moocher` | '83 Willard Moocher | `0x071F190F26C024CC` | `0x3E5DC117` | .text movabs `0x04B1A128` |
| `parkland` | '71 Declasse Parkland | `0xB0BE6E84D970FC62` | `0x615872F5` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `primo` | Albany Primo | `0x334A71C4C0F2E29E` | `0xBB6B404F` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `stanier` | '98 Vapid Stanier | `0x72373068D9E0599E` | `0xA7EDE74D` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `stanierg2` | Vapid Stanier G2 | `0xBF0A70C52349C98F` | `0x33F2DEA5` | .text movabs `0x029FFAB6` |
| `trotter` | '95 Willard Trotter | `0x2559BA9E0E35B891` | `0x11598105` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `willard` | Transient | `0xB30F87FE30CA5AC0` | `0x737DAEC2` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `woodland` | '85 Schyster Woodland | `0x78BDE0055076A5DE` | `0xDCBE2E3F` | MM3-64 verified (`vehicles.tsv` / GXT spec) |

#### `service` (5)

| Model | Display Name | 64-bit MurmurHash3 (`0x144F66DE0`) | 32-bit JOAAT | Binary Proof (`game_scarlett_master.exe`) |
| :--- | :--- | :--- | :--- | :--- |
| `airbus` | Whiffler Airport Bus | `0xEEBAE6AD3830E800` | `0x4C80EB0E` | .text movabs `0x038573C8` |
| `bus2` | Whiffler Bus | `0x684A6B97B6B0AC27` | `0xF57463BB` | .text movabs `0x038573F2` |
| `coach` | Whiffler Dashound | `0x49BCB0CD2D5CEE43` | `0x84718D34` | .text movabs `0x00E05544` |
| `rentalbus` | Brute Rental Bus | `0x8FDCF2BD589C7CA0` | `0xBE819C63` | .text movabs `0x01931A19` (+1) |
| `shuttle` | Vapid Shuttle | `0xC38702A78B32861B` | `0x875550CE` | MM3-64 verified (`vehicles.tsv` / GXT spec) |

#### `sports` (30)

| Model | Display Name | 64-bit MurmurHash3 (`0x144F66DE0`) | 32-bit JOAAT | Binary Proof (`game_scarlett_master.exe`) |
| :--- | :--- | :--- | :--- | :--- |
| `akane` | Declasse Akane | `0x81C17FD1616D25F4` | `0x8777EE43` | .text movabs `0x03771254` (+2) |
| `animus` | Obey Animus | `0xDA58F0E6EFC40711` | `0xB98738F8` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `banshee` | Bravado Banshee | `0x4892BE1F9E76DE37` | `0xC1E908D2` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `carbonizzare` | Grotti Carbonizzare | `0xAB50F48174204E80` | `0x7B8AB45F` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `chavosxs` | Dinka Chavos XS | `0x08B52B6B0C6D8F2C` | `0x16186345` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `comet7` | Pfister Comet S2 | `0xF061C09618DF81F2` | `0x440851D8` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `coquette` | Invetero Coquette | `0xEAAF21F38026627D` | `0x067BC037` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `coquette4` | Invetero Coquette D10 | `0x96F79E5E3405B7E9` | `0x98F65A5E` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `cypher` | Übermacht Cypher | `0x321B763D05866BAD` | `0x68A5D1EF` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `drafter` | Obey 8F Drafter | `0x23C17EE8ED35894A` | `0x28EAB80F` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `elegy` | '90 Annis Elegy | `0xD3A19CECE719C563` | `0x0BBA2261` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `fr36` | Fathom FR36 | `0xD8AD81C94214C243` | `0xE43C11E5` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `futo` | '85 Karin Futo | `0x4C4015FEB328AF2C` | `0x7836CE2F` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `grouse` | '92 Willard Grouse | `0xD9B8ECE077B55D68` | `0x7EAAC5F4` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `growler` | Pfister Growler | `0x45F41128D3E3CCE2` | `0x4DC079D7` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `jugular` | Ocelot Jugular | `0x910B1F8191B0BE04` | `0xF38C4245` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `neon` | Pfister Neon | `0xE37CF089BDAFE9F0` | `0x91CA96EE` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `paragon` | Ascot Paragon | `0xD97CB42A0C5CC67D` | `0xE550775B` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `penumbra` | Maibatsu Penumbra | `0xF213540D1A44A7F7` | `0xE9805550` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `penumbraff` | '97 Maibatsu Penumbra FF | `0xAB82B7E169E2278E` | `0xD3BE5F0C` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `raiden` | Coil Raiden | `0xF2126B1FE8E6E83C` | `0xA4D99B7D` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `schafter3` | Benefactor Schafter V12 | `0x503D4B6178ED53FF` | `0xA774B5A6` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `schafters` | Benefactor Schafter S | `0xFC18BB001EEEAB2F` | `0xCFF986EB` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `spritz` | Benefactor Spritz | `0xCECE28CC3ED61D3E` | `0x5F1CDE43` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `sugoi` | Dinka Sugoi | `0x370BE17E0B6B7ED5` | `0x3ADB9758` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `sultan` | Emperor Sultan | `0x17E47FD641C94862` | `0x39DA2754` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `tailgater2` | Obey Tailgater S | `0x973E6181F0D879DD` | `0xB5D306A4` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `vectre` | Emperor Vectre | `0xCAD62DB35E82D608` | `0xA42FC3A5` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `vstr` | Albany V-STR | `0xFD47A5EC186F2E11` | `0x56CDEE7D` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `wymankitcar` | Reynolds Kit Car | `0x4D7D198C1208432D` | `0x070DA056` | MM3-64 verified (`vehicles.tsv` / GXT spec) |

#### `sports_classics` (9)

| Model | Display Name | 64-bit MurmurHash3 (`0x144F66DE0`) | 32-bit JOAAT | Binary Proof (`game_scarlett_master.exe`) |
| :--- | :--- | :--- | :--- | :--- |
| `blista2` | '85 Dinka Blista | `0x2C2AED8CDC208C27` | `0x3DEE5EDA` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `cheetah2` | '95 Grotti Cheetah | `0xA7F6AF9F0637077C` | `0x0D4E5F4D` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `cometretro` | '88 Pfister Comet | `0xD13C87879EDBAE35` | `0xC189E231` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `coquette2` | '64 Invetero Coquette | `0xD71B36A1BD18A62C` | `0x3C4E2113` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `infernus2` | '96 Pegassi Infernus | `0x541613F9417C82BA` | `0xAC33179C` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `mambagt` | '64 Declasse Mamba GT | `0x7BC49229355A3150` | `0x63171D46` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `sentinelclassic2` | '85 Übermacht Sentinel | `0x4956E53AFB9AE09A` | `0xFC878C91` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `sungrazer` | '61 Sirius Sungrazer | `0x4491DD0C59FF2889` | `0xCC891FEB` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `transgressor` | '67 Transgressor | `0x72439F02BA1A9AC3` | `0x59B35F0C` | MM3-64 verified (`vehicles.tsv` / GXT spec) |

#### `super` (8)

| Model | Display Name | 64-bit MurmurHash3 (`0x144F66DE0`) | 32-bit JOAAT | Binary Proof (`game_scarlett_master.exe`) |
| :--- | :--- | :--- | :--- | :--- |
| `emerus` | Progen Emerus | `0x9132B1FA6B156C7C` | `0x4EE74355` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `furia` | Piccia Furia | `0x53A3F4AE497E0C3B` | `0x3944D5A0` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `italirsx` | Grotti Itali RSX | `0xFC18EF4CCE88602D` | `0xBB78956A` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `ragno` | Taci Ragno | `0x5CC62112F58B4E42` | `0x8A7C7AC3` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `tempesta` | Pegassi Tempesta | `0xC5DFEB180225A12A` | `0x1044926F` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `thrax` | Truffade Thrax | `0x98616824B640027A` | `0x3E3D1F59` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `vitello` | Pegassi Vitello | `0xB6D4DCD1E5ACCBE0` | `0x78529595` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `zorrusso` | Granforma Zorrusso | `0xE2DB600C92AC9F01` | `0xD757D97D` | MM3-64 verified (`vehicles.tsv` / GXT spec) |

#### `suvs` (21)

| Model | Display Name | 64-bit MurmurHash3 (`0x144F66DE0`) | 32-bit JOAAT | Binary Proof (`game_scarlett_master.exe`) |
| :--- | :--- | :--- | :--- | :--- |
| `aleutian` | Vapid Aleutian | `0x96CED66C211414ED` | `0xFDAEBF27` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `allander` | Karin Allander | `0xF6A2671DB763F034` | `0xE8EE6CE3` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `astron` | Pfister Astron | `0x233129AD7F008CCF` | `0x258C9364` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `baller2` | Gallivanter Baller | `0xAC66DA55BED1EB5F` | `0x08852855` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `baller8` | Gallivanter Baller ST-D | `0x40992EE4E6B8203D` | `0xCC8A305C` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `cavalcade3` | Albany Cavalcade XL | `0xE10EC77986103679` | `0xC29F8F4E` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `dorado` | Bravado Dorado | `0x109C27150483CB0F` | `0xD2389392` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `dubsta` | Benefactor Dubsta | `0x2E0B7176D1978A5C` | `0x462FE277` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `granger` | Declasse Granger | `0x1226EFAFEE3CCE80` | `0x9628879C` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `granger3600lx` | Declasse Granger 3600LX | `0xEAA63C6E490A96D5` | `0x1677CBB9` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `gresleyxt` | Bravado Gresley XT | `0x879E06ECBD2569E2` | `0xD7C7B446` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `jubilee` | Buckingham Jubilee | `0xDFEDAFE6AF0544CA` | `0x1B8165D3` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `landstalker2` | Dundreary Landstalker XL | `0x0969E976D376E60B` | `0xCE0B9F22` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `mesa` | Canis Mesa | `0xBFB1B6CF400D352A` | `0x36848602` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `montagne` | Vapid Montagne | `0xAB8A9425D879B1C4` | `0xE1B7C320` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `montagnexl` | Vapid Montagne XL | `0xA50F1E0137DD851F` | `0x16C43D15` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `patriot3` | '92 Mammoth Patriot | `0x4F973E5E23201EB3` | `0xD80F4A44` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `reblagts` | Übermacht Rebla GTS | `0x98DF87F7F6F8963D` | `0xD77E5276` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `schutzen` | Benefactor Schutzen | `0x2334AD44ED971FF4` | `0x34CFA6FA` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `toros` | Pegassi Toros | `0xA01897A6CC17886A` | `0xBA5334AC` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `xls` | Benefactor XLS | `0x4BAA0F622BBAB2AD` | `0x47BBCF2E` | MM3-64 verified (`vehicles.tsv` / GXT spec) |

#### `trailers` (28)

| Model | Display Name | 64-bit MurmurHash3 (`0x144F66DE0`) | 32-bit JOAAT | Binary Proof (`game_scarlett_master.exe`) |
| :--- | :--- | :--- | :--- | :--- |
| `baletrailer` | Bale Trailer | `0x36A5593334CF0B3A` | `0xE82AE656` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `freighttrailer` | Freight Trailer | `0x1D8B67FC5923E749` | `0xD1ABB666` | .text movabs `0x00251F3B` |
| `graintrailer` | Grain Trailer | `0xE629C6719A92536F` | `0x3CC7F596` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `quadtrailer` | Quad Trailer | `0x2E6077A8514A5F6C` | `0x8BA251F2` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `traileradvert` | Advert Trailer | `0x812159B63354BDF5` | `0x812A4F6F` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `trailerbaggage1` | Baggage Trailer | `0x95419D130DB9CFC8` | `0x889AA45E` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `trailerbaggage2` | Baggage Trailer | `0x5206C866C9A12887` | `0x64C2DCAF` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `trailerboats1` | Boat Trailer | `0xC6046E50D9AAB079` | `0x1644D1B5` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `trailerboats2` | Boat Trailer | `0xB237161F01B3A9AD` | `0xB44E0DD1` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `trailerboats3` | Boat Trailer | `0x3D4C96A3B2BD14FE` | `0xE1FFE934` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `trailerboats4` | Boat Trailer | `0x5E5E5958D4AD69D2` | `0xD0CAC6CA` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `trailerboats5` | Boat Trailer | `0xE9C20F736C4ECA84` | `0x7E84A23F` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `trailerbox` | Trailer | `0x8AB3B730A31FA764` | `0x3D8BFBDC` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `trailercar` | Trailer | `0x1AE7FB9402B19C09` | `0xC69DD688` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `trailerfood` | Trailer | `0xC7D11853C8F8DDBD` | `0x809683A6` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `trailerfuel` | Trailer | `0x4B07DB8965F39AB4` | `0xCAEACCEF` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `trailergenerator` | Trailer | `0x482842F930E9CB85` | `0xA85F3A53` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `trailergooseneck` | Gooseneck Trailer | `0x524EE43F28963650` | `0xF4AD296A` | .text movabs `0x00251F4E` |
| `trailerjetfuel` | Trailer | `0xDB8CB92A4CBA3353` | `0x65770E12` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `trailerlivestock` | Trailer | `0x590D9A862B150F3B` | `0xEA794BA2` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `trailermotorbike` | Trailer | `0xDDAEB6DEB3F0CBDA` | `0xD9484C05` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `trailers` | Trailers | `0xFE29572E616C25AD` | `0xCBB2BE0E` | .text movabs `0x00251F06` (+1) |
| `trailersmall` | Trailer | `0x7D26ACDBD3BCB481` | `0x2A72BEAB` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `trailersmoker` | Trailer | `0xFD51227D82ADB62F` | `0xC4A0E84A` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `trailertip` | Trailer | `0x8FFF5E427EB5B1CE` | `0xC05DB7E1` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `traileruld1` | Trailer | `0x8970C692A0DAE75C` | `0x08A1E122` | .text movabs `0x00251F15` |
| `traileruld2` | Trailer | `0x15A062E3FD993486` | `0xF589BAF2` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `trailerwyman` | Wyman Trailer | `0x7B4E1D9F1CB85552` | `0x36E13B7A` | MM3-64 verified (`vehicles.tsv` / GXT spec) |

#### `trains` (8)

| Model | Display Name | 64-bit MurmurHash3 (`0x144F66DE0`) | 32-bit JOAAT | Binary Proof (`game_scarlett_master.exe`) |
| :--- | :--- | :--- | :--- | :--- |
| `freight` | Freight '86 | `0x9C1EF98E53D915CF` | `0x3D6AAA9B` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `freightcar` | Freight Car | `0x9D6CE81487AAFE39` | `0x0AFD22A6` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `freightgrain` | Freight Grain | `0x64784D26585B4C19` | `0x264D9262` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `metromule` | Metromule | `0xFC6D3606FCE5C4B4` | `0x7C034B63` | .text movabs `0x00E05565` (+3) |
| `metrotrain2` | Metrotrain | `0x0D9CA116D9C1B64A` | `0x42CB66D8` | .text movabs `0x01931DCA` (+1) |
| `tankercar` | Tanker | `0xDDED95FD84DEC483` | `0x22EDDC30` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `train` | AML 205 | `0xB93E52D4DD9036FF` | `0x3C8E7B9D` | .text movabs `0x058F6474` |
| `traincar2` | AML C2 | `0x2B33B0680B745963` | `0x194EE929` | .text movabs `0x0178D779` (+4) |

#### `utility` (11)

| Model | Display Name | 64-bit MurmurHash3 (`0x144F66DE0`) | 32-bit JOAAT | Binary Proof (`game_scarlett_master.exe`) |
| :--- | :--- | :--- | :--- | :--- |
| `airtug` | HVY Airtug | `0xF5CCDB992CA0BFD0` | `0x5D0AAC8F` | .text movabs `0x00A34185` |
| `caddy` | Maibatsu Caddy | `0x7859CDC26928CE2D` | `0x44623884` | ASCII `0x067787BE` |
| `caddy2` | '82 Maibatsu Caddy | `0xB961DE72C18EDF77` | `0xDFF0594C` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `furrowtc2350` | Furrow TC 2350 | `0xEF09B242B682B9A9` | `0x375E35B9` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `golfcarthotrod` | '32 Vapid Golfer | `0xB59FFDA014CF5C1A` | `0x77F52591` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `muckspreader` | Mucker | `0xF3482F1C2BBA4F6F` | `0x07F1287F` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `ripley` | Brute Ripley | `0x61E7A0A5901B7F5C` | `0xCD935EF9` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `sprayer` | Sprayer | `0x87B4C6DC5B0F23AE` | `0x3A23B2A1` | .text movabs `0x05C20C1A` |
| `spreader` | Spreader | `0x93081C85322F5E40` | `0x8682A85C` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `towtruck` | '80 Interstate Yankee | `0x3F0D910B190DB6FC` | `0xB12314E0` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `tractor2` | '99 Jack Sheepe Fieldmaster | `0x384976E3228FB145` | `0x843B73DE` | MM3-64 verified (`vehicles.tsv` / GXT spec) |

#### `vans` (9)

| Model | Display Name | 64-bit MurmurHash3 (`0x144F66DE0`) | 32-bit JOAAT | Binary Proof (`game_scarlett_master.exe`) |
| :--- | :--- | :--- | :--- | :--- |
| `boxville` | Brute Boxville | `0xEFBDE46D13A6E565` | `0x898ECCEA` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `burrito` | '98 Declasse Burrito | `0x6D2E53BDC0867BE1` | `0xAFBB2CA4` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `journey` | '78 Osprey Journey | `0x21D5061307A28EDC` | `0xF8D48E7A` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `minivan` | Bravado Sojourn | `0xAFB9906D03F76A66` | `0xED7EADA4` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `rumpo` | Vapid Rumpo | `0xF1F7FF01F23FE089` | `0x4543B74D` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `speedo` | Vapid Speedo | `0xFBE64412FD712CE6` | `0xCFB3870C` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `taco` | Brute Taco Van | `0x17CBD2686317A450` | `0x744CA80D` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `youga2` | '74 Bravado Youga | `0x9694FFEC76339500` | `0x3D29CD2B` | MM3-64 verified (`vehicles.tsv` / GXT spec) |
| `yougaxl` | '79 Bravado Youga XL | `0x96E180FBD7265F71` | `0x1779BDF3` | MM3-64 verified (`vehicles.tsv` / GXT spec) |

#### `variants_damage` (2)

| Model | Display Name | 64-bit MurmurHash3 (`0x144F66DE0`) | 32-bit JOAAT | Binary Proof (`game_scarlett_master.exe`) |
| :--- | :--- | :--- | :--- | :--- |
| `bus2_dmg` | bus2_dmg | `0x04183F18C5BB63B7` | `0xD7855A4D` | .text movabs `0x038573D4` |
| `bus2_frag` | bus2_frag | `0x8B94586263CA99C1` | `0xAC0EBE9C` | .text movabs `0x038573AA` |

### 2.3 Binary-Only Extra / Legacy Vehicle Hashes in `.text` (`5`)

| Model | 64-bit MurmurHash3 | `.text` RVAs | Notes |
| :--- | :--- | :--- | :--- |
| `comet` | `0xC39F87F8ECBDA3FB` | `0x030133B4` | Passed to 0x143011D30 (slot 0xB); not in vehicles.tsv (replaced by comet7/cometretro in 1.0.2.1). |
| `fbi` | `0x4E8641A568EE2D15` | `0x03013334` | Passed to 0x143011D30 (slot 0x9); legacy GTA V reference. |
| `hydra` | `0xE056CAF6ED883052` | `0x00565594` | Compared against [CBaseModelInfo+0x60] at 0x14056559E (VTOL check); legacy GTA V reference. |
| `insurgent` | `0xCD057BC2593D22F6` | `0x00F84668`, `0x0336464A` | Compared against [CBaseModelInfo+0x60] (armored seating/door rule); legacy GTA V reference. |
| `insurgent2` | `0xC5E4AEB024EF5932` | `0x00F84677`, `0x03364654` | Paired with insurgent check at 0x140F84677; legacy GTA V reference. |

### 2.4 `VEHICLE::` Customization Natives Disassembly (`1.0.2.1`)

All **1,042** native handlers in the `VEHICLE` translation unit (`0x04A7E000..0x04A98000`) are named (`0` unnamed), proving that **32** classic GTA V integer-index customization natives were removed and replaced by GTA VI's 32-bit shop-item database (`CVehicleModComponent` @ `0x144E68150`).

**Removed Classic GTA V Customization Natives (Absent in `1.0.2.1`):**

`SET_VEHICLE_COLOURS`, `GET_VEHICLE_COLOURS`, `SET_VEHICLE_CUSTOM_PRIMARY_COLOUR`, `SET_VEHICLE_CUSTOM_SECONDARY_COLOUR`, `GET_VEHICLE_CUSTOM_PRIMARY_COLOUR`, `GET_VEHICLE_CUSTOM_SECONDARY_COLOUR`, `CLEAR_VEHICLE_CUSTOM_PRIMARY_COLOUR`, `CLEAR_VEHICLE_CUSTOM_SECONDARY_COLOUR`, `SET_VEHICLE_EXTRA_COLOURS`, `GET_VEHICLE_EXTRA_COLOURS`, `SET_VEHICLE_EXTRA_COLOUR_5`, `SET_VEHICLE_EXTRA_COLOUR_6`, `GET_VEHICLE_MOD_KIT`, `SET_VEHICLE_MOD`, `GET_VEHICLE_MOD`, `TOGGLE_VEHICLE_MOD`, `IS_TOGGLE_MOD_ON`, `SET_VEHICLE_WHEEL_TYPE`, `GET_VEHICLE_WHEEL_TYPE`, `SET_VEHICLE_WINDOW_TINT`, `GET_VEHICLE_WINDOW_TINT`, `SET_VEHICLE_NEON_ENABLED`, `SET_VEHICLE_NEON_COLOUR`, `SET_VEHICLE_XENON_LIGHT_COLOR_INDEX`, `SET_VEHICLE_NUMBER_PLATE_TEXT`, `GET_VEHICLE_NUMBER_PLATE_TEXT`, `SET_VEHICLE_NUMBER_PLATE_TEXT_INDEX`, `GET_VEHICLE_NUMBER_PLATE_TEXT_INDEX`, `SET_VEHICLE_LIVERY`, `GET_VEHICLE_LIVERY`, `SET_VEHICLE_EXTRA`, `SET_VEHICLE_DEFORMATION_FIXED`

**Verified Present `1.0.2.1` Customization Natives (`57` Disassembled):**

| Native | Hash | RVA | Impl VA | Exact Arg Cell Layout | Return | Notes |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `VEHICLE::SET_VEHICLE_MOD_KIT` | `0x3A33F4F946FA55EE` | `0x04A93DF0` | `0x144A9CCF0` | `+0x00` Vehicle (16B handle), `+0x10` i32 modKitIndex | `void` | Selects active mod kit on CVehicleModComponent (0x144E68150). |
| `VEHICLE::_ADD_MOD_ITEM_TO_VEHICLE` | `0xF8D9720AB9633C40` | `0x04A7E390` | `0x144ABE000` | `+0x00` Vehicle (16B handle), `+0x10` u32 modItemHash | `void` | Resolves CVehicleModComponent and calls ApplyVehicleModItem (0x143D1E490). Replaces GTA V SET_VEHICLE_MOD / paint / wheel / neon setters. |
| `VEHICLE::_REMOVE_MOD_ITEM_FROM_VEHICLE` | `0xBAF45734DD937C4E` | `0x04A8CF40` | `0x144AA5360` | `+0x00` Vehicle (16B handle), `+0x10` u32 modItemHash | `void` | Removes a shop-item mod hash from CVehicleModComponent. |
| `VEHICLE::_IS_MOD_INSTALLED_ON_VEHICLE` | `0x2A3EF9B7C56C783A` | `0x04A89070` | `0x144AA8440` | `+0x00` Vehicle (16B handle), `+0x10` u32 modItemHash | `BOOL` | Returns true if the 32-bit shop mod item hash is currently installed. |
| `VEHICLE::_PRELOAD_MOD_ITEM_ASSET` | `0x813BB26FB97959B2` | `0x04A8C600` | `0x144AA5870` | `+0x00` u32 modItemHash | `void` | Requests streaming preload for a 32-bit mod item asset. |
| `VEHICLE::_GET_MOD_KIT_ITEMS` | `0x16622DEA083F0D14` | `0x04A84550` | `0x144AB00A0` | `+0x00` Vehicle (16B handle), `+0x10` u64 outItemSetOrArrayPtr | `BOOL` | Reads fitted kit hash [modComp+0x2E0], queries global mod-kit catalog, writes available mod item hashes. |
| `VEHICLE::_GET_MOD_ITEMS_ON_VEHICLE` | `0xA94B764BC661FD57` | `0x04A844F0` | `0x144AB04A0` | `+0x00` Vehicle (16B handle), `+0x10` u64 outItemSetPtr | `void` | Enumerates all currently fitted mod item hashes on the vehicle. |
| `VEHICLE::_GET_MOD_ITEMS_FOR_SLOT` | `0x0E0FD900737C79F8` | `0x04A84430` | `0x144AB0790` | `+0x00` Vehicle (16B handle), `+0x10` u32 slotHash, `+0x18` u64 filter, `+0x20` u64 outItemsPtr | `void` | Lists catalog mod items valid for a vehicle slot. |
| `VEHICLE::_GET_MOD_ITEMS_IN_SLOT_ON_VEHICLE` | `0xE51D7285C47A12D1` | `0x04A84490` | `0x144AB0620` | `+0x00` Vehicle (16B handle), `+0x10` u32 slotHash, `+0x18` u64 outItemsPtr | `void` | Gets installed mod items within a given slot hash. |
| `VEHICLE::_GET_MOD_SLOTS_FOR_VEHICLE` | `0x2E5604C482904422` | `0x04A845C0` | `0x144AAFF30` | `+0x00` Vehicle (16B handle), `+0x10` u64 outSlotsPtr | `void` | Enumerates all valid 32-bit slot hashes for the vehicle. |
| `VEHICLE::_GET_CURRENT_MOD_ITEM_IN_SLOT_ON_VEHICLE` | `0x5F92584040AFFA8B` | `0x04A82780` | `0x144AB35E0` | `+0x00` Vehicle (16B handle), `+0x10` u32 slotHash | `u32` | Returns currently installed 32-bit mod item hash in the specified slot. |
| `VEHICLE::_GET_VEHICLE_MOD_CATEGORY_FROM_ITEM` | `0x40A1B1F0CA052032` | `0x04A86B80` | `0x144AAAE80` | `+0x00` u32 modItemHash | `i32` | Returns category enum/hash for a mod item. |
| `VEHICLE::_GET_VEHICLE_MOD_ITEM_SLOT` | `0xAC7E989CA0303B7A` | `0x04A86C40` | `0x144AAADF0` | `+0x00` u32 modItemHash | `u32` | Returns slot hash for a mod item. |
| `VEHICLE::_GET_VEHICLE_MOD_FLAG` | `0x49332DB0E89E355E` | `0x04A86BE0` | `0x144AAAE20` | `+0x00` Vehicle (16B handle), `+0x10` u32 flagHashOrIndex | `BOOL` | Queries a mod component flag on the vehicle. |
| `VEHICLE::_GET_VEHICLE_MODEL_SLOT_ITEMS` | `0xC08ADF8833F50C7F` | `0x04A86D50` | `0x144AAAB00` | `+0x00` u32 modelItemOrSpecHash, `+0x08` u32 slotHash, `+0x10` u64 outItemsPtr | `BOOL` | Queries slot items for a vehicle model/spec item hash. |
| `VEHICLE::_GET_MOD_ITEM_LINKED_ITEMS` | `0x59D18972BBE09530` | `0x04A843D0` | `0x144AB0A20` | `+0x00` u32 modItemHash, `+0x08` u64 outItemsPtr | `BOOL` | Returns linked mod items for a mod item hash. |
| `VEHICLE::_GET_VEHICLE_CHILD_MOD_ITEMS` | `0xA10B60B3B7652E54` | `0x04A86220` | `0x144AAC270` | `+0x00` u32 modItemHash, `+0x08` u64 outItemsPtr | `BOOL` | Returns child mod items for a mod item hash. |
| `VEHICLE::_GET_DEPENDENT_PARTS_FOR_VEHICLE_MOD_ITEM` | `0xD41444646B7800A2` | `0x04BF3E50` | `0x144C08A50` | `+0x00` Vehicle (16B handle), `+0x10` u32 modItemHash, `+0x18` u64 p2, `+0x20` u64 outPtr | `BOOL` | Returns dependent parts for a mod item on a vehicle. |
| `VEHICLE::_IS_MOD_ITEM_FOR_CHASSIS_SLOT` | `0x6926DC255AACE5BE` | `0x04A890D0` | `0x144AA8370` | `+0x00` u32 modItemHash | `BOOL` | Checks whether a mod item targets a chassis slot. |
| `VEHICLE::_GET_PURCHASABLE_PAINT_RGB` | `0xCC9674C536710C5C` | `0x04A858D0` | `0x144AADA80` | `+0x00` u32 paintItemHash, `+0x08` i32* outR, `+0x10` i32* outG, `+0x18` i32* outB | `BOOL` | Looks up paint item hash in global paint catalog and writes RGB channels. Note: direct primary/secondary RGB setters were removed in favor of shop paint items via _ADD_MOD_ITEM_TO_VEHICLE. |
| `VEHICLE::_SET_INTERIOR_DIRT_COLOUR` | `0xF572D40E6E37C972` | `0x04A90010` | `0x144AA19C0` | `+0x00` Vehicle (16B handle), `+0x10` i32 r, `+0x18` i32 g, `+0x20` i32 b | `void` | Validates (r|g|b) <= 0xFF and updates CVehicleDrawHandler shader extension (0x144F56F90). |
| `VEHICLE::GET_VEHICLE_PLATE_TYPE` | `0x326D86CE4371B078` | `0x04A87090` | `0x144AAA7A0` | `+0x00` Vehicle (16B handle) | `i32` | Returns license plate type enum. Note: SET_VEHICLE_NUMBER_PLATE_TEXT / INDEX do not exist in 1.0.2.1. |
| `VEHICLE::_RESET_VEHICLE_NUMBER_PLATE_TEXT` | `0x627BE048D91DF1C7` | `0x04A8D8A0` | `0x144AA4AB0` | `+0x00` Vehicle (16B handle) | `void` | Resets vehicle license plate text to generated default. |
| `VEHICLE::SET_VEHICLE_DIRT_LEVEL` | `0x116EA2F58A73CB9F` | `0x04A92AA0` | `0x145E8B700` | `+0x00` Vehicle (16B handle), `+0x10` f32 dirtLevel | `void` | Sets exterior dirt level (0.0 = spotless, 15.0 = max). |
| `VEHICLE::GET_VEHICLE_DIRT_LEVEL` | `0x08DEC77710F86AAA` | `0x04A863A0` | `0x144AAC0E0` | `+0x00` Vehicle (16B handle) | `f32` | Returns current exterior dirt level. |
| `VEHICLE::_SET_INTERIOR_DIRT_LEVEL` | `0x5575CDEB38C8B5A0` | `0x04A90070` | `0x144AA1930` | `+0x00` Vehicle (16B handle), `+0x10` f32 level | `void` | Sets interior cabin dirt level. |
| `VEHICLE::_GET_INTERIOR_DIRT_LEVEL` | `0x5F025CB9FDEB6D7D` | `0x04A83710` | `0x144AB1F00` | `+0x00` Vehicle (16B handle) | `f32` | Returns interior cabin dirt level. |
| `VEHICLE::_RESET_ALL_VEHICLE_DIRT` | `0x64F3F1110638A77E` | `0x04A8D7A0` | `0x144AA4B50` | `+0x00` Vehicle (16B handle) | `void` | Resets both exterior and interior dirt/mud accumulation. |
| `VEHICLE::_TRIGGER_LOCALIZED_DIRT_AT_COORD` | `0xB9B374CC2F030170` | `0x04A96390` | `0x144A99720` | `+0x00` Vehicle (16B handle), `+0x10` Vector3 (packed 16B), `+0x20` f32 radius, `+0x28` BOOL p3 | `void` | Applies localized dirt/splatter around a world/local coordinate. |
| `VEHICLE::_GET_VEHICLE_WINDOW_TINT` | `0x7B4F18B61EF608EC` | `0x04A87500` | `0x144AAA4C0` | `+0x00` Vehicle (16B handle) | `i32` | Returns active window tint index/hash. Note: SET_VEHICLE_WINDOW_TINT was removed (window tint is applied as a shop mod item). |
| `VEHICLE::SET_VEHICLE_SIREN` | `0xBF8DB1700AE93DC1` | `0x04A94660` | `0x144A9C510` | `+0x00` Vehicle (16B handle), `+0x10` BOOL toggle | `void` | Does not turn the siren on: only flips bit 5 of CVehicleECS_C11 + 0x18. Use VEHICLE::_SET_VEHICLE_SPECIAL_LIGHTS (0x1B9107B9A2DDFF65). |
| `VEHICLE::IS_VEHICLE_SIREN_ON` | `0x2BD8340A7E0612F6` | `0x04A8A7E0` | `0x144AA6E70` | `+0x00` Vehicle (16B handle) | `BOOL` | Returns true if emergency siren is active. |
| `VEHICLE::IS_VEHICLE_SIREN_AUDIO_ON` | `0xC32047AEEAF9E21B` | `0x04A8A780` | `0x144AA6EC0` | `+0x00` Vehicle (16B handle) | `BOOL` | Returns true if siren audio (not just lights) is playing. |
| `VEHICLE::SET_VEHICLE_HAS_MUTED_SIRENS` | `0xA8F21F3C1960BF50` | `0x04A93600` | `0x14213B6B0` | `+0x00` Vehicle (16B handle), `+0x10` BOOL muted | `void` | Mutes/unmutes siren audio while keeping lightbar active. |
| `VEHICLE::_SET_EMERGENCY_VEHICLE_SIREN_STATE` | `0x23E82748BCEE97B8` | `0x04A8F360` | `0x144AA26A0` | `+0x00` Vehicle (16B handle), `+0x10` i32 state, `+0x18` i32 p2, `+0x20` i32 p3 | `void` | Sets granular emergency siren state (wail/yelp/priority/lightbar). |
| `VEHICLE::_IS_VEHICLE_IN_SIREN_STATE` | `0x72108D977846C5D0` | `0x04A8A280` | `0x144AA7640` | `+0x00` Vehicle (16B handle), `+0x10` i32 stateOrBool | `BOOL` | Static: looks misnamed. Tests an indicator light group, 0xE91D4563 (left) if the argument is non-zero, else 0xF9C8D7FC (right), not the siren state. |
| `VEHICLE::SET_VEHICLE_LIGHTS` | `0x6AD351829D60F5F1` | `0x04A93C10` | `0x1458E01F0` | `+0x00` Vehicle (16B handle), `+0x10` i32 mode | `void` | Sets headlight mode (0=auto, 1=off, 2=on, 3=force on, 4=force off). |
| `VEHICLE::SET_VEHICLE_FULLBEAM` | `0x9408EC238C9C66B2` | `0x04A93480` | `0x144A9D610` | `+0x00` Vehicle (16B handle), `+0x10` BOOL toggle | `void` | Toggles high-beam headlights. |
| `VEHICLE::_SET_LIGHTS_STATE` | `0x322DBCF7D628E999` | `0x04A90310` | `0x144AA1640` | `+0x00` Vehicle (16B handle), `+0x10` i32 lightGroup, `+0x18` BOOL enabled, `+0x20` i32 p3, `+0x28` i32 p4 | `void` | Sets per-group vehicle lighting state. |
| `VEHICLE::_GET_LIGHTS_STATE` | `0x67AB7A0838693A63` | `0x04A83F70` | `0x144AB14C0` | `+0x00` Vehicle (16B handle), `+0x10` i32 lightGroup | `BOOL` | Queries per-group vehicle lighting state. |
| `VEHICLE::_SET_HEADLIGHT_STATE_OF_VEHICLE` | `0x4F5D183C846CFE99` | `0x04A8FB40` | `0x145E8B870` | `+0x00` Vehicle (16B handle), `+0x10` i32 p1, `+0x18` i32 p2, `+0x20` i32 p3 | `void` | Sets detailed headlight state flags. |
| `VEHICLE::_GET_HEADLIGHT_STATE` | `0x869C1F4818C690F1` | `0x04A83380` | `0x144AB2360` | `+0x00` Vehicle (16B handle) | `i32` | Returns headlight state bitmask/enum. |
| `VEHICLE::_SET_VEHICLE_ALL_LIGHTS_ON` | `0x330984446DA4D737` | `0x04A91C00` | `0x145BB29F0` | `+0x00` Vehicle (16B handle), `+0x10` BOOL toggle | `void` | Forces all vehicle lights on/off. |
| `VEHICLE::SET_VEHICLE_INTERIORLIGHT` | `0x0A0EB658A09199B2` | `0x04A939D0` | `0x144A9D290` | `+0x00` Vehicle (16B handle), `+0x10` BOOL toggle | `void` | Toggles interior dome/cabin light. |
| `VEHICLE::_SHIFT_VEHICLE_INTERIOR_LIGHT_INTENSITY` | `0xAB0EAE71BC5183FC` | `0x04A95500` | `0x144A9AF90` | `+0x00` Vehicle (16B handle), `+0x10` f32 intensity | `void` | Modulates interior light shader intensity via CVehicleDrawHandler. |
| `VEHICLE::SET_VEHICLE_INDICATOR_LIGHTS` | `0x1561A233A564614A` | `0x04A938A0` | `0x144A9D340` | `+0x00` Vehicle (16B handle), `+0x10` BOOL turnSignal (0=right, non-zero=left), `+0x18` BOOL toggle | `void` | Note: stub evaluates cmp dword [rax+0x10], 0; setne dl (treats p1 as bool right/left). |
| `VEHICLE::SET_VEHICLE_TYRES_CAN_BURST` | `0xCAEF901A142F5B16` | `0x04A94D40` | `0x144A9BB90` | `+0x00` Vehicle (16B handle), `+0x10` BOOL canBurst | `void` | Pass false for bulletproof tyres globally. |
| `VEHICLE::_SET_VEHICLE_TYRE_BULLETPROOF` | `0x066BB7701A1F08A3` | `0x04A94C10` | `0x144A9BEF0` | `+0x00` Vehicle (16B handle), `+0x10` i32 tyreIndex, `+0x18` BOOL bulletproof | `void` | Per-wheel bulletproof tyre setter. |
| `VEHICLE::_SET_TYRE_PRESET` | `0x26C8AB6462ED073B` | `0x04A91850` | `0x144A9F860` | `+0x00` Vehicle (16B handle), `+0x10` u32 tyrePresetHash | `void` | Applies a tyre preset hash to the vehicle. |
| `VEHICLE::SET_VEHICLE_TYRE_FIXED` | `0xE96DF8FD94B93678` | `0x04A94CE0` | `0x144A9BD80` | `+0x00` Vehicle (16B handle), `+0x10` i32 tyreIndex | `void` | Repairs a burst tyre by wheel index. |
| `VEHICLE::SET_VEHICLE_FIXED` | `0x562E51A9867EED7D` | `0x04A93300` | `0x144A9D780` | `+0x00` Vehicle (16B handle) | `void` | Fully repairs vehicle body, engine, windows, and deformation. |
| `VEHICLE::IS_VEHICLE_EXTRA_TURNED_ON` | `0xDAE82BAE3137EEBD` | `0x04A8A040` | `0x144AA7860` | `+0x00` Vehicle (16B handle), `+0x10` i32 extraId | `BOOL` | Queries whether an extra part is enabled. Note: SET_VEHICLE_EXTRA was removed in 1.0.2.1. |
| `VEHICLE::_HAS_NITROUS` | `0xCAC43A3DF62352DD` | `0x04A88170` | `0x144AA94D0` | `+0x00` Vehicle (16B handle) | `BOOL` | Checks CVehiclePowertrainComponent (0x1450572A0) [comp+0xA8] > 0.0f. |
| `VEHICLE::IS_NITROUS_ACTIVE` | `0x6A3A984C13B3B0E7` | `0x04A89130` | `0x144AA8320` | `+0x00` Vehicle (16B handle) | `BOOL` | Reads byte [comp+0xAC]. |
| `VEHICLE::_SET_NITROUS_LEVEL` | `0xF8608BD96BB7A1E7` | `0x04A907B0` | `0x144AA0F10` | `+0x00` Vehicle (16B handle), `+0x10` f32 normalizedLevel | `void` | Writes [comp+0xA4] = normalizedLevel * [comp+0xA8]. |
| `VEHICLE::_OVERRIDE_NITROUS_CAPACITY` | `0x20040CD6E8318D64` | `0x04A8C300` | `0x144AA5B50` | `+0x00` Vehicle (16B handle), `+0x10` f32 capacity | `void` | Writes [comp+0xA8] = capacity (enables nitrous on any vehicle when > 0). |
| `VEHICLE::MODIFY_VEHICLE_TOP_SPEED` | `0x8B353295CA526C73` | `0x04A8BE20` | `0x144AA60F0` | `+0x00` Vehicle (16B handle), `+0x10` f32 percentageDelta | `void` | Adjusts top-speed / power multiplier. |

---

## 3. Verified Leonida Map Bounds & Landmarks (`1.0.2.1`)

### 3.1 Debug Teleport Table Audit

Exhaustive scan of `.rdata` and `.data` for `(const char* name, float x, y, z)` struct tables confirms **0** plain-text debug warp tables exist in the stripped `master` executable (`game_scarlett_master.exe`). All map bounds and coordinates below are proven directly from x64 SIMD `Vec3V` constants in `.rdata` and their referencing functions in `.text`.

### 3.2 Hardcoded Engine & Playable Map Bounds

| Bound | Min | Max | `.rdata` RVAs | Code Ref VA | Binary Proof |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **Leonida Playable Map XY Clamp** | `[-10156.0, -8574.0]` | `[4712.0, 10742.0]` | `0x06164600`, `0x06164610` | `0x142949508` | 0x142949508..0x142949532 clamps XY via vmovddup xmm1, [0x146164600] (-10156, -8574) and vmovsd xmm3, [0x146164610] (4712, 10742). |
| **Expanded Engine World Limits (Camera/Entity)** | `[-131072.0, -131072.0, -6800.0]` | `[131072.0, 131072.0, 10800.0]` | `0x06178EB0`, `0x06178EC0` | `0x1452DBAEF` | Initialized into 0x1498C1380/0x1498C1390 by 0x1452DBAB0; checked by 0x144A24974 before logging 'The active camera is positioned outside the (expanded) world limits (%f, %f, %f)' (.rdata:0x06789D90). |
| **Ped Spawn XY Validation & Auto-Ground Z Sentinel** | `|x|,|y| < 32768.0` | `z <= -200.0 probes ground` | `0x0615DD34`, `0x0615E410` | `0x144BED636` | ValidatePedModelAndSpawn (0x144BED600) rejects |x|>=32768 or |y|>=32768 and invokes FindGroundZ (0x140FDBA70) when z <= -200.0. |

### 3.3 Binary-Verified Leonida 3D Coordinates & Landmarks (`20`)

Every coordinate below sits squarely inside the playable Leonida XY clamp `[-10156, +4712] × [-8574, +10742]` and was verified by disassembling its `.text` consumer (accounting for MSVC's negated `vaddps` pattern `pos + (-target)` vs direct `vsubps`/`vcmpleps`).

| ID | Region | X | Y | Z | Safe Z | `.rdata` RVA | Code Ref VA | Kind & Binary Proof |
| :--- | :--- | ---: | ---: | ---: | ---: | :--- | :--- | :--- |
| `vice_keys_east_waterfront_override` | Vice Keys (East Waterfront) | `-998.343` | `-5725.017` | `-0.106` | `4.0` | `0x0616B970` | `0x140451FB5` | **surface_position_and_normal_override**: Direct Vec3V load + unit surface normal (-0.014, -0.013, 1.000) @ 0x14616B980 for entity hash 0xA32DFBB9EEE78AF6 / 0x7D7C88C0. Same southern Vice Keys latitude (Y~-5725) as live-verified Vice Keys (-2275.58, -5708.98). |
| `vice_keys_north_5m_trigger` | Vice Keys (North) | `-2307.000` | `-5498.000` | `0.000` | `10.0` | `0x0617B8A0` | `0x14433DE2D` | **sphere_trigger_negated_vaddps**: 0x14433DE2D executes vaddps xmm0, pos, (+2307.0, +5498.0, 0.0) and checks dist^2 <= 25.0 (5m radius) -> target = (-2307.0, -5498.0, 0.0), only 213m north of live-verified Vice Keys (-2275.58, -5708.98, 4.33). |
| `south_coast_midpoint_trigger` | South Coast / Southern Beach | `-2990.500` | `-4120.800` | `2.600` | `4.0` | `0x061767E0` | `0x144F075C3` | **midpoint_sphere_negated_vfmadd**: 0x144F075C3 computes 0.5*(p1+p2) + (+2990.5, +4120.8, -2.6) and tests dist^2 < 4.0 (2m radius) -> target = (-2990.5, -4120.8, +2.6), 441m south-southeast of live-verified South Coast (-3066.57, -3686.25, 2.28). |
| `west_south_coast_trigger` | West South Coast / Grassrivers Edge | `-4495.000` | `-3739.000` | `5.000` | `6.5` | `0x06180650` | `0x1402B23F2` | **sphere_trigger_vsubps**: 0x1402B23F2 executes vsubps (-4495.0, -3739.0, 5.0) - pos and checks dist^2 <= 100.0 (10m radius). |
| `south_central_building_portal_a` | South-Central Leonida / Vice City South | `-1745.370` | `-1799.070` | `5.400` | `6.0` | `0x06176710` | `0x143A54468` | **oriented_3d_box_trigger**: Calls 0x14433E5C0 with center (-1745.37, -1799.07, 5.40), half-extents (2.70, 0.44, 1.00) @ 0x146176720, yaw -2.20 rad. |
| `south_central_building_portal_b` | South-Central Leonida / Vice City South | `-1738.350` | `-1789.550` | `5.400` | `6.0` | `0x06176730` | `0x143A5456A` | **oriented_3d_box_trigger**: Paired doorway/portal 11.8m from portal_a; calls 0x14433E5C0 with extents (3.41, 0.52, 1.00) @ 0x146176740, yaw -2.21 rad. |
| `central_vice_coast_override` | Central Leonida / Vice City | `-1102.213` | `789.837` | `4.382` | `5.5` | `0x0616B950` | `0x140451F5C` | **surface_position_and_normal_override**: Direct Vec3V load + unit surface normal (-0.008, 0.022, 1.000) @ 0x14616B960 for entity hash 0xC1D9B34869AE5BA6 / 0x9C46D824. |
| `central_elevated_structure_box` | Central Leonida / Vice City Urban | `-1335.050` | `628.400` | `27.500` | `28.0` | `0x0616C470` | `0x1403CF922` | **aabb_volume**: Static AABB min (-1337.7, 625.0, 26.0) @ 0x14616C470 and max (-1332.4, 631.8, 29.0) @ 0x14616C480 initialized into 0x1480123F0..0x148012400. |
| `vice_metro_east_box` | Vice City / Eastern Metro | `-488.000` | `1252.000` | `5.500` | `6.5` | `0x061766A0` | `0x143A4EC69` | **oriented_3d_box_trigger**: Calls 0x14433E5C0 with center (-488.0, 1252.0, 5.5), extents (5.5, 5.0, 3.0) @ 0x1461766B0. |
| `vice_north_10m_trigger` | Vice City North | `-1056.000` | `1340.000` | `5.000` | `6.5` | `0x0615D2E0` | `0x140AAC691` | **cylinder_trigger_negated_vaddps**: 0x140AAC691 executes vaddps xmm2, pos, (+1056.0, -1340.0, -5.0), checks |dz| <= 3.0 and dist_xy^2 <= 100.0 (10m radius) -> target = (-1056.0, +1340.0, +5.0). |
| `west_central_prop_trigger` | West-Central Leonida | `-3864.000` | `761.000` | `5.000` | `6.5` | `0x06171680` | `0x1434F4619` | **model_proximity_negated_vaddps**: Checks [CBaseModelInfo+0x60] == 0xD824844D21A18524 and vaddps pos + (+3864.0, -761.0, -5.0) dist_xy^2 < 225.0 (15m radius) -> target = (-3864.0, +761.0, +5.0). |
| `east_bay_reference_point` | East Leonida / Vice Beach South | `123.020` | `-1631.720` | `0.000` | `15.0` | `0x06178710` | `0x1401FA017` | **proximity_check_negated_vaddps**: 0x1401FA017 executes vaddps pos + (-123.02, +1631.72, 0.0) -> target = (+123.02, -1631.72, 0.0). |
| `downtown_high_altitude_point` | Central-East Leonida (High Elevation / Tower) | `-16.900` | `-905.000` | `184.000` | `185.0` | `0x06178720` | `0x1401FA041` | **cylinder_check_negated_vaddps**: 0x1401FA041 executes vaddps pos + (+16.9, +905.0, -184.0), checks dist_xy^2 < 256.0 (16m radius) and |z - 184.0| < 3.0 -> target = (-16.9, -905.0, +184.0). |
| `north_inland_corridor_point` | Northern Inland (Ambrosia / Port Gellhorn Corridor) | `-3028.180` | `3960.150` | `28.710` | `30.0` | `0x061765B0` | `0x145907184` | **sphere_trigger_vsubps**: 0x145907184 executes vsubps (-3028.18, 3960.15, 28.71) - pos and checks dist^2 > 1.44 (1.2m radius, w=1.200). |
| `northwest_highlands_pair` | Northwest Leonida Highlands | `-5366.200` | `3482.300` | `66.800` | `68.0` | `0x062F70C0` | `0x14282166F` | **2_point_array**: 0x14282166F loads 2-element Vec3V array (-5366.2, 3482.3, 66.8) and (-5364.3, 3483.4, 66.8) via vmovups ymm0 into 0x1478AFA90. |
| `northwest_facility_3_aabbs` | Far Northwest Leonida (Port Gellhorn Area) | `-6373.700` | `3844.000` | `16.600` | `17.5` | `0x06176960` | `0x143A84D8E` | **triple_aabb_volume**: Three adjacent 4x4x4m AABBs checked sequentially via vcmpleps in 0x143A81A70 (guarded by model/id check 0x23CCE). |
| `northern_mountain_peak_point` | Northern Mountains (Mount Kalaga Area) | `-2868.000` | `6081.000` | `154.000` | `156.0` | `0x06174D40` | `0x140A84F90` | **aabb_point_containment**: 0x140A84F90 tests entity bounding box containment of (-2868.0, 6081.0, 154.0) (highest verified terrestrial Z=154m). |
| `deep_ocean_aabb_sw` | Southwest Deep Ocean Floor | `-8767.408` | `-6753.329` | `-45.152` | `5.0` | `0x0615FE00` | `0x1410A4DEC` | **underwater_aabb_override**: 2D/3D AABB check in 0x1410A4A10 (water/submersion override 1 of 3). |
| `deep_ocean_aabb_ne` | Northeast Offshore / Deep Water | `845.288` | `5491.243` | `-30.111` | `5.0` | `0x0615FE20` | `0x1410A4E39` | **underwater_aabb_override**: 2D/3D AABB check in 0x1410A4A10 (water/submersion override 2 of 3). |
| `deep_ocean_aabb_w` | Far West Deep Ocean Floor | `-9674.640` | `3353.854` | `-31.368` | `5.0` | `0x0615FE40` | `0x1410A4E5D` | **underwater_aabb_override**: 2D/3D AABB check in 0x1410A4A10 (water/submersion override 3 of 3). |

### 3.4 Live Xbox Series `1.0.2.1` Gameplay Reference Anchors

| Name | X | Y | Z | Source |
| :--- | ---: | ---: | ---: | :--- |
| Vice Keys / Waterfront | `-2275.58` | `-5708.98` | `4.33` | vise-menu live Xbox Series 1.0.2.1 telemetry (plugins/vise-menu/src/trainer.cpp) |
| South Coast / Beach | `-3066.57` | `-3686.25` | `2.28` | vise-menu live Xbox Series 1.0.2.1 telemetry (plugins/vise-menu/src/trainer.cpp) |

