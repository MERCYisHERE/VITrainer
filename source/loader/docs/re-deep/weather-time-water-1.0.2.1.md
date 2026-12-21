# GTA VI `1.0.2.1` (`game_scarlett_master.exe`) — Weather, Wind, Clock/Time & Water/Ocean Systems

> **License:** MIT  
> **Target Binary:** `game_scarlett_master.exe` (Xbox Series X|S `1.0.2.1`, `ImageBase = 0x140000000`, `SizeOfImage = 0x0B06D000`, `TimeDateStamp = 0x6AF783D4`)  
> **Machine-Readable Companion:** [`weather-time-water-1.0.2.1.json`](./weather-time-water-1.0.2.1.json)

## Verification Standard & Executive Findings

Every native signature, script cell layout, hash, global address, clamp bound, and engine behavior in this document is **directly proven by static x64 disassembly of `game_scarlett_master.exe`**. Zero GTA V or RDR2 tables were copied without binary proof.

### Critical Breaking Changes & Upstream Naming Contradictions (vs GTA V / `rage.tools`)

1. **All Weather & Season Natives Use 32-bit `JOAAT32` Hashes (`u32`) — Zero String Weather Natives Exist**: `SET_WEATHER_TYPE_NOW`, `SET_WEATHER_TYPE_PERSIST`, `SET_WEATHER_TYPE_NOW_PERSIST`, `SET_WEATHER_TYPE_OVERTIME_PERSIST`, `SET_WEATHER_TYPE_TRANSITION`, `SET_OVERRIDE_WEATHER`, `SET_WEATHER_TYPE_CYCLE`, `SET_SNOW_LEVEL`, `SET_WIND`, `GET_WIND_DIRECTION`, `LOAD_CLOUD_HAT`, and `CLEAR_CLOUD_HAT` are all **removed** in `1.0.2.1`. They are replaced by the unified 7-argument `MISC::SET_WEATHER_TYPE` (`0x01F6A4A5A6E8B0E5`).
2. **`MISC::SET_WIND_DIRECTION` (`0xA0A82DD5D52BBF6E`) & `MISC::_CLEAR_WIND_DIRECTION` (`0xA117AF47CF2C2E11`) Are MISNAMED Upstream**: They do **not** touch wind direction at all! They write/clear (`-0.01f`) **`0x14AB46410`**, which is read exclusively by `CWeather::UpdateWetness` (`0x00D74BF0`) to override **surface wetness** (`0x14AB46220/24/28`). They are actually `SET_WETNESS_OVERRIDE` / `_CLEAR_WETNESS_OVERRIDE`.
3. **`MISC::SET_SNOW` (`0x670513015E5CCC78`) Is MISNAMED Upstream**: It does **not** touch `g_snowLevel` (`0x14AB46208`) or `g_snowOverride` (`0x14AB46408`). It calls `0x0334B240` (twin of `MISC::_SET_SCRIPTED_ENVIRONMENT_TIME_BLEND` @ `0x0334B5D0`) to blend a scripted environment weather entry via `SetCurrWeatherState` (`0x02370DB0`). Meanwhile, the real engine snow-level override global `0x14AB46408` (read by `CWeather::UpdateSnow` @ `0x01F6D020` when `>= 0.0f`) has no script native writer.
4. **`MISC::SET_RAIN` (`0xD97CF029E6C203FA`) Is Write-Only / Orphaned in `1.0.2.1`**: `0x03E95930` writes `0x14AB46404`, which has **zero readers anywhere in `.text`**. `CWeather::UpdateRain` (`0x02371230`) derives `g_rainLevel` (`0x14AB46204`) exclusively from the volumetric cloud/precipitation simulation (`0x149E6FC4C/50/98/9C`).
5. **Two Weather Natives Are Complete No-Op Stubs**: `MISC::_EXCLUDE_WEATHER_TYPE` (`0x393BEE86D6E94CF2`) and `MISC::_RESET_WEATHER_OVERRIDES` (`0x06E9466BDBC31217`) lock and immediately unlock `0x14AAD44E0` with zero side effects.
6. **`CLOCK::SET_CLOCK_TIME` Takes 4 Arguments & Default Day Length Is 2 Real Hours**: `+0x18 BOOL bTriggerSkipTimeEvent` dispatches a `SKIP_TIME` (`0x9636DA06`) event (`0x0263A630`). `g_msPerGameMinute` (`0x147F028E4`) defaults to **`5000` (`0x1388`)** ms/game-minute (120 real minutes per 24h game day, vs GTA V's 2000 ms / 48 min). `CLOCK::PAUSE_CLOCK` dereferences `[0x00A54D90() + 0x123]` without a null check (unsafe outside a script thread context).
7. **All `WATER::` Spatial Queries Take Packed `Vector3`/`vec2` Cells & Classic Ocean Natives Are Replaced**: `GET_WATER_HEIGHT`, `GET_WATER_HEIGHT_NO_WAVES`, and `TEST_VERTICAL_PROBE_AGAINST_ALL_WATER` take a **packed 16-byte `Vector3` (2 script cells)**. `MODIFY_WATER`, `SET_DEEP_OCEAN_SCALER`, `GET_DEEP_OCEAN_SCALER`, `RESET_DEEP_OCEAN_SCALER`, and `TEST_PROBE_AGAINST_WATER` are removed and replaced by `WATER::_OVERRIDE_OCEAN_BEAUFORT_SCALE` (`-1..12`), `WATER::_SET_GLOBAL_WATER_HEIGHT_OFFSET` (`0x14A91D744`), and `WATER::SET_CALMED_WAVE_HEIGHT_SCALER` (`> 0.0f`, `0x146DC9B98`).

---

## 1. Weather & Wind System (`MISC::`, `CWeather` @ `0x14AB45E80`, `CWind` @ `0x149E70DA0`)

### 1.1 Live Loaded Weather Table (`0x14AB45E80` / `0x14AB45EB8`) & Singleton Layout

`CWeather::FindWeatherTypeIndex` (`0x01CD5210`) first remaps hashes through the alias table (`0x14AB45ED4` count / `0x14AB45ED8` ptr, 8-byte `{u32 fromHash, u32 toHash}` pairs), then linearly scans the live loaded weather table:

| Address (VA) | RVA | Type | Verified Role |
| :--- | :--- | :--- | :--- |
| `0x14AB45F20` | `0x0AB45F20` | `u32` | cycleEntryCount (max 256; cycle type byte array at 0x14AB45E80+0xA4, duration bytes at +0x1A4) |
| `0x14AB46140` | `0x0AB46140` | `i32` | currentSeasonDay / scriptTransitionOffset |
| `0x14AB46144` | `0x0AB46144` | `f32` | cycleBlendOffset |
| `0x14AB46190` | `0x0AB46190` | `i32` | m_prevTypeIndex |
| `0x14AB46194` | `0x0AB46194` | `i32` | m_nextTypeIndex |
| `0x14AB46198` | `0x0AB46198` | `f32` | m_interp [0.0..1.0] |
| `0x14AB461AC` | `0x0AB461AC` | `u8` | m_persistLockFlag |
| `0x14AB461B0` | `0x0AB461B0` | `i32` | m_overtimeTargetIndex (-1 = inactive) |
| `0x14AB461B4` | `0x0AB461B4` | `f32` | m_overtimeTotalMs |
| `0x14AB461B8` | `0x0AB461B8` | `f32` | m_overtimeRemainingMs |
| `0x14AB461BC` | `0x0AB461BC` | `f32` | m_overtimeInterp |
| `0x14AB461C0` | `0x0AB461C0` | `f32` | m_overtimeReturnDurationSec |
| `0x14AB461C5` | `0x0AB461C5` | `u8` | m_overtimePersistOnFinish |
| `0x14AB461C6` | `0x0AB461C6` | `u8` | m_overtimeAutoReturnActive |
| `0x14AB461CC` | `0x0AB461CC` | `i32` | m_persistTypeIndex (-1 = none) |
| `0x14AB461D0` | `0x0AB461D0` | `u8` | g_weatherFrozen |
| `0x14AB461E8` | `0x0AB461E8` | `i32` | m_forcedPrevIndex (-1 = none) |
| `0x14AB461EC` | `0x0AB461EC` | `i32` | m_forcedNextIndex (-1 = none) |
| `0x14AB461F0` | `0x0AB461F0` | `f32` | m_forcedInterp |
| `0x14AB461F4` | `0x0AB461F4` | `f32` | m_forcedDurationSec (set to 60.0f by SET_CURR_WEATHER_STATE) |
| `0x14AB461FC` | `0x0AB461FC` | `i32` | m_cycleIndex |
| `0x14AB46204` | `0x0AB46204` | `f32` | g_rainLevel (GET_RAIN_LEVEL) |
| `0x14AB46208` | `0x0AB46208` | `f32` | g_snowLevel (GET_SNOW_LEVEL) |
| `0x14AB46220` | `0x0AB46220` | `f32` | g_surfaceWetness (zeroed by _REMOVE_WETNESS) |
| `0x14AB46224` | `0x0AB46224` | `f32` | g_surfaceWetnessNormalized |
| `0x14AB46228` | `0x0AB46228` | `f32` | g_surfaceWetnessClamped |
| `0x14AB4622C` | `0x0AB4622C` | `f32` | g_puddleWetness (zeroed by _REMOVE_WETNESS) |
| `0x14AB46230` | `0x0AB46230` | `f32` | g_puddleWetnessClamped |
| `0x14AB46404` | `0x0AB46404` | `f32` | g_rainOverride (WRITE-ONLY / ORPHANED in 1.0.2.1; written by SET_RAIN, 0 readers) |
| `0x14AB46408` | `0x0AB46408` | `f32` | g_snowOverride (LIVE in 0x01F6D020 when >= 0.0f, but NO script native writes it) |
| `0x14AB46410` | `0x0AB46410` | `f32` | g_wetnessOverride (written by misnamed SET_WIND_DIRECTION / cleared to -0.01f by _CLEAR_WIND_DIRECTION; read by 0x00D74BF0) |
| `0x14AB46414` | `0x0AB46414` | `f32` | g_puddleOverride (written by _SET_PUDDLE_LEVEL_OVERRIDE / cleared to -0.01f by _CLEAR_PUDDLE_LEVEL_OVERRIDE; read by 0x00D74D60) |
| `0x14AB46418` | `0x0AB46418` | `i32` | m_overrideTypeIndex (-1 = none; cleared by CLEAR_OVERRIDE_WEATHER) |
| `0x14AB46498` | `0x0AB46498` | `f32` | m_effectFadeTotalMs (_FADE_IN/OUT_WEATHER_EFFECT) |
| `0x14AB4649C` | `0x0AB4649C` | `f32` | m_effectFadeRemainingMs |
| `0x14AB464A0` | `0x0AB464A0` | `f32` | m_effectFadeTarget (1.0f fade in, 0.0f fade out) |
| `0x14AB49510` | `0x0AB49510` | `f32` | g_rainPuddleLevel (_GET_RAIN_PUDDLE_LEVEL) |
| `0x14AB49F68` | `0x0AB49F68` | `f32` | g_tempBand (<0 cold, ==0 normal, >0 warm) |
| `0x149AACAA0` | `0x09AACAA0` | `u8` | g_forceLightningFlashFlag (FORCE_LIGHTNING_FLASH) |
| `0x149E6FC4C` | `0x09E6FC4C` | `f32` | g_volumetricCloudRainRateA (read by UpdateRain 0x02371230) |
| `0x149E6FFDC` | `0x09E6FFDC` | `f32` | g_weatherTimeScale (_SET_WEATHER_TIME_SCALE) |

**Weather Table Entry (`*(u64*)0x14AB45EB8`, count `u32` @ `0x14AB45E80`, stride `0x38` bytes):**
- `+0x00`: `u32 nameHash` (`JOAAT32`, hashed from XML via `atStringHash` `0x04FC2180` in `CWeather::AppendWeatherType` @ `0x0236F3F0`)
- `+0x04..+0x20`: 8 scalar XML parameters copied from `[src+0x28..+0x44]`
- `+0x28`: `CWeatherParams*` (`+0x04` sun/cloud scalar, `+0x10` wind direction deg, `+0x14` gust, `+0x18` rain, `+0x1C` snow, `+0x20` fog, `+0x28/+0x2C` aux, `+0x30` flag, `+0x38/+0x3C` wind scale, `+0x50..+0x94` wind params, `+0xA0` effects block)
- `+0x30`: `CWeatherUIMeta*` (`+0x08` day name key, `+0x10` night name key, `+0x18` description key, `+0x20` `u32` icon hash)

**Seasons & Cycle Table (`0x14AB46538` ptr, `u16` count @ `0x14AB46540`, stride `0x18`):**
- `+0x00`: `u32 seasonHash` (`JOAAT32`), `+0x08`: `CycleDay*` (stride `0x28`, `+0x00` `u32 cycleEntryHash`), `+0x10`: `u16 dayCount`.
- Active indices: `0x14AB46548` (`currentSeasonIdx`), `0x14AB4654C` (`currentCycleEntryIdx`).

**`CWind` Globals (`0x149E70DA0`, `CWind::GetGlobalVelocity` @ `0x00B0D480`, `GetGlobalWindVec` @ `0x04F22960`):**
| Address (VA) | RVA | Type | Verified Role |
| :--- | :--- | :--- | :--- |
| `0x149E70DA0` | `0x09E70DA0` | `f32` | m_baseWindSpeed |
| `0x149E70DA4` | `0x09E70DA4` | `f32` | m_windHeadingRad |
| `0x149E70DA8` | `0x09E70DA8` | `f32` | m_gustSpeed |
| `0x149E70E00` | `0x09E70E00` | `f32` | m_windSpeedOverride[0] (floor written by MISC::SET_WIND_SPEED) |
| `0x149E70E04` | `0x09E70E04` | `f32` | m_windSpeedOverride[1] |
| `0x149E70E08` | `0x09E70E08` | `u8` | m_windSpeedOverrideActive[0] |
| `0x149E70E09` | `0x09E70E09` | `u8` | m_windSpeedOverrideActive[1] |
| `0x149E70E10` | `0x09E70E10` | `vec4` | m_windDirOverrideVec (no script native writer) |
| `0x149E70E20` | `0x09E70E20` | `u8` | m_windDirOverrideActive (no script native writer) |
| `0x149FEFFB4` | `0x09FEFFB4` | `u32` | g_cachedWindMask (checked with bt eax, edx in 0x04F22960) |
| `0x149FEFFC0` | `0x09FEFFC0` | `vec4` | g_cachedWindDir |
| `0x149FEFFCC` | `0x09FEFFCC` | `f32` | g_cachedWindSpeed |

### 1.2 Binary-Verified Weather Hashes & `.rdata` Strings

Because `game_scarlett_master.exe` is a stripped retail console master binary, the full weather preset list (`EXTRASUNNY`, `CLEAR`, `CLOUDS`, `OVERCAST`, `HURRICANE`, etc.) resides in RPF weather XML files loaded at runtime by `CWeather::LoadTypes` (`0x0236EEC0`). To enumerate every active weather type in a live build, read `u32 count @ 0x14AB45E80` and `*(u64*)0x14AB45EB8 + i * 0x38` (as implemented in `scarlett_runtime.cpp`). The executable itself embeds the following **7 directly proven `JOAAT32` weather hashes**:

| Weather Name | `JOAAT32` Hash | Proof Type | Direct Binary Proof |
| :--- | :--- | :--- | :--- |
| `THUNDER` | `0xB677829F` | `direct_weather_table_comparison_and_controller` | 0x009E25B0 -> 0x009E2610: reads g_weatherTable[prevIdx].hash and g_weatherTable[nextIdx].hash and directly executes `cmp ecx, 0xB677829F` (returns 0.2f for THUNDER vs 0.3f otherwise from 0x146174728). 0x05BEC350 (0x05BEC35C, 0x05BEC361, 0x05BEC3CE) and 0x05A32290 (0x05A3236A): thunder/lightning weather audio/effect controller at 0x149E70000. |
| `HAIL` | `0x75A9E268` | `direct_weather_table_comparison` | 0x0485B470 (0x0485B490, 0x0485B49B): directly executes `cmp dword ptr [r8 + rax], 0x75A9E268` and `cmp dword ptr [r8 + rdx], 0x75A9E268` against g_weatherTable[m_prevTypeIndex].hash and g_weatherTable[m_nextTypeIndex].hash, toggling [rcx+0x1C90] hail state. |
| `RAIN` | `0x54A69840` | `weather_classifier_and_telemetry` | 0x0245EF30 (0x0245EF75): reads g_weatherTable[activeIdx]+0x28 parameter struct; when f32 [param+0x18] (rain) > 0.0f, writes 0x54A69840. 0x00D2B5C0 (0x00D2B5FB): pairs g_rainLevel (0x14AB46204) with JOAAT32 key 0x54A69840 alongside active g_weatherTable[idx].hash. |
| `SNOW` | `0xEFB6EFF6` | `weather_telemetry` | 0x00D2B5C0 (0x00D2B622): pairs g_snowLevel (0x14AB46208) with JOAAT32 key 0xEFB6EFF6 alongside active g_weatherTable[idx].hash. |
| `FOG` | `0xD61BDE01` | `weather_classifier` | 0x0245EF30 (0x0245EF5F): reads g_weatherTable[activeIdx]+0x28 parameter struct; when f32 [param+0x20] (fog) > 0.0f, writes 0xD61BDE01. |
| `SUN` | `0x47AE791A` | `weather_classifier` | 0x0245EF30 (0x0245EF99): when CClock.m_hours (0x14AB5CDD0) is in 6..18 and f32 [g_weatherTable[activeIdx]+0x28]+0x04 > 0.6f (0x14615A220), writes 0x47AE791A. |
| `WIND` | `0x35369828` | `weather_classifier_and_ptfx` | 0x0245EF30 (0x0245EFB2): when f32 0x149AACAF0 > 0.5f, writes 0x35369828. 0x00B0F930 (0x00B0FC2F): passes 0x35369828 as PTFX evolution parameter alongside weather rain/snow/wind checks. |

**Binary-Verified `.rdata` Weather / Water / Wetness Strings:** `OceanWaveSim` (`0x0677FB61`, JOAAT32 `0x606542F0`), `water_heightpass` (`0x0677B5BE`, JOAAT32 `0xD17CEBE4`), `puddledetect` (`0x0677AC34`, JOAAT32 `0xE8F11B02`), `puddleDetectCS` (`0x06786D72`, JOAAT32 `0x6D7E0D89`), `tiled_lighting_wetness` (`0x0677B51C`, JOAAT32 `0x925F2CF8`), `vfx_lightningStrike` (`0x067832C9`, JOAAT32 `0x3D6D91EB`), `weatherparticle` (`0x06782EFD`, JOAAT32 `0x939834AC`), `Weather_LUT_T%c_H%c` (`0x067859E2`, JOAAT32 `0x41D38A77`), `Weathering Tiles` (`0x0677C322`, JOAAT32 `0xD023E376`), `weathering` (`0x0678104A`, JOAAT32 `0x4E39B2C1`).

### 1.3 Verified Weather, Wind, Wetness, Season & Time-Scale Natives (`MISC::`, 64 Audited)

| Native | Hash | Stub RVA | Impl RVA | Status | 1.0.2.1 Script Cell Layout & Return |
| :--- | :--- | :--- | :--- | :---: | :--- |
| `MISC::SET_WEATHER_TYPE` | `0x01F6A4A5A6E8B0E5` | `0x03E920D0` | `0x03E950F0` | **live** | (`+0x00` u32 `weatherHash`, `+0x08` BOOL `bSetNow`, `+0x10` BOOL `bPersist`, `+0x18` BOOL `bTransition`, `+0x20` f32 `transitionTimeSeconds`, `+0x28` BOOL `bLockFlag`, `+0x30` BOOL `bClearWetness`) -> `void` |
| `MISC::SET_CURR_WEATHER_STATE` | `0x5E2192A205C1C357` | `0x03E92010` | `0x03E95200` | **live** | (`+0x00` u32 `weatherType1Hash`, `+0x08` u32 `weatherType2Hash`, `+0x10` f32 `percentWeather2`, `+0x18` BOOL `bFreezeWeather`) -> `void` |
| `MISC::GET_CURR_WEATHER_STATE` | `0xCBD0EB0DF539864D` | `0x03E889D0` | `0x03EAF0F0` | **live** | (`+0x00` u32* `outWeatherType1Hash`, `+0x08` u32* `outWeatherType2Hash`, `+0x10` f32* `outPercentWeather2`) -> `void` |
| `MISC::GET_PREV_WEATHER_TYPE_HASH_NAME` | `0x4358CD16B414BD51` | `0x03E86EC0` | `0x03EB0580` | **live** | (*(none)*) -> `u32` |
| `MISC::GET_NEXT_WEATHER_TYPE_HASH_NAME` | `0x09D5557CAEFDE2C9` | `0x03E86810` | `0x03EB0CF0` | **live** | (*(none)*) -> `u32` |
| `MISC::CLEAR_OVERRIDE_WEATHER` | `0x9001C33C7F5C670E` | `0x03E830B0` | `0x03EB87D0` | **live** | (*(none)*) -> `void` |
| `MISC::CLEAR_WEATHER_TYPE_PERSIST` | `0xECE1B51627A201A3` | `0x03E83470` | `0x03EB8510` | **live** | (*(none)*) -> `void` |
| `MISC::SET_RANDOM_WEATHER_TYPE` | `0x1354C38D91A58041` | `0x03E91440` | `0x03E95920` | **live** | (`+0x00` BOOL `bRequireValidOrNonZeroParam`) -> `void` |
| `MISC::_SET_WEATHER_OVERRIDE_OVERTIME_PERSIST` | `0xB271E5BC174BBA1F` | `0x03E92070` | `0x03E951A0` | **live** | (`+0x00` u32 `weatherHash`, `+0x08` f32 `transitionTimeSeconds`, `+0x10` f32 `returnTransitionSeconds`) -> `void` |
| `MISC::_SET_WEATHER_TYPE_FROZEN` | `0x247EEB5028B53208` | `0x03E91FC0` | `0x03E95250` | **live** | (`+0x00` BOOL `frozen`) -> `void` |
| `MISC::_GET_WEATHER_TYPE_FROZEN` | `0x538F38AD956F1774` | `0x03E88980` | `0x03EAF130` | **live** | (*(none)*) -> `BOOL` |
| `MISC::_IS_WEATHER_TYPE_OVERRIDDEN` | `0x9E97248D209BAC99` | `0x03E8C8E0` | `0x03E9F8E0` | **live** | (*(none)*) -> `BOOL` |
| `MISC::_GET_WEATHER_OVERRIDE` | `0x0A2C87B322A9F541` | `0x03E88890` | `0x03EAF180` | **live** | (`+0x00` u32* `outPersistHash`, `+0x08` u32* `outOvertimeTargetHash`) -> `void` |
| `MISC::_RESET_SCRIPT_WEATHER_TRANSITION` | `0xD887F29B1E4B71CB` | `0x03E8F9B0` | `0x03E97450` | **live** | (*(none)*) -> `void` |
| `MISC::_EXCLUDE_WEATHER_TYPE` | `0x393BEE86D6E94CF2` | `0x03E84000` | *(none)* | **noop_stub** | (*(none)*) -> `void` |
| `MISC::_RESET_WEATHER_OVERRIDES` | `0x06E9466BDBC31217` | `0x03E8FC40` | *(none)* | **noop_stub** | (*(none)*) -> `void` |
| `MISC::SET_CLOUD_SETTINGS_OVERRIDE` | `0x62D6FDFEA82F839E` | `0x03E90240` | `0x03E968D0` | **live** | (`+0x00` i32 `seasonDayOrOffset`) -> `void` |
| `MISC::SET_RAIN` | `0xD97CF029E6C203FA` | `0x03E913F0` | `0x03E95930` | **write_only_orphaned** | (`+0x00` f32 `intensity`) -> `void` |
| `MISC::GET_RAIN_LEVEL` | `0x3ECFDDB46CE4A0B3` | `0x03E87050` | `0x0318A120` | **live** | (*(none)*) -> `f32` |
| `MISC::SET_SNOW` | `0x670513015E5CCC78` | `0x03E916D0` | `0x03E95850` | **live_misnamed** | (`+0x00` f32 `blendFactor`) -> `void` |
| `MISC::GET_SNOW_LEVEL` | `0xBE41E8F6E1A28D8F` | `0x03E87BD0` | `0x03EAF750` | **live** | (*(none)*) -> `f32` |
| `MISC::SET_WIND_SPEED` | `0x23FB56602FF3D27D` | `0x03E921A0` | `0x03E950C0` | **live** | (`+0x00` f32 `speed`) -> `void` |
| `MISC::GET_WIND_SPEED` | `0xFBEEAF5B004818B1` | `0x03E88B10` | `0x005C7D70` | **live** | (*(none)*) -> `f32` |
| `MISC::SET_WIND_DIRECTION` | `0xA0A82DD5D52BBF6E` | `0x03E92150` | `0x03E950E0` | **live_misnamed** | (`+0x00` f32 `wetnessOverride`) -> `void` |
| `MISC::_CLEAR_WIND_DIRECTION` | `0xA117AF47CF2C2E11` | `0x03E834B0` | `0x03EB8500` | **live_misnamed** | (*(none)*) -> `void` |
| `MISC::_SET_PUDDLE_LEVEL_OVERRIDE` | `0x6A9F030D8D984D25` | `0x03E913A0` | `0x03E95940` | **live** | (`+0x00` f32 `puddleLevel`) -> `void` |
| `MISC::_CLEAR_PUDDLE_LEVEL_OVERRIDE` | `0x3A56D3FE817FF82F` | `0x03E831B0` | `0x03EB8720` | **live** | (*(none)*) -> `void` |
| `MISC::_GET_RAIN_PUDDLE_LEVEL` | `0xDBF781FADEF18E60` | `0x03E870B0` | `0x03EB0360` | **live** | (*(none)*) -> `f32` |
| `MISC::_REMOVE_WETNESS` | `0x35DECF1A3B15507B` | `0x03E8F330` | `0x03E99CF0` | **live** | (*(none)*) -> `void` |
| `MISC::FORCE_LIGHTNING_FLASH` | `0xAEF05F7FC9624A4D` | `0x03E84720` | `0x03EB3950` | **live** | (*(none)*) -> `void` |
| `MISC::_FORCE_LIGHTNING_STRIKE_AT_COORDS` | `0x2E86A683986BCAC8` | `0x03E84760` | `0x03EB3930` | **live** | (`+0x00..+0x0F` Vector3_packed_16B `coords`) -> `void` |
| `MISC::_FADE_IN_WEATHER_EFFECT` | `0x8D8F3FA93F9BF140` | `0x03E84040` | `0x03EB60A0` | **live** | (`+0x00` f32 `durationSeconds`) -> `void` |
| `MISC::_FADE_OUT_WEATHER_EFFECT` | `0x2AD2076436266599` | `0x03E84090` | `0x03EB6090` | **live** | (`+0x00` f32 `durationSeconds`) -> `void` |
| `MISC::_SET_WEATHER_SEASON` | `0x297621194AA4E314` | `0x03E91F20` | `0x03E95270` | **live** | (`+0x00` u32 `seasonHash`) -> `void` |
| `MISC::_SET_WEATHER_SEASON_DAY` | `0xF0906FD6CFF109C4` | `0x03E91E80` | `0x03E95290` | **live** | (`+0x00` u32 `cycleEntryHash`) -> `void` |
| `MISC::_SET_WEATHER_SEASON_WITH_DAY` | `0xA1AFF1EBFAAD1345` | `0x03E91ED0` | `0x03E95280` | **live** | (`+0x00` u32 `seasonHash`, `+0x08` u32 `cycleEntryHash`) -> `void` |
| `MISC::_GET_WEATHER_TYPE_SEASON` | `0xA8DEA12430B4DBDA` | `0x03E88930` | `0x03EAF140` | **live** | (*(none)*) -> `u32` |
| `MISC::_GET_WEATHER_TYPE_CYCLE_ENTRY` | `0x3F3ACBCC0677FAF4` | `0x03E888E0` | `0x03EAF160` | **live** | (*(none)*) -> `u32` |
| `MISC::_GET_CURRENT_WEATHER_SEASON_DAY` | `0xA830EBBC8EF3BBB2` | `0x03E85120` | `0x03EB2DF0` | **live** | (*(none)*) -> `i32` |
| `MISC::_SET_WEATHER_TIME_SCALE` | `0x4D39395F74FBE457` | `0x03E91F70` | `0x03E95260` | **live** | (`+0x00` f32 `timeScale`) -> `void` |
| `MISC::_GET_WEATHER_NAME` | `0xB01E03C4CC699E96` | `0x03E88830` | `0x03EAF1D0` | **live** | (`+0x00` u32 `weatherHash`) -> `u64` |
| `MISC::_GET_WEATHER_NAME_AT_NIGHT` | `0x4BDD7280D3CBCA51` | `0x03E887D0` | `0x03EAF210` | **live** | (`+0x00` u32 `weatherHash`) -> `u64` |
| `MISC::_GET_WEATHER_DESCRIPTION` | `0x12BE9A65F39CEAC2` | `0x03E88700` | `0x03EAF290` | **live** | (`+0x00` u32 `weatherHash`) -> `u64` |
| `MISC::_GET_WEATHER_ICON` | `0xF412902D02181CB9` | `0x03E88760` | `0x03EAF250` | **live** | (`+0x00` u32 `weatherHash`) -> `u32` |
| `MISC::_GET_WEATHER_TYPE_TEMPERATURE` | `0x5071F60BB354A77E` | `0x03E88A30` | `0x03EAF080` | **live** | (`+0x00` u32 `weatherHash`, `+0x08` BOOL `bConvertToUserUnits`) -> `f32` |
| `MISC::_GET_WEATHER_FORECAST` | `0x1DB7C07A600EA75A` | `0x03E88AA0` | `0x03EAEF80` | **live** | (`+0x00` f32 `hoursAhead`, `+0x08` u32* `outPrevWeatherHash`, `+0x10` u32* `outNextWeatherHash`, `+0x18` f32* `outInterp`, `+0x20` f32* `outTemp1`, `+0x28` f32* `outTemp2`, `+0x30` BOOL `bConvertToUserUnits`) -> `void` |
| `MISC::_GET_RAINFALL_FORECAST_IN_HOURS` | `0x549A950E5103428F` | `0x03E87110` | `0x03EB0350` | **live** | (`+0x00` f32 `hoursAhead`) -> `f32` |
| `MISC::_GET_CURRENT_TEMPERATURE_IS_COLD` | `0x40221393C9671267` | `0x03E85030` | `0x05DC39C0` | **live** | (*(none)*) -> `BOOL` |
| `MISC::_GET_CURRENT_TEMPERATURE_IS_NORMAL` | `0x8633229BB9084E2F` | `0x03E85080` | `0x03EB2E00` | **live** | (*(none)*) -> `BOOL` |
| `MISC::_GET_CURRENT_TEMPERATURE_IS_WARM` | `0x95870E1A0ED5FA36` | `0x03E850D0` | `0x05DC39B0` | **live** | (*(none)*) -> `BOOL` |
| `MISC::_SHOULD_USE_METRIC_TEMPERATURE` | `0x8A4554B000B550CD` | `0x03E92420` | `0x03E95030` | **live** | (*(none)*) -> `BOOL` |
| `MISC::_SHOULD_USE_24_HOUR_CLOCK` | `0xCBA0BB22FE8830DF` | `0x03E92380` | `0x03E95050` | **live** | (*(none)*) -> `BOOL` |
| `MISC::_SET_SCRIPTED_ENVIRONMENT_TIME_BLEND` | `0xE9A47BB4FEA07BFB` | `0x03E91680` | `0x03E95880` | **live** | (`+0x00` f32 `blendFactor`) -> `void` |
| `MISC::SET_TIME_SCALE` | `0xAF7AB7A9697D509F` | `0x03E91720` | `0x03E957B0` | **live** | (`+0x00` f32 `timeScale`) -> `void` |
| `MISC::_GET_SCRIPT_TIME_SCALE` | `0xAC6FA54338A21472` | `0x03E87A10` | `0x03EAF9A0` | **live** | (*(none)*) -> `f32` |
| `MISC::_RESET_TIME_SCALE_EFFECTS` | `0xE682DACD61620579` | `0x03E8FAD0` | `0x03E972C0` | **live** | (*(none)*) -> `void` |
| `MISC::_UNLOCK_TIME_SCALE` | `0x5DE8427DFFAFF878` | `0x03E92F30` | `0x03E942E0` | **live** | (*(none)*) -> `void` |
| `MISC::_GET_MAIN_TIME_WARP` | `0xA2BA141A894AAF2E` | `0x0445E350` | `0x044847F0` | **live** | (*(none)*) -> `f32` |
| `MISC::GET_GAME_TIMER` | `0x582C0998B0981713` | `0x03E85810` | `0x005F2EF0` | **live** | (*(none)*) -> `i32` |
| `MISC::_GET_GAME_TIMER_NON_SCALED_CLIPPED` | `0xDEFC528DB7C473AB` | `0x03E857D0` | `0x000708D0` | **live** | (*(none)*) -> `i32` |
| `MISC::GET_FRAME_TIME` | `0xEB31C3C7A18DFDD6` | `0x03E85740` | `0x00738420` | **live** | (*(none)*) -> `f32` |
| `MISC::GET_SYSTEM_TIME` | `0xE81CA5834180DDAB` | `0x03E87E10` | `0x00538F70` | **live** | (*(none)*) -> `i32` |
| `MISC::GET_SYSTEM_TIME_STEP` | `0x51C501E3C0CE8D01` | `0x03E87DD0` | `0x03EAF5F0` | **live** | (*(none)*) -> `f32` |
| `MISC::GET_REAL_WORLD_TIME` | `0x7F4740FDD1FC90FB` | `0x03E87170` | `0x03EB0330` | **live** | (*(none)*) -> `u32` |

#### Notable Weather & Wind Behavior Details
- **`MISC::SET_WEATHER_TYPE` (`0x01F6A4A5A6E8B0E5`):** Pass `(hash, true, true, false, 0.0f, false, false)` for instant persistent weather (equivalent to GTA V `SET_WEATHER_TYPE_NOW_PERSIST`), or `(hash, false, false, true, seconds, false, false)` for an overtime persistent transition (`transitionTimeSeconds` is multiplied by `1000.0f` to ms inside `0x02370EB0`).
- **`MISC::SET_WIND_SPEED` (`0x23FB56602FF3D27D`):** Passing `speed < 0.0f` clears `0x149E70E08 = 0`. Passing `speed >= 0.0f` sets `0x149E70E00 = speed` and `0x149E70E08 = 1`, which `0x00B0D480` applies via `vmaxss(override, baseWindSpeed)` — a **minimum speed floor**.
- **Direct Memory Overrides Missing Script Natives:** Trainers needing snow-level override or true wind-direction override can write `0x14AB46408` (`f32 >= 0.0f` snow override, read by `0x01F6D020`) and `0x149E70E10` (`vec4`) + `0x149E70E20 = 1` (wind direction override, read by `0x00B0D480`).

---

## 2. Clock & Time System (`CLOCK::`, All 46 Natives)

### 2.1 `CClock` Singleton & `CDateTime` Globals (`0x14AB5CDC0`, `0x147F028E0..F0`, `0x1492E0030..31`)

- **32-byte `CDateTime` at `0x14AB5CDC0`**: `+0x00` `i32 m_dayOfWeek` (`0..6`), `+0x04` `i32 m_day` (`1..daysInMonth`), `+0x08` `i32 m_month` (`0..11`, **0-indexed**!), `+0x0C` `i32 m_year` (**`1970..2499`** inclusive, validated by `(year - 0x7B2) <= 0x211` in `0x051ACD90`), `+0x10` `i32 m_hours` (`0..23`), `+0x14` `i32 m_minutes` (`0..59`), `+0x18` `i32 m_seconds` (`0..59`), `+0x1C` `i32 m_milliseconds` (`0..999`, validated in `0x04EBB770`).
- **Boot Defaults (`CClock::Init` @ `0x030136E0`)**: Date = **`1970-01-01`** (`0x05D27410`), Time = **`12:00:00.000`** (`0x05D27430`), `g_msPerGameMinute` (`0x147F028E4`) = **`5000` (`0x1388`)** (120 real minutes / 2 real hours per game day), `g_clockSpeedMultiplier` (`0x147F028E0`) = `1.0f`, `g_clockPaused` (`0x1492E0031`) = `0`.
- **Sky & Night Globals**: `g_skyTimeOfDay` (`f32` `[0.0..1.0)` @ `0x148617FC0`), `g_sunriseDayFraction` (`f32` @ `0x148617FC4`, `* 24.0f` in `_GET_SUNRISE_TIME`), `g_sunsetDayFraction` (`f32` @ `0x148617FCC`, `* 24.0f` in `_GET_SUNSET_TIME`). `_IS_NIGHT_TIME` returns `tod >= 0.75f || tod <= 0.25f` (`18:00..06:00`).
- **Timestamp Base Year**: All `*_SECONDS_SINCE_BASE_YEAR` natives use **1970** (`0x7B2`, standard Unix epoch) as 32-bit signed seconds.
- **Removed GTA V Natives**: `CLOCK::GET_LOCAL_TIME` and `CLOCK::GET_UTC_TIME` do not exist in `1.0.2.1` (only `CLOCK::GET_POSIX_TIME` remains).

### 2.2 Verified `CLOCK::` Natives (All 46 Live)

| Native | Hash | Stub RVA | Impl RVA | Status | 1.0.2.1 Script Cell Layout & Return |
| :--- | :--- | :--- | :--- | :---: | :--- |
| `CLOCK::SET_CLOCK_TIME` | `0x04D21127C5AD3A60` | `0x03CD69A0` | `0x03CDE5E0` | **live** | (`+0x00` i32 `hour`, `+0x08` i32 `minute`, `+0x10` i32 `second`, `+0x18` BOOL `bTriggerSkipTimeEvent`) -> `void` |
| `CLOCK::ADVANCE_CLOCK_TIME_TO` | `0x1772F4E2FE7B8AF5` | `0x03CCD7E0` | `0x03CDE6E0` | **live** | (`+0x00` i32 `hour`, `+0x08` i32 `minute`, `+0x10` i32 `second`) -> `void` |
| `CLOCK::ADD_TO_CLOCK_TIME` | `0x88FE2CC95483DAE3` | `0x03CCD6D0` | `0x03CEB050` | **live** | (`+0x00` i32 `hours`, `+0x08` i32 `minutes`, `+0x10` i32 `seconds`) -> `void` |
| `CLOCK::PAUSE_CLOCK` | `0x6D40C881B2E5A6F3` | `0x03CD53C0` | `0x03CE0480` | **live** | (`+0x00` BOOL `toggle`) -> `void` |
| `CLOCK::_IS_CLOCK_PAUSED` | `0xE140157F368C1995` | `0x03CD3E10` | `0x03CE13C0` | **live** | (*(none)*) -> `BOOL` |
| `CLOCK::SET_CLOCK_DATE` | `0xA9D6BE1DFD52CF6D` | `0x03CD68F0` | `0x03CDE6F0` | **live** | (`+0x00` i32 `day`, `+0x08` i32 `month`, `+0x10` i32 `year`) -> `void` |
| `CLOCK::GET_CLOCK_DAY_OF_WEEK` | `0x804CFF89B22FD2B3` | `0x03CD0DC0` | `0x03CE3140` | **live** | (*(none)*) -> `i32` |
| `CLOCK::GET_CLOCK_DAY_OF_MONTH` | `0x3ABB7F5A20D02869` | `0x03CD0D70` | `0x03CE3150` | **live** | (*(none)*) -> `i32` |
| `CLOCK::GET_CLOCK_MONTH` | `0x86154E53D2BB1703` | `0x03CD0EB0` | `0x03CE3110` | **live** | (*(none)*) -> `i32` |
| `CLOCK::GET_CLOCK_YEAR` | `0x73B5B7451EC9235D` | `0x03CD0F50` | `0x03CE30F0` | **live** | (*(none)*) -> `i32` |
| `CLOCK::GET_CLOCK_HOURS` | `0x3D4E6E6637D30DF7` | `0x03CD0E10` | `0x03CE3130` | **live** | (*(none)*) -> `i32` |
| `CLOCK::GET_CLOCK_MINUTES` | `0x47DC2440B1E9DDCE` | `0x03CD0E60` | `0x03CE3120` | **live** | (*(none)*) -> `i32` |
| `CLOCK::GET_CLOCK_SECONDS` | `0x9D4A0F7F49EFE541` | `0x03CD0F00` | `0x03CE3100` | **live** | (*(none)*) -> `i32` |
| `CLOCK::GET_MILLISECONDS_PER_GAME_MINUTE` | `0x9AFE13AD1B3472ED` | `0x03CD24F0` | `0x0208DC30` | **live** | (*(none)*) -> `i32` |
| `CLOCK::_SET_MILLISECONDS_PER_GAME_MINUTE` | `0xB7253097FB1124C7` | `0x03CD7780` | `0x03CDD800` | **live** | (`+0x00` u32 `msPerGameMinute`) -> `void` |
| `CLOCK::_RESET_MILLISECONDS_PER_GAME_MINUTE` | `0xD20E6BAF34F4CF18` | `0x03CD62D0` | `0x03CDEFE0` | **live** | (*(none)*) -> `void` |
| `CLOCK::GET_POSIX_TIME` | `0x587B1BAA6FCC752B` | `0x03CD2D90` | `0x03CE1B70` | **live** | (`+0x00` i32* `outYear`, `+0x08` i32* `outMonth`, `+0x10` i32* `outDay`, `+0x18` i32* `outHour`, `+0x20` i32* `outMinute`, `+0x28` i32* `outSecond`) -> `void` |
| `CLOCK::_GET_SKY_TIME_OF_DAY` | `0xA1522E40CA1C2973` | `0x03C0C6A0` | `0x03C2DD00` | **live** | (*(none)*) -> `f32` |
| `CLOCK::_GET_SUNRISE_TIME` | `0x60C3ABAF41CD75E1` | `0x03C0C8B0` | `0x03C2DCB0` | **live** | (*(none)*) -> `f32` |
| `CLOCK::_GET_SUNSET_TIME` | `0xCEA3CA9CBC0E6009` | `0x03C0C910` | `0x03C2DCA0` | **live** | (*(none)*) -> `f32` |
| `CLOCK::_IS_NIGHT_TIME` | `0xB7F7404E9EBEE732` | `0x03C0ED80` | `0x05DAAC20` | **live** | (*(none)*) -> `BOOL` |
| `CLOCK::_CONVERT_DAY_FRACTION_TO_TIME` | `0x55043C6DE50EE2DD` | `0x03CCF860` | `0x03CDE680` | **live** | (`+0x00` f32 `dayFraction`, `+0x08` i32* `outHours`, `+0x10` i32* `outMinutes`, `+0x18` i32* `outSeconds`) -> `void` |
| `CLOCK::_CONVERT_TIME_TO_DAY_FRACTION` | `0xE0770B51E335258D` | `0x03CCF8C0` | `0x03CE9B40` | **live** | (`+0x00` i32 `hours`, `+0x08` i32 `minutes`, `+0x10` i32 `seconds`) -> `f32` |
| `CLOCK::_SET_CLOCK_TIME_FROM_DAY_FRACTION` | `0xB8D92EFD5703A770` | `0x03CD6940` | `0x03CDE620` | **live** | (`+0x00` f32 `dayFraction`, `+0x08` BOOL `bAdvanceIfEarlier`) -> `void` |
| `CLOCK::_GET_SECONDS_SINCE_BASE_YEAR` | `0xED1BC94D87027417` | `0x03CD3220` | `0x00762FD0` | **live** | (*(none)*) -> `i32` |
| `CLOCK::_IS_MOMENT_PASSED` | `0xC2141194B0CD85A4` | `0x03CD4500` | `0x00762FA0` | **live** | (`+0x00` i32 `timestampSeconds`) -> `BOOL` |
| `CLOCK::_ADD_TO_SECONDS_SINCE_BASE_YEAR` | `0x78887E27C51AC622` | `0x03CCD720` | `0x0208E0D0` | **live** | (`+0x00` i32* `inOutTimestamp`, `+0x08` i32 `seconds`, `+0x10` i32 `minutes`, `+0x18` i32 `hours`, `+0x20` i32 `days`, `+0x28` i32 `months`, `+0x30` i32 `years`) -> `void` |
| `CLOCK::_SUBTRACT_FROM_SECONDS_SINCE_BASE_YEAR` | `0xE464B64A5E486E31` | `0x03CD95A0` | `0x05DAD050` | **live** | (`+0x00` i32* `inOutTimestamp`, `+0x08` i32 `seconds`, `+0x10` i32 `minutes`, `+0x18` i32 `hours`, `+0x20` i32 `days`, `+0x28` i32 `months`, `+0x30` i32 `years`) -> `void` |
| `CLOCK::_SUBTRACT_SECONDS_FROM_SECONDS_SINCE_BASE_YEAR` | `0x14C14198DE653C4E` | `0x03CD9610` | `0x03CDBDE0` | **live** | (`+0x00` i32* `inOutTimestamp`, `+0x08` i32 `seconds`) -> `void` |
| `CLOCK::_SET_ENCODED_DATE_TIME` | `0x484E801B01B4B2DF` | `0x03CD70B0` | `0x0208D9F0` | **live** | (`+0x00` i32* `outTimestamp`, `+0x08` i32 `seconds`, `+0x10` i32 `minutes`, `+0x18` i32 `hours`, `+0x20` i32 `day`, `+0x28` i32 `month`, `+0x30` i32 `year`) -> `void` |
| `CLOCK::_GET_SECONDS_FROM_SECONDS` | `0xC47DF8E8CE79AF1C` | `0x03CD31C0` | `0x03CE1950` | **live** | (`+0x00` i32 `timestamp`) -> `i32` |
| `CLOCK::_GET_MINUTES_FROM_SECONDS` | `0x07AE058BDDD392EC` | `0x03CD2540` | `0x05DAD680` | **live** | (`+0x00` i32 `timestamp`) -> `i32` |
| `CLOCK::_GET_HOURS_FROM_SECONDS` | `0xBF3452B158BC08F6` | `0x03CD21B0` | `0x0208DC40` | **live** | (`+0x00` i32 `timestamp`) -> `i32` |
| `CLOCK::_GET_DAY_OF_MONTH_FROM_SECONDS` | `0x8D85DF810E9C5634` | `0x03CD12E0` | `0x0208DC70` | **live** | (`+0x00` i32 `timestamp`) -> `i32` |
| `CLOCK::_GET_MONTH_FROM_SECONDS` | `0x352E720374F7BCBC` | `0x03CD25A0` | `0x03CE1E40` | **live** | (`+0x00` i32 `timestamp`) -> `i32` |
| `CLOCK::_GET_YEAR_FROM_SECONDS` | `0x4EEA37250E2A1346` | `0x03CD3660` | `0x03CE17A0` | **live** | (`+0x00` i32 `timestamp`) -> `i32` |
| `CLOCK::_SET_SECONDS_OF_SECONDS_SINCE_BASE_YEAR` | `0xAF864E5A1784B7A6` | `0x03CD8910` | `0x05DAD1A0` | **live** | (`+0x00` i32* `inOutTimestamp`, `+0x08` i32 `seconds`) -> `void` |
| `CLOCK::_SET_MINUTES_OF_SECONDS_SINCE_BASE_YEAR` | `0xB973BE8AF0D5B150` | `0x03CD77D0` | `0x05DAD2C0` | **live** | (`+0x00` i32* `inOutTimestamp`, `+0x08` i32 `minutes`) -> `void` |
| `CLOCK::_SET_HOURS_IN_SECONDS` | `0xCE7502732F028AF2` | `0x03CD7640` | `0x05DAD320` | **live** | (`+0x00` i32* `inOutTimestamp`, `+0x08` i32 `hours`) -> `void` |
| `CLOCK::_SET_DAY_OF_MONTH_IN_SECONDS` | `0xC3A458699A45079D` | `0x03CD6B60` | `0x05DAD380` | **live** | (`+0x00` i32* `inOutTimestamp`, `+0x08` i32 `day`) -> `void` |
| `CLOCK::_SET_MONTH_OF_SECONDS_SINCE_BASE_YEAR` | `0x7C6034E238A3B554` | `0x03CD7820` | `0x05DAD270` | **live** | (`+0x00` i32* `inOutTimestamp`, `+0x08` i32 `month`) -> `void` |
| `CLOCK::_SET_YEAR_OF_SECONDS_SINCE_BASE_YEAR` | `0x323021395B59566A` | `0x03CD8D00` | `0x05DAD110` | **live** | (`+0x00` i32* `inOutTimestamp`, `+0x08` i32 `year`) -> `void` |
| `CLOCK::_TRANSLATE_SECONDS_SINCE_BASE_YEAR` | `0xB0C7B08B39252AA9` | `0x03CD96C0` | `0x013D9CB0` | **live** | (`+0x00` i32 `timestampSeconds`, `+0x08` i32* `outSeconds`, `+0x10` i32* `outMinutes`, `+0x18` i32* `outHours`, `+0x20` i32* `outDays`, `+0x28` i32* `outMonths`, `+0x30` i32* `outYears`) -> `void` |
| `CLOCK::_GET_DIFFERENCE_BETWEEN_TIMESTAMPS` | `0x96963E57B68D659A` | `0x03CD1760` | `0x013D9C70` | **live** | (`+0x00` i32 `timestampA`, `+0x08` i32 `timestampB`, `+0x10` i32* `outSeconds`, `+0x18` i32* `outMinutes`, `+0x20` i32* `outHours`, `+0x28` i32* `outDays`, `+0x30` i32* `outMonths`, `+0x38` i32* `outYears`) -> `void` |
| `CLOCK::_GET_DIFFERENCE_BETWEEN_NOW_AND_TIMESTAMP` | `0xB900CCD4D815908B` | `0x03CD1680` | `0x013D9C00` | **live** | (`+0x00` i32 `timestamp`, `+0x08` i32* `outSeconds`, `+0x10` i32* `outMinutes`, `+0x18` i32* `outHours`, `+0x20` i32* `outDays`, `+0x28` i32* `outMonths`, `+0x30` i32* `outYears`) -> `void` |
| `CLOCK::_GET_DIFFERENCE_BETWEEN_TIMES` | `0xCBC750F428797FB8` | `0x03CD16F0` | `0x03CE2C10` | **live** | (`+0x00` i32 `timeA`, `+0x08` i32 `timeB`, `+0x10` i32* `outTotalSeconds`, `+0x18` i32* `outTotalMinutes`, `+0x20` i32* `outTotalHours`, `+0x28` i32* `outTotalDays`, `+0x30` i32* `outTotalYears`) -> `void` |

---

## 3. Water, Ocean Waves & Flooding (`WATER::`, All 13 Natives)

### 3.1 Architecture & Breaking Changes vs GTA V

All 13 `WATER::` natives in `1.0.2.1` are **live** (zero stubs). Classic GTA V water modification and probe natives (`MODIFY_WATER`, `SET_DEEP_OCEAN_SCALER`, `GET_DEEP_OCEAN_SCALER`, `RESET_DEEP_OCEAN_SCALER`, `TEST_PROBE_AGAINST_WATER`, `TEST_PROBE_AGAINST_ALL_WATER`, `ADD_EXTRA_CALMING_QUAD`, `REMOVE_EXTRA_CALMING_QUAD`, `REMOVE_CURRENT_RISE`) are **all removed**.

| Address (VA) | RVA | Type | Verified Role & Bounds |
| :--- | :--- | :--- | :--- |
| `0x146DC9B90` | `0x06DC9B90` | `u32` | g_waterGridMode (default 1 = camera/player, 2 = entity, 4 = manual coords) |
| `0x146DC9B98` | `0x06DC9B98` | `f32` | g_calmedWaveHeightScaler (default 1.0f; written by SET_CALMED_WAVE_HEIGHT_SCALER when > 0.0f) |
| `0x14A4BC000` | `0x0A4BC000` | `ptr` | g_waterGridCentreEntity (_SET_WATER_GRID_CENTRE_ENTITY) |
| `0x14A922A90` | `0x0A922A90` | `vec4` | g_waterGridCentreCoords (_SET_WATER_GRID_CENTRE_COORDS) |
| `0x14A91D744` | `0x0A91D744` | `f32` | g_globalWaterHeightOffset (BSS 0.0f; unclamped global flood offset written by _SET_GLOBAL_WATER_HEIGHT_OFFSET) |
| `0x14A9228F0` | `0x0A9228F0` | `u8` | g_beaufortOverrideActive (0 when -1, 1 when 0..12) |
| `0x14A9228F1` | `0x0A9228F1` | `u8` | g_beaufortOverrideImmediate |
| `0x14A9228F4` | `0x0A9228F4` | `f32` | g_beaufortOverrideScale (0.0f..12.0f) |
| `0x14A4DC080` | `0x0A4DC080` | `CWaterEffectAreasMgr` | (_CLEAR_WATER_EFFECT_AREAS) |
| `0x14A4DC030` | `0x0A4DC030` | `ptr` | g_fishingHotspotsArray (stride 0x80, handle u32 at +0x74) |
| `0x14A4DC038` | `0x0A4DC038` | `u16` | g_fishingHotspotsCount |
| `0x147C820F0` | `0x07C820F0` | `u32` | g_fishingHotspotsNextHandle |

### 3.2 Verified `WATER::` Natives (All 13 Live)

| Native | Hash | Stub RVA | Impl RVA | Status | 1.0.2.1 Script Cell Layout & Return |
| :--- | :--- | :--- | :--- | :---: | :--- |
| `WATER::GET_WATER_HEIGHT` | `0xD77EC09603574DC0` | `0x04A879A0` | `0x04AA9E00` | **live** | (`+0x00..+0x0F` Vector3_packed_16B `pos`, `+0x10` f32* `outHeight`) -> `BOOL` |
| `WATER::GET_WATER_HEIGHT_NO_WAVES` | `0x5D9D3FC0230C96F5` | `0x04A87930` | `0x04AA9EF0` | **live** | (`+0x00..+0x0F` Vector3_packed_16B `pos`, `+0x10` f32* `outHeight`) -> `BOOL` |
| `WATER::TEST_VERTICAL_PROBE_AGAINST_ALL_WATER` | `0xE1CEBD1DD4CBAE05` | `0x04A95FC0` | `0x04A99AA0` | **live** | (`+0x00..+0x0F` Vector3_packed_16B `pos`, `+0x10` i32 `flags`, `+0x18` f32* `outHeight`) -> `u32` |
| `WATER::SET_CALMED_WAVE_HEIGHT_SCALER` | `0x72311B09CC69CACF` | `0x04A8E870` | `0x04AA3740` | **live** | (`+0x00` f32 `scaler`) -> `void` |
| `WATER::_OVERRIDE_OCEAN_BEAUFORT_SCALE` | `0x077EC09603F21411` | `0x04A8C360` | `0x04AA5B40` | **live** | (`+0x00` i32 `beaufortScale`, `+0x08` BOOL `bImmediate`) -> `void` |
| `WATER::_SET_GLOBAL_WATER_HEIGHT_OFFSET` | `0x0E6AB09603F21411` | `0x04A8FAF0` | `0x04AA1D90` | **live** | (`+0x00` f32 `heightOffset`) -> `void` |
| `WATER::_SET_WATER_GRID_CENTRE_COORDS` | `0x0FFFC09603F21411` | `0x04A952C0` | `0x04A9B290` | **live** | (`+0x00` vec2_packed_8B `coordsXY`) -> `void` |
| `WATER::_SET_WATER_GRID_CENTRE_ENTITY` | `0x0FFFD09603F21411` | `0x04A95320` | `0x04A9B250` | **live** | (`+0x00..+0x0F` Entity_16B `entity`) -> `void` |
| `WATER::_RESET_WATER_GRID_CENTRE` | `0x0FFFB09603F21411` | `0x04A8D9C0` | `0x04AA49E0` | **live** | (*(none)*) -> `void` |
| `WATER::_CLEAR_WATER_EFFECT_AREAS` | `0x0FFFA09603F21411` | `0x04A7FE50` | `0x04ABB670` | **live** | (*(none)*) -> `void` |
| `WATER::_ADD_FISHING_HOTSPOT` | `0x0DFE90FD03F21411` | `0x04A7E310` | `0x04ABE050` | **live** | (`+0x00..+0x37` struct_56B_7cells `hotspotDesc`) -> `u32` |
| `WATER::_REMOVE_FISHING_HOTSPOT` | `0x0DFE70EE03F21411` | `0x04A8CEF0` | `0x04AA53B0` | **live** | (`+0x00` u32 `hotspotHandle`) -> `void` |
| `WATER::_RESET_FISHING_HOTSPOTS` | `0x0E67C0FE03F21411` | `0x04A8D800` | `0x04AA4B40` | **live** | (*(none)*) -> `void` |

#### Notable Water & Ocean Behavior Details
- **Packed Vector ABI**: Passing 3 separate `f32` cells to `GET_WATER_HEIGHT`, `GET_WATER_HEIGHT_NO_WAVES`, or `TEST_VERTICAL_PROBE_AGAINST_ALL_WATER` will corrupt `outHeight`/`flags` — always pack `Vector3` into 2 consecutive 8-byte script cells (`+0x00..+0x0F`). `_SET_WATER_GRID_CENTRE_COORDS` packs `(f32 x, f32 y)` into a single 8-byte cell (`+0x00`).
- **Beaufort Scale Bounds**: `WATER::_OVERRIDE_OCEAN_BEAUFORT_SCALE` enforces `(u32)(scale + 1) <= 13` (`-1..12` inclusive). Pass `-1` to restore automatic weather-driven waves, or `0` (glassy calm) through `12` (hurricane-force swell).
- **Global Flooding**: `WATER::_SET_GLOBAL_WATER_HEIGHT_OFFSET(meters)` writes directly to `0x14A91D744` with zero clamping and is read across 11+ water physics and rendering functions.
