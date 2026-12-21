# Live native call tracer

Tracing starts off. To capture unnamed natives during a mission, add this section to the runner's `vise.ini` and restart.

```ini
[tracer]
enabled = true
unnamed_only = true
dump_on_shutdown = true
log_file = "vise_native_trace.jsonl"
```

All three switches default to `false`. The default output is `vise_native_trace.log` in the runner directory. Shutdown writes JSON Lines for a `.jsonl` suffix and text otherwise. Use a separate filename for each experiment because a dump replaces the file.

## Isolate an action

1. Check `stats().game_hook_active` after the profile loads. On Windows x64 build 1.0.2.1 the core checks the interpreter call site before installing the hook. A mismatch leaves game capture unavailable. Only calls mapped to a verified or discovered handler hash can be recorded. VISE calls through the live native trampoline are captured separately.
2. Collect an idle baseline, then call `clear_records` immediately before performing the action. Repeat with one variable changed. An unnamed hash has no name in the loaded build's native maps. A missing map can make known calls appear unnamed.
3. Disable tracing and read `snapshot_summary` with room for `unique_hashes` rows. Compare hit counts, the last four argument slots and the first result slot against the baseline. A repeatable correlation gives a candidate to investigate.
4. Use `add_allow` to focus on candidates and `add_block` to suppress noisy hashes such as `WAIT` or `GET_FRAME_TIME`. A block always wins. `clear_filters` clears both lists and keeps the flags.

## Control from a plugin

Include `<vise/native_tracer.hpp>` and link the core import library or resolve `vise_core_get_native_tracer_bridge` from `vise_core.dll`. Pass `api.ctx` to each function. The following captures unnamed game calls with a 250 ms minimum interval per hash.

```c
vise_native_tracer_api_v1 api = {0};
if (vise_core_get_native_tracer_bridge(&api, sizeof api) &&
    api.version == VISE_NATIVE_TRACER_API_VERSION && api.size >= sizeof api) {
    api.set_flags(api.ctx, 1, 1, 0, 250); /* unnamed only, game, mods, interval */
    api.clear_records(api.ctx);
    api.set_enabled(api.ctx, 1);
    /* Later, after the action, call these from the same plugin. */
    /* api.set_enabled(api.ctx, 0); */
    /* api.dump_to_file(api.ctx, "mission.jsonl", VISE_NATIVE_TRACE_JSONL); */
}
```

Both sources default on, with no throttling. Filtering precedes counting. Throttling affects only the event ring. `total_hits` and the frequency-sorted summary include suppressed repeats and evicted events until cleared. `record_event` also accepts an externally observed call. The tracer assigns its own sequence, time and catalog name.

## Read the output

Dumps and `snapshot_recent` show retained calls oldest first (4,096 by default). Text shows the sequence, monotonic microseconds, source, hash, name, arguments and result. JSONL uses one object per line, numeric sources (`1` game, `2` mod), and hexadecimal strings for hashes and raw slots to preserve all 64 bits. `arg_count` is the full slot count, while `args` contains at most four input slots. A zero result can also indicate a void call or an unreadable result. Raw slots may contain process addresses.
