# PSIN `LSCH` / `LENM` layout (`1.0.2.1`)

Binary-verified layout for GTA VI Xbox Series `1.0.2.1` (`game_scarlett_master.exe`, `ImageBase = 0x140000000`, `SizeOfImage = 0x0B06D000`). RVAs are title-image RVAs. This note is the on-disk record layout and the decode rules that turn a `PSIN` blob into structured fields. Chunk walking and the `PSCH` byte-swap are proved in `pso-schema-format-1.0.2.1.md`. Field names below are role labels. The image has no `LSCH` / `LENM` C strings.

`.text` raw is at file offset `0x400` for RVA `0x1000`.

Checked against `0x020ACB90` (relocator), `0x04083410` (writer), `0x0407C850` (`PSCH` swap), `0x0407F250` (enum fill), `0x05B60E90` (member fill), `0x002948A0` (type remap), and `0x04DA2620` (type-info row). The same rules were run on CHKS-verified blobs from `data.rpf` and `levels.rpf`.

---

## Answer

A stored metadata blob is a chain of big-endian chunk headers (`magic` ASCII, `u32` size including the 8-byte header). Two chains occur in `1.0.2.1` archives:

| Chain | When |
| :--- | :--- |
| `PSIN`, `LSCH`, `LENM`, `LSNS`, `LGID`, `LRSC`, `CHKS` | Local schema. `LRSC` holds the counts. `LSCH` / `LENM` are the runtime tables with pointers replaced by a fill qword. |
| `PSIN`, `PMAP`, `PSCH`, `PSIG`, optional `STDN`, `STNS`, `CHKS` | Portable schema. `PSCH` is the pre-swap directory. `STDN` is legal and often absent. |

`CHKS` is 20 bytes. The `u32` at `CHKS+8` is the whole blob length. The `u32` at `CHKS+12` is the `0x3FAC7125` hash. The `u32` at `CHKS+16` is the platform tag `0x7A707070` on every verified blob. Bytes `CHKS+8` through `CHKS+15` are treated as zero while hashing. Each byte is added as a signed 8-bit value, then `h += h<<10; h ^= h>>6`. The tail is `h += h<<3; h ^= h>>11; h += h<<15`.

`common.rpf` (6,642,192 bytes) has 204 zlib pages on a 4096-byte grid and zero `PSIN` heads. `data.rpf` has 2,106 `PSIN` heads: 1,949 continue with `LSCH`, 46 continue with `PMAP`. `levels.rpf` at file `0x1D000` is a CHKS-valid `LSCH` blob (6,928 bytes, 2 structs, empty `LENM`).

---

## 1. `LRSC` counts

Chunk size on disk is `0x58` (`00 00 00 58` stored by `mov dword` at `0x040836ED`, so `movbe` reads `0x58`). Payload is `0x50` bytes and is descriptor `+0x10` with the qwords at descriptor `+0x28`, `+0x30`, `+0x38`, `+0x40`, and `+0x50` replaced by `0xBBBBBBBBBBBBBBBB`.

Little-endian counts, relative to the `LRSC` payload:

| Offset | Width | Meaning |
| :--- | :--- | :--- |
| `+0x38` | `u16` | Structure count. Descriptor `+0x48`. |
| `+0x3A` | `u16` | Enum count. Descriptor `+0x4A`. |
| `+0x3C` | `u16` | `PSIN` schema-record count. Descriptor `+0x4C`. |

`0x020ACB90` reads those three words after copying the payload, then fixes the `0xAA` / `0xEE` pointer qwords so they point at the trailing arrays.

---

## 2. `PSIN` schema records and instance bytes

Payload starts at `PSIN+8`. `schema_count` records, stride `0x10` (writer `shl r15d, 4` at `0x04083481`):

| Offset | Width | Meaning |
| :--- | :--- | :--- |
| `+0x00` | `u32` | Structure name hash. Equals `LSCH` record `+0x00`. |
| `+0x04` | `u32` | Instance size in bytes. `align16` is `(size + 0x0F) & ~0x0F`. |
| `+0x08` | `u64` | `0xAAAAAAAAAAAAAAAA` on disk. Relocator writes the instance pointer here. |

Instance bytes start at `align16(schema_count * 0x10)` from the payload, then each instance is packed at that alignment. Record `i` is the instance whose structure hash is record `+0x00`. Match it to the `LSCH` struct with the same hash and read each member at `instance + member.offset`.

Encoded child pointers (runtime types `0x50`..`0x5E`, switch at `0x05161330`): the `u64` at the field is an index in the low 20 bits (`& 0xFFFFF`) and a byte offset in bits `[20, 56)` (`bextr` control `0x2414`). The index selects `schema[index]` (the load is `table + (index<<4) - 0x10`, so index 0 addresses 16 bytes before the table). Add the extracted offset to the `u64` at that schema record `+8`. Types `0x52`, `0x56`, `0x58`, `0x5A` take the qword at field `+0`. Types `0x5C` and `0x5E` take the qword at field `+8`.

---

## 3. `LSCH` structure and member records

`LSCH` payload is the runtime structure array, then the member arrays in the same order. Structure stride is `0x20` (`0x040834F9` `shl r15d, 5`, relocator `add rdx, 0x20`). Member stride is `0x10` (`u16` at record `+0x1E` shifted left by 4).

Structure record:

| Offset | Width | Meaning |
| :--- | :--- | :--- |
| `+0x00` | `u32` | Structure name hash. `PSCH` directory key. |
| `+0x04` | `u32` | Aux hash. Also stored in `PSIG`. The filler writes 0; later fixup stores this hash. |
| `+0x08` | `u8` | Definition byte `+1`. |
| `+0x09` | `u8` | Result of `0x0044EDE0`. |
| `+0x0A` | `u16` | Zero in verified blobs. |
| `+0x10` | `u64` | `0xAAAAAAAAAAAAAAAA` on disk. Points at this struct's member array after relocate. |
| `+0x18` | `u32` | Instance byte size. |
| `+0x1C` | `u16` | Definition word `+8`. |
| `+0x1E` | `u16` | Member count. |

Member record (runtime, after `0x002948A0`):

| Offset | Width | Meaning |
| :--- | :--- | :--- |
| `+0x00` | `u32` | Member name hash. `0x0407D5BF` ignores the member when this is `< 0x1000`. Those rows are schema markers (the extra dword is the owning struct hash) and are not instance fields. |
| `+0x04` | `u32` | Byte offset in the instance. Built as `((schema_byte5 >> 6) << 16) \| bswap16(schema_byte6)`. |
| `+0x08` | `u8` | Runtime type. Output of `0x002948A0`. |
| `+0x09` | `u8` | Subtype for high nibbles 4 and 5. |
| `+0x0A` | `u16` | Packed low 12 bits for high nibbles 5 and 6. |
| `+0x0C` | `u32` | Struct hash, enum hash, or two `u16`s. For runtime `0x62` this is the `LENM` enum hash. For runtime `0x05` / `0x07` it is the target structure hash. |

`PSCH` kind `0` is this structure. On disk, before `0x0407C850`, the definition is: kind byte, flags byte, big-endian member count at `+2`, big-endian `u32` at `+4` (becomes size), big-endian `u16` at `+8`, then members at `+0x0C` with stride `0x0C`. Member on disk: big-endian name hash, type byte, offset-high byte (top 2 bits) plus remap selector (low 6 bits), big-endian low 16 bits of the offset, then either one big-endian `u32` (when `(type \| 2) == 0x0E`) or two big-endian `u16`s.

---

## 4. `LENM` enum records

Enum stride is `0x18` (`u16` count times 3 qwords: `lea eax, [rsi*8]; lea r15, [rax+rax*2]` at `0x0408355E`). Trailing value arrays follow the table. Each value run is `count << 4` bytes. The pointer qword is `0xEEEEEEEEEEEEEEEE` on disk.

| Offset | Width | Meaning |
| :--- | :--- | :--- |
| `+0x00` | `u32` | Enum name hash. |
| `+0x04` | `u32` | Aux hash (same role as the struct aux). |
| `+0x08` | `u64` | `0xEEEEEEEEEEEEEEEE` on disk. |
| `+0x10` | `u16` | Value count. |
| `+0x12` | `u8` | Definition byte `+1`. |

Value, stride `0x10`, proved on real blobs (small integers 0, 1, 2, … and a distinct name hash):

| Offset | Width | Meaning |
| :--- | :--- | :--- |
| `+0x00` | `i64` | Integer value. |
| `+0x08` | `u32` | Value name hash. |
| `+0x0C` | `u32` | Zero. |

`PSCH` kind `1` is the portable form. Word at definition `+2` is the count. Records of `0x10` start at definition `+4`: a big-endian `u32` and a big-endian `u64`. After `0x0407F250` the `u64` is the value and the `u32` is the name hash, which is the layout above.

A verified `PMAP` blob (`data.rpf+0x1AD3E000`, 5,852 bytes, CHKS match) has `PSCH` count 10: kind `0` four times and kind `1` six times.

---

## 5. `PMAP`, `PSIG`, `STDN`, `STNS`, `LSNS`, `LGID`

`PMAP` is required by `0x0407E700` when no `LRSC` payload is present. On the verified blob the chunk is `0x68` bytes. The payload begins with a big-endian count and then records whose hashes repeat `LSCH` structure hashes (`0x06A04D25` is both a `PMAP` entry and a `PSIN` schema hash). The walker stores the header at file-object `+0x30` and the full size at `+0x38`. It does not parse the records itself.

`PSIG` is accepted and not stored on the file object. Payload on the verified blob is `0x28` bytes: ten little-endian `u32` aux hashes, one per `PSCH` definition (struct aux and enum aux).

`STDN` (`53 54 44 4E`) is a legal chunk. The walker does not store it. It was absent on the verified `PMAP` blob, which goes `PSIG` then `STNS`.

`STNS` and `LSNS` share a payload prefix, little-endian: `u32` count, `u32` flags `0x00010101`, `u32` byte length, then that many opaque bytes. Verified `LSNS` payloads match `12 + length`. The bytes are not ASCII names. Writer copies `LSNS` from descriptor `+0x40` only when the writer flag byte is clear (`0x040835BF`).

`LGID` payload length is `([u32 at payload] << 4) \| 4` (`0x04083658`). A chunk size of 8 means an empty payload. Verified local blobs use the empty chunk.

---

## 6. Type remap `0x002948A0`

`dl` is the on-disk type byte. `r8b` is the low 6 bits of the next schema byte. The function writes one byte to `[rcx]` and returns. Any input that misses the switches writes `0`.

Direct map (no `r8`), disk byte to runtime byte:

| Disk | Runtime | Disk | Runtime | Disk | Runtime | Disk | Runtime |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `0x00` | `0x01` | `0x01` | `0x10` | `0x02` | `0x11` | `0x03` | `0x12` |
| `0x04` | `0x13` | `0x05` | `0x14` | `0x06` | `0x15` | `0x07` | `0x21` |
| `0x11` | `0x36` | `0x12` | `0x38` | `0x13` | `0x31` | `0x14` | `0x33` |
| `0x15` | `0x34` | `0x16` | `0x35` | `0x17` | `0x36` | `0x18` | `0x38` |
| `0x19` | `0x22` | `0x1A` | `0x02` | `0x1B` | `0x03` | `0x1C` | `0x16` |
| `0x1D` | `0x17` | `0x1E` | `0x20` | `0x1F` | `0x16` | `0x20` | `0x17` |
| `0x21` | `0x23` | `0x22` | `0x08` | `0x23` | `0x30` | `0x24` | `0x34` |
| `0x25` | `0x39` | `0x27` | `0x0D` | `0x28` | `0x32` | `0xC8` | `0x44` |
| `0xC9` | `0x49` | `0xCA` | `0x5C` | `0xCB` | `0x52` | `0xCC` | `0x73` |
| `0xCD` | `0x75` | `0xCE` | `0x71` | | | | |

`0x08`, `0x09`, and `0x0A` return `0`.

Indexed by `r8` (out of range returns `0`):

| Disk | Runtime bytes by `r8` |
| :--- | :--- |
| `0x0B` | 16 bytes at RVA `0x065A1E80`: `40 42 42 44 45 47 49 4A 4A 4A 4B 4D 4D 4E 4F 4F` |
| `0x0C` | `05 07 07 07 07 0C 0A` for `r8` `0..6` |
| `0x0D` | 13 bytes at RVA `0x065A1E90`: `52 53 50 58 50 56 5A 5A 5A 00 5C 54 5E` |
| `0x0E` | `69 62 61 60` for `r8` `0..3` |
| `0x0F` | `65 64 63 67 68` for `r8` `0..4` |
| `0x10` | `00 71 73 75` for `r8` `0..3` (`r8 == 0` yields `0`) |
| `0x26` | `r8 == 0` yields `0x76`, `r8 == 1` yields `0x77` |

Names below are the width class measured on the 40 `data.rpf` blobs (gap from this member's offset to the next real member, or to the struct size). The disk byte is the `0x002948A0` input that produces that runtime byte.

| Runtime | Disk source | Width on real structs | Read as |
| :--- | :--- | :--- | :--- |
| `0x01` | `0x00` | 1 (830 exact; larger gaps are tail padding) | 1-byte field. The bool/byte slot. |
| `0x05`, `0x07` | `0x0C` | 8 | Struct reference. `extra` is the target struct hash. |
| `0x13` | `0x04` | 2 | `u16` |
| `0x14` | `0x05` | 4 | `i32` |
| `0x15` | `0x06` | 4 | `u32` |
| `0x21` | `0x07` | 4 (1,551 of 1,553) | `f32` |
| `0x31` | `0x13` | 16 | 16-byte vector (`vec4`) |
| `0x42` | `0x0B` via table B | 8 | String pointer |
| `0x4A` | `0x0B` via table B | 4, else pad to 8 | Hash / short string |
| `0x52` | `0x0D` via table A | 16 | Array header |
| `0x5C` | `0x0D` or `0xCA` | 16 | Pointer array (`0x0516135B` encoded pointer) |
| `0x62` | `0x0E`, `r8 == 1` | 4 | Enum. `extra` is the `LENM` hash. |
| `0x65` | `0x0F`, `r8 == 0` | 8 (281), sometimes 16 | Bitset |
| `0x71` | `0x10` with `r8 == 1`, or `0xCE` | 24 | Map header. High nibble 7 stores two `u16`s at `+0x0C` and `+0x0E`. |

No runtime type in these blobs has a dominant width of 12. Disk `0x08` / `0x09` / `0x0A` do not survive the remap, so a `vec3` is not a first-class member type here. Use `0x21` for a float and `0x31` for a 16-byte vector.

High nibble of the runtime type selects the extra `u16` / `u32` stores in `0x05B60E90` (jump table RVA `0x0676402C`). Nibble 0 copies a `u32` only when the runtime byte is `5`. Nibbles 4 and 8 copy a `u16` and a subtype byte. Nibble 5 splits a word into a 4-bit subtype and a 12-bit field. Nibbles 6 and 7 are the bitset and map paths.

---

## 7. Decode procedure

1. Walk chunk headers. Stop at `CHKS`. Require `CHKS` size `20`, the length dword equal to the buffer, and the `0x3FAC7125` hash.
2. If the second chunk is `LSCH`, read the three `u16` counts at `LRSC` payload `+0x38`.
3. Parse `schema_count` records of `0x10` from `PSIN+8`. Instance `i` begins at `align16(schema_count * 0x10)`, then advances by `align16(size)`.
4. Parse `struct_count` records of `0x20` from `LSCH+8`, then that many member runs of `count * 0x10`.
5. Parse `enum_count` records of `0x18` from `LENM+8`, then value runs of `count * 0x10` (`i64`, name hash, zero).
6. Drop members whose name hash is `< 0x1000`.
7. For each schema record, find the struct with the same name hash. Emit each remaining member at `instance + offset`, using the width table. When the runtime type is `0x62`, look up `extra` in the enum table. When it is `0x05` or `0x07`, look up `extra` in the struct table. When it is `0x50`..`0x5E`, resolve the encoded pointer through the schema array.
8. If the second chunk is `PMAP`, byte-swap `PSCH` with `0x0407C850` (count at `+8`, 8-byte directory at `+0x0C`, kind byte at the directory offset). Kind `0` becomes section 3. Kind `1` becomes section 4. `PSIG` is the parallel aux-hash list.

---

## 8. What the blobs contained

Forty CHKS-valid `LSCH` blobs from the start of `data.rpf` (file `0x13000` through `0x6A000`): 1,620 structs, 11,510 members, 513 enums, 2,122 enum values.

`data.rpf+0x13000` (2,568 bytes, counts 6 / 6 / 7). Five structs:

| Struct hash | Bytes | Members | Notes |
| :--- | ---: | ---: | :--- |
| `0xF1C424E4` | 32 | 4 | One real member at offset 8, runtime `0x71`. |
| `0xEDAF33B4` | 88 | 23 | Enum member `0xE8D0BBF5` points at enum `0xF27FC51A` (5 values). |
| `0x00000100` | 96 | 2 | Marker struct. Schema size 96. |
| `0x1638FDAA` | 20 | 5 | Instance 0: hash `0xF249CB70` = `0x474E2A30`, `i32` at +4 is 0, byte at +16 is `0xB0`. |
| `0x06A04D25` | 64 | 22 | Two enum members (`0x3D73EB02`, `0xEFE999B9`) and a `0x62` at offset `0x28` (`0x08E32932`). |

Enum `0xF27FC51A` values are `(0, 0x9CB65B34)`, `(1, 0x7C9D06A2)`, `(2, 0xD7D5A29E)`, `(3, 0x99EC9737)`, `(4, 0xB3470E1C)`.

`levels.rpf+0x1D000` matches the same `LSCH` record layout (2 structs, `LENM` chunk size 8).
