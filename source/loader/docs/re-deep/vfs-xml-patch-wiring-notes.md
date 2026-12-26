# Wiring `xml_patch_engine.hpp` into `vise-vfs`

Compile-ready plan for applying `vise.xml_patch.v1` documents onto stock meta/XML. The engine header does not exist yet. Add it as `plugins/vise-vfs/src/xml_patch_engine.hpp`. Do not link `vise::mod_package::detail::JsonReader`. That parser is a manifest detail. A patch file needs its own strict reader (objects, arrays, strings, numbers, bools, no comments, size cap 1 MiB) with the same UTF-8 rules the manifest reader already enforces.

The modder-facing schema, the nine ops, and the examples live in [xml-patching-guide.md](../xml-patching-guide.md). Paths the game actually names are in [rpf-tuning-catalog-1.0.2.1.md](rpf-tuning-catalog-1.0.2.1.md).

Verified against `plugins/vise-vfs/src/vfs_index.hpp`, `vfs_device_wrapper.hpp`, `fidevice_hook.cpp`, `plugin_entry.cpp`, and [rage9-fidevice-vfs-1.0.2.1.md](rage9-fidevice-vfs-1.0.2.1.md), then against `fiDeviceLocal`'s vtable at RVA `0x062FDAE0` in `game_scarlett_master.exe` `1.0.2.1`.

## 1. Slots for one stock read

`GetDevice` is already hooked. The thunk at RVA `0x00968480` jumps to `get_device_detour`. The unhooked body is `g_hook.original_body` at RVA `0x00968490`:

```cpp
using GetDeviceFn = FiDeviceObject* (*)(const char* filename, uint8_t read_only);
// fidevice_hook.cpp. read_only == 1 is the read-only open the game uses.
```

Call **`original_body(vfs_path, 1)`**. Never call the thunk. The thunk is the detour, and calling it from the detour recurses.

The device that comes back is the stock `fiPackfile` / `fiDeviceRelative` / local device. Use **that object's vtable** and pass **that object** as `this`. `LooseFileDevice` clones all 81 slots from `fiDeviceLocal` and overrides only the path-taking slots. `Read`, `Close`, `Size`, and `Size64` are inherited on the wrapper, but the wrapper is the wrong `this` for an archive path. `Open` on the wrapper rewrites the path to a loose file and never returns the archive bytes.

| Slot | Index | Byte offset | `vfs_index.hpp` | `fiDeviceLocal` RVA | Use on the stock device |
| :---: | :---: | :---: | :--- | :---: | :--- |
| `OpenEx` | 1 | `+0x008` | `kOpenEx` | `0x01B98040` | Do not call for the stock read. `Open` already fills share and flags. |
| `Open` | 4 | `+0x020` | `kOpen` | `0x0588C430` | First call. |
| `Read` | 12 | `+0x060` | `kRead` | `0x0314200` | Loop. |
| `Close` | 17 | `+0x088` | `kClose` | `0x028C8400` | Always, if `Open` returned a handle. |
| `CloseBulk` | 18 | `+0x090` | `kCloseBulk` | `0x028C8400` | Same function as `Close` on `fiDeviceLocal`. Do not use it for this read. |
| `Size` | 19 | `+0x098` | `kSize` | `0x0049290` | Fallback when `Size64` is 0 or above the cap. |
| `Size64` | 20 | `+0x0A0` | `kSize64` | `0x057E65E0` | Preferred length. |

`rage9-fidevice-vfs-1.0.2.1.md` lists `OpenEx` as slot 01 / `+0x008` and says slot 04 `Open` delegates through `[rax+0x08]`. The local `Open` at `0x0588C430` is exactly that:

```text
mov rax, [rcx]
mov r9d, 3
mov dword ptr [rsp+20h], 80h
call [rax+8]
```

So the live signature is:

```cpp
using OpenFn = uint64_t (*)(FiDeviceObject* self, const char* path, uint8_t read_only);
// Forwards to OpenEx(self, path, read_only, share = 3, flags = 0x80).
// Failure handle is ~uint64_t{0}, the same sentinel slot_open_ex returns
// and the Win32 INVALID_HANDLE_VALUE fiDeviceLocal::OpenEx uses.
```

`OpenEx` itself, from `vfs_device_wrapper.hpp`, is:

```cpp
using OpenExFn = uint64_t (*)(FiDeviceObject*, const char*, uint8_t read_only,
                              uint32_t share, uint32_t flags);
```

`Size` / `Size64` on `fiDeviceLocal` ignore any third argument (`xor r8d, r8d`) and seek the handle. `Size` calls slot 15 `Seek` at `+0x078` with origin 1 (current), then origin 2 (end), then origin 0 to restore. `Size64` does the same through slot 16 `Seek64` at `+0x080`. The end position is the return value (`eax` for `Size`, `rax` for `Size64`).

```cpp
using SizeFn   = uint32_t (*)(FiDeviceObject* self, uint64_t handle);
using Size64Fn = uint64_t (*)(FiDeviceObject* self, uint64_t handle);
```

`fiDeviceLocal::Read` at `0x0314200` is **not** the four-argument stub in `vfs_tests.cpp`. The test mock only proves the slot pointer is copied. The live function passes `r8` through as a 64-bit OVERLAPPED offset, `r9` as the buffer, and the fifth stack argument as the count. `ReadFile` failure with `GetLastError() == 6` returns `-1`. A zero count returns `0`. EOF (`0x26`) and invalid-parameter (`0x57`) return the bytes accumulated so far.

```cpp
using ReadFn = int32_t (*)(FiDeviceObject* self,
                           uint64_t handle,
                           uint64_t offset,
                           void* buffer,
                           int32_t count);
```

Every subclass shares this slot, so `fiPackfile::Read` takes the same five arguments. Pass an absolute offset and advance it by the positive byte count. Do not assume a cursor, and do not call slot 11 `ReadFull` (`kReadFull`, `+0x058`). That slot delegates back into `Open` / `Read`.

`fiDeviceLocal::Close` at `0x028C8400` moves the handle into `rcx` and calls `CloseHandle`. `cmp eax, 1; sbb eax, eax` means **0 on success and -1 on failure**. Call the stock device's own slot 17. A packfile handle is not a Win32 `HANDLE`.

```cpp
using CloseFn = int32_t (*)(FiDeviceObject* self, uint64_t handle);
```

Do not call these on the stock read:

| Slot | Why |
| :--- | :--- |
| 11 `ReadFull` | Re-enters `Open`. |
| 31 `GetFileSize` (`+0x0F8`) | Path-based. On the wrapper it is rewritten to the loose path. |
| 45 `GetAttributes` (`+0x168`) | What `GetDeviceImpl` probes. Not a byte read. |
| The thunk `0x00968480` | Re-enters `get_device_detour`. |

Cap a patched file at 32 MiB (`kMaxPatchBytes`). A `Size` / `Size64` of 0 or anything above the cap is a failed read, not an empty document.

```cpp
constexpr uint64_t kInvalidHandle = ~uint64_t{0};
constexpr uint64_t kMaxPatchBytes = 32ull * 1024ull * 1024ull;

struct Closer {
    FiDeviceObject* dev;
    CloseFn close;
    uint64_t handle;
    ~Closer() {
        if (handle != kInvalidHandle && close != nullptr) {
            (void)close(dev, handle);
        }
    }
};

// g_in_stock_read is already true here. See section 4.
FiDeviceObject* dev = original_body(vfs_path, 1);
if (dev == nullptr || dev->vtable == nullptr) {
    return fail;
}
auto open   = reinterpret_cast<OpenFn>(dev->vtable[fi_slot::kOpen]);
auto size64 = reinterpret_cast<Size64Fn>(dev->vtable[fi_slot::kSize64]);
auto size32 = reinterpret_cast<SizeFn>(dev->vtable[fi_slot::kSize]);
auto read   = reinterpret_cast<ReadFn>(dev->vtable[fi_slot::kRead]);
auto close  = reinterpret_cast<CloseFn>(dev->vtable[fi_slot::kClose]);
uint64_t handle = open(dev, vfs_path, 1);
Closer guard{dev, close, handle};
if (handle == kInvalidHandle || size64 == nullptr || read == nullptr) {
    return fail;
}
uint64_t nbytes = size64(dev, handle);
if (nbytes == 0 || nbytes > kMaxPatchBytes) {
    uint32_t narrow = size32 != nullptr ? size32(dev, handle) : 0;
    if (narrow == 0 || narrow > kMaxPatchBytes) {
        return fail;
    }
    nbytes = narrow;
}
std::vector<uint8_t> buf(static_cast<std::size_t>(nbytes));
uint64_t off = 0;
while (off < nbytes) {
    int32_t want = static_cast<int32_t>(std::min<uint64_t>(nbytes - off, 1ull << 20));
    int32_t got = read(dev, handle, off, buf.data() + off, want);
    if (got < 0) {
        return fail;
    }
    if (got == 0) {
        break;
    }
    off += static_cast<uint32_t>(got);
}
buf.resize(static_cast<std::size_t>(off));
```

If a Layer 1 loose file already overrides this virtual path, read **that file from disk** and use it as the base (`base=loose`). Do not `Open` it through `LooseFileDevice` while the detour is on the stack. `original_body` does not see loose overrides, which is what you want for `base=stock`. Log which base you used.

## 2. Where patches live, and where the cache goes

Two discovery roots, both relative to the runner directory unless `mods_dir` is absolute:

```text
<mods>/patches/<mod_name>/*.vpatch.json
<mods>/<mod_name>/patches/*.vpatch.json
```

`<mod_name>` is the directory name, lowercased with the same ASCII fold `vfs_index.hpp` already uses. Reject symlinks, `..`, and control characters, same as `VfsIndex::scan`. A file whose name does not end in `.vpatch.json` is ignored. Sort the directory walk by UTF-8 relative path before parsing so discovery itself is stable.

`VfsIndex::scan` currently skips only the top-level `stream` directory. Extend that skip, in the same place, with:

- top-level `.vise_cache`
- top-level `patches`
- any directory named `patches`
- any file ending in `.vpatch.json`

Otherwise `mods/patches/foo/bar.vpatch.json` becomes the fake mount `patches:/foo/bar.vpatch.json`, and `mods/mymod/patches/…` becomes `mymod:/patches/…`. Patch files are not Layer 1 overrides.

Cache files:

```text
<mods>/.vise_cache/<16 hex>.meta
```

The 16 hex digits are the low 64 bits of FNV-1a over the canonical vfs key (`normalize_vfs_path`) plus a second FNV-1a over the enabled patch bytes in apply order, printed as `%016llx`. One extension, `.meta`, for every target. The game opens the virtual path, then `fiDeviceLocal` opens the cache path. The cache extension is not the game's extension.

`kRageLocalMaxPathBytes` is **250** (`vfs_index.hpp`). `insert_override` rejects a local UTF-8 path longer than that. Build the absolute cache path, measure the UTF-8 size, and if it is over 250 do not publish it. Log the same warning `plugin_entry.cpp` already logs for `skipped_long_paths`:

```text
[vise-vfs] skipped 1 file(s) exceeding RAGE local path limit (250 bytes)
```

Write to `<hash>.meta.tmp` in the same directory, flush, then replace. A reader must never observe a half-written cache. After the replace, `insert_override(vfs_path, absolute_cache_utf8)`. That call also rejects `..` and control characters.

Priority, lowest first, so the later op wins:

1. `priority` ascending (missing means 0)
2. mod id, bytewise, lowercase
3. patch file relative path, bytewise
4. op index inside the file

`scale_attr` multiplies the value left by earlier ops, not the original stock value. Two ops on the same attribute are a conflict: the later one wins, and both values are kept for the log. `bitset_set` and `bitset_clear` on the same bit conflict the same way. A later op whose node was `remove_node`'d by an earlier op fails that op and is logged. It does not resurrect the node.

Disabled presets (`preset` present and the preset toggled off, or `"enabled": false`) drop out before the sort. The whole-file Layer 1 override, when one exists, is only the base document. Patches still apply. The published mapping is the cache, not the loose file.

Suggested `[vfs]` keys. `parse_config_text` ignores unknown keys today, so shipping the ini lines early is safe. Reading them is part of this work:

```ini
enable_xml_patches = true
log_patch_conflicts = true
```

`patches` always sits under `mods_dir`. `cache` always sits under `mods_dir/.vise_cache`. Do not add a second root that can escape the mods directory.

## 3. Text versus `RSC8` / `RBF0` / `PSIN`

Run this on the base bytes before any op. Skip a UTF-8 BOM `EF BB BF` and at most 64 bytes of space, tab, CR, or LF.

| First bytes | Class | What to do |
| :--- | :--- | :--- |
| `<?xml` or `<` | text | Apply ops. |
| `52 53 43 38` (`RSC8`, `u32` `0x38435352`) | resource | Do not patch. |
| `52 42 46 30` (`RBF0`, `u32` `0x30464252`) | RBF | Do not patch. |
| `50 53 49 4E` (`PSIN`, `u32` `0x4E495350`) | PSO | Do not patch. |
| `4E 49 53 50` (dword `0x5053494E`) | PSO, byte-swapped | Do not patch. |
| anything else | unknown binary | Do not patch. |

The three magics are the ones `game_scarlett_master.exe` compares. See the catalog. There is no `.ymt` path in the image. A `.ymt` the game does open is still one of these containers often enough that a text patch of it would hand the loader garbage.

On a binary hit, leave the virtual path stock (no `insert_override`), and log once per path:

```text
[vise-vfs] xml patch skipped common:/data/ai/PedMotionData: binary PSIN, text ops wait for parManager
```

Use the magic name you matched (`RSC8`, `RBF0`, `PSIN`, `PSIN-swapped`, `binary`). Do not print the file bytes. Phase 3 is a `parManager` reader. Until that exists the diagnostic is the whole feature for binary targets.

## 4. Re-entrancy, the title thread, and shutdown

`g_hook.admission` is a non-recursive `std::mutex`. `get_device_detour` holds it only long enough to copy `original_body` and bump `in_flight`, then drops it before calling `original`. Keep that order. Calling `original_body` while the lock is held deadlocks if `GetDeviceImpl` (mount lock `0x078F5ED0`, then `GetAttributes` at slot 45) re-enters the thunk.

`VfsIndex` uses `std::shared_mutex`. `has_override` takes a shared lock and releases it before returning. Do not call `scan` or `insert_override` on that same thread while the shared lock is still held.

```cpp
thread_local bool g_in_stock_read = false;
thread_local int g_get_device_depth = 0;

FiDeviceObject* get_device_detour(const char* filename, uint8_t read_only) {
    if (g_in_stock_read) {
        GetDeviceFn original = /* snapshot, or the body pointer published at install */;
        return original != nullptr ? original(filename, read_only) : nullptr;
    }
    // existing admission / in_flight / has_override path
}
```

The early-out must not take `admission` and must not look at the patch map. Set `g_in_stock_read` before `original_body`, and clear it after `Close`, including on every failure path (`thread_local` guard object).

One mutex per canonical vfs key protects materialization. Take it only when `g_in_stock_read` is false. The thread that wins the race reads stock bytes, writes the cache, then `insert_override`. Waiters block on that mutex, then see the override and return `LooseFileDevice` like any other Layer 1 hit. Missing the cache is not a reason to fall through to stock on the second thread.

If materialization fails, remember the failure for this content hash so the next open does not try again until a rescan. Return `original_body`'s device for that open so the game still loads. Log once.

Streaming threads may block for one capped read. They must not call `VfsIndex::scan`, walk `mods/`, or take `admission`.

Hot rescan stays on the title tick. `menu_on_rescan` only does `rescan_requested.store(true)`. `on_tick` already exchanges that flag and calls `index.scan`. After that scan:

1. Re-read `mods/patches` and `mods/<mod>/patches`.
2. Drop cache files whose content hash is no longer referenced. Do this only when `in_flight_count()` on the loose device is 0, so a live `Read` is not pointed at a deleted file. If a handle is still open, defer the delete to the next tick.
3. Clear the logged-conflict set and the negative cache.
4. Log one summary, then up to 32 conflict lines (same cap as `case_collisions`):

```text
[vise-vfs] patch scan: 4 file(s), 2 target(s), 1 conflict(s), 0 binary-skip(s)
[vise-vfs] patch conflict common:/data/ai/DefaultVehicleAiHandlingEntry attr fMass: 'grip' set '1400' then 'drift' set '1200' (winner drift)
```

`Extensions & Custom Menus` → `VISE VFS (mods/ & stream/)` is page id `vise_vfs` (`kMenuPageId`). Register one extra toggle per preset with the existing `register_toggle` on that page. The handler only stores an atomic, the same way `menu_on_toggle_enabled` does. The tick applies it.

Pause rows use ABI 1.5 `register_pause_entry` only when `query_capability("pause_menu")` reports the capability present and the function pointer is non-null. Descriptor size is `sizeof(vise_pause_entry_desc_v1)` (the 64-byte form). `flags` is `VISE_PAUSE_ENTRY_FLAG_NONE` so the row sits under VISE Plugins, not the top of Pause. Label is the preset label, 1..255 bytes (`VISE_PAUSE_ENTRY_MAX_LABEL_BYTES`), no control characters. `on_select` sets the same atomic the Extensions toggle uses and returns non-zero so the cloned Settings action does not run. It must not parse JSON, touch the archive, or call natives. The tick turns the preset on or off, drops that mod's ops, and invalidates the affected cache keys. Unregister the pause row and the menu toggle in `detach_vise_menu` / shutdown before the engine is freed.

Shutdown already restores the thunk, then waits on `in_flight` (100 × 1 ms) and `LooseFileDevice::unbind`. A materialize that started inside the detour holds `in_flight` until `Close` returns. Do not free the patch engine or unmap the cache while that count is non-zero. If the drain times out, `stop_runtime` already keeps the runtime alive. Leave `mods/.vise_cache` on disk across process exit. The next boot reuses a file whose hash still matches and deletes the rest on the first rescan.

Preset off, or `enabled = false`, removes that mod from the apply set and deletes its cache key on the next tick once no reader is in flight. It does not delete the author's `.vpatch.json`.
