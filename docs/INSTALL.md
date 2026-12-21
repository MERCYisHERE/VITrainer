# Installation, updates and removal

[Return to README](../README.md)

## Requirements

- Windows x64, an existing locally owned installation of GTA VI story mode and a compatible translation-layer runner for build 1.0.2.1.
- Sufficient space to extract the release, plus space for the locally generated showroom cache and a temporary update download.
- Internet access for the automatic update feature. A complete extracted release also supports offline installation.

The bundled script extender, compatibility adapters, plugin runtime, scripts and integration files are installed automatically. You select the folder containing the runner's executable. Keep the installed game data and runner in their normal locations.

## Install

1. Close the game and runner, including any game process using the target folder.
2. Download the latest stable Windows x64 ZIP from [VITrainer Releases](https://github.com/MERCYisHERE/VITrainer/releases/latest).
3. Extract all files to a normal folder. The ZIP includes the installer and its payload, plus license notices.
4. Double-click `Install-VITrainer.cmd`. Select **1 — Install / Update VITrainer**.
5. Select a discovered runner or browse to its installation folder. You can also drag the runner folder or executable onto the installer.
6. Wait for the installation to finish. It validates the bundle, tracks installed files, and prepares the local showroom cache if the game archive can be found.
7. Launch your runner normally, load story mode, and press F4 or RB + D-pad Left.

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

## Automatic updates

Running Install / Update checks the official repository's latest stable release via GitHub's release API. This uses the `trainer_version` in the current `vise-bundle.json`; VISE's independent runtime version is not used to compare VITrainer releases.

- If a newer stable release exists, the installer fetches the precisely named Windows archive and matching `.sha256` release asset. It verifies file size, SHA-256, and the GitHub-provided digest when present.
- The ZIP is checked for unsafe paths, duplicated entries, symbolic links and unreasonable expanded sizes before extraction. Its embedded version must match the release tag.
- The new installer is run against the selected runner with the update lookup suppressed in that child process. The normal manifest-based installation and rollback mechanisms perform the actual update. Temporary download/extraction files are removed afterward.
- If GitHub has no stable release, is offline, rate limits the request, or verification fails, the local extracted bundle is used. A newer installed package is protected from an identifiable downgrade.
- Download releases only from [MERCYisHERE/VITrainer](https://github.com/MERCYisHERE/VITrainer). The archive checksum ensures the downloaded artifact matches the value published with that release. It does not replace trust in the repository owner.

Install / Update checks once per install invocation. Uninstall is local and never queries GitHub.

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
Get-FileHash -Algorithm SHA256 -LiteralPath '.\VITrainer-v2.4.45-Windows-x64.zip'
Get-Content -LiteralPath '.\VITrainer-v2.4.45-Windows-x64.zip.sha256'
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
3. Select **2 — Uninstall VITrainer** and the original runner folder.
4. Confirm the uninstall and wait for the result.

The installer uses its installation record to remove files it owns, retain protected configuration and restore preserved loader backups where applicable. It leaves the game executable, archives, unrelated mods/scripts/plugins, and game saves in place. Existing compatible BBC Mod Manager files are protected. Do not manually erase the runner's entire `plugins`, `mods` or `scripts` folders on a shared installation.

Saved VITrainer settings and customizations remain available in `%LOCALAPPDATA%\VITrainer\data`. If you want an entirely fresh trainer configuration, back up that data folder and remove the relevant saved preferences after uninstalling. This optional action removes the corresponding saved customizations and profiles.

## Command-line usage

```bat
Install-VITrainer.cmd /install "D:\Path\To\Runner"
Install-VITrainer.cmd /uninstall "D:\Path\To\Runner"
Install-VITrainer.cmd /help
```

| Exit code | Meaning |
| --- | --- |
| 0 | Successful operation |
| 1 | Error, bad argument or failed verification |
| 2 | Local payload DLLs missing and no downloaded bundle available |
| 3 | Runner is still running or locked |
| 4 | Nothing to uninstall |

If a transaction fails, review the installer output for the exact failing path. [Troubleshooting](TROUBLESHOOTING.md) lists useful diagnostic files and steps.
