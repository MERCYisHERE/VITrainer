# Phone

[Back to the UI docs index](README.md)

## Phone

The native bridge tracks the wallpaper key and adds custom tiles to the home grid.
Tile launches use the phone event queue. See the [1.0.2.1 bindings and render-target trace](../re-deep/phone-3d-apps-1.0.2.1.md). The phone is not native UI: its home
grid, reminders, WhatUp conversations, social feed and wallpaper are **script-heap objects owned by
the phone's script** (`cellphone` `0xC44A10D7`). The handbook's proven implementations hook the
script command stream and mutate those objects with the VM's type registration, GC handles and list
writes; VISE core has no general VM object writer, so calling a title constructor alone would produce
an unregistered object and no draw.

The app-grid field defaults to `home+0x28`, where `home` is the registered object's
VM fields at object `+8`. Issue #339 reports `home+0x30` on `victory-amd.exe` / 1.0.2.1:
script-heap field placement is not established by the executable profile alone. The bridge
accepts that alternate only when the script clears that exact field on the registered home
and a guarded probe validates its list, pointer-sized array elements, grid-wrapper class,
and bounded count/length/capacity (including an empty array). Other nearby fields are ignored.
The selected offset drives all grid reads and append/remove notifications and survives home
recreation; hook/runtime reset restores the default. No other home-field offsets are inferred.

Repeated peeks of an Accept record queue one pending app launch. Queue drain, another live
event, a changed input index, or a fully polled app permits a later launch even when the script
reuses its event buffer.

| Surface | State | Missing piece |
|---|---|---|
| `phone.app_add` / `app_remove` | implemented | Tiles use an explicit picture key and land during the title?s fill window. |
| `phone.home_apps` / `unlocked_apps` / `home_status` | implemented | Current grid, unlocked subset and paging state. |
| `phone.selected_app` | implemented | Current home focus while inputs are enabled. |
| `phone.open_app` | custom only | Queues an ordinary custom app's launch by registration name or ID. |
| `phone.messages` | read-only | Stored message hashes, thread hashes, slot numbers and raw state. |
| `phone.reminders` | NOT_SUPPORTED | No verified reminder record layout. |
| `phone.app_poll` | implemented | Consumes pending launches for a registered home tile. |
| `phone.app_add(..., stock_id)` | implemented | Clone tile: opens a stock app, named with the mod's label. |
| `phone.app_lock` | implemented | The game's "not available" line in the pill. |
| `phone.app_dot` | implemented | Shows or clears the red notification dot on a registered home tile. |
| `phone.label_watch` / `label_show` / `label_rows` | implemented | Other words in a stock screen's data-bound texts, rows a save lacks on the Settings screen. |
| `phone.reminder_add` | NOT_SUPPORTED | reminder item `0x3233D6B0` in the home object's list `+0x30` |
| `phone.message_send` | NOT_SUPPORTED | WhatUp `0xCBA665B2` conversation `0xE6AAEE78` and its message list |
| `phone.feed_post` | NOT_SUPPORTED | social app `0x09D28E26` / post `0x94B462FC` list. Luau mods draw a shared feed instead: [Social feed](social-feed.md). |
| `phone.wallpaper_set` | implemented | Home object `+0x50` write and field notify; repeated at each open. |
| `phone.picture_set` | NOT_SUPPORTED | the same app-object picture fields |
| `phone.is_open` / `screen_rect` / `set_screen_rect` | implemented | Lock-free phone open state and normalized (`0..1`) phone screen rect calibration for custom apps and live canvases. |
| `phone.screen_state` / `overlay_set` | implemented | Thread-safe phone home lifecycle snapshot (`home_active`, grid clear/fill/change generations, focus kind/id, `native_overlay_busy`) and optional overlay occupancy signaling with auto-reset on phone close, grid rebuild, core restart, and script unload. |
| `phone.call_show` / `call_update` / `call_end` / `call_state` | implemented | Hooks `UiCallScreen` (`0xDD4396C6`, class `0x15D17818`) via `_REGISTER_OBJECT`/`_DATABINDING_UNREGISTER_OBJECT`/`_EVENTS_UI_NOTIFY_FIELD_CHANGED` for live caller name, status, icon, background and `_isOnCall` state overrides with GC-pointer safety and clean restore. Programmatic launch from a closed phone reports `can_launch=false` / `UNAVAILABLE` (armed for next registration). |

Icons and wallpaper pictures are ready on the native side once the object layer exists: `picture_load`
returns an asset id and the asset override/gate above answers it. The Lua names, argument checks and
offline error paths are live.

### Reading the phone from a script tick

Use the raw `vise.gameui.phone` table. Calls return `false, reason` on failure.
A closed or rebuilding home can return `unavailable`.

```luau
local phone = vise.gameui.phone
local function focused_name()
    local app, reason = phone.selected_app()
    if not app then return nil, reason end
    return app.display_name or string.format("0x%08X", app.label_hash)
end
```

- `home_apps()` returns the populated slots of the page shown in grid order,
  including locked tiles. On a later page every slot is an app of ours
  (`custom`). `unlocked_apps()` filters out locked rows.
  Both return dense Luau arrays. Each row has `id`, `tile_id`, `label_hash`,
  zero-based `slot`, `custom`, `locked` and optional `display_name`. A clone's
  registration ID distinguishes it from the stock tile with the same `tile_id`.
  Names are available for labels known to the bridge. Stock names may be absent.
  Neither list includes apps on other pages.
- `selected_app()` returns one such row. The bridge tracks focus records on
  channel `0xC44A10D7` and checks the current slot, ID and label before returning
  it. Before the first focus event, after focus loss or Back, or while inputs
  are disabled, the result is `false, "not_found"` on a readable grid.
- `home_status()` reports `free_slots` before custom tiles, zero-based
  `page_index`, `page_count` and `overflow_mode`: `"pager"` when the apps take
  more than one page, else `"none"`. `"cycle"` (the one-free-slot cycling
  before full pages) is no longer reported.
- `open_app(id_or_name)` accepts a numeric registration ID or the string key
  passed to `app_add`. With home inputs active it queues one launch for an
  unlocked ordinary custom app, including one on another page. The registering
  script consumes it with `app_poll` or `GameUI.update()`. The caller gains no
  ownership. An unknown key returns `not_found`. A locked app returns `unavailable`.
  Stock tiles and clones return `not_supported` by ID. Manual clone
  launches still work. The verified event reader at RVA `0x044D1130` copies a
  record via `0x04035E90`. The select producer at `0x02325920` uses hash
  `0x26D96F23`. The home launch delegate expects `0xE15DE0A1` and reads the
  controller's focused ID at `+0xB8`. A safe direct stock dispatch has yet to
  be verified. The bridge leaves the controller and queue untouched.
- `messages()` reads occupied save slots across phones in slot order. Each
  row has `slot`, `message_hash`, `thread_hash` and raw `state`. These are stored
  records, with no inference about sender, read status or localized text.
  Request a snapshot on demand because it scans the readable script heap.
  The Luau limit is 4,096 occupied slots. Larger results return `out_of_memory`.
  A missing or ambiguous save returns `unavailable`. An unsupported build or
  byte mismatch returns `not_supported`.
- `reminders()` returns `false, "not_supported"`. The candidate home list at
  `+0x30` and item hash `0x3233D6B0` do not establish its fields or ownership.

The append-only C entries are `phone_home_apps` (includes status),
`phone_selected_app`, `phone_open_app` and `phone_messages`. Check the table
size before accessing an entry. For messages, pass a null buffer and zero
capacity to query the count. Retry with a larger buffer on `VISE_ERR_OUT_OF_MEMORY`.
Only consume rows on success.

The 1.0.2.1 message reader checks the message and thread table references
at RVAs `0x01027E50` and `0x0127A4B1` (root pointer `0x092DFB80`), array class
reference at `0x03DFDA60` (`0x0ABC4750`) and heap reference at `0x03DFDABA`
(`0x0ABCE1E8`). It uses the same saved data as `VISE::_ADD_TEXT_MESSAGE`.
A unique owner of type `0x01822F87B44ADA98` must match the loaded version
and slot count. Its array at `+0x10` holds eight-byte elements of type
`0xE9D21738E920CF31`. The reader matches occupied slots to the thread runs
in the 40-byte thread records and rejects ambiguous matches. It never writes
the save or calls the delivery native.

### Phone script-object writer (M0: wallpaper)

The first phone milestone is live. It does not allocate and does not add a GC handle; it only writes
one 8-byte field into the object the phone's script already registered and tells the UI.

- **Home object.** `_REGISTER_OBJECT` (handler `0x044CCEE0`, RVA; `movabs 0xa6f162820ac173a1` at
  `+0x9e`) is detoured with a `NearHook` over its first 13 whole instructions (the next byte is a
  relative branch, so it must not move). A call whose name is `0x5AF9E133` and whose class
  `[object]` has type `0x910D6A0F` at `+0x18` gives the home object; VISE keeps the field base
  (`object + 8`, as field offsets are measured from `+8`) and clears it on
  `_DATABINDING_UNREGISTER_OBJECT` (handler `0x044CE460`, first 12 bytes).
- **Wallpaper field.** `home + 0x50` is the 64-bit picture key (`0x1DB2724F`). `phone.wallpaper_set`
  writes the key and calls the title's own field-notify implementation `0x141517F10` (RVA
  `0x01517F10`) on `&home+0x50`, under the scripts' UI lock `0x14AAD44E0`.
- **Repeat at each open.** The script rewrites `+0x50` from its own state as the phone opens, so a
  `NearHook` (first 13 bytes) on `_EVENTS_UI_NOTIFY_FIELD_CHANGED` (handler `0x044CC9A0`) notices
  `&home+0x50` after the script's own notification and writes our key back, then notifies again.
  The key is also re-applied when the home object registers.
- **Errors.** `NOT_SUPPORTED` when the phone symbols are absent. When the home object is absent the
  wanted key is kept and the call returns `VISE_OK`; the next open writes it. A loaded picture taller
  or wider than 2048 px is `INVALID_ARG` and is not stored. A key that is not one of our pictures
  (a stock asset, or a synthetic key) is stored as given. `UNAVAILABLE` off the script thread or
  after a fault. No barrier is needed: the value is a raw 64-bit picture key, not a heap reference.
- **Diagnostics.** `phone.wallpaper_set` logs
  `game ui phone: wallpaper write key=0x... home=... ok|failed` (or `home=(null) queued`);
  `picture_load` logs `game ui picture: decoded first=#RRGGBBAA checksum=0x...` so a blank or white
  decode is visible; the asset override logs
  `game ui asset override: asset=0x... picture=0x... size=WxH` once per changed asset, so a run
  shows whether the home asks our key at all. These are user-call/open-time lines, not per-frame.

The name-table path (`0x149E24948`, lookup `0x1459D44B0`, binding `+0x4C8` handle) is documented in
the handbook but is not used: the registration hook yields the live object pointer directly, which
avoids relying on the runtime hash table and handle encoding. All phone symbols are byte-checked
(14/14) before any hook installs; a mismatch leaves the surface `NOT_SUPPORTED`.

### Phone grid apps

The second milestone adds one icon of ours to the home grid. It allocates, so it does so **only inside
the phone's own fill window**.

- **Window and landing.** The grid list is `home+0x28` (storage at `list+8`, count `list+0x10`,
  changes `list+0x14`; storage length at `storage+0x8`, room at `storage+0xC`, elements from
  `storage+0x28`). A `NearHook` (first 13 bytes) on `_EVENTS_UI_NOTIFY_ARRAY_CLEARED` (handler
  `0x044CC860`) sees `&home+0x28` and opens the window. A `NearHook` (first 14 bytes) on
  `_CREATE_LOCALIZED_TEXT` (handler `0x037589B0`) sees the card-count text the script creates
  immediately after the grid and closes it (`0xCC808DDD` "No Notifications", `0xB779D600`
  "1 Notification" or `0xA7853678` "~1~ Notifications", by count); the hash is accepted in any of the three arguments.
  Nothing is allocated at any other time. A home registration never closes an open window: the script
  can clear the grid before it registers the (new) home on a reopen, and that clear is the only fill
  start available. A new home only marks every tracked app not-yet-added, so the pending app lands in
  the new grid at the fill end. An app added while the phone is closed stays tracked until the next
  clear + fill end. The unregister clears the window and the added flags.
- **Grid length.** The stock grid's storage length equals its used count (14 slots in room 16), not
  its capacity. Appending must only require `count < room`; the old `count < length` test refused
  every append to a filled grid, so the app stayed tracked but never landed. The append also grows
  `storage+0x8` to `max(length, count+1)` before the item allocation, so the parked element stays in
  the collector's scanned range.
- **Diagnostics.** The fill logs `grid clear field=... home=...` (and a near-home mismatch when the
  clear is on another field), `fill end args=...`, one `text during fill args=...` line per distinct
  call while the window is open, `app add id=... home=... pending fill=active|closed`,
  `app add id=... landing count=... room=... length=... icon=0x...`, `app add id=... landed`,
  and `app add id=... write failed at <step>` (step names: `grid read`, `grid full`, `wrapper alloc`,
  `wrapper park`, `array length`, `item alloc`, `live wrapper read`, `item fields`,
  `wrapper fields`, `field notify`, `item verify`, `count write`, `append notify`). The `landing` line
  prints the current array counts and the custom icon key.
- **Item layout.** Class `0x5E564F80` has a u32 app ID at `+0x0`, a label hash at
  `+0x4`, and a u64 asset key at `+0x8`. The dot, enabled flag and pulse flag are at
  `+0x10`, `+0x11` and `+0x12`. Mod PNGs go through the picture resolver and the checked
  readiness and natural-size gates.
- **Template.** The wrapper class must be `0x3300F2B0` and the item class `0x5E564F80`. The template
  is the last grid element that has a non-zero stock icon key (falling back to the last valid
  element), so cloning a trailing blank/dot element cannot make our app invisible. The wrapper class
  flags at `+0x6C` must show no finalizer or value-class bits, which is what keeps `new` in the
  nursery.
- **Write.** `new` is `0x1407CD470` (`new(out, class)`, whole prologue checked). The wrapper (the
  array's own element class) is allocated first and parked in `storage[count]` with the array store
  `0x143DFDBB0` (past the count, invisible). The item is allocated next; storing the item there first
  would make the collector scan it as a wrapper. Every address is re-read from the home object after
  each `new` because the heap may move; the live wrapper and item are read back from
  `storage[count]`. The template's 0x20 field bytes are copied, then the id (`+0x0`), label hash
  (`+0x4`), icon key (`+0x8`) and saved dot byte (`+0x10`, initially 0) are written. The wrapper's `+0x8`
  item and `+0x10` word (0 in the grid) are set, then the item is verified in the array by id before
  the count is committed.
- **Tell the UI.** Notifies in the script's order: item `+0x0`, `+0x8`, `+0x10`, `+0x4`, then count
  and changes +1, then `_EVENTS_UI_NOTIFY_ARRAY_APPENDED(&home+0x28)`. The four field notifies use
  `0x141517F10`; append uses `0x1444D1310`; all under the scripts' UI lock.
- **Bounds.** The list is not grown: `count < room` (stock tiles can occupy 15 of 16 slots) and room is at
  most 64; the storage length is raised with the count, never used as a second capacity bound. The
  template scan is bounded by count (at most 64). `new_array` `0x140AEB590` is byte-checked but not
  called. `_REGISTER_TYPE` is not called (the script registers the type and fields at each open), and
  no GC handle is made (the notify makes its own). At most 32 custom apps of ours are tracked.
- **Pages.** When the eligible custom apps fit in the home grid's free slots (`room - stock_count`),
  VISE places every app directly in deterministic registration order with no extra tiles. With more,
  the apps go on pages. Page 1 is the stock tiles and as many apps as fit after them. Every later
  page shows up to `room` (16) apps of ours from slot 0, less one for each stock app the game shows
  faded (unavailable; 14 with two of them), written over the stock tiles while it is up:
  only the six fields VISE writes (id, label, icon, dot, enabled, pulse). The stock fields are kept
  and written back on page 1. On a borrowed stock item, VISE tracks the last dot it wrote
  so a game script's changes can be restored separately from the custom app's dot.
- **Turning a page.** Down while the focus is on the grid's bottom row shows the next page, and Up on
  its top row the one before (Down from a tile with nothing below it, above a short last row, moves
  the focus to the page's last tile: the view does that itself). The keys are the arrow keys
  (`GetAsyncKeyState`, while the game window is in front) and a controller's D-pad or its left stick
  past half way and more up or down than sideways (XInput, through the XInput module the title
  loaded, read only while the open home has more than one page). The press arms the turn, and the
  page turns five ticks after the key comes up unless the focus moved meanwhile, so the view takes
  the press on the old page first. Nothing turns while an overlay holds the phone, while home inputs
  are off, or after a launch (from a tile or `open_app`) until the next focus. An app that draws its
  own screen over the home sends no focus event when it closes: it should claim the phone with
  `overlay_set` while its screen is up and release it when it closes, which ends that hold at once.
  An app that shows no screen of its own ends it when it is done with a release under its own app
  id as the token, `overlay_set(id, false)`, even with nothing claimed. While nothing is claimed,
  a release under another token leaves the hold, so another app cannot end it that way while this
  one is open; releasing a claimed overlay (under its token, or token 0) ends a hold that a launch
  made before the claim, whichever app claimed it, and a hold that a launch made while it was
  claimed stays. Otherwise the pages wait for the next focus; on a page with a single tile, where
  the focus cannot move, that is until the phone is put away. A fill always shows page 1, and
  removing apps clamps the page and returns to one page once they fit.
- **Page turn writes.** A turn empties the grid list (count 0, changes +1, then the
  `_EVENTS_UI_NOTIFY_ARRAY_CLEARED` implementation `0x145A74BB0` itself, not the native `0x1444CC860`
  VISE hooks, so no fill window opens) and appends the page's tiles again, one append notify per
  tile. The view then builds its tiles anew and sends real focus events; a list shrunk in place lost
  the view's focus. All wrappers of a paged home are allocated inside the fill window (unused ones
  stay parked in the GC-scanned array storage), so turns never allocate.
  An unavailable stock app's faded look stays with its wrapper, whatever its item says, so on a later
  page a faded wrapper in sight trades places with a parked unfaded one (the page holds one tile
  fewer for each, so there is always one) through the array store `0x143DFDBB0` (it card-marks),
  and page 1 puts the fill's order back. Page turns leave the home's fill and clear generations
  alone (`screen_state()` sees no new fill).
- **The column on a turn.** Down lands on the new page's top row and Up on the lowest tile of the
  column (the bottom row, or the row above a short one), in the column the turn came from (on the
  page's last tile when it has fewer tiles than that). After the refill, the view's focus reset
  (the call at `0x1457CEFB6`) asks the focus pick `0x14232F000` for the panel's first tile. A detour
  on the pick, for that caller only, changes the result to the tile in the turn's column, once per
  turn and within a second. The pick's result is 24 bytes: the tile widget, its child index, -1, the
  position and -1; on the phone grid's panel class (vtable `0x14631B7F0`, children count `+0x16C`,
  array `+0x170`, a tile's parent at `+0x70`) the position is the child index. The reset then focuses
  the tile and stores the position at the navigator's `+0x19C/+0x1A0`, which the arrow keys move
  from. The hook goes in only when the reset's pick and focus calls (49 bytes at `0x1457CEFA7`) match
  1.0.2.1; without it a turn lands on the first tile. When no focus event follows a turn within 30
  ticks, VISE takes the tile the reset focused as focused.
- **API.** `phone.app_add(name, label, icon_key)` returns a stable synthetic ID. Pass a
  nonzero key from `picture_load` or a known title asset. The C bridge returns
  `UNAVAILABLE` with the assigned ID if the home is closed. The Lua bridge returns
  that ID so the script can remove a queued tile. `phone.app_remove(id)` removes the
  tile, restores its focused label if needed, and clears pending launches.
- **Unread dot.** Call `phone.app_dot(id, true)` to show the red dot and
  `phone.app_dot(id, false)` to clear it. Use the ID returned by `app_add`, including for
  clones. The call returns `true` on success or `false, reason` on failure. An unknown,
  removed or unowned ID returns `not_found`. Invalid arguments return `invalid_arg`.
  A visible tile updates immediately. A closed phone or another page keeps the value
  for the next fill or page turn. Registering the same name again preserves the dot.
  The home tile binds `PRE_Notification_Badge.Visible` to `_notificationVisible`.
  A live update writes and notifies only that byte at item field offset `+0x10`
  (object offset `+0x18`).
- **Clone tiles.** `phone.app_add(name, label, icon, stock_id)` (C `phone_app_add_clone`) makes the
  tile carry a stock app's id, so the phone script opens that app from it: a mod borrows a stock
  screen. The clone stays queued until its stock app is in the grid during a fill. VISE uses the
  focus event's index and checks the tile's id and synthetic label. Focus and launch go on to the
  script, which records the focused app that a launch opens. VISE writes the mod's label into the
  pill. When the script then
  writes the stock app's values, the field-notify detour keeps them for the restore and puts ours
  back. A launch from the clone opens the stock app and is also counted for `app_poll`.
  `app_remove` matches the clone's landed id and label. The API accepts one clone per stock app.
- **Locked apps.** `phone.app_lock(id, locked)`: while a locked app of ours has the focus the pill
  gets what the phone script writes for a stock app it locks: `+0x44` `0x29A913F4` (the lock line,
  "not available"), `+0x48` `0xFF4552BE`, `+0x98` 0. Taken at the next focus. Launches are still
  reported; refusing them is the caller's.
- **Select.** `+0x98` is the home's Select (the script writes 0 for a stock app it locks or shows
  unavailable, and then the A button does nothing). The focus of one of ours, clones aside, never
  reaches the script, so VISE writes 1 there while an unlocked app of ours has the focus (0 while a
  locked one does), keeps what the script writes meanwhile, and puts the script's value back when the
  focus leaves. Before that, a turn from an unavailable stock app (the flower app on page 1's bottom
  row in the late game) left Select greyed out on every later page until the phone was put away.
- **Live words on a stock screen.** A screen reads its words once, when it builds. `phone.label_watch(hash)`
  records the field the script writes that label hash to (at the notified field or 2/4 bytes after it);
  `phone.label_show(hash, other)` writes another label hash there and notifies, so the UI looks the text up
  again; `label_show(hash, hash)` restores. It writes only while the field still holds the watched hash or the
  one shown last (else `UNAVAILABLE` and the field is forgotten); the fields are forgotten when the home
  unregisters or another home registers. Only data-bound texts can change this way, not a layout's own texts.
  Writes run only on the game's script thread (`UNAVAILABLE` from a render callback). The core counts a watch's
  holders: each script holds a label once, `label_watch(hash, false)` and the script's unload let go of it, and
  the watch ends with its last holder (so a reloaded script that took it before the old one unloads keeps it).
  `label_watch(hash, false)` always lets go of the script's hold; `false, "unavailable"` (off the script thread)
  or `false, "internal"` then only say that rows forced for that label were not put back, which the phone script
  does itself when it builds the screen again. While no app of yours has the focus, the home's pill fields are
  found like any other field.
- **Rows a save lacks.** The Settings screen shows its plug-in section and its two plug-in rows only once the
  player has those plug-ins (gamemodes `func_8bd45` sets the bools `+0x48` `_showPluginSection`, `+0x49`
  `_plugin1Visible`, `+0x4A` `_plugin2Visible` of its data object; the first row's label is at `+0x50`; layout
  `phone/app_settings/screens/app_settings_main` in `data/ui/ui_content`). `phone.label_rows(hash, on)` with the
  watched label of the first row sets the two bytes 8 and 7 bytes before the label to 1 (section and first row;
  the byte 6 before it would show the second row) and notifies (at once if the field is known, else when the
  screen builds), keeps the script's own values (0 or 1) when it writes them again, and puts them back on `false`
  or when the watch ends. `phone.label_rows(hash, true, false)` shows the first row without the section's header
  (the section's byte reads 0 instead). It forces only while the label still sits there and both bytes read 0 or 1 (else
  `not_supported`; a repeat request keeps the rows already forced; a failed write or notify is `internal`). One label
  at a time: turning rows on for another label puts the first one's back. Use it only while a screen of yours is
  up.
- **Crash risk.** This is the first core path that writes the title's script heap. It is not run in
  game. Every write is gated by the home class/name, the wrapper and item class type hashes, list
  bounds and null checks, and the whole fill runs under the fault guard; one fault turns the phone
  surface off until restart. A wrong pointer that is still writable could corrupt a live script
  object rather than fault, so the class and bounds checks above are the real safety line. The home
  object is old and stable across openings per the handbook, but a collection could move the list
  storage; that is why every step re-reads it. Do not hold a pointer from one tick to the next.

### Native call screen (`UiCallScreen`)

VISE hooks the title's `UiCallScreen` VM model (`0xDD4396C6`, class `0x15D17818`, layout `000175_7ba9590e4eceb520.#mt`) through the existing phone binding hooks (`_REGISTER_OBJECT`, `_DATABINDING_UNREGISTER_OBJECT`, `_EVENTS_UI_NOTIFY_FIELD_CHANGED`) and binding name-table fallback (`0x9E24948` + `0x1540FD0`).

- **Controlled VM fields (offsets from `object + 8`):**
  - `+0x30` `_callerNameLabel` (`0xB2A51B8C`): 32-bit text-hook label hash; guarded so a 64-bit GC heap reference (upper 32 bits nonzero) is never clobbered.
  - `+0x38` `_callStatusLabel` (`0x0D958DF4`): 32-bit text-hook label hash, same GC-pointer safety guard.
  - `+0x40` `_callIconTiledTextureId` (`0x0874F7D3`): optional 64-bit picture/asset key (`0` keeps stock icon).
  - `+0x48` `_backgroundTiledTextureId` (`0x6BDC8A65`): optional 64-bit picture/asset key (`0` keeps stock background).
  - `+0x50` `_isOnCall` (`0x9225F6BC`): `u8` bool (`0` = `"ringing"`, `1` = `"connected"`, switches native phone/hang-up icon).
- **State machine & honest launch limits:**
  - `vise.gameui.phone.call_show(caller, status?, icon_key?, bg_key?, state?)` (or `GameUI.phone.call_show({ caller, status?, icon?, background?, state? })`) writes all fields immediately when `UiCallScreen` is registered and re-applies them if the phone script overwrites them via `_EVENTS_UI_NOTIFY_FIELD_CHANGED`.
  - Programmatic launch of `UiCallScreen` from a closed phone is unverified in `1.0.2.1` (`MOBILE::_SET_MOBILE_PHONE_STATE_FOR_PED` / `_SET_PLAYER_MOBILE_PHONE_MODE` control the 3D ped phone prop/task state, `UIAPPS::_PUSH_UI_NAVIGATION` takes an unverified 20-byte `UiNavigationRequest`, and `CELLPHONE` `CALL` events require the Contacts controller's stock selection state). When `UiCallScreen` is not registered, `call_show` arms the override for the next `UiCallScreen` registration and returns `(id, "unavailable")` (`VISE_ERR_UNAVAILABLE` with `*out_id` populated in C ABI).
  - `call_update(id, ...)` updates fields or transitions between `"ringing"` and `"connected"`.
  - `call_end(id?)` restores the script's original values when `UiCallScreen` is still live and clears the active override (also called automatically on script unload/reload).
  - `call_state()` is lock-free and safe from both `vise.on_tick` and `vise.ui.on_hud`, returning `{ state, active_id, screen_registered, applied, is_on_call, can_launch }`.

### Home tile launches

Call `GameUI.update()` from the script tick to dispatch `on_open`. The callback
receives the tile ID. Use the returned ID with `GameUI.phone.remove("app", id)`.

```lua
local GameUI = require("game_ui")
local tile, reason = GameUI.phone.app({
    id = "vice-eats",
    label = "ViceEats",
    icon_path = "icons/vice-eats.png",
    on_open = function(id)
        vise.log("Opened ViceEats tile " .. tostring(id))
    end,
})
vise.on_tick(GameUI.update)
```

### Phone app overlay toolkit

`PhoneApp.create_app` and `PhoneApp.create_canvas` draw in a calibrated overlay
rectangle. Native live drawing on the phone glass remains unavailable.

**Requires `enable_overlay = true` in `vise.ini`.** It is `false` by default; without it `vise.ui.canvas_create` returns `nil`, `vise.ui.on_hud` callbacks never run and nothing is drawn. `vise.ui.available()` tells a script whether the overlay is there.

- **Phone geometry & open state (`vise.gameui.phone`):**
  - `vise.gameui.phone.is_open()` returns `true` while the phone home object is registered (lock-free, safe from both `vise.on_tick` and `vise.ui.on_hud`).
  - `vise.gameui.phone.screen_state()` returns a thread-safe lifecycle snapshot (`{ home_active, home_fill_active, native_overlay_busy, focused_app_id, focused_app_kind, focused_tile_id, focused_slot, home_fill_generation, home_clear_generation, home_change_generation, overlay_token, overlay_label }`), safe from both `vise.on_tick` and `vise.ui.on_hud`. Folder/shell mods can observe `home_active`, `home_clear_generation`, `home_fill_generation`, `home_change_generation`, `focused_app_kind` (`"none"`, `"vise_app"`, `"native_overlay"`, `"stock_app"`), and `native_overlay_busy` to detect phone closes and home-grid re-entries without relying on every native overlay to signal release.
  - `vise.gameui.phone.overlay_set(token, active, label?)` lets a Luau or native C++ phone app optionally claim (`active = true`, non-zero `token`, optional UTF-8 `label` up to 63 bytes) or release (`active = false`) overlay ownership over the phone home screen. Active overlay state automatically clears on phone close/unregister, new home registration, home-grid clear/fill, core restart, and Luau script unload/reload. While it is claimed the home's pages don't turn, and releasing it lets them turn again at once (after a launch they otherwise wait for the next focus, and a launch made while it is claimed waits past its release; an app that shows no screen of its own ends that wait with a release under its own app id, even with nothing claimed).
  - `vise.gameui.phone.screen_rect()` returns the normalized `(x, y, w, h)` phone screen rectangle in `0..1` coordinates (defaults to `0.775, 0.445, 0.175, 0.485` for 16:9).
  - `vise.gameui.phone.set_screen_rect(x, y, w, h)` recalibrates the phone rect for ultrawide or custom aspect ratios.
- **Overlay primitives & live streaming textures (`vise.ui` and `vise_core_get_ui_bridge`):**
  - `vise.ui.viewport_size()` returns the active swap-chain dimensions `(w, h)` in pixels.
  - `vise.ui.push_clip_rect(x, y, w, h)` / `vise.ui.pop_clip_rect()` clip app widgets cleanly to the phone screen bezel (auto-balanced on callback exit or error).
  - `vise.ui.draw_rect_outline(x, y, w, h, r, g, b, a, rounding?, thickness?)` draws crisp borders and selection rings.
  - `vise.ui.canvas_create(width, height)` allocates a live RGBA8 streaming texture (1..1024 per axis, up to 16 active canvases; auto-destroyed on script reload/unload).
  - `vise.ui.canvas_update(id, buf, stride?)` copies RGBA8 pixels from a Luau `buffer` into the canvas staging buffer; the DX12 overlay flushes dirty canvases via persistently-mapped per-frame-slot `UPLOAD` ring buffers with zero per-frame allocations or GPU stalls.
  - `vise.ui.canvas_draw(id, x, y, w, h, r?, g?, b?, a?)` renders the live texture inside an active UI callback; `vise.ui.canvas_destroy(id)` frees it immediately.
  - Native C++ `.asi` plugins can access the exact same bridge via `vise_core_get_ui_bridge(&bridge, sizeof(bridge))` (defined in `core/include/vise/core_runtime.h`).
    Its `load_font` and `draw_image` read files under the scripts folder (`scripts_dir` in `vise.ini`), with or without `vise-luau.asi`.
- **Luau Toolkit & Example:**
  - `local PhoneApp = require("phone_app")` (`scripts/lib/phone_app.luau`) provides `PhoneApp.screen_pixels()`, `PhoneApp.create_app(...)` (status bar, header, scrollable action/toggle/choice/uninstall rows, keyboard & gamepad navigation), and `PhoneApp.create_canvas(w, h)`.
  - `canvas:clear` and `canvas:fill_rect` work at any canvas size. A loop of your own that writes every pixel does not: each callback has an [execution budget](../modding-guide.md) of 20,000 loop steps, so draw in blocks and copy rows with `buffer.copy`, as the example does.
  - See `scripts/examples/phone_app_arcade.luau` for a complete showcase combining a native-styled phone app launcher, in-app uninstall toggle, and a live 128x192 RGBA8 canvas mini-game clipped to the phone screen.
  - For a person rather than a tile — a Contacts row, a thread the player can answer, a call, and a notification — see [Phone contacts, texts, and calls](phone-comms.md) (`scripts/lib/phone_comms.luau`).
