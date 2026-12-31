# Troubleshooting and reporting bugs

[Return to README](../README.md)

| Symptom | Check |
| --- | --- |
| Menu does not open | Confirm you installed into the actual runner directory, closed the previous runner before updating, loaded story mode and used F4 or RB + D-pad Left. Check `vise.log` for build matching and plugin load messages. |
| Game refuses to launch | Compare the runner's supported title build and the original game executable. Inspect the runner's own startup/crash log. Remove conflicting standalone versions of a plugin via their documented procedure. |
| Native renderer does not start, or starts without the Mods page | The same installation serves both renderers. Include the runner's own native log and `logs/vitrainer-bbc-native.log`; its first lines say which renderer was found and when the mods were set up. |
| Game crashes in the middle of a fight with PerfectAim 1.1.0 installed | Its movement fix sends the game to an address with no code. VITrainer repairs that jump while it runs (`logs/vitrainer-bbc-native.log` or `logs/vitrainer-bbc.log` says so). For any other crash, attach `logs/vitrainer-crash.log`. |
| The Manual Transmission gauge is gone after changing a TEQUILA graphics setting | The runner makes its picture anew then, and the overlay follows it within a second or so. If it stays away, attach `vise.log` and the runner's `tequila-native.log`. |
| Manual Transmission does not react to a PlayStation controller | Turn it on in Mods > Manual Transmission with Input Method on gamepad, then press Circle + Square together in a car to switch to manual. `vise.log` says `[ManualTransmission] input: the pad is read through the game's GameInput` once it hears the controller; attach the log if that line is missing. |
| Add-on models are invisible, or `vise.log` says `stream:bind_failed` and `reserves drive G:` | The runner uses the letter G: for the game's own files. VITrainer now reads mods on a real G: drive by the drive itself, so no folder has to move. If the lines are still there, attach `vise.log`. |
| SUSPECT: where does VITrainer go? | SUSPECT installs itself to `%LOCALAPPDATA%\Suspect`, wherever its launcher is. Setup finds it and installs into its `mods` folder, which the classic and the native engine both read and SUSPECT updates leave alone. Other mods (`.asi` files with their `stream` and `textures` folders) go into the `mods` folder inside that one: `Suspect\mods\mods`. |
| SUSPECT: F4 opens the menu and also shows or hides an FPS line | SUSPECT Native uses F1 to F4 itself. In its menu (F1 or F10), turn off **F1 to F4 for Suspect**: the four keys are left to mods, and F10 still opens its menu. |
| ViceHook mods say "Couldn't hook" or that they started late (Maze Speedworks, Wheels, Exhausts) | Several mods may now use the same game function, and on TEQUILA the mods in `mods` get their early step. Keep these mods in the runner's `mods` folder, not in `plugins`: they look for their models beside themselves. |
| Your outfit is not back after starting the game | It goes on within a few seconds of the game loading, for the lead you are playing. Search `vise.log` for `outfit keeper`: it says when your own look is back on, or which pieces didn't go on. |
| LB and RB do nothing in the wardrobe or a shop menu | Free Combat kept the fighting buttons on there; it now steps aside while such a menu is up. If it still happens, turn Free Combat off (Mods > Classic Mode) and attach `logs/vitrainer-bbc-native.log` or `logs/vitrainer-bbc.log`. |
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
- `logs/vitrainer-crash.log` — written when the game crashes: the code that led to it, by module and offset. Attach it to every crash report.
- `logs/vitrainer-bbc.log` — the Mods page with a classic renderer; `logs/vitrainer-bbc-native.log` — the same with a native renderer.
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
