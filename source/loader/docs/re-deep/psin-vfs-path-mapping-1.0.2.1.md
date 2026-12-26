# PSIN VFS path mapping (`1.0.2.1`)

`game_scarlett_master.exe`, build `1.0.2.1`. RVAs are title-image RVAs (8 hex digits). Machine-readable summary: [psin-vfs-path-mapping-1.0.2.1.json](psin-vfs-path-mapping-1.0.2.1.json).

The external offset map is `D:\Temp\gta6-decoded-xmls\vfs_path_map.json`. It is scratch. It is not part of this tree.

## Tune path builder

`0x033B6800` is the only function that references `%sdata/tune/%s.%s` (`0x033B68AD`, string `0x0677CE27`) and `%sdata/tune/%s.meta` (`0x033B6923`, string `0x06785C89`). It lowercases the formatted buffer before returning it.

The device prefix is not a C string. It is an add-cipher built on the stack, then passed as the first `%s`. The caller's `rcx` is the second `%s` (the stem). At the only caller, `0x01B56690`, that stem is the pointer at argument `+0x08`. It is not an immediate.

| `r8d` | Built prefix | Format | Result | Call |
| :--- | :--- | :--- | :--- | :--- |
| `1` | `commoncrc:/` | `%sdata/tune/%s.meta` | `commoncrc:/data/tune/%s.meta` | `0x01B5680A` |
| `2` | `common:/` | `%sdata/tune/%s.meta` | `common:/data/tune/%s.meta` | none |
| other | `platformcrc:/` | `%sdata/tune/%s.%s` | `platformcrc:/data/tune/%s.zmt` | `0x01B56700` |

The third `%s` on the `other` arm is the literal `zmt`. Both direct calls pass a runtime stem. Immediate stems recovered from those calls: **0**. Concrete path templates recovered from this builder: **3**.

## `pso.meta` xrefs

String `pso.meta` is at `0x06785C9D` (file offset `0x06784A9D`). Instruction references that survive a capstone check: **42** `lea` and **1** `mov`. The `lea` sites are extension probes. Each probe walks a fixed suffix list (`zmt`, `meta`, `pso.meta`, `xml`, `json`) against a stem already in a register. The stem is a caller object field, not a rip-relative C string. Widening each probe to its function and to its direct callers did not yield a filename immediate.

`pso.meta` is an extension token. It is not a VFS directory.

## Plaintext next to that string

These four literals sit in the same `.rdata` run. They are full paths. They are not arguments of `0x033B6800`.

| RVA | Path |
| :--- | :--- |
| `0x06785C03` | `common:/data/control/prompts.meta` |
| `0x06785C25` | `common:/data/audio/speechevents.meta` |
| `0x06785C4A` | `common:/data/ModelTagMappings.meta` |
| `0x06785C6D` | `common:/data/ModelTags.meta` |

## `LSNS` / `STNS` versus archive paths

`LSNS` and `STNS` share a 12-byte little-endian prefix (`u32` count, `u32` flags `0x00010101`, `u32` byte length). The bytes after that prefix are not ASCII paths. A CHKS-valid `data.rpf` blob at file `0x00013000` has an 80-byte `LSNS` body with no path text. `STNS` on `PMAP` blobs is the same kind of opaque table. Root struct identity stays the `u32` name hash at PSIN schema record `+0x00`. That hash is not a path.

`common.rpf` plaintext XML is a different store. 191 inflated pages carry the root tag in the element name (`CTuningFile`, `CDataFileMgr__ContentDef`, `timecycle_modifier_data`, and the rest). Those pages also embed 2,846 path strings (`common:/...`, `platform:/...`, `data/...`, and `$(root)/...`). That list is the `embedded_paths` array in the scratch map, keyed by `common.rpf` file offset and root tag. `data.rpf` PSIN pages are not in that list: their string sections do not decode to those paths.

## Not proven

- A literal stem at either call of `0x033B6800`.
- That mode `r8d == 2` (`common:/data/tune/%s.meta`) has a caller in this image.
- A joaat link from an `LSNS` byte to a `common.rpf` path. The string section is not a name table.
