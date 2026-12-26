--!strict
-- vitrainer_phone_folder_app.luau: the phone folder (vitrainer-apps). Started by scripts/vitrainer_phone_folder.luau.
-- Based on vise-apps by bagelshootingvertigo (https://github.com/bagelshootingvertigo/vise-apps).
--
-- The game's phone has 16 places and its own apps take 15: one mod icon fits. vitrainer_core keeps
-- this script's icon on the phone and routes every other mod app into this folder (the apps are not
-- changed). Chosen, the icon opens the folder on the phone's display: a dark home screen with a
-- rounded folder and the apps' icons in rows of three. Up, down, left and right choose, A opens an
-- app, B closes the folder.

local Draw = require("ui_kit_draw")

local Folder = {}
Folder.VERSION = "0.1.7"
Folder.NAME = "vitrainer_phone_folder" -- vitrainer_core knows this script's icon by this name
Folder.COLS = 4

local HASH = {
    ["HUD::SET_TEXT_RENDER_ID"] = "0xD72A98A81AAF321E",
    ["HUD::GET_DEFAULT_SCRIPT_RENDERTARGET_RENDER_ID"] = "0x92C93F43E72CA7D7",
    ["GRAPHICS::_ALLOCATE_RENDER_TARGET"] = "0x1C97BB4B57671734",
    ["GRAPHICS::_DEALLOCATE_RENDER_TARGET"] = "0xB349B42239365CDF",
    ["GRAPHICS::_UPDATE_RENDER_TARGET_ON_ENTITY"] = "0x8322B5196D98C143",
    ["HUD::_GET_ENTITY_RENDER_TARGET_ID"] = "0x05DB53CE80F94EE6",
    ["GRAPHICS::GET_SCREEN_COORD_FROM_WORLD_COORD"] = "0x3374F13934AF2850",
    ["GRAPHICS::GET_ACTUAL_SCREEN_RESOLUTION"] = "0xB7AE79EB148BBA50",
    ["ENTITY::GET_OFFSET_FROM_ENTITY_IN_WORLD_COORDS"] = "0x4F1ED7B7E7660CD7",
    ["LOCALIZATION::GET_CURRENT_LANGUAGE"] = "0x397CA033246E825A",
}

-- The game's menu controls switched off while the folder is open (as in Trailer Hoes and Stance).
local BLOCK = {
    0x911CB09E, 0x0DC15ADD, 0x6319DB71, 0x4403F97F, 0xB1DA5574, 0x05CA7C52,
    0xAD7FCC5B, 0x1AF81D9E, 0xA65EBAB4, 0x65F9EC5B, 0x82A9B758, 0xDEB34313,
    0x43DBF61F, 0x37933367, 0xC7B5340A, 0x308588E6, 0x22A3B800, 0x156F7119,
    0xD596CFB0, 0x771D6E13, 0x7C0162C0, 0x4CF871D0,
}

-- The phone's display in metres from the phone model's middle (left, right, bottom, top, depth) and
-- the size of the render target the game's apps use.
local FACE = { -0.0426, 0.0358, -0.0572, 0.0802, 0 }
local RT_W, RT_H = 690, 1206

local MENU_NAMES = { "INPUT_GAME_MENU_UP", "INPUT_GAME_MENU_DOWN", "INPUT_GAME_MENU_LEFT", "INPUT_GAME_MENU_RIGHT",
    "INPUT_GAME_MENU_ACCEPT", "INPUT_GAME_MENU_CANCEL" }
local PADS = { "DPAD_UP", "DPAD_DOWN", "DPAD_LEFT", "DPAD_RIGHT", "A", "B" }
local KEYS = { { 0x26 }, { 0x28 }, { 0x25 }, { 0x27 }, { 0x0D }, { 0x08, 0x1B } }
local UP, DOWN, LEFT, RIGHT, ACCEPT, BACK = 1, 2, 3, 4, 5, 6

local C = {
    wall_top = { 22, 26, 40, 1 },
    wall_bottom = { 8, 9, 14, 1 },
    glass = { 64, 68, 80, 0.72 },
    glass_edge = { 255, 255, 255, 0.08 },
    ring = { 255, 255, 255, 1 },
    tile = { 40, 44, 54, 1 },
    white = { 240, 244, 250, 1 },
    muted = { 170, 176, 190, 1 },
    dim = { 255, 255, 255, 0.35 },
}

local WORDS: { [string]: { title: string, empty: string } } = {
    en = { title = "Mods", empty = "No apps" },
    de = { title = "Mods", empty = "Keine Apps" },
    fr = { title = "Mods", empty = "Aucune appli" },
    es = { title = "Mods", empty = "Sin apps" },
    it = { title = "Mods", empty = "Nessuna app" },
    pt = { title = "Mods", empty = "Sem apps" },
    pl = { title = "Mods", empty = "Brak aplikacji" },
}
Folder.WORDS = WORDS

local LANG_HASHES: { [number]: string } = {}
for _, pair in { { "en", "en" }, { "fr", "fr" }, { "de", "de" }, { "it", "it" }, { "es", "es" }, { "es-mx", "es" },
    { "mx", "es" }, { "pt", "pt" }, { "pt-br", "pt" }, { "br", "pt" }, { "pl", "pl" } } do
    LANG_HASHES[vitrainer.joaat(pair[1])] = pair[2]
end
local GAME_LANGS = { [0] = "en", [1] = "fr", [2] = "de", [3] = "it", [4] = "es", [5] = "pt", [6] = "pl", [11] = "es" }
function Folder.language_from_game(n: any): string
    if type(n) ~= "number" then
        return "en"
    end
    return LANG_HASHES[n % 4294967296] or GAME_LANGS[n] or "en"
end

-- The choice moved in the grid of n apps: left/right by one (round the row ends), up/down by a row.
function Folder.move(sel: number, n: number, dir: number): number
    if n <= 0 then
        return 1
    end
    sel = math.clamp(sel, 1, n)
    local cols = Folder.COLS
    if dir == LEFT then
        return if sel > 1 then sel - 1 else n
    elseif dir == RIGHT then
        return if sel < n then sel + 1 else 1
    elseif dir == UP then
        return if sel - cols >= 1 then sel - cols else sel
    elseif dir == DOWN then
        if sel + cols <= n then
            return sel + cols
        end
        -- the last row may be shorter: its last app
        local row = (sel - 1) // cols
        local last_row = (n - 1) // cols
        return if row < last_row then n else sel
    end
    return sel
end

-- The list returned by vitrainer_core or sent over the event bus, checked (anything else is left out).
function Folder.read_list(p: any): { any }
    local out = {}
    local seen = {}
    local src = if type(p) == "table" and type(p.apps) == "table" then p.apps elseif type(p) == "table" then p else nil
    if src == nil then
        return out
    end
    for _, a in src do
        if type(a) == "table" and type(a.id) == "number" and a.id > 0 and not seen[a.id] then
            seen[a.id] = true
            local icon = if type(a.icon) == "string" and a.icon ~= "" then a.icon
                elseif type(a.icon_key) == "string" then a.icon_key else ""
            local picture = if type(a.picture) == "string" and a.picture ~= "" then a.picture
                elseif type(a.icon_name) == "string" then a.icon_name else ""
            table.insert(out, {
                id = a.id,
                name = if type(a.name) == "string" then a.name else "",
                label = if type(a.label) == "string" and a.label ~= "" then a.label
                    elseif type(a.name) == "string" then a.name else "?",
                icon = icon,
                picture = picture,
                locked = a.locked == true,
            })
        end
    end
    return out
end

function Folder.new(): any
    local test: any = (vitrainer :: any).test or {}
    local self: any = {}
    local clock = 0.0
    local said: { [string]: boolean } = {}
    local lang = "en"

    local function log(msg: string)
        vitrainer.log("vitrainer_phone_folder: " .. msg)
    end
    local function log_once(key: string, msg: string)
        if not said[key] then
            said[key] = true
            log(msg)
        end
    end
    local function call(name: string, sig: string, ...: any): (boolean, ...any)
        return pcall(vitrainer.native.call, HASH[name] or name, sig, ...)
    end
    local function words()
        return WORDS[lang] or WORDS.en
    end

    -- ---------------------------------------------------------- app list (vitrainer_core + event bus)

    local apps: { any } = {}
    local heard = false
    local refresh_timer = 0.0
    local bus: any = (vitrainer :: any).events
    if not (type(bus) == "table" and type(bus.emit) == "function" and type(bus.on) == "function") then
        bus = nil
    end
    local function set_apps(list: { any })
        if not heard or #list ~= #apps then
            local names = {}
            for _, a in list do
                table.insert(names, a.label)
            end
            log(string.format("%d app(s) in the folder: %s", #list, table.concat(names, ", ")))
        end
        heard = true
        apps = list
    end
    if bus then
        pcall(bus.on, "vitrainer-phone-folder:apps", function(p: any)
            set_apps(Folder.read_list(p))
        end)
    end

    local function phone_api(): any
        local g = vitrainer.gameui
        if type(g) ~= "table" or type(g.phone) ~= "table" then
            return nil
        end
        local ok, avail = pcall(g.available)
        return if ok and avail == true then g.phone else nil
    end

    local function refresh_apps()
        local ph = phone_api()
        if ph ~= nil and type(ph.app_list) == "function" then
            local ok, list = pcall(ph.app_list)
            if ok and type(list) == "table" then
                set_apps(Folder.read_list(list))
                return
            end
        end
        if bus then
            pcall(bus.emit, "vitrainer-phone-folder:ask", {})
        end
    end

    local function ask_step(dt: number)
        refresh_timer -= dt
        if refresh_timer <= 0 then
            refresh_timer = 1.0
            refresh_apps()
        end
    end

    -- ---------------------------------------------------------- input

    local MENU = {}
    for i, n in MENU_NAMES do
        MENU[i] = vitrainer.joaat(n)
    end
    local function control_down(h: number): boolean
        local ok, v = call("PAD::IS_CONTROL_PRESSED", "i32,u32->b", 0, h)
        return ok and v == true
    end
    local function key_down(vk: number): boolean
        local ok, v = pcall(vitrainer.input.is_key_down, vk)
        return ok and v == true
    end
    local function pad_down(name: string): boolean
        local ok, v = pcall(vitrainer.input.pad_is_down, name)
        return ok and v == true
    end
    local function axis(name: string): number
        local ok, v = pcall(vitrainer.input.pad_axis, name)
        return if ok and type(v) == "number" then v else 0
    end
    -- Up, down, left, right, A, B: held now from any source. The game's own menu buttons count only
    -- while VITrainer has no pad of its own; they are read before they are switched off for the phone.
    local function signals(): { boolean }
        local okc, connected = pcall(vitrainer.input.pad_connected)
        local game = not (okc and connected == true)
        local y, x = axis("LEFT_Y"), axis("LEFT_X")
        local s = {}
        for i = 1, 6 do
            local d = pad_down(PADS[i])
            for _, k in KEYS[i] do
                d = d or key_down(k)
            end
            if game then
                d = d or control_down(MENU[i])
            end
            s[i] = d
        end
        s[UP] = s[UP] or y > 0.5
        s[DOWN] = s[DOWN] or y < -0.5
        s[LEFT] = s[LEFT] or x < -0.5
        s[RIGHT] = s[RIGHT] or x > 0.5
        return s
    end
    local held = { false, false, false, false, false, false }
    local function block_controls()
        for _, h in BLOCK do
            call("PAD::DISABLE_CONTROL_ACTION", "i32,u32,b->", 0, h, false)
        end
    end

    -- ---------------------------------------------------------- the phone in the hand

    local phone = { ent = nil :: string?, rt = -1, on = nil :: string?, was = -1, fails = 0, warm = 0 }
    local function valid(h: any): boolean
        return type(h) == "string" and vitrainer.native.handle_valid(h)
    end
    local function player_ped(): string?
        local ok, h = call("PLAYER::PLAYER_PED_ID", "->h")
        return if ok and valid(h) then h else nil
    end
    local function exists(h: string): boolean
        local ok, r = call("ENTITY::DOES_ENTITY_EXIST", "h->b", h)
        return ok and r == true
    end
    local function phone_is_open(): boolean
        local ph = phone_api()
        if ph == nil then
            return false
        end
        local ok, open = pcall(ph.is_open)
        return ok and open == true
    end
    local function set_overlay_open(open: boolean)
        local ph = phone_api()
        if ph ~= nil and type(ph.set_overlay_open) == "function" then
            pcall(ph.set_overlay_open, open)
        end
    end
    local function phone_entity(): string?
        local ped = player_ped()
        if ped == nil then
            return nil
        end
        local okm, model = call("MOBILE::_GET_MOBILE_PHONE_MODEL_FOR_PED", "h->u32", ped)
        for _, name in { "ENTITY::_GET_ENTITY_ATTACHED_TO_PED_RIGHT_HAND", "ENTITY::_GET_ENTITY_ATTACHED_TO_PED_LEFT_HAND" } do
            local ok, e = call(name, "h->h", ped)
            if ok and valid(e) then
                local ok2, m = call("ENTITY::GET_ENTITY_MODEL", "h->u32", e)
                if ok2 and okm and type(m) == "number" and m ~= 0 and m == model then
                    return e
                end
            end
        end
        return nil
    end
    local function phone_attach(): boolean
        if phone.rt >= 0 and phone.on ~= nil and valid(phone.on) and exists(phone.on) then
            return true
        end
        if phone.fails >= 3 then
            return false
        end
        local e = phone_entity()
        if e == nil then
            log_once("nophone", "the phone in the hand was not found: the folder is drawn over it instead")
            return false
        end
        if phone.rt < 0 then
            local ok, id = call("GRAPHICS::_ALLOCATE_RENDER_TARGET", "i32,i32,i32,b->i32", RT_W, RT_H, 28, false)
            if not ok or type(id) ~= "number" or id < 0 then
                phone.fails += 1
                log("no render target for the phone's display (" .. tostring(id) .. "): drawn over it instead")
                return false
            end
            phone.rt = id
        end
        if phone.on ~= e and phone.warm < 3 then
            phone.ent = e -- a few frames into it first, so the phone never shows an empty display
            return true
        end
        if phone.on ~= e then
            local ok, was = call("HUD::_GET_ENTITY_RENDER_TARGET_ID", "h,i32->i32", e, 0)
            phone.was = if ok and type(was) == "number" and was ~= phone.rt then was else -1
            call("GRAPHICS::_UPDATE_RENDER_TARGET_ON_ENTITY", "h,i32,i32->i32", e, 0, phone.rt)
            phone.on = e
            log_once("rt", string.format("the folder is on the phone's display (rt=%d, was=%d)", phone.rt, phone.was))
        end
        phone.ent = e
        return true
    end
    local function phone_detach()
        if phone.on and phone.was >= 0 and valid(phone.on) then
            call("GRAPHICS::_UPDATE_RENDER_TARGET_ON_ENTITY", "h,i32,i32->i32", phone.on, 0, phone.was)
        end
        if phone.rt >= 0 then
            call("GRAPHICS::_DEALLOCATE_RENDER_TARGET", "i32->", phone.rt)
        end
        phone.rt, phone.on, phone.was, phone.warm = -1, nil, -1, 0
    end
    local function to_screen(x: number, y: number, z: number, sw: number, sh: number): (number?, number?)
        local bx, by = buffer.create(8), buffer.create(8)
        local ok, on = call("GRAPHICS::GET_SCREEN_COORD_FROM_WORLD_COORD", "v3,buf,buf->b", x, y, z, bx, by)
        if not ok or on ~= true then
            return nil, nil
        end
        local fx, fy = buffer.readf32(bx, 0), buffer.readf32(by, 0)
        if not (fx > -0.5 and fx < 1.5 and fy > -0.5 and fy < 1.5) then
            return nil, nil
        end
        return fx * sw, fy * sh
    end
    local function phone_box(sw: number, sh: number): (number?, number?, number?, number?)
        local e = phone.ent
        if e == nil or not valid(e) then
            e = phone_entity()
            phone.ent = e
        end
        if e == nil then
            return nil
        end
        local x1, y1, x2, y2 = math.huge, math.huge, -math.huge, -math.huge
        for i = 0, 3 do
            local ox = if i == 0 or i == 3 then FACE[1] else FACE[2]
            local oz = if i < 2 then FACE[4] else FACE[3]
            local ok, x, y, z = call("ENTITY::GET_OFFSET_FROM_ENTITY_IN_WORLD_COORDS", "h,v3->v3", e, ox, FACE[5], oz)
            if not ok or type(x) ~= "number" then
                return nil
            end
            local px, py = to_screen(x, y, z, sw, sh)
            if px == nil then
                return nil
            end
            x1, y1, x2, y2 = math.min(x1, px), math.min(y1, py :: number), math.max(x2, px), math.max(y2, py :: number)
        end
        if x2 - x1 < sw * 0.03 or y2 - y1 < sh * 0.08 then
            return nil
        end
        return x1, y1, x2 - x1, y2 - y1
    end
    local function screen_size(): (number, number)
        local bw, bh = buffer.create(8), buffer.create(8)
        if call("GRAPHICS::GET_ACTUAL_SCREEN_RESOLUTION", "buf,buf->", bw, bh) then
            local w, h = buffer.readi32(bw, 0), buffer.readi32(bh, 0)
            if w >= 320 and h >= 200 and w <= 16384 and h <= 16384 then
                return w, h
            end
        end
        return 1920, 1080
    end

    -- ---------------------------------------------------------- open, close

    -- handover: after an app is chosen the folder stays on the phone's display until the app asks for
    -- it ("wait"), so the phone's home screen does not show in between. The game gives every script the
    -- same render target for the phone's display; when the app asks for it, the game shows the phone's
    -- own display (its lock screen) for a moment, until the app has put it on.
    local folder = { open = false, mode = "phone", sel = 1, release = false, handover = nil :: any }
    local HANDOVER_WAIT = 1.5 -- an app that draws over the phone instead never asks for the display

    local function rt_of(e: any): number?
        if e == nil or not valid(e) or not exists(e) then
            return nil
        end
        local ok, id = call("HUD::_GET_ENTITY_RENDER_TARGET_ID", "h,i32->i32", e, 0)
        return if ok and type(id) == "number" then id else nil
    end

    local function handover_end()
        if folder.handover ~= nil then
            folder.handover = nil
            phone_detach() -- ours on the phone: the phone gets its own display back
        end
    end

    local function handover_step()
        local h = folder.handover
        if h == nil then
            return
        end
        local id = rt_of(phone.on)
        if id == nil then
            folder.handover = nil -- the phone was put away
            phone.on = nil
            phone_detach()
        elseif id ~= phone.rt then
            -- the app asked for the display (the same one): it is the app's now, not ours to let go
            log(string.format("the app asked for the phone's display (render target %d)", phone.rt))
            folder.handover = nil
            phone.rt, phone.on, phone.was, phone.warm = -1, nil, -1, 0
        elseif clock - h.t > HANDOVER_WAIT then
            handover_end()
        end
    end

    local function close_folder()
        if folder.mode == "phone" then
            phone_detach()
        end
        folder.open = false
        folder.release = true
        set_overlay_open(false)
    end

    local function open_folder()
        handover_end()
        refresh_apps()
        folder.mode = if phone_attach() then "phone" else "screen"
        folder.open = true
        folder.sel = math.clamp(folder.sel, 1, math.max(1, #apps))
        held = signals() -- the button that chose the icon does not count here
        set_overlay_open(true)
    end

    local function open_chosen()
        local a = apps[folder.sel]
        if a == nil then
            return
        end
        if a.locked then
            return
        end
        local ph = phone_api()
        if ph == nil or type(ph.open_app) ~= "function" then
            return
        end
        local ok, launched, why = pcall(ph.open_app, a.id)
        if not (ok and launched == true) then
            log("could not open " .. a.label .. ": " .. tostring(if ok then why else launched))
            return
        end
        log("opens " .. a.label)
        -- Immediately restore the phone's native render target and free our folder target
        -- so both native modded apps (Siren, Pester, Fappages, etc.) and Luau apps render
        -- live on the phone display instead of being hidden behind a stale folder texture.
        close_folder()
    end

    local function input()
        local s = signals()
        local press = {}
        for i = 1, 6 do
            press[i] = s[i] and not held[i]
        end
        held = s
        for _, dir in { UP, DOWN, LEFT, RIGHT } do
            if press[dir] then
                folder.sel = Folder.move(folder.sel, #apps, dir)
            end
        end
        if press[ACCEPT] then
            open_chosen()
        elseif press[BACK] then
            close_folder()
        end
    end

    -- ---------------------------------------------------------- drawing

    local function T(s: string, x: number, y: number, o: any): (number, number)
        if test.text then
            test.text(s)
        end
        return Draw.text(s, x, y, o)
    end

    local function draw_folder(X: number, Y: number, W: number, H: number)
        local s = W / 618
        local n = #apps
        folder.sel = math.clamp(folder.sel, 1, math.max(1, n))

        -- the home screen behind it: dark, a little lighter at the top
        Draw.rect(X, Y, W, H, C.wall_bottom)
        Draw.shape("fade_down", X, Y, W, H * 0.6, C.wall_top)

        local cols = Folder.COLS
        local total_rows = math.max(1, (n - 1) // cols + 1)
        local rows = math.min(total_rows, 3)
        local page = ((folder.sel - 1) // cols) // rows
        local first = page * rows * cols
        local last = math.min(n, first + rows * cols)
        local cell_w, cell_h = 140 * s, 188 * s
        local pw = cols * cell_w + 48 * s
        local ph = rows * cell_h + 48 * s
        local px, py = X + (W - pw) / 2, Y + (H - ph) / 2
        T(if total_rows > rows then words().title .. "  " .. tostring(page + 1) .. "/" .. tostring(math.ceil(total_rows / rows)) else words().title, X + W / 2, py - 77 * s, { size = 44 * s, face = "bold", color = C.white, align = "center",
            max_width = W - 60 * s })
        Draw.round_rect(px - 2 * s, py - 2 * s, pw + 4 * s, ph + 4 * s, 48 * s, C.glass_edge)
        Draw.round_rect(px, py, pw, ph, 46 * s, C.glass)
        if n == 0 then
            T(words().empty, X + W / 2, py + ph / 2 - 16 * s, { size = 28 * s, color = C.muted, align = "center",
                max_width = pw - 40 * s })
            return
        end

        local icon_size = 104 * s
        for i = first + 1, last do
            local a = apps[i]
            local local_index = i - first - 1
            local col, row = local_index % cols, local_index // cols
            local row_apps = math.min(cols, last - first - row * cols)
            local cx = px + pw / 2 - row_apps * cell_w / 2 + col * cell_w + cell_w / 2
            local iy = py + 24 * s + row * cell_h + 18 * s
            local ix = cx - icon_size / 2
            if i == folder.sel then
                Draw.shape("circle", ix - 7 * s, iy - 7 * s, icon_size + 14 * s, icon_size + 14 * s, C.ring)
            end
            Draw.shape("circle", ix, iy, icon_size, icon_size, C.tile) -- round, as the phone's own app icons
            local native_icon = if a.label == "Fappages" then "fappages" elseif a.label == "Pester" then "pester" else nil
            local picture = if native_icon ~= nil then Draw.picture("lib/vitrainer_phone_" .. native_icon .. ".png",
                "vitrainer_phone_" .. native_icon) elseif a.picture ~= "" and a.icon ~= "" then { key = a.icon, name = a.picture } else nil
            if picture ~= nil then
                Draw.image(picture :: any, ix, iy, icon_size, icon_size, if a.locked then C.dim else nil)
            else
                T(string.upper(string.sub(a.label, 1, 1)), cx, iy + icon_size / 2 - 30 * s,
                    { size = 50 * s, face = "bold", color = C.white, align = "center" })
            end
            T(a.label, cx, iy + icon_size + 14 * s, { size = 21 * s, face = if i == folder.sel then "bold" else nil,
                color = if i == folder.sel then C.white else C.muted, align = "center", max_width = cell_w - 12 * s })
        end
    end

    local render_default: number? = nil
    local function draw_step(dt: number)
        if not folder.open and folder.handover == nil then
            return
        end
        Draw.begin_frame(dt)
        local sw, sh = screen_size()
        Draw.set_screen(sw, sh)
        if folder.mode == "phone" then
            if not phone_attach() then
                log("the phone's display is out of reach now: the folder is drawn over the phone")
                folder.mode = "screen"
            else
                if render_default == nil then
                    local ok, id = call("HUD::GET_DEFAULT_SCRIPT_RENDERTARGET_RENDER_ID", "->i32")
                    render_default = if ok and type(id) == "number" then id else 0
                end
                Draw.set_screen(RT_W, RT_H)
                call("HUD::SET_TEXT_RENDER_ID", "i32->", phone.rt)
                local ok, err = pcall(draw_folder, 0, 0, Draw.width(), 1080)
                call("HUD::SET_TEXT_RENDER_ID", "i32->", render_default)
                if ok and phone.on == nil then
                    phone.warm += 1
                end
                Draw.set_screen(sw, sh)
                if not ok then
                    log_once("draw", "drawing the folder failed: " .. tostring(err))
                end
            end
        end
        if folder.mode == "screen" then
            local x, y, w, h = phone_box(sw, sh)
            if x == nil then
                x, y, w, h = sw * 0.505, sh * 0.115, sw * 0.205, sh * 0.70
            end
            local k = 1080 / sh
            local ok, err = pcall(draw_folder, x * k, (y :: number) * k, (w :: number) * k, (h :: number) * k)
            if not ok then
                log_once("draw", "drawing the folder failed: " .. tostring(err))
            end
        end
        Draw.end_frame()
        if test.count then
            test.count(Draw.count())
        end
    end

    -- ---------------------------------------------------------- language

    local lang_timer, lang_raw = -1.0, "unset" :: any
    local function language_step(dt: number)
        lang_timer -= dt
        if lang_timer > 0 then
            return
        end
        lang_timer = 5
        local ok, n = call("LOCALIZATION::GET_CURRENT_LANGUAGE", "->i32")
        if not ok then
            n = nil
        end
        if n ~= lang_raw then
            lang_raw = n
            lang = Folder.language_from_game(n)
        end
    end

    -- ---------------------------------------------------------- the icon

    local app_id: number? = nil
    local icon_next = 0.0
    local function icon_step(): boolean
        local ph = phone_api()
        if ph == nil then
            return false
        end
        if type(ph.app_poll) ~= "function" or type(ph.app_list) ~= "function" then
            log_once("old", "this VITrainer does not report the phone icon: no folder")
            return false
        end
        if app_id == nil and clock >= icon_next then
            icon_next = clock + 5
            local okp, key, why = pcall(vitrainer.gameui.picture_load, "lib/vitrainer_phone_folder_icon.png", "vitrainer_phone_folder_icon")
            if not (okp and type(key) == "string") then
                log_once("icon", "icon picture scripts/lib/vitrainer_phone_folder_icon.png not loaded ("
                    .. tostring(if okp then why else key) .. "): no folder on the phone yet")
                return false
            end
            local ok, id, err = pcall(ph.app_add, Folder.NAME, words().title, key)
            if ok and type(id) == "number" then
                app_id = id
                log(Folder.VERSION .. ": the folder's icon is on the phone")
            else
                log_once("noadd", "the folder's icon not added: " .. tostring(if ok then err else id) .. " (trying again)")
            end
        end
        if app_id == nil then
            return false
        end
        local ok, n = pcall(ph.app_poll, app_id)
        return ok and type(n) == "number" and n > 0
    end

    -- ---------------------------------------------------------- tick

    function self.tick(dt: number)
        if type(dt) ~= "number" or dt ~= dt or dt < 0 then
            return
        end
        clock += math.min(dt, 1)
        if not vitrainer.native.available() then
            return
        end
        language_step(dt)
        if folder.open then
            ask_step(dt)
        end
        local launched = icon_step()
        handover_step()
        if folder.open then
            local open = phone_is_open()
            input() -- reads the game's menu buttons before they are switched off below
            block_controls()
            if folder.open and not open then
                close_folder()
            end
        else
            if folder.release then
                if pad_down("A") or pad_down("B") then
                    block_controls() -- the phone does not take the button that closed the folder
                else
                    folder.release = false
                end
            end
            if launched then
                open_folder()
            end
        end
        draw_step(dt)
    end

    function self.unload(reason: string)
        if reason ~= "shutdown" then
            set_overlay_open(false)
            phone_detach()
            if app_id then
                pcall(vitrainer.gameui.phone.app_remove, app_id)
            end
        end
    end

    -- for the offline tests
    self.folder = folder
    self.apps = function()
        return apps
    end
    return self
end

return Folder
