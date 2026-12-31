# VITrainer v1.0.6 — SUSPECT Support, PS5 Manual Transmission, Mods on a G: Drive & Outfits That Come Back

### New
- **SUSPECT support:** Setup finds SUSPECT by itself, and one install works with both its classic and native renderers. It goes into SUSPECT's own `mods` folder, so SUSPECT updates leave it alone.
- **Manual Transmission on PlayStation controllers:** **Circle** upshift, **Square** downshift, **L1** clutch. The menu shows PlayStation button names.
- **Radio Volume, Fly, Free Camera, Body Studio, Chainsaw and Photo Mode hear every controller the game does.** PlayStation controllers, and controllers on SUSPECT, did nothing there before.
- **Native First Person on SUSPECT:** the first-person button shows even when SUSPECT's own one is switched off.

### Clothing & characters
- **Your last outfit comes back when you start the game,** for both Jason and Lucia, no matter which one you played last.

### Other mods
- **Runners on a G: drive:** add-on models now load. TEQUILA keeps the letter G: for the game's own files, so custom models there were refused.
- **Mods that use the same game function now work together.** Before, only the first one worked and the rest were blocked. This affected Maze Exhausts, Speedworks and Wheels.
- **TEQUILA:** mods that need to start while the game is loading now do. They used to start too late.
- **SUSPECT:** put other mods in `Suspect\mods\mods`, with their `stream` and `textures` folders. Mods that change parts of the game's files work there too.

### Help
- New [Troubleshooting](docs/TROUBLESHOOTING.md) answers for SUSPECT, G: drives, PlayStation controllers and outfits.

### Installation
Download **`VITrainer-Setup.exe`** directly (standalone web installer) or extract **`VITrainer-v1.0.6-Windows-x64.zip`** and double-click **`VITrainer-Setup.exe`**. Close the game first, select your runner (`LMB`, `VODKA`, `TEQUILA`, `SUSPECT`, `Whiskey`, `Larp`, etc.), click **Install now** (or **Update now**), and open the menu in-game with **F4** or **RB + D-pad Left**. [README](README.md) · [Installation and removal](docs/INSTALL.md).

## VITrainer v1.0.5 — Radio Volume, Clothes That Stay Per Character, Native & Classic Renderers From One Install, VISE 1.2.2 & Wardrobe Fixes

### New
- **Radio Volume** (Mods > Radio Volume): turn the car radio up or down right from the game's own radio menu. Hold the radio button (D-pad Left or Q) and press Y / B, or Up / Down. A slider under the song name appears and disappears with the menu. Pick from three styles; your volume is saved.
- **Optional mods:** Setup now offers all **16**, including Radio Volume and Legal Open Carry.
- **Independent Hats, Masks & Vests** (Character Swap page): on, putting on or taking off a hat, glasses, mask, vest or bag only changes the character you are playing. Off by default, as in the game.

### Clothing & characters
- **Jason and Lucia each keep their own look.** Applying an outfit to one no longer changes the other, and it stays on when you switch characters, leave or enter a house, load a game or restart.
- **Saved outfits hold everything:** every clothing piece and prop is saved, and comes back after a restart.
- **Every character's clothes load from the menu,** tactical helmets and other pieces that did nothing before included.
- **Character swaps are much faster.**
- **Loadout wheel, ITEMS tab:** hats, masks, glasses, headphones and vests come off at once, and Put On gives the same piece back in the same style. Change Style sticks.

### Fixes
- **Wardrobe and shop menus with Free Combat on:** LB and RB change tabs again. Free Combat steps aside while one of these menus is open and comes back when you close it.
- **Manual Transmission gauge on TEQUILA's native renderer:** the gauge and other on-screen extras follow the picture after you change a graphics setting, instead of staying gone for the rest of the session.
- **Volumetric Tire Smoke** fades out at the end of its life instead of popping out.
- **PerfectAim 1.1.0:** its movement fix could crash the game in the middle of a fight. VITrainer repairs it while the game runs.
- **Crash log:** a crash now writes `logs/vitrainer-crash.log`, so problems are far easier to track down. Attach it to bug reports.

### Runners
- **Native and classic renderers work from the same installation.** VITrainer sees which one you launch and sets itself up for it, so TEQUILA's native renderer starts with the full Mods page.
- **Native First Person** works next to a runner's own first-person view (TEQUILA and XIAOHU native).

### VISE 1.2.2 (from 1.2.0)
- Removes the periodic frame time spikes, including those from controller scripts.
- Fixes growing video memory use with frame generation overlays, and custom phone apps after loading a save.
- Better support for TEQUILA, Darner, Suspect and Clancy native runners.
- All VITrainer loader changes were carried over, so existing scripts and plugins keep working.

## VITrainer v1.0.4 — VISE 1.2.0, Volumetric Tire Smoke, Legal Open Carry, New Manual Transmission, Weather That Stays & Stutter Fixes

### New mods
- **Volumetric Tire Smoke** (Mods > Volumetric Tire Smoke): real rolling smoke that follows your RPM and wheel speed. Tires have to heat up first, drift trails hang in the air, and it only appears on hard surfaces such as asphalt and concrete. Turn it on or off and change every setting while you play; off brings back the game's own smoke.
- **Legal Open Carry** (Mods > Legal Open Carry): hold a gun or wear it on your back, shoulder or hip and nobody minds, police patrols included. Aiming, shooting and killing still get the game's own reaction, and so does the gun while you are wanted. No restart needed.
- Setup now offers all **14 optional mods**. If you had everything selected before, Volumetric Tire Smoke is added for you, and extra copies left from its earlier separate download are cleaned up so the smoke never doubles.

### Manual Transmission 0.3.0 — feels like a real manual with clutch
- The gear decides the direction: **Right Trigger** drives, and drives backwards in **R**. **Left Trigger** is only ever the brake; it no longer puts the car in reverse.
- One gear at a time: R, 1, 2, 3... Below 1st is R once you are nearly stopped. Standing still, one downshift from any gear goes straight to 1st.
- With the clutch held (**LB** by default) a shift is instant. Without it the shift is slower, unless the car has the Level 3 transmission upgrade.
- Letting the clutch go at low revs bogs the engine down for a moment. It never stalls.
- Defaults: **B** upshift, **X** downshift, **LB** clutch. All of them can be changed in the menu.

### Weather
- **The weather you pick now stays.** Many translation layers have a "Weather Fix" that kept bringing the natural weather back after a while, which showed up as flickering. A weather chosen in World > Weather now holds until you pick another one or Natural.

### Vehicles
- **Tire Grip and Wheel Angle are saved per exact car** and put back when you get in, also after a restart.
- **Engine Swap and induction sounds:** fixed strange turbo and supercharger noises after an engine swap. Turbo spool and blow-off are now one **Turbo Sound** slider next to **Supercharger Sound**. Each changes only its own sound and is saved with the car.
- Only the upgrade you fitted is heard: a car that is supercharged from the factory no longer keeps whining under a new turbo, and the other way round.

### Player & clothing
- **Fast Run** rebuilt: running and sprinting are twice as fast with the game's own collisions; walking stays normal.
- **No Ragdoll** rebuilt: cars, falls, shoves, trips, hits, explosions and scripts never knock you over (only dying does).
- **Your whole look stays.** Taking off a hat, glasses, mask, parachute or armor in the game changes only that piece; hair, makeup, tattoos and other clothes chosen in the trainer stay on, for Jason, Lucia and swapped characters.
- **Shower:** clothes come off properly. "Exit and Dress" puts back what you wore; "Exit" leaves you undressed.

### Performance
- Fixed the short freezes and stutters the menu caused: saving settings, reading controls and memory checks no longer hold the game up.

### VISE 1.2.0 (from 1.0.1)
- Mods can have their own pages in the game's Settings.
- PlayStation controllers work without SDL3 or XInput.
- New weapon, time cycle and mod shop tools for script makers, and custom full vehicle kits.
- Texture and story save fixes for TEQUILA, LMB and other native runners.
- All VITrainer loader changes were carried over, so existing scripts and plugins keep working.

## VITrainer v1.0.3 — VISE 1.0.1, BBC Mods 0.7.86, TEQUILA Support, Full Emergency/Military/Marine Customization, Weaponized Variants, Motorcycle Stance & Setup Upgrades

### VISE 1.0.1 Runtime & BBC Mods 0.7.86 Upgrade
- **VISE Script Extender Upgraded (`0.9.1` → `1.0.1`):**
  - Updated the complete bundled VISE runtime (`vise_core.dll`, `xinput1_4.dll`, `ViceHook.dll`, `vise-luau.asi`, `vise-vfs.asi`, `vise-mnk.asi`, `vise-textures.asi`, `profiles/1.0.2.1.json`, `profiles/1.0.2.1-tequila-native.json`, `profiles/natives.1.0.2.1.json`, Luau libraries, examples, tools, and developer SDK) to **VISE 1.0.1** (VISE ABI `1.1`, ViceHook ABI `0.34.0` with +32 new exports).
  - Brings native-mode runner support (**TEQUILA Native / HUSTLER2**), hot-path performance improvements, DX12 & Frame Generation overlay stability fixes, external D3D11 HUD fallback under Frame Gen, 64 plugin callback slots, 2 GiB texture budget, and 63 new built-in `VISE::_*` natives.
  - Cleanly ported all custom VITrainer loader patches forward onto VISE 1.0.1: all 8 `vitrainer_core_*` exports, `vitrainer_plugin_init` / `vitrainer_plugin_shutdown` fallback support, the `vitrainer` Luau global & phone-folder app routing bridge, and `mods/vitrainer-bootstrap.dll`.
- **BBC Mods Upgraded (`0.7.72` → `0.7.86`):**
  - Updated `vitrainer-bbc.asi` and bundled assets to **BBC Mods 0.7.86**: **VI CBBE Body Studio 1.5.5**, **VISF 0.1.41** (196 positions across 25 packs + Siren for Lucia), **Lucia Emotes 0.1.2**, **Undress Wheel**, **Mandy & Vicki Wardrobe Tab**, **Chainsaw Weapon**, **Classic Mode**, and **Car Trunk Wardrobe**.
  - Exported both `vise_plugin_init`/`vise_plugin_shutdown` and `vitrainer_plugin_init`/`vitrainer_plugin_shutdown` from `vitrainer-bbc.asi` so every integrated BBC module loads cleanly under VISE 1.0.1 with zero `"Plugin Not loaded"` errors.

### Full TEQUILA Runner Support (Classic & Native PC)
- **End-to-End TEQUILA Support:**
  - Added full detection, installation, updating, uninstallation, and launch-gate support for **TEQUILA** (both Classic translation-layer installs and Native PC `tequila.exe` installs) in `VITrainer-Setup.exe`, `Launch-VITrainer.exe`, `vise_core.dll`, `NativeFirstPerson.asi`, and VITrainer (`zrox-rt` / `zrox-inject`).
  - Includes the `profiles/1.0.2.1-tequila-native.json` profile, TEQUILA-aware TLS discovery and image matching, and automatic runner chip detection in Setup.

### Expanded Vehicle Customization, Weaponized Spawning & Motorcycle Stance
- **Full Customization for Emergency, Military, Marine & Aviation Vehicles:**
  - Expanded **Vehicle Customization** on top of the existing mod-shop menu (without altering or breaking shop-style car customization) so previously non-ownable vehicles—**Police, EMS, Fire, Military, Boats, Planes, Helicopters, and Utility vehicles**—can now be fully customized.
  - Supports adding/removing **emergency lighting & sirens** on EMS/police/fire vehicles, fitting additional vehicle bodywork (such as **boat tuna towers**, bumpers, racks, and modular fittings), applying **emergency & military liveries**, and browsing all model-compatible non-shop extras and parts.
- **Weaponized & Alternate Military / Emergency Vehicle Spawning:**
  - Expanded **Vehicle > Spawn Vehicle** across Military, Police, Emergency, Boats, APCs, Tanks, Helicopters, Aircraft, Trucks, and Cars so both **unarmed/stock** and **weaponized / special variants** are listed and spawn directly with their mounted turrets/weapons working and their matching showroom preview images displayed.
- **Motorcycle Suspension Adjustment (`Vehicle Customization > Wheels > Stance`):**
  - Added live suspension height lowering & raising directly inside **Stance** for **every motorcycle** (in addition to cars).

### Mods Phone Folder & Saved Outfit Speed
- **Automatic Modded App Routing & Launch Fix (`Mods` Phone Folder):**
  - Every third-party / add-on modded phone app (any non-base-game phone app) is now automatically routed into VITrainer's **Mods** phone folder so modded apps never overflow the phone's single-page home grid.
  - Fixed routed apps failing to open when selected inside the **Mods** folder—every modded app inside the folder now launches and runs normally.
- **Much Faster Saved Outfit & Saved Character Loading:**
  - Optimized outfit and swapped-character restoration to remove redundant per-item polling and roundtrips, making **Saved Outfits** and **Saved Characters** load dramatically faster.

### Installer (`VITrainer-Setup.exe`) Runner Management
- **Hover `×` to Permanently Remove Detected Runners:**
  - Hovering over any detected runner chip in `VITrainer-Setup.exe` reveals a matching top-right **`×`** button. Clicking it removes that runner from the list and persists it in `hidden_runners.json` so it stays hidden across sessions unless you manually add it again via **Browse...**.
- **Live Runner List Refresh Button:**
  - Added a **Refresh** button next to the runner list so you can re-scan runners and immediately clear "close this runner" warnings once you close a running translation layer, without restarting Setup.

## VITrainer v1.0.2 — Duffel Bags, Wheel Angle, Multi-Language, Total-Freedom Layering & UI Overhaul

### Character Customization, Duffel Bags & Persistence
- **Duffel / Stash Bag Customization (`Character Customization > Clothes > Bags`):**
  - Replaced the non-working clothing-table duffel entries with GTA VI's real carriable kit-object duffel/stash bag system (`PED::_SET_PRESET_OUTFIT_FOR_PED`, `OBJECT::_CREATE_KIT_OBJECT_ASYNC`, `TASK::TASK_CARRIABLE`, and live Kit Catalog discovery).
  - Includes all **19 verified GTA VI duffel/stash bag colors & textures** (with automatic clothing-ID fallbacks for styles 17 and 18) plus runtime Kit Catalog discovery for any additional duffel kits, a **Default (Character's Usual Bag)** reset option, and a **Parachute & Backpacks** submenu at the bottom for wearable backpacks.
  - **Live preview:** Highlighting any duffel bag in `Bags` previews it directly on your character (when not already carrying a real loot bag), and cleanly detaches and deletes the temporary preview bag when leaving `Bags`, closing the menu, or unloading.
  - **Live carried-bag swap (loot preserved):** Selecting a new duffel bag while already carrying one swaps the bag on your character immediately while transferring all stored loot items (drugs, jewelry, marked bills, etc.) and leftover loot cash—never deleting your old bag until the replacement is spawned and loaded.
  - Persists your chosen duffel bag per character (Lucia, Jason, and Character Swapped models), applies it automatically whenever you pick up drugs, jewelry, marked bills, or cash, and saves/restores it inside **Saved Outfits**.
- **Total-Freedom Outfit Layering:**
  - Overhauled clothing application so equipping any garment, jewelry piece, or accessory never auto-removes other items or categories (e.g., layer a bodysuit under a jacket, stack multiple clothing pieces, or combine multiple jewelry & accessories freely).
- **Sticky Character Identity & Outfit Persistence:**
  - Closing the mod menu or changing clothes in-game (hats, glasses, or masks from the radial wheel, shirts/shorts at a wardrobe or shop, or mission outfit changes) no longer reverts your hair, makeup, body shapes, anatomy, or unrelated equipped clothes—only the specific item changed in-game updates while everything else sticks.
- **Makeup Application Fix:**
  - Fixed makeup items visibly previewing on the character and then failing to equip with *"The game refused: the ped didn't change in time"* or *"The game didn't finish applying that appearance"*.
- **Saved Outfits Full-Layer Restoration:**
  - Fixed **Saved Outfits** skipping multiple worn items on load so every equipped clothing piece, accessory, layer, and matching duffel bag restores completely.
- **Skin-Tone-Matched Anatomy for Every Character:**
  - Ensured every Character Swapped ped and Saved Outfit spawns with complete, skin-tone-matched anatomy (nipples and genitalia—female anatomy for women, male anatomy for men).

### Vehicle Customization, Physics, Wheel Angle, Tire Grip & Autopilot
- **New: Wheel Angle (`Vehicle Customization > Wheel Angle`, below Tire Grip):**
  - Lets you increase or reduce front wheel steering angle (`0.40x`–`2.00x`) on top of whatever wheel kit (`Drift`, `Race`, `Street`, etc.) is currently fitted without changing wheel kits or mutating shared handling templates.
  - Dual-hook steering architecture (`GetVehicleSteeringLock` + wheel steering applicator) informs the game's drift/countersteer controller of your expanded lock, smoothly cancels opposing mid-drift recentering fight when Wheel Angle is increased so you can hold deeper drift angles cleanly, leaves `steer_assist` and rear-wheel steering uncorrupted, and strictly clamps front angles below `75°` so Ackermann geometry never crosses `90°` or latches wheels stuck turned or straight.
- **Independent Front & Rear Tire Grip (`Vehicle Customization > Tire Grip`, under Restore Condition):**
  - Moved **Tire Grip** into **Vehicle Customization** directly below **Restore Condition** and split it into independent **Front Tire Grip** and **Rear Tire Grip** controls with finer **0.05** step increments (`1.05`, `1.10`, `1.15`, ...).
  - Fixed live per-axle traction scaling so front and rear tire grip genuinely adjust traction on top of the active wheel kit (e.g., dialing extra grip into a Drift wheel kit without replacing it).
- **Wheel Lights Restored in Underglow:**
  - Added full color-selectable **Wheel Lights** directly inside **Vehicle Customization > Cosmetics > Underglow** (matching underglow's full color selection) and removed old/duplicate entries.
- **Autopilot Fixes (`Drive to Waypoint` & `Autopilot Speed`):**
  - Fixed **Drive to Waypoint** leaving the vehicle stationary and **Autopilot Speed** ignoring speed settings; the car now drives reliably to your map waypoint at the selected speed.
- **Vehicle Menu Reorganization:**
  - Moved **Vehicle Customization** directly below **Spawn Vehicle**.
  - Moved **Infinite Fuel** and **Invisible Vehicle** out of Vehicle Tools directly into **Vehicle** under **Infinite Boost**.
  - Moved the **Drift Mode** toggle inside Drift Mode Settings and renamed the submenu to **Drift Mode**.
  - Removed the redundant **Vehicle Tools** submenu and obsolete options (`Auto-Repair`, `Fly Mode`, `Handbrake`, `Add Nitrous`, `Engine Health`, `Interior Light`, `Mute Siren (Lights Only)`, `Refuel`, `Auto-Flip`, `Freeze Vehicle`, `Burnout`).

### Multi-Language Support
- **Automatic Game Language Detection & Full Menu Translation (`Menu Settings > Language`):**
  - Automatically translates every menu title, option, detail, and description into all **12 GTA VI languages** (`English`, `Spanish`, `Latin American Spanish`, `French`, `German`, `Italian`, `Portuguese (Brazil)`, `Polish`, `Russian`, `Japanese`, `Korean`, `Chinese`).
  - **`Game's Set Language`** (top option, enabled by default) automatically follows the language configured in your game; choosing any other language switches only VITrainer's menu while keeping the game in its original language.
  - Embedded custom Unicode/CJK Scaleform fonts (`VITrainerFont.ttf` / `VITrainerFont-Bold.ttf`) into `menu.gfx` for crisp Cyrillic, Japanese, Korean, and Chinese rendering.

### Menu UI, Branding & Organization
- **Minimalist Main Menu Icons:** Added clean, custom vector icons to the left of every main menu category.
- **Seamless Animated `Original Gradient` Header & Footer:** Both the **`VI`** header logo and the footer now feature a smooth, continuous left-to-right animated gradient matching the speed of the rainbow GitHub status text—with exact glyph-fitted knot projection on **`VI`** so it loops smoothly with zero snapback.
- **Centered Footer Branding (`By MERCY`):** Added white **`By`** and bold **`MERCY`** centered in the footer (dynamically matching the active Header Logo color or animated gradient).
- **Adjustable Menu Length (`Menu Settings > Menu Size > Menu Length`):** Extend visible menu rows from default up to **+4 additional rows** with clean, readable proportions.
- **Consistent Top Undo / Redo:** **Undo Last Change** and **Redo Last Change** are now always pinned to the top of every customization submenu.
- **Menu Cleanup:**
  - Renamed **Peds & Bodyguards** → **Bodyguards**.
  - Moved **World > Time & Physics** above **Water Menu** and added live clock display on the **Time & Physics** row.
  - Renamed **Saved Weapon Loadouts** → **Weapon Loadouts**; moved **Remove All Weapons**, **Refill Ammo**, **Fill All Owned Ammo Types**, and **Remove All Ammo** into **Weapons** below Weapon Tools; grouped weapon lists (**Assault Rifles** through **All Weapons**) under **Weapons > Weapons**; removed **Give All Weapons**, **No Reload**, and **Long Guns You Can Carry**.
  - Created **Camera > First Person** submenu containing **Native First Person**, **Adaptive First Person**, and **Realistic Steering Wheel**; removed the legacy **Camera View** menu.

### Controls, Camera & Graphics
- **Controller Support in Fly & Free Camera:** Both **Fly** and **Free Camera** now accept full controller movement alongside keyboard, including while the mod menu is open.
- **Pause & Horn Pass-Through While Menu Is Open:** Pressing **Start / Pause** or clicking **Left Thumbstick (Horn)** on a controller now works without closing the mod menu.
- **RB + D-pad Left Turn-Signal Suppression:** Holding **RB** blocks the vehicle's left turn signal so opening or closing VITrainer with **RB + D-pad Left** no longer flips your blinker on, while normal D-pad Left turn signals work as usual when RB is not held.
- **Screen Filters Sliders & Working Saturation:** Converted **Graphics > Screen Filters** (**Filter Strength**, **Exposure**, **Saturation**, and **Contrast**) into direct **0–200** sliders (100 = default) and fixed **Saturation** so live saturation adjustments actually take effect.

### Installation
Download **`VITrainer-Setup.exe`** directly (standalone web installer) or extract **`VITrainer-v1.0.2-Windows-x64.zip`** and double-click **`VITrainer-Setup.exe`**. Select your runner, click **Install now** (or **Update now**), and open the menu in-game with **F4** or **RB + D-pad Left**. [README](README.md) · [Installation and removal](docs/INSTALL.md).

## VITrainer v1.0.1 — New GUI Installer, Gameplay, Audio & Updates

### Redesigned Native Installer & Updater (`VITrainer-Setup.exe`)
- **All-new native Windows x64 GUI installer (`VITrainer-Setup.exe`):** Replaces the command-prompt installer with a sleek Vice City-themed setup experience featuring smooth fade-in on launch and smooth fade-out on **Done**, **Launch Game**, and **Skip Update** (instant close via top-right **X**).
- **Standalone web installer or offline ZIP:** Download `VITrainer-Setup.exe` by itself (automatically fetches & SHA-256 verifies the latest release ZIP from GitHub) or extract the full Windows x64 ZIP for offline installation.
- **Auto-detected clickable runner chips:** Discovers `LMB`, `VODKA`, `Whiskey`, `Larp`, and other compatible translation layers across your drives, with `Browse...` and drag-and-drop folder support.
- **Optional Mods customization:** Smart **Select All / Deselect All** toggle for all 13 integrated modules, remembered across updates and uninstalls.
- **Desktop & Start Menu shortcuts:** Optional checkbox (checked by default) creates `VITrainer - <Runner>` shortcuts with the VI icon pointing to `Launch-VITrainer.exe`, and removes them cleanly on uninstall.
- **Fast silent launch-time GitHub updates:** Enabled by default; `Launch-VITrainer.exe` holds your launcher (`vodka-launcher.exe`, `larp-launcher.exe`, `whiskey-launcher.exe`, etc.), checks GitHub silently (~1s, zero popup when up to date), and when an update exists shows **Current → New** version, **Update Now**, scrollable **Changelog**, and **Skip Update**.
- **Installer auto-update detection:** Opening an older local `VITrainer-Setup.exe` automatically checks GitHub and prompts to install the newer release.
- **One-click `Verify Files` (SHA-256 repair):** Checks every tracked installed file against its recorded manifest hash and offers one-click **Repair now** if any file is missing or modified.
- **Organized in-app `Open Logs` (`vise.log`) & post-install `Show Log` viewer:** Parses and organizes `vise.log` into color-coded sections (**Session Overview**, **Errors & Warnings**, **Loaded Plugins & Scripts**, **VITrainer Runtime**, **Recent Activity**) with mouse-wheel/arrow scrolling and one-click **Copy Log** to clipboard, plus **Show Log** and **Back** buttons on the completion screen.
- **Always-available `Changelog` button:** Bottom-right button displays the latest GitHub release notes anytime inside the setup window.

### In-Game Menu & GitHub Integration
- **More Features → GitHub:** Displays live **`Up to Date`** or **`Update Available`** status in smooth medium-slow rainbow scrolling text. Clicking opens GitHub when up to date, or opens a quick **VITrainer Update** submenu (**Open GitHub Release**, **View Changelog**, **Run Updater on Exit**) when an update is available.

### Gameplay, Audio, Vehicle & Character Features
- **Gameplay submenu (directly below Mods):**
  - **Hide HUD:** Reversible HUD hiding with crash-safe recovery snapshot on unexpected exit.
  - **Pause Game:** Pauses world simulation without suspending the trainer's script scheduler.
  - **Radio:** Track-aware skip forward/back across real track boundaries plus **Restart Song** (seek to zero).
  - **Mute Combat & Wanted Music:** Suppresses both wanted music and free-roam combat stems via `WantedMusicDisabled` flag + per-frame `INTERACTIVE_MUSIC`, `MUSIC_ONESHOT`, and mix gain hooks, restoring native volume afterward.
- **Lock Wanted Level:** Maintains the selected wanted level and supersedes Never Wanted when enabled.
- **Vehicle → Never Fall (above Customization):** Motorcycle rider protection that restores the ped's original knock-off mode on dismount or disable.
- **Induction Volume:** Independent turbo spool, blowoff/dump-valve, and supercharger gain controls.
- **Nearby Character Copying:** Transfers the native outfit collection, original variants, and captured physique controls while preserving protagonist identity, inventory, and phone.

### Compatibility & Stability
- **DXGI / Overlay Startup Compatibility:** Prevents conflicting optional secondary graphics hooks during startup with runner-local DXGI proxies or simultaneous RTSS + NVIDIA overlays (resolves LMB 0.8.1 startup access violation while keeping VITrainer and all remaining mods active).

### Installation
Download **`VITrainer-Setup.exe`** directly (standalone web installer) or extract **`VITrainer-v1.0.1-Windows-x64.zip`** and double-click **`VITrainer-Setup.exe`**. Select your runner, click **Install now**, and open the menu in-game with **F4** or **RB + D-pad Left**. [README](README.md) · [Installation and removal](docs/INSTALL.md).

## VITrainer v1.0.0 — First public release

The all-in-one GTA VI story-mode trainer with its built-in VISE script extender. This was the first release in the public version series.

- **Optional mod installation:** Yes, No, or Custom selection for thirteen extra mods.
- **Optional mod removal:** uninstall the whole trainer or only extra mods, and choose All or Custom.
- Remembered selections, with independent mod and user-setting preservation. Omitted Mods entries are marked Not Installed.
- Optional launch-time GitHub updates with Yes/No, verified downloads and offline fallback.
- BBC 0.7.72 with Body Studio 1.5.2 and VISF 0.1.32.
- Relocatable showroom cache, native shop color families, customizable livery layers and conflict-aware part previews with full appearance undo/redo.
- Body Studio enable/disable applies on restart. Wardrobe preview and commit handling follows the active swapped character and preserves confirmed outfits across wardrobe exits.
- Complete V1.0.0 version in the menu footer.
- Comprehensive README, feature catalog, VISE extender documentation, installation and removal guide, build guide, troubleshooting and credits.

Existing development gameplay includes vehicle customization and Engine Swap, showroom cards, extensive character and outfit customization, bodyguards, camera and driving tools, water/waves and wind, BBC 0.7.72, Native First Person, Manual Transmission and Discord RPC. Use the new installer once when upgrading from older 2.x development builds.

### Installation

Download and extract the Windows x64 ZIP, close your runner, run Install-VITrainer.cmd, choose Install / Update and select the runner, update preference and optional mods. Opted-in players launch using Launch-VITrainer.cmd inside the runner folder. Launch the game and open the menu with F4 or RB + D-pad Left. [README](README.md) · [Installation and removal](docs/INSTALL.md).
