# GTA VI Xbox Series `1.0.2.1` — Wanted / Law System (`LAW::`, `CPedECS_C4A`, `CIncident`), Police Dispatch & Core Sandbox Native ABI Audit

Direct static reverse-engineering reference verified against `game_scarlett_master.exe` (Xbox Series `1.0.2.1`, PE64 `ImageBase=0x140000000`, `SizeOfImage=0x0B06D000`, `TimeDateStamp=0x6AF783D4`) and [`profiles/natives.1.0.2.1.json`](../../profiles/natives.1.0.2.1.json).

Machine-readable companion catalog: [law-peds-world-1.0.2.1.json](law-peds-world-1.0.2.1.json).

---

## Executive Summary

1. **6-Star Wanted Cap Permanently Proven (`0..6` Stars):**
   - `PLAYER::SET_MAX_WANTED_LEVEL` (`0x11DC91E6D75B42D3` -> `0x03E960C0`) hard-clamps its input to **`6`** (`cmp ecx, 6; mov eax, 6; cmovge ecx, eax; jmp 0x0582F070`).
   - `WantedScoreToLevel` (`0x009B1490`) explicitly checks star thresholds **`6 -> 5 -> 4 -> 3 -> 2 -> 1`** against the Swiss-table `0x0A020540`/`0x0A020548` (`0x00F4BCE0`, entry stride `0x2D8`, threshold at `+0x2B0`).
   - The embedded `parEnumData` descriptor for **`eWantedLevel`** (`0xA39BE1FE` @ `.data:0x06D30FA8`, values @ `.rdata:0x061BFFB0`) contains **7 enumerators**: `WANTED_CLEAN (0)` through **`WANTED_LEVEL6 (6)`**.
2. **Breaking `PLAYER::` Wanted ABI Changes from GTA V:**
   - Almost all `PLAYER::` wanted natives (`SET_PLAYER_WANTED_LEVEL`, `GET_PLAYER_WANTED_LEVEL`, `CLEAR_PLAYER_WANTED_LEVEL`, `IS_PLAYER_WANTED_LEVEL_GREATER`, `SET_POLICE_IGNORE_PLAYER`, `SET_EVERYONE_IGNORE_PLAYER`, `REPORT_POLICE_SPOTTED_PLAYER`, `RESET_WANTED_LEVEL_DIFFICULTY`, `IS_PLAYER_BEING_ARRESTED`, `RESET_PLAYER_ARREST_STATE`) now take a **16-byte `Ped` `scrGuid`** (`ResolvePed` @ `0x0526E340`), **NOT** a 32-bit `Player` index!
   - `PLAYER::SET_PLAYER_WANTED_LEVEL_NOW` is **removed**: `PLAYER::SET_PLAYER_WANTED_LEVEL` (`0x88C97E5E37D82C5F`) applies immediately (`0x03E952C0` passes `(1, 1, 1)` to `0x02367480`) and automatically raises `g_MaxWantedLevel` if the target star level exceeds the current cap.
   - `PLAYER::SET_DISPATCH_COPS_FOR_PLAYER` (`0x7042B9CCAD69C9EC`) takes an **`int32_t incidentId`** (looked up in `g_IncidentPool` `0x0A02CEB8` via `FindIncidentById` `0x01397390` against `CIncident + 0x2C2C`), **NOT** a `Player` index!
3. **`DispatchType` (`0xC1FB74DB`) Compacted to 14 Entries & Adds K9 / On-Foot / Plane Dispatch:**
   - Extracted from `.data:0x06BA7710` -> `.rdata:0x06397D10`: `DT_Invalid (0)` .. `DT_PoliceBoat (9)`, **`DT_OnFoot (10)`**, **`DT_PoliceDogs (11)`**, `0x9B56F32E (12)`, and **`DT_PolicePlane (13)`**.
4. **Critical Sandbox Native Traps & Removals (`MISC::`, `PED::`, `TASK::`, `ENTITY::`):**
   - **Absent from `1.0.2.1`:** `MISC::SET_GRAVITY_LEVEL`, `MISC::GET_GROUND_Z_FOR_3D_COORD`, `PED::SET_PED_TO_RAGDOLL`, `PED::ADD_ARMOUR_TO_PED`.
   - **`PED::SET_PED_ARMOUR` (`0x344739AAF8F29535`) DOES NOT SET BODY ARMOUR:** It writes a millisecond expiry timestamp (`g_GameTimeMs + arg1 * 1000`) to `CPedECS_C3E + 0x10` (or expiry flag `+0x14 = 1` if `<= 0`). Actual ped armour uses the 6-zone body-part system (`PED::_FORCE_SET_PED_ARMOUR_ON_BODY_PART`, `PED::_SET_PED_ARMOUR_ZONE_HEALTH`, `PED::_GET_PED_TOTAL_ARMOUR`).
   - **`ENTITY::SET_ENTITY_HEALTH` & `ENTITY::SET_ENTITY_MAX_HEALTH` are explicit NO-OPs on Vehicles** (`cmp eax, 2; je ret`).
   - **`ENTITY::GET_ENTITY_VELOCITY` requires a 3rd cell (`+0x10 int32_t boneIdx = -1`)** for root entity velocity; passing `0` queries bone 0 instead.
   - **`MISC::GET_GROUND_Z_AND_NORMAL_FOR_3D_COORD` is lock-free and requires `alignas(16)` (or `nullptr`) for `outNormal`** because `0x00039B18` / `0x00039B38` execute aligned `vmovaps`.
   - **`LAW::_BLOCK_LAW_RESPONSE_FOR_ENTITY` (`0x21066F23131802B8` @ `0x03E82CB0`)** is the only stubbed/no-op native out of all `158` `LAW::` natives (writes `0` to `ctx->result` and returns).

---

## 1. Wanted & Law System Architecture (`1.0.2.1`)

```mermaid
flowchart TD
    P["Ped (16B scrGuid)<br/>ResolvePed 0x0526E340"] --> H["ecs_handle = *(u32*)(ped + 0x9C)"]
    H --> C4A["CPedECS_C4A (0x00D01E10 / 0x04F68B80)<br/>+0x10 m_lawFlags (12 bits)<br/>+0x5F28 m_wantedScore | +0x5F2C m_wantedLevel (0..6)<br/>+0x56F0/+0x58D0/+0x5AB0 3 Incident Handles"]
    C4A -->|"ResolveIncidentHandle 0x052FB8A0<br/>or FindIncidentById 0x01397390"| INC["CIncident (g_IncidentPool 0x0A02CEB8)<br/>+0x2B58 type==1 | +0x2C2C m_incidentId<br/>+0xACC0 timeSinceLastSeen | +0xB1F0 score<br/>+0xB224 level | +0xB22C evasionState | +0xB271 dispatch"]
    C4A -->|"SetWantedLevel_Core 0x02367480"| THR["Wanted Tuning Swiss-Table (0x0A020540/0x0A020548)<br/>0x00F4BCE0 -> +0x2B0 threshold (levels 1..6)"]
    THR --> MAX["g_MaxWantedLevel (0x0A0206CC, clamped <= 6)<br/>g_MaxWantedScore (0x0A0206C8)"]
    INC --> DISP["g_LawDispatchMgr (0x0A9515F0)<br/>DispatchType enum 0..13 (OnFoot, PoliceDogs, PolicePlane)"]
```

### 1.1 Direct Binary Proof of 6-Star Cap (`0..6`)

1. **`PLAYER::SET_MAX_WANTED_LEVEL` (`0x11DC91E6D75B42D3` @ `0x03E90B70` -> `0x03E960C0` -> `0x0582F080`):**
   ```asm
   0x03E960C0: cmp        ecx, 6                 ; hard upper cap = 6 stars
   0x03E960C3: mov        eax, 6
   0x03E960C8: cmovge     ecx, eax
   0x03E960CB: jmp        0x14582f070            ; -> 0x0582F080
   ; 0x0582F080:
   0x0582F086: mov        dword ptr [0x0A0206CC], ecx ; g_MaxWantedLevel = level
   0x0582F08C: cmp        ecx, 6
   0x0582F08F: jl         0x14582f0a4            ; if 1..5: avg(threshold(L), threshold(L+1)); if 0: 0
   0x0582F091: mov        ecx, dword ptr [0x09E44CBC] ; g_DefaultMaxWantedScore
   0x0582F097: mov        dword ptr [0x0A0206C8], ecx ; g_MaxWantedScore
   ```
2. **`WantedScoreToLevel` (`0x009B1490`, called by `PLAYER::_SET_MAX_WANTED_SCORE` `0x0599C20E`):**
   ```asm
   0x009B1498: mov ecx, 6; mov edi, 6; call 0x009B1520 ; GetWantedLevelThreshold(6)
   0x009B14A7: cmp eax, esi; jle return_edi            ; score >= thr[6] -> 6
   0x009B14AB: mov ecx, 5; mov edi, 5; call 0x009B1520 ; score >= thr[5] -> 5
   ...
   0x009B14F7: mov ecx, 1;             call 0x009B1520 ; score >= thr[1] -> 1 else 0
   ```
3. **`SetWantedLevel_Core` (`0x02367480`, called by `PLAYER::SET_PLAYER_WANTED_LEVEL`):**
   - `wantedLevel == 0` (`0x02367496`) tail-jumps to `0x02367780` (clears police vehicle flags, clears `CPedECS_C4A` via `0x023679F0(c4a, 1)`).
   - If `targetLevel > g_MaxWantedLevel` (`0x023674FC`), **automatically calls `0x0582F070(targetLevel)`** to raise the global cap!
   - When raising stars (`0x02367673: cmp r12d, 5; jg 0x023676B5`), skips adding synthetic crime score (`max(100, threshold(target)) - currentScore`) if the ped is already at 6 stars.
   - When lowering stars (`current > target > 0`), writes `threshold(target)` directly to `CPedECS_C4A` (`0x05828EB0`) and active `CIncident` (`0x0595D3A0`).

### 1.2 `CPedECS_C4A` (`CPedLawComponent`) Memory Layout

Resolved from `uint32_t ecs_handle = *(uint32_t*)(ped + 0x9C)` via **`0x00D01E10`** or **`0x04F68B80`** (domain `0x60000`, local component `0x4A`; presence check `0x04FD55E0`; pool index getter `0x007E0720`).

| Offset | Type | Field | Direct Binary Proof (`game_scarlett_master.exe`) |
| :--- | :--- | :--- | :--- |
| `+0x0008` | `uint64_t` | `taggedOwnerPedPtr` | `0x05828C9E` (`and rcx, 0xFFFFFFFFFFFFFFF0`) |
| `+0x0010` | `uint32_t` | `m_lawFlags` | 12 verified bitflags (table below) |
| `+0x0014` | `uint32_t` | `m_lawStateFlags` | `0x000EA544` (bit 5 / `0x20` disables wanted level) |
| `+0x0F70` | `struct` | `m_crimeSuppressionTracker` | `0x03E94F6A` (`SUPPRESS_CRIME_THIS_FRAME`), `0x03E9A4F1` (`NUM_CRIMES_SUPPRESSED`) |
| `+0x1760` | `struct` | `m_lawResponseController` | `0x03EB9731` (`LAW::_END_LAW_RESPONSE_FOR_PED` calls `vtable + 0x08`) |
| `+0x56E0` | `uint32_t` | `m_wantedDifficultyResetTime` | `0x03E9720C` (populated from `g_GameTimeMs` `0x0ABBEF40`) |
| `+0x56E4` | `float` | `m_wantedDifficulty` | `0x03E95310` (`[0.0f, 1.0f]` from `_SET_WANTED_LEVEL_DIFFICULTY_FOR_PED`; reset to `-1.0f` at `0x03E97212`) |
| `+0x56F0` | `uint32_t[3]` (stride `0x1E0`) | `m_activeIncidentHandles` | `0x00E4F349` (`+0x56F0`, `+0x58D0`, `+0x5AB0` -> `g_IncidentPool` `0x0A02CEB8` via `0x052FB8A0`) |
| `+0x5DD9` | `uint8_t` | `m_numLawPursuers` | `0x03EB0CBE` (`LAW::_GET_NUM_LAW_PURSUERS`) |
| `+0x5DE0` | `uint8_t` | `m_bForceLawIgnorePed` | `0x03E96521` (`LAW::_SET_FORCE_LAW_IGNORE_PED`) |
| `+0x5F28` | `int32_t` | `m_wantedScore` | `0x03EAF35E` (`LAW::GET_WANTED_SCORE`), `0x02367566` (`SetWantedLevel_Core`) |
| `+0x5F2C` | `int32_t` | `m_wantedLevel` (`0..6`) | `0x0053C127` (`PLAYER::GET_PLAYER_WANTED_LEVEL`), `0x020A09F7` (`IS_PLAYER_WANTED_LEVEL_GREATER`) |
| `+0x5F38` / `+0x5F40` | `uint32_t` | `m_wantedSuppressCountA/B` | `0x000EA54A` / `0x000EA552` (`WantedDisabledCheck`) |
| `+0xCC00` | `uint32_t` | `m_currentJurisdictionOrFaction` | `0x05828B6E`, `0x03EB6735`, `0x00081A58` |
| `+0xCC64` | `uint8_t` | `m_wantedMiscFlags` | bit 1 (`0x02`) set by `LAW::REPORT_CRIME` (`0x03E99CA2`); bit 2 (`0x04`) checked by `_IS_WANTED_LEVEL_DISABLED` (`0x020A0A40`) |
| `+0xCC80` | `int32_t` | `m_threatState` | `0x00BAA07B` (`LAW::_GET_THREAT_STATE_OF_PED`) |

#### Verified `CPedECS_C4A + 0x10` (`m_lawFlags`) Bitfield

| Bit | Mask | Semantics | Verified Setter Native | Proof RVA |
| :---: | :---: | :--- | :--- | :---: |
| `4` | `0x00000010` | `AmbientLawIgnorePed` | `LAW::_SET_AMBIENT_LAW_IGNORE_PED` | `0x03E96E15` |
| `5` | `0x00000020` | `CannotBeArrestedByLaw` (**inverted**: `false` sets bit) | `LAW::_SET_CAN_LAW_ARREST_PED` | `0x03E968F4` |
| `6` | `0x00000040` | `EveryoneIgnorePed` (non-player ped fallback) | `PLAYER::SET_EVERYONE_IGNORE_PLAYER` | `0x03E9669A` |
| `11` | `0x00000800` | `PoliceIgnorePed` (non-player ped fallback) | `PLAYER::SET_POLICE_IGNORE_PLAYER` | `0x03E95CFF` |
| `18` | `0x00040000` | `AllLawIgnorePed` | `LAW::_SET_ALL_LAW_IGNORE_PED` | `0x03E96F4C` |
| `20` | `0x00100000` | `AllPoliceIgnorePed` | `LAW::_SET_ALL_POLICE_IGNORE_PED` | `0x03E96EBC` |
| `22` | `0x00400000` | `SuppressLawReactions` | `LAW::_SUPPRESS_LAW_REACTIONS_TO_PED` | `0x03E94EC3` |
| `23` | `0x00800000` | `SuppressLawDetection` | `LAW::_SUPPRESS_LAW_DETECTION_FOR_PED` | `0x03E94F23` |
| `24` | `0x01000000` | `SuppressWitnessReports` | `LAW::_SUPPRESS_WITNESS_REPORTS_FOR_PED` | `0x03E94E63` |
| `25` | `0x02000000` | `SuppressWitnesses` | `LAW::_SUPPRESS_WITNESSES_FOR_PED` | `0x03E94E03` |
| `26` | `0x04000000` | `LawIgnorePed` | `LAW::_SET_LAW_IGNORE_PED` | `0x03E960FC` |
| `27` | `0x08000000` | `AllPedsIgnorePedCrimes` | `LAW::_SET_ALL_PEDS_IGNORE_PED_CRIMES` | `0x03E96EFC` |

> **Player Record vs. NPC Ped Ignore Flags:** `PLAYER::SET_POLICE_IGNORE_PLAYER` (`0x03E95C70`) and `PLAYER::SET_EVERYONE_IGNORE_PLAYER` (`0x03E96610`) first search `g_PlayerStoryMgr` (`0x0A94B7A8`) via `0x051CCAF0(ped)`. For active player records, they toggle flag index **`6`** (police ignore) or **`7`** (everyone ignore) tagged with source hash `0x48391B87` via `0x01A33B30`/`0x01171240`. For non-player peds, they fall back to `CPedECS_C4A + 0x10` bit 11 / bit 6.

### 1.3 `CIncident` (`g_IncidentPool` @ `0x0A02CEB8`) Layout

| Offset | Type | Field | Binary Proof |
| :--- | :--- | :--- | :--- |
| `+0x2A78` | `uint32_t` | `m_suspectPedHandle` | `0x02367518`, `0x05828CFA` |
| `+0x2AA0` | `void*` | `m_dispatchSubObject` (`+0x4017` = `bDispatchCops`) | `0x02F52345` |
| `+0x2B58` | `int32_t` | `m_incidentType` (`1` = law/wanted incident) | `0x03E966E1`, `0x03E953D1`, `0x03E96001` |
| `+0x2C20` | `uint8_t` | `m_dispatchFlags` (bit 1 `0x02` = inverted `bDispatchDisabled`) | `0x03E962D1` (`_SET_INCIDENT_DISPATCH_ENABLED`) |
| `+0x2C24` | `uint8_t` | `m_bChaseEnabled` | `0x03E954F1` (`_SET_WANTED_CHASE_ENABLED`) |
| `+0x2C2C` | `int32_t` | `m_incidentId` | `0x013973CB` (`FindIncidentById`), `0x020A172D` (`_GET_WANTED_INCIDENT_FOR_PED`) |
| `+0xAC24` | `uint32_t` | `m_lastSawLawPedHandle` | `0x03EB0D73` (`_GET_LAW_PED_THAT_LAST_SAW_PED`) |
| `+0xACA0` | `uint32_t` | `m_dispatchSearchHandle` | `0x02F52357` -> `0x02F51AC0` (`+0x1AC4` written by `SET_DISPATCH_COPS_FOR_PLAYER`) |
| `+0xACC0` | `float` | `m_timeSinceLastSeenByLaw` | `0x05DC394E` (`_GET_TIME_SINCE_LAST_SEEN_BY_LAW`) |
| `+0xB1F0` | `int32_t` | `m_incidentWantedScore` | `0x0236757C`, `0x02367688` |
| `+0xB224` | `int32_t` | `m_incidentWantedLevel` | `0x023674EB` |
| `+0xB22C` | `int32_t` | `m_evasionState` (`eEvasionState`) | `0x0135A82E` (`_GET_EVASION_STATE_FOR_PED`) |
| `+0xB240` | `uint64_t` | `m_wantedIncidentFlags` (bit 43 = `bMissionDispatchEnabled`; `+0xB244` bit 1 = inactive; `+0xB245` bit 5 = `bForceMaxResponse`) | `0x03E9601E`, `0x052FB904`, `0x03E95358` |
| `+0xB271` | `uint8_t` | `m_dispatchCopFlags` (bit 7 `0x80` = `bDispatchCops`) | `0x02F52325` (`SET_DISPATCH_COPS_FOR_PLAYER`) |

### 1.4 `parEnumData` Law, Wanted & Dispatch Enums (`.data` / `.rdata`)

RAGE 9 master builds strip plaintext enum string arrays (`names == NULL`), retaining all `3,669` `0x20`-byte `parEnumData` descriptors in `.data` (`+0x00 values*`, `+0x08 names=NULL`, `+0x10 0`, `+0x18 u32 litNameHash`, `+0x1C u16 numEnums`, `+0x1E u16 flags`) pointing to 12-byte `{ uint32_t atLiteralHashValue; int32_t value; uint32_t pad; }` entries in `.rdata`.

#### `eWantedLevel` (`0xA39BE1FE` @ `.data:0x06D30FA8`, values @ `.rdata:0x061BFFB0`)

| Value | `atLiteralHashValue` | Name |
| :---: | :---: | :--- |
| `0` | `0xF9A85C87` | `WANTED_CLEAN` |
| `1` | `0xFDD3F37C` | `WANTED_LEVEL1` |
| `2` | `0x8E8194D9` | `WANTED_LEVEL2` |
| `3` | `0xA0CAB96B` | `WANTED_LEVEL3` |
| `4` | `0xB30C5DEE` | `WANTED_LEVEL4` |
| `5` | `0x9CCF3178` | `WANTED_LEVEL5` |
| `6` | `0xAE91D4FD` | `WANTED_LEVEL6` |

#### `DispatchType` (`0xC1FB74DB` @ `.data:0x06BA7710`, values @ `.rdata:0x06397D10`)

| Value | `atLiteralHashValue` | Name | Delta vs. GTA V |
| :---: | :---: | :--- | :--- |
| `0` | `0x01FB4DED` | `DT_Invalid` | Same |
| `1` | `0x93DB01C6` | `DT_PoliceAutomobile` | Same |
| `2` | `0x65501A0A` | `DT_PoliceHelicopter` | Same |
| `3` | `0x62E5CC7D` | `DT_FireDepartment` | Same |
| `4` | `0x69356A01` | `DT_SwatAutomobile` | Same |
| `5` | `0x5A4E7016` | `DT_AmbulanceDepartment` | Same |
| `6` | `0xDCE96974` | `DT_PoliceRiders` | Same |
| `7` | `0x2A767B8B` | `DT_PoliceRoadBlock` | Re-indexed (was 8) |
| `8` | `0x95F3252A` | `DT_SwatHelicopter` | Re-indexed (was 12) |
| `9` | `0x3A1591F6` | `DT_PoliceBoat` | Re-indexed (was 13) |
| `10` | `0x2D5733F9` | `DT_OnFoot` | **NEW in GTA VI** |
| `11` | `0x771B7149` | `DT_PoliceDogs` | **NEW in GTA VI (K9)** |
| `12` | `0x9B56F32E` | *(uncracked)* | **NEW in GTA VI** |
| `13` | `0xB479043D` | `DT_PolicePlane` | **NEW in GTA VI** |

#### Wanted / Incident Lifecycle State (`0x6C452BD1` @ `.data:0x06849D48`, values @ `.rdata:0x06195C70`)

`0 = INACTIVE` (`0x181AE0C8`), `1 = ACTIVE` (`0xA7336F9A`), `2 = REPORTED` (`0x04F06EB3`), `3 = WANTED` (`0x67FE2B02`), `4 = ESCAPING` (`0xA65DE537`), `5 = ESCAPED` (`0x8C10F99F`), `6 = 0xB61A9737` *(uncracked)*.

#### `eEvasionState` (`0x0B54BFFD` @ `.data:0x0686E138`, values @ `.rdata:0x061C0010`)

7 states (`0..6`, returned by `LAW::_GET_EVASION_STATE_FOR_PED` from `CIncident + 0xB22C`): `0xAB5F8D86`, `0xA83EB6CE`, `0x04A1BA29`, `0x4536CAD1`, `0x3395FF15`, `0x93A91410`, `0xBF1C2BE4`.

### 1.5 Verified `PLAYER::` Wanted & Key `LAW::` Native ABI Table

| Native | Hash | Stub RVA | Impl RVA | Exact Arg Cells (`scrValue* args`) | Return | Notes / Breaking Delta |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `PLAYER::SET_PLAYER_WANTED_LEVEL` | `0x88C97E5E37D82C5F` | `0x03E91DB0` | `0x03E952C0` -> `0x02367480` | `+0x00 Ped(16B)`, `+0x10 i32 level` | `void` | **Takes `Ped`**, immediate (replaces `SET_PLAYER_WANTED_LEVEL_NOW`), auto-raises cap |
| `PLAYER::GET_PLAYER_WANTED_LEVEL` | `0xF6740262543ACD06` | `0x03E885A0` | `0x0053C100` | `+0x00 Ped(16B)` | `i32 (0..6)` | **Takes `Ped`**, reads `C4A+0x5F2C` |
| `PLAYER::CLEAR_PLAYER_WANTED_LEVEL` | `0x6D738559B1B46693` | `0x03E83400` | `0x03EB8530` -> `0x05828B60` | `+0x00 Ped(16B)` | `void` | **Takes `Ped`**, clears all 3 incident slots |
| `PLAYER::SET_MAX_WANTED_LEVEL` | `0x11DC91E6D75B42D3` | `0x03E90B70` | `0x03E960C0` -> `0x0582F080` | `+0x00 i32 maxLevel` | `void` | Clamped `<= 6` at `0x03E960C0` |
| `PLAYER::GET_MAX_WANTED_LEVEL` | `0x1D4867B52FB3052E` | `0x03E86760` | `0x03EB0D10` -> `0x00E6B1B0` | *(none)* | `i32 (0..6)` | Reads `*(i32*)(0x0A0206CC)` |
| `PLAYER::_SET_MAX_WANTED_SCORE` | `0xEA51341D15921F32` | `0x03E90BC0` | `0x03E960B0` -> `0x0599C200` | `+0x00 i32 maxScore` | `void` | `< 0` resets to `0x09E44CBC`; recomputes max stars |
| `PLAYER::GET_WANTED_LEVEL_THRESHOLD` | `0x708270F8E4E5C4CA` | `0x03E88540` | `0x05DC3920` -> `0x009B1520` | `+0x00 i32 level (1..6)` | `i32` | Queries `0x0A020540` Swiss-table -> `+0x2B0` |
| `PLAYER::IS_PLAYER_WANTED_LEVEL_GREATER` | `0xDBCDB3C91E3F52B3` | `0x03E8C860` | `0x020A09D0` | `+0x00 Ped(16B)`, `+0x10 i32 level` | `BOOL` | **Takes `Ped`**, `C4A+0x5F2C > level` |
| `PLAYER::_IS_WANTED_LEVEL_DISABLED` | `0x607BEC74A4846816` | `0x03E8C7E0` | `0x020A0A20` | `+0x00 Ped(16B)` | `BOOL` | Checks `C4A+0x14` bit 5, `+0x5F38/+0x5F40`, `+0xCC64` bit 2 |
| `PLAYER::SET_POLICE_IGNORE_PLAYER` | `0x3CDC5451252F7504` | `0x03E90FF0` | `0x03E95C70` | `+0x00 Ped(16B)`, `+0x10 BOOL` | `void` | **Takes `Ped`** (`0x0A94B7A8` flag 6 or `C4A+0x10` bit 11) |
| `PLAYER::SET_EVERYONE_IGNORE_PLAYER` | `0x76DA47ADCB9CF589` | `0x03E90490` | `0x03E96610` | `+0x00 Ped(16B)`, `+0x10 BOOL` | `void` | **Takes `Ped`** (`0x0A94B7A8` flag 7 or `C4A+0x10` bit 6) |
| `PLAYER::SET_DISPATCH_COPS_FOR_PLAYER` | `0x7042B9CCAD69C9EC` | `0x03E90440` | `0x03E966D0` -> `0x02F52320` | `+0x00 i32 incidentId`, `+0x08 BOOL` | `void` | **Takes `incidentId`**, NOT `playerIndex`! |
| `PLAYER::GET_WANTED_LEVEL_RADIUS` | `0x3D2CC1941DB023F0` | `0x04502430` | `0x04515F80` | `+0x00 u8 playerIdx` | `f32` | Reads `[C33+0x10A8]+0xCA4` (`-1.0f` if invalid) |
| `PLAYER::SET_WANTED_LEVEL_DIFFICULTY` | `0xB916583434FD0762` | `0x04509060` | `0x0450F890` | `+0x00 u8 playerIdx`, `+0x08 f32` | `void` | Writes `[C33+0x10A8]+0xCA4` (unclamped) |
| `PLAYER::RESET_WANTED_LEVEL_DIFFICULTY` | `0x7174F351F9D2EB0E` | `0x03E8FBD0` | `0x03E971F0` | `+0x00 Ped(16B)` | `void` | **Takes `Ped`**, resets `C4A+0x56E4 = -1.0f` |
| `LAW::GET_WANTED_SCORE` | `0xB7E09B7422A029FE` | `0x03E88620` | `0x03EAF350` | `+0x00 Ped(16B)` | `i32` | Reads `C4A+0x5F28` (`-1` if invalid) |
| `LAW::REPORT_CRIME` | `0xF787567009FC7988` | `0x03E8F370` | `0x03E99BC0` | `+0x00 const void* crimeStruct` | `void` | Struct pointer ABI (deserialized at `ptr+0x08`) |
| `LAW::SUPPRESS_CRIME_THIS_FRAME` | `0x2A828C7687AE881B` | `0x03E926E0` | `0x03E94F40` | `+0x00 Ped(16B)`, `+0x10 u32 hash`, `+0x18 i32 maxSev(<9)`, `+0x20 i32 minSev`, `+0x28 i32 flags` | `void` | Writes to `C4A+0xF70` |
| `LAW::_GET_WANTED_INCIDENT_FOR_PED` | `0xC6083B9EAAA46238` | `0x03E88160` | `0x020A16F0` | `+0x00 Ped(16B)`, `+0x10 i32 slot`, `+0x18 BOOL incInactive` | `i32` | Returns `CIncident::m_incidentId` (`-1` none) |
| `LAW::_GET_EVASION_STATE_FOR_PED` | `0x336FF3B161B9577A` | `0x03E85610` | `0x0135A820` | `+0x00 Ped(16B)`, `+0x10 i32 slot`, `+0x18 BOOL incInactive` | `i32` | Reads `CIncident+0xB22C` (`eEvasionState`) |
| `LAW::_GET_RECOGNITION_STATE_FOR_PED_*` | `0x13862361F7FDA81F` (`APPEARANCE`), `0xB436A07F7A99227E` (`IDENTITY`), `0x030E16E5AB6D70F9` (`VEHICLE`) | `0x03E871C0` / `0x03E87270` / `0x03E87320` | `0x00081A30` / `0x00086500` / `0x0199E040` | `+0x00 Ped(16B)`, `+0x10 u32 juris`, `+0x18 BOOL`, **`+0x20 UNUSED`**, `+0x28 BOOL`, `+0x30 BOOL` | `u32` | Returns `3` if score `>= 0.5f`, else `1`; **`+0x20` cell is skipped!** |
| `LAW::_SET_WANTED_SUPPRESSED` | `0xBD98CF676638B3A1` | `0x03E91E30` | `0x03E952A0` | `+0x00 BOOL` | `void` | Toggles bit 7 (`0x80`) of `g_LawGlobalFlags` `0x0A1E8940` |
| `LAW::_SET_WANTED_LEVEL_DIFFICULTY_FOR_PED` | `0x6A7ECA88BD1256CE` | `0x03E91D20` | `0x03E952E0` | `+0x00 Ped(16B)`, `+0x10 f32 [0.0..1.0]` | `void` | Strict `[0.0f, 1.0f]` check; writes `C4A+0x56E4` |
| `LAW::_BLOCK_LAW_RESPONSE_FOR_ENTITY` | `0x21066F23131802B8` | `0x03E82CB0` | *(inline stub)* | *(none read)* | `0` | **STUBBED NO-OP** (only stubbed native in `LAW::`) |

---

## 2. Core Sandbox Native ABI Audit (`MISC::`, `PED::`, `TASK::`, `ENTITY::`)

### 2.1 Classic GTA V Natives Removed / Replaced in `1.0.2.1`

| Removed GTA V Native | Verified `1.0.2.1` Replacement(s) |
| :--- | :--- |
| `PLAYER::SET_PLAYER_WANTED_LEVEL_NOW` | `PLAYER::SET_PLAYER_WANTED_LEVEL` (`0x88C97E5E37D82C5F`) applies immediately. |
| `MISC::SET_GRAVITY_LEVEL` | Per-entity gravity toggles: `ENTITY::SET_ENTITY_HAS_GRAVITY` (`0x5EF7C058F31248D7`), `PED::SET_PED_GRAVITY` (`0x495269F5600BB849`), `VEHICLE::SET_VEHICLE_GRAVITY` (`0x588ADBCC60B33179`, sets `9.8f`/`0.0f`), and `PED::CREATE_GRAVITY_WELL` (`0xCF8DF71A16CBEA4C`). |
| `MISC::GET_GROUND_Z_FOR_3D_COORD` | `MISC::GET_GROUND_Z_AND_NORMAL_FOR_3D_COORD` (`0x9CE61954D5D63565`, pass `nullptr` or `alignas(16)` `Vector3*` for `outNormal`) and `MISC::_GET_GROUND_Z_AND_MATERIAL_FOR_3D_COORD` (`0x004F7197441A49C1`). |
| `PED::SET_PED_TO_RAGDOLL` | `PED::_REQUEST_RAGDOLL_FOR_PED` (`0x54B629567F80CD9A`) taking `(Ped(16B), const RagdollParams*)` with JOAAT32 type hash at `+0x00`: `0xE7A8CDF1` (`"script"`), `0x4349E22B` (`"relax"`), `0xDD91088F` (`"explosion"`), `0x1D381118`, `0xDE96CE13`. |
| `PED::ADD_ARMOUR_TO_PED` | 6-zone body-part armour API: `PED::_FORCE_SET_PED_ARMOUR_ON_BODY_PART` (`0xD4074D363491668F`), `PED::_SET_PED_ARMOUR_ZONE_HEALTH` (`0xC3357AF4A6E5DEC9`), `PED::_GET_PED_TOTAL_ARMOUR` (`0x6FC6758E4241EB7C`, returns `float`), `PED::_GET_PED_ARMOUR_ON_BODY_PART` (`0x8A0D044446E8FB87`). |

### 2.2 Complete Verified Sandbox Native ABI Table

All 16-byte `Entity`/`Ped`/`Vehicle` `scrGuid` handles and 16-byte packed `Vector3` values occupy **2 script cells (`16` bytes)**. All angles in `1.0.2.1` are in **radians**; velocities are in **m/s**.

| Native | Hash | Stub RVA | Impl RVA | Exact Arg Cells (`scrValue* args`) | Return | Verified Clamp / Traps / Notes |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `MISC::SET_TIME_SCALE` | `0xAF7AB7A9697D509F` | `0x03E91720` | `0x03E957B0` | `+0x00 f32 scale` | `void` | Writes `g_ScriptTimeScale` (`0x06DD88F4`); aggregates 7 channels (`0x06DD88F0..0x06DD8908`, defaults `1.0f`) via `vminss` into `g_EffectiveTimeScale` (`0x06DF5B80`) when `[0x0AB778B0]==0` (**effective upper cap `1.0f`**; `vmaxss` when `!=0`). Blocked when `g_TimeScaleLocked` (`0x098F8278`) `!= 0` (triggered if `0.0f` hits `0x028BB490`). Clamp input to `(0.0f, 1.0f]`! |
| `MISC::_GET_SCRIPT_TIME_SCALE` | `0xAC6FA54338A21472` | `0x03E87A10` | `0x03EAF9A0` | *(none)* | `f32` | Reads `*(float*)(0x06DD88F4)`. |
| `MISC::GET_GROUND_Z_AND_NORMAL_FOR_3D_COORD` | `0x9CE61954D5D63565` | `0x03E85910` | `0x019AFE80` -> `0x00039840` | `+0x00 Vec3(16B)`, `+0x10 f32* outZ`, `+0x18 Vec3* outNormal` | `BOOL` | **Lock-free!** Rejects NaN/Inf coords (`0x019AFEA5`). **`outNormal` MUST be `alignas(16)` or `nullptr`** (`vmovaps [rsi], xmm0` at `0x00039B18` & `0x00039B38`). |
| `MISC::_GET_GROUND_Z_AND_MATERIAL_FOR_3D_COORD` | `0x004F7197441A49C1` | `0x03E858B0` | `0x03EB1B70` | `+0x00 Vec3(16B)`, `+0x10 u32 incFlags`, `+0x18 u32 excFlags`, `+0x20 f32* outZ`, `+0x28 u32* outMatHash`, `+0x30 u32* outFlags` | `BOOL` | **Lock-free!** `incFlags` bit 7 (`0x80`) enables water height fallback (`0x03EB1C5B`). |
| `ENTITY::SET_ENTITY_HAS_GRAVITY` | `0x5EF7C058F31248D7` | `0x03C13B20` | `0x03C277B0` | `+0x00 Entity(16B)`, `+0x10 BOOL toggle` | `void` | Writes inverted bit 6 (`0x40`) of `*(u8*)(*(void**)(entity+0x38)+0x18)`. |
| `PED::SET_PED_GRAVITY` | `0x495269F5600BB849` | `0x04BD8F40` | `0x04BE1190` | `+0x00 Ped(16B)`, `+0x10 BOOL toggle` | `void` | Toggles bit 28 (`0x10000000`) of `CPedECS_C32+0x234` (`0x04E63D10`). |
| `VEHICLE::SET_VEHICLE_GRAVITY` | `0x588ADBCC60B33179` | `0x04A934E0` | `0x04A9D5B0` -> `0x011D9480` | `+0x00 Vehicle(16B)`, `+0x10 BOOL toggle` | `void` | Passes `9.8f` (`0x0615D670`) or `0.0f` to `0x011D9480`. |
| `PED::SET_PED_CAN_RAGDOLL` | `0xA95AB1D54ED7C88F` | `0x04BD83B0` | `0x04BE1B40` | `+0x00 Ped(16B)`, `+0x10 BOOL toggle` | `void` | Transitions `[0x050F21C0(h)+0x4AC] & 0xF` (`0`=off, `2`=on, `6`=active in `IS_PED_RAGDOLL` `0x02144AD2`). |
| `PED::_REQUEST_RAGDOLL_FOR_PED` | `0x54B629567F80CD9A` | `0x04BD49E0` | `0x04BE4600` | `+0x00 Ped(16B)`, `+0x10 const RagdollParams*` | `BOOL` | Struct-pointer ABI (`+0x00 u32 typeHash`, `+0x04 i32 minTime`, `+0x08 i32 maxTime`, `+0x0C i32 scriptMode`). |
| `PED::SET_PED_ARMOUR` | `0x344739AAF8F29535` | `0x04BD7A70` | `0x04BE2430` | `+0x00 Ped(16B)`, `+0x10 i32 seconds` | `void` | **TRAP — NOT BODY ARMOUR!** Sets `CPedECS_C3E+0x10 = max(cur, g_GameTimeMs + arg1*1000)` when `>0`, else sets `C3E+0x14 = 1`. |
| `PED::_GET_PED_TOTAL_ARMOUR` | `0x6FC6758E4241EB7C` | `0x04BCDA20` | `0x05E8F2C0` -> `0x00FE08B0` | `+0x00 Ped(16B)` | **`f32`** | Sums all 6 body armour zones (returns `float`, not `int`). |
| `PED::_FORCE_SET_PED_ARMOUR_ON_BODY_PART` | `0xD4074D363491668F` | `0x04BCA200` | `0x04BE2490` | `+0x00 Ped(16B)`, `+0x10 f32 value`, `+0x18 i32 zone`, `+0x20 BOOL dmgMode` | `void` | Real armour setter on `CPedECS_C4B` (`0x02B84B60` / `0x02B84BA0`). |
| `PED::_SET_PED_ARMOUR_ZONE_HEALTH` | `0xC3357AF4A6E5DEC9` | `0x04BD79E0` | `0x04BE2480` -> `0x04BE2490` | `+0x00 Ped(16B)`, `+0x10 f32 value`, `+0x18 i32 zone` | `void` | Calls `0x04BE2490` with `dmgMode = true`. |
| `PED::SET_PED_MAX_HEALTH` | `0xB0CBE62C0A09C873` | `0x04BD9830` | `0x01A448E0` -> `0x01A448F0` | `+0x00 Ped(16B)`, `+0x10 i32 maxHealth` | `void` | Converts `i32 -> f32`; shares `0x01A448F0` with `ENTITY::SET_ENTITY_MAX_HEALTH`. |
| `PED::GET_PED_MAX_HEALTH` | `0x17CDB10CB8FF5BE9` | `0x04BCD2C0` | `0x05E8F380` -> `0x0088B860` | `+0x00 Ped(16B)` | `i32` | Truncates float max health via `vcvttss2si`. |
| `TASK::CLEAR_PED_TASKS_IMMEDIATELY` | `0x834CDF67555CB075` | `0x044BD5C0` | `0x01C97670` -> `0x01C976C0` | `+0x00 Ped(16B)`, **`+0x10 BOOL p1`**, **`+0x18 BOOL p2`** | `void` | **4 cells (was 1 arg in GTA V)!** `p2` triggers locomotion reset `0x009C4A90` on `CPedECS_C2C`. |
| `TASK::CLEAR_PED_TASKS` | `0xE9500D321E10C3ED` | `0x044BD630` | `0x044F7490` -> `0x044F74C0` | `+0x00 Ped(16B)`, **`+0x10 BOOL p1`** | `void` | **3 cells (was 1 arg in GTA V)!** |
| `TASK::TASK_WARP_PED_INTO_VEHICLE` | `0xEE3A097B6582F6EB` | `0x04BFA240` | `0x02145EF0` | `+0x00 Ped(16B)`, `+0x10 Vehicle(16B)`, `+0x20 i32 seatIdx` | `void` | `0x02145F80` (`inc edi`): **`-1` = driver**, `0+` = passenger, **`-2` = any free seat**. |
| `TASK::TASK_LEAVE_ANY_VEHICLE` | `0xC090DDB8AFB2AB20` | `0x044C7440` | `0x044E2330` -> `0x044E1F00` | `+0x00 Ped(16B)`, `+0x10 i32 delayMs`, `+0x18 i32 flags` | `void` | Same 3 logical args (4 cells due to 16B `Ped`). |
| `TASK::TASK_LEAVE_VEHICLE` | `0x5B6F41FD2C24319E` | `0x044C74A0` | `0x044E1EA0` -> `0x044E1F00` | `+0x00 Ped(16B)`, `+0x10 Veh(16B)`, `+0x20 i32 flags`, `+0x28 Vec3/Ent(16B)`, `+0x38 u64`, `+0x40 i32 delayMs` | `void` | **Expanded to 9 cells** (was 3 args in GTA V). |
| `ENTITY::SET_ENTITY_HEALTH` | `0x742054EA53D89812` | `0x03C13BE0` | `0x03C273D0` | `+0x00 Ent(16B)`, `+0x10 i32 hp`, `+0x18 Ent instigator(16B)`, `+0x28 BOOL respectInvinc`, `+0x30 BOOL p4` | `void` | **7 cells!** Rejects `hp < 0`; **NO-OP on Vehicles** (`entity+0x30 == 2`). |
| `ENTITY::GET_ENTITY_HEALTH` | `0x158C3F087DC97878` | `0x03C09F50` | `0x05DAB190` -> `0x002BA4E0` | `+0x00 Entity(16B)` | `i32` | Clamps `(0.0f, 1.0f)` up to `1`. |
| `ENTITY::SET_ENTITY_MAX_HEALTH` | `0x7A68274AE9918309` | `0x03C14790` | `0x05DAA840` | `+0x00 Entity(16B)`, `+0x10 i32 maxHp` | `void` | Rejects `< 0`; **NO-OP on Vehicles** (`entity+0x30 == 2`). |
| `ENTITY::GET_ENTITY_MAX_HEALTH` | `0x92E8F3C3EA28A89F` | `0x03C0A3E0` | `0x03C2FDF0` -> `0x002BA4E0` | `+0x00 Entity(16B)` | `i32` | Supports Vehicles, Peds, Objects (`bt 0x1C, [entity+0x30]`). |
| `ENTITY::APPLY_FORCE_TO_ENTITY` | `0xCCC0F63B0EA170A2` | `0x03C05850` | `0x03C36D50` | `+0x00 Ent(16B)`, `+0x10 i32 type`, `+0x18 Vec3 force(16B)`, `+0x28 Vec3 off(16B)`, `+0x38 i32 bone`, `+0x40..+0x60 5x BOOL` | `void` | **13 cells** (packed 16B `Vector3`s instead of 6 separate floats). |
| `ENTITY::APPLY_FORCE_TO_ENTITY_CENTER_OF_MASS` | `0xACCB24C8CE258313` | `0x03C057C0` | `0x03C37270` -> `0x03C2B200` | `+0x00 Ent(16B)`, `+0x10 i32 type`, `+0x18 Vec3 force(16B)`, **`+0x28 UNUSED`**, `+0x30..+0x40 3x BOOL` | `void` | **9 cells; cell `+0x28` is skipped by the stub!** |
| `ENTITY::SET_ENTITY_VELOCITY` | `0x91692E90E3664484` | `0x03C14F10` | `0x05DAA7E0` -> `0x001E3B80` | `+0x00 Entity(16B)`, `+0x10 Vec3 vel(16B)` | `void` | **4 cells** (packed 16B `Vector3`, m/s). |
| `ENTITY::GET_ENTITY_VELOCITY` | `0x27306B56B7FA2D4E` | `0x03C0AAB0` | `0x00A9D5A0` | `+0x00 Entity(16B)`, **`+0x10 i32 boneIdx`** | `Vec3 (16B)` | **3 cells: MUST pass `-1` for root velocity** (`cmp edi, -1` @ `0x00A9D620`). |

---

## 3. Verified C++20 Usage Notes for Trainers & Mods

```cpp
// Verified GTA VI 1.0.2.1 Wanted, Ground-Z, and Sandbox Call Patterns
struct alignas(16) ScarlettVec3 { float x, y, z, pad = 0.0f; };
struct ScrGuid { uint64_t lo = 0, hi = 0; };

// 1) Set wanted level immediately (0..6 stars) — passes Ped scrGuid, NOT player index!
//    PLAYER::SET_PLAYER_WANTED_LEVEL (0x88C97E5E37D82C5F): 3 cells
invoke.CallVoid(0x88C97E5E37D82C5FULL, playerPed.lo, playerPed.hi, uint64_t{6});

// 2) Clear wanted level immediately
//    PLAYER::CLEAR_PLAYER_WANTED_LEVEL (0x6D738559B1B46693): 2 cells
invoke.CallVoid(0x6D738559B1B46693ULL, playerPed.lo, playerPed.hi);

// 3) Toggle police dispatch for active wanted incident (uses incidentId, NOT playerIndex!)
//    LAW::_GET_WANTED_INCIDENT_FOR_PED (0xC6083B9EAAA46238) -> PLAYER::SET_DISPATCH_COPS_FOR_PLAYER (0x7042B9CCAD69C9EC)
int32_t incId = invoke.CallI32(0xC6083B9EAAA46238ULL, playerPed.lo, playerPed.hi, uint64_t{0}, uint64_t{0});
if (incId != -1) {
    invoke.CallVoid(0x7042B9CCAD69C9ECULL, static_cast<uint64_t>(static_cast<uint32_t>(incId)), uint64_t{0});
}

// 4) Safe Ground-Z query (lock-free, alignas(16) normal or nullptr!)
//    MISC::GET_GROUND_Z_AND_NORMAL_FOR_3D_COORD (0x9CE61954D5D63565): 4 cells
float groundZ = 0.0f;
alignas(16) ScarlettVec3 normal{};
bool found = invoke.CallBool(0x9CE61954D5D63565ULL,
    pack_xy(x, y), pack_z(z),
    reinterpret_cast<uint64_t>(&groundZ),
    reinterpret_cast<uint64_t>(&normal));

// 5) Root Entity Velocity — MUST pass -1 (0xFFFFFFFF) in cell +0x10!
//    ENTITY::GET_ENTITY_VELOCITY (0x27306B56B7FA2D4E): 3 cells
ScarlettVec3 vel = invoke.CallVec3(0x27306B56B7FA2D4EULL, entity.lo, entity.hi, uint64_t{0xFFFFFFFFULL});
```
