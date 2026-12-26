# Social app, 1.0.2.1

Static pass on `game_scarlett_master.exe` (Xbox Series, build `1.0.2.1`). The file on disk is `F:\GTA6\GTA6.Xbox.v1.0.2.1-CYBERLEEK\game_scarlett_master.exe`, 120,181,760 bytes. Image base `0x140000000`, `SizeOfImage` `0x0B06D000`, COFF timestamp `0x6AF783D4`, SHA-256 `e95020b2fa4a721db3df59fdecf75621730ac559d8835252f6c3b658d5a08993`. RVAs below were converted through the section table and the listed prologue bytes were read from the file. No phone-app vtable or post struct was recovered. Nothing in this note was checked by calling the natives in a running game.

## Phone feed is not in this image

`docs/ui/phone.md` records the in-game social app as script heap: app hash `0x09D28E26`, post hash `0x94B462FC`. WhatUp is a different surface (`0xCBA665B2`, conversation `0xE6AAEE78`). `phone.feed_post` is `NOT_SUPPORTED`. `api_phone_feed_post` in `core/src/game_ui.cpp` checks the title and body, writes `*out_id = 0`, and returns `VISE_ERR_NOT_SUPPORTED`. Those app hashes are not immediates in this exe. This pass did not re-read the script resources, so it does not claim the script bytecode.

ASCII and UTF-16 searches of the exe found none of these names: `UiSocial`, `SocialFeed`, `Snapmatic`, `Lifeinvader`, `LifeInvader`, `Bleeter`, `WhatUp`, `PhoneApp`, `FeedItem`, `CPhotoManager`, `PhotoManager`, `SocialMedia`. The class string `CPhotoManager` is absent even though a photo-delete body at the RVA below matches the prologue already written up in `inventory-weapons-combat-1.0.2.1.md`.

Strings that do exist, and are not a phone feed class:

| Bytes | RVA | What it is |
| :--- | :--- | :--- |
| `platform:/data/ui/loose/feeds/uiFeedConditions` | `0x0677BA75` | UI data path |
| `ShareActivityFeed` | `0x05FBF810` | Xbox privacy / share wording, next to `ShareProfile` and `AllowProfileViewing` |
| `WriteComment` | `0x05FBFE78` | Same privacy cluster |
| `Phone_SoundSet_Default` | `0x0677A662` | Sound set name |
| `SocialManager` | `0x05FC1220` | Substring of the Xbox type name below |

## Catalog natives

Every social-media getter in `profiles/natives.1.0.2.1.json` is a script wrapper. The shared prefix is `push rsi; push rdi; sub rsp, imm8; cmp dword ptr [rcx+0x10], 0; mov rsi, rcx`. They expect a script native context (`arg count` at `[rcx+0x10]`). VISE does not call them.

`MISC::_GET_NUM_SOCIAL_MEDIA_POSTS` (`0xE03A741D5FC683BB`, RVA `0x03CD28A0`) starts:

`56 57 48 83 EC 28 83 79 10 00 48 89 CE 78 2B 48 8D 3D 2A 1C E0 06`

The `lea rdi, [rip+disp32]` is at byte +15. Instruction end is `0x03CD28B6`, displacement is `0x06E01C2A`, target is `0x0AAD44E0`. That address sits in `.data` past the section's raw bytes (virtual size `0x043EC398`, raw size `0x00622E00`), so it is BSS, not a string. The same lock is what the feed probe requires before it reports a catalog match. A match only means these entry bytes are intact. `feed_writer` stays false. There is no verified writer into the phone feed.

| Native | Hash | RVA | First bytes re-read |
| :--- | :--- | :--- | :--- |
| `MISC::_GET_NUM_SOCIAL_MEDIA_POSTS` | `0xE03A741D5FC683BB` | `0x03CD28A0` | `56 57 48 83 EC 28 83 79 10 00 48 89 CE 78 2B 48` |
| `MISC::_GET_NUM_SOCIAL_MEDIA_ACCOUNTS` | `0x2C36CA707D7F4C8F` | `0x03CD2850` | `56 57 48 83 EC 28 83 79 10 00 48 89 CE 78 2B 48` |
| `MISC::_GET_SOCIAL_MEDIA_POST_DATA` | `0x94072A1041DC457F` | `0x03CD3320` | `56 57 48 83 EC 28 83 79 10 00 48 89 CE 78 32 48` |
| `MISC::_GET_SOCIAL_MEDIA_POST_DATA_VERSION` | `0xC632EEABCBB403C9` | `0x03CD32D0` | `56 57 48 83 EC 28 83 79 10 00 48 89 CE 78 2B 48` |
| `MISC::_GET_SOCIAL_MEDIA_ACCOUNT_DATA` | `0xCF39A624A3C86232` | `0x03CD3270` | `56 57 48 83 EC 28 83 79 10 00 48 89 CE 78 32 48` |
| `MISC::_GET_ASSOCIATED_SOCIAL_MEDIA_ACCOUNTS` | `0xB7C49838D170D6A7` | `0x03CD2DF0` | `56 57 53 48 83 EC 30 83 79 10 00 48 89 CE 78 3C` |
| `MISC::_GET_ASSOCIATED_SOCIAL_MEDIA_POSTS` | `0x205E220513E8BBD1` | `0x03CD2E50` | `56 57 53 48 83 EC 30 83 79 10 00 48 89 CE 78 3C` |
| `MISC::_GET_ASSOCIATED_SOCIAL_MEDIA_TAGS` | `0x6CE28DBD0B767812` | `0x03CD2EB0` | `56 57 53 48 83 EC 30 83 79 10 00 48 89 CE 78 3C` |
| `MISC::_GET_NEXT_SOCIAL_MEDIA_POST_TO_DELIVER` | `0xA536E843692D1ABF` | `0x03CD2730` | `56 57 48 83 EC 38 83 79 10 00 48 89 CE 78 3B 48` |
| `MISC::_GET_NEWS_ITEM_INFO` | `0xDE4A3C656620D1D1` | `0x03CD2600` | `56 57 48 83 EC 28 83 79 10 00 48 89 CE 78 32 48` |
| `MISC::_GET_NEXT_NEWS_ITEM_TO_DELIVER` | `0xB4AE3238384F9D22` | `0x03CD26C0` | `56 57 53 48 83 EC 40 83 79 10 00 48 89 CE 78 4E` |

`MISC::_GET_NEXT_SOCIAL_MEDIA_POST_TO_DELIVER` uses `sub rsp, 0x38`. Existing ABI notes (`docs/re-shards/sweep-misc-remaining-1.0.2.1.md`) say argument 0 is a 16-byte `xmmword`, not `Any*`. This pass re-read the entry bytes only and does not call it.

`TASK::_HAS_SOCIAL_INTERACTION_OPTION` (`0x1D6795A831C2BBC8`, RVA `0x044BF9C0`) is a task-option query in the same catalog. Its body was not treated as the phone feed.

## Local photos

These are gallery and photo-mode natives, not the social app. Entry bytes were re-read. None of them are called by the custom feed.

| Native | Hash | RVA | First bytes re-read |
| :--- | :--- | :--- | :--- |
| `GRAPHICS::GET_MAX_NUMBER_OF_LOCAL_PHOTOS` | `0x199A58B6202B1C44` | `0x03C0B9E0` | `56 57 48 83 EC 28 83 79 10 00 48 89 CE 78 28 48` |
| `GRAPHICS::_DOES_LOCAL_PHOTO_EXIST` | `0xE93AD17DEBD1246F` | `0x03C077B0` | `56 57 48 83 EC 28 83 79 10 00 48 89 CE 78 31 48` |
| `GRAPHICS::_GET_AVAILABLE_LOCAL_PHOTOS` | `0xFB43FED3F2BB8213` | `0x03C08C80` | `56 57 48 83 EC 28 83 79 10 00 48 89 CE 78 28 48` |
| `GRAPHICS::_GET_CURRENT_NUMBER_OF_LOCAL_PHOTOS` | `0x84E2FFF3873A9475` | `0x03C092F0` | `56 57 48 83 EC 28 83 79 10 00 48 89 CE 78 2B 48` |
| `GRAPHICS::_REQUEST_DELETE_LOCAL_PHOTO` | `0x3F61A01D97F4E87F` | `0x03C11870` | `56 57 48 83 EC 28 83 79 10 00 48 89 CE 78 31 48` |
| `GRAPHICS::_REQUEST_GALLERY_PHOTO_LIST` | `0xBF720201793E14A2` | `0x03C11930` | not re-read this pass; hash and RVA are the catalog's |
| `GRAPHICS::_STATUS_OF_DELETE_LOCAL_PHOTO` | `0x9608BA7361EBD265` | `0x03C171D0` | `56 57 48 83 EC 28 83 79 10 00 48 89 CE 78 30 48` |
| `GRAPHICS::_SET_PHOTO_MODE_ACTIVE_THIS_FRAME` | `0x21A3A4042A77F3DC` | `0x03C15AD0` | `56 48 83 EC 20 83 79 10 00 78 21 48 8D 35 FE E9` |
| `GRAPHICS::SAVE_HIGH_QUALITY_PHOTO` | `0x8949756EA89C6027` | `0x03C12140` | `56 57 48 83 EC 28 83 79 10 00 48 89 CE 78 2C 48` |
| `CAMERA::_CREATE_PHOTO_MODE_CAMERA` | `0x44231ADF1D912AB4` | `0x03212A30` | `56 57 48 83 EC 28 83 79 10 00 48 89 CE 78 29 48` |
| `CAMERA::_SET_PHOTO_MODE_FILTER_SETTINGS` | `0xE7F3E8D743D569FC` | `0x045070E0` | `55 56 57 48 83 EC 40 48 8D 6C 24 40 48 83 E4 E0` |

The C++ body previously documented as `CPhotoManager::RequestDeleteLocalPhoto` is RVA `0x028C0DB0`. Its first 16 bytes still match `56 57 53 48 83 EC 40 89 CF 48 8D 5C 24 30 45 31`. That is not `GRAPHICS::_REQUEST_DELETE_LOCAL_PHOTO` (`0x03C11870`). The probe compares those 16 bytes and does not call either function. The 32-slot gallery layout in the inventory note is unchanged here and was not re-derived.

## RTTI

MSVC RTTI in this image is sparse. The only social type names found are Xbox GDK services, decorated as `xbox::services::social::manager::SocialManager`, `ProfileService`, `ReputationService`, and `SocialService`, plus their `std::_Ref_count_obj_alloc3` / allocator shells. Name RVAs:

| Decorated name starts | RVA |
| :--- | :--- |
| `SocialManager` refcount | `0x06E01400` |
| `SocialManager` allocator shell | `0x06E014A0` |
| `ProfileService` refcount | `0x06E02120` |
| `ProfileService` allocator shell | `0x06E021B0` |
| `ReputationService` refcount | `0x06E02280` |
| `ReputationService` allocator shell | `0x06E02320` |
| `SocialService` refcount | `0x06E02580` |
| `SocialService` allocator shell | `0x06E02610` |

No vtable for a phone post, comment, profile, or follower was tied to those names. No struct layout for an in-game feed item is claimed.

## What the core does with this

`vise::core::SocialFeed` is a separate store: profiles, posts, comments, likes, and an optional player blob `vise.social.player` (at most 4096 bytes, ignored by the title's own save names). Picture keys are ordinary `uint64_t` values for `picture_load` / `game-picture:` / `vise-textures`. Contact id and contact hash are indexes on the profile, not a write into the phone contact app.

On a matched `1.0.2.1` image the host compares the prologue bytes above under the fault guard. A fault or a mismatch leaves `catalog_matched` false and still serves the custom feed. An optional publish hook is for tests. The shipping pointer is null. A fault in a hook drops further pushes and keeps the post. The script-heap feed is not written.
