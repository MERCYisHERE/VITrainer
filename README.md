<p align="center">
  <img src="docs/assets/vitrainer-banner.png" alt="VITrainer" width="850">
</p>

# VITrainer

**The all-in-one GTA VI story-mode trainer, customization studio, driving toolkit, camera suite, and built-in script extender.**

[![Release](https://img.shields.io/github/v/release/MERCYisHERE/VITrainer?style=flat-square&label=VITrainer)](https://github.com/MERCYisHERE/VITrainer/releases/latest) [![Downloads](https://img.shields.io/github/downloads/MERCYisHERE/VITrainer/total?style=flat-square)](https://github.com/MERCYisHERE/VITrainer/releases) [![License](https://img.shields.io/badge/trainer-GPL--3.0--or--later-blue?style=flat-square)](LICENSE) [![Game build](https://img.shields.io/badge/game%20build-1.0.2.1-purple?style=flat-square)](#compatibility)

VITrainer is designed to be the only mod menu you need. Our most advanced release to date combines the game’s native capabilities, extensive character and vehicle customization, and several compatible mods into one consistent controller-friendly interface. Spawn and build a car, swap engines, create a character, direct a scene, change the weather, build a loadout, or extend the game with your own scripts from the same menu.

<p align="center">
  <a href="https://github.com/MERCYisHERE/VITrainer/releases/latest"><img src="https://img.shields.io/badge/Download-VITrainer%20Windows%20x64-E2169F?style=for-the-badge" alt="Download VITrainer"></a>
</p>

<p align="center">
  <a href="#menu-showcase">Showcase</a> · <a href="#install-in-a-few-clicks">Install</a> · <a href="#automatic-github-updates">Update</a> · <a href="#one-menu-a-complete-toolkit">Features</a> · <a href="#controls">Controls</a> · <a href="#built-in-script-extender-and-mod-support">Script Extender</a> · <a href="#uninstall">Uninstall</a> · <a href="CREDITS.md">Credits</a>
</p>

## Menu showcase

[![VITrainer main menu with player, vehicle, world and gameplay controls](docs/assets/gallery/01-VITrainer.png)](docs/assets/gallery/01-VITrainer.png)

Select any image to see the full-size menu. [Jump to installation](#install-in-a-few-clicks) · [View all features](#one-menu-a-complete-toolkit)

### Player and characters

| Player abilities | Character customization |
| :--- | :--- |
| [![Movement, stamina and wanted level options](docs/assets/gallery/02-Player.png)](docs/assets/gallery/02-Player.png) | [![Character swaps, clothing, accessories and saved outfits](docs/assets/gallery/03-Characters.png)](docs/assets/gallery/03-Characters.png) |

### Vehicles

| Vehicle showroom | Garage and tuning |
| :--- | :--- |
| [![Search for vehicles and preview model variants](docs/assets/gallery/04-Showroom.png)](docs/assets/gallery/04-Showroom.png) | [![Bodywork, performance, tire grip and wheel angle](docs/assets/gallery/05-Garage.png)](docs/assets/gallery/05-Garage.png) |

### Weapons and bodyguards

| Weapons and loadouts | Bodyguards |
| :--- | :--- |
| [![Weapon categories, rifle previews and saved loadouts](docs/assets/gallery/10-Weapons.png)](docs/assets/gallery/10-Weapons.png) | [![Choose squad weapons and issue commands](docs/assets/gallery/12-Bodyguards.png)](docs/assets/gallery/12-Bodyguards.png) |

### World and gameplay

| Weather and teleportation | Camera, HUD and audio |
| :--- | :--- |
| [![Weather settings, waypoints and saved locations](docs/assets/gallery/11-World.png)](docs/assets/gallery/11-World.png) | [![Camera options, HUD visibility and combat music controls](docs/assets/gallery/13-Gameplay.png)](docs/assets/gallery/13-Gameplay.png) |

### Mods and menu settings

| Optional mods | Menu appearance |
| :--- | :--- |
| [![Manual transmission, tire smoke and Photo Mode](docs/assets/gallery/14-Mods.png)](docs/assets/gallery/14-Mods.png) | [![Theme, colors, opacity, header and logo settings](docs/assets/gallery/16-Settings.png)](docs/assets/gallery/16-Settings.png) |

## New in v1.0.4

- **Volumetric Tire Smoke:** new optional mod. Real rolling smoke that follows RPM and wheel speed, on hard surfaces only, with drift trails that hang in the air. Change everything while you play.
- **Legal Open Carry:** new mod. Hold or wear a gun and nobody minds until you aim, shoot or are wanted.
- **Manual Transmission 0.3.0:** the gear decides the direction, Left Trigger is only the brake, and shifts with the clutch held are instant.
- **Weather that stays:** a weather picked in the menu holds until you change it, also on runners with their own "Weather Fix".
- **Saved per car:** Tire Grip and Wheel Angle are remembered for each exact vehicle.
- **Engine Swap sounds fixed:** new Turbo Sound and Supercharger Sound sliders, and only the fitted upgrade is heard.
- **Fast Run, No Ragdoll and clothing:** rebuilt movement options, and taking off a hat or using the shower no longer resets your look.
- **Smoother:** fixed short freezes and stutters caused by the menu.
- **VISE 1.2.0:** upgraded from 1.0.1, with all VITrainer loader changes carried over.
- **Setup:** all 14 optional mods, with cleanup of old separate tire smoke copies.

[Full changelog](Changelog.txt).

## Compatibility

- Windows x64, a compatible GTA VI story-mode runner, and game build **1.0.2.1**.
- One Windows release covers the installer’s recognized runner families. Actual feature availability depends on the runner’s implementation and the validated title image.

| Runner family | Select during installation |
| --- | --- |
| LARP and LARPCITY / Neo variants | The folder containing `larp.exe` or the relevant variant executable |
| LARP DILIH | The folder containing `larp-dilih.exe` or `dilih.exe` |
| VODKA / VODKA-AMD | The folder containing `vodka.exe`, `vodka-amd.exe`, or its compatible variant |
| TEQUILA (Classic & Native PC) | The folder containing `tequila.exe` or its launcher / `bin` folder |
| Darner, VIctory, ReVIctory, Vesper, Whiskey and related layers | The folder containing that runner’s executable |
| Other recognized compatible runners | Browse to their executable or runner directory |


- **VISE 1.2.0** is included, alongside the ViceHook 0.34.0-compatible ABI, Luau scripting, native plugins, layered XML/PSIN VFS resource streaming, native-mode runner support, and input support.
- Existing BBC Mod Manager installations use the compatibility bootstrap. VITrainer’s integrated BBC features and a standalone BBC installation are detected so both need not run the same feature twice.
- The release is for locally owned game files and offline story mode. The trainer bundle supplies its own runtime; game executables, RPF archives and game saves are supplied by your installation.

## Install in a few clicks

1. Close the game and its runner.
2. Download **`VITrainer-Setup.exe`** (standalone web installer — automatically fetches & SHA-256 verifies the latest release) **or** the full offline **`VITrainer-v1.0.4-Windows-x64.zip`** from [Releases](https://github.com/MERCYisHERE/VITrainer/releases/latest).
3. Double-click **`VITrainer-Setup.exe`** *(if using the ZIP, extract all files first and run `VITrainer-Setup.exe` from the extracted folder)*.
4. Pick your detected runner chip (`LMB`, `VODKA`, `TEQUILA`, `Whiskey`, `Larp`, etc.) or click **Browse...** to select any custom runner folder.
5. Keep or customize **Optional mods**, **Check updates on launch**, and **Desktop & Start shortcut**, then click **Install now**.
6. Launch using your new **VITrainer** Desktop/Start Menu shortcut (or `Launch-VITrainer.exe`), then press **F4** or **RB + D-pad Left** in-game to open VITrainer.

[![Installation overview showing runner selection, optional mods and launch](docs/assets/gallery/15-Setup-Overview.png)](docs/assets/gallery/15-Setup-Overview.png)

<details>
<summary><strong>View the installer and follow the three steps at full size</strong></summary>

[![VITrainer Setup home screen and installation log](docs/assets/gallery/06-Installer.png)](docs/assets/gallery/06-Installer.png)

#### 1. Select your runner

[![Choose a detected runner or browse to its folder](docs/assets/gallery/07-Select-Runner.png)](docs/assets/gallery/07-Select-Runner.png)

#### 2. Choose your mods

[![Select optional mods, save your choices and install](docs/assets/gallery/08-Choose-Mods.png)](docs/assets/gallery/08-Choose-Mods.png)

#### 3. Launch the game

[![Launch story mode and open VITrainer with F4 or RB and D-pad Left](docs/assets/gallery/09-Launch-Game.png)](docs/assets/gallery/09-Launch-Game.png)

</details>

<sub>Built-in tools include one-click <strong>Verify Files</strong> (SHA-256 repair), an organized in-app <strong>Open Logs</strong> (<code>vise.log</code>) reader with clipboard copy, and a live <strong>Changelog</strong> viewer.</sub>

If the installer cannot locate your game assets, you can still run the menu. The [installation guide](docs/INSTALL.md) explains the local showroom cache, explicit runner paths, manual/offline installations, verification and recovery.

### Automatic GitHub updates

**Check updates on launch** is enabled by default in `VITrainer-Setup.exe`. Starting the game through your **VITrainer** Desktop/Start Menu shortcut (or `Launch-VITrainer.exe` inside the runner folder) silently checks GitHub in the background (~1 second, no popup when up to date) before opening your launcher (`vodka-launcher.exe`, `larp-launcher.exe`, `whiskey-launcher.exe`, etc.).

When a newer release is available, the **Update Available** prompt opens showing your current and new versions, a live scrollable **Changelog**, **Update Now** (SHA-256 verified download and atomic install preserving all settings & optional mod choices), and **Skip Update** (remembers the skipped version and launches immediately). Inside the game, **More Features → GitHub** also shows live update status and lets you open the release, read the changelog, or trigger the updater on game exit.

## One menu, a complete toolkit

| Menu | What you can do |
| --- | --- |
| Player | Vitals, invincibility, movement, Fly, wanted level, wallet and bank, abilities, inventory, characters, outfits, physique, tattoos, jiggle physics and animations. |
| Vehicle | Searchable spawning with variants and showroom previews, saved builds, shop-style customization, stance, independent engine sound/torque/power swaps, induction, neon, Disco Ride, lighting, damage protection, handling, doors and utility controls. |
| Weapons | Categorized weapons and owned-weapon attachments, weapon picture cards, saved loadouts, ammo and carry options, adjustable impact effects, explosive melee, gravity gun and fire controls. |
| Teleport | Waypoints, saved locations, community destinations, coordinates, nearest/last vehicle and undo. |
| World | Weather and time, freezing the clock, game speed, gravity, traffic, population controls, rain, snow, winds, native ocean height and swell, city tools and chaos. |
| Peds & Bodyguards | Search and spawn people or animals, recruit and direct bodyguards, choose squad weapons, spawn attackers and inspect nearby characters. |
| Camera | Drift-follow camera with three control styles, vehicle and character customization framing, free camera with dolly paths, first-person adaptation, realistic steering wheel and adjustable camera motion effects. |
| Graphics | Screen filters, night and thermal vision, exposure, saturation, contrast, detail distance, independent sun glare, speed vignette and nitrous tint controls. |
| Mods | Body Studio, wardrobe and companion modules, VI Emotes, Lucia Emotes, photomode unlock, Car Trunk Wardrobe, Native First Person, Discord Rich Presence, Manual Transmission, Volumetric Tire Smoke and Legal Open Carry, with integrated settings. |
| Menu Settings | Themes, header artwork, logo colors and sizes, background blur, position, width, overall size, sounds, animations, saved profiles and diagnostics. |
| Progression | Mission tools, timer freezing, player/cosmetic unlocks and automatic map reveal. |
| Quick Access | Search, favorites, recent actions, menu profiles, live player monitor and Script Hook status. |
| More Features | Prop browser, HUD and entity monitoring, and Scripts & Mods for the built-in extension runtime. |

The [complete feature catalog](docs/FEATURES.md) explains the controls, preview behavior, persistence, and hardware/build-dependent features in greater detail.

## Controls

| Action | Keyboard | Controller |
| --- | --- | --- |
| Open / close | F4 | RB + D-pad Left |
| Navigate | Up / Down | D-pad Up / Down |
| Change a slider or variant | Left / Right | D-pad Left / Right |
| Confirm / activate | Enter | A |
| Back / cancel preview | Backspace / Esc | B |
| Page navigation | Page Up / Page Down | Hold D-pad Up / Down to scroll |

Hold directional controls for continuous navigation. Text-entry fields capture typing while active. The interface suppresses menu navigation inputs in the game and retains movement, look and supported vehicle controls. Closing the menu can restore the last page and highlighted row.

## Customization built around the game

VITrainer’s vehicle and character editors read game catalogs and shop-compatible assets. Highlighting an available part or garment loads a reversible preview, with live camera framing and current fitted/equipped state. Confirm to keep the selection. Back restores the prior appearance. Undo and redo make experimentation practical. Vehicle spawner and weapon picture cards are generated locally from the user’s installed game assets when a matching image exists, so the public release does not need to distribute those showroom textures.

Character Swap retains the protagonist’s identity to the game while applying a selected compatible NPC appearance. Jason and Lucia can have independent saved appearances, clothing and settings. Create reusable outfits and characters, revisit them after loading the game, or spawn a saved character nearby.

Engine Swap lets you independently choose a donor engine sound, torque curve and horsepower profile. It uses the game’s audio request and shop induction functions, offers factory restoration, and remembers swaps through VITrainer’s vehicle persistence. Stance adjustment uses the available game parts and meaningful physical units.

## Built-in script extender and mod support

VITrainer includes the VI Script Extender (VISE) runtime. It performs title/build detection, native invocation, script scheduling, native `.asi` plugin hosting, a Luau VM, custom overlay and UI APIs, game UI interfaces, package discovery, and two-layer virtual filesystem/resource streaming. There is a ViceHook compatibility library for supported plugins and Script Hook SDK headers for developers. Scripts and compatible plugin menus appear inside **More Features > Scripts & Mods**, with activation and reload controls where supported.

- Put Luau scripts in `scripts/`, native ASI plugins in `plugins/`, mount overrides in `mods/<mount>/`, stream resources in `mods/stream/`, or compatible one-folder packages in `packages/`.
- Use the bundled SDK, examples and VISE-backed APIs to add your own features.
- Read the [Script Extender and development guide](docs/SCRIPT-EXTENDER.md) for the exact layout, lifecycle and a starter script.

## Uninstall

1. Close the game and runner.
2. Open `VITrainer-Setup.exe` and switch to the **Uninstall** tab.
3. Choose **Remove VITrainer completely** or **Remove extra mods only**, select your runner chip, and click **Uninstall now**.

The installer uses its tracked-file manifest to remove VITrainer-owned files and restore preserved loader files where applicable. It retains game saves and unrelated mods. VITrainer profiles and saved customization data are kept in the user’s local VITrainer data directory. See the [uninstallation guide](docs/INSTALL.md) for command-line removal and optional profile cleanup.

## Documentation and development

- [Complete feature catalog](docs/FEATURES.md)
- [Install, update and uninstall](docs/INSTALL.md)
- [Script extender and plugin architecture](docs/SCRIPT-EXTENDER.md)
- [Building from source and packaging releases](docs/BUILD.md)
- [Troubleshooting and bug reports](docs/TROUBLESHOOTING.md)
- [Full changelog](Changelog.txt)
- [Credits and license notices](CREDITS.md)

## Credits and licenses

VITrainer is maintained by **MERCYisHERE**, with work based on Z-ROX, VISE, BBC Mods, Protagonist Swap, Kerosene reference data, ModMee catalogs, Mango features, the native first-person and transmission projects, and other contributors acknowledged in [CREDITS.md](CREDITS.md). The trainer source uses **GPL-3.0-or-later**. The VISE runtime and several libraries have their own permissive licenses; independent modules and asset packs retain their original terms. See [LICENSE](LICENSE), [licenses/](licenses), and the source subdirectories.

This community project is independent of Rockstar Games and Take-Two Interactive. GTA and Grand Theft Auto are their respective trademarks. All game characters, artwork and other game assets remain the property of their respective owners.
