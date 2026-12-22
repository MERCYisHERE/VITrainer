# Build and release guide

[Return to README](../README.md) · [License and credits](../CREDITS.md)

## Prerequisites

- Visual Studio 2022 Build Tools with MSVC x64 C++ tools, Windows SDK and CMake.
- Rust MSVC toolchain and Cargo, with `x86_64-pc-windows-msvc` installed. Some integrated crates specify their own toolchain version in `rust-toolchain.toml`.
- Git and network access to fetch locked Cargo and CMake dependencies.
- Optional Haxe and Python for rebuilding the menu movie/branding and generated catalog utilities. The source tree includes the generated inputs needed by the normal trainer build.

## Repository layout

| Directory | Contents |
| --- | --- |
| `source/mods/examples/trainer/` | The Rust VITrainer menu, gameplay modules, catalogs and source assets |
| `source/crates/` | Trainer runtime, game layout and Rust API, injector and showroom tooling |
| `source/loader/` | VISE core, adapters, ABI/compatibility, Lua/native plugins, profiles, tests and SDK source |
| `source/mods/vitrainer-bbc/` | Integrated BBC host and module crates |
| `source/mods/native-first-person/`, `source/mods/manual-transmission/`, `source/mods/car-wardrobe/` | Companion plugin source |
| `scripts/` | Editable Luau/runtime scripts, configuration and examples |
| `plugins/`, `mods/`, `tools/`, `profiles/`, `sdk/` | Editable configuration, plugin/asset directories, tools, profiles and developer SDK |
| `licenses/`, `docs/` | Notices and public documentation |

Compiled runtime artifacts and bulky independent animation/audio packs are delivered through the release ZIP. For a complete bundle build, extract the matching Windows release into a separate clean build directory, then copy the repository's `source/` tree, `Build-VITrainer.bat` and any changed editable runtime files into that directory. Keep the matching independent companion binaries and their assets from the release. The plugin source tree includes the VITrainer-maintained components; upstream source and attribution for independently supplied components are linked in [Credits](../CREDITS.md).

## Build

Run the existing build wrapper from the complete bundle directory:

```bat
Build-VITrainer.bat
```

It compiles the Rust trainer and BBC plugin, Native First Person, Car Trunk Wardrobe, Body Preset Installer and Showroom tool, builds the VISE runtime/adapters/selected plugins using CMake and MSVC, builds Manual Transmission, and copies the outputs into the bundle via `source/Update-BundlePayload.ps1`. Compiler output is written to `build-log.txt`.

For a targeted trainer-only build from the repository:

```powershell
cargo build --release --locked --target x86_64-pc-windows-msvc --manifest-path source/mods/examples/trainer/Cargo.toml
```

The output is `source/mods/examples/trainer/target/x86_64-pc-windows-msvc/release/vitrainer.dll`, which is staged as `plugins/vise-menu.asi` in a release. The menu footer reads the trainer crate version at build time.

## Create subsequent GitHub releases

The installer's stable-release protocol intentionally matches these exact asset names:

```text
Tag: v1.0.0
VITrainer-v1.0.0-Windows-x64.zip
VITrainer-v1.0.0-Windows-x64.zip.sha256
```

For future updates, advance the trainer's public semantic version (v1.0.1, v1.0.2, and so on) in its `Cargo.toml`/`Cargo.lock` and the package's `vise-bundle.json` `trainer_version` (retain `trainer_release_series: 1`), update `Changelog.txt`, rebuild the changed components and regenerate `SHA256SUMS.txt`. Run the installer against a clean temporary runner folder to verify its bundle checksums and file transaction behavior. Test the new features in the matching game build as needed.

Package the complete Windows payload at the root of the ZIP (the installer and `vise-bundle.json` must be top-level). Keep the editable source in the GitHub tag. Include the accompanying licenses and component notices. The archive should contain the installed runtime, profiles, scripts, plugins, mods, SDK/tools and assets intended for redistribution. Exclude game files, title archives, generated texture caches, logs, user settings, credentials, private signing keys and compilation caches.

Create a checksum sidecar using the exact archive filename:

```powershell
$archive = 'VITrainer-v1.0.0-Windows-x64.zip'
$hash = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant()
"$hash  $archive" | Set-Content -LiteralPath "$archive.sha256" -Encoding ASCII
```

Publish the tagged release with the ZIP and `.sha256` together. Use a stable, non-draft, non-prerelease release for versions that the installer should automatically download. Drafts and prereleases remain manual test builds. Review the [release notes](../RELEASE_NOTES.md) and component licensing before attaching files to a public release.
