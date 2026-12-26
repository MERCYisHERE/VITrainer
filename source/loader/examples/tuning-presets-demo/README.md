# Tuning presets demo

Three `vise.xml_preset.v1` packs for `vise-vfs`. Each folder is one preset: `preset.json` plus the `.vpatch.json` it lists. Copy the folders you want into `mods/patches/`. Open **VISE → Extensions → VFS** and flip the preset title. The toggle writes `mods/.vise_presets.json` and rescans. The game stays running.

## Install

```text
<runner>/mods/patches/stealth-witness/preset.json
<runner>/mods/patches/stealth-witness/witness.vpatch.json
<runner>/mods/patches/hardcore-police/preset.json
<runner>/mods/patches/hardcore-police/police.vpatch.json
<runner>/mods/patches/arcade-drift/preset.json
<runner>/mods/patches/arcade-drift/handling.vpatch.json
```

From this repo that tree is `examples/tuning-presets-demo/`. `target` is the virtual path the game passes to `GetDevice`. The law packs use the tune template `common:/data/tune/%s.meta` with stem `wanted`. The handling pack uses the Layer 1 mount `common:/data/handling.meta`. Neither filename is a literal string in the `1.0.2.1` image. Confirm both in `vise.log` with verbose redirect logging on before you ship a pack. A document whose header is `RSC8`, `RBF0`, or `PSIN` is binary. The patch is skipped and the stock file loads.

## Toggle

`F4` or `Insert` → **Extensions & Custom Menus** → **VISE VFS (mods/ & stream/)**.

Each `title` is a toggle on that page. On applies that preset's ops at the next rescan. Off drops them. The `.vpatch.json` stays where it is.

`stealth-witness` and `hardcore-police` share `"group": "wanted-witness"`. Enabling one turns the other off. `conflicts_with` names that other preset id in the file. The registry enforces the pair through `group` (`plugins/vise-vfs/src/xml_preset_registry.hpp`). `arcade-drift` has no group and ships with `"default_enabled": false`.

`stealth-witness` ships on. `hardcore-police` ships off, so the first boot is the quiet law tune.

## Lint

```text
python tools/vpatch_check.py validate examples/tuning-presets-demo
python tools/vpatch_check.py conflicts examples/tuning-presets-demo
```

`validate` exits `0`. `conflicts` exits `0` and prints the law overlap: the two wanted presets write the same fields. That overlap is why they share a group. `--fail-on-conflict` exits `1` here. `arcade-drift` uses another target, so it is not in that overlap.

`preview` applies every `.vpatch.json` in the path you pass. It does not read `preset.json`. Pass one preset folder to see that preset alone. Op rules match [xml-patch-demo](../xml-patch-demo/README.md).

## Presets

| Folder | Default | What it writes |
| :--- | :--- | :--- |
| `stealth-witness` | on | `WitnessInformation/NumWitnesses` `0`. Clears `Flags` bits 0 and 1. `CDispatchResponse` floor `0` (`WANTED_CLEAN`) and ceiling `1` (`WANTED_LEVEL1`). `CDispatchData/WantedResponse` text `WANTED_CLEAN`. |
| `hardcore-police` | off | Same paths, the other way. `NumWitnesses` `4`. Those `Flags` bits set. Floor `2` (`WANTED_LEVEL2`), ceiling `6` (`WANTED_LEVEL6`). `WantedResponse` text `WANTED_LEVEL6`. |
| `arcade-drift` | off | Scales `CHandlingData/fInitialDriveMaxFlatVel` by 1.15 and clamps it to `134.112`. Scales `fSteeringLock` by 1.35, `fLowSpeedTractionLossMult` by 1.5, `fHandBrakeForce` by 1.25, and `fBrakeForce` by 0.85. Scales the three unresolved `CarHandlingData` floats by 1.1, 0.85, and 1.1. |

## Names

Member names are catalog strings from `docs/re-deep/wanted-witness-psin-1.0.2.1.md` and `docs/re-deep/handling-weapons-psin-1.0.2.1.md`. Counts `0` and `4`, and the scale factors, are this pack's numbers. They are not a stock dump.

Witness `Flags` is bitset `0x4B621302` on `WitnessInformation` struct `0x7220F025`, definition `0xABAF2708` (8 values). Bit 0 is hash `0xDCD52244`. Bit 1 is hash `0xDC069DAD`. Those value names are unresolved, so the masks are `0x01` and `0x02`. This pack does not set bit 24.

`NumWitnesses` is `0xDC24C000` (i32). `MinWantedLevel` (`0x1C03C588`) and `MaxWantedLevel` (`0xFE1BF588`) are the i8 members on `CDispatchResponse`. The integers are `eWantedLevel` ordinals: `0` `WANTED_CLEAN` `0xF9A85C87`, `1` `WANTED_LEVEL1` `0xFDD3F37C`, `2` `WANTED_LEVEL2` `0x8E8194D9`, `6` `WANTED_LEVEL6` `0xAE91D4FD`.

`WantedResponse` (`0x8382E628`) is a hash on `CDispatchData`. The preset writes the `eWantedLevel` spelling as element text. The file the game opens may store the hash instead. Match the form `vise.log` shows.

`fInitialDriveMaxFlatVel` is the f32 at `CHandlingData+0x9C` (`docs/re-deep/vehicle-physics-controls-1.0.2.1.md`). The speed curve tops out at `134.112` m/s, so the scale clamps there. The PSIN member table does not list that name. The runtime field does. Attribute `value` is the handling row's attribute for that field.

`fSteeringLock`, `fBrakeForce`, `fHandBrakeForce`, and `fLowSpeedTractionLossMult` are members of drive struct `0xEDF48412`. That struct has no catalog name, so the selector is the member element. The same `value` attribute is used so one document shape covers the pack. If your file stores the number as element text, this op does not see it.

`CarHandlingData` (`0x1802629D`) has three f32 members and no resolved names: `_0x9A0555C4` (+8), `_0x76AB666B` (+12), `_0x8C8B3502` (+16). The factors on those three do not claim what each float does.

`fInitialDriveForce`, `fTractionCurveMax`, `handlingName`, and `CHandlingDataMgr` are not members in the `1.0.2.1` catalog. They are not in this pack.
