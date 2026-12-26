# Tuning and meta

Catalog of GTA VI `1.0.2.1` patch targets and shared parEnum tables. `scripts/build-docs-site.py` reads these files and the portal shows them on the Tuning & Meta tab.

Three kinds of row:

| `entry_kind` | What it is |
| --- | --- |
| `file` | A real VFS path (`common:/...`) from [rpf-tuning-catalog-1.0.2.1.json](../re-deep/rpf-tuning-catalog-1.0.2.1.json), [parmanager-pso-xml-1.0.2.1.json](../re-deep/parmanager-pso-xml-1.0.2.1.json), or the Layer 1 mount table in [vfs-modding-guide.md](../vfs-modding-guide.md). `vfs_path` is required and must contain `:/`. The portal can copy a VISE patch. |
| `decoded_schema` | A decoded `1.0.2.1` schema with no confirmed `vfs_path`. `format` `xml` is `common.rpf` plaintext XML ([common-xml-schemas-1.0.2.1.json](../re-deep/common-xml-schemas-1.0.2.1.json)). `format` `meta` is `data.rpf` PSIN ([wanted-witness-psin-1.0.2.1.json](../re-deep/wanted-witness-psin-1.0.2.1.json) and the data.rpf schema dump). `vfs_path` stays `""`. The portal copies an XPath or a member hash. It does not offer a VISE patch. |
| `enum` | A shared parEnum table proven in the executable: name, integer value, and JOAAT32. Not a `.meta` or `.xml` file. `vfs_path` stays `""`. The portal copies the hash. It does not offer a VISE patch. |

Runtime C++ structs (`CPedECS_C4A`, `CIncident`, `CWeaponInventory`, currency pathsets) stay on the ECS and world-systems pages. Do not add them here. Do not add placeholder files, `SLOT_` bits, or classic GTA V element names that `1.0.2.1` has not proven.

`common:/data/handling.meta` is the VFS mount. The image has no literal `handling.meta` string. The only binary-verified field on that row is `fInitialDriveMaxFlatVel` (`CHandlingData+0x9C`). Other XML fields land here after an RPF9 extract, through a pull request.

## Add a decoded file

1. Edit the domain file that matches the system, or add `docs/tuning-meta/<domain>.json`.
2. Keep `"schema": "vise.tuning_meta.v1"`. `domain` must match the filename.
3. For a file, set `"entry_kind": "file"` and a real `vfs_path`. Copy fields from a dump you can cite. Set `"verified": true` only when the name, type, and value or mask are in that source.
4. For an enum, set `"entry_kind": "enum"`, `"format": "par_enum"`, and `"vfs_path": ""`. One struct, one field per value. A null name stays `UNRESOLVED_<value>` and `"verified": false`.
5. Run `python scripts/build-docs-site.py` and `python scripts/build-docs-site.py --check`.
6. Open a pull request. Guides: [xml-patching-guide.md](../xml-patching-guide.md) and this directory.

`--check` rejects an `entry_kind` of `file` whose `vfs_path` is empty or has no `:/`. That is what keeps `"target": ""` patches out of the portal.

Domain file shape:

```json
{
  "schema": "vise.tuning_meta.v1",
  "domain": "wanted-law",
  "title": "Wanted and law",
  "description": "What this domain covers.",
  "files": []
}
```

Each entry:

| Key | Meaning |
| --- | --- |
| `id` | Stable slug, unique inside the domain. |
| `entry_kind` | `file`, `decoded_schema`, or `enum`. |
| `vfs_path` | RAGE path such as `common:/data/handling.meta` for a file. `""` for a decoded schema or an enum. |
| `format` | `meta` or `xml` for a file. `xml` or `meta` for a decoded schema (`xml` = common.rpf XML, `meta` = data.rpf PSIN). `par_enum` for an enum table. |
| `status` | `verified`, `partial`, or `needs_decode`. |
| `summary` | One short paragraph. |
| `source_notes` | Which audit or dump the row came from. |
| `structs` | Decoded structs. An empty array is allowed on a file whose XML body is not decoded yet. An enum needs one struct. |

`verified` on a file means the path and the decoded fields you marked are both proven. Use `partial` when the path is real and only some fields are proven, or when an enum table still has null names. Use `needs_decode` for a proven path with no fields yet.

## Structs, fields, bitsets

Field `type` is one of `float`, `int`, `bool`, `string`, `bitset`, `enum`, `struct`, `array`.

`attr` is the XML attribute that holds the value, usually `"value"`. Use `""` when the value is the element's inner text, or when the row is an enum value rather than an element.

`vi_hash` is a `0x` hex string when the parEnum name hash is known, otherwise `null`. `vi_type` is `parEnum` for tables taken from the executable, otherwise `null`.

Hashes and masks use hex with an `0x` prefix. Do not invent RVAs, JOAAT hashes, enum names, or numeric defaults. If the source table has a null name, keep the field unverified and name it `UNRESOLVED_<value>`.

A verified field cannot use a `SLOT_` or `UNRESOLVED_` name. An enum field cannot carry `patch_example`.

## Patch snippets

`patch_example` is one declarative op on a verified file field. The portal wraps it as `vise.xml_patch.v1` when someone presses Copy VISE Patch. The button is shown only when `entry_kind` is `file`, `vfs_path` contains `:/`, and the field is verified. Decoded schemas get Copy XPath (common.rpf XML) or Copy Hash (data.rpf PSIN). Enum tables get Copy Hash. A decoded schema must not carry `patch_example`.

VISE VFS still installs a whole loose file (`mods/common/data/handling.meta` overrides `common:/data/handling.meta`). The snippet is the exchange format for pull requests. It does not rewrite XML by itself.

```json
{
  "schema": "vise.xml_patch.v1",
  "target": "common:/data/handling.meta",
  "ops": [
    {
      "op": "set_attr",
      "xpath": "Item/fInitialDriveMaxFlatVel",
      "attr": "value",
      "value": "{{m/s}}"
    }
  ]
}
```

The `Item/` xpath on that example follows the usual RAGE row shape. It is not dump-confirmed for `1.0.2.1`. Confirm it against an extract before shipping a patch.

Ops:

| `op` | Required keys |
| --- | --- |
| `set_attr` | `xpath`, `attr`, `value` (`string`, `number`, or `boolean`) |
| `set_text` | `xpath`, `text` |
| `set_bitset` | `xpath`, `bits` (`name`, `mask`, `enabled`) |
| `set_struct` | `xpath`, `struct` |

`{{...}}` means the contributor still has to fill a real value from a dump.

## Rules

- Cite `docs/re-deep/*.json`, [vfs-modding-guide.md](../vfs-modding-guide.md), or the dump you decoded.
- Do not copy GTA V flag indices or handling defaults in as if `1.0.2.1` proved them.
- Do not put binary RVAs in this dataset unless that exact address is already in the cited audit. Prefer the field name, hash, and range.
- Keep JSON valid. `python scripts/build-docs-site.py --check` rejects a stale `site/data/tuning-meta-index.json` and a file entry with no real `vfs_path`.

Schema document: [schema.json](schema.json). Portal index: `site/data/tuning-meta-index.json`.
