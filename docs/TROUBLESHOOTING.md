# Troubleshooting and reporting bugs

[Return to README](../README.md)

| Symptom | Check |
| --- | --- |
| Menu does not open | Confirm you installed into the actual runner directory, closed the previous runner before updating, loaded story mode and used F4 or RB + D-pad Left. Check `vise.log` for build matching and plugin load messages. |
| Game refuses to launch | Compare the runner's supported title build and the original game executable. Inspect the runner's own startup/crash log. Remove conflicting standalone versions of a plugin via their documented procedure. |
| Keyboard works but controller does not | Check the runner/build, active input provider, pad mode and whether external remapping software is intercepting the buttons. Include the input provider and exact runner version in the report. |
| Input reaches game while the menu is open | Report the triggering button, runner, context (on foot/in car), menu state and behavior. Use the current build and capture the relevant input log. |
| Showroom or weapon picture missing | Rerun the installer with `VITRAINER_GAME_ROOT` set to the directory containing `data.rpf`. Some models/variants do not have a matching picture. |
| Item preview or equip refused | Record the current protagonist/model or vehicle/variant, item name, exact action and displayed failure. Report an item that visually previews but does not commit. |
| Can't load a companion mod | Inspect the Mods submenu/plugin status and the runtime log. Check the independent plugin's supported version and whether another copy is loaded. |
| GitHub update failed | Keep the entire local ZIP extracted, confirm you can access the release page, and compare the ZIP hash to the sidecar. The installer can use the local verified release when GitHub is unreachable. |
| Installer reports a locked file | Close that game runner and retry. Use the transaction error's exact path to identify the process locking the file. |
| Performance problems, stutters or inconsistent controls | Reproduce the issue with menu closed and open, and capture the trainer's Debug/Trace or frame timing diagnostics. Include FPS and the specific feature or scene. |

## Log files

VITrainer and the VISE runtime write the main log beside the runner's executable. Depending on release/compatibility path this may be `vise.log` or `VITrainer.log`. Diagnostics include:

- `VITrainer-Diagnostics.log` and the rotated `.previous` file — action and native traces, timing captures, errors and diagnostics.
- `VITrainer-VehicleSnapshot.log` — recorded in-game mod-shop part and context data.
- `VITrainer-PartNames.log` — vehicle part-name/catalog investigation.
- Runner-specific launch and crash logs — crashes, translation-layer errors and native fault addresses.
- Component-specific logs where applicable, and `build-log.txt` for source compilation.

In Menu Settings > Debug, choose Basic for routine use or Debug/Trace during a short reproduction. Start the appropriate recording, perform the action once, stop recording and attach the relevant log. For vehicle customization shop questions, use Record Vehicle Snapshot and Find Vehicle Part Names as directed; for weapons, use the Ammu-Nation Snapshot page.

## Bug reports

Open an [issue](https://github.com/MERCYisHERE/VITrainer/issues/new) with:

- VITrainer and runner versions (including AMD/Intel/NVIDIA variants as applicable), title build, and Windows/GPU details.
- The exact menu path, option, steps to reproduce, expected and observed behavior.
- Whether the issue occurs with a fresh stock protagonist/vehicle or only a swapped model/variant/saved build.
- The relevant error text, short video/screenshot and minimal diagnostic log or crash excerpt. Redact personal paths, account details or unrelated information before uploading.

For feature requests, describe the desired behavior, where it belongs in the existing UI, and any reference implementation. See [Credits](../CREDITS.md) for existing component authors.
