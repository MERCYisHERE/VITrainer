# Installation, updates and removal

[Return to README](../README.md)

## Requirements

- Windows x64, an existing locally owned installation of GTA VI story mode and a compatible translation-layer runner for build 1.0.2.1.
- Sufficient space to extract the release, plus space for the locally generated showroom cache and a temporary update download.
- Internet access for the automatic update feature. A complete extracted release also supports offline installation.

The bundled script extender, compatibility adapters, plugin runtime, scripts and integration files are installed automatically. You select the folder containing the runner's executable. Keep the installed game data and runner in their normal locations.

## Install

1. Close the game and runner, including any game process using the target folder.
2. Download **`VITrainer-Setup.exe`** (standalone web installer) **or** the latest full Windows x64 ZIP from [VITrainer Releases](https://github.com/MERCYisHERE/VITrainer/releases/latest).
3. Double-click **`VITrainer-Setup.exe`** (if using the ZIP, extract all files to a normal folder first and run `VITrainer-Setup.exe` from there).
4. Pick a detected runner chip (`LMB`, `VODKA`, `Whiskey`, `Larp`, etc.), click **Browse...**, or drag and drop your runner folder onto the installer window.
5. Configure **Optional mods**, **Check updates on launch**, and **Desktop & Start shortcut** (all checked by default), then click **Install now**.
6. Wait for installation to finish. You can click **Show Log** to inspect the installation timeline, **Verify Files** anytime to check SHA-256 integrity, or **Open Logs** to view an organized summary of `vise.log`.
7. Launch using your new **VITrainer** Desktop/Start Menu shortcut (or `Launch-VITrainer.exe`), load story mode, and press **F4** or **RB + D-pad Left**.

A standard runner installation uses the XInput proxy and VISE core. An existing BBC Mod Manager XInput loader is preserved; `mods/vitrainer-bootstrap.dll` starts VITrainer through the existing loader. The installer protects existing compatible config files, custom mods and user data. The loader can discover the target title even when its executable name differs from the runner name.

### Resulting layout

```text
<runner folder>/
  <runner executable>.exe
  xinput1_4.dll                 # VITrainer loader or preserved compatible loader
  vise_core.dll                 # Integrated VISE runtime
  ViceHook.dll                  # Native compatibility library
  vise.ini                      # Runtime settings
  vise-bundle.json              # Runtime/package version manifest
  .vitrainer-install-manifest.json
  plugins/                      # Trainer, Luau, VFS, textures and companion ASI plugins
  profiles/                     # Title build and native function maps
  scripts/                      # Luau scripts, libraries and examples
  mods/                         # Native bootstrap, supported native mods and loose assets
    stream/                     # Individual streamed resource overrides/additions
  tools/                        # RPC companion and showroom extraction tools
  licenses/
```

The menu keeps its own appearance, profiles and saved vehicle/character/outfit data under `%LOCALAPPDATA%\VITrainer\data`, with runtime script state in the appropriate script storage directory. Keep this folder when updating. Some older installations migrate their original VISE settings and saved data to the current layout.

## Choose optional mods

After selecting the runner, the installer offers:

| Option | Result |
| --- | --- |
| 1 — Yes | Install all sixteen extra mods. |
| 2 — No | Install VITrainer and the built-in script extender with optional modules disabled. |
| 3 — Custom | Select the exact add-ons to install by entering their list numbers, separated by commas. |

The list shows the currently installed selection. Enter on the initial prompt retains the previous selection. Custom accepts `all`, `none`, or numbers such as `1,8,9,12`. All choices retain the basic trainer and VISE runtime. The shared integration plugin only initializes the chosen optional modules; a missing optional menu entry displays Not Installed, with instructions to rerun the installer.

| Number | Optional module |
| --- | --- |
| 1 | Classic Mode |
| 2 | Undress Wheel |
| 3 | Mandy & Vicky Wardrobe Tab |
| 4 | Chainsaw Weapon |
| 5 | VI CBBE Body Studio & Naked Wardrobe |
| 6 | Unlocked Photomode |
| 7 | VI Emotes |
| 8 | Car Trunk Wardrobe |
| 9 | Native First Person |
| 10 | Discord RPC |
| 11 | Manual Transmission |
| 12 | Lucia Emotes |
| 13 | VISF |
| 14 | Volumetric Tire Smoke |
| 15 | Legal Open Carry |
| 16 | Radio Volume |

On updates, the installer removes deselected VITrainer-owned runtime files where their recorded content still matches; preserves independent mods and modified user configuration/presets; and keeps a shared hook only where a selected dependent module requires it. The stored selection is in `plugins/VITrainer-OptionalMods.ini`.

## Automatic updates

Choose Yes at installation to enable GitHub updates. The installer creates `Launch-VITrainer.cmd` in the selected runner folder. Use it each time you start the game to check the official repository's latest stable release via GitHub's release API. This uses the `trainer_version` in the current `vise-bundle.json`; VISE's independent runtime version is not used to compare VITrainer releases.

- If a newer stable release exists, choose Yes to update before launching or No to continue with your installed version. When accepted, the installer fetches the precisely named Windows archive and matching `.sha256` release asset. It verifies file size, SHA-256, and the GitHub-provided digest when present.
- The ZIP is checked for unsafe paths, duplicated entries, symbolic links and unreasonable expanded sizes before extraction. Its embedded version must match the release tag.
- The new installer is run against the selected runner with the update lookup suppressed in that child process. The normal manifest-based installation and rollback mechanisms perform the actual update. Temporary download/extraction files are removed afterward.
- If GitHub has no stable release, is offline, rate limits the request, or verification fails, the local extracted bundle is used. An explicitly selected older local bundle can be installed even with automatic updates enabled. Launch-time updates install only newer releases.
- Download releases only from [MERCYisHERE/VITrainer](https://github.com/MERCYisHERE/VITrainer). The v1.0.0 public installer recognizes legacy 2.x development packages and migrates them into the new sequence. Download v1.0.0 once if you have an older pre-public installer. The archive checksum ensures the downloaded artifact matches the value published with that release. It does not replace trust in the repository owner.

If you opt out, neither the installer nor the launch helper checks GitHub. Uninstall is local. The launcher checks and updates before starting the normal runner; a failed check or declined update launches the installed game.

### Manual and offline update

Download a release, extract it, close the runner, and execute its installer. To force an offline install in a Command Prompt, use the local archive and set:

```bat
set VITRAINER_SKIP_UPDATE=1
Install-VITrainer.cmd /install "D:\Games\GTA VI\VODKA"
set VITRAINER_SKIP_UPDATE=
```

Use your actual runner path. Normal install/update preserves the menu preferences and game saves.

### Verify the downloaded release manually

The release ZIP has a separate SHA-256 sidecar named `VITrainer-v<version>-Windows-x64.zip.sha256`. Compare it to the hash printed by PowerShell:

```powershell
Get-FileHash -Algorithm SHA256 -LiteralPath '.\VITrainer-v1.0.0-Windows-x64.zip'
Get-Content -LiteralPath '.\VITrainer-v1.0.0-Windows-x64.zip.sha256'
```

The package also contains `SHA256SUMS.txt` for installer-managed files. A checksum error means the downloaded or extracted payload is incomplete or has changed. Re-extract the verified archive before retrying.

## Showroom images

The installer searches for the local game assets and builds the picture cache using `tools/VITrainer-Showroom.exe`. A missing picture does not prevent spawning a vehicle or equipping a weapon. If the game folder cannot be found, explicitly set the game root in a Command Prompt:

```bat
set VITRAINER_GAME_ROOT=G:\Games\Grand Theft Auto VI\AMERICAS
Install-VITrainer.cmd /install "G:\Games\Grand Theft Auto VI\Translation Layers\VODKA"
```

The game root is the folder with `data.rpf`; the runner is the separate folder containing the runner executable. Generated showroom images remain local to the installation. On VODKA, streamed resource paths must also be visible through the translation layer's virtual-drive mapping.

## Uninstall

1. Close the game and runner.
2. Run `Install-VITrainer.cmd` from the extracted release.
3. Select **2 — Uninstall VITrainer or Extra Mods**. Choose the full trainer or extra mods only, and select the original runner folder.
4. For extra mods only, choose **All** or **Custom**. Enter the numbers of the mods to remove; unselected mods and VITrainer remain installed. Full uninstall removes the managed trainer installation.

The installer uses its installation record to remove files it owns, retain protected configuration and restore preserved loader backups where applicable. It leaves the game executable, archives, unrelated mods/scripts/plugins, and game saves in place. Existing compatible BBC Mod Manager files are protected. Do not manually erase the runner's entire `plugins`, `mods` or `scripts` folders on a shared installation.

Saved VITrainer settings and customizations remain available in `%LOCALAPPDATA%\VITrainer\data`. If you want an entirely fresh trainer configuration, back up that data folder and remove the relevant saved preferences after uninstalling. This optional action removes the corresponding saved customizations and profiles.

## Command-line usage

```bat
Install-VITrainer.cmd /install "D:\Path\To\Runner"
Install-VITrainer.cmd /uninstall "D:\Path\To\Runner"
Install-VITrainer.cmd /uninstall-mods "D:\Path\To\Runner"
Install-VITrainer.cmd /help
```

| Exit code | Meaning |
| --- | --- |
| 0 | Successful operation |
| 1 | Error, bad argument or failed verification |
| 2 | Local payload DLLs missing and no downloaded bundle available |
| 3 | Runner is still running or locked |
| 4 | Nothing to uninstall |

For unattended install or optional-mod removal, set `VITRAINER_OPTIONAL_MODS=all`, `none`, or a comma-separated list such as `1,8,9,12`. On `/install` the list is the set to keep; on `/uninstall-mods` it is the set to remove.

If a transaction fails, review the installer output for the exact failing path. [Troubleshooting](TROUBLESHOOTING.md) lists useful diagnostic files and steps.
