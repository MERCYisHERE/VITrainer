# GTA VI Xbox Series `1.0.2.1` - Vehicle Mod Shop UI

Static reverse engineering of the vehicle mod-shop catalog and the script natives a custom car-mod menu has to hook. Binary is `game_scarlett_master.exe` (image base `0x140000000`, `SizeOfImage` `0x0B06D000`, COFF timestamp `0x6AF783D4`, file size 120181760). Every address below is a title-image RVA (`VA = image base + RVA`) taken from one capstone pass over that file. Native hashes are 64-bit immediates, not RVAs.

This is the injection map for a custom shop. The read-only walker in `core/include/vise/vehicle_mod_shop.hpp` copies kit group A only. The natives below also walk a second array and, for slots, a third list.

`VEHICLE::SET_VEHICLE_MOD` and `VEHICLE::GET_NUM_VEHICLE_MODS` are not in this image. There is no ASCII or UTF-16 hit for those names, and the GTA V hash immediates `0x6AF0636DDEDCB6DD` and `0xE38E9162A2500646` do not occur. The same scan misses `GET_VEHICLE_MOD` (`0x772960298DA26FDB`), `GET_NUM_MOD_KITS` (`0x33F2E3FE70EAAE1D`), GTA V `SET_VEHICLE_MOD_KIT` (`0x1F2AA07F00B3217A`), `GET_VEHICLE_MOD_KIT` (`0x6325D1A044AE510D`), `TOGGLE_VEHICLE_MOD` (`0x2A1F4F37F95BAD08`), and `IS_TOGGLE_MOD_ON` (`0x84B233A8C8FC8AE7`). Shop counts come from the kit arrays and from `CVehicleModComponent+0x304`.

---

## 1. What `SET_VEHICLE_MOD_KIT` actually writes

`VEHICLE::SET_VEHICLE_MOD_KIT` hash `0x3A33F4F946FA55EE`. Stub `0x04A93DF0`, hash `movabs` at `0x04A93E37`, call impl at `0x04A93E21`. Impl `0x04A9CCF0`.

Args: 16-byte vehicle guid at `+0x00`, `i32` kit id at `+0x10`. The stub locks `g_VehicleScriptLock` (`0x0AAD44E0`) with `call 0x00004B40` and tail-jumps the unlock at `0x04D9DAB0`. That lock shape is shared by every vehicle stub in this note.

Impl resolves the guid with `0x00D35050`. A null vehicle returns at `0x04A9CD4F`. The kit id is then rejected unless it is `> 0` or exactly `-1`:

- `test esi, esi` / `setle cl`
- `cmp esi, -1` / `setne dl`
- `test cl, dl` / `jne 0x04A9CD4F`

So `0` and every negative id other than `-1` return without touching the component. The ECS handle is `u32 [vehicle+0x9C]`, passed to `CVehicleECS_C1E` (`0x04E68150`). A null component returns at `0x04A9CD4F`.

- kit id `-1` tail-jumps `0x03D46040`
- a positive kit id tail-jumps `0x03D45FF0`

`0x03D45FF0` loads `[modComp+0x298]`. If that pointer is null it returns. Otherwise it sign-extends `dl`, calls `0x04E76280(ptr, kitId)`, adds the `f32` at `0x05FC6F48`, and stores:

- `u8 [modComp+0x518]` = sign-extended kit id
- `f32 [modComp+0x51C]` = that sum

`0x04E76280` is `cmp edx, 3; ja zero; mov eax, [rcx+rdx*4+0x28]; ret`. Index `0..3` returns a dword from that object. Any other index returns 0. Ret `0x04E7628B`, zero ret `0x04E7628E`.

`0x03D46040` stores `0xFF` at `+0x518` and the IEEE-754 bits of `-1.0f` at `+0x51C`. It does not write anything else.

Neither core writes `u32 [modComp+0x2E0]`. That dword is already the fitted kit hash. Catalog walks load it and look it up. Hooking `SET_VEHICLE_MOD_KIT` does not insert shop rows, and it does not change which kit the enumerators walk.

---

## 2. Catalog globals

All of these qwords are past the file-backed `.data` (raw end `0x06E04E00`) and are zero on disk. xref counts are RIP-relative hits of `8B` / `8D` / `89` / `3B` / `39` across `.text`.

| Global | RVA | xrefs | Role |
| :--- | :--- | :--- | :--- |
| `g_ItemDatabaseBase` | `0x0AB83EC0` | 1879 | Added to a non-zero `u32` catalog delta. |
| `g_ModItemCatalog` | `0x0AB83EB8` | 74 | Shop item entries. Key is `u32` at `entry+0x20`. |
| `g_ModKitCatalog` | `0x0A922F20` | 45 | Kit entries. Key is the fitted hash at `modComp+0x2E0`. |
| `g_ModItemChassisCatalog` | `0x0A922F28` | 57 | Loaded by `0x04AA8370`. Not walked by the shop natives below. |
| `g_VehiclePresetCatalog` | `0x0A922F18` | 31 | Preset catalog. Entry layout not reviewed. |
| `g_PaintCatalog` | `0x0A922F70` | 23 | Paint catalog. Not a mod-slot key. |
| `g_ModSlotCatalog` | `0x093F35B8` | 10 | Slot hash to bit index for `modComp+0x3D0`. |
| `g_ModelSlotCatalog` | `0x0A922F48` | 6 | Separate from the mod-kit lists. |

`CItemCatalogIndex` fields the walks actually load:

| Offset | Type | Use |
| :--- | :--- | :--- |
| `+0x14` | `u32` | Entry count. |
| `+0x18` | `u32*` | Byte deltas. `entry = g_ItemDatabaseBase + delta` when delta is non-zero. |
| `+0x20` | `u8` | Sorted. Binary search only when this is `1`. |
| `+0x21` | `u8` | Dirty. Binary search only when this is not `1`. |

`+0x10` is declared as capacity by the VISE reader. None of the walks in this pass load it.

Search predicate, same at kit lookup, item lookup, slot lookup, and shop-type lookup: `cmp byte [cat+0x20], 1; jne linear; cmp byte [cat+0x21], 1; jne binary`. Linear walks `count << 2` bytes, stride 4. Binary search is the usual midpoint on the `u32` key at `entry+0x20`.

On a hit the entry is kept only when `byte [entry+0x19] == 1`. The key compare uses `cmovne` (a zero delta stays zero, and the next `cmp [ptr+0x20]` still executes). `TestOccupiedSlotBit` is the exception: both its linear site `0x03D45760` and its binary site `0x03D45799` are `cmove`, so a zero delta selects the zero register instead of `base+delta`.

The function at `0x04AAAF60` loads catalog global `0x0A922F30` and compares `qword [entry+0x20]`. That is a 64-bit key. It is not the mod-shop catalog. Category's own `ret` is `0x04AAAF5F`, the instruction before that function.

---

## 3. Kit, group, slot, item

Fitted kit hash is `u32 [modComp+0x2E0]`. `EnumModSlots` (`0x03816DB0`) and `_GET_MOD_KIT_ITEMS` (`0x04AB00A0`) both load `g_ModKitCatalog`, reject a zero hash, and search that `u32`.

`CModKitInfo` lists that those two functions touch:

| Offset | Type | Who reads it |
| :--- | :--- | :--- |
| `+0x19` | `u8` | Must be `1` or the kit is skipped. |
| `+0x20` | `u32` | Kit hash compared with `modComp+0x2E0`. |
| `+0x4C` | `u32` | Count of array A. |
| `+0x50` | `ptr*` | Array A. |
| `+0x5C` | `u32` | Count of array B. |
| `+0x60` | `ptr*` | Array B. |
| `+0x6C` | `u32` | Count of the direct list. Slot enumerator only. Dump ends before the store. |
| `+0x70` | `ptr*` | Direct list. Each element has a pointer at `+0x10`; `u32 [that+0x0C]` is passed to `0x00019DA0`. |

Array A is an array of groups in both functions.

`CModGroup` as used on array A:

| Offset | Type | Meaning |
| :--- | :--- | :--- |
| `+0x10` | `ptr` | Slot holder. `0x0073B020` is `lea rax, [rcx+0x10]; ret` (93 callers). Caller passes this pointer. |
| holder `+0x14` | `u32` | Slot-hash count. Read as `[accessor+4]`. |
| holder `+0x18` | `u32*` | Slot hashes. Read as `[accessor+8]`. |
| `+0x28` | atArray | Item list. `0x009672D0` is `lea rax, [rcx+0x28]; ret` (29 callers), called on the group. |
| `+0x2C` | `u32` | Item count (`[accessor+4]`). |
| `+0x30` | `CModItemInfo**` | Item pointers (`[accessor+8]`). |

Holder `+0x10` (capacity) is not loaded by `EnumModSlots`. Group `+0x28` (item capacity) is not loaded by `_GET_MOD_KIT_ITEMS`. The VISE header still names both as capacity.

`CModItemInfo`:

| Offset | Type | Meaning |
| :--- | :--- | :--- |
| `+0x10` | `ptr` | Meta. |
| `+0x19` | `u8` | Valid when `== 1`. Apply and the slot/category lookups require it. |
| `+0x20` | `u32` | Item hash published to script. |

Meta fields the shop natives load:

| Offset | Type | Meaning |
| :--- | :--- | :--- |
| `+0x0C` | `u32` | Slot hash. Passed through `0x00019DA0` before compares and before the direct-list read. |
| `+0x0D` | `u8` | Filter byte. `_GET_MOD_KIT_ITEMS` passes it to `0x00005970` and skips the item when `al == 0`. |
| `+0x18` | `u32` | Category. `_GET_VEHICLE_MOD_CATEGORY_FROM_ITEM` passes it through `0x00019DA0` and returns that dword. Miss returns `-1` (eax is seeded at `0x04AAAE9A`, `ret` `0x04AAAF5F`). |
| `+0x40` | byte bitset | Shop-type bits. `0x0036B6C0` is `lea rax, [rcx+0x40]; ret`. |

Array B is not the same shape in both natives.

- `EnumModSlots` walks `+0x5C/+0x60` with the same group pattern as A: `[element+0x10]` into `0x0073B020`, then append slot hashes.
- `_GET_MOD_KIT_ITEMS` walks `+0x5C/+0x60` as items: `[element+0x10]` then `byte [meta+0x0D]` through `0x00005970`. It does not call `0x009672D0` on B in the dumped range. It appends the element pointer, not a hash. The later copy of hashes into the `scrArray` is past the truncation at `0x04AB03C8`.

The direct list `+0x6C/+0x70` is entered by `EnumModSlots` at `0x03817095`. The dump stops at `0x038170CF`, after `mov ebp, [meta+0x0C]` and `call 0x00019DA0`, before the store. The fail epilogue is the jump target `0x0381717D`. That tail was not disassembled. Do not invent a third store site.

`observe_mod_kit` walks array A only. A menu built only on that ring misses array B and the direct list.

---

## 4. Component fields the shop reads

`CVehicleECS_C1E` (`0x04E68150`, 151 callers) returns the mod component. `and eax, 0x3E0000; cmp eax, 0x40000; jne null; and ecx, 0x1FFFF`. Index tables `0x0ABBDFE4`, `0x0ABBDFF0`, `0x0ABBE000`. A word of `0xFFFF` returns null. Record address is `base[rcx+0x1E0] + index * stride[rcx+0x1E8]`.

`GlobalECS_G40` (`0x04E681D0`, 48 callers) is a different getter. `bextr` immediate `0x511`, table `0x0ABBF3B0`, record stride `0x238`. `GetCurrentModItemInSlot` uses it. The component id is whatever those bytes select. It was not given a second name here.

`CVehicleModComponent` fields verified from the shop path:

| Offset | Type | Meaning |
| :--- | :--- | :--- |
| `+0x288` | list | Pending add. Used when the item hash is not already installed. Null list allocates from the pool global `0x092E1398` (`lock cmpxchg`, `lock inc [pool+0x10]`, store the object at `+0x288`). |
| `+0x290` | list | Pending remove. Scanned when the hash is already installed. Count at `[list+0x0C]`, pointers at `[list+0x10]`. |
| `+0x298` | `ptr` | Argument to `0x04E76280` from the kit-id core. |
| `+0x2E0` | `u32` | Fitted kit hash. Read by enumerators. Not written by `SET_VEHICLE_MOD_KIT`. |
| `+0x304` | `u32` | Installed count. This is the count a GTA V `GET_NUM_VEHICLE_MODS` caller would have wanted for "what is on the car". |
| `+0x308` | `CModItemInfo**` | Installed items. `0x03D1E9B0` walks `count` pointers and compares `u32 [item+0x20]`. |
| `+0x3D0` | `u32[34]` | Occupied-slot bitset. Index must be `<= 0x41F`. `shr edx, 5`, then `bt` on `[modComp+rdx*4+0x3D0]`. |
| `+0x518` | `u8` | Kit-id byte from `SET_VEHICLE_MOD_KIT`. Clear stores `0xFF`. |
| `+0x51C` | `f32` | Kit-id float from the same native. Clear stores `-1.0f`. |

`TestOccupiedSlotBit` (`0x03D45710`, `ret` `0x03D457D8`) searches `g_ModSlotCatalog`. The bit index is the catalog walk index left in `eax` (linear counter, or the binary-search midpoint). There is no separate ordinal field. Index `> 0x41F`, a miss, a null catalog, or a zero hash returns 0.

`_GET_VEHICLE_MOD_FLAG` impl `0x04AAAE20` resolves the vehicle, calls `0x04E68150`, and tail-jumps `0x03D45710` with the slot hash in `edx`. Null vehicle or null component returns 0 at `0x04AAAE72`.

---

## 5. Apply gate

`VEHICLE::_ADD_MOD_ITEM_TO_VEHICLE` hash `0xF8D9720AB9633C40`, `movabs` at `0x04A7E3D7`, stub `0x04A7E390`, impl `0x04ABE000`. The stub copies a 16-byte vehicle and `u32 [arg+0x10]`. It does not unpack a third BOOL.

Impl tail-jumps `ApplyVehicleModItem` at `0x03D1E490` (`e9` at `0x04ABE041`, so it is absent from the E8 caller count). Apply's E8 callers (7): `0x0121DF3A`, `0x02F7A6F8`, `0x03D2059B`, `0x03D45CE8`, `0x03D45E15`, `0x03D45E5D`, `0x04C332B0`.

Apply loads `g_ModItemCatalog`. Null catalog or hash `0` jumps to `0x03D1E55C` and returns at `0x03D1E55F`. A hit also returns there when `byte [entry+0x19] != 1`. A custom hash that is not a valid catalog row installs nothing.

The success tail is `0x03D1E560`. It calls `0x03D1E9B0(count@+0x304, items@+0x308, itemHash)`. Already installed: scan pending-remove `+0x290`. Not installed: queue on pending-add `+0x288`, allocating from `0x092E1398` if the list pointer is null, then `call 0x03812A30` at `0x03D1E6DE`. Do not hook that pool. The install hook is the entry at `0x03D1E490`.

`_REMOVE_MOD_ITEM_FROM_VEHICLE` hash `0xBAF45734DD937C4E`, `movabs` at `0x04A8CF87`, stub `0x04A8CF40`, impl `0x04AA5360`, core `0x03D1E200` (10 E8 callers, including `0x04ABBAE6`).

---

## 6. Script arrays

Two output shapes. Do not mix them.

`scrArray`, used by the item-page natives and by shop types:

| Offset | Meaning |
| :--- | :--- |
| `+0x08` | Count. |
| `+0x0C` | Capacity. Compared with count before a push. |
| `+0x10` | Stride. `0x03DE0440` clears `count * stride` bytes. |
| `+0x20` | Pointer passed as `r8` to `0x00AEB590` on grow. The first alloc passes the type object `0x0ABC4288` here. This is not the element buffer. |
| `+0x28` | Element bytes. `0x03DE0440` adds `0x28` and clears from there, then stores `0` to `+0x08`. |

`0x03DE0440` resets an existing array. It does not free it, and it does not write the caller's `scrArray*` slot. A later call with a non-null out pointer hits this reset and then refills.

Fresh alloc is `0x00AEB590` (372 callers) with `edx` = exact count (`0x2C` for shop types, the collected count for kit items, the result count for the slot page). After that alloc, count equals capacity once the publish loop finishes. The script-heap window check is `lea rdx, [rcx+0x1FFFFF]` against global `0x0ABCE178`, then `cmp rax, 0x1000000` against `0x0ABCE1E8`, and a mark byte in `0x0ABCE1F8`.

Push, when `count != capacity`, is `call 0x00E5EEE0(arr, &u32)` then `call 0x014A2360(outSlot, arr)`. When `count == capacity` the loop grows: capacity becomes `0x20` if count `< 0x20`, otherwise it doubles through `vaddss` and calls `0x00AEB590` again. Internal grow of the raw slot buffer uses `0x04D9C140` / `0x04D9C130` and `memcpy` `0x05F40560`.

Raw `atArray<u32>` used by `EnumModSlots` (`rdx` / `rsi`):

| Offset | Meaning |
| :--- | :--- |
| `+0x00` | Capacity. `cmp ecx, [rsi]`. |
| `+0x04` | Count. |
| `+0x08` | `u32*`. Store is `mov [rax+rcx*4], edx` at `0x03816F4F` (array A) and `0x03817049` (array B). |

Filter `scrArray` on `_GET_MOD_ITEMS_FOR_SLOT`: count `+0x08`, stride `+0x10`, `u32` elements at `+0x28` (`mov edx, [filter+index*stride+0x28]`).

---

## 7. Shop-page natives

Stub post-call addresses are the instruction after `call impl`, still inside the vehicle lock, with `rsi` still the native context. The out pointer is reloaded from `[rsi]`, not from a volatile register.

| Native | Hash (`movabs`) | Stub | Post-call | Impl | Impl end |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `_GET_MOD_ITEMS_FOR_SLOT` | `0x0E0FD900737C79F8` at `0x04A8447F` | `0x04A84430` | `0x04A8446E` | `0x04AB0790` | `ret 0x04AB0A16` |
| `_GET_MOD_ITEMS_IN_SLOT` | `0xE51D7285C47A12D1` at `0x04A844DB` | `0x04A84490` | `0x04A844CA` | `0x04AB0620` | `ret 0x04AB078B` |
| `_GET_MOD_SLOTS_FOR_VEHICLE` | `0x2E5604C482904422` at `0x04A84608` | `0x04A845C0` | `0x04A845F7` | `0x04AAFF30` | calls `0x03816DB0` at `0x04AAFF80` |
| `_GET_MOD_KIT_ITEMS` | `0x16622DEA083F0D14` at `0x04A845A2` | `0x04A84550` | `0x04A84587` | `0x04AB00A0` | truncated at `0x04AB03C8` |
| `_GET_SHOP_TYPES_FOR_MOD_ITEM` | `0xEDF4BCCE7422ED10` at `0x04A85CFD` | `0x04A85CC0` | `0x04A85CEC` | `0x04AACC20` | `ret 0x04AACE0F` |

`_GET_MOD_ITEMS_FOR_SLOT` args: vehicle 16 bytes, `u32` slot at `+0x10`, filter `scrArray*` at `+0x18`, out `scrArray**` at `+0x20`. It copies the filter, calls `0x03817A10` with immediate `0x32`, and publishes `u32 [item+0x20]` for each result. Result count is `[rsp+0x4C]`. Temp buffers are released with `0x04D9C130` before the `ret`. Unlock jmp is `0x04A84477`. One E8 caller, the stub at `0x04A84469`.

`_GET_MOD_ITEMS_IN_SLOT` args: vehicle 16 bytes, `u32` slot at `+0x10`, third qword at `+0x18`. Publishes raw `u32`s from a temp buffer through the same `0x00E5EEE0` / `0x014A2360` pair. Fresh alloc uses `edx` = that count (`0x04AB069A`). Unlock jmp `0x04A844D3`.

`_GET_MOD_SLOTS_FOR_VEHICLE` passes the out `atArray*` in `rdx` from `arg+0x10`. Unlock jmp `0x04A84600`. Core `ret` is not in the 220-insn dump.

`_GET_MOD_KIT_ITEMS` returns BOOL in `al`. The stub stores it at `0x04A8458B` (`movzx eax, al; mov [retSlot], rax`) before the unlock jmp `0x04A8459A`. The post-call hook is `0x04A84587`, which is before that store. Impl tail after the `scrArray` alloc at `0x04AB0386` was truncated.

`_GET_SHOP_TYPES_FOR_MOD_ITEM` takes `u32` item hash in `ecx` and `scrArray**` in `rdx`. Catalog miss or `valid != 1` jumps to `0x04AACE06` and returns without writing the array. On a hit it calls `0x0036B6C0`, resets a non-null out with `0x03DE0440`, or allocates with `edx = 0x2C` if the out pointer is null. It then tests bits `0..0x2B` (44 bits, `cmp eax, 0x2B; jl`) and pushes each set bit index as a `u32`. The next function, `0x04AACE10`, is a different routine. Unlock jmp `0x04A85CF5`.

`_GET_VEHICLE_MOD_ITEM_SLOT` hash `0xAC7E989CA0303B7A` at `0x04A86C82`. Stub `0x04A86C40` passes only `u32 [arg]` (not a vehicle) to `0x04AAADF0`, which calls core `0x03817BC0` (`ret 0x03817CA7`). Core writes the normalized `meta+0x0C` and returns 1, or returns 0. Impl returns `-1` when the core returns 0. Stub sign-extends with `cdqe`.

`_GET_CURRENT_MOD_ITEM_IN_SLOT` hash `0x5F92584040AFFA8B` at `0x04A827D0`, stub `0x04A82780`, impl `0x04AB35E0`, core `0x01244DC0` (`ret 0x01244E3D`, 17 callers). Core writes the installed item hash, or 0, for the requested slot.

`_GET_MOD_ITEMS_ON_VEHICLE` hash `0xA94B764BC661FD57` at `0x04A84538`, stub `0x04A844F0`, impl `0x04AB04A0`. Body not used for the hook list.

`_IS_MOD_INSTALLED` hash `0x2A3EF9B7C56C783A` at `0x04A890C1`, stub `0x04A89070`, impl `0x04AA8440`, core `0x03817CB0`.

`_GET_SHOP_VEHICLE_PRESETS` hash `0xF8E8A410C61F68B1` at `0x04A85DA8`, stub `0x04A85D60`. Impl `0x04AAC8C0` has two E8 callers: `0x04A85D92` and `0x04A85652`. Preset entry layout was not reviewed. The stub at `0x04A85D10` publishes `0xE9DBC6AEE3CA9477` at `0x04A85D4D`. Its body was not reviewed.

---

## 8. Hook points

Detour back to the post-call instruction so the stub still unlocks. `rsi` is the native context. `rdi` is the lock. Do not replace an out pointer with VISE memory. Do not call `0x00AEB590`, `0x04D9C140`, or `0x04D9C130` from the hook. `0x03DE0440` will zero a `scrArray` the next time the native runs, which is fine only if the bytes it clears belong to the game.

1. Per-slot shop page. Post-hook `_GET_MOD_ITEMS_FOR_SLOT` at `0x04A8446E` (`48 89 F9`, the `mov rcx, rdi` that starts the unlock). Impl `ret` `0x04AB0A16` is the other legal edge, before the stub stores nothing (this native has no BOOL store). Out `scrArray**` is `arg+0x20`. Append a custom item hash only when `dword [arr+8] < dword [arr+0xC]`, by calling `0x00E5EEE0(arr, &hash)` and `0x014A2360(outSlot, arr)`. A null out was allocated with `edx` = the stock result count, so after the loop that compare fails. Spare room exists when the script reuses an array whose capacity is larger than this call's count (`0x03DE0440` keeps capacity and zeros count), or when an earlier grow rounded up (under `0x20` the grow sets capacity to `0x20`; at or above `0x20` it doubles). If the compare fails, skip the hash for that call.

2. Same contract for `_GET_MOD_ITEMS_IN_SLOT` at `0x04A844CA`. Impl `ret` `0x04AB078B`.

3. Slot list. Post-hook `_GET_MOD_SLOTS_FOR_VEHICLE` at `0x04A845F7`. Out is the raw `atArray` at `arg+0x10`: capacity `+0`, count `+4`, `u32*` `+8`. If count `<` capacity, write the hash at `buf[count]` and increment count. If it is full, skip. Do not grow.

4. Kit item list. Post-hook `_GET_MOD_KIT_ITEMS` at `0x04A84587`, before the BOOL store. Same `scrArray` spare rule. The impl's hash copy is past `0x04AB03C8`, so the stub edge is the one that is fully located. `al` is the BOOL. Return to `0x04A84587` and let the stub write it.

5. Shop types. Post-hook `_GET_SHOP_TYPES_FOR_MOD_ITEM` at `0x04A85CEC`, or the impl `ret` `0x04AACE0F`. A catalog miss returns without filling the array, so a menu that asks types per item will drop a custom hash unless this hook appends the type id. Same spare-capacity rule. Bits the stock path understands are `0..0x2B` at `meta+0x40`.

6. Install. Pre-hook `0x03D1E490`. Miss/`valid != 1` returns at `0x03D1E55F`. Either the custom hash is already a valid `g_ModItemCatalog` row (`byte +0x19 == 1`), or the hook handles it and does not fall through into that return. Do not splice `0x092E1398`. Do not hook `SET_VEHICLE_MOD_KIT` to inject catalog rows. `SET_VEHICLE_MOD` and `GET_NUM_VEHICLE_MODS` are not in the image.

---

## 9. Prologues (16 bytes)

| Function | RVA | Bytes |
| :--- | :--- | :--- |
| `SET_VEHICLE_MOD_KIT` stub | `0x04A93DF0` | `56 57 48 83 EC 38 83 79 10 00 48 89 CE 78 35 48` |
| `SET_VEHICLE_MOD_KIT` impl | `0x04A9CCF0` | `56 48 83 EC 30 48 8B 01 48 8B 49 08 48 89 44 24` |
| set kit-id core | `0x03D45FF0` | `56 57 48 83 EC 28 48 89 CE 48 8B 89 98 02 00 00` |
| clear kit-id core | `0x03D46040` | `C6 81 18 05 00 00 FF C7 81 1C 05 00 00 00 00 80` |
| `0x04E76280` | `0x04E76280` | `83 FA 03 77 07 89 D0 8B 44 81 28 C3 31 C0 C3 CC` |
| `_ADD_MOD_ITEM_TO_VEHICLE` stub | `0x04A7E390` | `56 57 48 83 EC 38 83 79 10 00 48 89 CE 78 35 48` |
| `_ADD_MOD_ITEM_TO_VEHICLE` impl | `0x04ABE000` | `56 48 83 EC 30 48 8B 01 48 8B 49 08 48 89 44 24` |
| `ApplyVehicleModItem` | `0x03D1E490` | `56 57 48 8B 05 1F 5A E6 06 48 85 C0 41 0F 94 C0` |
| installed-hash scan | `0x03D1E9B0` | `85 C9 74 27 89 C8 45 31 C9 48 8D 0C C5 F8 FF FF` |
| `_REMOVE` stub | `0x04A8CF40` | `56 57 48 83 EC 38 83 79 10 00 48 89 CE 78 35 48` |
| `_REMOVE` impl | `0x04AA5360` | `56 48 83 EC 30 48 8B 01 48 8B 49 08 48 89 44 24` |
| remove core | `0x03D1E200` | `41 57 41 56 56 57 55 53 48 83 EC 68 48 89 CE 48` |
| `_GET_MOD_KIT_ITEMS` stub | `0x04A84550` | `56 57 48 83 EC 38 83 79 10 00 48 89 CE 78 40 48` |
| `_GET_MOD_KIT_ITEMS` impl | `0x04AB00A0` | `41 57 41 56 41 55 41 54 56 57 55 53 48 83 EC 58` |
| `_GET_MOD_SLOTS_FOR_VEHICLE` stub | `0x04A845C0` | `56 57 48 83 EC 38 83 79 10 00 48 89 CE 78 36 48` |
| `_GET_MOD_SLOTS_FOR_VEHICLE` impl | `0x04AAFF30` | `41 57 41 56 41 54 56 57 53 48 83 EC 48 48 8B 01` |
| `EnumModSlots` | `0x03816DB0` | `41 57 41 56 41 55 41 54 56 57 55 53 48 83 EC 38` |
| slot accessor | `0x0073B020` | `48 8D 41 10 C3 CC CC CC CC CC CC CC CC CC CC CC` |
| item accessor | `0x009672D0` | `48 8D 41 28 C3 CC CC CC CC CC CC CC CC CC CC CC` |
| shop-type accessor | `0x0036B6C0` | `48 8D 41 40 C3 CC CC CC CC CC CC CC CC CC CC CC` |
| `_GET_MOD_ITEMS_FOR_SLOT` stub | `0x04A84430` | `56 57 48 83 EC 38 83 79 10 00 48 89 CE 78 3D 48` |
| `_GET_MOD_ITEMS_FOR_SLOT` impl | `0x04AB0790` | `41 57 41 56 41 55 41 54 56 57 55 53 48 81 EC E8` |
| `_GET_MOD_ITEMS_IN_SLOT` stub | `0x04A84490` | `56 57 48 83 EC 38 83 79 10 00 48 89 CE 78 39 48` |
| `_GET_MOD_ITEMS_IN_SLOT` impl | `0x04AB0620` | `41 57 41 56 41 54 56 57 53 48 83 EC 48 48 8B 01` |
| `_GET_MOD_ITEMS_ON_VEHICLE` stub | `0x04A844F0` | `56 57 48 83 EC 38 83 79 10 00 48 89 CE 78 36 48` |
| `_GET_MOD_ITEMS_ON_VEHICLE` impl | `0x04AB04A0` | `41 57 41 56 56 57 55 53 48 83 EC 38 48 8B 01 48` |
| `_GET_CURRENT_MOD_ITEM_IN_SLOT` stub | `0x04A82780` | `56 57 48 83 EC 38 83 79 10 00 48 89 CE 78 3E 48` |
| `GetCurrentModItemInSlot` | `0x01244DC0` | `41 57 41 56 41 55 41 54 56 57 53 48 83 EC 30 48` |
| category stub | `0x04A86B80` | `56 57 48 83 EC 28 83 79 10 00 48 89 CE 78 30 48` |
| category impl | `0x04AAAE80` | `56 57 48 83 EC 28 4C 8B 05 2B 90 0D 06 4D 85 C0` |
| item-slot stub | `0x04A86C40` | `56 57 48 83 EC 28 83 79 10 00 48 89 CE 78 30 48` |
| item-slot impl | `0x04AAADF0` | `48 83 EC 28 48 8D 54 24 24 C7 02 00 00 00 00 E8` |
| item-slot core | `0x03817BC0` | `56 57 48 83 EC 28 4C 8B 0D EB C2 36 07 4D 85 C9` |
| flag stub | `0x04A86BE0` | `56 57 48 83 EC 38 83 79 10 00 48 89 CE 78 3F 48` |
| flag impl | `0x04AAAE20` | `56 48 83 EC 30 48 8B 01 48 8B 49 08 48 89 44 24` |
| `TestOccupiedSlotBit` | `0x03D45710` | `56 57 48 8B 05 9F DE 6A 05 48 85 C0 41 0F 94 C0` |
| shop-types stub | `0x04A85CC0` | `56 57 48 83 EC 28 83 79 10 00 48 89 CE 78 2B 48` |
| shop-types impl | `0x04AACC20` | `41 56 56 57 53 48 83 EC 28 48 89 D6 48 8B 15 85` |
| `CVehicleECS_C1E` | `0x04E68150` | `89 C8 25 00 00 3E 00 3D 00 00 04 00 75 3A 81 E1` |
| `GlobalECS_G40` | `0x04E681D0` | `B8 11 05 00 00 48 8D 15 D4 71 D5 05 C4 E2 78 F7` |
| `scrArray` alloc | `0x00AEB590` | `56 48 83 EC 20 85 D2 89 CE 0F 44 D1 4C 89 C1 E8` |
| `scrArray` reset | `0x03DE0440` | `56 48 83 EC 20 44 8B 41 08 44 0F AF 41 10 48 89` |
| `_IS_MOD_INSTALLED` stub | `0x04A89070` | `56 57 48 83 EC 38 83 79 10 00 48 89 CE 78 3F 48` |
| `_IS_MOD_INSTALLED` impl | `0x04AA8440` | `56 48 83 EC 30 48 8B 01 48 8B 49 08 48 89 44 24` |
| static init | `0x03CF0880` | `48 89 0D A1 0A 5F 05 48 8D 0D 42 07 00 00 48 89` |

The `48 8B 05` inside `TestOccupiedSlotBit`'s prologue is the load of `g_ModSlotCatalog` (`0x093F35B8`). The same displacement form in Apply's prologue is the load of `g_ModItemCatalog` (`0x0AB83EB8`).

---

## 10. Names

`0x03CF0880` hashes eight `.rdata` strings through `0x04FC2180` with `ecx = 0` (that entry falls through toward `0x04FC21C0`; the joaat loop body itself was not fully dumped) and stores the `u32` results:

| Source | Store |
| :--- | :--- |
| `0x06786C34` plaintext `CHASSIS` | `0x092E1420` |
| `0x0678636B` | `0x092E1424` |
| `0x06786E06` | `0x092E1428` |
| `0x067869E3` | `0x092E142C` |
| `0x06786E17` | `0x092E1430` |
| `0x06786CC2` | `0x092E1434` |
| `0x067871AF` | `0x092E1438` |
| `0x067878ED` | `0x092E143C` |

Only `CHASSIS` was read back as text. The other seven strings were not. `0x092E1424` is the second store. It is not labeled `UTILITY` here. The function continues into registration against `0x0ABCE390` and is not a slot-hash table. Dump ends at `0x03CF0E0F`.

joaat immediates that do exist in `.text`. These are name hits, not traced shop-slot keys, except `CHASSIS` which is also the plaintext above. Generic words (`ENGINE`, `WHEELS`, `HORN`, `COLOR`, and the rest of that set) collide and are omitted. `BOOST` has no plaintext and no `u32` immediate.

| Name | joaat | Sample text RVA |
| :--- | :--- | :--- |
| `CHASSIS` | `0xD418625E` | `0x001CD056` (about 31) |
| `UTILITY` | `0xDAF5042E` | `0x05C20C42` |
| `PROPSET_EXTERIOR` | `0x232D2B5F` | `0x0008FD77` |
| `PROPSET_INTERIOR` | `0xAC89920D` | `0x0008FD7E` |
| `CARGO` | `0xF225A922` | `0x0068E580` |
| `ROOF` | `0xBC96A7E5` | `0x04E68106` (the bytes before `CVehicleECS_C1E`, not inside it) |
| `CONVERTIBLE_ROOF` | `0xA67FA144` | `0x04E6811F` |
| `TRACKER` | `0x8C570222` | `0x01B32B43` |
| `BASIC_TRACKER` | `0x8BC8BE8D` | `0x01B32B59` |
| `ADVANCED_TRACKER` | `0xBCD8A25F` | `0x01B32B64` |
| `MILITARY_TRACKER` | `0x6CFDDD3E` | `0x01B32B80` |
| `PAINT1_COLOUR` | `0xFDB508CB` | `0x01620688` |
| `PAINT2_COLOUR` | `0x96853611` | `0x01620676` |
| `PAINT3_COLOUR` | `0x5A3D8325` | `0x01620681` |

---

## 11. Not in this pass

- Tail of `_GET_MOD_KIT_ITEMS` after `0x04AB03C8`, including the hash store into the `scrArray`.
- Tail of `EnumModSlots` after `0x038170CF`, including the direct-list store and the `ret`.
- Body of `0x00019DA0` and `0x00005970` beyond "callers pass a dword or a byte and branch on the result".
- Body of `0x03817A10`, `0x03817190`, and `0x03812A30` beyond the call sites above.
- `_GET_MOD_ITEMS_ON_VEHICLE` impl, preset entry layout, and the stub at `0x04A85D10`.
- The seven unnamed static-init strings.
- Live values of the BSS catalog qwords. They are zero on disk.
