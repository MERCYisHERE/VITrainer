# Wanted / witness PSIN schemas (`1.0.2.1`)

Queried `data_rpf_all_schemas.json` (2,106 `data.rpf` PSIN blobs, 4,074 structs, 15,039 members, 858 enums, 220 bitset rows) and `joaat_dict.json`. Source archive recorded in the schema file: `F:\gta6\GTA6.Xbox.v1.0.2.1-CYBERLEEK\data.rpf`. Binary is `game_scarlett_master.exe`. Names are joaat hits. A hash with no dictionary string stays `_0x...`.

`WitnessInformation` (`0x2DD328F8`) is a member name, type `struct`. It is not its own structure hash. Two layouts are stored under that member. `0x1F112A50` is value 3 of enum `0xABAF2708`, the bitset `Flags` points at on the 28-byte record.

## Mike hashes

| Hash | joaat | Where |
| :--- | :--- | :--- |
| `0x2DD328F8` | `WitnessInformation` | Member, type `struct`. Targets `0x7220F025` or `0x63AC9197`. |
| `0x7220F025` | (none) | Struct, 28 bytes. The `Flags` + `NumWitnesses` record. |
| `0x4B621302` | `Flags` | Member, type `bitset`. On `0x7220F025` the set hash is `0xABAF2708`. A separate bitset row uses set `0xFD8BC972` at offset 8 (`Interior` / `Exterior`). |
| `0xABAF2708` | (none) | Enum, 8 values. Bitset definition for witness `Flags`. |
| `0x1F112A50` | (none) | Enum value 3 of `0xABAF2708`. |

## `0x7220F025` (28 bytes)

Parent: `0xD78E0526` (2,848 bytes), member `WitnessInformation` at `+16`, runtime 5, extra `0x7220F025`.

| Offset | Hash | Name | Type | Runtime | Extra |
| ---: | :--- | :--- | :--- | ---: | :--- |
| 0 | `0x4B621302` | `Flags` | bitset | 101 | `0xABAF2708` |
| 4 | `0xD409003F` | `_0xD409003F` | hash | 74 | `0x00000000` |
| 8 | `0xBE0E8CAB` | `_0xBE0E8CAB` | bitset | 101 | `0xCB4C5CEA` |
| 12 | `0x06E121B6` | `_0x06E121B6` | bitset | 101 | `0x3E99095C` |
| 16 | `0xE5D76982` | `_0xE5D76982` | i32 | 20 | `0x00000000` |
| 20 | `0xBD88529D` | `_0xBD88529D` | i32 | 20 | `0x00000000` |
| 24 | `0xDC24C000` | `NumWitnesses` | i32 | 20 | `0x00000000` |

`0xD78E0526` also has `Dispatch` (`0xD60C5E95`, struct, `+140`, extra `0x1056B1B4`) and `MinWantedLevel` (`0x1C03C588`, enum, `+176`, extra `0xA39BE1FE` = `eWantedLevel`). Its own `Flags` at `+12` uses set `0x8C6BE1B4`, not `0xABAF2708`.

## Sibling witness record `0x63AC9197` (40 bytes)

Parent: `0x6E800F32` (256 bytes), `WitnessInformation` at `+12`, extra `0x63AC9197`. Same counters and the same three set hashes, split across two bitset members each.

| Offset | Hash | Name | Type | Extra |
| ---: | :--- | :--- | :--- | :--- |
| 0 | `0x9FA87A89` | `_0x9FA87A89` | bitset | `0xABAF2708` |
| 4 | `0x9C2807D8` | `_0x9C2807D8` | bitset | `0xABAF2708` |
| 8 | `0xD409003F` | `_0xD409003F` | hash | `0x00000000` |
| 12 | `0x33F9267D` | `_0x33F9267D` | bitset | `0xCB4C5CEA` |
| 16 | `0x63F72A7A` | `_0x63F72A7A` | bitset | `0xCB4C5CEA` |
| 20 | `0xB92BC0AB` | `_0xB92BC0AB` | bitset | `0x3E99095C` |
| 24 | `0x6BF2A53A` | `_0x6BF2A53A` | bitset | `0x3E99095C` |
| 28 | `0xE5D76982` | `_0xE5D76982` | i32 | `0x00000000` |
| 32 | `0xBD88529D` | `_0xBD88529D` | i32 | `0x00000000` |
| 36 | `0xDC24C000` | `NumWitnesses` | i32 | `0x00000000` |

`0x6E800F32` also has `Dispatch` at `+160` (extra `0x03D403FC`) and two unnamed `eWantedLevel` enums at `+212` (`0xC5B45AFB`) and `+216` (`0x52C2FB10`).

## Bitsets

`Flags` on `0x7220F025` is runtime 101, definition enum `0xABAF2708`:

| Value | Hash | joaat |
| ---: | :--- | :--- |
| 0 | `0xDCD52244` | (none) |
| 1 | `0xDC069DAD` | (none) |
| 2 | `0x596A858D` | (none) |
| 3 | `0x1F112A50` | (none) |
| 4 | `0xA022630A` | (none) |
| 5 | `0xD1A27236` | (none) |
| 6 | `0x46D555E8` | (none) |
| 7 | `0xB539B42E` | (none) |

`0xCB4C5CEA` (4 values). Named value: 0 = `Victim` (`0x55CBA9C2`). Others: `0xBEB98255`, `0xCCE991D2`, `0x930C9792`.

`0x3E99095C` (9 values), all unnamed: `0xB9EA6E2A`, `0xFE81A426`, `0x0C357DEE`, `0x7290DCCD`, `0xD7A7D43B`, `0xD9038416`, `0x6BA49D4A`, `0xA70E9092`, `0x21089012`.

`WitnessType` (`0x3226F2E5`) is a bitset member at `+0` of `0x581EB5F4` (32 bytes). Definition `0x03AD59CC` (7 values). Named: 1 = `Entity` (`0x38A936E6`), 4 = `World` (`0x3D06CB4B`). Same struct has `MinWantedLevel` at `+24` (`eWantedLevel`).

The catalog bitset row for hash `0x4B621302` is a different field: name `Flags`, offset 8, extra `0xFD8BC972`. Unique values 0 and 1 of that set are `Interior` (`0x77F888F1`) and `Exterior` (`0xE5AC792C`). That row is not the witness `Flags` at offset 0.

`CDispatchResponse` (`0x9FFC3E87`, 136 bytes) has its own `Flags` at `+132`, set `0x96E30CC8` (32 unnamed values).

## Wanted and dispatch enums

`eWantedLevel` `0xA39BE1FE`. Seven unique values (the dump repeats them; raw count 42):

| Value | Hash | Name |
| ---: | :--- | :--- |
| 0 | `0xF9A85C87` | `WANTED_CLEAN` |
| 1 | `0xFDD3F37C` | `WANTED_LEVEL1` |
| 2 | `0x8E8194D9` | `WANTED_LEVEL2` |
| 3 | `0xA0CAB96B` | `WANTED_LEVEL3` |
| 4 | `0xB30C5DEE` | `WANTED_LEVEL4` |
| 5 | `0x9CCF3178` | `WANTED_LEVEL5` |
| 6 | `0xAE91D4FD` | `WANTED_LEVEL6` |

Used as `MinWantedLevel` / `MaxWantedLevel` on `0x125F8847` (`+48` / `+44`, 56 bytes) and `0x7C3AB67A` (`+48` / `+44`, 56 bytes). `CDispatchResponse` stores the same names as `i8` at `+105` and `+106` with extra `0x00000000`, not the enum hash.

`DispatchType` `0xC1FB74DB`. Fourteen unique values (raw 28):

| Value | Hash | Name |
| ---: | :--- | :--- |
| 0 | `0x01FB4DED` | `DT_Invalid` |
| 1 | `0x93DB01C6` | `DT_PoliceAutomobile` |
| 2 | `0x65501A0A` | `DT_PoliceHelicopter` |
| 3 | `0x62E5CC7D` | `DT_FireDepartment` |
| 4 | `0x69356A01` | `DT_SwatAutomobile` |
| 5 | `0x5A4E7016` | `DT_AmbulanceDepartment` |
| 6 | `0xDCE96974` | `DT_PoliceRiders` |
| 7 | `0x2A767B8B` | `DT_PoliceRoadBlock` |
| 8 | `0x95F3252A` | `DT_SwatHelicopter` |
| 9 | `0x3A1591F6` | `DT_PoliceBoat` |
| 10 | `0x2D5733F9` | `DT_OnFoot` |
| 11 | `0x771B7149` | `DT_PoliceDogs` |
| 12 | `0x9B56F32E` | `_0x9B56F32E` |
| 13 | `0xB479043D` | `DT_PolicePlane` |

Member `DispatchType` sits on `0x322F3206` `+20`, `0x3A460ADD` `+24`, `0x40E8B779` `+32`, `0x92DD49E4` `+32`, `0xB7D93DFE` `+24`.

## Other named law fields

| Member | Hash | Types seen |
| :--- | :--- | :--- |
| `crime` | `0x0F7BBE65` | bool. `0x48BBFFD4` `+39`. |
| `Crime` | `0xE0AA976A` | hash. `0x03AE4121` `+32`, `0x8298CE12` `+0`, `0x867BD1EF` `+24`, `0xB119807A` `+24`. |
| `Dispatch` | `0xD60C5E95` | struct. Parents above, plus `0x76D1410B` `+0` extra `0x142D7D24`. |
| `DispatchResponse` | `0xD1DD60A3` | hash. `0x6F21670E` `+112`. |
| `WantedLevel` | `0x412077E2` | f32. `0xDD020FD0` `+0` (12 bytes). |
| `WantedResponse` | `0x8382E628` | hash. `CDispatchData` `0x17A69589` `+200` (424 bytes). |
| `NumWitnesses` | `0xDC24C000` | i32. Both witness records. |

Named structs with a law token: `CDispatchData` `0x17A69589`, `CDispatchResponse` `0x9FFC3E87`.

Enums whose values include `Wanted`, `Police`, or `POLICE` (enum name itself unresolved):

- `0x0D3669D9` value 9 `Wanted` `0x416F25EF`
- `0x4C678F30` value 1 `Wanted` `0x416F25EF` (also 0 `Invalid`, 2 `Fire`)
- `0x68E115A9` value 2 `Police` `0x682AB8B9` (also 3 `Ambulance`, 4 `Fire`)
- `0x79DE972D` value 10 `Wanted` `0x416F25EF`
- `0xCC8D3291` value 1 `POLICE` `0x34ADB01B` (24 unique values, raw 96)
- `0xF4998BB2` value 2 `Wanted` `0x416F25EF`

`ePedScriptConfigFlags` `0x8FBDF0C8` law bits (value is the flag index in that enum): 7 `PCF_DontInfluenceWantedLevel` `0xB2080C90`, 45 `PCF_OnlyAttackLawIfPlayerIsWanted` `0xADA1D5BE`, 50 `PCF_LawWillOnlyAttackIfPlayerIsWanted` `0x886B5D90`.
