# VISE Roadmap

Engineering roadmap for **VISE** (*VI Script Extender*), targeting **v0.3.0** and subsequent releases.

All milestones below follow VISE's core invariants: offline single-player only, zero static executable patching, pure C11 append-only public ABI (`sdk/include/vise.h`), zero-warning builds (`-DCMAKE_COMPILE_WARNING_AS_ERROR=ON`), and binary-verified GTA VI `1.0.2.1` native evidence.

---

## Current Verified State (`main` / `v0.3.0` In-Progress)

| Area | Verified State |
| :--- | :--- |
| **1.0.2.1 Native Audit & ECS** | **6,829 / 6,829 (100.0%)** handlers verified across 58 namespaces (`profiles/natives.1.0.2.1.json`, `0` hash/RVA mismatches), **1,051** deduplicated ABI discrepancies (`docs/ragetools-diff-report.md`, `docs/ragetools-pr-patches.json`), **11 / 11** `signature-differs` resolved, **873** deep-disassembled natives across **12** binary RE datasets, **227** mapped ECS components (**494** fixed-domain + **357** polymorphic RVAs, **2,100** struct fields) |
| **Unnamed Native Discovery (Pass 1–3)** | **648** binary-proven `_0x...` handlers (**427 `HIGH`** + **221 `MEDIUM`**) across **Pass 1** (349 core), **Pass 2** (110 secondary), and **Pass 3** (189 2-hop / ECS / ABI), plus **5** binary contradictions and automated promotion triage (`scripts/promote-discovered-natives.py`, 0 duplicates) |
| **Upstream PR Packager & Profile Diff** | Phased `ragetools/vi-natives` PR packager (`scripts/generate-ragetools-prs.py`: **45 + 192 + 814 = 1,051** patches, CI-checked) and multi-build `scripts/profile-diff.py` CLI (`scripts/test-profile-diff.py`) |
| **Runtime & Fault Isolation** | Windows x64 (`xinput1_4.dll` proxy + `vise_core.dll` + SEH guard) and Linux x64 (`libvise_core.so` `LD_PRELOAD` + `ms_abi` bridge + W^X `mmap` detour + POSIX signal guard), 128-byte AVX2-safe return buffers, `0x03DE2550` script-thread detour, and W^X + runtime stress CTest suite |
| **SDK & Luau Runtime** | C11 ABI `1.1` + header-only C++20 `<vise_game.hpp>` (including Pathfind, Zones, and Freecam helpers), Luau `0.748` (`vise-luau.asi` / `libvise-luau.so`) with sandboxed `require()` (`scripts/lib/`), configurable `vise.ini` limits, zero-X11 Linux `evdev` input backend for `vise.input`, full-catalog **6,829-native** `sdk/luau/vise.d.luau` across all 58 namespaces, and VS Code Modder Kit (`sdk/vscode/`) |
| **Trainer & Developer Portal** | `vise-menu.asi` (D3D11 click-through overlay with DPI/Wine hardening & UI scale presets, incremental catalog search over 329 vehicles & 106 weapons, `1.0.2.1` paints/cosmetics, JSON loadouts, zones & pathfind, pit-stop quick actions, bodyguards, safe `Jason <-> Lucia` swap, `PluginMenuRegistry`, Luau Script Manager), `vise-manage` CLI, and GitHub Pages Developer Portal (`site/` with Pass 1–3 discovery filters, ABI hazard badges, and ECS Explorer) |

---

## `v0.3.0` — Native Upstream Sync, SDK Ergonomics & Cross-Platform Hardening

### 1. Upstream `ragetools/vi-natives` ABI Patching & Unnamed Handler Triage
- [x] **Phased `ragetools/vi-natives` PR Packager (`scripts/generate-ragetools-prs.py`):** Automated, CI-verified generation of all 7 phased PR package files covering **1,051** deduplicated ABI fixes (`45` Phase 1 critical crash hazards, `192` Phase 2 high-severity ABI & naming fixes, `814` Phase 3 medium stubs & `Any` -> concrete type upgrades).
- [x] **Pass 2 & Pass 3 Discovery + Promotion Triage (`scripts/promote-discovered-natives.py`):** Expanded binary-proven discovery from 349 to **648** unnamed natives (**Pass 1**: 349, **Pass 2**: 110, **Pass 3**: 189; **427 `HIGH`** + **221 `MEDIUM`**, **5** Tier-1 contradictions) with automated v0.3 promotion candidate bundles verified in CI.
- [ ] **Submit & Merge Phased Upstream PRs to `ragetools/vi-natives`:** Open and shepherd Phase 1 (45 critical crash hazards), Phase 2 (192 high ABI/naming fixes), Phase 3 (814 stubs & type upgrades), and Tier-1/Tier-2 promoted discovery batches upstream.

### 2. Luau Runtime (`0.748+`) & VS Code Modder Kit
- [x] **Full-Catalog Luau Type Definitions (`sdk/luau/vise.d.luau`):** Expanded `sync-luau-stubs.py` generation to cover all **6,829** verified natives across all **58** namespaces with binary-verified ABI signatures and hazard annotations.
- [x] **Shared Module Loading & Configurable Limits:** Implemented sandboxed `require()` against `scripts/lib/` and configurable script/source/storage limits in `vise.ini` with safe upper bounds.
- [x] **Linux Input Support for `vise.input`:** Implemented a zero-X11-dependency Linux `evdev` input backend for `vise.input.is_key_down()` so hotkey-driven `.luau` scripts work on Linux (`xmem` / SteamOS) as well as Windows.
- [x] **VS Code Modder Kit Packaging (`sdk/vscode/`):** Added workspace tasks, `vise.ini` schema validation, `vise-manage` scaffolding, and showcase mods (`speed_trap`, `quick_bookmarks`).

### 3. Cross-Platform Wine/Proton, DXVK & Linux `xmem` Hardening
- [x] **Overlay DPI & Wine/Proton Hardening:** Hardened `OverlayD3D11` (click-through `WS_EX_LAYERED | WS_EX_TRANSPARENT`, DPI scaling, UI scale presets, and Wine/DXVK focus/composition edge cases).
- [x] **W^X & Runtime Stress CTest Suite:** Hardened Windows/Linux runtime paths (W^X `mprotect` fallbacks, edge-case fault isolation) and expanded automated CTest coverage with runtime stress tests.
- [ ] **Live-Runner Verification Matrix (`xmem` / Linux Vesper / SteamOS):** Complete live in-game verification across `xmem`, Linux Vesper, and Gamescope/Proton builds (split PE64 segments, `ARCH_GET_GS` vs. `VISE_LINUX_SKIP_TLS_CHECK=1`, hot-reload latency).

### 4. `vise-menu` Trainer Roadmap
- [x] **Vehicle Paints & Cosmetics Expansion:** Wired `1.0.2.1` paints, plates, liveries, wheels, tints, and pit-stop quick-actions into `vise-menu`.
- [x] **Ped Spawning, Bodyguards & World Zones:** Added bodyguards & companions, zones & pathfind utilities, pre-swap teleport safety, and Luau Script Manager polish.
- [x] **Catalog Search & Loadout Presets:** Added incremental text filtering over all **329** vehicles and **106** weapons plus JSON-backed player/vehicle loadout presets under `%LOCALAPPDATA%\VISE\`.
- [x] **Plugin Submenu Registration (`PluginMenuRegistry`):** Exposed an append-only registration path so third-party C++ `.asi` plugins and `.luau` scripts can mount custom submenus, toggles, and actions inside `vise-menu`.

---

## `v0.4.0` — C ABI `1.2`, Native Linux Overlay & Multi-Build Readiness

- [ ] **Append-Only C ABI `1.2` (`sdk/include/vise.h`):** Maintain strict binary compatibility with ABI `1.1` plugins while evaluating append-only additions for typed event pub/sub across C++/Luau boundaries, structured UI menu registration, and async asset-streaming helpers.
- [ ] **Native Linux Menu / Overlay Backend:** Evaluate a lightweight Vulkan/Wayland or runner-hosted `ImDrawList` backend so `libvise-menu.so` and `vise.ui.*` render natively on Linux (`xmem` / SteamOS) without requiring Wine/D3D11.
- [x] **Multi-Build Profile Diff Tooling (`scripts/profile-diff.py`):** Added automated profile-diff CLI & test suite (`scripts/test-profile-diff.py`, CI-verified) to onboard future GTA VI builds without changing plugin source code; next step is generalizing pattern/signature descriptors for future PC builds.
- [x] **Developer Portal Enhancements (`site/`):** Surfaced all **648** binary-proven unnamed discoveries (Pass 1–3 badges & filter pills), **227** ECS components (`494` fixed-domain + `357` polymorphic RVAs), **1,051** ABI hazard badges, and all **12** binary RE datasets in the searchable portal.

---

## Non-Goals

To keep VISE focused, maintainable, and legally clean, the following remain **out of scope**:
- **Online / Multiplayer support:** VISE is strictly offline, single-player only.
- **Static executable patching or asset redistribution:** No game binaries, `.rpf` assets, memory dumps, decryption keys, or compatibility layers will ever be committed or bundled.
- **Breaking C ABI `1.x` compatibility:** Existing `.asi`/`.so` plugins compiled against `vise.h` `1.1` must continue to load without recompilation across `1.x` minor updates.

---

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for local build/CTest setup and ABI rules. To propose a milestone or report a native ABI/RE finding, open an issue using the templates in [`.github/ISSUE_TEMPLATE/`](.github/ISSUE_TEMPLATE/).
