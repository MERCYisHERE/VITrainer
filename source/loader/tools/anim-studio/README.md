# VISE Anim Studio

Local browser editor for MoVE v19 `.mrf` state machines and `.zcd` clip dictionaries. Draw states and transitions, export a strict `anim_graph.luau` module, and, when the game is running, drive the ped blackboard through DevBridge.

Python 3 standard library only. No packages.

## Run

```text
python tools/anim-studio/server.py
python tools/anim-studio/server.py --port 7155 --devbridge http://127.0.0.1:7149 --open
```

The page is `http://127.0.0.1:7155`. `--host` accepts only `127.0.0.1`, `localhost`, or `::1`.

Stock `vise.ini` `[dev_bridge]` listens on **19660**. The studio default is **7149** so it does not sit on the game port. Point the flag at the game when you want a live session:

```text
python tools/anim-studio/server.py --devbridge http://127.0.0.1:19660 --open
```

`VISE_DEV_BRIDGE_URL` overrides the default origin. `VISE_DEV_BRIDGE_TOKEN` or `--token` is sent as `Authorization: Bearer`.

Opening `index.html` as a file still edits the graph and can export from the page script. Inspect, server-side export, and live calls need this server.

## Canvas

- State nodes: clip dictionary, clip name, speed, loop, upper body, secondary, blend in, blend out, easing (`linear`, `ease_in`, `ease_out`, `smoothstep`, `ease_in_out`), pose scale, duration. Drag the card. Drag the out port onto another in port to add a transition.
- Transitions: trigger event, bool / float / int guards, blend time, priority, exit time, interruptible.
- Signal sidebar: add `bool`, `float`, `int`, `hash`, or `event`. Offline, the controls feed the simulator. Live, they write the ped blackboard.
- Import a `.mrf` or `.zcd` from the file picker or a path on this machine. A clip dictionary lists duration, track count, and bone ids. **Use** drops the clip onto the selected state or makes a new one.
- Presets: **Wave / Salute** (`vise_anim_smoke`) and **Locomotion** (`custom@loco`).
- **Export Luau** previews the module, then Copy or Download. The download name follows the graph name.
- **Simulate** steps the graph in the browser. Toggle signals, fire events, and watch the active card and its blend bar. No game required.

## Live

**Live** polls `GET /api/live/status` (DevBridge `GET /v1/health`). While it is on, the studio posts `POST /api/live/sync`:

| Action | Game call |
| :-- | :-- |
| `read` | `PLAYER::PLAYER_PED_ID`, `vise.anim.graph.get_bool` / `get_float` / `get_int` / `get_hash`, `vise.anim.is_playing` per state clip |
| `set` | `set_bool`, `set_float`, `set_int`, or `set_hash` |
| `event` | `send_signal` and `trigger_event` |
| `transition` | `request_transition`, then `vise.anim.play` when the state has a dictionary and a clip |

Cards whose clip `is_playing` is true get a live outline. Sliders are not overwritten by the poll. The eval box posts raw Luau through `POST /api/live/eval`.

The game does not expose `/v1/status` or `/v1/luau/eval`. The studio only calls `/v1/health`, `/v1/eval`, and `/v1/scripts`.

## HTTP API

`GET /` and `GET /index.html` serve the page. Every other route requires the header `X-Vise-Studio: 1` (a missing header is 403). There is no `Access-Control-Allow-Origin` header.

| Method | Path | Body | Result |
| :-- | :-- | :-- | :-- |
| `POST` | `/api/inspect-mrf` | raw bytes, multipart field `file`, or JSON `{"path":"..."}` / `{"bytes_b64":"..."}`. Optional `?dict=` | MoVE report plus a canvas graph: states, signals, clips, transitions. Invalid bytes are 422 with `valid: false`. |
| `POST` | `/api/inspect-zcd` | same shapes | Clips, duration, track count, bone ids |
| `POST` | `/api/export-luau` | graph JSON | `{ok, warnings, filename, luau}` |
| `GET` | `/api/presets` | | Wave / Salute and Locomotion |
| `GET` | `/api/live/status` | | `GET /v1/health`. Offline DevBridge is HTTP 200 with `reachable: false`. |
| `GET` | `/api/live/scripts` | | `GET /v1/scripts` |
| `POST` | `/api/live/eval` | `{"code","timeout_ms"}` | `POST /v1/eval`. Timeout is clamped to 50..10000 ms. |
| `POST` | `/api/live/sync` | `{"action":"read"\|"set"\|"event"\|"transition", ...}` | Builds the Luau above and evals it |

Uploads stop at 8 MiB. Eval source stops at 256 KiB and may not contain a null byte. A local `path` must be an existing `.mrf` or `.zcd` file.

## Export

The module starts with `--!strict`, requires `anim_graph`, and ends with `return graph`.

| Studio signal | `anim_graph` type |
| :-- | :-- |
| `bool` | `boolean` |
| `float`, `int`, `hash` | `number` |
| `event` | `trigger` |

A `-- kind=` comment keeps the studio kind. Speed is clamped to 0.05..8. Blend in and blend out are clamped to 0..1. `ease_in_out` is stored as `smoothstep`.

`interruptible` is written on the transition table. The runtime ignores fields it does not know. When interruptible is false and `exit_time` was omitted, the export also sets `has_exit_time = true` and `exit_time = 1`, so the clip has to finish before that edge can fire. An explicit exit time is always emitted.

A pose scale other than 1 also writes `pose_overrides.skel_root = { scale = ..., weight = 1 }`.

The last line is `-- studio-graph` plus the canonical JSON. Copy and Download keep that line so the graph can be loaded back. The preview hides it.

## Loopback

DevBridge must be `http` or `https`, a literal loopback host (`localhost`, `127.0.0.0/8`, or `::1`, including an IPv4-mapped loopback), with no userinfo, path, or query. Names are not resolved, so a decimal or hex address is refused. Redirects are refused. `HTTP_PROXY` is ignored. The proxy will not call any path except `/v1/health`, `/v1/eval`, and `/v1/scripts`.

## Tests

```text
python tools/anim-studio/test_anim_studio.py
python scripts/check-repo-integrity.py
python scripts/test-stream-anim.py
```

`test_anim_studio.py` covers `.mrf` and `.zcd` inspection, graph round-trip, Luau export checked with `scripts/validate-luau-scripts.py --strict`, and the loopback proxy against a local mock.
