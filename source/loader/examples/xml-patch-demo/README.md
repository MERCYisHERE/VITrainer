# XML patch demo

Three `vise.xml_patch.v1` patches for `vise-vfs`. Each file is one mod folder. Copy the folder you want into the runner, then rescan (`F4` or `Insert` → Extensions & Custom Menus → VISE VFS → Rescan mods/).

## Install

```text
<runner>/mods/patches/handling-tuner/coquette_sport.vpatch.json
<runner>/mods/patches/dlc-pack-demo/register_pack.vpatch.json
<runner>/mods/patches/witness-tuning/witness_flags.vpatch.json
```

From this repo that tree is `examples/xml-patch-demo/mods/patches/`. `target` is the virtual path the game passes to `GetDevice`. Confirm it in `vise.log` with verbose redirect logging on before you ship a pack. Selectors below match the document shape the patch engine addresses.

## Lint

```text
python tools/vpatch_check.py validate examples/xml-patch-demo
python tools/vpatch_check.py conflicts examples/xml-patch-demo
```

`validate` exits `1` when JSON, the schema, the virtual path, an op, a numeric bound, a bitset mask, or an XML fragment is wrong. `conflicts` exits `0` here: the three mods touch different targets. Pass `--fail-on-conflict` to exit `1` when two mods destructively overwrite the same field.

Preview one document offline. A patch is applied when the base file name matches the last segment of `target` (`handling.meta`, `dlclist.xml`, `wanted.meta`):

```text
python tools/vpatch_check.py preview --base handling.meta examples/xml-patch-demo
python tools/vpatch_check.py preview --base handling.meta --out handling.diff examples/xml-patch-demo/mods/patches/handling-tuner
```

## Samples

| Folder | Target | What it does |
| :--- | :--- | :--- |
| `handling-tuner` | `common:/data/handling.meta` | On the `COQUETTE` item, scales `fInitialDriveForce` by 1.5 (clamped to 0.05..2), sets `fInitialDriveMaxFlatVel` to `168.0`, and adds 0.25 to `fTractionCurveMax` (clamped to 0.5..3.5). |
| `dlc-pack-demo` | `common:/data/levels/americas/dlclist.xml` | Appends `<Item>dlcpacks:/vice_traffic/</Item>` under `Paths`. `dedupe_text` keeps a second scan from inserting it again. |
| `witness-tuning` | `common:/data/tune/wanted.meta` | Sets bit 24 (`0x01000000`) and clears bit 25 (`0x02000000`) on `Flags`, and writes `enabled="false"` on `Item[@type=WITNESS]`. |

`add_attr` adds `delta` to a number that is already there. It does not create an attribute. `set_attr` writes `value` and creates the attribute when the element exists but the attribute does not. `scale_attr` and `add_attr` stack. `bitset_set` and `bitset_clear` conflict only when two mods touch the same bit. `set_attr`, `set_text`, and `remove_node` conflict when two mods write the same path and field.

## Ops

Every op has `op` and `path`. `value` and masks are strings. `factor`, `delta`, `min`, and `max` are JSON numbers, and `min` must be less than or equal to `max`.

| `op` | Required fields | Effect |
| :--- | :--- | :--- |
| `set_attr` | `attr`, `value` | Set that attribute. |
| `scale_attr` | `attr`, `factor` | Multiply the current number. Optional `min` / `max` clamp the result. |
| `add_attr` | `attr`, `delta` | Add `delta` to the current number. Optional `min` / `max` clamp the result. |
| `set_text` | `value` | Replace the element's text. |
| `bitset_set` | `mask` | OR a decimal or `0x` hex mask into an integer attribute, or into the element text when `attr` is omitted. |
| `bitset_clear` | `mask` | Clear those bits. |
| `append_child` | `xml` | Append one element. Optional `dedupe_text` or `dedupe_child` + `dedupe_value` skips a duplicate. |
| `remove_node` | | Remove the matched element. |
| `upsert_item` | `match_child`, `xml` | Replace a direct child whose `match_child` text equals `match_value`, or append `xml`. |

`path` is a slash-separated selector with no leading slash. `Item[handlingName=COQUETTE]` matches a child element whose text is `COQUETTE`. `Item[@type=WITNESS]` matches an attribute. `Item[text()=dlcpacks:/keep/]` matches the element's own text. `Item[1]` is a zero-based index among tags of that name. `//`, wildcards, and functions are rejected. Predicate text is literal up to `]`, with no extra quotes.

Files sort by `priority` (low to high), then `mod`, then the patch path. Later ops win. Unknown keys (`id`, `enabled`, `preset`) are ignored, same as the parser in `xml_patch_engine.hpp`.
