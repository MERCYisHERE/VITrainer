# GTA VI `1.0.2.1` tuning-path catalog

ASCII paths named by `game_scarlett_master.exe` (`ImageBase 0x140000000`, `SizeOfImage 0x0B06D000`, `TimeDateStamp 0x6AF783D4`, file size `120,181,760`). Machine-readable list: [rpf-tuning-catalog-1.0.2.1.json](rpf-tuning-catalog-1.0.2.1.json).

No archive body was decoded. `common.rpf` and `data.rpf` contain **zero** plaintext `.meta`, `.xml`, `.ymt`, `.dat`, `.pso`, `common:/` or `platform:/` strings. The loose `data\` directory is 46 `.ttpf` files and nothing else.

## What the image actually stores

| Kind | meta | xml | ymt | dat | pso | stems |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: |
| Literal suffix | 5 | 3 | **0** | 3 | **0** | — |
| Format string ending in that suffix | 1 | 2 | 0 | 3 | 0 | — |
| Extensionless `common:/` or `platform:/` stem | — | — | — | — | — | 42 |
| `commoncrc:/` stem | — | — | — | — | — | 1 |

**60** entries total. Literal `.meta` + `.xml` + `.ymt` is **8**, and **0** of those are `.ymt`.

There is no literal `handling.meta`, `wanted.meta`, `carcols.meta`, `popcycle`, `timecycle`, or `dlcpacks` string. Tune files are addressed by `%sdata/tune/%s.meta` (file offset `0x06784A89`) and `%sdata/tune/%s.%s` (`0x0677BC27`). Platform files use `platform:/%s.%s` (`0x0677BC39`). A patch `target` has to be the virtual path `GetDevice` actually receives after those formats are filled in.

`common:/data/levels/%s/dlclist.xml` (`0x0677EB6C`) plus the literal region in `common:/data/levels/americas/fallback_heightmap.dat` is the concrete list `common:/data/levels/americas/dlclist.xml`. That is the same path [vfs-modding-guide.md](../vfs-modding-guide.md) already uses for Layer 1.

Suffix tokens in `.rdata`, not paths: `.XML` (`0x06786348`), `.PSO.META` (`0x067870C8`).

## Counts by domain

First match wins. Rules are in the JSON. `wanted_law` is empty because the image has no witness, dispatch, crime, police, law, or wanted path.

| Domain | Literal `.meta`/`.xml`/`.ymt` | All entries |
| :--- | ---: | ---: |
| `wanted_law` | 0 | 0 |
| `vehicles_handling` | 0 | 4 |
| `weapons_combat` | 0 | 1 |
| `peds_ai` | 0 | 13 |
| `world_weather` | 0 | 4 |
| `ui_phone_shops` | 2 | 11 |
| `other_meta` | 6 | 27 |

### Literal `.meta` / `.xml`

| Path | Domain | Offset |
| :--- | :--- | :--- |
| `common:/data/control/prompts.meta` | `ui_phone_shops` | `0x06784A03` |
| `commercedata.xml` | `ui_phone_shops` | `0x0677EBA2` |
| `common:/data/audio/speechevents.meta` | `other_meta` | `0x06784A25` |
| `common:/data/ModelTagMappings.meta` | `other_meta` | `0x06784A4A` |
| `common:/data/ModelTags.meta` | `other_meta` | `0x06784A6D` |
| `pso.meta` | `other_meta` | `0x06784A9D` |
| `config/waveslots2.xml` | `other_meta` | `0x0677EBB3` |
| `setup2.xml` | `other_meta` | `0x0677EBC9` |

`pso.meta` is a `.meta` filename. It is not a `.pso` file.

### Stems worth patching once you know the suffix

| Domain | Paths |
| :--- | :--- |
| `vehicles_handling` | `common:/data/ai/DefaultVehicleAiHandlingEntry`, `common:/data/ai/VehicleDrivingStyles`, `common:/data/ai/vehicleAI/ParkingSplineData`, `common:/data/garages` |
| `weapons_combat` | `common:/data/ai/weapons/fullbodyweaponanimcontrollerdata` |
| `peds_ai` | 12 `common:/data/ai/…` stems plus `common:/data/pedbreathingsettings` and `platform:/data/ai/conditionalanims` |
| `world_weather` | `platform:/data/heightmapStreaming`, `platform:/data/grassPivotPositionTables`, `platform:/data/fencePosingValues`, and `common:/data/levels/americas/fallback_heightmap.dat` |
| `ui_phone_shops` | `platform:/data/ui/loose/…` (map, gps, feeds, blips, color table, help, conditions) |

The full stem list, with file offsets, is the `entries` array in the JSON.

## RPF9

On disk the first four bytes are `39 46 50 52` (`9FPR`). As a little-endian dword that is `0x52504639`, fourcc **`RPF9`**. Checked archives: `common.rpf` (6,642,192), `data.rpf` (481,544,304), `script.rpf` (4,358,960), `anim.rpf`, `packs.rpf`, `levels.rpf`. All six start with the same magic.

This is not the 16-byte RPF7 header. `common.rpf`'s fourth dword is `0x00003A10`, not `OPEN` (`0x4E45504F`). `common.rpf` and `data.rpf` share the marker dwords `0x00047A00`, `0x00000150`, and `0x00090F02`. Do not read `0x9580` as an entry count. `fiPackfile` is the RPF9 device (`vtable RVA 0x062FD480`, slot 59 returns 9). See [rage9-fidevice-vfs-1.0.2.1.md](rage9-fidevice-vfs-1.0.2.1.md).

## Binary containers a `.ymt` may be

The image never stores a `.ymt` path, but it does test these headers. Text patching has to refuse them until a `parManager` reader exists. Details and the read-slot plan: [vfs-xml-patch-wiring-notes.md](vfs-xml-patch-wiring-notes.md).

| Magic | On-disk bytes | `u32` LE | Where |
| :--- | :--- | :--- | :--- |
| `RSC8` | `52 53 43 38` | `0x38435352` | immediate at `.text` RVA `0x01621B95` |
| `RBF0` | `52 42 46 30` | `0x30464252` | `cmp ecx, 0x30464252` at `.text` RVA `0x0135A290` |
| `PSIN` | `50 53 49 4E` | `0x4E495350` | compares at RVAs `0x009DF92F` and `0x04065972`; byte-swapped `0x5053494E` at `0x01621B9B` |
