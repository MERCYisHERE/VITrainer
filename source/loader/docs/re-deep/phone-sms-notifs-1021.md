# Phone notifications, SMS threads, and incoming calls (1.0.2.1)

## Live checks on victory-amd.exe 1.0.2.1

The following checks used the mapped image, read-only VM inspection, extracted
phone XML, and DevBridge native calls. RVAs are relative to the live image.
The probes exercised individual natives on the running build. The new DLL
was tested offline.

### Call route and handset

`UIAPPS::_PUSH_UI_NAVIGATION` at `0x044CCD60` copies 20 inline bytes from
three cells (`u64,u64,i32`) through `0x044D0F90` to `0x02318F60`.
`0x02318F90` copies the request into the initialized buffer. The app hash starts at byte 0.
The internal queue record adds `-1` at `+0x14` and zero at `+0x18`
(`0x02309DD0`). These two values fall outside the input. The role of bytes
`0x04..0x13` in selecting a phone route remains unknown.

The game accepted `(0xC44A10D7, 0, 0)`. The phone controller byte at
`+0x3A` changed from 1 to 2. The home and call models remained unregistered
and the screenshot showed no phone UI. The live app table contained 13
entries and no direct call entry. XML 000785 and the live graph put
`to_app_calls` (`0x33AC4916`) on `phone_launcher` (`0xDAF7463E`).
It targets `app_calls` (`0x317631A1`). XML 000985 leads to
`SCRN_App_Calls` (`0x56D7EC50`). XML 000175 uses one changing call icon.
No independent duration field or pair of answer and decline events was
identified. See the [Contacts analysis](phone-contacts-1.0.2.1.md) for
the script controller's selection requirements.

The live `UiCallScreen` descriptor matches resource `0x31DD38` (payload
`0x58`). Add 8 bytes to the VM offsets below for the object header.
MOBILE takes a two-cell ped handle. CREATE reads state at argument byte
`0x18` and model at `0x30`. Screenshots confirmed looking at the handset
(4, with transient 5) and holding it to the ear (7). Lowering (8) and
destroying the task returned the ped to idle (-1). The incoming call waits for Up or D-pad Up before creating the handset.
The module blocks INPUT_PHONE while ringing. Backspace, Down, B and D-pad
Down decline or hang up. Outgoing calls start the handset on connection.

### Notifications and sound

Read-only inspection found binding 0x82EA56E5 on VM thread 7 with handle
0xB00006F2. The handle and thread are looked up at runtime. Class descriptors
hold the class hash at +0x18, local type at +0x1C, program at +0x50, flags at
+0x6C and payload bytes at +0x70. Object offsets below include the class pointer.

| Object | Class | Local type | Program offset | Payload |
| --- | --- | --- | --- | --- |
| UiNotificationsDataProvider | 0x16978FA7 | 0x14F6 | 0x3A0260 | 0x28 |
| CondensedMessage | 0x4C7E4923 | 0x11CD | 0x385498 | 0x68 |
| Notification body | 0xCC2E90B3 | 0x0F0B | 0x36DD88 | 0x58 |
| List | 0x847B8FC4 | 0x02D3 | shared +0x13E878 | 0x18 |
| Context wrapper | 0x3300F2B0 | 0x080D | shared +0x16AF48 | 0x10 |

The shared offsets are relative to the list and wrapper descriptors' own
program. The implementation takes both classes from the live list. The array
at list +0x08 has length +0x08, capacity +0x0C, element class +0x20 and
references starting at +0x28. List count and change counter are +0x10/+0x14.
Wrapper +0x08 is the context reference and +0x10 is the dictionary key.
The outer key is 0xE6C53148. XML 000193 gives the body a default template,
so the inner wrapper uses zero. Both lists have the same registered type.
The observed outer list was empty, with four storage slots. The nested graph
and animation value zero follow the registration data and XML, with no
populated stock notification available to compare or new DLL loaded live.

The following fields come from the live fwUI registration tables. Unresolved
names and types are listed by hash.

| Object | Offset and field | Type |
| --- | --- | --- |
| Provider | 08 4FE40A4C, 10 _captionText | u32 |
| Provider | 0C A8580514, 0D _playerIsTyping, 0E _showCaption, 0F _showCaptionGroupIcon | bool |
| Provider | 18 _captionSenderTiledTextureId | u64 |
| Provider | 20 _showIncomingTypingIndicator, 21 _showOutgoingTypingIndicator, 22 _hasNotifications | bool |
| Provider | 28 _simpleNotificationDataList | List reference |
| Condensed | 08 _uId, 10 _headerType, 14 _headerText | u32 |
| Condensed | 18 _headerLocalisedText | reference 1B7C6163 |
| Condensed | 20 _hasUnreadMessages, 21 _showHeadphonesIndicator | bool |
| Condensed | 28 _dynamicContentList | List reference |
| Condensed | 30 _appTiledTextureId, 38 _contactTiledTextureId, 40 6B2D4AEB | u64 |
| Condensed | 48 _expanded | bool |
| Condensed | 50 _condensedAppIcon | u64 |
| Condensed | 58 _fitnessStatType, 68 _enterAnimationType | u32 |
| Condensed | 5C _fitnessStatValue, 60 _fitnessStatDeltaValue | C94FA866 |
| Condensed | 64 _fitnessTargetPosition | E3C614F5 |
| Body | 08 _uId, 10 644BD18E, 14 _primaryText, 20 A6B555FC, 48 90481AD2, 58 BDE8CDC8 | u32 |
| Body | 18 _primaryLocalisedText, 28 B32AB6D0 | reference 1B7C6163 |
| Body | 30 00DF46EB, 38 AC64B1C0, 40 C762890A, 50 67662108 | u64 |
| Body | 5C _expanded | bool |

The XML texture dictionary and texture name paths had no separate entries
in the observed condensed table. The tiled keys for APP_ICON_TEXT_MESSENGER_SMALL
(0x3656CF6A2E116706) and NOTIFICATION_PHONE_ACCEPT (0xA7895FE56D4456E3)
were both present in memory. Messenger uses a different body class
0xF1D96BC4 with its label at +0x10. The loaded DLL had the clear callback
pointing to image +0x5A74BB0 between field and append. It is called directly
under the phone lock. A snapshot cannot establish whether an earlier call
succeeded. The chat rebuild stages new bubbles before clearing the view,
then publishes them with increasing list counts.

### Contextual prompt routing

XML 000136 binds SP_Notification_Prompts to ContextualPrompts.dynamicHintsArray.
This provider is C++ owned. Registration at 0x59F6109 uses 0x47511922,
and 0x59FE690 maps the hash to provider 3. Its live path at provider +0xC8
contained 0x47511922 and 0xE1566ECE. The dynamic array metadata hash is at
0x6969DF3. The simple visibility slot hash 0xE7BCA34B maps to 66 at
0x62EBE94. The notification binding paths start at 0x745AEB0.

HUD attribute 68 sets bit 4 at prompt +0xC8 through 0x450C8B0 and 0x508870.
The selector at 0x5A51C40 uses this bit for provider 3. SET_TYPE at
0x450C1A0 writes a separate bitset at +0xC60. The prompt uses INPUT_PHONE
(0x4CF871D0) and an empty label so 000641 can display the native input icon.
The live selector and stored paths were inspected read-only. Keycap appearance,
launcher suppression and visibility timing still need an in-game run.

The string at RVA `0x0677A662` identifies `Phone_SoundSet_Default`
(`0x028C8633`). Its category 1 dictionary contains 33 entries.
`_AUDIO_SOUNDBANK_CREATE` resolved the bank. Each cue passed the membership,
prepared and playing checks. The engine accepted voice handle zero.

| Cue | Hash | Observed playback |
| --- | --- | --- |
| `notification` | `0x175D347A` | Playing at 0.77 s, finished by 1.77 s |
| `phone_default_ring` | `0xE078DA14` | Playing at 1.77 s, stopped explicitly |
| `hang_up` | `0xC45824E7` | Playing at 0.12 s, finished by 0.77 s |

The zeroed options struct starts with an 8-byte header followed by a
16-byte-aligned payload. PLAY reads an aligned vector at payload `+0x20`.
The notification also played when prepared and started in one eval.
These checks measure engine playback only. No connect cue was verified.

## Opening an SMS from the HUD

XML 000136 binds the HUD feed to
`UiNotificationsDataProvider._simpleNotificationDataList`. Its
`Message_Incoming` template (000272) renders `_dynamicContentList` with
`BodyText`. The prompt comes from `ContextualPrompts.dynamicHintsArray`.
The phone notification center (000281) has a separate source,
`UiHomeScreenApp._notificationsList`. Its row (000551) sends `_uniqueId`
on focus. In 000785 the center's `to_app_text_messenger` link enters
`app_text_messenger_from_notification` at `to_text_messenger_chatroom`.
The Home link with the same name enters `app_text_messenger` at its default
entry. The XML gives no mapping from the HUD row's `_uId` to a conversation.
No direct launch field for a custom conversation was verified.

### Native entry selection

The 1.0.2.1 profile has 9 UIAPPS, 192 HUD and 30 MOBILE handlers. It has
no UISTATEMACHINE, UIFLOW or UIAPPS launch-by-hash handler. The handler and
callee RVAs below come from the image identified by SHA-256 below.

| UIAPPS operation | Handler | First implementation |
| --- | --- | --- |
| `_PUSH_UI_NAVIGATION` | `0x044CCD60` | `0x044D0F90` |
| `_PUSH_UI_NAVIGATION_ASYNC` | `0x044CCCF0` | `0x044D0FC0` |
| `_UIAPP_GET_HANDLE_BY_HASH` | `0x044CD3B0` | `0x05C1C9B0` |
| `_CLOSE_ALL_UIAPPS` | `0x044BC860` | `0x044F8570` |
| `_REGISTER_PAGE_CALLBACK` | `0x044CCF90` | `0x05BEFFC0` |
| `_SET_UIAPP_EVENT_HANDLER` | `0x044CD200` | `0x044D0F10` |
| `_UNREGISTER_PAGE_CALLBACK` | `0x044CE510` | `0x0591E9B0` |
| `_UNREGISTER_PAGE_HANDLERS` | `0x044CE560` | `0x0591E9A0` |
| `_UNREGISTER_UIAPP_EVENT_HANDLER` | `0x044CE5B0` | `0x044CE820` |

The sync and async dispatchers at `0x02318FA0` and `0x02319060` both call
`0x02319000`. The latter builds the internal record at `0x02309DD0` and
calls `0x02309BA0`. The internal word at +0x18 starts at zero, beyond the
20 script bytes. The app start paths at `0x02356470` and `0x05BB4DE0` pass
a word from +0x18 to `0x01DBC0F0`. At `0x01DBC156` the latter calls
`0x0402F120` with RCX from app +0x50 and the entry in EDX. The separate
nested host at `0x0402EEC0` reads its configured entry at +0x2C, considers
overrides, and calls `0x0402EF60` at `0x0402EF08`. The tail jump at
`0x0402EF99` reaches the same flow start function. The default-start
thunk at `0x0402F110` zeroes EDX and jumps there too.

The `rage__fwuiFlowBlock` metadata at `0x06C70248` starts with class hash
`0x3E22266D`, size 0x150 and field offsets +0x18 (ID), +0x38 (EntryPoints),
+0x48 (ExitPoints) and +0x58 (FlowRoot). At `0x0402F139` the code reads
the count at +0x3C and array pointer at +0x40. The lookup at `0x0402F1C0`
compares R8D with each record's +0xB0 and advances by 0xB8. A miss branches
to `0x0402F210`, which can select the first entry. VISE checks the target
exists before changing EDX. The path is passed to `0x0402D010` at
`0x0402F15F`.

A single JumpHook at `0x0402F120` verifies the prologue
`56 57 53 48 83 EC 20 89 D6 48 89 CF E8 9F F4 42 FC 84 C0` and moves
the first seven bytes. Additional checks pin the flow metadata, both
callers, the lookup, the table reads and the stride. The two native starts use these XML paths.

| Flow | Entry | Initial state path |
| --- | --- | --- |
| 000785 `phone_launcher` (`0xDAF7463E`) | `default` | phone_host / disable_back_on_exit / resource_loader / audio_feedback_context / app_homescreen_view |
| 000785 | `to_app_text_messenger` (`0xAEBD6A85`) | phone_host / disable_back_on_exit / app_text_messenger_direct |
| 000943 `app_text_messenger` (`0x4FC9D5C9`) | `default` or `to_text_messenger_main` (`0x696A83F2`) | audio_feedback_context / text_messenger_chat_list |
| 000943 | `to_text_messenger_chatroom` (`0x88930F92`) | audio_feedback_context / text_messenger_chat_list / text_messenger_chat |

000785 has no top-level entry to `app_text_messenger_from_notification`
or `to_text_messenger_chatroom`. The direct host at lines 1005?1008 names
`phone/app_text_messenger/flow/app_text_messenger` and omits EntryPoint.
The notification-center child sets EntryPoint explicitly. VISE selects
the direct host at launcher start and selects the chatroom at child start.
000943 keeps the list as the Back parent, with HideSceneOnFocusLost set.
The child maps Back to `^` and 000124 sends EXIT. No Home tile, list focus,
ACCEPT or queue write is required.

Only zero and `default` (`0xE4DF46D5`) are eligible. The newest published,
unexpired SMS must name a live nonempty thread. Calls take priority. The
launcher reserves the conversation, retires the visible notices and allows
three seconds for the streamed child to start. The child consumes the route
once. An accepted chat start clears unread and sets pending_open. Back,
unregistration, removal and failed starts discard the route.

`_REGISTER_OBJECT` at `0x044CCEE0` calls `0x059D4340` at `0x044CCF63`.
After the native returns, VISE fills the bound Messenger model on the VM
thread and retries on empty CELLPHONE peeks if the list was unavailable.
An empty list can use the app module's 0x88-byte class records for bubble
`0x01085BC9` and BodyText `0xF1D96BC4`, plus its own List and wrapper types.
The renderer keeps the original object handles rooted during allocation.

Offline tests cover both binding orders and a chat with no stock rows.
The executable contains generic dispatch and registration code. The
script's INPUT_PHONE branch, actual live flow IDs and entry arguments,
the stock controller's behavior without a selected contact, and the first
visible frame require an in-game trace. For each redirection the log
records the flow ID, incoming and selected entry, conversation ID and
native result under `game ui phone: flow=`. Check keyboard Up and D-pad Up,
both warm and cold, then Back and a second launch. Check a ringing call
and an expired SMS separately. The offline tests cannot establish frame
timing or confirm that the script registers Messenger on this path.

### Selection in the Messages list

Seen on screen on 2026-12-27 with VISE 1.1.0 plus this change (Tequila 0.7.2
native, one PC), and matched with the `game ui phone: messenger` log lines.

| Result | How it was checked |
| --- | --- |
| The script opens the chat screen only while one of its own conversations is selected, and drops that selection when a chat closes. With the FOCUS of custom rows hidden, ACCEPT on a second custom row logged `opening chat` and no `chat rendered` until a stock row had been focused again. | seen on screen, 2026-12-27 |
| Giving the script the FOCUS of a stock conversation while a custom row has it opens custom chats one after the other, and a stock chat afterwards. | seen on screen, 2026-12-27 |
| A cleared notify, then one appended notify per row, redraws the list in its new order. | seen on screen, 2026-12-27 |

## Save slots stay out of this path

`VISE::_ADD_TEXT_MESSAGE` (`0x5649534554584D31`, "VISETXM1") writes a message
into the script-heap conversation list and into the saved slot run
(`text_message_shown_state = 0x00102010`). The phone reads those two tables in
lockstep. A list longer than its saved slots crashes the phone. The slot is
what the next save persists, and no native removes a delivered message. The
live host therefore does not call that writer.

`phone_comms` records a stock hash only in memory. It publishes the words
through `VISE::_SET_TEXT_LABEL` when the host bound that hook, and it calls a
save writer only when the host installed both `add_stock_message` and
`undo_stock_message`. Thread clear and shutdown run the undo before dropping
the in-memory copy. A missing undo leaves the thread in place so the caller
can retry. Production `vise_core.dll` leaves both pointers null.

The four catalog getters are named reads. Their bodies were not re-opened
here:

| Native | Hash | RVA |
| --- | --- | --- |
| `MISC::_GET_TEXT_MESSAGE_DATA` | `0x85CF5CC01E0013D5` | `0x03CD34F0` |
| `MISC::_GET_TEXT_MESSAGE_DATA_VERSION` | `0x6E4F3215992D8BC6` | `0x03CD34A0` |
| `MISC::_GET_TEXT_MESSAGE_SLOT_COUNT` | `0x1E39988B8EE0911D` | `0x03CD3550` |
| `MISC::_GET_TEXT_MESSAGE_THREAD_PARTICIPANTS` | `0xE6730FDAA0BDEE03` | `0x03CD35A0` |

## Surfaces that are safe to touch

HUD hint message type 7 (`VISE::_SHOW_HINT`, `0x56495345484E5431`) posts a box
and does not write the phone's saved message tables. Title may be empty. Body
is required. Seconds stay in 0..60. The phone notify hook queues a condensed
row and reserves Type 12 for an unbound notification provider. The SMS
flag requests the notification cue.

Text labels (`VISE::_SET_TEXT_LABEL` / `VISE::_CLEAR_TEXT_LABEL`) swap a
pointer on a loaded label and put the old pointer back on clear. A missing
label returns success with a zero result, which this engine treats as "not
published". A clear that returns false, or a null clear hook, still lets the
in-memory thread go: a dead hook must not pin the thread.

`UiCallScreen` (name `0xDD4396C6`, class `0x15D17818`) is the call screen.
Bindings already verified in the contacts note:

| Field | Hash | VM offset |
| --- | --- | --- |
| `_callerNameLabel` | `0xB2A51B8C` | `+0x30` |
| `_callStatusLabel` | `0x0D958DF4` | `+0x38` |
| `_callIconTiledTextureId` | `0x0874F7D3` | `+0x40` |
| `_backgroundTiledTextureId` | `0x6BDC8A65` | `+0x48` |
| `_isOnCall` | `0x9225F6BC` | `+0x50` |

Registration is `_REGISTER_OBJECT` at `0x044CCEE0` (`0xA6F162820AC173A1`).
Field notify is `0x044CC9A0` (`0x635B9DBEC306DF1D`). `CALL` is `0x6273D2ED`.
`CELLPHONE` is `0xC44A10D7`. `phone_call_show` / `phone_call_update` /
`phone_call_end` save and restore the script's own fields. On 1.0.2.1
`can_launch` is 0: with no live screen, show still assigns an id and returns
unavailable, and the state machine still moves to ringing. `MOBILE` phone
natives change the ped phone task (`+0x70` / `+0x90`), not this screen stack.

`phone_feed_post`, `phone_message_send`, and `phone_reminder_add` validate
UTF-8 and return not-supported. The feed hook is bound so a later
implementation is used. Not-supported is a miss, not a failed notify. The
home-tile byte `_notificationVisible` (`0xF43EB017`, VM `+0x10`) and the
notification-count labels `0xA7853678` / `0xB779D600` / `0xCC808DDD` are
script-owned. This engine does not write them.

Image used by the contacts note: SHA-256
`e95020b2fa4a721db3df59fdecf75621730ac559d8835252f6c3b658d5a08993`, base
`0x140000000`.

## Built-in natives

All eight register even when no hook is bound. A missing hook, a fault, or a
game that turns the surface down leaves the in-memory record and does not
touch save tables. Every live pointer runs inside `invoke_guarded`. A fault
drops that hook until the host binds it again. There is no `VirtualQuery` on
these paths.

Lua calls go through `vise.native.call`. Contact hash 0 plus a sender or
caller string uses that string's JOAAT. Text is strict printable UTF-8: no
C0 controls, no DEL, no overlongs, no surrogates. Bodies and titles are at
most 255 bytes. Sender, caller, status, and each reply line are at most 63.
Caps: 32 notices, 32 threads, 64 messages per thread, 8 replies.

| Native | Hash | Signature |
| --- | --- | --- |
| `VISE::_PHONE_NOTIFY` | `0x5649534550484E31` | `u32,buf,buf,buf,u32->u32` |
| `VISE::_SMS_SEND` | `0x56495345534D5331` | `u32,buf,i32,u32->u32` |
| `VISE::_SMS_SET_REPLIES` | `0x56495345534D5332` | `u32,buf->i32` |
| `VISE::_SMS_POLL_REPLY` | `0x56495345534D5333` | `u32,i32->i32,u32` |
| `VISE::_SMS_CLEAR_THREAD` | `0x56495345534D5330` | `u32->b` |
| `VISE::_PHONE_INCOMING_CALL` | `0x5649534550484331` | `u32,buf,buf,u32->u32` |
| `VISE::_PHONE_CALL_STATE` | `0x5649534550484332` | `i32->u32,u32,u32` |
| `VISE::_PHONE_END_CALL` | `0x5649534550484330` | `u32->b` |

`VISE::_PHONE_NOTIFY` takes contact, sender, title, body, flags. Flags are
SMS `0x1`, call `0x2`, silent `0x4` (skip hint and feed), label `0x8`
(publish the body on the contact hash). Any other bit is refused. Silent
still stores the notice. Success is a nonzero id. The 33rd notice is
out-of-memory and the earlier ones stay. The timed form appends a u64 picture
key and u32 duration in milliseconds to the five arguments. Without silent or
label flags it returns the display ID and uses only the bounded display queue.

`VISE::_SMS_SEND` takes contact, body, direction (`0` incoming, `1`
outgoing), and a stock hash. Incoming increments the unread count. Hash 0
skips the label and the save mirror. A nonzero hash tries the label hook.
The save mirror runs only when both add and undo are installed.

`VISE::_SMS_SET_REPLIES` takes newline-separated lines, 1..8, each 1..63
bytes. An empty buffer clears the choices. A trailing newline, a blank line,
or a ninth line is refused and the previous choices stay. Replacing the
choices drops queued reply indexes. Messages already sent stay.

`VISE::_SMS_POLL_REPLY` with `choice = -2` consumes a Messenger open and
clears unread on success. `-3` consumes a Messenger reply. `-1` returns one queued reply index, or
-1, and the unread count from before the poll, then clears unread. `choice
>= 0` selects that line, appends it as an outgoing message, queues the
index, and does not clear unread. An unknown contact returns -1 and unread
0. A bad index or a full thread returns -1 and does not append.

`VISE::_SMS_CLEAR_THREAD` with a contact undoes that thread's staged saves,
withdraws its published labels, then drops it. Contact 0 does that for every
thread and stops if one undo fails. An unknown contact returns false. Clear
of nothing returns true. Notice labels are withdrawn on shutdown, not on
thread clear.

## Call state

Phases match `UiCallScreen`: idle `0`, ringing `1`, active `2` (connected),
ended `3`.

`VISE::_PHONE_INCOMING_CALL` takes contact, caller, status, flags. Flags must
be 0. An empty status is stored as `Incoming`. From idle or ended it moves
to ringing and returns a new id. From ringing or active it returns id 0 and
does not call show again. The screen hook's id is stored (0 when the hook is
absent). The phase still advances when the screen is not live.

`VISE::_PHONE_CALL_STATE` action `0` polls. Action `1` answers, and only from
ringing: the phase becomes active, the status becomes `Connected`, and the
screen update runs with state 2 when a screen id is held. A hook failure
does not roll the phase back. Any other action is refused.

`VISE::_PHONE_END_CALL` reason `0` hangs up, and only from active. Reason `1`
declines, and only from ringing. Both land on ended and call end when a
screen id was stored. Reason `2` (dismiss) takes that same end from ringing
or active and stops on ended. Dismiss from ended returns to idle and zeroes
the id. A second hangup after ended returns false. Decline from active, and
hangup from ringing, return false and leave the phase alone.

Shutdown while ringing or active calls end, undoes staged saves, withdraws
labels, then blanks the store. Later sends return unavailable.
