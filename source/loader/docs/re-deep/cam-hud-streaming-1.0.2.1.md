# GTA VI `1.0.2.1` (`game_scarlett_master.exe`) — Camera, HUD / Blips / Waypoints & Model / World Streaming

> **License:** MIT  
> **Target Binary:** `game_scarlett_master.exe` (Xbox Series X|S `1.0.2.1`, `ImageBase = 0x140000000`, `SizeOfImage = 0x0B06D000`, `TimeDateStamp = 0x6AF783D4`)  
> **Machine-Readable Companion:** [`cam-hud-streaming-1.0.2.1.json`](./cam-hud-streaming-1.0.2.1.json)

## Executive Summary & Verification Standard

Every native signature, script cell layout, radian/degree rule, handle width, struct offset, hash, and streaming constraint in this document is **directly proven by x64 disassembly and `.rdata`/`.data` inspection of `game_scarlett_master.exe`** (100 natives audited across `CAMERA::`/`CAM::`, `MAP::`/`HUD::`, and `STREAMING::`). All native stubs acquire the global native mutex `0x14AAD44E0` (`0x00004B40` / `0x04D9DAB0`) and are live in retail `1.0.2.1`.

### Key Findings & Quick-Reference Table

| Subsystem | Hash / ID Width | Units / Layout | Critical `1.0.2.1` Breaking Changes vs GTA V |
| :--- | :--- | :--- | :--- |
| **Camera** (`CAMERA::`, `CAM::`) | **32-bit `JOAAT32`** for camera types & shakes; **4-byte `i32`** cam handles (`resType 0x12`) | **100% RADIANS** for all rotations/headings/pitches; **100% DEGREES** `[1.0..130.0]` for FOV; packed 16B `Vector3` | `CREATE_CAM*` removed -> `CAMERA::CREATE_CAMERA*` takes `u32` hash (NOT string); `DO_SCREEN_FADE_IN/OUT` removed -> `_INITIATE_SCREEN_FADE_OUT` / `_REVOKE_SCREEN_FADE_OUT`; `SET_CAM_COORD` (+4th `BOOL`) & `SET_CAM_ROT` (+5th `BOOL`) gained trailing dirty-flag cells |
| **HUD / Blips / Waypoints** (`MAP::`, `HUD::`) | **32-bit `JOAAT32`** for styles, sprites, modifiers, `COLOR_*`; **4-byte `i32`** blip handles (`resType 0x10`) | Packed 16B `Vector3` **EXCEPT** `HUD::_SET_NEW_WAYPOINT_AT_COORD` (**3 unpacked `f32` cells!**) | `GET_FIRST_BLIP_INFO_ID(8)` / `ADD_BLIP_FOR_COORD` / `SET_BLIP_COLOUR` / `DISPLAY_HUD` / `DISPLAY_RADAR` removed; use `MAP::IS_WAYPOINT_ACTIVE()` + `MAP::_GET_WAYPOINT_COORDS()`, `MAP::BLIP_ADD_FOR_COORDS(styleHash, pos)`, `MAP::_BLIP_OVERRIDE_COLOUR`, `MAP::_SET_SHOW_MINIMAP_OVERRIDE` |
| **Model & World Streaming** (`STREAMING::`) | **64-bit `MM3-64`** (`0x144F66DE0`, ns=5) for all models & IPLs (`resType 0x0F`) | **100% packed 16B `Vector3`** (2 script cells per vector) | Blocking `LOAD_SCENE` removed -> `LOAD_SCENE_START_SPHERE` + `IS_LOAD_SCENE_LOADED` + `LOAD_SCENE_STOP`; **`NEW_LOAD_SCENE_STOP` is misnamed upstream and does NOT stop the load scene!** PlayerSwitch (`0x051ED070`) blocks focus & load-scene calls |

---

## 1. Camera System (`CAMERA::` / `CAM::`)

Profile `1.0.2.1` exposes `134` `CAMERA::` and `4` `CAM::` natives in translation unit `0x03CCD000..0x03CDA900` (`0` unnamed handlers in the TU).

### 1.1 Radian vs Degree Audit (100% Binary-Proven)

1. **ALL rotations, headings, and pitches are in RADIANS** (`0` conversions by `180/pi` or `pi/180` anywhere in the getter or setter pipelines):
   - **`MatrixToEuler` (`0x01B4F1D0`)** — called by `GET_GAMEPLAY_CAM_ROT`, `GET_FINAL_RENDERED_CAM_ROT`, and `GET_CAM_ROT`: extracts Euler angles directly via `asinf`/`atan2f` in **radians**. Supports all 6 `rotOrder` values (`0..5`) via `.rdata` jump table `0x0675A71C` with a fast-path check for `rotOrder == 2` (`YXZ`). Passing `rotOrder > 5` returns `{0.0, 0.0, 0.0}`.
   - **`EulerToMatrix` (`0x01B3AEA0`)** — called by `SET_CAM_ROT`, `CREATE_CAMERA_WITH_PARAMS`, and `SET_CAM_PARAMS`: reduces angles via Cody-Waite `2/pi = 0.63661975f` (pure **radians**), dispatches all 6 `rotOrder` values (`0..5`) via `.rdata` jump table `0x06756A04` with a fast-path for `rotOrder == 0` (`XYZ`). Passing `rotOrder > 5` writes the identity 3x3 matrix.
   - **Gameplay heading & pitch natives** — `GET_GAMEPLAY_CAM_RELATIVE_HEADING` (`0x0422C810`) uses `atan2f` and wraps deltas to `[-pi, +pi]` (`±3.14159274f`, `±6.28318548f`); `GET_GAMEPLAY_CAM_RELATIVE_PITCH` (`0x0422C950` -> `0x052A1570`) uses `asinf` clamped to `[-pi/2, +pi/2]`; `_CAM_SET_GAMEPLAY_HEADING_AND_PITCH`, `_CAM_SET_GAMEPLAY_RELATIVE_HEADING_AND_PITCH`, `_CAM_SET_GAMEPLAY_WORLD_HEADING`, and `_CUT_GAMEPLAY_CAM_TO_RELATIVE_HEADING_AND_PITCH` all wrap inputs in radians (`0x01B43E50`, `0x01B43DB0`, `0x0422CE70`, `0x0422D010` -> `0x05454F10`).
2. **ALL FOV getters and setters are in DEGREES**:
   - `SET_CAM_FOV` (`0x05DAD420`) and `CamSetParamsCore` (`0x0322AE00` / `0x0322B23D`) clamp `fov` directly to **`[1.0, 130.0]` degrees** (`.rdata:0x05FC6ED8 = 1.0f`, `.rdata:0x0616C900 = 130.0f`) and store the scalar verbatim at `[cam + 0x70]`.
   - `GET_GAMEPLAY_CAM_FOV` (`[camGameplayDirector + 0x1D0]`), `GET_FINAL_RENDERED_CAM_FOV` (`.data:0x0A02CF90`), and `GET_CAM_FOV` (`[frame + 0x50]`) return the raw degree float.

### 1.2 Breaking ABI Changes vs GTA V

1. **String-based `CREATE_CAM` / `CREATE_CAM_WITH_PARAMS` are removed.** `CAMERA::CREATE_CAMERA` and `CAMERA::CREATE_CAMERA_WITH_PARAMS` take a **32-bit `JOAAT32` `camHash` (`u32`)** resolved via `camScriptDirector::CreateCamera` (`0x05A734C0`) -> `camFactoryLookup` (`0x01AB00B0`, RTTI `camBaseCamera = 0xFE12CE88`).
2. **New trailing dirty-flag `BOOL` cells on `SET_CAM_COORD` and `SET_CAM_ROT`:**
   - `CAMERA::SET_CAM_COORD` (`0x611B6219061182BE`) reads **4 cells (`0x20B`)**: `+0x00 i32 cam`, `+0x08..+0x17 Vector3_packed_16B pos`, `+0x18 BOOL bSetDirtyFlag` (sets `[cam + 0xC4] |= 0x04`).
   - `CAMERA::SET_CAM_ROT` (`0xF52878E69C20597E`) reads **5 cells (`0x28B`)**: `+0x00 i32 cam`, `+0x08..+0x17 Vector3_packed_16B rotRadians`, `+0x18 i32 rotOrder`, `+0x20 BOOL bSetDirtyFlag` (sets `[cam + 0xC4] |= 0x08`).
   - Always pass `false` (or `true` when forcing frame invalidation) in that trailing cell — omitting it reads stack garbage.
3. **Classic `DO_SCREEN_FADE_IN` / `DO_SCREEN_FADE_OUT` are removed.** Exhaustive xref scan of `FadeRequest` constructor `0x03CDEF00` (vtable `.rdata:0x06540C58`, manager `.data:0x0A9EC928`) proves there are **only two callers** in the entire binary: `CAMERA::_INITIATE_SCREEN_FADE_OUT` (8 cells, submits fade-out request keyed by `(scrThreadId, requestIdHash)`) and `CAMERA::_REVOKE_SCREEN_FADE_OUT` (3 cells, revokes matching request and fades back in).
4. **All camera shake natives take 32-bit `JOAAT32` `shakeHash` (`u32`), NOT strings:** `SHAKE_GAMEPLAY_CAM`, `SHAKE_CAM`, `CAM::SHAKE_CINEMATIC_CAM`, and `SHAKE_SCRIPT_GLOBAL` resolve `shakeHash` in `camMetadataMgr` (`0x14AB5D090`) via `0x011C5EA0`.
5. **Camera handles are 4-byte `i32`** (script resource type `0x12`, backed by `g_camPool` @ `0x149A631F0`), NOT 16-byte entity handles. World coordinates inside `camBaseCamera` frames use 32m tile-packed SIMD (`world = local + int16_tile * 32.0f`).

### 1.3 Engine Internals & Verified Camera Hashes

| Symbol / Structure | Address / Value | Notes |
| :--- | :--- | :--- |
| `g_camPool` | `0x149A631F0` | slot = handle >> 8; gen = handle & 0x7F; validated against pool[+0x28][slot] >> 24 and pool[+0x30] active mask (see DOES_CAM_EXIST @ 0x03CE3B70) |
| `camScriptDirector` / `camGameplayDirector` / `camCinematicDirector` | `0x04EE7630` / `0x05073C10` / `0x04E76200` | Singleton getter RVAs |
| `camResolveHandle` / `camSetParamsCore` | `0x05855030` / `0x0322AE00` | Resolves 4B `camHandle`; core params setter (clamps FOV `[1.0..130.0]`) |
| `g_finalRenderedCamPos` / `g_finalRenderedCamFov` | `0x14A02CF70` / `0x14A02CF90` | Tile-packed rendered pos & degree FOV |
| `g_fadeRequestMgr` / `FadeRequest::ctor` / vtable | `0x14A9EC928` / `0x03CDEF00` / `.rdata:0x06540C58` | Ref-counted screen fade queue |
| RTTI Hashes (`camBaseCamera` / `camScriptedCamera`) | `0xFE12CE88` / `0x38E933FA` | Checked by `CREATE_CAMERA*`, `SET_CAM_PARAMS`, `POINT_CAM_*`, `ATTACH_CAM_*`, `DETACH_CAM` |
| `camBaseCamera+0x20` | `+0x20` | m_Frame (3x3 basis +0x20..+0x4F, tile-packed pos +0x50, f32 fov +0x70) |
| `camBaseCamera+0xC4` | `+0xC4` | u8 dirty/override flags (bit 2 = 0x04 set by SET_CAM_COORD flag arg; bit 3 = 0x08 set by SET_CAM_ROT flag arg) |
| `camBaseCamera+0xD0` | `+0xD0` | m_PostEffectFrame (selected when byte[cam+0x29C] & 2 != 0) |
| `camBaseCamera+0x29C` | `+0x29C` | u8 flags (bit 1 = 0x02 selects +0xD0 frame instead of +0x20) |

#### Binary-Verified Camera Type & Shake Hashes (`JOAAT32`)

| Name | `JOAAT32` | Kind | Binary Proof |
| :--- | :--- | :--- | :--- |
| `DEFAULT_ANIMATED_CAMERA` | `0x397ED48C` | `camera_type` | .text:0x04A1DEAF cmp ebp, 0x397ED48C (camera playback/shake setup) |
| `DRUNK_SHAKE` | `0x38208C89` | `camera_shake` | .text:0x05CCB9D0 mov edx, 0x38208C89; call 0x141293BE0 (PSO initHashValue default) |
| `HAND_SHAKE` | `0xEC6AA82D` | `camera_shake` | .text:0x01D3D1C3 mov dword [rsi+0x38], 0xEC6AA82D & .text:0x05E58D30 PSO default |

### 1.4 Audited Camera Natives (`42` Natives)

| Native | Hash | Stub RVA | Impl RVA | Unit | Script Cell Layout & Return | Notes |
| :--- | :--- | :--- | :--- | :---: | :--- | :--- |
| `CAMERA::GET_GAMEPLAY_CAM_COORD` | `0xF467A691A6ACDFDF` | `0x03CD1E40` | `0x05DAD6B0` | — | (*(none)*) -> `Vector3_packed_16B` | Reads tile-packed pos at [camGameplayDirector+0x1B0], decodes local + tile*32.0f, writes 16B via vmovups. |
| `CAMERA::GET_GAMEPLAY_CAM_ROT` | `0xA7D6A859FDAD2D4A` | `0x03CD1FC0` | `0x03CE1FF0` | RADIANS | (`+0x00 i32 rotOrder (0..5; 2=YXZ fast-path)`) -> `Vector3_packed_16B` | Copies [camGameplayDirector+0x180..0x1BF] and calls MatrixToEuler (0x01B4F1D0). Zero deg scaling; returns radians. |
| `CAMERA::GET_GAMEPLAY_CAM_FOV` | `0x311391AF095691A5` | `0x03CD1EA0` | `0x03CE2080` | DEGREES | (*(none)*) -> `f32` | Reads f32 [camGameplayDirector+0x1D0] directly in degrees. |
| `CAMERA::GET_GAMEPLAY_CAM_RELATIVE_HEADING` | `0xFB7667553B540AC9` | `0x03CD1F00` | `0x0422C810` | RADIANS | (*(none)*) -> `f32` | Uses atan2f (.rdata:0x06794620) and wraps delta to [-pi, +pi] radians (±3.14159274, ±6.28318548). |
| `CAMERA::GET_GAMEPLAY_CAM_RELATIVE_PITCH` | `0x57FC07D866552144` | `0x03CD1F60` | `0x0422C950` | RADIANS | (*(none)*) -> `f32` | Uses asinf (0x05F40890) clamped to [-pi/2, +pi/2] and wraps via 0x052A1570 in radians. |
| `CAMERA::GET_FINAL_RENDERED_CAM_COORD` | `0x13D4BE90ACAD1FDA` | `0x03CD2F10` | `0x04F2B0E0` | — | (*(none)*) -> `Vector3_packed_16B` | Decodes global tile-packed pos at .data:0x0A02CF70 (local + tile*32.0f). |
| `CAMERA::GET_FINAL_RENDERED_CAM_ROT` | `0x7A22D9359FD97A42` | `0x03CD3090` | `0x03CE1A50` | RADIANS | (`+0x00 i32 rotOrder (0..5)`) -> `Vector3_packed_16B` | Fetches rendered matrix via 0x0520BD90 and calls MatrixToEuler (0x01B4F1D0). Returns radians. |
| `CAMERA::GET_FINAL_RENDERED_CAM_FOV` | `0xE1AF7095FB508868` | `0x03CD2FD0` | `0x053D3CD0` | DEGREES | (*(none)*) -> `f32` | Reads f32 .data:0x0A02CF90 directly in degrees. |
| `CAMERA::GET_CAM_COORD` | `0xD560FCBB94ED0EE3` | `0x03CD0B80` | `0x05854FD0` | — | (`+0x00 i32 camHandle`) -> `Vector3_packed_16B` | Resolves 4B camHandle via 0x05855030, decodes tile-packed pos at frame+0x30. |
| `CAMERA::GET_CAM_ROT` | `0xDAB18776640694A8` | `0x03CD0CA0` | `0x05DAD6F0` | RADIANS | (`+0x00 i32 camHandle`, `+0x08 i32 rotOrder (0..5)`) -> `Vector3_packed_16B` | Calls MatrixToEuler (0x01B4F1D0) on cam frame. Returns radians. |
| `CAMERA::GET_CAM_FOV` | `0xF594F09F7EFE2CD5` | `0x03CD0C40` | `0x03CE3160` | DEGREES | (`+0x00 i32 camHandle`) -> `f32` | Reads f32 [frame+0x50] (i.e. [cam+0x70] or [cam+0x120]) directly in degrees. |
| `CAMERA::CREATE_CAMERA` | `0x15B993B9A8320786` | `0x03CCFE80` | `0x05A73370` | — | (`+0x00 u32 camHash (JOAAT32, NOT string)`, `+0x08 BOOL bActivate`) -> `i32 camHandle (4B)` | Replaces GTA V CREATE_CAM. Calls camScriptDirector::CreateCamera(0x05A734C0) -> 0x01AB00B0(camHash, 0xFE12CE88='camBaseCamera') and registers script resource type 0x12. |
| `CAMERA::CREATE_CAMERA_WITH_PARAMS` | `0xD81D29F467466460` | `0x03CCFEE0` | `0x03CE9850` | rot=RADIANS, fov=DEGREES [1.0..130.0] | (`+0x00 u32 camHash (JOAAT32, NOT string)`, `+0x08..+0x17 Vector3_packed_16B pos`, `+0x18..+0x27 Vector3_packed_16B rotRadians`, `+0x28 f32 fovDegrees`, `+0x30 BOOL bActivate`, `+0x38 i32 rotOrder (0..5)`) -> `i32 camHandle (4B)` | 8 cells (0x40B). Calls 0x05A73370 then CamSetParamsCore (0x0322AE00), which passes rotRadians to EulerToMatrix (0x01B3AEA0) and clamps fov to [1.0, 130.0] degrees. |
| `CAMERA::DESTROY_CAM` | `0x2802AEBAB1981F49` | `0x03CD00E0` | `0x05DAD780` | — | (`+0x00 i32 camHandle`, `+0x08 BOOL bDestroyIfActiveOrAllThreads`) -> `void` | Destroys script resource type 0x12 (via GtaScriptHandler vtable+0xA8 or 0x00BD3130 if arg1!=0). |
| `CAMERA::DOES_CAM_EXIST` | `0x89B028FBEAC52BA8` | `0x03CD0250` | `0x03CE3B70` | — | (`+0x00 i32 camHandle`) -> `BOOL` | Validates 4B pool handle against g_camPool (.data:0x09A631F0). |
| `CAMERA::SET_CAM_ACTIVE` | `0x9EC7FF3778D6A435` | `0x03CD64A0` | `0x03CDEA40` | — | (`+0x00 i32 camHandle`, `+0x08 BOOL bActive`) -> `void` | Verifies script ownership via 0x01DD2290, then calls 0x05A73410 (activate) or 0x05A73450 (deactivate). |
| `CAMERA::SET_CAM_ACTIVE_WITH_INTERP` | `0x783E537074EA51D6` | `0x03CD6440` | `0x03CDEAA0` | — | (`+0x00 i32 camTo`, `+0x08 i32 camFrom`, `+0x10 i32 durationMs`, `+0x18 i32 easeLocation`, `+0x20 i32 easeRotation`) -> `void` | Activates camTo and interpolates from camFrom. |
| `CAMERA::RENDER_SCRIPT_CAMS` | `0x1B6BD1B0CCD7EE98` | `0x03CD5EE0` | `0x05B7EB50` | — | (`+0x00 BOOL bRender`, `+0x08 BOOL bEase`, `+0x10 i32 easeTimeMs`, `+0x18 BOOL bForceRelativeIfPaused`, `+0x20 BOOL bUseBlendOutStruct`, `+0x28 i32 renderingOptions`) -> `void` | 6 cells (0x30B). Stores renderingOptions at [camScriptDirector+0x2C4], dispatches director vtable+0x20 (enable), +0x28 (disable), or 0x0322ACB0 (disable with blend struct when +0x20!=0). |
| `CAMERA::STOP_RENDERING_SCRIPT_CAMS_USING_CATCH_UP` | `0x30F1AEAC73838008` | `0x03CD9430` | `0x03CDBFB0` | — | (`+0x00 BOOL bRenderIfPaused`, `+0x08 f32 distance`, `+0x10 i32 blendType`, `+0x18 BOOL bFlag`) -> `void` | Wraps 0x03CDBFD0 with extra blend fields zeroed. |
| `CAMERA::_STOP_RENDERING_SCRIPT_CAMS_USING_BLEND` | `0xEE35B42DB169C5D0` | `0x03CD93D0` | `0x03CDC0A0` | — | (`+0x00 BOOL bRenderIfPaused`, `+0x08 f32 distance`, `+0x10 i32 blendType`, `+0x18 i32 p3`, `+0x20 i32 p4`) -> `void` | Extended blend-out wrapper over 0x03CDBFD0. |
| `CAMERA::SET_CAM_COORD` | `0x611B6219061182BE` | `0x03CD6540` | `0x05DAD4B0` | — | (`+0x00 i32 camHandle`, `+0x08..+0x17 Vector3_packed_16B pos`, `+0x18 BOOL bSetDirtyFlag`) -> `void` | 4 cells (0x20B) — NEW trailing BOOL cell at +0x18 (sets [cam+0xC4] \|= 0x04). Packs pos into 32m tile format at [cam+0x50]. |
| `CAMERA::SET_CAM_ROT` | `0xF52878E69C20597E` | `0x03CD67E0` | `0x05BD74D0` | RADIANS | (`+0x00 i32 camHandle`, `+0x08..+0x17 Vector3_packed_16B rotRadians`, `+0x18 i32 rotOrder (0..5)`, `+0x20 BOOL bSetDirtyFlag`) -> `void` | 5 cells (0x28B) — NEW trailing BOOL cell at +0x20 (sets [cam+0xC4] \|= 0x08). Calls EulerToMatrix(0x01B3AEA0) in RADIANS, orthonormal-validates matrix (tol=0.01f, finite check), writes [cam+0x20..+0x4F]. |
| `CAMERA::SET_CAM_FOV` | `0x77262BD6D89991A6` | `0x03CD6640` | `0x05DAD420` | DEGREES [1.0..130.0] | (`+0x00 i32 camHandle`, `+0x08 f32 fovDegrees`) -> `void` | Clamps fov to [1.0, 130.0] degrees (.rdata:0x05FC6ED8 & 0x0616C900) and stores to [cam+0x70]. |
| `CAMERA::SET_CAM_PARAMS` | `0x47C2B2F55B844000` | `0x03CD6730` | `0x03CDE750` | rot=RADIANS, fov=DEGREES [1.0..130.0] | (`+0x00 i32 camHandle`, `+0x08..+0x17 Vector3_packed_16B pos`, `+0x18..+0x27 Vector3_packed_16B rotRadians`, `+0x28 f32 fovDegrees`, `+0x30 i32 durationMs`, `+0x38 i32 graphTypePos`, `+0x40 i32 graphTypeRot`, `+0x48 i32 rotOrder (0..5)`, `+0x50 BOOL bSetDirtyFlag`, `+0x58 BOOL bFlag2`) -> `void` | 12 cells (0x60B). Checks RTTI camScriptedCamera (0x38E933FA), invokes CamSetParamsCore (0x0322AE00). |
| `CAMERA::POINT_CAM_AT_COORD` | `0xE3C5BF3D6B74C6CB` | `0x03CD5500` | `0x03CE0260` | — | (`+0x00 i32 camHandle`, `+0x08..+0x17 Vector3_packed_16B targetPos`) -> `void` | 3 cells (0x18B). Packed 16B Vector3. Requires camScriptedCamera (0x38E933FA); calls 0x03227510. |
| `CAMERA::POINT_CAM_AT_ENTITY` | `0xF8B2C59E03D79819` | `0x03CD5560` | `0x03CE01A0` | — | (`+0x00 i32 camHandle`, `+0x08..+0x17 Entity_16B entity`, `+0x18..+0x27 Vector3_packed_16B offset`, `+0x28 BOOL bRelativeOffset`) -> `void` | 6 cells (0x30B). Resolves CPhysical via 0x00350170, checks camScriptedCamera (0x38E933FA). |
| `CAMERA::ATTACH_CAM_TO_ENTITY` | `0x904F5A6D023F2080` | `0x03CCD8E0` | `0x03CEAEE0` | — | (`+0x00 i32 camHandle`, `+0x08..+0x17 Entity_16B entity`, `+0x18..+0x27 Vector3_packed_16B offset`, `+0x28 BOOL bRelativeOffset`) -> `void` | 6 cells (0x30B). Resolves CPhysical via 0x00350170, checks camScriptedCamera (0x38E933FA). |
| `CAMERA::DETACH_CAM` | `0x14AA6AA9FA4BE224` | `0x03CD0130` | `0x03CE3BF0` | — | (`+0x00 i32 camHandle`) -> `void` | Checks camScriptedCamera (0x38E933FA) and calls vtable+0x50(cam, NULL). |
| `CAMERA::IS_SCREEN_FADED_IN` | `0x0430B50DC8065BD9` | `0x03CD48C0` | `0x04F61CE0` | — | (*(none)*) -> `BOOL` | Queries global screen fade state. |
| `CAMERA::IS_SCREEN_FADED_OUT` | `0x20D007B80AB8D37F` | `0x03CD4910` | `0x04F862F0` | — | (*(none)*) -> `BOOL` | Queries global screen fade state. |
| `CAMERA::IS_SCREEN_FADING_IN` | `0x005D10DBF313339C` | `0x03CD4960` | `0x0049BA50` | — | (*(none)*) -> `BOOL` | Queries global screen fade state (bit 2 of .data:0x098C1444). |
| `CAMERA::IS_SCREEN_FADING_OUT` | `0x184772FFFD0C6410` | `0x03CD49B0` | `0x0049BA20` | — | (*(none)*) -> `BOOL` | Queries global screen fade state. |
| `CAMERA::_INITIATE_SCREEN_FADE_OUT` | `0xF9D89F596FC8A650` | `0x03CD38F0` | `0x03CE15F0` | — | (`+0x00 u32 requestIdHash`, `+0x08 i32 durationMs`, `+0x10 i32 p2`, `+0x18 i32 p3`, `+0x20 i32 p4`, `+0x28 BOOL p5`, `+0x30 i32 p6`, `+0x38 i32 p7`) -> `void` | 8 cells (0x40B). Replaces DO_SCREEN_FADE_OUT. Constructs FadeRequest (0x03CDEF00, vtable 0x06540C58) and submits type=3 into .data:0x0A9EC928 via 0x01DC53D0 keyed by (scrThreadId, requestIdHash). |
| `CAMERA::_REVOKE_SCREEN_FADE_OUT` | `0x4CEEDCC24AA10604` | `0x03CD6350` | `0x03CDEE60` | — | (`+0x00 u32 requestIdHash`, `+0x08 i32 fadeInDurationMs`, `+0x10 i32 p2`) -> `void` | 3 cells (0x18B). Replaces DO_SCREEN_FADE_IN. Revokes matching (scrThreadId, requestIdHash) via 0x01DC5300. |
| `CAMERA::SHAKE_GAMEPLAY_CAM` | `0xAFADFAD6264CE4B9` | `0x03CD8DF0` | `0x03CDC5C0` | — | (`+0x00 u32 shakeHash (JOAAT32, NOT string)`, `+0x08 f32 amplitude`) -> `void` | Takes 32-bit JOAAT32 shakeHash (resolved in camMetadataMgr via 0x011C5EA0), NOT string. |
| `CAMERA::SHAKE_CAM` | `0x2FAF2B180658430A` | `0x03CD8D50` | `0x03CDC640` | — | (`+0x00 i32 camHandle`, `+0x08 u32 shakeHash (JOAAT32, NOT string)`, `+0x10 f32 amplitude`) -> `void` | Takes 32-bit JOAAT32 shakeHash via 0x0030A660 -> 0x011C5EA0. |
| `CAM::SHAKE_CINEMATIC_CAM` | `0x5C4C3EF3514BE106` | `0x03CD8DA0` | `0x03CDC600` | — | (`+0x00 u32 shakeHash (JOAAT32, NOT string)`, `+0x08 f32 amplitude`) -> `void` | Dispatches camCinematicDirector (0x04E76200) vtable+0x58 with u32 shakeHash. |
| `CAMERA::SHAKE_SCRIPT_GLOBAL` | `0x3AE90DD31506F196` | `0x03CD8E40` | `0x03CDC580` | — | (`+0x00 u32 shakeHash (JOAAT32, NOT string)`, `+0x08 f32 amplitude`) -> `void` | Calls 0x04166C40 on camScriptDirector with u32 shakeHash. |
| `CAMERA::_CAM_SET_GAMEPLAY_HEADING_AND_PITCH` | `0xE18B647351886512` | `0x03CCDB70` | `0x03CEABF0` | RADIANS | (`+0x00 f32 worldHeadingRad`, `+0x08 f32 worldPitchRad`, `+0x10 f32 interpScale`, `+0x18 BOOL bSkipReset`) -> `void` | Wraps worldHeadingRad to [-pi, +pi] in 0x01B43E50 and worldPitchRad to [-pi/2, +pi/2] in 0x01B43DB0 -> 0x05454F10. |
| `CAMERA::_CAM_SET_GAMEPLAY_RELATIVE_HEADING_AND_PITCH` | `0x9DE5429C2D9AB686` | `0x03CCDBD0` | `0x03CEABA0` | RADIANS | (`+0x00 f32 relHeadingRad`, `+0x08 f32 relPitchRad`, `+0x10 f32 interpScale`) -> `void` | Wraps relHeadingRad to [-pi, +pi] in 0x0422CE70 and relPitchRad in 0x0422D010 -> 0x05454F10. |
| `CAMERA::_CAM_SET_GAMEPLAY_WORLD_HEADING` | `0x224E1DBA852E7778` | `0x03CCDC30` | `0x03CEAB80` | RADIANS | (`+0x00 f32 worldHeadingRad`, `+0x08 f32 interpScale`, `+0x10 BOOL bFlag`) -> `void` | Calls 0x01B43E50 wrapping heading to [-pi, +pi] radians via fmodf (0x05F40820). |
| `CAMERA::_CUT_GAMEPLAY_CAM_TO_RELATIVE_HEADING_AND_PITCH` | `0x19A22EB794602C16` | `0x03CD0020` | `0x03CE3DB0` | RADIANS | (`+0x00 f32 relHeadingRad`, `+0x08 f32 relPitchRad`) -> `void` | Instant cut (interpScale=0.0f) via 0x0422CE20 & 0x0422CFC0 in radians. |

---

## 2. HUD, Waypoints & Blips (`MAP::` / `HUD::`)

Profile `1.0.2.1` splits radar/blip/waypoint functionality across `76` `MAP::` natives and `192` `HUD::` natives. The architecture descends directly from RDR2's hash-driven `CBlip` / `CHudColorMgr` model rather than GTA V's integer sprite/colour enum tables.

### 2.1 Waypoint Architecture, Blip Handle Width & ABI Traps

1. **Blip handles are 4-byte `i32` (NOT 16-byte entity handles):**
   - Blips are registered as script resource type **`0x10`** (tracked in `CBlip+0x140`, backed by `g_blipMgr` @ `0x14999ABD0` and `g_blipPool` @ `0x147BC6828`).
   - `MAP::REMOVE_BLIP` (`0xB8555AB50D3C3625` -> `0x05E53300`) dereferences an `i32*` pointer and clears **4 bytes** (`mov dword ptr [rsi], 0`). Passing a 16-byte handle buffer works only if the low 32 bits hold the blip ID, and only the low 4 bytes will be zeroed.
2. **Classic GTA V waypoint blip ID `8` and blip iterator natives DO NOT EXIST:**
   - `GET_FIRST_BLIP_INFO_ID`, `GET_NEXT_BLIP_INFO_ID`, `ADD_BLIP_FOR_COORD`, `SET_BLIP_COLOUR`, `SET_NEW_WAYPOINT`, `DISPLAY_HUD`, and `DISPLAY_RADAR` are all absent from `1.0.2.1`.
   - The active player waypoint is stored directly as a `CBlip*` at **`[g_waypointMgr + 0x08]`** (`g_waypointMgr` @ `0x1474FC268`, getter `0x00D8A760`), with a secondary active boolean at `+0x2E`.
   - Its blip style is **NOT** integer `8` — it is a dynamic `u32` `JOAAT32` hash loaded from RPF metadata into **`[g_minimapMgr + 0x118]`** (`g_minimapMgr` @ `0x1474FC260`, getter `0x05842DA0`).
   - Scripts query waypoints directly via **`MAP::IS_WAYPOINT_ACTIVE()`** and **`MAP::_GET_WAYPOINT_COORDS()`** (returns packed 16B `Vector3`, or `{0, 0, 0}` when inactive).
3. **CRITICAL ABI TRAP — `HUD::_SET_NEW_WAYPOINT_AT_COORD` takes UNPACKED floats:**
   - `HUD::_SET_NEW_WAYPOINT_AT_COORD` (`0x43D5F41AED047FF0`, stub `0x044C3730` -> `0x044EDDA0`) reads **4 cells (`0x20B`)**: `+0x00 f32 x`, `+0x08 f32 y`, `+0x10 f32 z`, `+0x18 u16/i32 flagsOrType`. Unlike nearly every other coordinate native in `1.0.2.1`, passing a packed 16-byte `Vector3` will corrupt `y` and `z`!
4. **Additional parameter changes vs GTA V / RDR2:**
   - `MAP::GET_BLIP_FROM_ENTITY` (`0x4292902F92D3BE57`) takes a **NEW 2nd argument** (`+0x10 i32 blipIndexOrFilter`) after the 16B `Entity`.
   - `MAP::SET_BLIP_SPRITE` (`0xF812ADA38B08B2CD`) takes a **NEW 3rd argument** (`+0x10 BOOL bUpdateLabelFromSprite`) after `(i32 blip, u32 spriteHash)`.
   - `MAP::_BLIP_OVERRIDE_COLOUR` (`0xB8122E322D15FD34`) replaces `SET_BLIP_COLOUR` with `(i32 blip, BOOL bEnable, u32 colorHash)`.
   - `MAP::_SET_SHOW_MINIMAP_OVERRIDE` (`0xA1EA197B49682366`) writes `[g_minimapMgr + 0x488]` and is the closest `1.0.2.1` replacement for `DISPLAY_RADAR`.
5. **Zero plain-text `eBlipSprite` / `eHudColour` `parEnumData` tables in retail `.rdata`:**
   - All blip styles, sprites, modifiers, and HUD colours are resolved by **32-bit `JOAAT32`** hashes loaded from RPF metadata into `g_blipMgr` and `g_hudColorMgr` (`0x1474F8AF0`, lookup `0x0047E790`).

### 2.2 Engine Singletons & Struct Layouts

| Singleton / Struct | Address / Offset | Binary-Verified Meaning |
| :--- | :--- | :--- |
| `g_waypointMgr` | `0x1474FC268` (getter `0x00D8A760`) | Player waypoint manager singleton |
| `g_waypointMgr+0x08` | `+0x08` | CBlip* m_pWaypointBlip (non-NULL when player waypoint active) |
| `g_waypointMgr+0x10` | `+0x10` | u32 m_targetEntityPoolHandle (0x1FFFF = none) |
| `g_waypointMgr+0x14` | `+0x14` | f32[2] m_waypointXY |
| `g_waypointMgr+0x24` | `+0x24` | u16 m_flagsOrParam |
| `g_waypointMgr+0x28` | `+0x28` | u32 m_state (2 = active) |
| `g_waypointMgr+0x2C` | `+0x2C` | bool m_bAttachedToEntity |
| `g_waypointMgr+0x2D` | `+0x2D` | bool m_bFlag |
| `g_waypointMgr+0x2E` | `+0x2E` | bool m_bSecondaryActiveFlag (ORed with m_pWaypointBlip!=NULL in IS_WAYPOINT_ACTIVE @ 0x00D8A770) |
| `g_waypointMgr+0x30` | `+0x30` | u32 m_extraHash |
| `g_minimapMgr` | `0x1474FC260` (getter `0x0178A960`) | Minimap / radar manager singleton |
| `g_minimapMgr+0x48` | `+0x48` | radarConfigArray (sorted by u32 JOAAT32 hash, stride 0x48; count u16 at +0x50) |
| `g_minimapMgr+0x118` | `+0x118` | u32 m_waypointBlipStyleHash (returned by 0x05842DA0; replaces GTA V integer sprite 8) |
| `g_minimapMgr+0x400` | `+0x400` | CBlip* m_pNorthBlip (created in 0x05845DB0 with BLIP_STYLE_NORTH = 0xA41C8E01) |
| `g_minimapMgr+0x488` | `+0x488` | bool m_bShowMinimapOverride (written by MAP::_SET_SHOW_MINIMAP_OVERRIDE @ 0x044ED850) |
| `g_minimapMgr+0x498` | `+0x498` | activeRadarConfigPtr (written by MAP::_SET_RADAR_CONFIG_TYPE @ 0x022DDD10) |
| `g_minimapMgr+0x4BC` | `+0x4BC` | i32 m_activeWaypointBlipId |
| `g_blipMgr` / `g_blipPool` | `0x14999ABD0` (getter `0x00C1A840`) / `0x147BC6828` | Blip registry & pool |
| `g_radarBlipCategories` | `0x149E24DC0` | Backing lists for `_GET_RADAR_BLIPS_BY_CATEGORY` (categories `[0, 1, 2, 3, 4, 5, 6, 12]`) |
| `CBlip+0x88` | `+0x88` | u32 m_styleIndexOrHash |
| `CBlip+0xB0` | `+0xB0` | CBlipLocation* (vtable +0x28 GetCoords, +0x60 SetCoords, +0x68 SetScale) |
| `CBlip+0x128` | `+0x128` | CBlipSpriteOverride* (16B, vtable .rdata:0x063161F0, u32 spriteHash at +0x08) |
| `CBlip+0x140` | `+0x140` | i32 m_blipHandle (4-byte script Blip ID) |
| `CBlip+0x149` | `+0x149` | u8 m_refCount (atomic lock inc) |
| `CBlip+0x14A` | `+0x14A` | u8 m_bPendingDelete |
| `CBlip+0x14B` | `+0x14B` | u8 m_bInitialized (1 = live) |
| `g_hudColorMgr` | `0x1474F8AF0` (getter `0x0047E780`, lookup `0x0047E790`) | JOAAT32 HUD colour table queried by `HUD::_GET_COLOR_FROM_NAME` |
| `g_uiStateSingleton` | `0x14AB73228` | `+0x3128` = `uiState` (`HUD::_SET_UI_STATE`), `+0x312C` = `uiStateColour` (`HUD::_SET_UI_STATE_COLOUR`) |

### 2.3 Binary-Verified Blip & HUD Colour Hashes (`JOAAT32`)

#### Cracked `COLOR_*` & `BLIP_*` Hashes

| Name | `JOAAT32` | Kind | Binary Proof |
| :--- | :--- | :--- | :--- |
| `COLOR_WHITE` | `0x41DD2EAF` | `hud_color` | Passed to HudColorMgr::GetColorByHash (0x0047E790) at 6+ sites incl. 0x0047E714, 0x0047EC0E, 0x022D780E |
| `COLOR_YELLOW` | `0x96085F9C` | `hud_color` | Passed to HudColorMgr::GetColorByHash (0x0047E790) at 0x029E1CBF |
| `COLOR_RED` | `0x333FC632` | `hud_color` | .rdata:0x0678800E null-terminated ASCII literal |
| `COLOR_MISSING` | `0x35CBECA0` | `hud_color` | .rdata:0x06787833 null-terminated ASCII literal |
| `BLIP_STYLE_DEBUG_PINK` | `0x9A7FB0BF` | `blip_style` | Passed to BlipMgr::CreateBlip (0x00C1C150) at 0x03B44BDF |
| `BLIP_STYLE_NORTH` | `0xA41C8E01` | `blip_style` | Passed to BlipMgr::CreateBlip (0x00C1C150) at 0x05845E00 (compass north blip at Y=+50000) |
| `BLIP_COMPASS_NORTH` | `0xE6BBF69D` | `blip_sprite` | Passed to Blip::SetSprite (0x00C1BA00) at 0x05845E69 (Y=+50000) |
| `BLIP_COMPASS_SOUTH` | `0xD2A0A319` | `blip_sprite` | Passed to Blip::SetSprite (0x00C1BA00) at 0x05845EBF (Y=-50000) |
| `BLIP_COMPASS_EAST` | `0xB1974EAE` | `blip_sprite` | Passed to Blip::SetSprite (0x00C1BA00) at 0x05845F15 (X=+50000) |
| `BLIP_COMPASS_WEST` | `0x490F931E` | `blip_sprite` | Passed to Blip::SetSprite (0x00C1BA00) at 0x05845F6B (X=-50000) |

#### Uncracked Binary-Verified Blip & HUD Colour Hashes

- **Uncracked Blip Hashes:**
  - `0xD9819535` (`blip_style`) — Compass cardinal blip style passed to BlipMgr::CreateBlip at 0x05845E54/EAA/F00/F56
  - `0x17A664B2` (`blip_modifier`) — Waypoint blip modifier returned by 0x00C1AC70 (added on waypoint clear @ 0x022ADBA4, removed on set @ 0x022E05B8)
- **Uncracked `HudColorMgr::GetColorByHash` (`0x0047E790`) Immediate Hashes (12):** `0x44FE1BC1` (`0x022C25D9`), `0x44FE1BCB` (`0x022C1BD9`), `0x4B6265B0` (`0x022B5B49`), `0x516FE802` (`0x022D9622`), `0x554EE802` (`0x022D9243`), `0x56E5E802` (`0x022D90AC`), `0x77D60027` (`0x022FD544`), `0x78DB921B` (`0x022B5B21`), `0xBE0021E5` (`0x0580B8DB`), `0xCC55E7E9` (`0x022B5AF2`), `0xD5FEC0A3` (`0x022B5B9A`), `0xF9A0E802` (`0x022DEDF3`)
- **`.rdata` Minimap / Blip Strings:** `"BLIP_SWAP"` (`0xA644C4BF` @ `.rdata:0x06787101`), `"blip_container"` (`0xE8F2FEE8` @ `.rdata:0x0677DCBC`), `"minimap"` (`0x3D88F3F5` @ `.rdata:0x0677E6DB`), `"minimap_v2"` (`0x07EB13B6` @ `.rdata:0x06789235`), `"minimap_hd_buildings"` (`0x83198B2A` @ `.rdata:0x0677BF82`), `"minimap_interior"` (`0xEFEEB6CE` @ `.rdata:0x0677D6CF`)

### 2.4 Audited HUD / Map / Blip / Waypoint Natives (`33` Natives)

| Native | Hash | Stub RVA | Impl RVA | Script Cell Layout & Return | Notes |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `MAP::IS_WAYPOINT_ACTIVE` | `0x3954A11BDFD4E440` | `0x044C0DE0` | `0x00D8A740` | (*(none)*) -> `BOOL` | Returns ([g_waypointMgr+0x08] != NULL) \|\| ([g_waypointMgr+0x2E] != 0) via 0x00D8A770. |
| `MAP::_GET_WAYPOINT_COORDS` | `0x3C0878C4D64CF2F8` | `0x044BE440` | `0x044F6450` | (*(none)*) -> `Vector3_packed_16B` | Direct waypoint coordinate getter (replaces GET_FIRST_BLIP_INFO_ID(8) + GET_BLIP_COORDS). Reads [g_waypointMgr+0x08]->+0xB0 via 0x022ADAB0 -> 0x022ADCA0; returns {0,0,0} when inactive. |
| `HUD::_SET_NEW_WAYPOINT_AT_COORD` | `0x43D5F41AED047FF0` | `0x044C3730` | `0x044EDDA0` | (`+0x00 f32 x (UNPACKED!)`, `+0x08 f32 y (UNPACKED!)`, `+0x10 f32 z (UNPACKED!)`, `+0x18 u16/i32 flagsOrType`) -> `void` | CRITICAL ABI TRAP: Takes 3 SEPARATE float cells (+0x00, +0x08, +0x10), NOT a packed 16B Vector3! Dispatches to player waypoint component (0x05542460) or fallback WaypointMgr::SetNewCoord (0x022E06E0). |
| `MAP::SET_WAYPOINT_OFF` | `0xFDF2CBC60573BE17` | `0x044C4050` | `0x036BFF20` | (*(none)*) -> `void` | Calls WaypointMgr::SetOff (0x022ADAA0 -> 0x022ADAF0) clearing player waypoint blip & GPS route. |
| `MAP::CLEAR_GPS_PLAYER_WAYPOINT` | `0xACE77ABDA781F87A` | `0x044BC820` | `0x044F85A0` | (*(none)*) -> `void` | Clears GPS route state via 0x05809FC0 -> 0x02396E60. |
| `MAP::_CLEAR_ACTIVE_WAYPOINTS` | `0x70FC2BB90F213B00` | `0x044FCF20` | `0x0451BC10` | (`+0x00 i32 mode (0 or 1)`) -> `void` | Calls 0x05A6DD20(obj, 1) for mode==0 or 0x05A6DEE0(obj) for mode==1 on player waypoint component (0x05542460). |
| `MAP::DOES_BLIP_EXIST` | `0xBF7F4C4E327D05E8` | `0x044BDB20` | `0x020F47A0` | (`+0x00 i32 blipHandle (4B)`) -> `BOOL` | Checks script resource type 0x10 via 0x0548F2D0 AND BlipMgr::FindById (0x00C1A850). |
| `MAP::GET_BLIP_COORDS` | `0x684259FCDFE3CE68` | `0x044BE560` | `0x05E53670` | (`+0x00 i32 blipHandle (4B)`) -> `Vector3_packed_16B` | Resolves 4B blipHandle via 0x015446D0 and calls [blip+0xB0] vtable+0x28. |
| `MAP::GET_BLIP_FROM_ENTITY` | `0x4292902F92D3BE57` | `0x044CC350` | `0x044D1690` | (`+0x00..+0x0F Entity_16B entity`, `+0x10 i32 blipIndexOrFilter`) -> `i32 blipHandle (4B)` | 3 cells (0x18B). Resolves CEntity (0x007BA630) -> blip component (0x0074BA60 -> 0x00C83120), returns [blip+0x140]. |
| `MAP::_GET_RADAR_BLIPS_BY_CATEGORY` | `0x85C1827BF34DD7A0` | `0x044BF400` | `0x044F5130` | (`+0x00 u64* arrCat0`, `+0x08 u64* arrCat1`, `+0x10 u64* arrCat2`, `+0x18 u64* arrCat3`, `+0x20 u64* arrCat4`, `+0x28 u64* arrCat5`, `+0x30 u64* arrCat6`, `+0x38 u64* arrCat12`) -> `void` | 8 cells (0x40B). Populates 8 script arrays of 4B blip IDs from .data:0x09E24DC0 for radar categories {0,1,2,3,4,5,6,12}. |
| `MAP::BLIP_ADD_FOR_COORDS` | `0x09692FFDAAB262AC` | `0x044BBFE0` | `0x044F8F20` | (`+0x00 u32 styleHash (JOAAT32)`, `+0x08..+0x17 Vector3_packed_16B pos`) -> `i32 blipHandle (4B)` | 3 cells (0x18B). Replaces ADD_BLIP_FOR_COORD. Registers script resource type 0x10 and returns 4B blip handle. |
| `MAP::BLIP_ADD_FOR_ENTITY` | `0x2591839EDC08B3D0` | `0x044BC040` | `0x044F8DE0` | (`+0x00 u32 styleHash (JOAAT32)`, `+0x08..+0x17 Entity_16B entity`, `+0x18 i32 p2`, `+0x20 i32 p3`, `+0x28..+0x37 Vector3_packed_16B offset`, `+0x38 BOOL p5`) -> `i32 blipHandle (4B)` | 8 cells (0x40B). Resolves CEntity via 0x007BA630, attaches blip resource 0x10. |
| `MAP::BLIP_ADD_FOR_RADIUS` | `0x15C345EFBC2ED6F4` | `0x044BC1C0` | `0x044F8C50` | (`+0x00 u32 styleHash (JOAAT32)`, `+0x08..+0x17 Vector3_packed_16B pos`, `+0x18 f32 radius`, `+0x20 BOOL p3`) -> `i32 blipHandle (4B)` | 5 cells (0x28B). Allocates 0x50B radius blip location (vtable 0x066247C0) and registers resource type 0x10. |
| `MAP::REMOVE_BLIP` | `0xB8555AB50D3C3625` | `0x044C2080` | `0x05E53300` | (`+0x00 i32* blipHandlePtr (4B ptr)`) -> `void` | Reads 4B dword [rsi], removes script resource 0x10, and writes 4B dword [rsi] = 0. |
| `MAP::_REMOVE_BLIP_AND_LINKED_HANDLE` | `0xC1E34A625065B4E0` | `0x044C2030` | `0x044F1FF0` | (`+0x00 i32* blipHandlePtr`, `+0x08 i32* linkedResourcePtr (type 0x50)`) -> `void` | Calls REMOVE_BLIP (0x05E53300) and unregisters linked script resource type 0x50. |
| `MAP::_CLEAR_BLIP` | `0xD1E674FEFE46D735` | `0x044BCF00` | `0x044F7BF0` | (`+0x00 i32 blipHandle (4B)`) -> `BOOL` | Calls 0x02A57B80 on resolved CBlip*. |
| `MAP::SET_BLIP_SPRITE` | `0xF812ADA38B08B2CD` | `0x044C29C0` | `0x01544690` | (`+0x00 i32 blipHandle (4B)`, `+0x08 u32 spriteHash (JOAAT32)`, `+0x10 BOOL bUpdateLabelFromSprite`) -> `void` | 3 cells (0x18B). Stores u32 spriteHash into [blip+0x128]->+0x08 (via 0x00C1BA00 -> 0x013016E0 -> 0x013017A0 -> 0x01CC3750). |
| `MAP::SET_BLIP_COORDS` | `0x1DC2B631B0098B0A` | `0x044C28C0` | `0x044EF2D0` | (`+0x00 i32 blipHandle (4B)`, `+0x08..+0x17 Vector3_packed_16B pos`) -> `BOOL` | 3 cells (0x18B). Calls [blip+0xB0] vtable+0x60; returns BOOL. |
| `MAP::_BLIP_OVERRIDE_COLOUR` | `0xB8122E322D15FD34` | `0x044BC410` | `0x044F8A80` | (`+0x00 i32 blipHandle (4B)`, `+0x08 BOOL bEnable`, `+0x10 u32 colorHash (JOAAT32)`) -> `BOOL` | 3 cells (0x18B). Replaces SET_BLIP_COLOUR. Stores ((u64)colorHash << 32) \| 1 at [overrideEntry+0xA0] when bEnable!=0, else clears byte [overrideEntry+0xA0] = 0. |
| `MAP::BLIP_ADD_MODIFIER` | `0x40E921D099D2C9B5` | `0x044BC2F0` | `0x044F8BA0` | (`+0x00 i32 blipHandle (4B)`, `+0x08 u32 modifierHash (JOAAT32)`) -> `BOOL` | Applies a JOAAT32 blip modifier hash via 0x00C1BB10. |
| `MAP::BLIP_REMOVE_MODIFIER` | `0xC2873E904FA62842` | `0x044BC550` | `0x044F88B0` | (`+0x00 i32 blipHandle (4B)`, `+0x08 u32 modifierHash (0 = clear all)`) -> `BOOL` | Removes modifierHash via 0x017F70E0, or clears all modifiers via 0x05CDA4F0 when modifierHash==0. |
| `MAP::_BLIP_SET_STYLE` | `0x67B53D6E12269B48` | `0x044BC630` | `0x05AAC6F0` | (`+0x00 i32 blipHandle (4B)`, `+0x08 u32 styleHash (JOAAT32)`) -> `BOOL` | Updates blip style on script resource 0x10 via 0x01D1F440. |
| `MAP::_BLIP_ADD_STYLE` | `0x665C250F429D2678` | `0x044BC350` | `0x044F8B30` | (`+0x00 i32 blipHandle (4B)`, `+0x08 u32 styleHash (JOAAT32)`) -> `BOOL` | Applies styleHash if different from current style at [blip+0x88]. |
| `HUD::SET_BLIP_SCALE` | `0x84D05DA82C78BBE9` | `0x044BCE30` | `0x044F7DB0` | (`+0x00 i32 blipHandle (4B)`, `+0x08 f32 scale`) -> `BOOL` | Broadcasts scale into Vec2 and calls [blip+0xB0] vtable+0x68; returns BOOL. |
| `HUD::SET_BLIP_SCALE_2D` | `0xD46FFD61197283D9` | `0x044BCDD0` | `0x044F7E00` | (`+0x00 i32 blipHandle (4B)`, `+0x08 f32 scaleX`, `+0x10 f32 scaleY`) -> `BOOL` | Packs {scaleX, scaleY} and calls [blip+0xB0] vtable+0x68; returns BOOL. |
| `MAP::_SET_SHOW_MINIMAP_OVERRIDE` | `0xA1EA197B49682366` | `0x044C3CF0` | `0x044ED850` | (`+0x00 BOOL bShow`) -> `void` | Closest 1.0.2.1 replacement for DISPLAY_RADAR. Writes byte [g_minimapMgr + 0x488] = bShow. |
| `MAP::_SET_RADAR_CONFIG_TYPE` | `0x6E0415B22141DB98` | `0x044C3B40` | `0x044ED990` | (`+0x00 u32 configHash (JOAAT32)`) -> `void` | Binary-searches sorted radar config table at [g_minimapMgr+0x48] (stride 0x48) and stores pointer at [g_minimapMgr+0x498]. |
| `HUD::SET_RADAR_ZOOM` | `0x43ACC5F135472E82` | `0x044C3B90` | `0x044ED970` | (`+0x00 i32 zoomLevel`) -> `void` | Calls 0x022DDD80(g_minimapMgr, zoomLevel). |
| `HUD::SET_RADAR_ZOOM_TO_DISTANCE` | `0xF55FE44ED5868091` | `0x044C27D0` | `0x044EF330` | (`+0x00 f32 distance`) -> `void` | Calls 0x022DE0E0(g_minimapMgr, distance). |
| `HUD::GET_HUD_SCREEN_POSITION_FROM_WORLD_POSITION` | `0x710EF4BD4C637E9D` | `0x044BE7A0` | `0x01A4B760` | (`+0x00..+0x0F Vector3_packed_16B worldPos`, `+0x10 f32* outScreenX`, `+0x18 f32* outScreenY`) -> `i32 status (0=on-screen/clamped)` | 4 cells (0x20B). Projects packed 16B worldPos via 0x01A4B7B0 -> 0x020B5230, normalizes by viewport (.data:0x092D7924/28), clamps to [0.1, 0.9] if off-edge. |
| `HUD::_GET_COLOR_FROM_NAME` | `0x05064E36467E22D2` | `0x044BE620` | `0x044F62B0` | (`+0x00 u32 colorHash (JOAAT32)`, `+0x08 i32* outR`, `+0x10 i32* outG`, `+0x18 i32* outB`, `+0x20 i32* outA`) -> `void` | 5 cells (0x28B). Looks up colorHash in g_hudColorMgr (.data:0x074F8AF0) via 0x0047E790 and unpacks RGBA bytes. |
| `HUD::_SET_UI_STATE` | `0xBCE56FD471D1867C` | `0x04BF96A0` | `0x05F360A0` | (`+0x00 i32 state`) -> `void` | Writes dword [[.data:0x0AB73228] + 0x3128] = state. |
| `HUD::_SET_UI_STATE_COLOUR` | `0x971B9E922E84EFBD` | `0x04BF9650` | `0x04C02B10` | (`+0x00 u32 colorHash`) -> `void` | Writes dword [[.data:0x0AB73228] + 0x312C] = colorHash. |

---

## 3. Model & World Streaming (`STREAMING::`)

Profile `1.0.2.1` contains `120` `STREAMING::` natives. Every model streaming/classification native and every world-streaming/focus/load-scene native was disassembled end-to-end.

### 3.1 Hash Width, Packed `Vector3` & Critical Streaming Traps

1. **64-bit `MM3-64` (`0x144F66DE0`, ns=5) everywhere for models:** FULL 64-BIT MM3-64 (0x144F66DE0, ns=5) for EVERY model streaming and classification native. Passing a 32-bit JOAAT32 hash fails silently.
2. **100% packed 16-byte `Vector3` for all coordinate args:** ALL coordinate-taking STREAMING:: natives (REQUEST_COLLISION_AT_COORD, REQUEST_ADDITIONAL_COLLISION_AT_COORD, LOAD_SCENE_START, LOAD_SCENE_START_SPHERE, SET_FOCUS_POS_AND_VEL, SET_HD_AREA) take packed 16-byte Vector3 (2 script cells per vector), NOT 3 separate floats.
3. **Critical `1.0.2.1` behavioral proofs:**
   - Classic blocking STREAMING::LOAD_SCENE(x,y,z) DOES NOT EXIST. Use STREAMING::LOAD_SCENE_START_SPHERE(pos16B, radius, 0) + poll IS_LOAD_SCENE_LOADED() + finish with STREAMING::LOAD_SCENE_STOP().
   - CRITICAL UPSTREAM MISNAMING: STREAMING::NEW_LOAD_SCENE_STOP (0x0027EED4D15D9B32 @ 0x044608F0 -> 0x02761320) DOES NOT STOP THE LOAD SCENE! It only zeroes timer .data:0x09DD7DE0 when flag bit 0x08 matches owning scrThreadId. Always call STREAMING::LOAD_SCENE_STOP (0x63C1863CA574FEE6 -> 0x02761170)!
   - STREAMING::IS_MODEL_VALID (0x0445F9B0) and STREAMING::IS_MODEL_IN_CDIMAGE (0x044699E0) jump to the EXACT SAME implementation (0x0166AE10).
   - STREAMING::REQUEST_COLLISION_AT_COORD (0x04469E80) and STREAMING::REQUEST_ADDITIONAL_COLLISION_AT_COORD (0x0445C680) call the EXACT SAME implementation (0x0446BD00 -> 0x00C1B9E0).
   - LOAD_SCENE_START, LOAD_SCENE_START_SPHERE, SET_FOCUS_POS_AND_VEL, and SET_FOCUS_ENTITY all early-exit / fail when PlayerSwitch is active (0x051ED070() != 0).
   - Vehicle models (CBaseModelInfo+0x99 & 7 == 5) automatically trigger recursive REQUEST_MODEL / HAS_MODEL_LOADED / SET_MODEL_AS_NO_LONGER_NEEDED for linked sub-models via [modelInfo+0x3C8] (0x01B95ED0).

### 3.2 Streaming Engine Globals & `CBaseModelInfo` Offsets

| Symbol / Struct | Address / Offset | Binary-Verified Meaning |
| :--- | :--- | :--- |
| `CModelInfo::GetBaseModelInfoFromHashKey` / `FindCdImageIndex` | `0x000BF810` / `0x00E2A370` | 64-bit `MM3-64` lookup; invalid sentinel `0x3FFFFF (22-bit)`; script resource type `0x0F` |
| `CBaseModelInfo+0x52` | `+0x52` | u8 flags (bit 1 = 0x02 checked by _IS_THIS_MODEL_AN_OBJECT) |
| `CBaseModelInfo+0x5C` | `+0x5C` | u32 streamingIdx (used by HAS_MODEL_LOADED for non-ped/non-vehicle archetypes) |
| `CBaseModelInfo+0x60` | `+0x60` | u64 m_modelHash64 (MM3-64) |
| `CBaseModelInfo+0x99` | `+0x99` | u8 typeBits (val & 7: 5 = MI_TYPE_VEHICLE, 6 = MI_TYPE_PED) |
| `CBaseModelInfo+0x3C8` | `+0x3C8` | u16 linkedSubModelSlot (vehicles only; resolved via 0x01B95ED0) |
| `g_collisionRequest` | `0x149DF78F0` | `+0x00 bool m_bActive`, `+0x10 Vector3_16B m_pos` (written by both `REQUEST_COLLISION_AT_COORD` and `REQUEST_ADDITIONAL_COLLISION_AT_COORD`) |
| `g_loadScene` (`0x149DD7D40`) | `0x149DD7D40` | i32 m_priorityOrMode (2 = system/switch protected) |
| `g_loadScene` (`0x149DD7D44`) | `0x149DD7D44` | u32 m_flags (bit 3 = 0x08 enables NEW_LOAD_SCENE_STOP timer reset) |
| `g_loadScene` (`0x149DD7D48`) | `0x149DD7D48` | f32 m_radius |
| `g_loadScene` (`0x149DD7D4C`) | `0x149DD7D4C` | bool m_bHasScriptOwner |
| `g_loadScene` (`0x149DD7D4D`) | `0x149DD7D4D` | bool m_bActive (read by IS_LOAD_SCENE_ACTIVE @ 0x021DE620) |
| `g_loadScene` (`0x149DD7D50`) | `0x149DD7D50` | i32 m_state (2 = ready, checked by IS_LOAD_SCENE_LOADED @ 0x0002C860) |
| `g_loadScene` (`0x149DD7D54`) | `0x149DD7D54` | u32 m_ownerScrThreadId |
| `g_loadScene` (`0x149DD7D60`) | `0x149DD7D60` | Vector3_16B m_pos |
| `g_loadScene` (`0x149DD7D70`) | `0x149DD7D70` | Vector3_16B m_dir |
| `g_loadScene` (`0x149DD7D8C`) | `0x149DD7D8C` | bool m_bIsFrustum (1 = LOAD_SCENE_START, 0 = LOAD_SCENE_START_SPHERE) |
| `g_loadScene` (`0x149DD7DE0`) | `0x149DD7DE0` | u32 m_timerOrCounter (zeroed by NEW_LOAD_SCENE_STOP @ 0x02761320) |
| `g_streamingFocus` | `0x14AB56F20` | `+0x00` `focusMode` (`0`=none, `1`=entity, `2`=pos+vel), `+0x04` entity handle, `+0x10` `pos`, `+0x20` `vel` |
| `IsPlayerSwitchActive` guard | `0x051ED070` | Blocks `LOAD_SCENE_START*`, `SET_FOCUS_POS_AND_VEL`, and `SET_FOCUS_ENTITY` when non-zero |

### 3.3 Audited Streaming Natives (`25` Natives)

| Native | Hash | Stub RVA | Impl RVA | Status | Script Cell Layout & Return | Notes |
| :--- | :--- | :--- | :--- | :---: | :--- | :--- |
| `STREAMING::REQUEST_MODEL` | `0x9DB903CF05D701C5` | `0x04461060` | `0x019477F0` | `live` | (`+0x00 u64 modelHash64 (MM3-64)`) -> `void` | Calls 0x01947800(modelHash64, dl=0). Registers script resource 0x0F and recursively requests linked vehicle sub-models ([modelInfo+0x3C8]). |
| `STREAMING::_REQUEST_MODEL_ASYNC` | `0x8D3BF9249A7145EE` | `0x04461000` | `0x04481A50` | `live` | (`+0x00 u64 modelHash64 (MM3-64)`, `+0x08 u64 callbackOrHandle`, `+0x10 i32 scriptResourceId`) -> `u64 asyncHandle` | Calls 0x01947800(modelHash64, dl=1) and tracks pending async request in 64-bit hash map .data:0x09DD7D10/.data:0x09DD7D18. |
| `STREAMING::HAS_MODEL_LOADED` | `0x622A2E49ED7C4747` | `0x044695E0` | `0x01B95E00` | `live` | (`+0x00 u64 modelHash64 (MM3-64)`) -> `BOOL` | Dispatches by CBaseModelInfo+0x99 & 7: Ped(6) -> 0x04F16110; Vehicle(5) -> 0x04F16110 + recursive check on [modelInfo+0x3C8]; Object/Other -> 0x04F43730([+0x5C]) -> 0x0446CA50. |
| `STREAMING::SET_MODEL_AS_NO_LONGER_NEEDED` | `0xD742B065B5269106` | `0x04460770` | `0x04482280` | `live` | (`+0x00 u64 modelHash64 (MM3-64)`) -> `void` | Unregisters script resource 0x0F, recursively releases linked vehicle sub-model, and clears .data:0x09DD7D10 entry. |
| `STREAMING::IS_MODEL_VALID` | `0xF848F103C6D37271` | `0x0445F9B0` | `0x0166AE10` | `live` | (`+0x00 u64 modelHash64 (MM3-64)`) -> `BOOL` | Checks CModelInfo::GetBaseModelInfoFromHashKey (0x000BF810) != 0x3FFFFF, falling back to CD image index 0x00E2A370 != 0x3FFFFF. |
| `STREAMING::IS_MODEL_IN_CDIMAGE` | `0x8E930071290C4928` | `0x044699E0` | `0x0446C870` | `live_alias` | (`+0x00 u64 modelHash64 (MM3-64)`) -> `BOOL` | Tail-jumps directly to 0x0166AE10 — byte-for-byte identical behavior to IS_MODEL_VALID. |
| `STREAMING::IS_MODEL_A_VEHICLE` | `0xD21824F5CAB09D98` | `0x04460540` | `0x05E523C0` | `live` | (`+0x00 u64 modelHash64 (MM3-64)`) -> `BOOL` | Returns (byte[modelInfo+0x99] & 7) == 5. |
| `STREAMING::IS_MODEL_A_PED` | `0x292E82253C0F6216` | `0x044604E0` | `0x020F31C0` | `live` | (`+0x00 u64 modelHash64 (MM3-64)`) -> `BOOL` | Returns (byte[modelInfo+0x99] & 7) == 6. |
| `STREAMING::_IS_THIS_MODEL_AN_OBJECT` | `0xF3059961D8B11E46` | `0x044605A0` | `0x04482590` | `live` | (`+0x00 u64 modelHash64 (MM3-64)`) -> `BOOL` | Returns true if 0x00E2A370 != 0x3FFFFF OR (byte[modelInfo+0x52] & 2) != 0. |
| `STREAMING::REQUEST_COLLISION_AT_COORD` | `0x9D5FCC36F5C8DF0E` | `0x04469E80` | `0x0446BD00` | `live` | (`+0x00..+0x0F Vector3_packed_16B pos`) -> `void` | 2 cells (0x10B). Writes active=1 and pos to g_collisionRequest (.data:0x09DF78F0 / +0x10) via 0x00C1B9E0. |
| `STREAMING::REQUEST_ADDITIONAL_COLLISION_AT_COORD` | `0xAF2E76B07C5728E9` | `0x0445C680` | `0x0446BD00` | `live_alias` | (`+0x00..+0x0F Vector3_packed_16B pos`) -> `void` | 2 cells (0x10B). Calls exact same 0x0446BD00 -> 0x00C1B9E0 as REQUEST_COLLISION_AT_COORD. |
| `STREAMING::LOAD_SCENE_START` | `0x1C49648FC78528B6` | `0x044607C0` | `0x05BA9640` | `live` | (`+0x00..+0x0F Vector3_packed_16B pos`, `+0x10..+0x1F Vector3_packed_16B dir`, `+0x20 f32 radius`, `+0x28 i32 flags`) -> `BOOL` | 6 cells (0x30B). Frustum load scene (bIsFrustum=1). Blocked when 0x051ED070()!=0; binds owner scrThreadId via 0x04F61E80. |
| `STREAMING::LOAD_SCENE_START_SPHERE` | `0x40D0E830AEC0755A` | `0x04460840` | `0x04482200` | `live` | (`+0x00..+0x0F Vector3_packed_16B pos`, `+0x10 f32 radius`, `+0x18 i32 flags`) -> `BOOL` | 4 cells (0x20B). Spherical load scene (bIsFrustum=0, dir={0,0,0}). Blocked when 0x051ED070()!=0. Recommended for teleports. |
| `STREAMING::LOAD_SCENE_STOP` | `0x63C1863CA574FEE6` | `0x044608B0` | `0x044821E0` | `live` | (*(none)*) -> `void` | ACTUAL load-scene stop! Calls 0x02761170(0), unpinning interior/entities and clearing .data:0x09DD7D4D = 0. |
| `STREAMING::NEW_LOAD_SCENE_STOP` | `0x0027EED4D15D9B32` | `0x044608F0` | `0x044821C0` | `live_misnamed` | (*(none)*) -> `void` | MISNAMED UPSTREAM! Calls 0x02761320(scrThreadId): does NOT stop load scene, only zeroes .data:0x09DD7DE0 if flag 0x08 is set and thread matches! Use LOAD_SCENE_STOP instead. |
| `STREAMING::IS_LOAD_SCENE_ACTIVE` | `0x3888A0D530BA20AF` | `0x0445FA10` | `0x021DE620` | `live` | (*(none)*) -> `BOOL` | Reads byte [.data:0x09DD7D4D]. |
| `STREAMING::IS_LOAD_SCENE_LOADED` | `0xA3F8F868F6F608E4` | `0x0445FA60` | `0x056A2B50` | `live` | (*(none)*) -> `BOOL` | Via 0x0002C860: requires [.data:0x09DD7D4D]==1, [.data:0x09DD7D50]==2, and 0x04E23E40(&.data:0x07C260E0)==true. |
| `STREAMING::SET_FOCUS_POS_AND_VEL` | `0x99BABF1DDA091077` | `0x0446A220` | `0x0446B4C0` | `live` | (`+0x00..+0x0F Vector3_packed_16B pos`, `+0x10..+0x1F Vector3_packed_16B vel`) -> `void` | 4 cells (0x20B). Blocked if 0x051ED070()!=0; otherwise sets focusMode=2 (.data:0x0AB56F20) and writes pos/vel to +0x10/+0x20. |
| `STREAMING::SET_FOCUS_ENTITY` | `0x70B42CF66AA5122A` | `0x0446A1C0` | `0x0446B500` | `live` | (`+0x00..+0x0F Entity_16B entity`) -> `void` | 2 cells (0x10B). Blocked if 0x051ED070()!=0; sets focusMode=1 and writes entity pool handle to .data:0x0AB56F24. |
| `STREAMING::CLEAR_FOCUS` | `0x1B6C104179335083` | `0x0445C750` | `0x04487E50` | `live` | (*(none)*) -> `void` | Via 0x05885500: sets dword [.data:0x0AB56F20] = 0. |
| `STREAMING::_IS_FOCUS_SET` | `0x81BF65AC657CD72E` | `0x044698A0` | `0x0446C910` | `live` | (*(none)*) -> `BOOL` | Returns dword [.data:0x0AB56F20] != 0. |
| `STREAMING::_SETUP_STREAMING_FOCUS` | `0xF1D3C794F879B039` | `0x04A953E0` | `0x04A9B1B0` | `live` | (`+0x00..+0x0F Vector3_packed_16B pos`, `+0x10 u32 param`) -> `void` | 3 cells (0x18B). Appends secondary streaming focus entry into ring/array at .data:0x0AB5CCE0.. (.data:0x0AB56F20+0x5DD0). |
| `STREAMING::SET_HD_AREA` | `0x05CA34B247746FA5` | `0x04462210` | `0x0447F030` | `live` | (`+0x00..+0x0F Vector3_packed_16B pos`, `+0x10 f32 radius`) -> `void` | 3 cells (0x18B). Unpacks pos and calls 0x022033D0(x, y, z, radius). |
| `STREAMING::CLEAR_HD_AREA` | `0xB1AD8D7227C4DDBC` | `0x0445CE50` | `0x04487A50` | `live` | (*(none)*) -> `void` | Calls 0x02203430. |
| `STREAMING::SET_STREAMING` | `0xC3DA0D0CF636657D` | `0x044629E0` | `0x0447EB10` | `live` | (`+0x00 BOOL bEnable`) -> `void` | Dispatches event 0x457 via 0x056BE3E0 if [.data:0x0AAD4500]->+0x20 == 1. |

### 3.4 Binary-Verified Safe Teleport & Waypoint Streaming Sequence

Because classic blocking `STREAMING::LOAD_SCENE` and `HUD::GET_FIRST_BLIP_INFO_ID(8)` are removed in `1.0.2.1` — and because `NEW_LOAD_SCENE_STOP` does **not** actually stop the load scene — a safe teleport fiber must follow this exact sequence:

1. Ensure execution inside a live RAGE scrThread / script fiber (never a render thread) and verify !STREAMING::IS_PLAYER_SWITCH_IN_PROGRESS() (otherwise 0x051ED070 blocks focus & load-scene calls).
2. Freeze target entity (player ped or player vehicle) via ENTITY::FREEZE_ENTITY_POSITION(ent, true) so gravity does not drop the entity through unloaded terrain.
3. Set streaming focus at destination: STREAMING::SET_FOCUS_POS_AND_VEL(vec3(x,y,z), vec3(0,0,0)) and call STREAMING::REQUEST_COLLISION_AT_COORD(vec3(x,y,z)).
4. Start spherical load scene: STREAMING::LOAD_SCENE_START_SPHERE(vec3(x,y,z), 60.0, 0) (if it returns false because a prior load scene is active, call STREAMING::LOAD_SCENE_STOP() first and retry).
5. Yield frames (with a safety timeout, e.g. 150 frames / ~2.5s) polling STREAMING::IS_LOAD_SCENE_LOADED() and calling STREAMING::REQUEST_COLLISION_AT_COORD(vec3(x,y,z)) while waiting.
6. If target Z is unknown (e.g. from MAP::_GET_WAYPOINT_COORDS() where Z may be 0.0), probe ground Z once collision is loaded (or step probe Z from high altitude downward) before final placement.
7. Place entity at destination coordinates (ENTITY::SET_ENTITY_COORDS_NO_OFFSET / SET_ENTITY_COORDS).
8. Always clean up: call STREAMING::LOAD_SCENE_STOP() (NEVER NEW_LOAD_SCENE_STOP!), STREAMING::CLEAR_FOCUS(), and ENTITY::FREEZE_ENTITY_POSITION(ent, false).

#### Reference Pseudocode (Waypoint Teleport + Safe Streaming)

```lua
-- Must run inside a live RAGE scrThread / script fiber (never a render thread)
if MAP.IS_WAYPOINT_ACTIVE() and not STREAMING.IS_PLAYER_SWITCH_IN_PROGRESS() then
    local wp = MAP._GET_WAYPOINT_COORDS() -- packed 16B Vector3; Z may be 0.0
    local ent = get_player_or_vehicle_entity()

    ENTITY.FREEZE_ENTITY_POSITION(ent, true)
    STREAMING.SET_FOCUS_POS_AND_VEL(wp, vec3(0.0, 0.0, 0.0))
    STREAMING.REQUEST_COLLISION_AT_COORD(wp)

    if STREAMING.IS_LOAD_SCENE_ACTIVE() then
        STREAMING.LOAD_SCENE_STOP() -- NEVER NEW_LOAD_SCENE_STOP!
    end
    STREAMING.LOAD_SCENE_START_SPHERE(wp, 60.0, 0)

    for _ = 1, 150 do
        STREAMING.REQUEST_COLLISION_AT_COORD(wp)
        if STREAMING.IS_LOAD_SCENE_LOADED() then break end
        wait_frame()
    end

    -- Resolve ground Z once collision is streamed in, then place entity
    local targetPos = resolve_ground_z_or_fallback(wp)
    ENTITY.SET_ENTITY_COORDS_NO_OFFSET(ent, targetPos, false, false, false)

    STREAMING.LOAD_SCENE_STOP() -- Always stop with LOAD_SCENE_STOP (0x63C1863CA574FEE6)
    STREAMING.CLEAR_FOCUS()
    ENTITY.FREEZE_ENTITY_POSITION(ent, false)
end
```

#### Reference Pseudocode (Script Camera in `1.0.2.1` — Radians + Degree FOV + New Dirty Flags)

```lua
-- Note: rot is in RADIANS, fov is in DEGREES [1.0..130.0], camHash is 32-bit JOAAT32
local pos = CAMERA.GET_GAMEPLAY_CAM_COORD()
local rotRad = CAMERA.GET_GAMEPLAY_CAM_ROT(2) -- YXZ fast-path, RADIANS
local fovDeg = CAMERA.GET_GAMEPLAY_CAM_FOV()  -- DEGREES

-- Pass a valid 32-bit JOAAT32 camera metadata hash (e.g. 0x397ED48C = DEFAULT_ANIMATED_CAMERA,
-- or the scripted camera metadata hash loaded from RPF camera metadata)
local cam = CAMERA.CREATE_CAMERA_WITH_PARAMS(camHash, pos, rotRad, fovDeg, true, 2)
CAMERA.SET_CAM_COORD(cam, pos, false)         -- 4th cell (BOOL) required in 1.0.2.1!
CAMERA.SET_CAM_ROT(cam, rotRad, 2, false)     -- 5th cell (BOOL) required in 1.0.2.1!
CAMERA.RENDER_SCRIPT_CAMS(true, false, 0, true, false, 0)
```
