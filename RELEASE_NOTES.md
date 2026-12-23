# VITrainer v1.0.1 — New GUI Installer, Gameplay, Audio & Updates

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
