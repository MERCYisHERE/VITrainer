# GTA VI 1.0.2.1 — `VEHICLE::_SET_VEHICLE_PART_PARAMETER` (seat, steering, adjustable parts)

Static reverse engineering of `game_scarlett_master.exe` (Xbox Series Scarlett, `ImageBase` `0x140000000`, `SizeOfImage` `0x0B06D000`). Sibling stubs are catalogued in `docs/re-shards/vehicles-customization-1.0.2.1.md`. This note disassembles the setter, the getter, and `_SET_VEHICLE_PARAMETER_TO_DEFAULT`.

`joaat_dict.json` (`D:\Temp\gta6-decoded-xmls\joaat_dict.json`, 294094 `exact` entries) was checked against every 32-bit immediate in the parameter-block registrars and against seat / steering field names. Seat-position and steering-wheel parameter IDs are not integer enums in `.text`.

## Natives

| Name | Hash | Stub RVA | Impl RVA | Signature |
| :--- | :--- | :--- | :--- | :--- |
| `VEHICLE::_SET_VEHICLE_PART_PARAMETER` | `0x610E49FFC0081A6C` | `0x02B79600` | `0x05AD72B0` | `h,u32,u32,u64->b` |
| `VEHICLE::_GET_VEHICLE_PART_PARAMETER` | `0x3A3276E85EA2736E` | `0x02B78EA0` | `0x02B7B080` | `h,i32,u32->u64` |
| `VEHICLE::_SET_VEHICLE_PARAMETER_TO_DEFAULT` | `0xD525D75318B2353C` | `0x02B791F0` | `0x02B79F40` | `h,u32,u32->b` |

Hash `0x610E49FFC0081A6C` is embedded immediately after the setter stub's `ret` (shard site `0x02B796BA`).

## Stub ABI (`0x02B79600`)

Script frame pointer arrives in `rcx`. Cells are 8 bytes; the vehicle handle occupies two cells.

| Cell | Stub read | Register into `0x05AD72B0` | Meaning |
| :--- | :--- | :--- | :--- |
| `+0x00` | `vmovups xmm0, [rax]` (16 bytes) | `rcx` points at the stack copy | Vehicle `scrGuid` |
| `+0x10` | `mov edx, [rax+0x10]` | `edx` / `ebx` | Part id (`u32` hash) |
| `+0x18` | `mov r8d, [rax+0x18]` | `r8d` / `edi` | Parameter id (`u32` hash) |
| `+0x20` | `mov rcx, [rax+0x20]` then `lea r9, [rsp+0x28]` | `r9` points at a stack slot holding that `u64` | Pointer to a typed value box |

`cmp dword [frame+0x10], 0` / `js` is the usual rage arg-count gate. The value pointer is passed through the script-heap dirty-page guard (`shr rcx, 9`, then `mov byte [base+rcx], 1`) both in the stub and again in the impl before the write. Return is `movzx eax, al` stored to `[rsi+8]` (script bool).

Getter stub `0x02B78EA0` reads the same handle, then `r8d = [rax+0x10]` (part id, signed cell in the catalog) and `r9d = [rax+0x18]` (parameter hash). It writes a `u64` through `[rsp+0x28]` back to `[rsi+8]`. There is no value argument.

## Call chain (`0x05AD72B0`)

1. Copy the 16-byte handle and resolve it with `0x00D35050`. Null handle returns 0.
2. Model index is `dword [vehicle+0x9C]`. `0x051E64E0(modelIndex)` selects a resident-archetype path; both paths obtain the archetype with `0x05049640`.
3. `0x01A61C00(global, vehicle)` returns the vehicle parameter component. Null component returns 0.
4. A null value pointer (`cmp qword [r9], 0`) returns 0. The setter refuses a zero box pointer. It does not treat `0` as a float payload.
5. `0x003DD990` fills a 0x30-byte context:
   - `+0x18` = `CVehicle*`
   - `+0x20` = archetype from `0x050495C0(vehicle)`
   - `+0x28` = part record from `0x014498F0`
6. Parameter-id hash lookup (same map as the getter and the default setter):
   - count at `.data` `0x0A020CE0` (0 in the static image; filled at runtime)
   - bucket pointer at `.data` `0x0A020CD8`
   - `edx = paramHash % count`, node = `buckets[edx]`
   - match `dword [node+0x00] == paramHash`, collision link `qword [node+0x30]`
   - descriptor pointer is `node+0x08`
7. `0x05AD7410(descriptor, context, &boxPtr)` performs the write and returns the bool.

`0x014498F0(count, array, partHash)` walks `count` records of stride `0x20`. Each record's first qword is a pointer; the part id matches `dword [that pointer]`. The archetype stores `count` at `+0x14C` and the array at `+0x150` (`0x003DD990`). Part ids are per-model hashes in that table, not a `switch` in the exe.

No RIP-relative write to `0x0A020CD8` / `0x0A020CE0` exists in `.text`. The only readers are `0x05AD735C`, `0x02B7B0D0`, and `0x02B79FE2`.

## Value box (the `u64`)

`0x05AD7540` reads `dword [descriptor+0x04]` and checks the box's leading qword against a type object, then consumes the payload at `box+0x08`.

| Tag | Test in `0x05AD7540` | Type object RVA | Payload | Writer |
| :--- | :--- | :--- | :--- | :--- |
| 2 | low nibble `== 2` | `0x0ABC44A8` | `f32` (`vmovss`) | `0x05AD75E0` then `0x04EDCAE0` |
| 4 | top nibble `== 4` (`shl 28` / `sar 28`) | `0x0ABC4288` | `i32` | `0x02B796D0` then `0x004610E0` |
| 1 | top nibble `== 1` | `0x0ABC45B8` | byte bool | `0x01FC6D00` |
| 3 | top nibble `== 3` | `0x0ABC4288` | 32-bit, separate writer | `0x05CEEBC0` |

A mismatched type object returns 0. The float and int writers also require `byte [descriptor+0x08] & 2 == 0` and set a dirty byte out-parameter when the stored value changes. On that dirty byte, `0x05AD74E3` may call `0x012CC300` when `byte [descriptor+0x10] == 1`, then `0x051053E0`.

Getter unpack `0x02B7B1E0` uses the same top nibble (`dec` so tags 1..4 index a jump table at `0x0675278C`):

| Tag | Block | Box allocated as | Stored at `box+0x08` |
| :--- | :--- | :--- | :--- |
| 1 | `0x02B7B28C` | `0x0ABC45B8` | one byte |
| 2 | `0x02B7B2FD` | `0x0ABC44A8` | float bits (same family as the setter's `f32` path) |
| 3 and 4 | `0x02B7B218` | `0x0ABC4288` | one `dword` |

The getter's `u64` return is the new box pointer, or 0 when the part/parameter is missing. Allocation goes through `0x007CD470`.

## What the ids actually are

There is no compile-time table of seat-position or steering-wheel ids.

- **Part id** (`param2`): `u32` compared to `dword [*record]` in the vehicle archetype part array (`archetype+0x150`, stride `0x20`, count `archetype+0x14C`). Live values come from that vehicle's model data.
- **Parameter id** (`param3`): `u32` key in the global hash map above. Descriptor follows at `node+8`. The map is empty in the on-disk image.

CRT registrars called from `0x05AD76B0` build the parameter blocks. Each one looks up a par structure with `0x050CEF40` (hash in `r8d`, fallback `r9d`) and constructs a `0x38`-byte header plus a payload of the second size immediate via `0x016CBE00`. Those `r8d` hashes are structure-type keys for the block, not a second copy of the script parameter id. Resolved hits in `joaat_dict.json`:

| Immediate | `joaat_dict` name | Role in the registrar |
| :--- | :--- | :--- |
| `0x5411E15C` | `building` | par-struct lookup (`0x05AD8E40`) |
| `0x39958261` | `object` | par-struct lookup (`0x05AD8EC0`) |
| `0x529485A1` | `interiorproxy` | par-struct lookup (`0x05AD81C0`) |
| `0x4D6735AE` | `ptfxsortedentity` | par-struct lookup (`0x05AD7E90`, `0x05AD9AC0`) |
| `0x5E047C3E` | `vehicleglasscomponententity` | par-struct lookup (`0x05AD7F00`) |
| `0xB7ED840D` | `cevent` | par-struct lookup (`0x05ADA400`) |
| `0xDFFC5283` | `ctask` | par-struct lookup (`0x05ADA360`) |

The other registrar immediates (for example `0xE0B50AA6`, `0xF0ECDF87`, `0x382627D0`, `0xCA5ED810`) are absent from `joaat_dict.json`.

Seat and steering strings are also absent from the exe (no `steering`, `SeatPosition`, `vehicle_part`, or `adjustable` ASCII). The dictionary does contain layout field names, and none of those joaat values appear as immediates next to `0x050CEF40`:

| Dictionary name | joaat | In setter `.text`? |
| :--- | :--- | :--- |
| `m_SeatOffsetDistX` | `0x4AF07CD2` | no |
| `m_SeatOffsetDistY` | `0xF0A84843` | no |
| `m_SeatOffsetDistZ` | `0xDF5A25A7` | no |
| `m_SteeringLock` | `0x13CCBF98` | no |
| `CSeatManager` | `0x2BBC44A9` | no |
| `CVehicleLockAndSeatComponent` | `0xCC833C1B` | no |
| `seat_position` | `0x5EFD8232` | no |
| `steering_wheel` | `0x6534D728` | no |

Those names describe handling / seat-layout metadata. They are not the script parameter ids for this native. To move a seat or a steering wheel, read the part hash out of that vehicle's `archetype+0x150` table and the parameter hash out of the runtime map at `0x0A020CD8` (or from a getter round-trip). Passing a made-up small integer returns false.

## Example

```cpp
struct PartBox {
    void* typeObject; // 0x0ABC44A8 for an f32 parameter, 0x0ABC4288 for i32, 0x0ABC45B8 for bool
    union { float f; int i; unsigned char b; };
};

// partId  = dword at *record in archetype+0x150 (stride 0x20)
// paramId = dword at the matching node in the map at 0x0A020CD8
PartBox box{};
box.typeObject = (void*)(0x140000000ull + 0x0ABC44A8);
box.f = 0.35f; // normalized adjustable, same 0..1 habit as other 1.0.2.1 vehicle floats
bool ok = VEHICLE_SET_VEHICLE_PART_PARAMETER(vehicleScrGuid, partId, paramId, (uint64_t)&box);
```

```luau
-- fourth argument is the boxed pointer, not a raw float
local box = alloc_part_box(TYPE_F32, 0.35)
local ok = VEHICLE._SET_VEHICLE_PART_PARAMETER(veh, partHash, paramHash, box)
```

`_SET_VEHICLE_PARAMETER_TO_DEFAULT` (`0x02B79F40`) uses the same part lookup and the same hash map, then calls `0x012CC0E0` on `descriptor+8` and returns 1. It takes no value box.

## Proven limits

- Valid part ids and parameter ids are data-driven. This build does not embed a seat-index or steering-wheel enum for these three natives.
- Static count at `0x0A020CE0` is 0, so the legal parameter-id set is fixed only after the runtime registrars run.
- Float range is not clamped inside `0x05AD75E0` (it stores the `f32` and calls `0x04EDCAE0`). Do not assume a hard `0..1` clamp here; that clamp is proven on other vehicle natives, not on this writer.

## VISE Built-in Helpers (`1.0.2.1`)

Because `VEHICLE::_SET_VEHICLE_PART_PARAMETER` runs the RAGE script-heap dirty-page guard (`shr rcx, 9`) on its boxed value pointer, passing a raw stack pointer or float from script is unsafe. VISE exposes typed wrappers and runtime introspection built directly on the verified RVAs above:

- `VISE::_GET_VEHICLE_PART_COUNT` (`h->i32`) / `VISE::_GET_VEHICLE_PART_ID_AT` (`h,i32->u32`) — enumerate per-model `part_id` hashes from `archetype+0x14C`/`+0x150`.
- `VISE::_GET_VEHICLE_PARAM_COUNT` (`->i32`) / `VISE::_GET_VEHICLE_PARAM_AT` (`i32->u32,i32`) — enumerate registered runtime `(param_id, tag)` entries from `0x0A020CD8`/`0x0A020CE0` (`tag`: `1`=bool, `2`=f32, `3`=u32, `4`=i32).
- `VISE::_GET_VEHICLE_PART_PARAM_F32` (`h,u32,u32->b,f32`) / `VISE::_SET_VEHICLE_PART_PARAM_F32` (`h,u32,u32,f32->b`)
- `VISE::_GET_VEHICLE_PART_PARAM_I32` (`h,u32,u32->b,i32`) / `VISE::_SET_VEHICLE_PART_PARAM_I32` (`h,u32,u32,i32->b`)
- `VISE::_GET_VEHICLE_PART_PARAM_BOOL` (`h,u32,u32->b,b`) / `VISE::_SET_VEHICLE_PART_PARAM_BOOL` (`h,u32,u32,b->b`)
- `VISE::_RESET_VEHICLE_PART_PARAM` (`h,u32,u32->b`) — forwards to `VEHICLE::_SET_VEHICLE_PARAMETER_TO_DEFAULT`.

Typed setters acquire a game-allocated script-heap box via `VEHICLE::_GET_VEHICLE_PART_PARAMETER`, verify the parameter's runtime tag, update `box+0x08` under SEH guards, and pass that box back to `VEHICLE::_SET_VEHICLE_PART_PARAMETER` on the same tick. Live occupant/seat-IK hand placement offsets remain unverified statically and are not synthesized here.
