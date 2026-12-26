# Credits and third-party notices

VITrainer is maintained by **MERCYisHERE**. Thank you to the mod and translation-layer developers whose implementations, research, catalogs, tools and libraries helped make the project possible. VITrainer's source and release preserve applicable copyright and license notices. The following credits distinguish the integrated components from projects consulted during development.

## Foundations and integrated software

| Project / contributor | Contribution to VITrainer | Source and license |
| --- | --- | --- |
| **KLVS and Z-ROX contributors** | Original trainer/runtime foundation, layout tables, menu/movie architecture and game feature implementation. VITrainer extends and reorganizes this foundation. | GPL-3.0-or-later; [trainer source license](https://github.com/MERCYisHERE/VITrainer/blob/main/source/LICENSE). |
| **letilav0 / VISE contributors** | VI Script Extender 0.9.10 core, native ABI, Luau integration, game UI, native profiles, package APIs, native plugin loader, runtime overlays/input, VFS, texture loader, SDK, tools and wardrobe data. | [VISE](https://github.com/letilav0/VISE), MIT; [license](licenses/VISE.txt). |
| **Ethan Aldrich / 0x000NULL, ViceHook** | Story catalog and story VM research; VISE implements native ViceHook-compatible APIs (0.30.0 ABI). | [ViceHook](https://github.com/0x000NULL/vicehook), MIT; [notice](licenses/vicehook.txt). |
| **fxceless / BBC Mods** | Included modules from release 0.7.86 (Body Studio 1.5.5, VISF 0.1.41, Lucia Emotes 0.1.2, Classic Mode, wardrobe, Chainsaw, Car Trunk Wardrobe) and associated integration. | [BBC Mods](https://github.com/fxceless/bbc-mods), GPL-3.0-or-later, see the included component source. |
| **fxceless / BBC Wardrobe** | Native wardrobe and car trunk wardrobe implementation. | [BBC Wardrobe](https://github.com/fxceless/bbc-wardrobe), component GPL-3.0-or-later license. |
| **Sweet-Victory** | Protagonist Swap alpha 1.4, the basis for the Character Swap method ported via BBC Mods. | [Protagonist Swap](https://github.com/Sweet-Victory/protagonist-swap-mod), GPL-3.0-or-later. |
| **TrustNo1 and Darner contributors** | Darner callhook research/hooks used by the Character Swap implementation. | GPL-3.0-or-later; see [catalog and theme notices](licenses/Catalog-and-themes.txt). |
| **ACDevkit and Kerosene contributors** | Reference appearance/catalog data, clothing naming, animation categorization, and native feature implementation research. | [Kerosene](https://github.com/ACDevkit/Kerosene), MIT reference-data notice included. |
| **joeplenty** | Original catalog/theme data copyright preserved in the trainer tree. | MIT, [catalog and theme notices](licenses/Catalog-and-themes.txt). |
| **NotHGM / Save Garage** | Item, preset and weapon-name data, including shop names, via After Hours Save Lab research. | [Save Garage](https://github.com/NotHGM/save-garage); original GPL-3.0 notice and attribution in [catalog notices](licenses/Catalog-and-themes.txt). |
| **ModMee Character Editor contributors** | Clothing names, wardrobe categories and model/texture data research from 0.25.1. | Original project and supplied catalog data; see the wardrobe catalog source. |
| **OpenVI / OpenRAGE contributors** | Asset indexing and model/wardrobe/vehicle matching research; the VITrainer catalog combines local game identifiers with available reference names. | Original project terms; local game-derived image extraction is handled separately. |
| **Lorkydey / MangoMenu contributors** | Physique controls, camera-relative Fly implementation and Disco Ride integration, based on the supplied 1.1.0-beta.24 release. | [MangoMenu](https://github.com/Lorkydey/MangoMenu), MIT; see the trainer’s individual modules. |
| **0xAuro / NativeFirstPerson** | Native first-person camera integration and its configurable settings, based on v0.2.1. | [NativeFirstPerson](https://github.com/0xAuro/NativeFirstPerson), GPL-3.0-or-later. |
| **jackonick / Manual-6** | Native manual transmission implementation and gear gauge research, ported into Eq Transmission control and integrated with VITrainer. | [Manual-6](https://github.com/jackonick/Manual-6), GPL-3.0-or-later; [transmission credits](licenses/ManualTransmission-CREDITS.md). |
| **Eq Transmission Control contributors** | Supplied transmission plugin 0.1.0 and the integrated controls/settings. The component preserves the Manual-6 credits. | GPL-3.0-or-later, [component source](https://github.com/MERCYisHERE/VITrainer/tree/main/source/mods/manual-transmission). |
| **michaelpopi1 / GTA-VI-Rich-Presence** | Discord Rich Presence exporter, bridge and display configuration. | [GTA-VI-Rich-Presence](https://github.com/michaelpopi1/GTA-VI-Rich-Presence), GPL-3.0. |
| **VI Emotes contributors** | Emote wheel, animation/audio coordination, pose playback, controls and companion assets. The accompanying original readme credits the RDR2 “Emote Wheel and HUD” project and VISE. | [Original upstream reference](https://www.nexusmods.com/reddeadredemption2/mods/11628?tab=files&file_id=34928); [included original notes](scripts/vi_emotes/LEGGIMI.txt). |

## Development references and compatibility research

During VITrainer development, the supplied implementations from **Menyoo DX12**, **Worldsmith**, **ViceX-darner**, **M0 Mod Menu**, **Kerosene**, **Z-ROX**, **MangoMenu**, **ModMee Character Editor**, the **GTA6FLOODMODMP** water mod and the community's asset investigation tools were studied for feature organization, vehicle previews, wardrobe names, animation behavior, model swaps, camera/movement and other game interfaces. Contributions are acknowledged here where the development history identifies those references. The current implementation and feature behavior are documented in the trainer source, not necessarily identical to each referenced tool.

- [ViceX-darner](https://git.gtahub.st/Draco/ViceX-darner/releases/tag/v1.0.3), Draco and contributors.
- [M0 Mod Menu](https://github.com/AntiDajjal/m0-mod-menu), AntiDajjal and contributors.
- [Script Hook VI](https://github.com/Geckomacabre/Script-Hook-VI) and [Script Hook VI .NET](https://github.com/Geckomacabre/Script-Hook-VI-DOT-NET), Geckomacabre and contributors, reviewed as compatibility references. The shipped native compatibility runtime is VISE.
- [VODKA](https://github.com/skuza-oss/vodka), skuza-oss and the translation-layer contributors, and the developers of LARP, LARPCITY, DILIH, Darner, VIctory and related compatible runners. Their executables are independent of VITrainer.

The README organization also draws inspiration from the public documentation for [Chiev VI](https://github.com/Lechefdev/chiev-vi), [MangoMenu](https://github.com/Lorkydey/MangoMenu), and [Kerosene](https://github.com/ACDevkit/Kerosene).

## Libraries, fonts and build tooling

- [Luau](https://github.com/luau-lang/luau), Roblox Corporation, MIT — embedded scripting runtime. [License](licenses/Luau.txt).
- [Dear ImGui](https://github.com/ocornut/imgui), Omar Cornut and contributors, MIT — VISE overlay and developer UI. [License](licenses/DearImGui.txt).
- [MinHook](https://github.com/TsudaKageyu/minhook), Tsuda Kageyu, BSD-2-Clause — dependency of the transmission implementation. [License](licenses/MinHook.txt).
- DejaVu fonts and contributors — menu typography. [Font license](licenses/DejaVu.txt).
- Rust/Cargo, Haxe, Python, CMake, MSVC, and the Rust and C++ dependencies listed in the respective Cargo manifests, lockfiles and CMake configurations.
- Rockstar Games / Take-Two Interactive — Grand Theft Auto VI, its story, characters, worlds, vehicles, names, music, art and game assets. Their trademarks and game content remain their respective property.

## Licensing and redistribution

The trainer source family is GPL-3.0-or-later, as identified by `source/LICENSE`, its Cargo manifest and the inherited source notices. VISE and its MIT-licensed parts, data and independent components retain their own notices. The historical MIT notice created for the VITrainer repository and source bundle remains in `licenses/`; it does not change the inherited copyleft terms of GPL components. Individual packages may contain separate license or asset notices. The presence of an attribution alone does not grant redistribution rights for an asset.

Keep the original component licenses, credits and applicable corresponding source when redistributing modified software. See [LICENSE](LICENSE), [licenses/](licenses), and the original component subdirectories. VITrainer is an independently maintained project; the upstream contributors are not responsible for this release or its support.
