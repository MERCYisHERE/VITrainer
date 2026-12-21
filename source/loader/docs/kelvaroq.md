# VISE for Kelvaroq

This build of VISE runs as a **Kelvaroq script hook** instead of an
`xinput1_4.dll` proxy. Kelvaroq loads the hook before the game's first code and
calls `kelvaroq_on_title_mapped`; `vise_kelvaroq_hook.dll` then loads
`vise_core.dll` from the same folder and starts VISE Core. The rest of VISE
(`vise-menu.asi`, `vise-vfs.asi`, `vise-mnk.asi`, `vise-luau.asi`, profiles,
scripts and `vise.ini`) works as in a normal VISE install.

## Install

1. Extract the whole `VISE-Kelvaroq-<version>-windows-x64.zip` folder to a
   permanent place, for example `C:\Vidya\Kelvaroq\vise-kelvaroq\`.
   Keep every file together: the hook looks for `vise_core.dll`, `vise.ini`,
   `profiles/`, `plugins/`, `scripts/` and `mods/` beside itself.
   Do **not** copy these files into the game's folder.
2. Open Kelvaroq, go to **Mods** (`Ctrl+3`).
3. Click **Add a script hook.** and pick `vise_kelvaroq_hook.dll` from the
   folder you extracted to. It stays where it is and is used in place.
4. Launch the game normally. Wait for shader compilation, then press **Insert** (the default) to open VISE Menu.

Kelvaroq only loads the hook for normal launches. Benchmarks and preparations
set script hooks aside automatically.

## Verify

- Kelvaroq Mods page: the hook is listed and tagged **Loaded** after a game.
- `%APPDATA%\Kelvaroq\session.log`: a `host dll "...\vise_kelvaroq_hook.dll" loaded`
  line and no `refused` line.
- In the hook folder, after a launch:
  - `vise-kelvaroq.log` shows the mapped image base/size and bootstrap result.
  - `vise.log` shows `matched target image: build='1.0.2.1'` and the loaded
    plugins (for example `loaded plugin 'vise-menu.asi'`).

## Use mods

- Windows x64 `.asi` plugins: put them in `plugins\` beside the hook.
- Luau scripts: put `.luau` files in `scripts\` beside the hook.
- Loose files and stream overrides: use the `mods\` folder beside the hook.
- Before updating, back up your settings and mods. Extract the new bundle
  separately and copy your settings across. Extracting over an existing
  installation replaces `vise.ini`.

## Build the bundle

From the repository root in PowerShell with Visual Studio x64 installed, run

```powershell
cmake -S . -B build -A x64 -DVISE_BUILD_ADAPTERS=ON -DVISE_BUILD_HOSTS=ON -DVISE_BUILD_PLUGINS=ON -DVISE_BUILD_LUAU_PLUGIN=ON
cmake --build build --config Release
ctest --test-dir build -C Release -R vise.adapter.kelvaroq --output-on-failure
./scripts/package-kelvaroq-bundle.ps1 -Version 0.6.1
```

The ZIP in `build/dist/` includes the VISE ViceHook compatibility bridge.
Skip the runner installer and proxy for this setup.

## Remove

Remove the hook from Kelvaroq's **Mods → Script hooks** list, then delete the
folder. Nothing is installed into the game folder or into Kelvaroq itself.

## Notes and limits

- The bundled profile targets GTA VI build `1.0.2.1` whose executable matches
  `profiles/1.0.2.1.json` (SHA-256
  `e95020b2fa4a721db3df59fdecf75621730ac559d8835252f6c3b658d5a08993`).
  Another game build needs its own profile and native map; do not force it.
- Kelvaroq's `docs/mods.md` notes that two ScriptHook-type script hooks conflict.
  If another hook that takes over the script thread is loaded, keep only one.
- A crash report lists VISE modules as third-party modules. If the game stops
  with VISE loaded, read `vise.log` and `vise-kelvaroq.log`, then turn plugins
  or scripts off one by one (move them to `plugins/.disabled/` or
  `scripts/.disabled/`).
