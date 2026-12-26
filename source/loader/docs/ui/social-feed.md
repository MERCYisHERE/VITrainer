# Social feed

A Snapmatic-style phone feed for Luau: profiles, photo posts, comments, likes, and a call or text button when a profile is linked to a phone contact. Every mod that uses the library shares **one** home-screen tile. The stock social app is still `NOT_SUPPORTED` (`phone.feed_post` in [Phone](phone.md)); this feed is drawn by the script inside the phone's screen rectangle.

```luau
local SocialFeed = require("social_feed")
```

Call `SocialFeed.tick(dt)` from `vise.on_tick` and `SocialFeed.draw()` from `vise.ui.on_hud`. The demo is [`scripts/examples/social_feed_demo.luau`](../../scripts/examples/social_feed_demo.luau). The overlay must be on (`enable_overlay = true` in `vise.ini`) or the phone rect never shows. Pictures are ordinary script images; see [Pictures](pictures.md).

## One shared app

Each `require("social_feed")` has its own memory. Records travel on `vise.events` under the name `vise.social_feed`. The mounted script whose owner id sorts first is the host: it calls `vise.gameui.phone.app_add("vise_social", ...)` and draws. Everyone else only publishes data. Set a stable `mod_id` in `SocialFeed.configure` so a reload does not look like a new mod. Without one, the id is the session table address and changes on reload.

Callbacks (`on_like`, `on_comment`, `on_call`, `on_text`) stay in the script that created the record. The host sends an action on the bus; the owner applies it and runs the callback. Phone events are emitted once, by the script that handled the button.

## Configure

```luau
SocialFeed.configure({
    title = "Snapmatic",
    accent = { 0.93, 0.22, 0.48, 1 }, -- 0..1, or 0..255 when any channel is above 1
    background = { 0.05, 0.06, 0.08, 0.98 },
    card_style = "photo", -- "photo" | "compact" | "list"
    font_scale = 1,       -- 0.75 .. 1.6
    font_path = nil,      -- optional .ttf/.otf under scripts/
    font_sizes = { title = 20, body = 18, meta = 14 },
    max_visible_comments = 2, -- preview lines on a card, clamped 0..8
    persist = true,
    storage_key = "social_feed",
    mod_id = "my_mod",
    icon_path = "examples/ui_kit_examples/icon_heart.png",
    open_key = "F8", -- preview while the phone is closed; omit to disable
    player = { id = "jason", handle = "jason", name = "Jason" },
    tabs = {
        { id = "for_you", label = "For You", kind = "all" },
        { id = "following", label = "Following", kind = "following" },
        { id = "saved", label = "Saved", kind = "saved" },
        { id = "night", label = "Night", tag = "night" },
    },
})
```

`kind` is `all`, `following`, or `saved`. A `tag` (or an id with no kind) shows posts that carry that tag. Omitted fields keep the previous value. `SocialFeed.clear()` drops in-memory records, restores the defaults, and does **not** erase `vise.storage`.

## Profiles

```luau
local profile, err = SocialFeed.profile({
    id = "sam",
    handle = "@SamOrtega", -- leading @ is stripped; stored lowercase
    name = "Sam Ortega",
    bio = "Ocean Drive after dark.",
    avatar = "examples/ui_kit_examples/contact.png",
    banner = "examples/ui_kit_examples/banner.png",
    verified = true,
    followers = 12840,
    following = 340,
    contact_id = nil, -- or set later with :link_contact
    followed = true,  -- default true; false hides their posts on Following
    on_call = function(profile) end,
    on_text = function(profile) end,
})
```

`id` is 1..48 of letters, digits, `-`, `_`, `.`. `handle` is 1..24 of letters, digits, `_`, `.`. `name` is required. The same id updates the existing profile and keeps the handle.

| Method | Effect |
|---|---|
| `profile:post(spec)` | Adds or updates a post on this profile. |
| `profile:set_followers(followers, following?)` | Both numbers are checked before either changes. Finite and at least 0. |
| `profile:link_contact(contactId)` | Integer at least 1. `nil` clears the link. `0` and `NaN` return false. |
| `profile:set_followed(on)` | Viewer follow flag used by the Following tab. |
| `profile:remove()` | Drops the profile and its posts. |

## Posts and comments

```luau
local post, err = profile:post({
    id = "ocean", -- optional; generated when omitted
    image = "examples/ui_kit_examples/sky_sunset.png",
    image_uv = { 0, 0, 0.25, 0.25 }, -- used when the file is missing or omitted
    caption = "Last light on Ocean Drive.",
    location = "Ocean Drive",
    timestamp = vise.time.now(), -- a number sorts; a string is shown as-is
    likes = 248,
    liked = false,
    saved = false,
    tags = { "night" },
    comments = {
        { author_handle = "dremars", author_name = "Dre Marsh", text = "Save me a spot." },
    },
    reply_choices = { "Wish I was there", "Ocean Drive hits different" },
    on_like = function(liked, post) end,
    on_comment = function(comment, post) end,
})
```

`SocialFeed.post(spec)` is the same. It needs `profile_id`, or `author_id` / `author_handle` plus `author_name` (a small profile is created). Caption is required. The same id updates the post and keeps the handle. Seed comments do not run `on_comment`. Later `post:add_comment` and player replies do.

A photo is, in order: `image` through `vise.ui.draw_image`, then `image_uv` through `vise.ui.draw_game_atlas`, then a banded placeholder labelled PHOTO. The dark fade on a photo is a stack of rectangles.

| Method | Effect |
|---|---|
| `post:like(on)` | Sets the heart. A second `like(true)` does not add another like. `on_like(liked, post)` runs only when the value changes. |
| `post:save(on)` | Bookmark for the Saved tab. Stored on this script, not sent to the post's owner. |
| `post:add_comment({ text, author_id?, author_handle?, author_name?, likes?, timestamp?, verified?, is_player? })` | Appends a comment. `text` is required (clipped to 140). Returns a copy. |
| `post:get_comments()` | A copy of the thread. Editing the copy does not change the post. |
| `post:remove()` | Drops the post. Later calls return false. |

`post.likes`, `post.liked`, `post.caption`, and `post.comments` read the live record (`comments` is a copy).

## Phone screen

`SocialFeed.mount()` publishes this script as a host. On a later tick, if `vise.gameui.available()` is true, the host loads `icon_path` with `vise.gameui.picture_load` and registers the tile. `vise.gameui.phone.app_poll` opens the feed when the player launches that tile. While the feed is open the host claims the phone with `vise.gameui.phone.overlay_set` so home pages do not turn. A launch from the tile closes again once the phone reports it was open and then closed. `open_key` toggles a preview on the same rectangle when the phone is shut.

`SocialFeed.open()` mounts if needed and returns false when this script is not the host. `SocialFeed.close()`, `SocialFeed.unmount()`, and `SocialFeed.is_open()` match their names.

| Input | Feed | Post | Profile | Comment composer |
|---|---|---|---|---|
| Up / Down, left stick | Move the card. Does not wrap. Hold repeats. | Move the row | Move the row | Move the on-screen key |
| Left / Right, LB / RB | Left focuses the author, then the previous tab. Right leaves the author, then the next tab. LB / RB change tabs. | Move the row | Move the row | Move the on-screen key |
| A / Enter | Open the post, or the profile when the author is focused | Like, reply, or open the composer | Call, message, or open a post | Type the highlighted key. Enter posts. |
| B / Esc / Backspace | Close | Back | Back | Cancel (Backspace deletes a character) |
| X / Y | Like / save the focused post | Like / save | Like / save the focused post | X and Y are typed, not like/save |

The feed is a vertical stack of cards: avatar, name, `@handle`, verified mark, location, photo, heart and counts, caption, and up to `max_visible_comments` replies. The post screen keeps the photo pinned and scrolls the thread under it, including each `reply_choices` line and **Add a comment**. A reply preset or the composer appends the player's comment and runs `on_comment`. The profile screen shows the banner, avatar, name, handle, bio, post / follower / following counts, and that profile's posts. **Call** and **Message** appear only when `contact_id` is set.

Those buttons emit `vise.phone.open_contact_call` or `vise.phone.open_contact_sms`:

```luau
{
    contact_id = 7,
    profile_id = "sam",
    handle = "samortega",
    name = "Sam Ortega",
    owner = "my_mod",
}
```

They also call `on_call` / `on_text` on the script that owns the profile.

## Driving it from a test or another menu

| Call | Effect |
|---|---|
| `SocialFeed.move(delta)` / `SocialFeed.move_tab(delta)` | Move the highlight or the tab. No wrap. |
| `SocialFeed.activate()` / `SocialFeed.back()` | The A and B actions. |
| `SocialFeed.quick("like" \| "save" \| "author")` | Toggle like or save, or focus the author on a card. |
| `SocialFeed.focus_kind(kind, nth?)` | Highlight the nth row of that kind (`post`, `author`, `like`, `comment`, `reply`, `write`, `call`, `message`, `grid`). |
| `SocialFeed.focus_post(id)` | Focus that post on the feed, or open it. |
| `SocialFeed.compose_type(text)` / `compose_submit()` / `compose_cancel()` | The comment box. 140 characters. |
| `SocialFeed.rows()` | `{ kind, id?, label?, text?, key?, index? }` for the open screen. |
| `SocialFeed.posts(tab?)` / `SocialFeed.profiles()` | Handles for a tab id, kind, label, or tag. |
| `SocialFeed.state()` | `open`, `view`, `tab`, `tab_id`, `index`, `part`, `post_key`, `profile_key`, `compose`, `host`, `mounted`, `title`, `card_style`, `max_visible_comments`. |

## Events

Every payload has `v = 1`. Ignore anything you do not own. Do not answer `hello` with another `hello`.

| `kind` | Meaning |
|---|---|
| `hello` | `{ owner }`. Other scripts republish their own profiles and posts, and `host` if they are mounted. |
| `bye` | `{ owner }`. Drop that owner's records and host flag. Sent from `vise.on_unload`. |
| `host` | `{ owner, on }`. The lowest mounted owner draws and owns the tile. |
| `profile_put` | `{ owner, profile = { id, handle, name, bio, avatar?, banner?, verified, followers, following, contact_id?, followed } }`. |
| `profile_del` | `{ owner, id }`. |
| `post_put` | `{ owner, post = { id, profile_id, image?, image_uv?, caption, location?, timestamp, likes, liked, comments, reply_choices?, tags?, seq, comment_count } }`. Comments are the last 24. |
| `post_del` | `{ owner, id }`. |
| `action` | `{ owner = sender, to = recordOwner, action = "like" \| "comment" \| "call" \| "text", post_id?, profile_id?, liked?, text?, author_id?, author_handle?, author_name? }`. Applied only when `to` is this script. |

A like on someone else's post updates the heart immediately, then the owner's `post_put` replaces the row. A comment waits for that `post_put` so it is not added twice. Bookmarks are not an action.

## Persistence

With `persist = true`, this script stores JSON under `storage_key` (default `social_feed`) through `vise.storage`:

- `liked` — this script's post ids that the player liked
- `saved` — bookmarks as `owner|postId`, including other mods' posts
- `notes` — the player's comments (`id`, `t`, `s`, `n`, `h`)
- `followers` / `following` — counts for this script's profiles
- `followed` — follow flags as `owner|profileId`

Creating a post again applies a stored like (the count moves by one when the spec disagrees) and appends stored player comments whose ids are not already on the post. `SocialFeed.clear()` does not delete the key and does not write an empty blob over it.

## Limits

| Limit | Value |
|---|---|
| Caption | 280 characters |
| Comment, bio | 140 and 160 |
| Reply presets, tags | 8 each |
| Comments kept on a post | 80 (the bus sends the latest 24) |
| Bus payload | JSON only, no functions. Stay under the host's node cap (512) and string cap (4 KiB). |
| Storage | The script cap (64 KiB, 1024 nodes). Player notes are capped per post. |
| Tile label / overlay label | 63 bytes |

Ids and handles outside the patterns above are rejected. `SocialFeed.profile` / `SocialFeed.post` / `post:add_comment` return `nil` and a short reason.

## Try it

[`scripts/examples/social_feed_demo.luau`](../../scripts/examples/social_feed_demo.luau) builds Sam Ortega (`@samortega`, verified, contact link, sunset and night posts) and Dre Marsh (`@dremars`, Port Gellhorn, no contact). F8 toggles the preview. Likes and comments log a short line. The contact row is added from the tick with `vise.gameui.phone.contact_add`, then `profile:link_contact`, so a missing phone bridge does not fail the script.
