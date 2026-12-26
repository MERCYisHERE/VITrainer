# PSO schema layout (`1.0.2.1`)

Binary-verified layout for GTA VI Xbox Series `1.0.2.1` (`game_scarlett_master.exe`, `ImageBase = 0x140000000`, `SizeOfImage = 0x0B06D000`). RVAs are title-image RVAs. Virtual addresses are `0x140000000 + RVA`.

This note continues `parmanager-pso-xml-1.0.2.1.md`. Names `parStructure` and `parMember` are role labels. The image has no those C strings. Every field below is taken from an instruction that reads or writes it. Endian and hook bytes were checked against the file, not against Capstone's immediate printing alone.

`.text` raw is at file offset `0x400` for RVA `0x1000`.

---

## Answer

A `PSIN` buffer is a chain of 8-byte chunk headers. Magic is ASCII in file order (`50 53 49 4E`). The size dword is big-endian. `movbe` / `bswap` turn that size into a host integer. The next chunk starts at `this + size`.

Three chunks are required together when no `LRSC` payload is present: `PSCH`, `PMAP`, and `PSIN`. `PSIG` is accepted and skipped. It is not stored on the file object.

The `0x10`-stride array at descriptor `+0x38` (count `u16` at `+0x4C`) is the `PSIN` schema table. The `0x20`-stride array at `+0x28` (count `u16` at `+0x48`) is the structure table. Each structure record points at its own `0x10`-stride member array. Member `+0x04` is a byte offset: `0x04F53FC0` adds it to the object pointer.

`0x003243E0` does not receive `(structure, object)` in two registers. On the instantiate path, `rcx` is the structure and the object is `[rdx]`. Both are registers at the inner call `0x00324700`, and only after `[structure+0x7A] & 2`.

---

## 1. Who parses the bytes

| RVA | End | Role |
| :--- | :--- | :--- |
| `0x009DFC30` | `0x009DFD78` | Allocates `0xF0`, calls the chunk walker. Only direct caller of the walker (`E8` at `0x009DFCC1`). |
| `0x0407E700` | `0x0407F23E` | Chunk walker. |
| `0x009DFD80` | `0x009E00B5` | Instance reader. Uses an already-built file object at `[r8]`. |
| `0x04080D90` | `0x04080F5F` | Called by the reader. Same encoded-pointer load, then `0x01B164C0`. |
| `0x01B164C0` | `0x01B16582` | `rcx` file object, `rdx` structure, `r8` out. Calls `0x00F2190`. |
| `0x00F2190` | `0x00F2276` | Allocates the instance and calls `0x0407D560`. |
| `0x020ACB90` | `0x020ACCF2` | Relocates `LRSC` / `PSIN` / `LSCH` / `LENM` / `LSNS` / `LGID` into a `0x60` descriptor. |
| `0x0407C850` | `0x0407C9B4` | Byte-swaps a `PSCH` chunk in place. |
| `0x05B60AB0` | `0x05B60B99` | Walks the swapped `PSCH` directory into the `0x20` and `0x18` arrays. |
| `0x04083410` | `0x0408376F` | Writer. Inverse of the relocator. |

Reader arguments (`0x009DFD80`): `rcx` context, `rdx` out pointer, `r8` pointer to the file object, `r9` status. Prologue `41 57 41 56 41 55 41 54 56 57 55 53 48 83 EC 58`. 5-byte and 14-byte both split an instruction.

Registry global used by the reader: `mov r12, [rip+0x0A1ED4A3]` at `0x009DFD96` loads RVA `0x0ABCB240`. The same slot is reloaded at `0x009DFE25` and `0x009DFF36`. Lookup is `0x04E95F70(ecx = [global+0x48], rdx = [global+0x50], r8d = hash)`.

---

## 2. Chunk header

```
+0x00  u32  magic, file byte order, no swap on write
+0x04  u32  size, big-endian (movbe). Distance from this magic to the next magic. Must be >= 8.
```

Writer proof: `C7 07 50 53 49 4E` at `0x04083468` stores `PSIN`. `0F 38 F1 47 04` at `0x040834DE` is `movbe dword [rdi+4], eax`.

Walker proof: `44 0F 38 F0 72 04` at `0x0407E757` is `movbe r14d, [rdx+4]`. `0F 38 F0 0A` at `0x0407E77F` is `movbe ecx, [rdx]`. A normal load of `50 53 49 4E` is `0x4E495350`; `movbe` yields `0x5053494E`, which is the `PSIN` compare at `0x0407E90F` (`81 F9 4E 49 53 50`).

Size smaller than 8, or `chunk + size` past the buffer, ends the walk. A dword of `0x70707070` at the next boundary also ends the walk. More than `0x63` chunks sets status `8`.

The fifth stack argument of `0x0407E700` is a flag byte. Bit `0x02` skips `STFN`, `STNS`, and `STRF`. Bit `0x08` requires the checksum pointer. Bit `0x01` and bit `0x04` change the post-walk calls. The flag pointer is `[rsp+0xD0]` on entry to the walker.

### Tags with a slot

Pointer is either the chunk header or the first payload byte (`header+8`). "Full" size is the big-endian size. "Payload" size is that size minus 8.

| File bytes | ASCII | After `movbe` | File object | Pointer | Length |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `50 53 49 4E` | `PSIN` | `0x5053494E` | `+0x20` / `+0x28` | header | full |
| `50 4D 41 50` | `PMAP` | `0x504D4150` | `+0x30` / `+0x38` | header | full |
| `50 53 43 48` | `PSCH` | `0x50534348` | `+0x40` / `+0x48` | header | full |
| `43 48 4B 53` | `CHKS` | `0x43484B53` | `+0x50` / `+0x58` | header | full, and only if size is `0x10` or `0x14` |
| `47 55 49 44` | `GUID` | `0x47554944` | `+0x80` / `+0x88` | payload | size-8 |
| `4C 52 53 43` | `LRSC` | `0x4C525343` | `+0x90` / `+0x98` | payload | size-8 |
| `4C 53 43 48` | `LSCH` | `0x4C534348` | `+0xB0` / `+0xB8` | payload | size-8 |
| `53 54 46 4E` | `STFN` | `0x5354464E` | `+0x60` / `+0x68` | payload | size-8, unless flag bit `0x02` |
| `53 54 4E 53` | `STNS` | `0x53544E53` | `+0x70` / `+0x78` | payload | size-8, unless flag bit `0x02` |
| `4D 45 4E 4C` | `LENM` | `0x4C454E4D` | `+0xC0` / `+0xC8` | payload | size-8 |
| `4C 47 49 44` | `LGID` | `0x4C474944` | `+0xE0` / `+0xE8` | payload | size-8 |
| `4C 53 4E 53` | `LSNS` | `0x4C534E53` | `+0xD0` / `+0xD8` | payload | size-8 |

`PSIG` (`50 53 49 47`, after `movbe` `0x50534947`), `STDN` (`53 54 44 4E`), and `STRE` (`53 54 52 45`) are legal. The walker does not write them to a field. `STRF` (`53 54 52 46`) calls `0x0407F240` on the payload unless flag bit `0x02`. That thunk is `mov ecx, 1; jmp 0x0541F000`. The target is not decoded here.

A second `PMAP`, `PSCH`, or `PSIN` sets status `7` and still stores.

### How the three required chunks meet

If `[file+0x90]` (`LRSC` payload) is non-null, `0x0407E700` calls `0x020ACB90` and returns. It does not also demand the trio.

Otherwise `r12` (`PSCH` header), `rdi` (`PMAP` header), and `r14` (`PSIN` header) must all be non-null. A miss sets status `3`.

Status values written to the optional out dword: `1` unknown magic, `2` null buffer or zero length, `3` trio missing, `4` flag bit `0x08` and no checksum chunk, `5` checksum compare failed, `6` checksum size disagreed, `7` duplicate `PMAP`/`PSCH`/`PSIN`, `8` chunk limit.

The checksum compare calls `0x04DD1900` with immediate `0x3FAC7125` and `bswap`s the two dwords at the check chunk `+8` and `+0x0C`. The writer stores the same constant and `movbe`s the result at `LRSC+0x64` / `+0x60` when its stack flag is set. What `0x04DD1900` hashes is not decoded.

### Writer order (`0x04083410`)

`r14` is the source object. `rax = [r14]` is the descriptor.

1. `PSIN` magic, then `count_u16(desc+0x4C) << 4` bytes from `[desc+0x38]`, starting at file `+8`.
2. For each `0x10` record, copy `align16(record+0x04)` bytes from the qword at `record+0x08`, then overwrite that qword with `0xAAAAAAAAAAAAAAAA`.
3. `movbe` the distance from `PSIN` to the next chunk into `PSIN+4`.
4. `LSCH` (`4C 53 43 48`), then `count_u16(desc+0x48) << 5` bytes from `[desc+0x28]`.
5. For each `0x20` record, copy `(u16 at record+0x1E) << 4` bytes from the qword at `record+0x10`, then overwrite that qword with `0xAAAAAAAAAAAAAAAA`.
6. `LENM`, then `u16(desc+0x4A) * 0x18` bytes from `[desc+0x30]`. Each record's trailing blob is `(u16 at record+0x10) << 4`, sourced from the qword at `record+0x08`, then that qword becomes `0xEEEEEEEEEEEEEEEE`.
7. `LSNS` from `[desc+0x40]`, only when the writer flag byte is clear.
8. `LGID` from `[desc+0x50]`. Copy length is `([rdx] << 4) | 4` where `rdx` is that pointer.
9. `LRSC`. Size immediate `0x58000000` (`mov dword`, not `movbe`: file bytes `00 00 00 58`, so `movbe` reads `0x58`). Payload is descriptor `+0x10` for `0x50` bytes, with the qwords at `+0x28`, `+0x30`, `+0x38`, `+0x40`, and `+0x50` temporarily replaced by `0xBBBBBBBBBBBBBBBB` and then restored.

---

## 3. Encoded pointer inside a `PSIN` object

At `[file_object+0x20]` (the `PSIN` chunk header, the qword the reader actually loads is `[header_object+0x20]` on the parsed file object — the same offset the reader uses on `[r8]`):

```
mov rax, [obj+0x20]
shl rdx, 8
jz  use_static_default          ; value < 256
mov rdx, [obj+0x38]
and eax, 0xFFFFF                ; index
shl eax, 4
mov r8d, [rdx+rax-0x10]         ; u32 at record 0
; record address = [obj+0x38] + (index<<4) - 0x10
```

`r8d` is passed to `0x04E95640`. The u64 at that record `+8` is the base. `bextr` with control `0x2414` takes bits `[20, 56)` of the original qword (start bit `0x14`, length `0x24`) and adds them to the base. The reader stores that sum as the cursor data pointer (`[rsp+0x38]` at `0x009DFECF`).

Index `0` addresses 16 bytes before the table. Whether producers avoid that index was not proven.

The static default used when the qword is `< 256` is the `lea` at `0x009DFDD6`, target RVA `0x099A6B88`.

The `0x10` record this indexes is the same stride the writer copied from descriptor `+0x38`:

| Offset | Width | Proven use |
| :--- | :--- | :--- |
| `+0x00` | `u32` | Hash dword passed to `0x04E95640`, then `0x04E95F70`. |
| `+0x04` | `u32` | Blob size. Walker and writer add `0x0F` and mask with `~0x0F`. |
| `+0x08` | `u64` | Blob pointer. Writer plants `0xAA..`. `0x020ACB90` writes the relocated pointer. |
| `+0x0C` | | Not read by the walker, the writer, or the reader. |

`0x020ACB90` sets `[desc+0x38]` to the `PSIN` payload (`file+0xA0`, which the walker set to `PSIN+8`) and then, for `i` in `0 .. u16[desc+0x4C]`:

```
record = [desc+0x38] + i*0x10
[record+8] = cursor
cursor += align16([record+4])
```

The cursor starts 16-byte aligned just past the `0x10` table.

---

## 4. `0x20`-stride structure record

Count is `u16` at descriptor `+0x48`. Pointer is descriptor `+0x28`. Stride proof: writer `shl r15d, 5`, relocator `add rdx, 0x20`, filler `shl r8, 5`.

`0x05B60BA0` fills one record from a `PSCH` definition. `edx` is the directory key.

| Offset | Width | Source |
| :--- | :--- | :--- |
| `+0x00` | `u32` | Directory key (`[PSCH + i*8 + 0x0C]` after the swap). Compared with `0x1000` later. |
| `+0x04` | `u32` | Written `0`. |
| `+0x08` | `u8` | Definition byte `+1`. |
| `+0x09` | `u8` | Written from the return of `0x0044EDE0`. That callee has no `.pdata` row and was not decoded. |
| `+0x10` | `u64` | Member array. `0x007885C0` allocates it. Relocator writes the address. Writer reads it back. |
| `+0x18` | `u32` | Definition dword `+4` (already swapped). |
| `+0x1C` | `u16` | Definition word `+8`. |
| `+0x1E` | `u16` | Definition word `+2`. Member count. Relocator shifts it left by 4 to get the trailing blob size. |

`0x0407D560` walks `u16[schema+0x1E]` and calls `0x04DA26B0(rcx = [schema+0x10], r8d = index)`. That leaf is 14 bytes and has no `.pdata` row:

```
49 63 C0        movsxd rax, r8d
48 C1 E0 04     shl rax, 4
48 01 C8        add rax, rcx
48 89 02        mov [rdx], rax
C3              ret
```

So the member pointer is `array + index*0x10`.

### Sibling `0x18` record (`LENM`)

Count `u16` at descriptor `+0x4A`. Pointer `[desc+0x30]`. `0x0407F250` writes:

| Offset | Width | Source |
| :--- | :--- | :--- |
| `+0x00` | `u32` | Directory key. |
| `+0x04` | `u32` | `0`. |
| `+0x08` | `u64` | Element array. Relocated. Each element is `0x10`: qword from the file record `+0` and dword from file record `+8`, copied by `0x0407F250`. |
| `+0x10` | `u16` | Definition word `+2`. Blob size is this shifted left by 4. |
| `+0x12` | `u8` | Definition byte `+1`. |

Kind byte `0` in the `PSCH` directory selects the `0x20` filler. Kind byte `1` selects `0x0407F250`.

---

## 5. `PSCH` bytes, before they become those records

`0x0407C850` swaps the chunk the walker saved at `[file+0x40]` (the `PSCH` header). Called as `call 0x0407C850` with `rcx = header`.

- `movbe` the dword at `header+8`. That is the definition count.
- Each directory entry is 8 bytes at `header+0x0C`. `pshufb` mask qword at RVA `0x0617A400` is `03 02 01 00 07 06 05 04`: two big-endian `u32`s. The second `u32` is a byte offset from the header. The byte at that offset is the kind.

Kind `0` (structure), fields relative to the definition:

| Offset | Swap | Meaning once consumed |
| :--- | :--- | :--- |
| `+0x00` | none | Kind byte `0`. |
| `+0x01` | none | Copied to structure `+0x08`. |
| `+0x02` | `movbe u16` | Member count. Copied to structure `+0x1E`. |
| `+0x04` | `movbe u32` | Copied to structure `+0x18`. |
| `+0x08` | `movbe u16` | Copied to structure `+0x1C`. |
| `+0x0C` | | First member. Stride `0x0C`. |

Kind `1`: word at `+2` is the count. Records of `0x10` start at definition `+4`: `u32` at `+0` (`movbe`) and `u64` at `+8` (`movbe`).

Member on disk, stride `0x0C`, after `0x0407C850`:

| Offset | Layout |
| :--- | :--- |
| `+0x00` | `u32` big-endian. Becomes member `+0x00`. |
| `+0x04` | `u8` type. Input `dl` of `0x002948A0`. |
| `+0x05` | `u8`. High 2 bits are the top of the byte offset. Low 6 bits are `r8b` into the type remap. |
| `+0x06` | `u16` big-endian. Low 16 bits of the byte offset. |
| `+0x08` | If `(type \| 2) == 0x0E` (type `0x0C` or `0x0E`): one big-endian `u32`. Else two big-endian `u16`s. Mask dword at RVA `0x0617A410` is `01 00 03 02`. |

`0x05B60E90` builds the runtime member (`0x10` bytes):

| Offset | Value |
| :--- | :--- |
| `+0x00` | `u32` name hash from schema `+0x00`. `0x0407D560` ignores the member when this is `< 0x1000`. |
| `+0x04` | `u32` byte offset = `((byte+5 >> 6) << 16) \| u16(schema+6)`. |
| `+0x08` | `u8` type after `0x002948A0`. |
| `+0x09` | `u8` subtype for some type groups (below). |
| `+0x0A` | `u16` for type high-nibble 5 and 6. |
| `+0x0C` | Extra `u32` or `u16`. Group-dependent. |
| `+0x0E` | `u16` for high-nibble 7. |

Byte-offset proof, `0x04F53FC0`:

```
mov ecx, [member+4]
add rcx, [cursor+8]     ; object pointer
mov [out+0x10], rcx     ; address of the field
```

High nibble of the byte at member `+8` picks the extra fields (`jump` table at RVA `0x0676402C`):

| Nibble | Extra stores |
| :--- | :--- |
| 0 | If the full type byte is `5`, `[member+0x0C] = u32[schema+8]`. |
| 1, 2, 3 | None. |
| 4, 8 | `[+0x0C] = u16[schema+8]`, `[+9] = u8[schema+0x0A]`. |
| 5 | `[+9] = u16[schema+0x0A] >> 12`, `[+0x0A] = that word & 0xFFF`. If type is `0x59` or `0x5A`, `[+0x0C]` becomes the index of the sibling member whose offset matches `u16[schema+8]`. Otherwise `[+0x0C] = u16[schema+8]`. |
| 6 | If type is in `0x63..0x68`: `[+0x0A] = u16[schema+8]`. If `(u16[schema+0x0A] & 0xFFF) == 0xFFF` then `[+0x0C] = 0`, else `[+0x0C]` is the `u32` at `schema_base + (low12 * 12) + 0x14`. Other types in this nibble take the nibble-0 dword path. |
| 7 | `[+0x0C] = u16[schema+8]`, `[+0x0E] = u16[schema+0x0A]`. |

### Type byte remap (`0x002948A0`)

`dl` is schema `+4`. `r8b` is schema `+5` with the high 2 bits cleared (those bits already went into the offset). `rcx` points at the output byte. No `.pdata` row. The function ends at `0x00294A2D` (`int3`). Inputs other than the table below return `0`.

Direct map, input byte to output byte:

| In | Out | In | Out | In | Out | In | Out |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `0x00` | `0x01` | `0x01` | `0x10` | `0x02` | `0x11` | `0x03` | `0x12` |
| `0x04` | `0x13` | `0x05` | `0x14` | `0x06` | `0x15` | `0x07` | `0x21` |
| `0x08` | `0x00` | `0x09` | `0x00` | `0x0A` | `0x00` | `0x0B` | table B |
| `0x0C` | pack | `0x0D` | table A | `0x0E` | pack | `0x0F` | pack |
| `0x10` | pack | `0x11` | `0x36` | `0x12` | `0x38` | `0x13` | `0x31` |
| `0x14` | `0x33` | `0x15` | `0x34` | `0x16` | `0x35` | `0x17` | `0x36` |
| `0x18` | `0x38` | `0x19` | `0x22` | `0x1A` | `0x02` | `0x1B` | `0x03` |
| `0x1C` | `0x16` | `0x1D` | `0x17` | `0x1E` | `0x20` | `0x1F` | `0x16` |
| `0x20` | `0x17` | `0x21` | `0x23` | `0x22` | `0x08` | `0x23` | `0x30` |
| `0x24` | `0x34` | `0x25` | `0x39` | `0x26` | r8 switch | `0x27` | `0x0D` |
| `0x28` | `0x32` | `0xC8` | `0x44` | `0xC9` | `0x49` | `0xCA` | `0x5C` |
| `0xCB` | `0x52` | `0xCC` | `0x73` | `0xCD` | `0x75` | `0xCE` | `0x71` |

Indexed by `r8b`. Out of range returns `0`.

- Input `0x0B`, table B at RVA `0x065A1E80` (16 bytes): `40 42 42 44 45 47 49 4A 4A 4A 4B 4D 4D 4E 4F 4F`.
- Input `0x0D`, table A at RVA `0x065A1E90` (13 bytes): `52 53 50 58 50 56 5A 5A 5A 00 5C 54 5E`.
- Input `0x0C`: `05 07 07 07 07 0C 0A` for `r8` `0..6`.
- Input `0x0E`: `69 62 61 60` for `r8` `0..3`.
- Input `0x0F`: `65 64 63 67 68` for `r8` `0..4`.
- Input `0x10`: `00 71 73 75` for `r8` `0..3`. `r8 == 0` yields `0`.
- Input `0x26`: `r8 == 0` yields `0x76`, `r8 == 1` yields `0x77`, else `0`.

These output values are the byte later switched on by high nibble. They are not named in the image.

---

## 6. Post-load `0x003243E0` and the XML-id loader

### `0x003243E0` .. `0x00324488` (168 bytes)

Prologue bytes: `56 57 48 81 EC 88 00 00 00`.

| Window | Verdict |
| :--- | :--- |
| 5 bytes `56 57 48 81 EC` | Unsafe. Splits `sub rsp, 0x88`. |
| 14 bytes | Unsafe. The `sub` ends at byte 9. Bytes 10..14 cut `mov eax, [rip+...]`. |

Entry: `rcx` = the value the reader held in `r15`, `rdx` = status.

On the path through `0x01B164C0` (reader `0x009E0036` .. `0x009E005D`):

- `[out] = r15`, and `r15` is the pointer returned by `0x04E95F70` (the structure).
- `[status+0] = [rsp+0x28]`, and `0x00F2190` stored the allocated instance there (`mov [rbx], rax` at `0x00F2260`, with `rbx` the out pointer).
- The post call is `mov rcx, r15; mov rdx, rsi; call 0x003243E0`. So `rcx` is the structure and `[rdx]` is the instance. The instance is not in a register at this entry.

Inside, if the TLS byte at `[slot+8]` is 0, it calls `0x055DB994` and rejoins. If `[rcx+0x7A] & 2` is clear, it returns. If the bit is set:

```
mov rcx, structure
mov rdx, [status]
call 0x00324700
```

`0x00324700` .. `0x003248BE` is the first instruction stream in this pipeline where the structure and the object are both arguments (`rcx`, `rdx`). The bit test means it does not run for every load. Its prologue was not measured.

`0x009DFD80` itself never holds the new instance and the structure in two registers at one call boundary. `0x01B164C0` is entered with the structure in `rdx` and the file object in `rcx`, before the instance exists. `0x0407D560` is entered with the structure in `rdx` and the instance already stored at `[rcx+8]`.

### `0x020ACA30` .. `0x020ACB2D` (253 bytes)

Reached from `0x001154A0` only after classifier id `1` (the XML predicate). Prologue:

`41 57 41 56 56 57 55 53 48 83 EC 28`

| Window | Verdict |
| :--- | :--- |
| 5 bytes `41 57 41 56 56` | Safe. `push r15; push r14; push rsi`. |
| 14 bytes | Unsafe. Six pushes plus `sub rsp, 0x28` are 12 bytes. Bytes 13..14 cut the next `mov`. |

| Reg / slot | Use |
| :--- | :--- |
| `rcx` | Context. `[rcx+0x48]` and `[rcx+0x50]` are the registry key and table passed to `0x04E95F70`. |
| `rdx` | Node. `test byte [rdx+4], 0x1F` selects the hash path versus the `[node+0x68]` path. |
| `r8` | Pointer to a pointer. Replaced on success. |
| `r9` | Out pointer. Receives the result of `0x00264850`. |
| 5th (`[rsp+0x80]` after the frame) | Byte flag. XORed with 1 and combined with the null test on `[r8]`. |

On success it calls `[structure+0x10]` with `rcx = [r8]`, `rdx = node`, `r8 = result`. Return is `al = 1`. Failure writes 0 to the out pointer.

5-byte hook is the clean one on this loader. It does not see a `PSIN` buffer.

---

## 7. Not proven

- C++ names `parMember`, `parStructure`, `parManager`, `PostLoad`.
- That `0x003243E0` runs on a normal PSO load. The reader only calls it when context bit `0x01` is set, and `0x00324700` only runs when `[rcx+0x7A] & 2` is also set.
- The English name of any remapped type byte.
- The callee `0x0044EDE0` (structure `+0x09`) and `0x0541F000` (`STRF`).
- The bytes hashed by `0x04DD1900`.
- That a stored encoded-pointer index of 0 is impossible.
- Field `+0x0C` of the `PSIN` `0x10` schema record. Nothing in the walker, writer, reader, or relocator reads it.
- Runtime contents of global `0x0ABCB240`.
- A single instruction boundary inside `0x009DFD80` where the new instance pointer and the structure pointer are both incoming registers.
