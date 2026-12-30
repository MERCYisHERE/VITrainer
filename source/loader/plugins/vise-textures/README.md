# `vise-textures.asi` — Runtime Texture-Add Plugin

`vise-textures.asi` is VISE's first-party runtime texture-add plugin for offline single-player GTA VI (`1.0.2.1`). It loads `.dgtex` texture files from `<runner>/mods/textures/` and answers the game's DirectStorage texture-pool reads from memory, so a cloned prop or weapon model can draw its own base colour, normal and specular textures without editing or repacking any game file. It is the companion runtime for [`scripts/stream-texture`](../../scripts/stream-texture/stream_texture.py); see [Custom textures](../../docs/custom-textures.md) for the full modder workflow.

## Folder layout

| File | Purpose |
| :--- | :--- |
| `plugins/vise-textures.asi` | The plugin (built from `plugins/vise-textures/`). |
| `mods/textures/**/*.dgtex` | Texture add/replace files (scanned recursively at start-up, sorted by path). |

No `.ini` is required. Delete the `.dgtex` files to undo; the plugin never writes to the game folder.

## What it does

- Reads each `.dgtex` (DGTX v2) file: action (`replace` or `add`), 64-bit key, 16-byte stock record template, alignment, pool path and tiled BC data.
- Reads each target stock `.ttpf` pool's directory (`ETPF` header, records, keys and chunk table) from disk and validates it (RDS5/ETPF magic, counts, sorted keys, chunk table end word).
- Plans, per pool, the new `ETPF` header/records/keys and a longer chunk table mapping the added/replaced data past the end of the stock pool. Replaced textures keep their index positions; added keys are appended in ascending order and must sort after the pool's last key.
- After the game opens the pool file through DirectStorage, serves the `ETPF` header, records and keys, extends the game's pool record to the longer chunk table, and serves reads of the new texture data from memory.
- On the script tick, requests the base mip group for added keys and holds it until shutdown. The game can still stream higher detail in and out. Replacements retain their stock references.
- Does nothing if there are no `.dgtex` files, if the host has no matched game image (offline hosts), or if the image is not GTA VI `1.0.2.1` with the expected size and COFF timestamp.
- Reads stock pools from the running executable's folder, or from a `game` directory next to the runner. It does not guess a hardcoded install path.

## Logs (`vise.log`)

Lines are prefixed with `[vise-textures]`:

```text
vise-textures 0.1.0 loaded (GTA VI 1.0.2.1 / VISE)
game folder: C:\Vidya\game
textures folder: C:\Vidya\vodka\mods\textures (1 .dgtex file(s))
read 1 file(s), 0 MiB, in 0.0 s
data\ttdb\props\ttdb_props_1_3.ttpf:
  adding FFFAAF03D8994415 (texture 10843) from my_basecolor.dgtex: 45056 bytes at address 0x...
  pool ready: 0 replaced, 1 added, 45056 bytes of new data, chunk table 12 -> 15 words
applying 1 pool(s) of texture changes
watching DirectStorage from 1.4 s
swapped the chunk table of data\ttdb\props\ttdb_props_1_3.ttpf
served the keys of data\ttdb\props\ttdb_props_1_3.ttpf
base mips requested for 1 added texture(s) in data\ttdb\props\ttdb_props_1_3.ttpf
read FFFAAF03D8994415: bytes 0-4096 of its data
base mips loaded for 1 added texture(s) in data\ttdb\props\ttdb_props_1_3.ttpf
unloaded cleanly
```

The hooks go in while the files are read, so `watching DirectStorage` can come before `applying`. `held ...ttpf for 1.8 s until the texture files were read` means that the game opened a pool early and had to wait.

Common standby messages: `no matched game image from VISE; standby`, `standby: no .dgtex texture files in mods/textures`, `doing nothing: ...` (every file was skipped), `DirectStorage hook not active: ...` (the DirectStorage file/queue lookup failed; nothing was applied).

## How it works (zero static patching)

- **Build gate:** uses the VISE host `target_image` (ABI 1.2) for the image base, and checks build `1.0.2.1`, `SizeOfImage` `0x0B06D000` and COFF timestamp `0x6AF783D4`.
- **DirectStorage hooks:** resolves the game's DirectStorage factory from its import slot (`RVA 0x6793FB8`), creates a private queue through the factory, and replaces the factory's `OpenFile` vtable slot (4) and the queue `Enqueue` vtable slot (3) with the plugin's wrappers, restoring the originals on shutdown. The wrappers answer only reads belonging to planned pools and forward everything else to the originals.
- **Early start:** VISE calls `vise_plugin_start_early` to arm the import hook so the first `DStorageGetFactory` call installs the file and queue hooks. With `enable_plugin_watch` enabled, VISE skips early start. Only the 30-second hold can protect pools opened after normal hook installation, and earlier opens can be missed.
- **Start order:** the files are read on up to 8 threads, with the sizes from the folder listing, and the hooks go in before the reading is done. When the game opens a `.ttpf` pool before the plan is ready, its `OpenFile` call returns only once it is, after 30 s at the latest. Without this a pool index the game has already read stays the stock one for the whole session.
- **Pool record swap:** when the game first reads a pool's `ETPF` header, the plugin finds the game's per-pool record (the `[file object][address-space size][...][chunk table pointer][u32 count]` block in private memory), confirms it by sampling the table words it already knows, and points it at an allocated extended table. Allocated tables are kept for the process lifetime because game threads may still read the previous/new table during a swap.
- **Serving:** for matching requests the plugin rewrites the DirectStorage request into an in-memory source (`MEMORY` option, zlib flag cleared, offset 0, source size = offered bytes) and enqueues it on the game's own queue.

### Runners that read the pools themselves

Anachronic (`hustler_game.dll`) and Tequila's native version (`tequila_native.dll`) have file code of their own in place of the title's DirectStorage calls: it opens the `.ttpf` pools with `CreateFileW` and reads them with `ReadFile`, so there is no factory or queue to hook. When one of these modules is loaded, the plugin leaves DirectStorage alone and leads the module's imports of `CreateFileW`, `ReadFile` and `CloseHandle` through itself instead (`src/runner_files.cpp`; no other module's calls). A planned pool is then shown to the runner as one file (`src/pool_file_view.hpp`): the header with the longer chunk table, the changed directory, and the new data behind the stock end. Everything else comes from the stock file, and nothing in the game's memory is searched or swapped.

Added textures make the directory longer. It grows in its place: every stock pool has free bytes between the directory and its first chunk of pixels, 4 KB (168 textures) in the smallest. A pool whose additions don't fit is left alone, and `vise.log` says so. The log says `this runner reads the texture pools itself`, then `the runner opened ...; it sees N replaced and M added texture(s)` for each pool, and `the runner read new texture data` once.

### Base mip residency on 1.0.2.1

The pool loader at RVA `0x3BDD340` reads the 16-byte ETPF header, 16 bytes per record and 8 bytes per key. It advances past the length at header offset 12 without reading it. The layout builder at `0x51FB680` adds the high nibble of record byte 3 (base mips) to the low three bits of byte 4 (extra levels). The low 21 bits at offset 8 give the first 4 KiB page. The following packed size codes describe groups of pages. Relocation preserves those codes.

For example, interiors 3_3 key `0x24F99B4113561B3F` has six base mips and one extra. Mips 1–6 occupy the first 24,576 bytes, including the packed tail in page zero. Mip 0 occupies the next 65,536 bytes. A read of both pieces proves that the bytes reached the queue. The game can still evict them when the last reference goes away.

The distance calculation at `0x54F0E50` can select zero extra levels. The reference selector at `0x4DE7E10` distinguishes a tier-zero reference from an empty reference count (state 4). A cloned shader slot changes the key without adding that reference. Once the extended table is active and the game can resolve the new keys, the plugin uses the same tier-zero texture-set call as `0x4FCECB7`. This also requests a single-mip texture with no extra levels. The `base mips loaded` log comes from the game's set status check. Base groups for all additions consume texture memory for the lifetime of the set.

## Configuration and coexistence

- **With `texswap.asi`:** both plugins hook the same DirectStorage factory/queue slots for the same `.dgtex` (DGTX v2) files. Do not run `texswap.asi` and `vise-textures.asi` together; remove `plugins/texswap.asi` and move any existing `.dgtex` files into `mods/textures/` to switch.
- **Windows only:** the plugin builds for Windows x64; the unit tests also build on Linux.

## Build and tests

The plugin is built with the rest of VISE (`VISE_BUILD_PLUGINS=ON`; option `VISE_BUILD_TEXTURES_PLUGIN`, default `ON` on Windows):

```powershell
cmake --build build --config Release --target vise_textures_asi
ctest --test-dir build -C Release -R textures --output-on-failure
```

- `vise.offline.textures_unit` (`tests/texture_tests.cpp`): `.dgtex` validation, pool planning for add/replace, key ordering, alignment gaps, duplicate-key resolution, case-insensitive pool grouping, the size budget, and stock pool directory reading.
- `vise.offline.textures_runner_files` (`tests/runner_files_tests.cpp`): a stand-in `hustler_game.dll` opens a pool, reads its table and directory, and follows them to the replaced textures.
- `vise.offline.textures_plugin_smoke` (`tests/offline_smoke.cpp`): loads `vise-textures.asi` in the offline host and checks the standby, tick and clean-shutdown logs.
- `py -I scripts/test-stream-texture.py`: the Python tool (`scripts/stream-texture`).

## Limits

- GTA VI `1.0.2.1` only; the DirectStorage import RVA, vtable slots and request layout are build-specific.
- The in-game rendering pass is not covered by the offline tests; check `vise.log` for the lines above after installing texture files.
- Adding a texture changes a pool's index; replaced textures keep their index position. Only `.ttpf` pools opened through DirectStorage on the game's pool path are served, or by a runner that reads them itself (see above).
- At most 32 data pieces per file (matching the DGTX header); each piece must be a multiple of 4 KiB.
- At most 4096 `.dgtex` files, 1 GiB per file and 2 GiB in total. Files are read in path order; those that no longer fit are skipped, and `vise.log` shows `texture budget full: skipped ...` with the count and sizes. All loaded texture data stays in RAM while the game runs, and large sets take longer to read at start-up.
