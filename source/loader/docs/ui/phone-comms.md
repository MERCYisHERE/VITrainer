# Phone contacts, texts, and calls

One Luau object is a person on the phone: a row in Contacts, a message thread the player can answer, incoming and outgoing calls, and a notification when they write. The library is [`scripts/lib/phone_comms.luau`](../../scripts/lib/phone_comms.luau). A runnable contact named Manny is [`scripts/examples/phone_comms_demo.luau`](../../scripts/examples/phone_comms_demo.luau).

This sits on top of the phone bridge in [Phone](phone.md). It does not add C ABI surface. Threads are kept in the script's memory. They are not the game's Messages list, and they are gone when the script unloads.

```luau
local PhoneComms = require("phone_comms")

local manny = PhoneComms.contact({
    id = "manny",
    name = "Manny",
    subtitle = "The Handler",
    color = { 46, 196, 120 },
    on_call = function(contact)
        contact:start_call({
            lines = { { text = "You called. Talk.", delay_ms = 700 } },
        })
    end,
    on_reply = function(reply_id, contact, _thread)
        if reply_id == "where" then
            contact:send_text("The yard on Prosperity. Don't be late.", { delay_ms = 700 })
        end
    end,
})

manny:notify("You around?")
manny:send_text("Job's on. You in?", {
    replies = {
        { id = "yes", label = "On my way", response = "Cool, hurry up", delay_ms = 800 },
        { id = "no", label = "Not tonight", response = "Your loss." },
        { id = "where", label = "Where?" },
    },
})
manny:open_thread()
```

The module registers its own `vise.on_tick` and `vise.on_unload` handlers when it is required. Do not also call `PhoneComms.tick` from your tick, or time moves twice. `PhoneComms.tick(dt)` is there for a host that never ran the registered handler.

## Contact

`PhoneComms.contact(spec)` returns a handle, or `nil` when the name is empty, only controls, or not a string. A missing `id` is taken from the name (lowercase, anything that is not a letter or digit becomes `_`). The same `id` updates that contact and keeps the thread. At most 32 contacts.

| Field | Meaning |
|---|---|
| `id` | Stable id. Optional. |
| `name` | Contacts row and thread title. Required. 1..255 bytes after controls are stripped. |
| `subtitle` | Second line on the Contacts row. Optional. |
| `avatar` | Picture key (`"0x..."` or a positive integer) for the row and the call screen. A path is ignored. |
| `color` | Bubble and header accent. Channels are `0..1`, or `0..255` when any channel is above 1. Default is a green. |
| `callable` | Register a Contacts row the player can call. Default `true`. `false` skips `vise.gameui.phone.contact_add`. |
| `textable` | Accept `send_text` / `send_reply`. Default `true`. |
| `on_call(contact)` | The player chose Call on this row. Call `contact:start_call` from here. If you omit it, an outgoing call starts on its own. |
| `on_text_open(contact)` | The thread screen just opened. |
| `on_reply(reply_id, contact, thread)` | The player sent a reply. `thread` already contains that outgoing message. It is a copy. |

`callable` contacts are passed to `vise.gameui.phone.contact_add(name, subtitle, icon, nil, true)`. The row is removed on `contact:remove()`, `PhoneComms.clear()`, and on script reload or removal. A bridge that returns `not_supported` is left alone after that. `unavailable` is tried again on a later tick. Selecting the row opens the thread. Calling the row runs `on_call`.

The handle's fields are `id`, `name`, `subtitle`, and `native_id` (`nil` until the row exists). `PhoneComms.find(id)` returns the same handle.

## Texts and replies

`contact:send_text(text, opts?)` appends an incoming message (the contact's side, drawn on the left).

| Option | Meaning |
|---|---|
| `replies` | Up to 8 `{ id, label, response?, delay_ms? }` choices. A later `send_text` replaces them. |
| `silent` | Still stores the message, bumps the unread count, and emits `vise.phone.sms_received`. No banner. |
| `delay_ms` | Deliver after this many milliseconds of tick time. |

`contact:send_reply(reply_id_or_text)` appends the player's line (right side). An `id` or a `label` selects that choice and clears the buttons. Anything else is sent as typed and the buttons stay. Then `on_reply` runs. If the choice has `response`, that line arrives after `delay_ms`, or after a short pause scaled to the length (about 400..2400 ms, default around 800). Use the response string or send the follow-up from `on_reply`. Doing both delivers two messages.

`contact:get_thread()` returns a copy of the last 48 messages: `{ id, from = "contact"|"player", text, at_ms, reply_id? }`. `unread_count`, `mark_read`, and `open_thread` do what they say. Opening the thread marks it read and runs `on_text_open`. Opening during a call returns `false, "on a call"`.

`contact:remove()` drops the thread and the Contacts row. A second call does nothing. A later `send_text` returns `false, "removed"`. A live call ends with reason `"removed"`.

## Notifications

`contact:notify(body, opts?)` requests a native Type 12 card. When the request succeeds, the library asks the game's phone soundbank to play `notification`. Pass `sound = false` to mute it or a `.wav` or `.opus` path to play a custom sound. Set `vibrate = false` to skip the short pad shake. The picture card accepts `seconds` from 0 to 60 (default 4). The title defaults to the contact's name.

The library tries the picture card first for contacts with an avatar, then `VISE::_PHONE_NOTIFY`, then the GameUI card API. The stock `CondensedMessage` path remains [unverified](../re-deep/phone-sms-notifs-1021.md). Custom text stays out of the game save. Pass `deliver = true` and a real `message_hash` only when you mean `VISE::_ADD_TEXT_MESSAGE` to append one of the game's own messages. That write stays in the save. `label = true` with the same hash sets `VISE::_SET_TEXT_LABEL` for those words and clears the label when the script unloads. See [Phone text messages](../luau-cookbook.md) for what that hash is.

## Calls

`PhoneComms.incoming_call(contactOrId, opts?)` and `contact:call_incoming(opts?)` start an incoming call. The library requests native **Answer** and **Decline** prompts. Answering replaces them with **Hang up**. Scripts can also call `contact:answer()`, `contact:decline()`, and `contact:hangup()`.

| Option | Meaning |
|---|---|
| `timeout_ms` | Missed if nobody answers. Default 20000. |
| `ringtone` | A `.wav` or `.opus` path to override the incoming call's native `phone_default_ring`. |
| `missed_text` | Thread line after a miss. Default `"Missed your call."`. `""` or `false` skips the line. The missed banner still shows. |
| `lines` | `{ text, delay_ms?, audio?, duration_ms? }` spoken after the call connects, via `vise.subtitle.show` and `vise.audio.play`. |
| `on_answer(contact)` | Player answered an incoming ring. |
| `on_decline(contact)` | Player declined an incoming ring. |
| `on_hangup(contact, reason)` | The call ended. |

`contact:start_call(opts?)` is the outgoing side. It shows Calling…, then connects after `connect_ms` (default 700). Do not call it from anywhere except `on_call` and your own script. `start_call` does not call `on_call`.

`contact:call_info()` is `nil` when this contact is not in the live call, otherwise `{ phase = "ringing"|"connected", direction = "in"|"out", elapsed_ms, status }`. `elapsed_ms` counts from the moment the call connects. The connected status updates once a second as `mm:ss`. Dialogue uses subtitles.

`hangup` ends a connected call with `"hangup"`, an incoming ring with `"decline"`, and an outgoing ring with `"cancel"`. A timeout ends with `"timeout"`. A second incoming call while one is already up returns `false, "busy"`, shows a missed banner, and files the missed line. It does not emit `call_started` or `call_ended`, and it does not replace the live call.

On 1.0.2.1 the bridge can raise an idle handset, move it to the player's ear on answer, and lower it at the end. The game must register `UiCallScreen` before the bridge can display the caller, avatar and status there. Launching that scene from a closed phone remains unresolved. Check `vise.gameui.phone.call_state().applied` to see whether the override took effect. The prompts work independently of the scene. Calls have no overlay or list-menu fallback.

## Messages app

`PhoneComms.mount_messages_app({ id?, label?, icon?, icon_path? })` always returns `true` for the in-script hub. On a later tick it tries to add a home-screen tile (the tile needs a picture, so a small icon is uploaded with `vise.gameui.picture_rgba` when you do not pass `icon`). If the phone home cannot take the tile, the hub still opens with `PhoneComms.open_messages()` or from your own key.

`PhoneComms.hub_rows()` is `{ id, name, subtitle, preview, unread, at_ms }` with the newest thread first. `PhoneComms.screen()` is `"none"`, `"hub"`, `"thread"`, or `"call"`. The call screen wins over the thread. After the call, the thread comes back if it was open.

`PhoneComms.clear()` drops every contact, the open screen, and pending replies. It does not emit events. It leaves a mounted Messages tile in place until the script unloads.

## Events

Other scripts can listen with `vise.events.on`. Payloads are plain tables (id, name, and the fields below). `native_id` is present only after the Contacts row exists.

| Event | When | Extra fields |
|---|---|---|
| `vise.phone.contact_added` | `contact` registered or refreshed | `subtitle` |
| `vise.phone.sms_received` | An incoming line was stored | `body`, `unread` |
| `vise.phone.sms_replied` | The player sent a line | `reply_id`, `body` |
| `vise.phone.call_started` | A call began ringing | `direction` (`"in"` or `"out"`) |
| `vise.phone.call_ended` | That call ended | `direction`, `reason` |
| `vise.phone.notify` | A banner was requested | `body` |

`reason` is `decline`, `timeout`, `hangup`, `cancel`, or `removed`.

## Drawing

The thread and hub can use the phone rectangle from [`phone_app.luau`](../../scripts/lib/phone_app.luau) when `vise.ui.available()` was true at module load. Incoming lines sit on the left and the player's on the right. Without the overlay, the thread and hub can use [`list_menu_helpers.luau`](../../scripts/lib/list_menu_helpers.luau).
