# Peds, world, and shop schemas (`1.0.2.1`)

Static catalog of three `data.rpf` PSIN structs, four PSIN enums, and thirteen `common.rpf` XML roots. PSIN source is `D:\Temp\gta6-decoded-xmls\data_rpf_all_schemas.json` (2106 blobs, 4074 structs, 15039 members, 858 enums). Archive recorded there: `F:\gta6\GTA6.Xbox.v1.0.2.1-CYBERLEEK\data.rpf`. XML rows are taken from `docs/re-deep/common-xml-schemas-1.0.2.1.json` (`common.rpf`). Binary is `game_scarlett_master.exe`. Companion: [peds-world-shops-psin-1.0.2.1.json](peds-world-shops-psin-1.0.2.1.json).

Struct and enum names are the catalog strings. A hash with no catalog string is stored as `_0x...`. Member rows that repeat the same offset, hash, name, type, runtime, and extra are stored once. Enum rows that repeat the same value, hash, and name are stored once and sorted by value.

## Counts

| Set | Count |
| :--- | ---: |
| Selected structs | 3 |
| Unique struct members | 50 |
| Selected enums | 4 |
| Unique enum values | 1523 |
| Named enum values | 151 |
| XML roots | 13 |
| XML nodes | 1709 |
| XML fields | 1441 |

## PSIN structs

| Name | Hash | Bytes | Raw rows | Unique members | Named members |
| :--- | :--- | ---: | ---: | ---: | ---: |
| `CAmbientModelSets` | `0x7402A4EC` | 32 | 6 | 2 | 0 |
| `CDispatchData` | `0x17A69589` | 424 | 25 | 25 | 1 |
| `CDispatchResponse` | `0x9FFC3E87` | 136 | 23 | 23 | 4 |

### `CAmbientModelSets` `0x7402A4EC` (32 bytes, 2 members)

| Offset | Hash | Name | Type | Runtime | Extra |
| ---: | :--- | :--- | :--- | ---: | :--- |
| 0 | `0xFB5701F0` | `_0xFB5701F0` | `map` | 117 | `0x00010000` |
| 16 | `0x07A0526C` | `_0x07A0526C` | `array` | 82 | `0x00000000` |

### `CDispatchData` `0x17A69589` (424 bytes, 25 members)

| Offset | Hash | Name | Type | Runtime | Extra |
| ---: | :--- | :--- | :--- | ---: | :--- |
| 0 | `0xA7B7798E` | `_0xA7B7798E` | `f32` | 33 | `0x00000000` |
| 4 | `0x7D3A8696` | `_0x7D3A8696` | `f32` | 33 | `0x00000000` |
| 8 | `0x3F98BD8A` | `_0x3F98BD8A` | `f32` | 33 | `0x00000000` |
| 12 | `0xD708036F` | `_0xD708036F` | `f32` | 33 | `0x00000000` |
| 16 | `0xC710BC23` | `_0xC710BC23` | `i32` | 20 | `0x00000000` |
| 20 | `0xA2886E75` | `_0xA2886E75` | `u32` | 21 | `0x00000000` |
| 24 | `0xF4A423A6` | `_0xF4A423A6` | `struct` | 5 | `0x7C6AE408` |
| 64 | `0x4969913F` | `_0x4969913F` | `struct` | 5 | `0x8FF22BA2` |
| 104 | `0x68DDC7D7` | `_0x68DDC7D7` | `map` | 113 | `0x00090008` |
| 128 | `0x115F830C` | `_0x115F830C` | `map` | 113 | `0x000C000B` |
| 152 | `0xF5B2AF89` | `_0xF5B2AF89` | `map` | 113 | `0x000F000E` |
| 176 | `0x8E5650A8` | `_0x8E5650A8` | `map` | 113 | `0x00120011` |
| 200 | `0x8382E628` | `WantedResponse` | `hash` | 74 | `0x00000000` |
| 204 | `0x61B976DE` | `_0x61B976DE` | `hash` | 74 | `0x00000000` |
| 208 | `0x090F6737` | `_0x090F6737` | `hash` | 74 | `0x00000000` |
| 216 | `0x46435128` | `_0x46435128` | `array` | 82 | `0x00000000` |
| 232 | `0xCEFB038C` | `_0xCEFB038C` | `map` | 113 | `0x001A0019` |
| 256 | `0x6BB6E749` | `_0x6BB6E749` | `hash` | 74 | `0x00000000` |
| 264 | `0x9759CAA3` | `_0x9759CAA3` | `map` | 113 | `0x001F001D` |
| 288 | `0xF2917B7D` | `_0xF2917B7D` | `map` | 113 | `0x00220021` |
| 312 | `0xBF6EFE3C` | `_0xBF6EFE3C` | `map` | 113 | `0x00250024` |
| 336 | `0x4F5744F0` | `_0x4F5744F0` | `map` | 113 | `0x00280027` |
| 360 | `0x79F8F2F1` | `_0x79F8F2F1` | `array` | 82 | `0x00000000` |
| 376 | `0xC64A2E29` | `_0xC64A2E29` | `array` | 82 | `0x00000000` |
| 392 | `0x5BD49461` | `_0x5BD49461` | `struct` | 5 | `0xE32DFF77` |

### `CDispatchResponse` `0x9FFC3E87` (136 bytes, 23 members)

| Offset | Hash | Name | Type | Runtime | Extra |
| ---: | :--- | :--- | :--- | ---: | :--- |
| 0 | `0x9147229B` | `_0x9147229B` | `array` | 82 | `0x00000000` |
| 16 | `0xAE5AD0A4` | `_0xAE5AD0A4` | `hash` | 74 | `0x00000000` |
| 24 | `0x5B71A03A` | `_0x5B71A03A` | `struct` | 5 | `0x864E23FC` |
| 40 | `0x8D85F281` | `_0x8D85F281` | `array` | 82 | `0x00000000` |
| 56 | `0xACEC22BE` | `Name` | `hash` | 74 | `0x00000000` |
| 60 | `0x2AF4B353` | `_0x2AF4B353` | `hash` | 74 | `0x00000000` |
| 64 | `0xA0709360` | `_0xA0709360` | `hash` | 74 | `0x00000000` |
| 68 | `0x99851A34` | `_0x99851A34` | `hash` | 74 | `0x00000000` |
| 72 | `0xF2281D5C` | `_0xF2281D5C` | `f32` | 33 | `0x00000000` |
| 76 | `0x34DFE462` | `_0x34DFE462` | `f32` | 33 | `0x00000000` |
| 80 | `0xC71CE56C` | `_0xC71CE56C` | `array` | 82 | `0x00000000` |
| 96 | `0x56FA52DF` | `_0x56FA52DF` | `i32` | 20 | `0x00000000` |
| 100 | `0xA759BB7D` | `_0xA759BB7D` | `i32` | 20 | `0x00000000` |
| 104 | `0xA39EAB8A` | `_0xA39EAB8A` | `i8` | 16 | `0x00000000` |
| 105 | `0x1C03C588` | `MinWantedLevel` | `i8` | 16 | `0x00000000` |
| 106 | `0xFE1BF588` | `MaxWantedLevel` | `i8` | 16 | `0x00000000` |
| 108 | `0xBF87DE3F` | `_0xBF87DE3F` | `f32` | 33 | `0x00000000` |
| 112 | `0xA54F8A2C` | `_0xA54F8A2C` | `f32` | 33 | `0x00000000` |
| 116 | `0xC55A3F4D` | `_0xC55A3F4D` | `f32` | 33 | `0x00000000` |
| 120 | `0xD4CE393A` | `_0xD4CE393A` | `f32` | 33 | `0x00000000` |
| 124 | `0xBD9EB37C` | `_0xBD9EB37C` | `f32` | 33 | `0x00000000` |
| 128 | `0x250B8E7A` | `_0x250B8E7A` | `f32` | 33 | `0x00000000` |
| 132 | `0x4B621302` | `Flags` | `bitset` | 101 | `0x96E30CC8` |

## PSIN enums

| Name | Hash | Raw rows | Unique values | Named values |
| :--- | :--- | ---: | ---: | ---: |
| `ePedConfigFlags` | `0xCC278880` | 2466 | 137 | 15 |
| `ePedScriptConfigFlags` | `0x8FBDF0C8` | 6696 | 1116 | 79 |
| `ePedResetFlags` | `0x298BB421` | 2292 | 191 | 6 |
| `RadioGenre` | `0xBF2FA113` | 79 | 79 | 51 |

`ePedConfigFlags` keeps 137 unique values (15 named). `ePedResetFlags` keeps 191 unique values (6 named). `ePedScriptConfigFlags` keeps 1,116 unique values (79 named). `RadioGenre` keeps 79 unique values (51 named). The JSON companion lists every unique value. This page lists every published name.

### `ePedConfigFlags` `0xCC278880`

| Value | Hash | Name |
| ---: | :--- | :--- |
| 0 | `0x0E6334FA` | `CPED_CONFIG_FLAG_AttachedToVehicle` |
| 1 | `0xE0711590` | `CPED_CONFIG_FLAG_IsJumping` |
| 3 | `0x6ED99C1C` | `CPED_CONFIG_FLAG_IsFalling` |
| 9 | `0xE2462399` | `CPED_CONFIG_FLAG_HasBulletProofVest` |
| 10 | `0xFD8F64D0` | `CPED_CONFIG_FLAG_DisablePlayerLockon` |
| 13 | `0x52AFCBC0` | `CPED_CONFIG_FLAG_IsFiring` |
| 15 | `0xD67E8906` | `CPED_CONFIG_FLAG_IsSitting` |
| 21 | `0xD8072639` | `CPED_CONFIG_FLAG_SwimmingTasksRunning` |
| 22 | `0x32FC208B` | `CPED_CONFIG_FLAG_PedHadPhoneConversation` |
| 23 | `0x24251043` | `CPED_CONFIG_FLAG_VisibleOnScreen` |
| 29 | `0x3A3B8A35` | `CPED_CONFIG_FLAG_HasBrandishedWeapon` |
| 36 | `0xCB45361C` | `CPED_CONFIG_FLAG_NeverLeaveTrain` |
| 42 | `0x813CAED2` | `CPED_CONFIG_FLAG_IsClimbing` |
| 106 | `0x1CC1B8A1` | `CPED_CONFIG_FLAG_CannotBeTargetedByPlayer` |
| 111 | `0xA05E7CA3` | `CPED_CONFIG_FLAG_TargettableWithNoLos` |

### `ePedScriptConfigFlags` `0x8FBDF0C8`

| Value | Hash | Name |
| ---: | :--- | :--- |
| 1 | `0x7BAEFF15` | `PCF_AllowMedicsToAttend` |
| 6 | `0xC65DF32A` | `PCF_DisableExitThroughWindscreen` |
| 7 | `0xB2080C90` | `PCF_DontInfluenceWantedLevel` |
| 8 | `0xB036EB74` | `PCF_DisableLockonToRandomPeds` |
| 9 | `0x50914C28` | `PCF_AllowLockonToFriendlyPlayers` |
| 13 | `0x8C114A94` | `PCF_OpenDoorArmIK` |
| 16 | `0xF551F7C3` | `PCF_DontReactFromExplosions` |
| 17 | `0x2B64DDA2` | `PCF_DontReactFromFire` |
| 21 | `0x12D5C9CC` | `PCF_FallsOutOfVehicleWhenKilled` |
| 25 | `0x17F0DE03` | `PCF_DisableMelee` |
| 31 | `0x96C9C30F` | `PCF_KeepRelationshipGroupAfterCleanUp` |
| 32 | `0x33E833A0` | `PCF_PreventPedFromReactingToBeingJacked` |
| 33 | `0x20C49C00` | `PCF_CanAttackFriendly` |
| 36 | `0x25002AED` | `PCF_DisableLadderClimbing` |
| 37 | `0x78D313B7` | `PCF_CanActivateRagdollWhenVehicleUpsideDown` |
| 38 | `0xD9333A66` | `PCF_AlwaysRespondToCriesForHelp` |
| 39 | `0x9293225E` | `PCF_DisableBloodPoolCreation` |
| 40 | `0xE03A169C` | `PCF_ShouldFixIfNoCollision` |
| 41 | `0x65D96BEC` | `PCF_DontEnterVehiclesInPlayersGroup` |
| 42 | `0xAE13EB89` | `PCF_PreventAllMeleeTaunts` |
| 43 | `0xC8901F41` | `PCF_AlwaysSeeApproachingVehicles` |
| 44 | `0x156005B4` | `PCF_AllowPlayerToInterruptVehicleEntryExit` |
| 45 | `0xADA1D5BE` | `PCF_OnlyAttackLawIfPlayerIsWanted` |
| 46 | `0x8306D1AE` | `PCF_PedsJackingMeDontGetIn` |
| 47 | `0x4B044D55` | `PCF_PedIgnoresAnimInterruptEvents` |
| 48 | `0x6189AF59` | `PCF_IsInCustody` |
| 49 | `0xD45D2E7E` | `PCF_ForceStandardBumpReactionThresholds` |
| 50 | `0x886B5D90` | `PCF_LawWillOnlyAttackIfPlayerIsWanted` |
| 51 | `0xB4330555` | `PCF_PreventAutoShuffleToDriversSeat` |
| 52 | `0xBD04BB33` | `PCF_UseKinematicModeWhenStationary` |
| 53 | `0xD76A6E83` | `PCF_DoNothingWhenOnFootByDefault` |
| 55 | `0x152313DA` | `PCF_DontActivateRagdollOnVehicleCollisionWhenDead` |
| 56 | `0xD0258255` | `PCF_HasBeenInArmedCombat` |
| 57 | `0x611DA6EA` | `PCF_Avoidance_Ignored_by_All` |
| 58 | `0xC5FE9C47` | `PCF_ForcedToUseSpecificGroupSeatIndex` |
| 59 | `0x88B9AC1C` | `PCF_DisableExplosionReactions` |
| 60 | `0xF0428899` | `PCF_ForcedToStayInCover` |
| 61 | `0x6F799049` | `PCF_GeneratesSoundEvents` |
| 62 | `0x18A67BDA` | `PCF_AllowToBeTargetedInAVehicle` |
| 63 | `0x1824AC03` | `PCF_WaitForDirectEntryPointToBeFreeWhenExiting` |
| 64 | `0xDCCB4C7D` | `PCF_OnlyRequireOnePressToExitVehicle` |
| 65 | `0x1D0AAB0F` | `PCF_ForceExitToSkyDive` |
| 67 | `0xD11EB7AA` | `PCF_DisablePedAvoidance` |
| 69 | `0xF7C90E2C` | `PCF_DisablePanicInVehicle` |
| 85 | `0xB84DD8A0` | `PCF_OnlyUseForcedSeatWhenEnteringHeliInGroup` |
| 86 | `0x76D4C0AE` | `PCF_ShouldChargeNow` |
| 125 | `0x5E9A3467` | `PCF_DisableDragDamage` |
| 131 | `0x25BB01F1` | `PCF_DisableGrappleByPlayer` |
| 140 | `0x9F040BE2` | `PCF_PreventDraggedOutOfCarThreatResponse` |
| 145 | `0x4DFA2CB4` | `PCF_ForceMeleeDamage` |
| 180 | `0x59D3A97A` | `PCF_KeepTasksAfterCleanUp` |
| 181 | `0xD021799A` | `PCF_AllowMinorReactionsAsMissionPed` |
| 182 | `0x10AA850B` | `PCF_ForceDieInCar` |
| 197 | `0x42879AEF` | `PCF_BlockWeaponSwitching` |
| 202 | `0x3FB5D3BB` | `PCF_SteersAroundVehicles` |
| 207 | `0x2463C309` | `PCF_ResetLastVehicleOnVehicleExit` |
| 209 | `0xC897B948` | `PCF_NoCriticalHits` |
| 210 | `0x72B1E671` | `PCF_UpperBodyDamageAnimsOnly` |
| 211 | `0xBFDE5149` | `PCF_DrownsInWater` |
| 212 | `0xBAD60714` | `PCF_DiesInstantlyWhenSwimming` |
| 213 | `0x74A7BF09` | `PCF_DrownsInSinkingVehicle` |
| 215 | `0x8C7C276B` | `PCF_StayInCarOnJack` |
| 216 | `0xD788383D` | `PCF_CanBeShotInVehicle` |
| 220 | `0x7A7A8B74` | `PCF_TargettableWithNoLos` |
| 222 | `0xB0EEFEF6` | `PCF_NeverLeavesGroup` |
| 225 | `0xEBBAA1B1` | `PCF_WillRemainOnBoatAfterMissionEnds` |
| 229 | `0x63FFEE60` | `PCF_DisableEvasiveDives` |
| 233 | `0xBC63C52C` | `PCF_TreatNonFriendlyAsHateWhenInCombat` |
| 247 | `0x8DEEC913` | `PCF_DisableMountSpawning` |
| 310 | `0xE68FAAFB` | `PCF_CanLosePropsOnDamage` |
| 519 | `0xEF907EF5` | `PCF_DisableCrouching` |
| 527 | `0x23896A68` | `PCF_DisableJumping` |
| 528 | `0x21415551` | `PCF_DisableClimbing` |
| 540 | `0xB8BC3E42` | `PCF_InfiniteStamina` |
| 546 | `0xD94D07DA` | `PCF_DontCloseVehicleDoor` |
| 634 | `0xA8EF7EF1` | `PCF_DisableTalk` |
| 724 | `0x36556A69` | `PCF_DisablePlayerLockon` |
| 790 | `0xC44A4F80` | `PCF_DisableTakeOffArmour` |
| 801 | `0x5646B1C8` | `PCF_DisableSurrender` |

### `ePedResetFlags` `0x298BB421`

| Value | Hash | Name |
| ---: | :--- | :--- |
| 3 | `0xDF954FB7` | `CPED_RESET_FLAG_IsClimbing` |
| 7 | `0xBFCF5E60` | `CPED_RESET_FLAG_IsJumping` |
| 8 | `0xF67BBA2D` | `CPED_RESET_FLAG_IsVaulting` |
| 30 | `0x2E72440F` | `CPED_RESET_FLAG_IsFalling` |
| 138 | `0xD71F2CB7` | `CPED_RESET_FLAG_DisablePlayerLockon` |
| 174 | `0x15081C47` | `CPED_RESET_FLAG_ForcePedToStrafe` |

### `RadioGenre` `0xBF2FA113`

| Value | Hash | Name |
| ---: | :--- | :--- |
| 209298606 | `0x447538D6` | `Radio_Genre_African_Jazz` |
| 296341052 | `0xBBF8387B` | `Radio_Genre_Haitian` |
| 346993750 | `0x12D21258` | `Radio_Genre_Off` |
| 455056945 | `0x32A58369` | `Radio_Genre_Reggae_Modern` |
| 605492408 | `0xE26673C1` | `Radio_Genre_Modern_Hip_Hop` |
| 661235411 | `0xDDC9CA61` | `Radio_Genre_Surf` |
| 755781297 | `0x13991B55` | `Radio_Genre_Country` |
| 759377825 | `0x479D6A20` | `Radio_Genre_Mexican` |
| 786161105 | `0xF08E5646` | `Radio_Genre_Latin_Hip_Hop` |
| 816350179 | `0x0CFF8165` | `Radio_Genre_Modern_Rock` |
| 1103732144 | `0x66BFA64F` | `Radio_Genre_Thrash_Metal` |
| 1107936923 | `0x78E50BEB` | `Radio_Genre_Smooth_Jazz` |
| 1112776945 | `0xE9A8D048` | `Radio_Genre_Synth_Pop` |
| 1177006191 | `0x3E163438` | `Radio_Genre_Motown` |
| 1277260981 | `0xE5872686` | `Radio_Genre_Club_Dance` |
| 1378379012 | `0x7C1817CF` | `Radio_Genre_Unspecified` |
| 1417109668 | `0x8CFFFE57` | `Radio_Genre_Classic_Hip_Hop` |
| 1417122381 | `0x45464C17` | `Radio_Genre_Club_Techno` |
| 1584066387 | `0xFFA5FEBE` | `Radio_Genre_Funk` |
| 1630929035 | `0xEE83EB52` | `Radio_Genre_Reggae` |
| 1648310509 | `0x400C927B` | `Radio_Genre_Club_Edm` |
| 1708066816 | `0x0CE1CE49` | `Radio_Genre_Club_Pop` |
| 1807059638 | `0xB22640DF` | `Radio_Genre_Classic_Rock` |
| 1929265185 | `0xA4BC681D` | `Radio_Genre_Nu_Metal` |
| 1941695132 | `0x2B65838D` | `Radio_Genre_All` |
| 2095991732 | `0x46F7AB2A` | `Radio_Genre_Blues` |
| 2130096061 | `0xC0A79CEB` | `Radio_Genre_Hip_Hop` |
| 2184800088 | `0x7582F6C4` | `Radio_Genre_Latin` |
| 2214508158 | `0xFFF9D6A4` | `Radio_Genre_Reggae_Classic` |
| 2341166665 | `0x6CCED73C` | `Radio_Genre_Metal` |
| 2670480874 | `0xA1ECE58E` | `Radio_Genre_Club_House` |
| 2788541578 | `0x21724619` | `Radio_Genre_African_Dance` |
| 2926455860 | `0xEC98A25B` | `Radio_Genre_Country_Modern` |
| 2942569632 | `0x133D378B` | `Radio_Genre_Rock` |
| 3077057645 | `0x76F4B491` | `Radio_Genre_Grime` |
| 3291968727 | `0x69D4DAD5` | `Radio_Genre_Country_Classic` |
| 3404639935 | `0x30BCD62D` | `Radio_Genre_Classical` |
| 3555764384 | `0x3DCF6515` | `Radio_Genre_African_Pop` |
| 3669492328 | `0x243BAC1F` | `Radio_Genre_Pop_Rnb` |
| 3718551838 | `0x4847F5F1` | `Radio_Genre_Latin_Pop` |
| 3780942666 | `0x243325F6` | `Radio_Genre_Dance` |
| 3805761838 | `0x16EE238C` | `Radio_Genre_Latin_Dance` |
| 3941384435 | `0x458AEA74` | `Radio_Genre_Pop` |
| 3944434105 | `0x12ECC754` | `Radio_Genre_Jazz` |
| 4018385692 | `0xF88E59B9` | `Radio_Genre_Soul` |
| 4072438912 | `0x09B16CDA` | `Radio_Genre_Punk` |
| 4116148328 | `0x28F91158` | `Radio_Genre_Rhythm_And_Blues` |
| 4155515785 | `0x1A98C5ED` | `Radio_Genre_African` |
| 4262368227 | `0xF30B162C` | `Radio_Genre_Hair_Metal` |
| 4268050413 | `0xFFD9865C` | `Radio_Genre_Meditation` |
| 4269304880 | `0x6FB05077` | `Radio_Genre_Talk_Radio` |

## Common XML roots

| Root | Files | Nodes | Fields | Identity samples |
| :--- | ---: | ---: | ---: | ---: |
| `CCombatInfoMgr` | 1 | 103 | 94 | 12 |
| `CDamageDataManager` | 5 | 557 | 425 | 12 |
| `CCoverProcessorTuning` | 3 | 215 | 214 | 0 |
| `CPedAccuracyManager` | 1 | 68 | 65 | 2 |
| `CPedInventoryLoadOutManager` | 1 | 50 | 40 | 12 |
| `CPedMotivationInfoManager` | 1 | 41 | 30 | 12 |
| `CPedSpeedDataBlock` | 1 | 191 | 132 | 12 |
| `CFleeDecisionMakerData` | 1 | 73 | 35 | 8 |
| `CContentsOfWeatherXmlFile` | 1 | 139 | 116 | 12 |
| `OceanSimPresets` | 1 | 22 | 18 | 4 |
| `Relationships__GroupsData` | 1 | 6 | 4 | 12 |
| `Respawn__MetaData` | 1 | 18 | 16 | 12 |
| `CTuningFile` | 6 | 226 | 252 | 12 |

Shop-adjacent layout is `CPedInventoryLoadOutManager`. World weather, ocean, relationships, and respawn sit beside the ped combat, cover, accuracy, motivation, speed, and flee roots. `CTuningFile` is the shared tuning wrapper.

### `CCombatInfoMgr` (1 files, 103 nodes, 94 fields)

| Path | Kind | Value |
| :--- | :--- | :--- |
| `/CCombatInfoMgr/CombatInfos/Item` | `type` | `CCombatInfo` |
| `/CCombatInfoMgr/CombatInfos/Item/Name` | `text` | `PLAYER` |
| `/CCombatInfoMgr/CombatInfos/Item/Name` | `text` | `Player_OpenWorld` |
| `/CCombatInfoMgr/CombatInfos/Item/Name` | `text` | `Player_HitSquad` |
| `/CCombatInfoMgr/CombatInfos/Item/Name` | `text` | `BOSS_RAINA` |
| `/CCombatInfoMgr/CombatInfos/Item/Name` | `text` | `BOSS_SHACKFIGHT` |
| `/CCombatInfoMgr/CombatInfos/Item/Name` | `text` | `BOSS_COKEHEAD` |
| `/CCombatInfoMgr/CombatInfos/Item/Name` | `text` | `ST3_ENEMY_HEAVY` |
| `/CCombatInfoMgr/CombatInfos/Item/Name` | `text` | `ST3_ENEMY_LIGHT` |
| `/CCombatInfoMgr/CombatInfos/Item/Name` | `text` | `AGGRO_UNTRAINED` |
| `/CCombatInfoMgr/CombatInfos/Item/Name` | `text` | `AGGRO_STRONG` |
| `/CCombatInfoMgr/CombatInfos/Item/Name` | `text` | `AGGRO_MIX` |

Root children:

| Tag | Min | Max |
| :--- | ---: | ---: |
| `CombatInfos` | 1 | 1 |

### `CDamageDataManager` (5 files, 557 nodes, 425 fields)

| Path | Kind | Value |
| :--- | :--- | :--- |
| `/CDamageDataManager/DamageCleanlinessDatas/Item` | `key` | `PS_SMALL` |
| `/CDamageDataManager/DamageCleanlinessDatas/Item` | `type` | `sDamageCleanlinessData` |
| `/CDamageDataManager/DamageCleanlinessDatas/Item/RegionData/Item` | `key` | `Limb` |
| `/CDamageDataManager/DamageCleanlinessDatas/Item/RegionData/Item/WeaponData/Item` | `key` | `AMMO_LAUNCHED_SPEAR` |
| `/CDamageDataManager/DamageCleanlinessDatas/Item/RegionData/Item/WeaponData/Item` | `key` | `AMMO_GPMG` |
| `/CDamageDataManager/DamageCleanlinessDatas/Item/RegionData/Item/WeaponData/Item` | `key` | `AMMO_HVYRIFLE` |
| `/CDamageDataManager/DamageCleanlinessDatas/Item/RegionData/Item/WeaponData/Item` | `key` | `AMMO_HVYSMG` |
| `/CDamageDataManager/DamageCleanlinessDatas/Item/RegionData/Item/WeaponData/Item` | `key` | `AMMO_LMG` |
| `/CDamageDataManager/DamageCleanlinessDatas/Item/RegionData/Item/WeaponData/Item` | `key` | `AMMO_MARKSMAN` |
| `/CDamageDataManager/DamageCleanlinessDatas/Item/RegionData/Item/WeaponData/Item` | `key` | `AMMO_MINIGUN` |
| `/CDamageDataManager/DamageCleanlinessDatas/Item/RegionData/Item/WeaponData/Item` | `key` | `AMMO_PISTOL` |
| `/CDamageDataManager/DamageCleanlinessDatas/Item/RegionData/Item/WeaponData/Item` | `key` | `AMMO_REVOLVER` |

Root children:

| Tag | Min | Max |
| :--- | ---: | ---: |
| `DamageCleanlinessDatas` | 0 | 1 |
| `DamageModifiers` | 0 | 1 |
| `DismembermentData` | 0 | 1 |
| `HitReactData` | 0 | 1 |
| `HitReactGripData` | 0 | 1 |

### `CCoverProcessorTuning` (3 files, 215 nodes, 214 fields)

Root children:

| Tag | Min | Max |
| :--- | ---: | ---: |
| `fAdditionalDistanceFromTreeToRejectAdditionalCoverpoints` | 1 | 1 |
| `fAICanAimSweepCount` | 1 | 1 |
| `fAICanAimTestHeight` | 1 | 1 |
| `fAICanAimTestLength` | 1 | 1 |
| `fAICanAimMinClearanceDistance` | 1 | 1 |
| `fAICanAimMinClearPercentage` | 1 | 1 |
| `fBruteForceLinkSearchCoverToCoverDotMin` | 1 | 1 |
| `fCombinedCoverDirectionVsCoverToCoverDotValueTolerance` | 1 | 1 |
| `fCornerCoverPointDotThreshold` | 1 | 1 |
| `fCornerCoverValidationSegmentMinDotValue` | 1 | 1 |
| `fCornerDistanceCheckMaxDistanceToCorner` | 1 | 1 |
| `fCornerDistanceCheckProbeLength` | 1 | 1 |
| `fCornerDistanceCheckResolutionFine` | 1 | 1 |
| `fCornerDistanceCheckResolutionCoarse` | 1 | 1 |
| `fCornerLinkCoverDirectionValidationDot` | 1 | 1 |
| `fCornerLinkCoverDirectionValidationDot_Relaxed` | 1 | 1 |
| `fCornerLinkCoverTestMinCoverPercentage` | 1 | 1 |
| `fCoverLinkMaxMissingCoverDistance` | 1 | 1 |
| `fCornerLinkDistanceBackFromCover` | 1 | 1 |
| `fCornerTestCapsuleSize` | 1 | 1 |
| `fCornerTestTestLength` | 1 | 1 |
| `fCornerVantageDistanceBack` | 1 | 1 |
| `fCornerVantageHighCoverTestHeight` | 1 | 1 |
| `fCornerVantageLowCoverTestHeightDelta` | 1 | 1 |
| `fCornerVantageTestLength` | 1 | 1 |
| `fCornerVantageTestStepOutDistance` | 1 | 1 |
| `fCoverArcTestHeight_LowCover` | 1 | 1 |
| `fCoverArcTestHeight_HighCover` | 1 | 1 |
| `fCoverArcTestLength_LowCover` | 1 | 1 |
| `fCoverArcTestLength_HighCover` | 1 | 1 |
| `fCoverArcTestStepOutPositionDistance` | 1 | 1 |
| `fCoverClearanceTestCapsuleRadius` | 1 | 1 |
| `fCoverClearanceTestLowCoverHeight` | 1 | 1 |
| `fCoverClearanceTestStartHeight` | 1 | 1 |
| `fCoverClearanceTestHighCoverHeight` | 1 | 1 |
| `fCornerFallawayDotValue` | 1 | 1 |
| `fCoverLinkAcrossWallMaxDistance` | 1 | 1 |
| `fCoverLinkCapsuleSize` | 1 | 1 |
| `fCoverLinkCombiningAngleThreshold` | 1 | 1 |
| `fCoverLinkCoverTestDistanceBackFromCover` | 1 | 1 |
| `fCoverLinkCoverProneTestHeight` | 1 | 1 |
| `fCoverLinkCoverLowTestHeight` | 1 | 1 |
| `fCoverLinkCoverHighTestHeight` | 1 | 1 |
| `fCoverLinkCoverTestResolution` | 1 | 1 |
| `fCoverLinkDotProductAbsoluteMin` | 1 | 1 |
| `fCoverLinkDotProductMin` | 1 | 1 |
| `fCoverLinkHeight` | 1 | 1 |
| `fCoverPointCornerOverlapRange` | 1 | 1 |
| `fCoverPointDistanceFromCover` | 1 | 1 |
| `fCoverPointOverlapRange` | 1 | 1 |
| `fCoverPointSearchCoverDirectionDotMin` | 1 | 1 |
| `fCoverPointSpacing` | 1 | 1 |
| `fCoverPointSpotRemovalSearchDistance` | 1 | 1 |
| `fCoverPositionAlongCoverDirectionScale` | 1 | 1 |
| `fCoverPositionUpdateCapsuleRadius` | 1 | 1 |
| `fCoverPositionUpdateZBuffer` | 1 | 1 |
| `fCoverProbeCapsuleSize` | 1 | 1 |
| `fCoverSegmentValidationSmallDistSq` | 1 | 1 |
| `fCoverSegmentValidationMinDotValue_SmallDist` | 1 | 1 |
| `fCoverSegmentValidationMinDotValue` | 1 | 1 |
| `fCoverSegmentValidationMinDotValue_ForcedCover` | 1 | 1 |
| `fCoverSegmentValidationMinDotValue_HighCover` | 1 | 1 |
| `fCoverSlopeCapsuleRadius` | 1 | 1 |
| `fCoverSlopeMinDenominator` | 1 | 1 |
| `fCoverSlopeMinGradient` | 1 | 1 |
| `fCoverSlopeMaxGradient` | 1 | 1 |
| `fCoverSlopeMinDepth` | 1 | 1 |
| `fCoverSlopeMaxDepth` | 1 | 1 |
| `fCoverSlopeProbeDepth` | 1 | 1 |
| `fCoverSlopeZOffset` | 1 | 1 |
| `fCoverSlopeZOffsetInterval` | 1 | 1 |
| `fCoverTestDepth` | 1 | 1 |
| `fCoverTestHalfWidth` | 1 | 1 |
| `fCoverTestStartDistanceBackFromCover` | 1 | 1 |
| `fCoverTestStartHeight` | 1 | 1 |
| `fCoverTestStartToEndMinimunHeight` | 1 | 1 |
| `fCoverTestFullCoverLastValidStartHeight` | 1 | 1 |
| `fCoverTestPartialCoverLastValidStartHeight` | 1 | 1 |
| `fCoverTestSmoothWallPercentageValidationThreshold` | 0 | 1 |
| `fCoverTestMissedProbesPercentageValidationThreshold` | 0 | 1 |
| `fCoverToCoverDistanaceBetweenGroundProbes` | 1 | 1 |
| `fCoverToCoverGroundTestBuffer` | 1 | 1 |
| `fCoverToCoverLinkCoverDirectionDot_High` | 1 | 1 |
| `fCoverToCoverLinkCoverDirectionDot_Low` | 1 | 1 |
| `fCoverToCoverLinkCoverDirectionDot_Medium` | 1 | 1 |
| `fCoverToCoverLinkDotProductMin` | 1 | 1 |
| `fCoverToCoverMaxGroundDifference` | 1 | 1 |
| `fCoverToCoverMaxLinkDistance` | 1 | 1 |
| `fCoverWindowPopoverSearchCapsuleLength` | 1 | 1 |
| `fCoverWindowPopoverSearchCapsuleWidth` | 1 | 1 |
| `fCoverWindowPopoverSearchHeight` | 1 | 1 |
| `fDistanceAboveNavmeshToPlaceCoverEdge` | 1 | 1 |
| `fDistanceBackFromCoverProbeStart` | 1 | 1 |
| `fDistanceFromCornerForCornerPoint` | 1 | 1 |
| `fDoorMaxDistanceFromPoint` | 1 | 1 |
| `fDistanceToCorner` | 1 | 1 |
| `fDistanceToWindowSq` | 1 | 1 |
| `fDoorCoverDirectionDotValueThreshold` | 1 | 1 |
| `fDoorTestCapsuleSize` | 1 | 1 |
| `fDoorTestHeight` | 1 | 1 |
| `fDoorTestLength` | 1 | 1 |
| `fDotToWindowCoverDirection` | 1 | 1 |
| `fDoubleDoorDistanceSq` | 1 | 1 |
| `fDoubleDoorHeightDiffMax` | 1 | 1 |
| `fDynamicCoverCombinedAABBGrowAmount` | 1 | 1 |
| `fDynamicCoverCombineLinksMinDotValue` | 1 | 1 |
| `fDynamicCoverDirectionDetectionDistance` | 1 | 1 |
| `fDynamicCoverLinkLegth_NoCover` | 1 | 1 |
| `fDynamicCoverLinkLegth_OnePoint` | 1 | 1 |
| `fDynamicCoverLinkLegth_TwoPoints` | 1 | 1 |
| `fDynamicCoverMaxGridEdgeLength` | 1 | 1 |
| `fDynamicCoverMinGridEdgeLength` | 1 | 1 |
| `fDynamicCoverMaxLinkLengthSq` | 1 | 1 |
| `fDynamicCoverMinLinkLengthSq` | 1 | 1 |
| `fDynamicCoverPointDistanceFromCorner` | 1 | 1 |
| `fDynamicCoverSphereTestRadius` | 1 | 1 |
| `fDynamicEdgeDetectionZDistanceFromGround` | 1 | 1 |
| `fEdgeSmoothingLengthSq` | 1 | 1 |
| `bEnableDuckHeight` | 1 | 1 |
| `fExtraDoorWidth` | 1 | 1 |
| `fFindCoverHeightIncrement` | 1 | 1 |
| `fHeightCeilingTestPosOffset` | 1 | 1 |
| `fGroundProbeCapsuleSize` | 1 | 1 |
| `fGroundProbeExtendedTestLength` | 1 | 1 |
| `fGroundProbeMaxDifferenceInStandingSpaceZ` | 1 | 1 |
| `fGroundProbeStandingSpaceRadius` | 1 | 1 |
| `fGroundProbeTestTolerance` | 1 | 1 |
| `fGroundProbeRelaxedTestTolerance` | 1 | 1 |
| `fGroundProbeZBuffer` | 1 | 1 |
| `fHighCoverHeight` | 1 | 1 |
| `fHighCoverProbeDistanceMax` | 1 | 1 |
| `fInsideCornerDirectionDotValueMax` | 1 | 1 |
| `fInsideCornerExistingPointSearchDistance` | 1 | 1 |
| `fInsideCornerNearbyPointSearchDistance` | 1 | 1 |
| `fInsideCornerPointToPointDotThreshold` | 1 | 1 |
| `fInteriorThresholdTestDistance` | 1 | 1 |
| `fLinkTestMaxZDiffAlongGround` | 1 | 1 |
| `fLowCoverHeight` | 1 | 1 |
| `fLowCoverHeightForAimOver` | 1 | 1 |
| `fLowCoverForcedPartialHeight` | 1 | 1 |
| `fMaxCornerLinkDistanceSq` | 1 | 1 |
| `fMaxLinkDistanceSq` | 1 | 1 |
| `fMaxObjectUprootForce` | 1 | 1 |
| `fMaxPolyEdgeSteepnessAngle` | 1 | 1 |
| `fMaxPolySteepnessAngle` | 1 | 1 |
| `fMaxTreeBoundRadius` | 1 | 1 |
| `fMaxTreeRadiusForRoundCover` | 1 | 1 |
| `fMaxTreePlacementZDiff` | 1 | 1 |
| `fMaxWallToNeitherWallWidth` | 1 | 1 |
| `fMaxWaterDepth` | 1 | 1 |
| `fMaxWindowWidthSq` | 1 | 1 |
| `fMinDifferenceInProbeDepthToCountAsCorner` | 1 | 1 |
| `fMinLinkDistanceToTestForCover` | 1 | 1 |
| `fMinObjectMass` | 1 | 1 |
| `fMinRockExtent` | 1 | 1 |
| `fMinTreeRadiusForCover` | 1 | 1 |
| `fMinTreeRadiusForRoundCover` | 1 | 1 |
| `fNarrowWindowOpeningSize` | 1 | 1 |
| `fNarrowCornerOpeningSize` | 1 | 1 |
| `fNonCornerCoverPointDotThreshold` | 1 | 1 |
| `fNormalLinkDistanceBackFromCover` | 1 | 1 |
| `fOpeningCoverPointRemovalSearchDistanceSq` | 1 | 1 |
| `fOpeningCoverPointSearchDotValue` | 1 | 1 |
| `fPointToCoverDistanceMax` | 1 | 1 |
| `fRelaxedCornerRotationDegrees` | 1 | 1 |
| `fSmallWindowWidth` | 1 | 1 |
| `fSpreadOfHeightTest` | 1 | 1 |
| `fHeightCeilingTestCapsuleRadius` | 1 | 1 |
| `fHeightTestMaxHitDistance` | 1 | 1 |
| `fStraightEdgeAdjacencyDotValue` | 1 | 1 |
| `fSweptSegmentCoverDirectionMaxAngle` | 1 | 1 |
| `fSweptSegmentCoverDirectionMinAngle` | 1 | 1 |
| `fTreeCoverHeight` | 1 | 1 |
| `fUnderWindowCoverPointSpacing` | 1 | 1 |
| `fUpdateCoverPositionEndHeight` | 1 | 1 |
| `fUpdateCoverPositionStartHeight` | 1 | 1 |
| `fUpdateCoverPositionAverageTolerance` | 1 | 1 |
| `fVeryLowCoverHeight` | 1 | 1 |
| `fWindowCoverDirectionDotValue` | 1 | 1 |
| `fWindowHeightTestResolution` | 1 | 1 |
| `fWindowTestCapsuleSize` | 1 | 1 |
| `fWindowTestLength` | 1 | 1 |
| `fWindowMaxDistanceFromPoint` | 1 | 1 |
| `fWindowMinimumDistanceBorderToCornerPoint` | 1 | 1 |
| `fAIStairsCheckSideDistance` | 1 | 1 |
| `fAIStairsCheckDepth` | 1 | 1 |
| `fAIStairsCheckWidth` | 1 | 1 |
| `iCoverPositionUpdateNumProbes` | 1 | 1 |
| `iCoverSlopeNumProbes` | 1 | 1 |
| `iNumAttempts` | 1 | 1 |
| `iNumCoverTestRowsY` | 1 | 1 |
| `iNumDebugCoverPointsToProcessPerFrame` | 1 | 1 |
| `iNumSegmentRowsToUseForUpdatedCoverDirection` | 1 | 1 |
| `fVantagePointAngleIncrement` | 1 | 1 |
| `fVantagePointDistanceBackFromEdge` | 1 | 1 |
| `fVantagePointMinScore` | 1 | 1 |
| `fVantagePointOverlapRange` | 1 | 1 |
| `fVantagePointTestCapsuleWidth` | 1 | 1 |
| `fVantagePointTestHeight` | 1 | 1 |
| `fVantagePointTestMinDistance` | 1 | 1 |
| `fVantagePointTestMinViewAngle` | 1 | 1 |
| `fVantagePointTestProbeLength` | 1 | 1 |
| `bForceCoverPointsAlongEdges` | 1 | 1 |
| `fMinDistanceToForceCoverPoint` | 1 | 1 |
| `fMinEdgeSizeToForceCoverPoint` | 1 | 1 |
| `fOptimizationSameGroupHeightDiffThreshold` | 1 | 1 |
| `fOptimizationSimilarSlopeDotThreshold` | 1 | 1 |
| `fOptimizationSimilarSlopeRejectionDotThreshold` | 0 | 1 |
| `fOptimizationSimilarSlopeLookAheadDistanceSq` | 1 | 1 |
| `bOptimizationAlignCoverGroupsIfHeightChanges` | 1 | 1 |
| `fOptimizationAlignSlopeXYDistSqThreshold` | 1 | 1 |
| `fOptimizationAlignSlopeHeightDiffThreshold` | 1 | 1 |
| `fCoverLinkCoverHeightTestDiff` | 0 | 1 |
| `fCoverTestLowestRequiredHeight` | 0 | 1 |

### `CPedAccuracyManager` (1 files, 68 nodes, 65 fields)

| Path | Kind | Value |
| :--- | :--- | :--- |
| `/CPedAccuracyManager/AccuracyModifiers/Item` | `key` | `COMPANION` |
| `/CPedAccuracyManager/AccuracyModifiers/Item` | `key` | `Default` |

Root children:

| Tag | Min | Max |
| :--- | ---: | ---: |
| `AccuracyModifiers` | 1 | 1 |

### `CPedInventoryLoadOutManager` (1 files, 50 nodes, 40 fields)

| Path | Kind | Value |
| :--- | :--- | :--- |
| `/CPedInventoryLoadOutManager/LoadOuts/Item/Name` | `text` | `LOADOUT_DEFAULT` |
| `/CPedInventoryLoadOutManager/LoadOuts/Item/Name` | `text` | `LOADOUT_ANIMAL` |
| `/CPedInventoryLoadOutManager/LoadOuts/Item/Items/Item` | `type` | `CLoadOutWeapon` |
| `/CPedInventoryLoadOutManager/LoadOuts/Item/Name` | `text` | `LOADOUT_ALLIGATOR` |
| `/CPedInventoryLoadOutManager/LoadOuts/Item/Name` | `text` | `LOADOUT_BEAR` |
| `/CPedInventoryLoadOutManager/LoadOuts/Item/Name` | `text` | `LOADOUT_HORSE` |
| `/CPedInventoryLoadOutManager/LoadOuts/Item/Name` | `text` | `LOADOUT_COUGAR` |
| `/CPedInventoryLoadOutManager/LoadOuts/Item/Name` | `text` | `LOADOUT_COYOTE` |
| `/CPedInventoryLoadOutManager/LoadOuts/Item/Name` | `text` | `LOADOUT_DEER` |
| `/CPedInventoryLoadOutManager/LoadOuts/Item/Name` | `text` | `LOADOUT_FOX` |
| `/CPedInventoryLoadOutManager/LoadOuts/Item/Name` | `text` | `LOADOUT_MUSKRAT` |
| `/CPedInventoryLoadOutManager/LoadOuts/Item/Name` | `text` | `LOADOUT_SHARK` |

Root children:

| Tag | Min | Max |
| :--- | ---: | ---: |
| `DefaultLoadout` | 1 | 1 |
| `LoadOuts` | 1 | 1 |
| `NamedLoadoutItems` | 1 | 1 |

### `CPedMotivationInfoManager` (1 files, 41 nodes, 30 fields)

| Path | Kind | Value |
| :--- | :--- | :--- |
| `/CPedMotivationInfoManager/EventMotivationImpactProfiles/Item` | `key` | `DEFAULT` |
| `/CPedMotivationInfoManager/EventMotivationImpactProfiles/Item/EventTypes/Item` | `key` | `HighImpact` |
| `/CPedMotivationInfoManager/EventMotivationImpactProfiles/Item/EventTypes/Item` | `key` | `MediumHighImpact` |
| `/CPedMotivationInfoManager/EventMotivationImpactProfiles/Item/EventTypes/Item` | `key` | `MediumImpact` |
| `/CPedMotivationInfoManager/EventMotivationImpactProfiles/Item/EventTypes/Item` | `key` | `MediumLowImpact` |
| `/CPedMotivationInfoManager/EventMotivationImpactProfiles/Item/EventTypes/Item` | `key` | `LowImpact` |
| `/CPedMotivationInfoManager/EventMotivationImpactProfiles/Item` | `key` | `AGGRO` |
| `/CPedMotivationInfoManager/EventMotivationImpactProfiles/Item` | `key` | `DEFAULT_HORSE` |
| `/CPedMotivationInfoManager/EventMotivationImpactProfiles/Item` | `key` | `PLAYER_HORSE_BONDING_LEVEL_0` |
| `/CPedMotivationInfoManager/EventMotivationImpactProfiles/Item` | `key` | `PLAYER_HORSE_BONDING_LEVEL_1` |
| `/CPedMotivationInfoManager/EventMotivationImpactProfiles/Item` | `key` | `PLAYER_HORSE_BONDING_LEVEL_2` |
| `/CPedMotivationInfoManager/EventMotivationImpactProfiles/Item` | `key` | `PLAYER_HORSE_BONDING_LEVEL_3` |

Root children:

| Tag | Min | Max |
| :--- | ---: | ---: |
| `EventMotivationImpactProfiles` | 1 | 1 |
| `PedMotivationDefinitions` | 1 | 1 |
| `DefaultFearProfileName` | 1 | 1 |
| `aFearResponseProfiles` | 1 | 1 |

### `CPedSpeedDataBlock` (1 files, 191 nodes, 132 fields)

| Path | Kind | Value |
| :--- | :--- | :--- |
| `/CPedSpeedDataBlock/Data/Item/Name` | `text` | `default` |
| `/CPedSpeedDataBlock/Data/Item/Name` | `text` | `SLOW` |
| `/CPedSpeedDataBlock/Data/Item/Name` | `text` | `MEDIUM` |
| `/CPedSpeedDataBlock/Data/Item/Name` | `text` | `FAST` |
| `/CPedSpeedDataBlock/Data/Item/Name` | `text` | `Varied` |
| `/CPedSpeedDataBlock/Data/Item/Name` | `text` | `SlowMedium` |
| `/CPedSpeedDataBlock/Data/Item/Name` | `text` | `MediumFast` |
| `/CPedSpeedDataBlock/Data/Item/Name` | `text` | `Jogger` |
| `/CPedSpeedDataBlock/Data/Item/Name` | `text` | `CasualOccasionalJog` |
| `/CPedSpeedDataBlock/Data/Item/Name` | `text` | `San4San_Gang` |
| `/CPedSpeedDataBlock/Data/Item/Name` | `text` | `Drunk` |
| `/CPedSpeedDataBlock/Data/Item/Name` | `text` | `Meander` |

Root children:

| Tag | Min | Max |
| :--- | ---: | ---: |
| `Data` | 1 | 1 |
| `DefaultItemSpeeds` | 1 | 1 |

### `CFleeDecisionMakerData` (1 files, 73 nodes, 35 fields)

| Path | Kind | Value |
| :--- | :--- | :--- |
| `/CFleeDecisionMakerData/Profiles/Item` | `key` | `Bird` |
| `/CFleeDecisionMakerData/Profiles/Item` | `key` | `BirdWithGroundFlee` |
| `/CFleeDecisionMakerData/Profiles/Item` | `key` | `BurstFlyer` |
| `/CFleeDecisionMakerData/Profiles/Item` | `key` | `default` |
| `/CFleeDecisionMakerData/Profiles/Item` | `key` | `HORSE` |
| `/CFleeDecisionMakerData/Profiles/Item` | `key` | `Human` |
| `/CFleeDecisionMakerData/Profiles/Item` | `key` | `SmallWildAnimal` |
| `/CFleeDecisionMakerData/Profiles/Item` | `key` | `WildAnimal` |

Root children:

| Tag | Min | Max |
| :--- | ---: | ---: |
| `Profiles` | 1 | 1 |

### `CContentsOfWeatherXmlFile` (1 files, 139 nodes, 116 fields)

| Path | Kind | Value |
| :--- | :--- | :--- |
| `/CContentsOfWeatherXmlFile/WeatherTypeDatas/Item/Name` | `text` | `HIGHPRESSURE` |
| `/CContentsOfWeatherXmlFile/WeatherTypeDatas/Item/Name` | `text` | `SUNNY` |
| `/CContentsOfWeatherXmlFile/WeatherTypeDatas/Item/Name` | `text` | `misty` |
| `/CContentsOfWeatherXmlFile/WeatherTypeDatas/Item/Name` | `text` | `Fog` |
| `/CContentsOfWeatherXmlFile/WeatherTypeDatas/Item/Name` | `text` | `CLOUDS` |
| `/CContentsOfWeatherXmlFile/WeatherTypeDatas/Item/Name` | `text` | `OVERCAST` |
| `/CContentsOfWeatherXmlFile/WeatherTypeDatas/Item/Name` | `text` | `OVERCASTDARK` |
| `/CContentsOfWeatherXmlFile/WeatherTypeDatas/Item/Name` | `text` | `DRIZZLE` |
| `/CContentsOfWeatherXmlFile/WeatherTypeDatas/Item/Name` | `text` | `Rain` |
| `/CContentsOfWeatherXmlFile/WeatherTypeDatas/Item/Name` | `text` | `THUNDER` |
| `/CContentsOfWeatherXmlFile/WeatherTypeDatas/Item/Name` | `text` | `THUNDERSTORM` |
| `/CContentsOfWeatherXmlFile/WeatherTypeDatas/Item/Name` | `text` | `HURRICANE` |

Root children:

| Tag | Min | Max |
| :--- | ---: | ---: |
| `VersionNumber` | 1 | 1 |
| `WeatherTimeCycleFileNames` | 1 | 1 |
| `WeatherTypeDatas` | 1 | 1 |
| `WeatherAppTypeDatas` | 1 | 1 |
| `WeatherTypes` | 1 | 1 |
| `WeatherCycles` | 1 | 1 |
| `SinglePlayerOnlyWeathers` | 1 | 1 |
| `ModAtmosphereList` | 1 | 1 |
| `ModPrecipitationList` | 1 | 1 |
| `ModTemperatureList` | 1 | 1 |
| `ModHumidityList` | 1 | 1 |
| `ModWindList` | 1 | 1 |
| `ModFetchList` | 1 | 1 |
| `ModMiscList` | 1 | 1 |
| `ModNicenessList` | 1 | 1 |
| `SkipDebugCycling` | 1 | 1 |
| `WeatherTypeIndirectionList` | 1 | 1 |
| `WeatherMiscData` | 1 | 1 |

### `OceanSimPresets` (1 files, 22 nodes, 18 fields)

| Path | Kind | Value |
| :--- | :--- | :--- |
| `/OceanSimPresets/Presets/Item/Name` | `text` | `Gulf` |
| `/OceanSimPresets/Presets/Item/Name` | `text` | `Everglades` |
| `/OceanSimPresets/Presets/Item/Name` | `text` | `swamp` |
| `/OceanSimPresets/Presets/Item/Name` | `text` | `Puddles` |

Root children:

| Tag | Min | Max |
| :--- | ---: | ---: |
| `Presets` | 1 | 1 |
| `WavefrontShapeR` | 1 | 1 |
| `WavefrontShapeG` | 1 | 1 |
| `WavefrontShapeB` | 1 | 1 |
| `WavefrontShapeA` | 1 | 1 |

### `Relationships__GroupsData` (1 files, 6 nodes, 4 fields)

| Path | Kind | Value |
| :--- | :--- | :--- |
| `/Relationships__GroupsData/Groups/Item` | `key` | `REL_NO_RELATIONSHIP` |
| `/Relationships__GroupsData/Groups/Item` | `key` | `PLAYER` |
| `/Relationships__GroupsData/Groups/Item/Relationships/Item` | `key` | `REL_PLAYER_ALLY` |
| `/Relationships__GroupsData/Groups/Item/Relationships/Item` | `key` | `REL_COMPANION_GROUP` |
| `/Relationships__GroupsData/Groups/Item` | `key` | `REL_PLAYER_ALLY` |
| `/Relationships__GroupsData/Groups/Item/Relationships/Item` | `key` | `PLAYER` |
| `/Relationships__GroupsData/Groups/Item/Relationships/Item` | `key` | `REL_PLAYER_LIKE` |
| `/Relationships__GroupsData/Groups/Item/Relationships/Item` | `key` | `REL_PLAYER_ENEMY` |
| `/Relationships__GroupsData/Groups/Item/Relationships/Item` | `key` | `REL_PLAYER_DISLIKE` |
| `/Relationships__GroupsData/Groups/Item` | `key` | `REL_PLAYER_ENEMY` |
| `/Relationships__GroupsData/Groups/Item/Relationships/Item` | `key` | `REL_PLAYER_COP` |
| `/Relationships__GroupsData/Groups/Item` | `key` | `REL_RE_ENEMY` |

Root children:

| Tag | Min | Max |
| :--- | ---: | ---: |
| `Groups` | 1 | 1 |

### `Respawn__MetaData` (1 files, 18 nodes, 16 fields)

| Path | Kind | Value |
| :--- | :--- | :--- |
| `/Respawn__MetaData/AnimSceneCollections/Item` | `key` | `RSP_LEAN_CAR` |
| `/Respawn__MetaData/AnimSceneCollections/Item` | `key` | `RSP_INCAR` |
| `/Respawn__MetaData/AnimSceneCollections/Item/Scenes/Item/Condition` | `type` | `CAIConditionOr` |
| `/Respawn__MetaData/AnimSceneCollections/Item/Scenes/Item/Condition/Conditions/Condition` | `type` | `CAIConditionNot` |
| `/Respawn__MetaData/AnimSceneCollections/Item/Scenes/Item/Condition/Conditions/Condition/Condition` | `type` | `CAIConditionReferenced` |
| `/Respawn__MetaData/AnimSceneCollections/Item/Scenes/Item/Condition/Conditions/Condition/Condition/Name` | `text` | `RAGE_RESPAWN` |
| `/Respawn__MetaData/AnimSceneCollections/Item/Scenes/Item/Condition/Conditions/Condition` | `type` | `CAIConditionReferenced` |
| `/Respawn__MetaData/AnimSceneCollections/Item/Scenes/Item/Condition/Conditions/Condition/Name` | `text` | `BAD_RESPAWN_WEATHER` |
| `/Respawn__MetaData/AnimSceneCollections/Item` | `key` | `RSP_LEAN_WALL_BACK` |
| `/Respawn__MetaData/AnimSceneCollections/Item` | `key` | `RSP_SIT_GROUND` |
| `/Respawn__MetaData/AnimSceneCollections/Item/Scenes/Item/Condition` | `type` | `CAIConditionAnd` |
| `/Respawn__MetaData/AnimSceneCollections/Item/Scenes/Item/Condition/Conditions/Condition/Condition/Name` | `text` | `IS_NIGHT` |

Root children:

| Tag | Min | Max |
| :--- | ---: | ---: |
| `AnimSceneCollections` | 1 | 1 |

### `CTuningFile` (6 files, 226 nodes, 252 fields)

| Path | Kind | Value |
| :--- | :--- | :--- |
| `/CTuningFile/Tunables/Item` | `type` | `CConversationManager__Tunables` |
| `/CTuningFile/Tunables/Item/Name` | `text` | `CConversationManager` |
| `/CTuningFile/Tunables/Item` | `type` | `CLasso__Tunables` |
| `/CTuningFile/Tunables/Item/Name` | `text` | `CLasso` |
| `/CTuningFile/Tunables/Item` | `type` | `CPlayerFocusSpecialAbility__Experimental__Tunables` |
| `/CTuningFile/Tunables/Item/Name` | `text` | `CPlayerFocusSpecialAbility` |
| `/CTuningFile/Tunables/Item/EntityMaskConfig/EntityMaskProfiles/Item` | `key` | `Focus_None` |
| `/CTuningFile/Tunables/Item/EntityMaskConfig/EntityMaskProfiles/Item` | `key` | `Focus_Default` |
| `/CTuningFile/Tunables/Item/EntityMaskConfig/EntityMaskProfiles/Item` | `key` | `Focus_Interactable` |
| `/CTuningFile/Tunables/Item/EntityMaskConfig/EntityMaskProfiles/Item` | `key` | `Focus_Discoverable` |
| `/CTuningFile/Tunables/Item/EntityMaskConfig/EntityMaskProfiles/Item` | `key` | `Focus_Studied` |
| `/CTuningFile/Tunables/Item/EntityMaskConfig/EntityMaskProfiles/Item` | `key` | `Focus_Enemy` |

Root children:

| Tag | Min | Max |
| :--- | ---: | ---: |
| `Tunables` | 1 | 1 |

Node paths, kinds, occurrence counts, attributes, and child ranges for these thirteen roots are in the JSON companion.
