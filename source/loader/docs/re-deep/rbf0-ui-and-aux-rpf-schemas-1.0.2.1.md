# GTA VI 1.0.2.1 RBF0 UI & Auxiliary RPF Schemas

Schema-only structural summary of all `RBF0` binary XML blobs in `data.rpf` (decoded with [`tools/rbf0_to_xml.py`](../../tools/rbf0_to_xml.py)) and the `PSIN` schema inventory across the auxiliary RPF9 archives (`packs.rpf`, `anim.rpf`, `script.rpf`, `audio.rpf`, `appdata0.rpf`). No game asset payloads or copyrighted strings are stored here; companion machine-readable index: [`rbf0-ui-and-aux-rpf-schemas-1.0.2.1.json`](rbf0-ui-and-aux-rpf-schemas-1.0.2.1.json).

---

## 1. `data.rpf` `RBF0` Binary XML Coverage

All **840 / 840** `RBF0` blobs in `data.rpf` decoded cleanly (`0` failures):

| Layout | Blobs | Notes |
|---|---:|---|
| `v1` (`0xFFFB` wide-scalar header) | 838 | 8-byte scalar operands (int64/double/wide fields) |
| `classic` (legacy RAGE 4-byte) | 2 | Standard 4-byte scalar operands |
| **Total** | **840** | **644 unique tag names** (`478` text, `151` element, `5` attr, `10` mixed) |

### Top Root Tags

| Root Tag | Blobs | Modding Surface |
|---|---:|---|
| `rage__fwuiPrefab` | 457 | UI prefabs (`LayoutParams`, `BindingSet`, `LinkRequests`, `MemberPath`, `Converter`, 411 polymorphic `Item` child tags) |
| `UIScreen` | 129 | Pause, phone, HUD, and store screen definitions (`MovieFileName`) |
| `CMovieSubtitleContainer` | 88 | Cutscene subtitle tracks (`TextBlockName`, `pCutsceneEventArgsList`, `pCutsceneEventList`, `fSubtitleDuration`, `m_cOptionalActor`) |
| `rage__fwuiFlowBlock` | 42 | UI screen flow state machines (`510` states across `58` state child tags) |
| `rage__fwuiAnimationNodeGraph` | 36 | UI timeline/tween graphs (`Root`, `CompletedRoot`, `Flags`, `TimerType`) |
| `uiFeedbackContext` | 26 | UI haptic/audio feedback bindings |
| `UIMovieView` | 23 | Embedded Flash/SWF movie view containers |
| `rage__fwuiSubscreenPrefab` | 14 | Nested subscreen prefab blocks |
| `rage__fwuiPanel` | 7 | Top-level UI panel definitions |
| `rage__fwuiGrid` | 6 | Grid layout definitions |

---

## 2. Auxiliary RPF9 Archive Scan (`packs`, `anim`, `script`, `audio`, `appdata0`)

| Archive | Size | `RBF0` | `PSIN` (`LSCH`) | `PSIN` (`PMAP`) | Unique Structs | Unique Members | Unique Enums | Notable Path Buckets |
|---|---:|---:|---:|---:|---:|---:|---:|---|
| `packs.rpf` | 4.80 GB | 0 | 305 | 1 | 2,116 | 4,083 | 385 | `export/data/vehicles`, `export/data/weapons`, `export/data/transport`, 227 opaque stems |
| `anim.rpf` | 4.41 GB | 1 | 13 | 2 | 216 | 1,543 | 63 | `anim/rig` (225), `anim/rigset` (187) |
| `script.rpf` | 4.36 MB | 0 | 701 | 0 | 4 | 19 | 1 | Script metadata descriptors |
| `audio.rpf` | 28.54 GB | 0 | 0 | 0 | 0 | 0 | 0 | Pure audio bank/stream containers (no XML/PSIN) |
| `appdata0.rpf` | 8.88 KB | 0 | 0 | 0 | 0 | 0 | 0 | Empty metadata container |

### `PSIN` Section Chains Observed
- **Local (`LSCH`) — 1,019 blobs:** `PSIN -> LSCH -> LENM -> LSNS -> LGID -> LRSC -> CHKS`
- **Portable (`PMAP`) — 3 blobs** (2 in `anim.rpf`, 1 in `packs.rpf`): `PSIN -> PMAP -> PSCH -> PSIG -> STDN -> STNS -> CHKS`

Both local `LSCH` and portable `PMAP`/`PSCH` blobs are supported natively by `vise-vfs` (`plugins/vise-vfs/src/psin_transcoder.hpp`) for runtime XML transcoding and layered `.vpatch.json` patching.
