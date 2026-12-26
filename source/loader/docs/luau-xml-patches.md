# Luau XML patches (`.vpatch.json`)

`scripts/lib/xml_patch.luau` builds `vise.xml_patch.v1` documents. Drop the JSON at `mods/patches/<mod>/<name>.vpatch.json` or `mods/<mod>/patches/<name>.vpatch.json`. Field names match `plugins/vise-vfs/src/xml_patch_engine.hpp` (`path`, `mask`, `factor`, `delta`, `min`, `max`, `xml`, `match_child`). The narrative guide is [xml-patching-guide.md](xml-patching-guide.md).

```luau
local xml_patch = require("xml_patch")

local patch = xml_patch.new("drift-pack", "COMMON:\\data\\ai\\DefaultVehicleAiHandlingEntry", 200)
patch
    :scale_attr("/CHandlingData/fInitialDriveForce", "value", 1.15, 0.1, 5.0)
    :set_attr("/CHandlingData/fInitialDriveMaxFlatVel", "value", "165.0")
    :add_attr("/CHandlingData/fBrakeForce", "value", 0.05, 0.2, 2.0)

local ok, err = patch:validate()
if not ok then
    vise.log("patch rejected: " .. tostring(err))
else
    -- write patch:to_json(true) into the patch folder
end
```

`new` stores the raw target. `to_table` / `to_json` emit the normalized key from `xml_patch.normalize_target` (`common:/data/ai/defaultvehicleaihandlingentry`). That helper returns `nil` for an empty path, a missing mount, a mount longer than 64 bytes, control bytes, a `:`, or a `..` segment. `.` segments and extra slashes collapse. ASCII letters are lowercased.

## Ops

| Method | JSON `op` | Required fields |
| :--- | :--- | :--- |
| `:set_attr(path, attr, value)` | `set_attr` | `attr`, `value` (string) |
| `:scale_attr(path, attr, factor, min?, max?)` | `scale_attr` | `attr`, finite `factor` |
| `:add_attr(path, attr, delta, min?, max?)` | `add_attr` | `attr`, finite `delta` (adds to the current number) |
| `:set_text(path, value)` | `set_text` | `value` |
| `:bitset_set(path, mask, attr?)` | `bitset_set` | `mask` (`"0x10"`, `"16"`, or a number). Omit `attr` to edit element text |
| `:bitset_clear(path, mask, attr?)` | `bitset_clear` | same mask rules |
| `:append_child(path, xml, dedupe_text?)` | `append_child` | `xml` one element. `dedupe_text` skips when a child already has that text |
| `:remove_node(path)` | `remove_node` | path only |
| `:upsert_item(path, match_child, match_value, xml)` | `upsert_item` | replace the child whose `match_child` text equals `match_value`, or append `xml` |
| `:enabled(false)` | `enabled` | omitted when true. A false file is dropped on rescan |

`:validate()` checks the target, a finite integer `priority` in the 32-bit range, non-empty paths, parseable masks, finite operands, and `min <= max` when both are set. It returns `(true, nil)` or `(false, message)`.

`:to_json(true)` is pretty. The compact form is `:to_json()` or `:to_json(false)`. Strings escape quotes, backslashes, and control characters. Object key order is fixed: `schema`, `mod`, `target`, `priority`, then `enabled` / `preset` when present, then `ops`.

## Pause menu preset

`:preset(label, blurb?, default_on?)` adds the block the Extensions list and the Pause **VISE Plugins** row read. `label` is at most 255 bytes. `default_on` is only the first boot. After that the toggle is remembered.

```luau
local quiet = xml_patch.new("quiet-witnesses", "common:/data/tune/wanted.meta", 100)
quiet
    :preset("Quiet witnesses", "Clears the witness-report bit and sets the ignore-witness bit.", true)
    :bitset_set("/CWanted/Flags", "0x1000000", "value")
    :bitset_clear("/CWanted/Flags", 33554432, "value")
    :set_attr("/CWanted/Item[@type='WITNESS']", "enabled", "false")
```

`0x1000000` is bit 24. `33554432` is bit 25. Confirm `target` from `vise.log` with verbose redirect logging. The path above is a tune-path shape, not a string from the executable.

## Conflicts before you ship

`xml_patch.detect_conflicts({ patchA:to_table(), patchB:to_table() })` sorts like the engine: `priority`, then `mod`, then optional `source_path`. It reports `{ target, path, field, mod_a, mod_b, detail }`.

- `set_attr` on the same `path` and `@attr` from two mods: `detail = "set_attr"`.
- `set_text` on the same path: field `#text`.
- `remove_node` on a path another mod already wrote or removed: field `#node`.
- `bitset_set` overlapping another mod's `bitset_clear` (and the reverse) on the same path and field: `detail = "bitset overlap"`. The same mod ORs its own masks and does not conflict with itself.
- `scale_attr`, `add_attr`, `append_child`, and `upsert_item` do not open a conflict by themselves. They compose with whatever value is there.
- Disabled documents (`enabled == false`) are skipped.
- A later op whose path was `remove_node`'d is ignored, except a second `remove_node` from another mod.

This is the engine rule evaluated on the path string. Two different paths that happen to select the same XML node are not merged here, because no document is loaded.

## DLC list item

```luau
local dlc = xml_patch.new("vice-traffic", "common:/data/levels/americas/dlclist.xml", 50)
dlc:upsert_item(
    "/SExtraTitleUpdateData",
    "dlc",
    "dlcpacks:/vice_traffic/",
    '<Item dlc="dlcpacks:/vice_traffic/" enabled="true" />'
)
```

Use your own pack name. Do not paste the game's list into the fragment.
