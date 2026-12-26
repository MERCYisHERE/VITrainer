# In-game AnimGraph visualizer

`scripts/lib/anim_visualizer.luau` draws a live state machine on the HUD. It sits on [`anim_graph.luau`](../scripts/lib/anim_graph.luau), mounted `.mrf` networks (`vise.anim.graph`), and FK pose overrides (`vise.anim.pose`). The overlay uses `vise.ui` clip rects, gradients, and pixel text when the host has them, and solid rects plus `draw_text` when it does not.

The runnable four-state demo is [`anim_visualizer_demo.luau`](../scripts/examples/anim_visualizer_demo.luau). The graph contract itself is in [custom animations](custom-animations.md).

## Quickstart

Copy `scripts/lib` (at least `anim_graph.luau` and `anim_visualizer.luau`) into the watched scripts folder, then copy the demo beside it. Start the game. The panel opens in the top-left.

```luau
local AnimVisualizer = require("anim_visualizer")

local vis = AnimVisualizer.new({
    title = "ANIM",
    bind_player = true, -- first tick grabs PLAYER_PED_ID when natives are up
    auto_publish = true, -- snapshot about 4 Hz
})

vis:attach({
    default = "idle",
    params = { do_wave = { type = "trigger" } },
    states = {
        idle = { dict = "vise_anim_smoke", clip = "static_pose", loop = true, duration = 1 },
        wave = { dict = "vise_anim_smoke", clip = "wave_test", duration = 1.6 },
    },
    transitions = {
        { from = "idle", to = "wave", when = { { param = "do_wave" } } },
        { from = "wave", to = "idle", has_exit_time = true, exit_time = 0.9 },
    },
})

vis:mount() -- vise.on_tick + vise.ui.on_hud + unload. Call once, during init.
```

`mount` is init-only, same as `vise.on_tick` and `vise.ui.on_hud`. From your own tick, call `vis:step(dt)` and from the HUD callback call `vis:draw()`. Neither call throws when the overlay is down: `draw` returns false.

F4 and F5 are the demo defaults. `vise_trainer.luau` also uses F4–F11, and the UI kit uses F4 and F5. Pass `binds` if those mods are loaded together:

```luau
AnimVisualizer.new({
    binds = { toggle_visible = "F6", toggle_interactive = "F7" },
})
```

## Attach a state machine

`vis:attach(target)` accepts either shape:

- A descriptor (`states`, `transitions`, `params`, `default` or `entry`). The visualizer builds the graph, calls `start(nil)` or `attach(ped)` when `ped` is set, and steps it. `opts.drive` defaults to true. `destroy` / a later `attach` destroys that owned graph.
- A live `AnimGraph` (`tick` and `_layers`). Driving defaults to **off**, so your tick is the only one that steps it. Pass `drive = true` when the visualizer should step it.

`vis:layout()` returns a copy of the node boxes and edge polylines. Entry is column 0. Specific edges set the depth. States nothing points at share the last column. Wildcard edges come in from the left of the target. The active node uses a hot border, a blend-weight bar, and `phase 0.00 -> 1.00`. The last transition stays lit and fades (default 1.15 s, `opts.fade`). Other edges that can fire this frame are drawn as available, with the signal or guard text on them (`evt:do_wave`, `pace > 0.40`, `exit 0.90`, `guard` for a function `when`).

## Blackboard and `.mrf` signals

Every graph parameter is watched on attach: number as `float`, boolean as `bool`, trigger as `trigger`. Floats and ints keep a short sparkline. Bools draw ON / OFF.

```luau
vis:set_signal("pace", 0.8)
vis:fire("do_wave")
vis:get_signal("saluting")
vis:watch("IsAiming", "bool", "mrf") -- source "mrf" reads vise.anim.graph
vis:unwatch("IsAiming")
```

`mrf` reads and writes need a ped (`set_ped`, or `bind_player`). Kinds are `bool`, `float`, `int`, `hash`, and `trigger` (graph only). Mounted networks show up as name, MoVE version, state count, and signal count. The demo watches the first signal of the first listed network when `vise.anim.graph.list` returns one.

`vis:jump("wave")` is `force_state`. The trace marks that line `[jump]`.

## Clip timeline and pose

The clip strip shows dictionary, clip, rate, loop, upper body, secondary, ease, blend-in, and blend-out for the active state. The blend curve is the same one the graph uses: linear and `blend_in == 0` are full weight; `ease_in`, `ease_out`, and `smoothstep` ramp from 0 to 1 across `blend_in` seconds.

Pose rows are the active state's `pose_overrides`: bone, euler, quat, weight. In interactive mode, Left / Right scrub the weight, Enter or M mutes, N solos, R clears local weights and mutes, calls `vise.anim.pose.clear` on the ped, and writes the authored overrides back. Local weights are applied again after the graph step so the graph's enter-time sync does not wipe a slider.

## Trace

The bottom strip keeps the last 24 lines, oldest dropped first:

```text
idle -> wave_in [evt:do_wave] 180ms
pace 0.00 -> 0.80
fire do_wave
```

`vis:trace()` returns `{ t, text }` in seconds since the visualizer was created. A line is written when the active state changes. The tag is the edge that explains the change: a trigger, the condition text, `[guard]`, `[exit 0.90]`, or `[jump]`.

## Snapshot for external tools

`vis:snapshot()` is a plain table. `vis:snapshot_json()` is the same bytes. `vis:publish()` stores it, emits it, and updates the in-process hook.

| Channel | Name |
| :--- | :--- |
| Event | `anim_visualizer:snapshot` (`AnimVisualizer.EVENT`) |
| Storage key | `anim_visualizer.snapshot` |
| Export | `anim_visualizer.snapshot` via `vise.exports.provide` (returns `AnimVisualizer.latest`) |
| Callback | `AnimVisualizer.on_snapshot = function(snap) end` |

Schema is `vise.anim_visualizer.snapshot.v1`. Fields: `name`, `time`, `running`, `interactive`, `visible`, `active` (`state`, `phase`, `elapsed`, `blend`), `states`, `transitions` (`available`, `hot`, `label`), `signals`, `clip`, `pose`, `log`, `mrf`, `last_transition`. Numbers are finite. `auto_publish` is off unless you set it. `publish_interval` defaults to 0.25 s.

## Hotkeys

Interactive mode starts off. F4 and F5 work either way. The rest apply only while interactive. One new press is handled per step. Left stick X scrubs the selected float, int, or pose weight while `|lx| >= 0.55`. Hold Shift for a 5× step (0.05 becomes 0.25 on floats).

| Key | Pad | Action |
| :--- | :--- | :--- |
| F4 | | Show or hide |
| F5 | | Interactive on or off |
| Up / Down | D-pad up / down | Move the selection (nodes, then signals, then pose bones) |
| Left / Right | D-pad left / right, LX | Scrub a float, int, or pose weight |
| Enter | A | Jump to the state, toggle the bool, fire the trigger, or mute the bone |
| Tab | RB | Next panel |
| R | B | Reset pose |
| M | X | Mute the selected bone |
| N | Y | Solo the selected bone |

`vis:command("down")` runs the same actions without a key. `vis:selection()` is `{ panel, id, index }`.

## Options

`AnimVisualizer.new(opts)`:

| Field | Default | Meaning |
| :--- | :--- | :--- |
| `title` | `"ANIM"` | Header label |
| `visible` | true | Draw the panel |
| `interactive` | false | Keys edit the graph |
| `drive` | auto | Step an owned graph; do not step a live one |
| `auto_publish` | false | Publish on the interval |
| `publish_interval` | 0.25 | Seconds between publishes |
| `bind_player` | false | Attach `PLAYER_PED_ID` once |
| `fade` | 1.15 | Seconds the last edge stays hot |
| `binds` | table above | Replace any action name |

Offline, with no HUD bridge, `draw` returns false and the graph, trace, and snapshot still run. That is what `hosts/mod-test/samples/anim_visualizer` checks.
