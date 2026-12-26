# Handling and weapon PSIN schemas (`1.0.2.1`)

Queried `data_rpf_all_schemas.json` (2,106 `data.rpf` PSIN blobs, 4,074 structs, 15,039 members, 858 enums). Source archive recorded in that file: `F:\gta6\GTA6.Xbox.v1.0.2.1-CYBERLEEK\data.rpf`. Binary is `game_scarlett_master.exe`. Companion: [handling-weapons-psin-1.0.2.1.json](handling-weapons-psin-1.0.2.1.json).

Names are case-sensitive JOAAT (`joaat_exact` / `atLiteralStringHash`). A published name is a catalog string whose hash equals that JOAAT. A hash with no catalog string is shown as `_0x...`. Byte size is the `LSCH` struct size. Runtime is the member type byte. Extra `0x00000000` means the member carries no struct or enum hash. No member hash in these tables is below `0x1000` (those rows are schema markers, not fields).

## Answer

The six handling names, `Weapon`, and `CExplosionTagData` are each one `LSCH` struct, and each struct hash equals `joaat_exact` of that name. They are the only resolved struct names in the catalog that contain `Handling`.

Classic handling fields are not on those eight structs, and they are not on one unnamed base. Exact JOAAT of the 54-name handling.meta set hits 22 names, on eight structs. Four of those structs are the clusters below. The other four are single-field hits. `fInitialDriveMaxFlatVel` (`0x97148F7F`) and `fTractionCurveMax` (`0xB9A5BF89`) match no member of the 4,074 structs. No lowercase-only hit exists. No member `extra` on the named structs or the four clusters points at another struct in that set.

| Cluster | Struct | Bytes | Members | Classic fields on it |
| :--- | :--- | ---: | ---: | :--- |
| body | `0xB4E0F8B0` | 208 | 24 | `fMass` +8, `fInitialDragCoeff` +12. Also `CentreOfMassOffset` +32, `InertiaMultiplier` +48 (the `vec*` spellings are absent). |
| drive | `0xEDF48412` | 528 | 97 | `fSteeringLock` +8, `fDriveBiasFront` +100, `fBrakeForce` +180, `fHandBrakeForce` +204, `fLowSpeedTractionLossMult` +264. |
| suspension | `0xBDAF2DC0` | 240 | 45 | `fSuspensionCompDamp` +8, `fSuspensionReboundDamp` +12, `fSuspensionUpperLimit` +140, `fSuspensionLowerLimit` +144, `fSuspensionRaise` +156, `fAntiRollBarForce` +172. |
| damage | `0x7475B8EA` | 40 | 7 | `fCollisionDamageMult` +8, `fWeaponDamageMult` +12, `fDeformationDamageMult` +16, `fEngineDamageMult` +20, `fWeaponDamageScaledToVehHealthMult` +28. |

`fMass` also sits at +0 of `0xE80893F6` (40 bytes). That struct is the `Item` target of map record `0x00000104` at +4, and it has none of the other body fields. `fDriveBiasFront` also sits at +172 of `0x6FDD2F18` (248 bytes) without the rest of the drive cluster. `fPetrolTankVolume` is the only classic hit on `0x70317F27` (+8, 48 bytes). `fOilVolume` is the only classic hit on `0x88D3A1A3` (+72, 352 bytes).

`vecCentreOfMassOffset` and `vecInertiaMultiplier` are absent. The body struct uses `CentreOfMassOffset` (`0x9044A6A6`) and `InertiaMultiplier` (`0x95D1533A`) instead. `fDownforceModifier` is absent. A different name, `DownforceModifier` (`0x749BB3C2`), is at +48 of `0x42673D59` (56 bytes).

## Runtime bytes in these tables

| Runtime | Catalog type |
| :--- | :--- |
| `0x00000001` | `bool` |
| `0x00000005` | `struct` |
| `0x00000021` | `f32` |
| `0x00000033` | `vec4` |
| `0x0000004A` | `hash` |
| `0x0000004D` | `hash` |
| `0x00000052` | `array` |
| `0x0000005C` | `ptr_array` |
| `0x00000062` | `enum` |
| `0x00000065` | `bitset` |
| `0x00000075` | `map` |

## Named handling structs

### `CarHandlingData` `0x1802629D` (24 bytes, 3 members)

Three floats. No member at +0.

| Offset | Hash | Name | Type | Runtime | Extra |
| ---: | :--- | :--- | :--- | :--- | :--- |
| 8 | `0x9A0555C4` | `_0x9A0555C4` | `f32` | `0x00000021` | `0x00000000` |
| 12 | `0x76AB666B` | `_0x76AB666B` | `f32` | `0x00000021` | `0x00000000` |
| 16 | `0x8C8B3502` | `_0x8C8B3502` | `f32` | `0x00000021` | `0x00000000` |

### `BikeHandlingData` `0x53C1E998` (168 bytes, 40 members)

Forty floats, packed from +8 through +164.

| Offset | Hash | Name | Type | Runtime | Extra |
| ---: | :--- | :--- | :--- | :--- | :--- |
| 8 | `0x46DDAD83` | `_0x46DDAD83` | `f32` | `0x00000021` | `0x00000000` |
| 12 | `0x9FF86200` | `_0x9FF86200` | `f32` | `0x00000021` | `0x00000000` |
| 16 | `0x927C75AA` | `_0x927C75AA` | `f32` | `0x00000021` | `0x00000000` |
| 20 | `0xF4E53225` | `_0xF4E53225` | `f32` | `0x00000021` | `0x00000000` |
| 24 | `0xE941D209` | `_0xE941D209` | `f32` | `0x00000021` | `0x00000000` |
| 28 | `0xA21A0A1E` | `_0xA21A0A1E` | `f32` | `0x00000021` | `0x00000000` |
| 32 | `0x01E79443` | `_0x01E79443` | `f32` | `0x00000021` | `0x00000000` |
| 36 | `0xF7728BAC` | `_0xF7728BAC` | `f32` | `0x00000021` | `0x00000000` |
| 40 | `0x0DC12C55` | `_0x0DC12C55` | `f32` | `0x00000021` | `0x00000000` |
| 44 | `0x1B5A9E6E` | `_0x1B5A9E6E` | `f32` | `0x00000021` | `0x00000000` |
| 48 | `0xD46E8CB5` | `_0xD46E8CB5` | `f32` | `0x00000021` | `0x00000000` |
| 52 | `0x3E9491D6` | `_0x3E9491D6` | `f32` | `0x00000021` | `0x00000000` |
| 56 | `0xD4A43F45` | `_0xD4A43F45` | `f32` | `0x00000021` | `0x00000000` |
| 60 | `0x1CD9A535` | `_0x1CD9A535` | `f32` | `0x00000021` | `0x00000000` |
| 64 | `0xAEC951D2` | `_0xAEC951D2` | `f32` | `0x00000021` | `0x00000000` |
| 68 | `0xC93275BD` | `_0xC93275BD` | `f32` | `0x00000021` | `0x00000000` |
| 72 | `0x1D4441E1` | `_0x1D4441E1` | `f32` | `0x00000021` | `0x00000000` |
| 76 | `0x02B802A4` | `_0x02B802A4` | `f32` | `0x00000021` | `0x00000000` |
| 80 | `0x3F8E8152` | `_0x3F8E8152` | `f32` | `0x00000021` | `0x00000000` |
| 84 | `0x9CF87F4F` | `_0x9CF87F4F` | `f32` | `0x00000021` | `0x00000000` |
| 88 | `0xF0A4A9EE` | `_0xF0A4A9EE` | `f32` | `0x00000021` | `0x00000000` |
| 92 | `0xAC01844D` | `_0xAC01844D` | `f32` | `0x00000021` | `0x00000000` |
| 96 | `0x0C6DF567` | `_0x0C6DF567` | `f32` | `0x00000021` | `0x00000000` |
| 100 | `0x673A38D2` | `_0x673A38D2` | `f32` | `0x00000021` | `0x00000000` |
| 104 | `0x3DD313CC` | `_0x3DD313CC` | `f32` | `0x00000021` | `0x00000000` |
| 108 | `0x53801C67` | `_0x53801C67` | `f32` | `0x00000021` | `0x00000000` |
| 112 | `0x246E6771` | `_0x246E6771` | `f32` | `0x00000021` | `0x00000000` |
| 116 | `0x20AFC101` | `_0x20AFC101` | `f32` | `0x00000021` | `0x00000000` |
| 120 | `0x603923D1` | `_0x603923D1` | `f32` | `0x00000021` | `0x00000000` |
| 124 | `0xC88C99B1` | `_0xC88C99B1` | `f32` | `0x00000021` | `0x00000000` |
| 128 | `0x54E231E1` | `_0x54E231E1` | `f32` | `0x00000021` | `0x00000000` |
| 132 | `0xAA5AE489` | `_0xAA5AE489` | `f32` | `0x00000021` | `0x00000000` |
| 136 | `0xB63585DB` | `_0xB63585DB` | `f32` | `0x00000021` | `0x00000000` |
| 140 | `0xCB5B2CD0` | `_0xCB5B2CD0` | `f32` | `0x00000021` | `0x00000000` |
| 144 | `0xD8C42009` | `_0xD8C42009` | `f32` | `0x00000021` | `0x00000000` |
| 148 | `0xDE93F253` | `_0xDE93F253` | `f32` | `0x00000021` | `0x00000000` |
| 152 | `0xEBF3DAB2` | `_0xEBF3DAB2` | `f32` | `0x00000021` | `0x00000000` |
| 156 | `0x799D75DC` | `_0x799D75DC` | `f32` | `0x00000021` | `0x00000000` |
| 160 | `0xD4AA208E` | `_0xD4AA208E` | `f32` | `0x00000021` | `0x00000000` |
| 164 | `0x9FB24135` | `_0x9FB24135` | `f32` | `0x00000021` | `0x00000000` |

### `BoatHandlingData` `0x7998E78D` (80 bytes, 13 members)

First member is a `vec4` at +16. Four `bool`s are packed at +52..+55.

| Offset | Hash | Name | Type | Runtime | Extra |
| ---: | :--- | :--- | :--- | :--- | :--- |
| 16 | `0x1A4D6231` | `_0x1A4D6231` | `vec4` | `0x00000033` | `0x00000000` |
| 32 | `0x10F05B11` | `_0x10F05B11` | `bool` | `0x00000001` | `0x00000000` |
| 36 | `0x3C259FFF` | `_0x3C259FFF` | `f32` | `0x00000021` | `0x00000000` |
| 40 | `0x45629ECA` | `_0x45629ECA` | `f32` | `0x00000021` | `0x00000000` |
| 44 | `0x73257A4F` | `_0x73257A4F` | `f32` | `0x00000021` | `0x00000000` |
| 48 | `0x4D23BF5F` | `_0x4D23BF5F` | `f32` | `0x00000021` | `0x00000000` |
| 52 | `0x2BA5BD25` | `_0x2BA5BD25` | `bool` | `0x00000001` | `0x00000000` |
| 53 | `0x3F9536BC` | `_0x3F9536BC` | `bool` | `0x00000001` | `0x00000000` |
| 54 | `0x57812E16` | `_0x57812E16` | `bool` | `0x00000001` | `0x00000000` |
| 55 | `0x254BA1FC` | `_0x254BA1FC` | `bool` | `0x00000001` | `0x00000000` |
| 56 | `0x019209B3` | `_0x019209B3` | `f32` | `0x00000021` | `0x00000000` |
| 60 | `0x35C44F15` | `_0x35C44F15` | `f32` | `0x00000021` | `0x00000000` |
| 64 | `0x31942E4F` | `_0x31942E4F` | `f32` | `0x00000021` | `0x00000000` |

### `TrainHandlingData` `0xDD59A158` (64 bytes, 4 members)

One float at +8, then three `array` members at +16, +32, and +48.

| Offset | Hash | Name | Type | Runtime | Extra |
| ---: | :--- | :--- | :--- | :--- | :--- |
| 8 | `0x35D26BE0` | `_0x35D26BE0` | `f32` | `0x00000021` | `0x00000000` |
| 16 | `0x16DD0BF5` | `_0x16DD0BF5` | `array` | `0x00000052` | `0x00000000` |
| 32 | `0x9A0D4EA9` | `_0x9A0D4EA9` | `array` | `0x00000052` | `0x00000000` |
| 48 | `0x3951932A` | `_0x3951932A` | `array` | `0x00000052` | `0x00000000` |

### `FlyingHandlingData` `0xF162038F` (352 bytes, 5 members)

Nests struct `0xCA68DF05` (144 bytes) at +8 and struct `0x6D59C63D` (160 bytes) at +192. `Flags` at +184 uses enum `0x237FEE47` (1 value, unnamed).

| Offset | Hash | Name | Type | Runtime | Extra |
| ---: | :--- | :--- | :--- | :--- | :--- |
| 8 | `0xCA68DF05` | `_0xCA68DF05` | `struct` | `0x00000005` | `0xCA68DF05` struct `0xCA68DF05` 144 bytes |
| 152 | `0x8DC91E41` | `_0x8DC91E41` | `array` | `0x00000052` | `0x00000000` |
| 168 | `0x6FC73AA9` | `_0x6FC73AA9` | `array` | `0x00000052` | `0x00000000` |
| 184 | `0x4B621302` | `Flags` | `bitset` | `0x00000065` | `0x237FEE47` enum `0x237FEE47` |
| 192 | `0xDB9DC63A` | `_0xDB9DC63A` | `struct` | `0x00000005` | `0x6D59C63D` struct `0x6D59C63D` 160 bytes |

### `SeaPlaneHandlingData` `0x556F35F5` (32 bytes, 1 members)

One `vec4` at +16. Struct size is 32.

| Offset | Hash | Name | Type | Runtime | Extra |
| ---: | :--- | :--- | :--- | :--- | :--- |
| 16 | `0x16DD5949` | `_0x16DD5949` | `vec4` | `0x00000033` | `0x00000000` |

## Unnamed carriers

Full member tables of the four clusters. Single-field hosts stay in the cross-reference and are not expanded.

### `0xB4E0F8B0` (body, 208 bytes, 24 members)

Mass, drag, centre of mass, inertia.

| Offset | Hash | Name | Type | Runtime | Extra |
| ---: | :--- | :--- | :--- | :--- | :--- |
| 8 | `0x23762435` | `fMass` | `f32` | `0x00000021` | `0x00000000` |
| 12 | `0x864AAADD` | `fInitialDragCoeff` | `f32` | `0x00000021` | `0x00000000` |
| 16 | `0xCAAB66D0` | `_0xCAAB66D0` | `f32` | `0x00000021` | `0x00000000` |
| 20 | `0x54FE5761` | `_0x54FE5761` | `f32` | `0x00000021` | `0x00000000` |
| 24 | `0xDDDD9A88` | `_0xDDDD9A88` | `f32` | `0x00000021` | `0x00000000` |
| 28 | `0xC8338427` | `_0xC8338427` | `f32` | `0x00000021` | `0x00000000` |
| 32 | `0x9044A6A6` | `CentreOfMassOffset` | `vec4` | `0x00000033` | `0x00000000` |
| 48 | `0x95D1533A` | `InertiaMultiplier` | `vec4` | `0x00000033` | `0x00000000` |
| 64 | `0xFC208AA4` | `_0xFC208AA4` | `vec4` | `0x00000033` | `0x00000000` |
| 80 | `0x5A80B404` | `_0x5A80B404` | `vec4` | `0x00000033` | `0x00000000` |
| 96 | `0x0CED1AE2` | `_0x0CED1AE2` | `vec4` | `0x00000033` | `0x00000000` |
| 112 | `0xF166E445` | `_0xF166E445` | `vec4` | `0x00000033` | `0x00000000` |
| 128 | `0xB32CE7CE` | `_0xB32CE7CE` | `vec4` | `0x00000033` | `0x00000000` |
| 144 | `0xDE6FE440` | `_0xDE6FE440` | `vec4` | `0x00000033` | `0x00000000` |
| 160 | `0x4B621302` | `Flags` | `bitset` | `0x00000065` | `0xC102E9B4` enum `0xC102E9B4` |
| 164 | `0xDA2511FA` | `_0xDA2511FA` | `hash` | `0x0000004D` | `0x00000000` |
| 168 | `0x77A1ED1E` | `_0x77A1ED1E` | `f32` | `0x00000021` | `0x00000000` |
| 172 | `0xDC9C7689` | `_0xDC9C7689` | `f32` | `0x00000021` | `0x00000000` |
| 176 | `0x45DDFC38` | `_0x45DDFC38` | `f32` | `0x00000021` | `0x00000000` |
| 180 | `0xDB168067` | `_0xDB168067` | `f32` | `0x00000021` | `0x00000000` |
| 184 | `0x6107AA32` | `_0x6107AA32` | `f32` | `0x00000021` | `0x00000000` |
| 188 | `0xEDEA4B9E` | `_0xEDEA4B9E` | `f32` | `0x00000021` | `0x00000000` |
| 192 | `0xBD12DA18` | `_0xBD12DA18` | `f32` | `0x00000021` | `0x00000000` |
| 196 | `0xD1D7A83B` | `_0xD1D7A83B` | `f32` | `0x00000021` | `0x00000000` |

### `0xEDF48412` (drive, 528 bytes, 97 members)

Steering, drive bias, brake, handbrake, low-speed traction loss.

| Offset | Hash | Name | Type | Runtime | Extra |
| ---: | :--- | :--- | :--- | :--- | :--- |
| 8 | `0xD9CD734B` | `fSteeringLock` | `f32` | `0x00000021` | `0x00000000` |
| 12 | `0x2E65EB26` | `_0x2E65EB26` | `f32` | `0x00000021` | `0x00000000` |
| 16 | `0xACE520B0` | `_0xACE520B0` | `f32` | `0x00000021` | `0x00000000` |
| 20 | `0x42A57295` | `_0x42A57295` | `f32` | `0x00000021` | `0x00000000` |
| 24 | `0xB5AE0094` | `_0xB5AE0094` | `f32` | `0x00000021` | `0x00000000` |
| 28 | `0x9D79DCCE` | `_0x9D79DCCE` | `f32` | `0x00000021` | `0x00000000` |
| 32 | `0x5E1E1AD9` | `_0x5E1E1AD9` | `f32` | `0x00000021` | `0x00000000` |
| 36 | `0x2D12B2A9` | `_0x2D12B2A9` | `f32` | `0x00000021` | `0x00000000` |
| 40 | `0xB7D4F948` | `_0xB7D4F948` | `f32` | `0x00000021` | `0x00000000` |
| 44 | `0x638462AE` | `_0x638462AE` | `f32` | `0x00000021` | `0x00000000` |
| 48 | `0xD1E587F0` | `_0xD1E587F0` | `f32` | `0x00000021` | `0x00000000` |
| 52 | `0x4931249C` | `_0x4931249C` | `f32` | `0x00000021` | `0x00000000` |
| 56 | `0x5FFF140C` | `_0x5FFF140C` | `f32` | `0x00000021` | `0x00000000` |
| 60 | `0xA33C557C` | `_0xA33C557C` | `f32` | `0x00000021` | `0x00000000` |
| 64 | `0xFC27BEEA` | `_0xFC27BEEA` | `f32` | `0x00000021` | `0x00000000` |
| 68 | `0xE5E8C090` | `_0xE5E8C090` | `f32` | `0x00000021` | `0x00000000` |
| 72 | `0x5E5479A9` | `_0x5E5479A9` | `f32` | `0x00000021` | `0x00000000` |
| 76 | `0xC9E13880` | `_0xC9E13880` | `f32` | `0x00000021` | `0x00000000` |
| 80 | `0x03957DD4` | `_0x03957DD4` | `f32` | `0x00000021` | `0x00000000` |
| 84 | `0x32456443` | `_0x32456443` | `f32` | `0x00000021` | `0x00000000` |
| 88 | `0x34FF3900` | `_0x34FF3900` | `f32` | `0x00000021` | `0x00000000` |
| 92 | `0xB30F6E26` | `_0xB30F6E26` | `f32` | `0x00000021` | `0x00000000` |
| 96 | `0xBD115D49` | `_0xBD115D49` | `f32` | `0x00000021` | `0x00000000` |
| 100 | `0xE2971AA2` | `fDriveBiasFront` | `f32` | `0x00000021` | `0x00000000` |
| 104 | `0xB6E58AD2` | `_0xB6E58AD2` | `f32` | `0x00000021` | `0x00000000` |
| 108 | `0xE43AEF0E` | `_0xE43AEF0E` | `struct` | `0x00000005` | `0x041D94B8` struct `0x041D94B8` 24 bytes |
| 132 | `0x93F0D90A` | `_0x93F0D90A` | `struct` | `0x00000005` | `0x041D94B8` struct `0x041D94B8` 24 bytes |
| 156 | `0xDD53A106` | `_0xDD53A106` | `struct` | `0x00000005` | `0x041D94B8` struct `0x041D94B8` 24 bytes |
| 180 | `0xE490391B` | `fBrakeForce` | `f32` | `0x00000021` | `0x00000000` |
| 184 | `0x14552442` | `_0x14552442` | `f32` | `0x00000021` | `0x00000000` |
| 188 | `0x74354AD0` | `_0x74354AD0` | `f32` | `0x00000021` | `0x00000000` |
| 192 | `0x833D631F` | `_0x833D631F` | `f32` | `0x00000021` | `0x00000000` |
| 196 | `0x1FF038EC` | `_0x1FF038EC` | `f32` | `0x00000021` | `0x00000000` |
| 200 | `0x12420318` | `_0x12420318` | `f32` | `0x00000021` | `0x00000000` |
| 204 | `0x4317F291` | `fHandBrakeForce` | `f32` | `0x00000021` | `0x00000000` |
| 208 | `0xC3355261` | `_0xC3355261` | `f32` | `0x00000021` | `0x00000000` |
| 212 | `0x0FBFADFE` | `_0x0FBFADFE` | `f32` | `0x00000021` | `0x00000000` |
| 216 | `0x6C3F0DC8` | `_0x6C3F0DC8` | `f32` | `0x00000021` | `0x00000000` |
| 220 | `0x2C3D3AE9` | `_0x2C3D3AE9` | `f32` | `0x00000021` | `0x00000000` |
| 224 | `0x124DF1D8` | `_0x124DF1D8` | `f32` | `0x00000021` | `0x00000000` |
| 228 | `0x34D93951` | `_0x34D93951` | `f32` | `0x00000021` | `0x00000000` |
| 232 | `0x903B3CFB` | `_0x903B3CFB` | `f32` | `0x00000021` | `0x00000000` |
| 236 | `0xCA4B5B08` | `_0xCA4B5B08` | `f32` | `0x00000021` | `0x00000000` |
| 240 | `0xE1790DA6` | `_0xE1790DA6` | `f32` | `0x00000021` | `0x00000000` |
| 244 | `0xA2DA0875` | `_0xA2DA0875` | `f32` | `0x00000021` | `0x00000000` |
| 248 | `0x4EDBE517` | `_0x4EDBE517` | `f32` | `0x00000021` | `0x00000000` |
| 252 | `0x80BF2500` | `_0x80BF2500` | `bool` | `0x00000001` | `0x00000000` |
| 256 | `0x26689441` | `_0x26689441` | `f32` | `0x00000021` | `0x00000000` |
| 260 | `0x73555CA1` | `_0x73555CA1` | `f32` | `0x00000021` | `0x00000000` |
| 264 | `0xC2D58F77` | `fLowSpeedTractionLossMult` | `f32` | `0x00000021` | `0x00000000` |
| 268 | `0xB5B7E078` | `_0xB5B7E078` | `f32` | `0x00000021` | `0x00000000` |
| 272 | `0x149D9A09` | `_0x149D9A09` | `f32` | `0x00000021` | `0x00000000` |
| 276 | `0x241B25DE` | `_0x241B25DE` | `f32` | `0x00000021` | `0x00000000` |
| 280 | `0x2FCD2E01` | `_0x2FCD2E01` | `f32` | `0x00000021` | `0x00000000` |
| 284 | `0x77010666` | `_0x77010666` | `f32` | `0x00000021` | `0x00000000` |
| 288 | `0xC351B5A2` | `_0xC351B5A2` | `f32` | `0x00000021` | `0x00000000` |
| 292 | `0xC7C2731A` | `_0xC7C2731A` | `f32` | `0x00000021` | `0x00000000` |
| 296 | `0x3329F87C` | `_0x3329F87C` | `f32` | `0x00000021` | `0x00000000` |
| 300 | `0x0DDA8933` | `_0x0DDA8933` | `f32` | `0x00000021` | `0x00000000` |
| 304 | `0x145E2104` | `_0x145E2104` | `f32` | `0x00000021` | `0x00000000` |
| 308 | `0x2591DFCA` | `_0x2591DFCA` | `f32` | `0x00000021` | `0x00000000` |
| 312 | `0xEE8C16A8` | `_0xEE8C16A8` | `f32` | `0x00000021` | `0x00000000` |
| 316 | `0x1F3C880C` | `_0x1F3C880C` | `f32` | `0x00000021` | `0x00000000` |
| 320 | `0xC63799A3` | `_0xC63799A3` | `f32` | `0x00000021` | `0x00000000` |
| 324 | `0x4D6E4419` | `_0x4D6E4419` | `f32` | `0x00000021` | `0x00000000` |
| 328 | `0x8F50878D` | `_0x8F50878D` | `f32` | `0x00000021` | `0x00000000` |
| 332 | `0x6E0946E9` | `_0x6E0946E9` | `f32` | `0x00000021` | `0x00000000` |
| 336 | `0x6DE4E3B7` | `_0x6DE4E3B7` | `f32` | `0x00000021` | `0x00000000` |
| 340 | `0xAAC9C80C` | `_0xAAC9C80C` | `f32` | `0x00000021` | `0x00000000` |
| 344 | `0x9B535B36` | `_0x9B535B36` | `f32` | `0x00000021` | `0x00000000` |
| 348 | `0xEC183DBA` | `_0xEC183DBA` | `f32` | `0x00000021` | `0x00000000` |
| 352 | `0x436F4D17` | `_0x436F4D17` | `f32` | `0x00000021` | `0x00000000` |
| 356 | `0x6425A0D0` | `_0x6425A0D0` | `f32` | `0x00000021` | `0x00000000` |
| 360 | `0x1AB65C3F` | `_0x1AB65C3F` | `f32` | `0x00000021` | `0x00000000` |
| 364 | `0x1C0A9083` | `_0x1C0A9083` | `f32` | `0x00000021` | `0x00000000` |
| 368 | `0xB82A844A` | `_0xB82A844A` | `f32` | `0x00000021` | `0x00000000` |
| 372 | `0x30E38559` | `_0x30E38559` | `f32` | `0x00000021` | `0x00000000` |
| 376 | `0x7C3A14E9` | `_0x7C3A14E9` | `f32` | `0x00000021` | `0x00000000` |
| 380 | `0x541F1506` | `_0x541F1506` | `f32` | `0x00000021` | `0x00000000` |
| 384 | `0x35BAEA56` | `_0x35BAEA56` | `f32` | `0x00000021` | `0x00000000` |
| 388 | `0x287EDB26` | `_0x287EDB26` | `f32` | `0x00000021` | `0x00000000` |
| 392 | `0x39A50FE0` | `_0x39A50FE0` | `f32` | `0x00000021` | `0x00000000` |
| 396 | `0xB57DF2B9` | `_0xB57DF2B9` | `f32` | `0x00000021` | `0x00000000` |
| 400 | `0xE7906BF3` | `_0xE7906BF3` | `f32` | `0x00000021` | `0x00000000` |
| 404 | `0x8BC7E62F` | `_0x8BC7E62F` | `f32` | `0x00000021` | `0x00000000` |
| 408 | `0x496902D0` | `_0x496902D0` | `f32` | `0x00000021` | `0x00000000` |
| 412 | `0x1AE80313` | `_0x1AE80313` | `f32` | `0x00000021` | `0x00000000` |
| 416 | `0xE542508B` | `_0xE542508B` | `f32` | `0x00000021` | `0x00000000` |
| 420 | `0x730669F6` | `_0x730669F6` | `f32` | `0x00000021` | `0x00000000` |
| 424 | `0x969FAF0D` | `_0x969FAF0D` | `f32` | `0x00000021` | `0x00000000` |
| 428 | `0x12CAEFFA` | `_0x12CAEFFA` | `f32` | `0x00000021` | `0x00000000` |
| 432 | `0xBBA0D1A5` | `_0xBBA0D1A5` | `bool` | `0x00000001` | `0x00000000` |
| 436 | `0x2FDFE818` | `_0x2FDFE818` | `f32` | `0x00000021` | `0x00000000` |
| 440 | `0x3355ED14` | `_0x3355ED14` | `map` | `0x00000075` | `0x005E005D` |
| 456 | `0x7C2B3C5E` | `_0x7C2B3C5E` | `struct` | `0x00000005` | `0x1158AB6C` struct `0x1158AB6C` 48 bytes |
| 504 | `0xBC174DC7` | `_0xBC174DC7` | `array` | `0x00000052` | `0x00000000` |
| 520 | `0x4B621302` | `Flags` | `bitset` | `0x00000065` | `0x599AA56E` enum `0x599AA56E` |

### `0xBDAF2DC0` (suspension, 240 bytes, 45 members)

Suspension limits and anti-roll, plus wheel array.

| Offset | Hash | Name | Type | Runtime | Extra |
| ---: | :--- | :--- | :--- | :--- | :--- |
| 0 | `0xD1EFBA37` | `_0xD1EFBA37` | `f32` | `0x00000021` | `0x00000000` |
| 4 | `0xC824367E` | `_0xC824367E` | `f32` | `0x00000021` | `0x00000000` |
| 8 | `0xEFB55BA5` | `fSuspensionCompDamp` | `f32` | `0x00000021` | `0x00000000` |
| 12 | `0xF92AD261` | `fSuspensionReboundDamp` | `f32` | `0x00000021` | `0x00000000` |
| 16 | `0x73A9346F` | `_0x73A9346F` | `f32` | `0x00000021` | `0x00000000` |
| 20 | `0x6354536F` | `_0x6354536F` | `f32` | `0x00000021` | `0x00000000` |
| 24 | `0x29BAA7D2` | `_0x29BAA7D2` | `ptr_array` | `0x0000005C` | `0x00000000` |
| 40 | `0x6D1ACCF8` | `_0x6D1ACCF8` | `bool` | `0x00000001` | `0x00000000` |
| 48 | `0x24BC2C69` | `_0x24BC2C69` | `ptr_array` | `0x0000005C` | `0x00000000` |
| 64 | `0x95212383` | `_0x95212383` | `bool` | `0x00000001` | `0x00000000` |
| 72 | `0x96074B7F` | `_0x96074B7F` | `ptr_array` | `0x0000005C` | `0x00000000` |
| 88 | `0xB0B3D27F` | `_0xB0B3D27F` | `bool` | `0x00000001` | `0x00000000` |
| 92 | `0xD9EE7F35` | `_0xD9EE7F35` | `f32` | `0x00000021` | `0x00000000` |
| 96 | `0x5F6DD5D5` | `_0x5F6DD5D5` | `f32` | `0x00000021` | `0x00000000` |
| 100 | `0x835619BE` | `_0x835619BE` | `f32` | `0x00000021` | `0x00000000` |
| 104 | `0xE232D630` | `_0xE232D630` | `f32` | `0x00000021` | `0x00000000` |
| 108 | `0x5A972CC0` | `_0x5A972CC0` | `f32` | `0x00000021` | `0x00000000` |
| 112 | `0xE05B630D` | `_0xE05B630D` | `f32` | `0x00000021` | `0x00000000` |
| 116 | `0xAB31EB87` | `_0xAB31EB87` | `f32` | `0x00000021` | `0x00000000` |
| 120 | `0xB497E9AC` | `_0xB497E9AC` | `f32` | `0x00000021` | `0x00000000` |
| 124 | `0xDEFD9F52` | `_0xDEFD9F52` | `f32` | `0x00000021` | `0x00000000` |
| 128 | `0x5503CA75` | `_0x5503CA75` | `f32` | `0x00000021` | `0x00000000` |
| 132 | `0x72F66180` | `_0x72F66180` | `f32` | `0x00000021` | `0x00000000` |
| 136 | `0x18FB8CEE` | `_0x18FB8CEE` | `f32` | `0x00000021` | `0x00000000` |
| 140 | `0xF1CA7F6C` | `fSuspensionUpperLimit` | `f32` | `0x00000021` | `0x00000000` |
| 144 | `0x4E8CB375` | `fSuspensionLowerLimit` | `f32` | `0x00000021` | `0x00000000` |
| 148 | `0xB11E95DA` | `_0xB11E95DA` | `f32` | `0x00000021` | `0x00000000` |
| 152 | `0xE8C54717` | `_0xE8C54717` | `bool` | `0x00000001` | `0x00000000` |
| 156 | `0x72D22009` | `fSuspensionRaise` | `f32` | `0x00000021` | `0x00000000` |
| 160 | `0x47B8BA84` | `_0x47B8BA84` | `f32` | `0x00000021` | `0x00000000` |
| 164 | `0xF9694457` | `_0xF9694457` | `f32` | `0x00000021` | `0x00000000` |
| 168 | `0x7D7D7861` | `_0x7D7D7861` | `f32` | `0x00000021` | `0x00000000` |
| 172 | `0x71B90263` | `fAntiRollBarForce` | `f32` | `0x00000021` | `0x00000000` |
| 176 | `0xBD5CB4D2` | `_0xBD5CB4D2` | `f32` | `0x00000021` | `0x00000000` |
| 180 | `0x8594ABE3` | `_0x8594ABE3` | `f32` | `0x00000021` | `0x00000000` |
| 184 | `0x4A8380AE` | `_0x4A8380AE` | `f32` | `0x00000021` | `0x00000000` |
| 188 | `0xEA1556D6` | `_0xEA1556D6` | `f32` | `0x00000021` | `0x00000000` |
| 192 | `0x1B159D14` | `_0x1B159D14` | `f32` | `0x00000021` | `0x00000000` |
| 196 | `0xB328C73F` | `_0xB328C73F` | `f32` | `0x00000021` | `0x00000000` |
| 200 | `0xE8790661` | `_0xE8790661` | `f32` | `0x00000021` | `0x00000000` |
| 204 | `0x43E5067E` | `_0x43E5067E` | `f32` | `0x00000021` | `0x00000000` |
| 208 | `0xE5E433B6` | `_0xE5E433B6` | `f32` | `0x00000021` | `0x00000000` |
| 212 | `0x7EFEA5A0` | `Layout` | `enum` | `0x00000062` | `0xECDAC1E9` enum `0xECDAC1E9` |
| 216 | `0x9534DE4A` | `_0x9534DE4A` | `bitset` | `0x00000065` | `0xFF757183` enum `0xFF757183` |
| 224 | `0xD244FA73` | `Wheels` | `ptr_array` | `0x0000005C` | `0x00000000` |

`Layout` at +212 is enum `0xECDAC1E9` (3 values, 1 copy): 0 `Multi` `0x75CDFAF0`, 1 `Single` `0x19AC2E4E`, 2 `_0x69EEC649` `0x69EEC649`.

### `0x7475B8EA` (damage, 40 bytes, 7 members)

Collision, weapon, deformation, and engine damage multipliers.

| Offset | Hash | Name | Type | Runtime | Extra |
| ---: | :--- | :--- | :--- | :--- | :--- |
| 8 | `0x453939B1` | `fCollisionDamageMult` | `f32` | `0x00000021` | `0x00000000` |
| 12 | `0x58604D22` | `fWeaponDamageMult` | `f32` | `0x00000021` | `0x00000000` |
| 16 | `0x884436A3` | `fDeformationDamageMult` | `f32` | `0x00000021` | `0x00000000` |
| 20 | `0x56F69B37` | `fEngineDamageMult` | `f32` | `0x00000021` | `0x00000000` |
| 24 | `0x2AC59259` | `_0x2AC59259` | `f32` | `0x00000021` | `0x00000000` |
| 28 | `0x3F4BACD4` | `fWeaponDamageScaledToVehHealthMult` | `f32` | `0x00000021` | `0x00000000` |
| 32 | `0x4B621302` | `Flags` | `bitset` | `0x00000065` | `0xFF271538` enum `0xFF271538` |

## Classic field cross-reference

54 names. Hash is `joaat_exact` of the spelling in the Field column. Present means that hash is a member hash. Absent means it is not a member of any of the 4,074 structs.

| Field | Hash | Where |
| :--- | :--- | :--- |
| `fMass` | `0x23762435` | `0xB4E0F8B0` +8 (body); `0xE80893F6` +0 (single_field) |
| `fInitialDragCoeff` | `0x864AAADD` | `0xB4E0F8B0` +12 (body) |
| `fPercentSubmerged` | `0xFB9C0C99` | absent |
| `fDownforceModifier` | `0x6844C579` | absent. Classic hash absent. Different name DownforceModifier 0x749BB3C2 is at 0x42673D59+48. |
| `vecCentreOfMassOffset` | `0xCCBC5E7A` | absent. Classic hash absent. CentreOfMassOffset 0x9044A6A6 is at 0xB4E0F8B0+32. |
| `vecInertiaMultiplier` | `0xDAB00B04` | absent. Classic hash absent. InertiaMultiplier 0x95D1533A is at 0xB4E0F8B0+48. |
| `fDriveBiasFront` | `0xE2971AA2` | `0x6FDD2F18` +172 (single_field); `0xEDF48412` +100 (drive) |
| `nInitialDriveGears` | `0x8B78CF68` | absent |
| `fInitialDriveForce` | `0x2C1F228B` | absent |
| `fDriveInertia` | `0xC6CD60A3` | absent |
| `fClutchChangeRateScaleUpShift` | `0xE6E7BD05` | absent |
| `fClutchChangeRateScaleDownShift` | `0x7DFCBAAA` | absent |
| `fInitialDriveMaxFlatVel` | `0x97148F7F` | absent |
| `fBrakeForce` | `0xE490391B` | `0xEDF48412` +180 (drive) |
| `fBrakeBiasFront` | `0x1DAD4061` | absent |
| `fHandBrakeForce` | `0x4317F291` | `0xEDF48412` +204 (drive) |
| `fSteeringLock` | `0xD9CD734B` | `0xEDF48412` +8 (drive) |
| `fTractionCurveMax` | `0xB9A5BF89` | absent |
| `fTractionCurveMin` | `0x0E319597` | absent |
| `fTractionCurveLateral` | `0xEF961A2B` | absent |
| `fTractionSpringDeltaMax` | `0x6021DD68` | absent |
| `fLowSpeedTractionLossMult` | `0xC2D58F77` | `0xEDF48412` +264 (drive) |
| `fCamberStiffnesss` | `0x8494F012` | absent |
| `fTractionBiasFront` | `0x1F9D3AC1` | absent |
| `fTractionLossMult` | `0x32ED96DD` | absent |
| `fSuspensionForce` | `0x3A8C8D84` | absent |
| `fSuspensionCompDamp` | `0xEFB55BA5` | `0xBDAF2DC0` +8 (suspension) |
| `fSuspensionReboundDamp` | `0xF92AD261` | `0xBDAF2DC0` +12 (suspension) |
| `fSuspensionUpperLimit` | `0xF1CA7F6C` | `0xBDAF2DC0` +140 (suspension) |
| `fSuspensionLowerLimit` | `0x4E8CB375` | `0xBDAF2DC0` +144 (suspension) |
| `fSuspensionRaise` | `0x72D22009` | `0xBDAF2DC0` +156 (suspension) |
| `fSuspensionBiasFront` | `0xEAEAD5AB` | absent |
| `fAntiRollBarForce` | `0x71B90263` | `0xBDAF2DC0` +172 (suspension) |
| `fAntiRollBarBiasFront` | `0xC16B3E7F` | absent |
| `fRollCentreHeightFront` | `0x7379A504` | absent |
| `fRollCentreHeightRear` | `0x777B04A0` | absent |
| `fCollisionDamageMult` | `0x453939B1` | `0x7475B8EA` +8 (damage) |
| `fWeaponDamageMult` | `0x58604D22` | `0x7475B8EA` +12 (damage) |
| `fDeformationDamageMult` | `0x884436A3` | `0x7475B8EA` +16 (damage) |
| `fEngineDamageMult` | `0x56F69B37` | `0x7475B8EA` +20 (damage) |
| `fWeaponDamageScaledToVehHealthMult` | `0x3F4BACD4` | `0x7475B8EA` +28 (damage) |
| `fPetrolTankVolume` | `0x1B180F2B` | `0x70317F27` +8 (single_field) |
| `fOilVolume` | `0x04BC3189` | `0x88D3A1A3` +72 (single_field) |
| `fSeatOffsetDistX` | `0x2362A6C8` | absent |
| `fSeatOffsetDistY` | `0x11210245` | absent |
| `fSeatOffsetDistZ` | `0x47DA6FB7` | absent |
| `nMonetaryValue` | `0x62B7A889` | absent |
| `strModelFlags` | `0xB53A3456` | absent |
| `strHandlingFlags` | `0x4C701FF6` | absent |
| `strDamageFlags` | `0xD6E58E95` | absent |
| `AIHandling` | `0x91E1E834` | absent |
| `handlingName` | `0xD101A5F0` | absent |
| `SubHandlingData` | `0xC375EA73` | absent |
| `fPopUpLightRotation` | `0x570A2655` | absent |
| `fRocketBoostCapacity` | `0x710425B5` | absent |
| `fBoostMaxSpeed` | `0x94A345A9` | absent |

## `Weapon` and `CExplosionTagData`

`Weapon` here is the 24-byte struct whose name hash is `joaat_exact("Weapon")`. It is not a weapon-info catalog. `CExplosionTagData.explosionTag` is enum `eExplosionTag` (`0x8AE262D6`). The enum at +136 is `0x1030AEB6` (2 unnamed values).

### `Weapon` `0x6AAFC241` (24 bytes, 2 members)

| Offset | Hash | Name | Type | Runtime | Extra |
| ---: | :--- | :--- | :--- | :--- | :--- |
| 8 | `0xB5E96ACD` | `_0xB5E96ACD` | `bool` | `0x00000001` | `0x00000000` |
| 16 | `0xFF70A731` | `_0xFF70A731` | `f32` | `0x00000021` | `0x00000000` |

### `CExplosionTagData` `0x977D9A7F` (192 bytes, 51 members)

| Offset | Hash | Name | Type | Runtime | Extra |
| ---: | :--- | :--- | :--- | :--- | :--- |
| 0 | `0x9E221643` | `explosionTag` | `enum` | `0x00000062` | `0x8AE262D6` enum `eExplosionTag` |
| 4 | `0x2554A5B0` | `_0x2554A5B0` | `f32` | `0x00000021` | `0x00000000` |
| 8 | `0x56CFC098` | `_0x56CFC098` | `f32` | `0x00000021` | `0x00000000` |
| 12 | `0x02472DF9` | `_0x02472DF9` | `f32` | `0x00000021` | `0x00000000` |
| 16 | `0x8C11FC89` | `_0x8C11FC89` | `f32` | `0x00000021` | `0x00000000` |
| 20 | `0x177FA84C` | `_0x177FA84C` | `f32` | `0x00000021` | `0x00000000` |
| 24 | `0xD91D4AAE` | `_0xD91D4AAE` | `f32` | `0x00000021` | `0x00000000` |
| 28 | `0xFDD7C56F` | `_0xFDD7C56F` | `f32` | `0x00000021` | `0x00000000` |
| 32 | `0xF6B2F87B` | `_0xF6B2F87B` | `f32` | `0x00000021` | `0x00000000` |
| 36 | `0x12422BA6` | `_0x12422BA6` | `f32` | `0x00000021` | `0x00000000` |
| 40 | `0xD8FCAF5A` | `_0xD8FCAF5A` | `f32` | `0x00000021` | `0x00000000` |
| 44 | `0x802E2CFD` | `_0x802E2CFD` | `f32` | `0x00000021` | `0x00000000` |
| 48 | `0xC18DD691` | `_0xC18DD691` | `f32` | `0x00000021` | `0x00000000` |
| 52 | `0x8260FBF6` | `_0x8260FBF6` | `f32` | `0x00000021` | `0x00000000` |
| 56 | `0xE02F914F` | `_0xE02F914F` | `f32` | `0x00000021` | `0x00000000` |
| 60 | `0x568014DF` | `_0x568014DF` | `f32` | `0x00000021` | `0x00000000` |
| 64 | `0xC2C1D670` | `_0xC2C1D670` | `f32` | `0x00000021` | `0x00000000` |
| 68 | `0x37981288` | `_0x37981288` | `f32` | `0x00000021` | `0x00000000` |
| 72 | `0x3B2DE9BA` | `_0x3B2DE9BA` | `f32` | `0x00000021` | `0x00000000` |
| 76 | `0xA8A2D02F` | `_0xA8A2D02F` | `f32` | `0x00000021` | `0x00000000` |
| 80 | `0xC9641A7F` | `_0xC9641A7F` | `f32` | `0x00000021` | `0x00000000` |
| 84 | `0xC4D702AA` | `_0xC4D702AA` | `f32` | `0x00000021` | `0x00000000` |
| 96 | `0x2CC4AD79` | `_0x2CC4AD79` | `vec4` | `0x00000033` | `0x00000000` |
| 112 | `0xA7A6E14F` | `_0xA7A6E14F` | `f32` | `0x00000021` | `0x00000000` |
| 116 | `0x3F12544C` | `_0x3F12544C` | `f32` | `0x00000021` | `0x00000000` |
| 120 | `0x8455E617` | `_0x8455E617` | `f32` | `0x00000021` | `0x00000000` |
| 124 | `0x149887BF` | `_0x149887BF` | `f32` | `0x00000021` | `0x00000000` |
| 128 | `0x9F8575E5` | `_0x9F8575E5` | `f32` | `0x00000021` | `0x00000000` |
| 132 | `0xB83415EC` | `_0xB83415EC` | `bool` | `0x00000001` | `0x00000000` |
| 133 | `0x76DE865E` | `_0x76DE865E` | `bool` | `0x00000001` | `0x00000000` |
| 136 | `0x5EEE0358` | `_0x5EEE0358` | `enum` | `0x00000062` | `0x1030AEB6` enum `0x1030AEB6` |
| 140 | `0x4110CF8B` | `_0x4110CF8B` | `bool` | `0x00000001` | `0x00000000` |
| 141 | `0x187E1174` | `_0x187E1174` | `bool` | `0x00000001` | `0x00000000` |
| 142 | `0xB803CBB2` | `_0xB803CBB2` | `bool` | `0x00000001` | `0x00000000` |
| 143 | `0x8103E1F0` | `_0x8103E1F0` | `bool` | `0x00000001` | `0x00000000` |
| 144 | `0x9797005D` | `_0x9797005D` | `bool` | `0x00000001` | `0x00000000` |
| 145 | `0x2149CB9F` | `_0x2149CB9F` | `bool` | `0x00000001` | `0x00000000` |
| 146 | `0x5CA5CEB8` | `_0x5CA5CEB8` | `bool` | `0x00000001` | `0x00000000` |
| 147 | `0xD26CB22E` | `_0xD26CB22E` | `bool` | `0x00000001` | `0x00000000` |
| 148 | `0xB8D12498` | `_0xB8D12498` | `bool` | `0x00000001` | `0x00000000` |
| 149 | `0xA1B39EFC` | `_0xA1B39EFC` | `bool` | `0x00000001` | `0x00000000` |
| 152 | `0x7B15924E` | `_0x7B15924E` | `f32` | `0x00000021` | `0x00000000` |
| 156 | `0x3F359AB0` | `_0x3F359AB0` | `bool` | `0x00000001` | `0x00000000` |
| 157 | `0xDA6F603A` | `_0xDA6F603A` | `bool` | `0x00000001` | `0x00000000` |
| 158 | `0x93715CE6` | `_0x93715CE6` | `bool` | `0x00000001` | `0x00000000` |
| 159 | `0x485A6020` | `_0x485A6020` | `bool` | `0x00000001` | `0x00000000` |
| 160 | `0x9525203C` | `_0x9525203C` | `f32` | `0x00000021` | `0x00000000` |
| 164 | `0x93A4901F` | `_0x93A4901F` | `bool` | `0x00000001` | `0x00000000` |
| 168 | `0xBC1C2609` | `_0xBC1C2609` | `hash` | `0x0000004A` | `0x00000000` |
| 172 | `0x73EE4024` | `_0x73EE4024` | `hash` | `0x0000004A` | `0x00000000` |
| 176 | `0xA670A3FC` | `_0xA670A3FC` | `hash` | `0x0000004A` | `0x00000000` |

## `LENM` enums

Each enum below is one `LENM` record. The catalog repeats the same value run once per blob that contained it. The table is one run. `copies` is how many times that run is stored. Value-name hashes match `joaat_exact` of the name.

### `eVehicleClass` `0x320E22C4` (30 values, raw 210, 7 copies, 25 named)

| Value | Hash | Name |
| ---: | :--- | :--- |
| 0 | `0xCC62076E` | `VC_COMPACT` |
| 1 | `0x61D88A7A` | `VC_SEDAN` |
| 2 | `0x8B005219` | `VC_SUV` |
| 3 | `0x3BB999B8` | `VC_COUPE` |
| 4 | `0xBF84838A` | `VC_MUSCLE` |
| 5 | `0x466A15EE` | `VC_SPORT_CLASSIC` |
| 6 | `0x668550C5` | `VC_SPORT` |
| 7 | `0x6CCE8989` | `VC_SUPER` |
| 8 | `0x192EAD8E` | `VC_MOTORCYCLE` |
| 9 | `0x10260399` | `VC_OFF_ROAD` |
| 10 | `0xDE345BB1` | `VC_INDUSTRIAL` |
| 11 | `0xB058210A` | `VC_UTILITY` |
| 12 | `0xE129CF6E` | `VC_VAN` |
| 13 | `0xCA6E3DDA` | `VC_CYCLE` |
| 14 | `0xD65C5DB9` | `VC_BOAT` |
| 15 | `0x5C5AB04E` | `VC_HELICOPTER` |
| 16 | `0xFC3D23F7` | `VC_PLANE` |
| 17 | `0x7FBDB26C` | `VC_SERVICE` |
| 18 | `0x1624E771` | `VC_EMERGENCY` |
| 19 | `0xAE8E0738` | `VC_MILITARY` |
| 20 | `0x8E9724BC` | `VC_COMMERCIAL` |
| 21 | `0x77CE24AB` | `VC_RAIL` |
| 22 | `0x6EB53CDE` | `VC_BUGGY` |
| 23 | `0xAECD52F6` | `VC_CART` |
| 24 | `0xBC6B6985` | `_0xBC6B6985` |
| 25 | `0xE859C5EA` | `_0xE859C5EA` |
| 26 | `0x7A82E7BF` | `_0x7A82E7BF` |
| 27 | `0xA5312107` | `_0xA5312107` |
| 28 | `0xC3E4F1AC` | `_0xC3E4F1AC` |
| 29 | `0x0AFA3D72` | `VC_PICKUP` |

### `VehicleType` `0x4858D8D5` (16 values, raw 448, 28 copies, 12 named)

| Value | Hash | Name |
| ---: | :--- | :--- |
| -1 | `0x02F2B9BC` | `VEHICLE_TYPE_NONE` |
| 0 | `0xE4EFAA3D` | `VEHICLE_TYPE_CAR` |
| 1 | `0x2ECBF689` | `VEHICLE_TYPE_PLANE` |
| 2 | `0xE4A1698D` | `VEHICLE_TYPE_QUADBIKE` |
| 3 | `0x56CC31C5` | `VEHICLE_TYPE_DRAFT` |
| 4 | `0x338F4A42` | `_0x338F4A42` |
| 5 | `0x3DEA4DC1` | `VEHICLE_TYPE_HELI` |
| 6 | `0x60171A7D` | `VEHICLE_TYPE_BLIMP` |
| 7 | `0x7870AD72` | `VEHICLE_TYPE_BIKE` |
| 8 | `0x8358C789` | `VEHICLE_TYPE_BICYCLE` |
| 9 | `0xB2BA952B` | `VEHICLE_TYPE_BOAT` |
| 10 | `0xE5DFCBCA` | `VEHICLE_TYPE_CANOE` |
| 11 | `0x5D4092D1` | `_0x5D4092D1` |
| 12 | `0x557C4D67` | `VEHICLE_TYPE_TRAIN` |
| 13 | `0xB1ECF129` | `_0xB1ECF129` |
| 14 | `0xD5B10876` | `_0xD5B10876` |

### `eExplosionTag` `0x8AE262D6` (69 values, raw 1863, 27 copies, 59 named)

| Value | Hash | Name |
| ---: | :--- | :--- |
| -1 | `0xD3D74313` | `EXP_TAG_DONTCARE` |
| 0 | `0x13DC33EC` | `EXP_TAG_GRENADE` |
| 1 | `0xF0F69706` | `EXP_TAG_STICKYBOMB` |
| 2 | `0x0B578639` | `EXP_TAG_MOLOTOV` |
| 3 | `0x237AD6D1` | `EXP_TAG_MOLOTOV_VOLATILE` |
| 4 | `0xA457C2C3` | `EXP_TAG_HI_OCTANE` |
| 5 | `0xC032807F` | `EXP_TAG_CAR` |
| 6 | `0xEEB11903` | `EXP_TAG_PLANE` |
| 7 | `0x9CCE071A` | `EXP_TAG_PETROL_PUMP` |
| 8 | `0x82BD573A` | `EXP_TAG_DIR_STEAM` |
| 9 | `0x05AA20BF` | `EXP_TAG_DIR_FLAME` |
| 10 | `0x391F09A0` | `EXP_TAG_DIR_WATER_HYDRANT` |
| 11 | `0x18E5B027` | `EXP_TAG_BOAT` |
| 12 | `0xFAFFC1FB` | `EXP_TAG_BULLET` |
| 13 | `0x451CADB6` | `EXP_TAG_SMOKEGRENADE` |
| 14 | `0x7AA9D62E` | `EXP_TAG_BZGAS` |
| 15 | `0xEC9102E1` | `EXP_TAG_GAS_CANISTER` |
| 16 | `0xEC985201` | `EXP_TAG_EXTINGUISHER` |
| 17 | `0xA4971D91` | `EXP_TAG_TRAIN` |
| 18 | `0xC1BB7242` | `EXP_TAG_DIR_FLAME_EXPLODE` |
| 19 | `0x757DBF78` | `EXP_TAG_VEHICLE_BULLET` |
| 20 | `0xC72B5AC2` | `EXP_TAG_BIRD_CRAP` |
| 21 | `0x6A4FC63B` | `EXP_TAG_FIREWORK` |
| 22 | `0x86A27D05` | `EXP_TAG_TORPEDO` |
| 23 | `0x69249A54` | `EXP_TAG_TORPEDO_UNDERWATER` |
| 24 | `0x1CED662C` | `EXP_TAG_LANTERN` |
| 25 | `0xCD997887` | `EXP_TAG_DYNAMITE` |
| 26 | `0x6135BCBC` | `EXP_TAG_DYNAMITESTACK` |
| 27 | `0x7C2E0CA8` | `EXP_TAG_DYNAMITE_VOLATILE` |
| 28 | `0xC3BC304A` | `EXP_TAG_AIR_TANK` |
| 29 | `0x8EEA5F84` | `EXP_TAG_PLACED_DYNAMITE` |
| 30 | `0x97149C4E` | `EXP_TAG_FIRE_ARROW` |
| 31 | `0x76A0F58C` | `EXP_TAG_DYNAMITE_ARROW` |
| 32 | `0x76F8F7EC` | `EXP_TAG_PHOSPHOROUS_BULLET` |
| 33 | `0x9B8FFD7A` | `EXP_TAG_LIGHTNING_STRIKE` |
| 34 | `0x50225055` | `EXP_TAG_TRACKING_ARROW` |
| 35 | `0x6084AD35` | `EXP_TAG_MOTORBIKE` |
| 36 | `0x346ECC21` | `EXP_TAG_DIR_GAS_CANISTER` |
| 37 | `0x477DBDA0` | `EXP_TAG_FLARE` |
| 38 | `0x98D5FD8F` | `EXP_TAG_ROCKET` |
| 39 | `0x4F9AE76B` | `EXP_TAG_TANKER` |
| 40 | `0x57FF5A9D` | `EXP_TAG_TANK_SHELL` |
| 41 | `0xF97843DB` | `EXP_TAG_GAS_CANISTER_SMALL` |
| 42 | `0xC2814CB7` | `EXP_TAG_GAS_CANISTER_MEDIUM` |
| 43 | `0x180963D0` | `EXP_TAG_GAS_CANISTER_LARGE` |
| 44 | `0x1779E5DB` | `EXP_TAG_PETROL_CAN` |
| 45 | `0xAA609650` | `EXP_TAG_TRUCK` |
| 46 | `0x65B7AAD8` | `EXP_TAG_EXTINGUISHER_FOAM` |
| 47 | `0x5F4132F1` | `EXP_TAG_EXTINGUISHER_POWDER` |
| 48 | `0xD1C0C6D6` | `EXP_TAG_EXTINGUISHER_WATER` |
| 49 | `0x475AD1C1` | `_0x475AD1C1` |
| 50 | `0xB63E4B51` | `_0xB63E4B51` |
| 51 | `0x3A7CFE47` | `_0x3A7CFE47` |
| 52 | `0x62F7B621` | `EXP_TAG_DIR_AIR` |
| 53 | `0x1A2E46BF` | `EXP_TAG_FLASHBANG` |
| 54 | `0x6A47E497` | `EXP_TAG_PROXIMITY_MINE` |
| 55 | `0x2F842C20` | `EXP_TAG_GAS_BARREL` |
| 56 | `0x632E41DD` | `EXP_TAG_HELI` |
| 57 | `0x9404087A` | `EXP_TAG_CAR_ENGINE` |
| 58 | `0x9068E8A8` | `EXP_TAG_BREACHING_CHARGE` |
| 59 | `0x23D52DD2` | `_0x23D52DD2` |
| 60 | `0x2941D592` | `_0x2941D592` |
| 61 | `0xB8B9F601` | `EXP_TAG_CAR_ELECTRIC` |
| 62 | `0xD3DAA86D` | `_0xD3DAA86D` |
| 63 | `0xA844C0E2` | `EXP_TAG_DIR_WATER_HYDRANT_LOW` |
| 64 | `0x0AC8A943` | `_0x0AC8A943` |
| 65 | `0x9501B90A` | `_0x9501B90A` |
| 66 | `0xD14700A6` | `_0xD14700A6` |
| 67 | `0x77B301F8` | `_0x77B301F8` |

### `eDamageType` `0xD0D753FF` (19 values, raw 551, 29 copies, 17 named)

| Value | Hash | Name |
| ---: | :--- | :--- |
| 0 | `0xA421F17E` | `UNKNOWN` |
| 1 | `0xCBB56BF2` | `NONE` |
| 2 | `0xFBBC2EBC` | `MELEE` |
| 3 | `0x81043E8E` | `_0x81043E8E` |
| 4 | `0x0A8AE350` | `BULLET` |
| 5 | `0xC5403EC0` | `BULLET_RUBBER` |
| 6 | `0x992622CA` | `ARROW` |
| 7 | `0xA4D24E6E` | `EXPLOSIVE` |
| 8 | `0x1147345D` | `FIRE` |
| 9 | `0xA869C908` | `COLLISION` |
| 10 | `0x21354626` | `FALL` |
| 11 | `0xCAE075C0` | `DROWN` |
| 12 | `0x578009E3` | `ELECTRIC` |
| 13 | `0x5590F3E0` | `BARBED_WIRE` |
| 14 | `0x488C9DBA` | `FIRE_EXTINGUISHER` |
| 15 | `0x6317B786` | `SMOKE` |
| 16 | `0xCD379715` | `WATER_CANNON` |
| 17 | `0xD10788C7` | `_0xD10788C7` |
| 18 | `0xD6339CD2` | `POISON` |

### `eWeaponAttachPoint` `0x39670166` (21 values, raw 1323, 63 copies, 16 named)

| Value | Hash | Name |
| ---: | :--- | :--- |
| -1 | `0x9ACBE8A0` | `WEAPON_ATTACH_POINT_INVALID` |
| 0 | `0x7D2A64F4` | `WEAPON_ATTACH_POINT_HAND_PRIMARY` |
| 1 | `0xC1120329` | `WEAPON_ATTACH_POINT_HAND_SECONDARY` |
| 2 | `0x6C9CE41A` | `WEAPON_ATTACH_POINT_PISTOL_R` |
| 2 | `0xDE667595` | `_0xDE667595` |
| 3 | `0xC43A9394` | `WEAPON_ATTACH_POINT_PISTOL_L` |
| 4 | `0xA30CEB03` | `WEAPON_ATTACH_POINT_KNIFE` |
| 5 | `0x7F8C5936` | `WEAPON_ATTACH_POINT_LASSO` |
| 6 | `0xD771BCA9` | `WEAPON_ATTACH_POINT_THROWER` |
| 7 | `0x1F362A02` | `WEAPON_ATTACH_POINT_BOW` |
| 8 | `0xC6DAB7DB` | `WEAPON_ATTACH_POINT_BOW_ALTERNATE` |
| 9 | `0xE5943420` | `WEAPON_ATTACH_POINT_RIFLE` |
| 10 | `0xB296625D` | `WEAPON_ATTACH_POINT_RIFLE_ALTERNATE` |
| 11 | `0x7BAF0A70` | `WEAPON_ATTACH_POINT_LANTERN` |
| 12 | `0xEF133C2A` | `WEAPON_ATTACH_POINT_MELEE` |
| 13 | `0xD9D8CD1B` | `WEAPON_ATTACH_POINT_WAISTBAND` |
| 14 | `0xE3ACA1D9` | `_0xE3ACA1D9` |
| 15 | `0x1EA03AA8` | `_0x1EA03AA8` |
| 16 | `0xE0F33AF0` | `_0xE0F33AF0` |
| 17 | `0x89D101CB` | `_0x89D101CB` |
| 18 | `0xB71C312C` | `MAX_WEAPON_ATTACH_POINTS` |

Value 2 is stored twice in every copy: `WEAPON_ATTACH_POINT_PISTOL_R` and `_0xDE667595`.

## Counts

Named handling structs 6 (66 members). Weapon structs 2 (53 members). Unnamed cluster structs 4 (173 members). Classic names 56: 20 present, 36 absent, 22 host rows. Enums 5: 155 unique values from 4395 raw rows.

