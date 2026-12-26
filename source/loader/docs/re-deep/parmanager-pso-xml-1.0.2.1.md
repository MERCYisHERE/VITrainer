# RAGE metadata loader: PSO, RBF, XML (`1.0.2.1`)

Binary-verified notes for GTA VI Xbox Series `1.0.2.1` (`game_scarlett_master.exe`, `ImageBase = 0x140000000`, `SizeOfImage = 0x0B06D000`, `TimeDateStamp = 0x6AF783D4`). RVAs below are title-image RVAs. Virtual addresses in the dumps are `0x140000000 + RVA`.

The shipping image has **no** `parManager`, `parStructure`, `parMember`, `parTree`, `parCodeGen`, `LoadObject`, `LoadFromStructure`, `PSIN`, `PSCH`, `PSIG`, or `PSSO` C strings, and no MSVC RTTI (`.?AVpar...`). Names in this note are roles recovered from code. Where a RAGE name is only a role label, it is marked inferred.

`.text` `0x1000` / raw `0x400`. `.rdata` `0x5F41000` / raw `0x5F3FE00`. `.data` `0x67E2000` (raw size `0x622E00`; the rest is zero-filled, so singleton slots are not present as file bytes).

---

## Answer: text XML is compiled in

**Yes.** A non-PSO path is in the shipping exe. It is not stripped. It does **not** auto-detect `<?xml` by scanning for that 5-byte string (that sequence is absent from `.text`). Detection is:

1. File/buffer magic `PSIN` goes to the binary PSO reader.
2. Anything else, on the file entry, goes to a text loader.
3. That loader asks a format registry. The registry's XML predicate accepts a leading `<` (`0x3C`), including up to three leading `0x20` spaces. JSON (`{`), RBF (`RBF0`), and PSO (`PSIN`) are sibling predicates in the same registry.

A second, buffer-only entry returns immediately on a non-`PSIN` buffer unless a flag bit on the context object is set.

`RSC8` is a third file magic, and that arm does **not** call the PSO or text loaders.

---

## 1. Format registry (startup table builder)

`0x05A7DE40` .. `0x05A7E0A5` (613 bytes). Prologue (16 bytes):

`41 57 41 56 56 57 53 48 81 EC 80 01 00 00 65 48`

Win64: `rcx` is the registry object (`rsi`). It builds stack records and passes them to `0x05A7E0B0` (`add rcx, 0x18`, then stores `edx` as a type id) or `0x05A7E0D0`.

| Type id (`edx`) | Name string | Name VA | Magic predicate | What the predicate accepts |
| ---: | :--- | :--- | :--- | :--- |
| 1 | `xml` | `0x0677FDD0` | `0x0135A3B0` | After a byte-fixup, first byte `0x3C` (`<`), or `<` preceded by 1..3 spaces. Compare at `0x0135A44E`: `81 F9 00 00 00 3C` (`cmp ecx, 0x3C000000`), then `0x203C0000`, `0x20203C00`, `0x2020203C`. |
| 2 | `json` | `0x0677ED59` | `0x0135A2A0` | Same shape for `{` (`0x7B`). `cmp eax, 0x7B000000` at `0x0135A341`. |
| 3 | `rbf` | `0x067816A7` | `0x0135A290` | `cmp ecx, 0x30464252` then `sete al`. On-disk bytes `52 42 46 30` (`RBF0`). No bswap. |
| 4 | `pso` | `0x0677E805` | `0x0065A970` | `cmp ecx, 0x4E495350` then `sete al`. On-disk bytes `50 53 49 4E` (`PSIN`). No bswap. |

`0x0135A290` and `0x0065A970` have no `.pdata` row. Bytes:

- RBF: `81 F9 52 42 46 30 0F 94 C0 C3`
- PSIN: `81 F9 50 53 49 4E 0F 94 C0 C3`

Classifier `0x0135A200` .. `0x0135A28E`. The registry pointer is loaded from global RVA `0x0ABCD240` (instruction `48 8B 0D AF 7B AB 0A` at VA `0x14011568A`). Layout used by the walker:

- `+0x18` pointer array
- `+0x20` `int32` count
- each node: `+0x00` `int32` id (returned on match), `+0x08` optional context, `+0x10` predicate (`al` nonzero = match; if `+0x08` is set the predicate is `call rax` with `edx = magic`), `+0x40` next node

The array is walked, then `+0x40`, until a predicate returns nonzero. Return is the id, or `-1`.

The global lives in zero-filled `.data`. The pointer value and the heap nodes are filled at runtime. **Needs live verification** for the call that invokes `0x05A7DE40`.

`RBF0` also exists as a C string at VA `0x146789640` (RVA `0x06789640`). The only code reference writes those 4 bytes (`0x0065A10`, `mov r8d, 4`, call `0x04DA7DB0`). That is a writer, not the detector.

---

## 2. File entry (path in, object out)

`0x01621AE0` .. `0x01621CF1` (529 bytes). This is the path-taking loader.

Prologue (16 bytes): `41 57 41 56 41 55 41 54 56 57 55 53 48 81 EC 38`

| Reg at entry | Use |
| :--- | :--- |
| `rcx` | Context object. Forwarded as `rcx` into both the PSO and text loaders. |
| `rdx` | `void**` out. Stored through `rbx`. Cleared to 0 before the magic test. |
| `r8` | Path / name buffer (`r15`). |
| `r9` | Status block (`rdi`). On open failure the function zeroes an `xmm` at `[r9]` and dwords at `+0x78` and `+0x7B`. |

Direct `E8` sites include `0x00CC0A3F`, `0x015E04BB`, `0x01957445`, `0x01621ABA` (internal), and others (59 rip-relative disp32 hits; not all are `call`).

Flow:

1. `call 0x00643CD0`, then `call 0x00048C90` with `r9b = 1` and `rdx = name`. Null means open failed.
2. Read 4 bytes via `0x051D2260` (`r8d = 4`) into a stack dword. Seek back to 0 with `0x00115720`.
3. `movbe` the dword back to memory and `bswap` the register (`45 0F 38 F1 2C 24` then `41 0F CD` at `0x01621B5C`).
4. Two `call qword ptr [rip+...]` checks against `memory:` (VA `0x146788821`, length 7) and `growbuffer:` (VA `0x14678896D`, length 11). These are device prefixes, not extensions. They only change `bpl` (how a `PSIN` file is pulled into a buffer).
5. Magic on the **swapped** dword:

| Swapped value | On-disk first 4 bytes | Arm |
| :--- | :--- | :--- |
| `0x38435352` | `38 43 53 52` | `0x01621BFF`: `mov byte [status+0x78], 0`, then return. Does not call PSO or text. |
| `0x5053494E` | `50 53 49 4E` (`PSIN`) | PSO: `call 0x009DF9D0`. |
| anything else | includes `<`, `RBF0`, `{`, `<?xml` | `call 0x0128B870` then `call 0x009E00C0`. |

`PSIN` plus `bpl == 0` reads the whole stream (`0x00048A50` size, `0x04F97130` alloc, `0x051D2260` copy) and still calls `0x009DF9D0`. `bpl != 0` calls `0x012DA520` first; `eax == 2` skips the alloc.

There is no separate `RBF0` compare in this function. `RBF0` falls into `0x009E00C0`, and the registry predicate above is what names it.

### Hook

5-byte: **unsafe**. `41 57 41 56 41` splits `push r13` (`41 55`).

14-byte: **unsafe**. Eight pushes are 12 bytes; byte 13 is `48` of `sub rsp, 0x138`.

A 12-byte detour covers exactly the eight pushes. A thunk that does not need to patch this prologue is safer: hook a `call 0x01621AE0` site, or hook `0x009E00C0` / `0x009DF9D0`.

---

## 3. Buffer entry (bytes already in memory)

`0x009DF920` .. `0x009DF9CC` (172 bytes).

Prologue (16 bytes): `41 56 56 57 53 48 81 EC 38 01 00 00 41 81 38 50`

The last two bytes are the start of `cmp dword ptr [r8], 0x4E495350`.

| Reg / slot | Use |
| :--- | :--- |
| `rcx` | Context. `test byte [rcx+8], 2` gates the non-PSIN arm. |
| `rdx` | Out pointer. `mov qword [rdx], 0` before the branch. |
| `r8` | Data. First dword compared to `PSIN` (`0x4E495350`) with **no** bswap. |
| `r9` | Length (`movsxd r9, r9d` on the fallback). |
| 5th (`[rsp+0x28]` at entry, `[rsp+0x180]` after the frame) | Pointer forwarded into `0x014E7EB0`. |
| 6th (`[rsp+0x30]` / `[rsp+0x188]`) | Forwarded into the PSO reader and into `0x009E00C0` as `r9`. |

24 direct calls, including `0x01BA814E`, `0x0222154A`, `0x0284F2E5`, `0x02AF841C`, `0x02F68BE8`, `0x054434F8`, `0x05A7802E`.

- Equal to `PSIN`: `call 0x009DF9D0`, return.
- Not equal and bit `0x02` of `[rcx+8]` clear: return. Out stays null. **No XML parse.**
- Not equal and the bit set: `0x014E7EB0` (256-byte stack buffer), `0x00643CD0`, `0x00048C90`, then `0x009E00C0`.

### Hook

5-byte: **safe**. `41 56 56 57 53` is `push r14; push rsi; push rdi; push rbx`.

14-byte: **unsafe**. It cuts through `sub rsp, 0x138` and into the `cmp`.

This function does not receive a path. Filename-based patches belong on `0x01621AE0` or on its callers.

---

## 4. PSO reader and text reader

### PSO

`0x009DF9D0` .. `0x009DFC28` (600 bytes). Prologue: `41 57 41 56 41 55 41 54 56 57 55 53 48 83 EC 58`

Called from `0x009DF949` and `0x01621C9B`. Allocates `0xF0` bytes (`0x009DFC30` -> `0x04F97130`), calls `0x00788CB0`, then `0x009DFD80`. Header dword `4` is passed on the stack (`mov dword [rax], 4` at `0x009DFAB9`). Frees with `mov edx, 0xF0` / `0x04D9C130`.

`0x009DFD80` .. `0x009E00B5` (821 bytes). Also called from `0x00465C7B` and `0x023CA63A`.

5-byte and 14-byte on `0x009DF9D0` both split instructions (`push r13` / `sub rsp, 0x58`). Same pattern as the file entry.

### Text / tree

`0x009E00C0` .. `0x009E05CA` (1290 bytes). Prologue: `41 57 41 56 41 55 41 54 56 57 55 53 48 83 EC 78`

`rcx` context, `rdx` out, `r8` stream, `r9` status. Clears `[rdx]`.

- `[rcx+8] & 0x10` and both a pointer at `[status]` and `r15` nonzero: `call 0x040795F0` and skip the normal parse.
- Else `call 0x001154A0` (the real parse).
- On success, writes the object pointer, sets `[status+8]` and `[status+0x78]` to 1, copies a second pointer to `[status+0x20]`.
- `[rcx+8] & 0x01`: `call 0x003243E0` with `(object, status)`. Closest static site to a post-load fixup. Body is 168 bytes (`0x003243E0` .. `0x00324488`). **Field effects need live verification.**
- `[rcx+0x0C] == 1` and `[rcx+0x10] == 2` toggle `0x04EC6720` / `0x04EC6670` (same pair used as a lock elsewhere).

`0x001154A0` .. `0x00115664` (452 bytes). Prologue: `41 57 41 56 41 55 41 54 56 57 55 53 48 81 EC 38`

1. `call 0x00115670`. If `al != 0`, build a side buffer (`0x0128B870`, `0x019F7C90`) and `call 0x020ACA30`.
2. Else `call 0x00115900` to get a block, then `call 0x00115800`.

`0x00115670` reads 4 bytes (`0x001156D0` -> `0x051D2260`), seeks to 0, calls `0x0135A200` on the registry global, and returns `al = 1` iff the classifier returned `1`. **Id 1 is the XML predicate.** So the side path `0x020ACA30` is the XML-id path. Other ids, including RBF (`3`) and a failed match (`-1`), stay on `0x00115800`.

5-byte / 14-byte on `0x009E00C0` and `0x001154A0`: both **unsafe** (same split-push / split-`sub` as the file entry).

---

## 5. Context object (inferred `parManager`)

No `sm_Instance` symbol and no pointer-width slot whose file bytes are a vtable to this code. Callers pass the object in `rcx`. Proven fields:

| Offset | Evidence |
| :--- | :--- |
| `+0x00` | `mov r15, [rdi]` in `0x009E0253`. Null vs non-null becomes bit `0x12` of a TLS flag word. |
| `+0x08` | Bit `0x01`: post call `0x003243E0`. Bit `0x02`: buffer API may parse non-`PSIN`. Bit `0x10`: alternate `0x040795F0`. |
| `+0x0C` | `cmp dword, 1` around the `0x04FC99C0` / lock pair. |
| `+0x10` | `cmp dword, 2` chooses `0x04EC6720`. |
| `+0x68` | Fallback TLS state pointer (`lea rcx, [r14+0x68]` in `0x001154F5`). |

Qword global RVA `0x0ABBD240` is read at VA `0x1409E00DF` (`4C 8B 35 5A D1 1E 0A`) and `0x68` is added when the TLS slot at `gs:[0x58] -> +0x1258` is empty. **Not proven** to be `parManager::sm_Instance`. A second qword at RVA `0x0ABBD340` is read the same way inside `0x009DF9D0` (`4C 8B 25 4F D8 1E 0A` at VA `0x1409DFAEA`).

---

## 6. Structure object used by the PSO writer

`0x04083410` .. `0x0408376F` writes a `PSIN` blob (`C7 07 50 53 49 4E` at `0x04083468`). `r14` is the source object; `rax = [r14]` is the descriptor.

Proven descriptor fields (the RAGE name `parStructure` is inferred):

| Offset | Width | Use |
| :--- | :--- | :--- |
| `+0x28` | `qword` | Pointer. Count at `+0x48` (`u16`). Writer copies `count << 5` bytes (`0x20` stride). |
| `+0x38` | `qword` | Pointer. Count at `+0x4C` (`u16`). Writer copies `count << 4` bytes (`0x10` stride) immediately after the `PSIN` dword. |
| `+0x48` | `u16` | Count for the `+0x28` array. |
| `+0x4C` | `u16` | Count for the `+0x38` array. |

The `0x10`-stride array is the one placed in the PSO member table. Per-record fields (name hash, object offset, type enum) are **not** decoded. Do not guess them.

After that table the writer stores `movbe dword [rdi+4], size` and writes `0x4843534C` (`4C 53 43 48`, ASCII `LSCH`) at `0x040834E3`.

`PSCH` as immediate `0x50534348` occurs at VA `0x14407E7FF` and `0x14407EE66`. `PSIG` `0x50534947` at `0x14407E847` and `0x14407EE73`. `PSIN` big-endian immediate `0x5053494E` at `0x14407E911` and `0x14407EF49`. Those sites were not fully disassembled. They are **not** the load dispatch in section 2. `PSSO` / `PSCH` / `PSIG` as LE immediates were not found in `.text`.

---

## 7. Tuning and metadata paths (`.rdata`)

Present as C strings. A rip-relative disp32 to the string VA was found at the listed site.

| VA | RVA | Text | Referenced from |
| :--- | :--- | :--- | :--- |
| `0x14677CE27` | `0x0677CE27` | `%sdata/tune/%s.%s` | disp at `0x033B68B0` (inside `0x033B6800` .. `0x033B69A7`) |
| `0x146785C89` | `0x06785C89` | `%sdata/tune/%s.meta` | disp at `0x033B6926` (same function) |
| `0x146785C9D` | `0x06785C9D` | `pso.meta` | many disp32 hits (50). Not each classified. |
| `0x146785C03` | `0x06785C03` | `common:/data/control/prompts.meta` | `0x05A74347` |
| `0x146785C25` | `0x06785C25` | `common:/data/audio/speechevents.meta` | `0x05A2DF84` |
| `0x146785C4A` | `0x06785C4A` | `common:/data/ModelTagMappings.meta` | `0x05915834`, `0x027630D6` |
| `0x146785C6D` | `0x06785C6D` | `common:/data/ModelTags.meta` | `0x05915794`, `0x0276305D` |
| `0x146785CAC` | `0x06785CAC` | `common:/data/ai/weapons/fullbodyweaponanimcontrollerdata` | string only; xref not walked |
| `0x14677FD6C` | `0x0677FD6C` | `common:/data/levels/%s/dlclist.xml` | `0x01E196D4` |
| `0x14677FD8F` | `0x0677FD8F` | `legal/%s/%s_%s.xml` | `0x032414FF` |
| `0x14677FDA2` | `0x0677FDA2` | `commercedata.xml` | `0x03EC27CD` |
| `0x14677FDB3` | `0x0677FDB3` | `config/waveslots2.xml` | `0x01D0B7DE` |
| `0x14677FDC9` | `0x0677FDC9` | `setup2.xml` | `0x0275836A`, `0x02759FFE`, `0x02757FD3` |
| `0x1467884E3` | `0x067884E3` | `<?xml version="1.0" encoding="ISO-8859-1"?>...` | speech SSML sample, not the parser |
| `0x14678D058` | `0x0678D058` | `<?xml version="1.0" encoding="UTF-8"?>` | writer template |

No `.ymt` bytes in `.rdata` or `.data`. No path string containing `wanted`, `witness`, `handling`, or `law/` as a metadata file. `dispatchEvent` at `0x14677A2C8` is a bare token, not a path. Wanted / dispatch / handling structure names are **not in the image as text**. Hashes for those structures need a live heap walk (methods doc, section 1).

---

## 8. Hook choices for layered patch and live reload

| Goal | RVA | 5-byte | 14-byte | Args |
| :--- | :--- | :--- | :--- | :--- |
| Patch by path, both `.meta` text and `PSIN` | `0x01621AE0` | no | no | `rcx` ctx, `rdx` out, `r8` path, `r9` status |
| Patch a memory buffer | `0x009DF920` | yes | no | `rcx` ctx, `rdx` out, `r8` bytes, `r9` length |
| Sit on PSO only | `0x009DF9D0` | no | no | same buffer/out shape as its caller |
| Sit on text / XML / RBF fallthrough | `0x009E00C0` | no | no | `rcx` ctx, `rdx` out, `r8` stream, `r9` status |
| Sit on the XML-id arm only | `0x020ACA30` | not checked | not checked | reached only when classifier id is 1 |
| Post-load when ctx bit `0x01` is set | `0x003243E0` | not checked | not checked | `rcx` object, `rdx` status |

Prefer the one clean prologue: **`0x009DF920`**, 5 bytes, for buffers that already went through `PSIN` detection. For files, patch a direct `call 0x01621AE0` (the `E8` is 5 bytes) instead of the body.

Reload of one field is not a single exported setter. The practical static hook is the text or PSO loader, then mutate the returned object. Member offset inside that object requires the `0x10`-stride descriptor at structure `+0x38`, which is not decoded here.

---

## 9. Not proven

- Symbol `rage::parManager::sm_Instance`, `LoadObject`, `LoadObjectPtr`, `LoadTree`, `FindStructure`, `RegisterStructure`, `parStructure::PostLoad`.
- `parMember` name-hash / offset / type field layout.
- That `0x003243E0` is `PostLoad`.
- Any wanted, witness, crime, handling, or weapons **tuning file name** beyond the one weapons controller string in section 7.
- Runtime contents of `0x0ABCD240` and `0x0ABBD240`.
