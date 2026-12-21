# Built-in script extender

[Return to README](../README.md) · [Build from source](BUILD.md)

VITrainer bundles **VI Script Extender (VISE) 0.9.1**, maintained by [letilav0](https://github.com/letilav0/VISE), with the VITrainer-specific runtime integration. The bundle declares native ABI **1.10** and ViceHook compatibility ABI **0.20.0**. The runtime is independent of the trainer's v2.4.45 release version.

## How the runtime works

1. **Bootstrap:** the runner loads the standard `xinput1_4.dll` adapter or the native-mod bootstrap. The adapter forwards the underlying input API and loads `vise_core.dll` when the compatible host is ready.
2. **Title detection:** VISE matches the mapped title image against the shipped profile by image size and COFF build timestamp. Native mappings for build 1.0.2.1 are loaded and checked before execution. The supplied native catalog contains 6,829 mapped entries, with the verified subset determined at runtime.
3. **Game-thread execution:** the native dispatcher schedules supported actions in the game's script context. The script scheduler supports ticks/fibers and controlled waits, while rendering callbacks consume cached state. This separates gameplay work from the DX12 overlay thread.
4. **Plugin loading:** the core discovers native `.asi` plugins in `plugins/`, connects their VISE ABI or supported compatibility ABI and exposes runtime services. It also hosts the Luau plugin and scripts in `scripts/`.
5. **Menu bridge:** VITrainer's Rust trainer plugin (`plugins/vise-menu.asi`) provides the in-game menu, receives controller/keyboard events and calls the runtime. Compatible plugin/script pages appear under **More Features > Scripts & Mods**.
6. **Storage and assets:** plugins and scripts can use runtime settings, structured storage and game-aware UI APIs. The virtual filesystem redirects supported loose game paths; the streaming loader registers individual resources and add-ons using the game's resource managers. The texture plugin supports custom textures.

## Install a compatible mod

| Location | Purpose |
| --- | --- |
| `scripts/*.luau` | Luau scripts hosted by VISE; libraries/examples are included |
| `plugins/*.asi` | VISE native C/C++/Rust plugins and compatible native ASI plugins |
| `mods/<mount>/<path>` | VFS Layer 1 loose-file replacement for the named virtual mount |
| `mods/stream/` | VFS Layer 2 individual streamed assets, including compatible replacements |
| `mods/stream/addon/` | Early registration of custom streamed assets and native map-type registries |
| `mods/textures/` | Custom texture assets for the VISE textures plugin |
| `packages/<package-id>/` | Compatible VISE one-folder mod package |
| `profiles/` | Matched game image and native maps |
| `sdk/` | SDK headers, Luau typing, examples and development configuration |

Review a plugin's supported game build and loader interface before installing it. Keep shared runtime files and existing mod-specific dependencies consistent. VISE's [compatibility documentation](https://github.com/MERCYisHERE/VITrainer/blob/main/source/loader/docs/compat-layer.md) describes supported native ViceHook and ScriptHook-VI ABI interfaces. A separate managed .NET ScriptHook runtime is a distinct host and is not guaranteed by the native ABI adapter.

### Inside the menu

- **Luau Scripts** — discover, enable/disable and reload scripts; create a starter script or install an available example. The runtime supports multiple active scripts; the trainer caps its managed active list for resource use.
- **Plugin Menus** — open menus registered by native plugins or supported Luau scripts, including input, VFS and custom mod pages.
- **Plugins** — inspect loaded/disabled native plugins and use reload controls where supported. Some native hooks require a lifecycle that completes on game restart; use the plugin's status feedback for a refused reload.
- **Script Hook Status** — see the current runtime/hook status via Quick Access.
- **Mod packages** — preserve separate files, metadata and entrypoints for compatible mods under `packages/`.

## A small Luau script

Create `scripts/hello-vitrainer.luau`, enable it from Scripts & Mods, then check `vise.log`:

```lua
local ticks = 0
vise.log("Hello from VITrainer")

vise.on_tick(function()
    while true do
        WAIT(1000)
        ticks += 1
        vise.log("VITrainer script seconds: " .. tostring(ticks))
    end
end)
```

The script uses the same public `vise.log`, `vise.on_tick` and `WAIT` functions demonstrated by the shipped reminder example. `WAIT` resumes the same scheduled handler. A script that calls natives should verify native availability and use the mapped game-thread tick rather than a rendering callback. See `scripts/examples/` and `scripts/lib/` for additional API usage.

## Native SDK and APIs

Native plugins use the versioned `vise_host_api_v1` contract. `sdk/include/` contains the C, C++ and game/native API headers. `sdk/examples/` includes a minimal plugin and a custom menu plugin. The runtime exposes native invocation, tick handlers, script waits, event bus, logging, input, game UI, overlay drawing, save/blob and other supported services. `sdk/compat/` contains the compatibility SDKs; `sdk/luau/vise.d.luau` provides developer type declarations.

Relevant upstream references are included with the source:

- [VISE architecture, API and release information](https://github.com/MERCYisHERE/VITrainer/blob/main/source/loader/README.md)
- [Compatibility interfaces](https://github.com/MERCYisHERE/VITrainer/blob/main/source/loader/docs/compat-layer.md)
- [VFS plugin](https://github.com/MERCYisHERE/VITrainer/blob/main/source/loader/plugins/vise-vfs/README.md)
- [Bundle manifest](../vise-bundle.json)
- [Trainer development interfaces](https://github.com/MERCYisHERE/VITrainer/blob/main/source/docs/interfaces.md)

## Local data and diagnostics

VITrainer uses local state for menu profiles and saved customization records. Plugins can maintain their own config and storage. Debug and trace captures can reveal native call parameters and asset IDs; keep those captures local unless needed for a reproducible bug report. Avoid committing game archives, personal saves, generated showroom caches and logs into a mod repository.
