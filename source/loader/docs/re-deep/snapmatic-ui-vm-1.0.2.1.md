# Snapmatic phone VM, 1.0.2.1

Static pass on `game_scarlett_master.exe` (Xbox Series, build `1.0.2.1`). Image base `0x140000000`, `SizeOfImage` `0x0B06D000`, file size 120,181,760 bytes. SHA-256 `e95020b2fa4a721db3df59fdecf75621730ac559d8835252f6c3b658d5a08993`. RVAs are file-backed through the section table. Capstone decoded the listed bodies. Nothing here was checked against a running `phone_social_obj`.

The phone app `UiSocialMediaPhoneApp` is not registered in this image. The script-native social catalog is. Those are different stores. Injecting a Snapmatic row still has to wait on a live fwUI object.

## BINARY-PROVEN

### The app hashes are not in the image

A full-file search (all 120,181,760 bytes, every section) found none of these little-endian dwords:

| Value | Role | Hits |
| :--- | :--- | ---: |
| `0x09D28E26` | fwUI class hash VISE expects at `klass+0x18` | 0 |
| `0xAFA03EAF` | registration object name | 0 |
| `0x94B462FC` | post class named in `docs/ui/phone.md` | 0 |
| `0xCBA665B2` | `UiTextMessengerApp` class, same search | 0 |
| `0xFACE6FBE` | messenger object name, same search | 0 |

ASCII and UTF-16 searches found no `UiSocialMediaPhoneApp`, `UiSocial`, `Snapmatic`, `SocialMedia`, or `FeedPost`. `.text` is `0x1000`..`0x5F40966`. `.rdata` is `0x05F41000`..`0x067E1C0C`. There is no vtable, field-descriptor array, or constructor immediate for this class in either section.

`0xAFA03EAF` is the case-sensitive JOAAT of the ASCII name `UiSocialMediaPhoneApp`. The folded JOAAT of that same name is `0x6AF807D5`. `D:\Temp\gta6-decoded-xmls\joaat_dict.json` has neither hash, and it has no string `UiSocialMediaPhoneApp`. `0x09D28E26` did not match that name or the other social-app name candidates tried against the same JOAAT. It is a class-descriptor hash, same role as messenger `0xCBA665B2`, and like that hash it lives on the script-built descriptor rather than in this exe.

### What the exe does have: the mission/social catalog

Every `MISC::_GET_*SOCIAL_MEDIA*` entry in this image is a script wrapper. Shared prefix: test `dword [rcx+0x10]`, take the catalog lock, call an impl, store the return through `[rcx+8]`, then `jmp 0x04D9DAB0`. A negative arg count writes the native hash to `[rsi]` and falls through into the real body. The lock `lea` resolves to `0x0AAD44E0`, which is in `.data` virtual memory past the raw file (`raw` ends at `0x06E04E00`). It is BSS.

| Native | Hash | Wrapper RVA | Impl |
| :--- | :--- | :--- | :--- |
| `MISC::_GET_NUM_SOCIAL_MEDIA_POSTS` | `0xE03A741D5FC683BB` | `0x03CD28A0` | `0x058CFF90` then `0x058CFFA0` |
| `MISC::_GET_SOCIAL_MEDIA_POST_DATA` | `0x94072A1041DC457F` | `0x03CD3320` | `0x03CE18E0` then `0x02F74B60` |
| `MISC::_GET_NEXT_SOCIAL_MEDIA_POST_TO_DELIVER` | `0xA536E843692D1ABF` | `0x03CD2730` | `0x03CE1DC0` then `0x02F74DA0` |
| `MISC::_GET_SOCIAL_MEDIA_POST_DATA_VERSION` | `0xC632EEABCBB403C9` | `0x03CD32D0` | `0x03CE18D0` jumps to `0x02F69460` |
| `MISC::_GET_SOCIAL_MEDIA_ACCOUNT_DATA` | `0xCF39A624A3C86232` | `0x03CD3270` | sibling of the version thunk, same wrapper shape |
| `MISC::_GET_ASSOCIATED_SOCIAL_MEDIA_ACCOUNTS` | `0xB7C49838D170D6A7` | `0x03CD2DF0` | `0x03CE1B30` (returns a 16-byte copy) |

`0x058CFFA0` loads a qword at `0x092DFB90` (also BSS) and returns `dword [that+0x24]`. Null singleton returns 0. That is the post count the native publishes. It is not a fwUI list length.

`0x02F74B60` loads the same qword at `0x092DFB90`:

- `+0x20` is the hash bucket mask source (the code does `mask = count - 1` and `and`s the bucket).
- `+0x28` is the bucket base.
- Bucket stride is `0x610`.
- The key's low 7 bits are the SIMD tag byte. The bucket is `(key >> 7) & mask`.
- A hit slot is `(bucket << 4) | tzcnt`. Each slot is `0x60` bytes and starts `0x10` into the bucket. The dword at slot `+0x00` is the key.
- The pointer returned to script is `slot+0x10`, or null. `0x03CE18E0` writes `1` or `0` to the caller's out byte and, on a miss, substitutes the pointer `0x092CFED0` (BSS, not a resolved string in the file).

`0x02F74DA0` is the delivery cursor, still on the `0x092DFB90` singleton:

| BSS slot | Use |
| :--- | :--- |
| `0x092DFB90` | singleton pointer |
| `0x092DFBD4` | end index (`r14`) |
| `0x092DFBD8` | u32 index table, stride 8 |
| `0x092DFBE0` | outer cursor |
| `0x092DFBE4` | inner cursor |

Each queue record is `0x38` bytes at `[singleton+0x80]`. The walker compares `dword [record+0x24]` with the inner cursor, then reads a u32 array through `[record+0x28]`. It resolves that id with `0x02F74B60`, reads `dword [post+0x04]`, and passes it to `0x02F74AF0`. That second record exposes two lengths at `+0x2C` and `+0x30`. The native's first argument is a 16-byte `xmmword` copied off the script arg block. The return is a post id, or `-1`.

Two parallel indexers, `0x02F745D0` and `0x02F74710`, load a different qword at `0x092DFB80` (16 bytes before the post singleton; the file does not say the pointers are equal at runtime):

- Sorted list count is a word at `+0x40` (`0x02F745D0`) or `+0x58` (`0x02F74710`).
- The list pointer is `+0x38` or `+0x50`. Record stride is `0x18` (binary search). Key at `+0x00`, count at `+0x0C`, id array at `+0x10`.
- Each id is looked up in a second table at `+0x28` with bucket stride `0x390` and slot size `0x38`. Match dword is slot `+0x2C`.

`0x02F696A0` (version thunk) calls `0x02F04FE0` and returns `dword [rax+0x2C]`, or 0. `0x02F6BE40` uses the same object and returns either `dword [rax+0x10]` or the result of `0x055B8F30`. `0x02F69460` takes `[rax+8]` and jumps to `0x01FE8630`. None of these offsets were tied to a phone widget.

`0x03CE1CA0` is adjacent and is not the phone app. It reads `dword [rcx+0x9C]`, calls `0x0526F780`, then `qword [result+0x1BE8]`, then `dword [that+0x20]`. That is an entity component, not `UiSocialMediaPhoneApp`.

### Registered VM fields recovered from this exe

None. No field hash, VM offset, list stride, item class, or action handler for `UiSocialMediaPhoneApp` is present as an immediate or as a descriptor in `.text` or `.rdata`. The messenger pattern (class hash in a script resource descriptor at `+0x18`, names registered by script bytecode) is the reason: those bytes are not in `game_scarlett_master.exe`. `script.rpf` and `pack\story000\story000_script.rpf` also do not contain the raw dwords; those archives are compressed, and this pass did not decode them.

## NEEDS LIVE VERIFICATION

`phone_social_obj` is only filled when a script registration passes name `0xAFA03EAF` and `dword [*(object)+0x18] == 0x09D28E26`. Until that object is inspected in a running 1.0.2.1 process, these are unknown:

- Descriptor program, local type, payload size, and the property table (offset, type, name hash) for the feed list.
- Item class hash, struct size, and the slots for author, handle, caption, timestamp, likes, comments, photo or TXD, verified flag.
- Handlers for open post, like, open profile, scroll, refresh, and post photo.
- Whether `0x94B462FC` is the live post class.
- Whether the catalog singleton at `0x092DFB90` is ever the same memory the phone list displays. The natives above only prove a hashed post table and a delivery cursor. They do not write a fwUI list.
- The BSS lock at `0x0AAD44E0` and the empty-post fallback at `0x092CFED0` (no file bytes).
- Equality of the pointers stored at `0x092DFB80` and `0x092DFB90`.

A live read should start at the registered object, follow the class pointer, and dump the field descriptors the same way `UiTextMessengerApp` was dumped. Do not treat catalog `+0x10` / `+0x20` / `+0x24` / `+0x2C` as phone-widget offsets.
