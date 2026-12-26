--!strict
-- Native 3D Phone Contact, Notification, 2-Way Messages & Calls test mod.
-- Waits until the player is spawned in-world (never pops anything on Account Picker!).
--   * Native 3D Phone -> Contacts: "Leti" (@leti_vice) — callable!
--   * Native 3D Phone -> Messages: "Leti" with live preview & unread dot — click to reply natively!
--   * 4s after spawning in-world: fires a native notification + delivers Leti's SMS with 3 replies.
-- VISE Menu: Extensions & Custom Menus -> "Test: Phone & Social".

local PhoneComms = require("phone_comms")
local MenuBridge = require("menu_bridge")

local function is_in_world(): boolean
    if not vise.native.available() then
        return false
    end
    local ok_ped, ped = pcall(vise.native.call, "PLAYER::PLAYER_PED_ID", "->h")
    if not ok_ped or not vise.native.handle_valid(ped) then
        return false
    end
    local ok_pos, x, y, z = pcall(vise.native.call, "ENTITY::GET_ENTITY_COORDS", "h,b->v3", ped, true)
    if not ok_pos or type(x) ~= "number" or type(y) ~= "number" or type(z) ~= "number" then
        return false
    end
    if math.abs(x) < 0.01 and math.abs(y) < 0.01 and math.abs(z) < 0.01 then
        return false
    end
    local ok_fade, faded = pcall(vise.native.call, "CAMERA::IS_SCREEN_FADED_OUT", "->b")
    if ok_fade and faded == true then
        return false
    end
    return true
end

local function register_leti(avatar_key: any?)
    return PhoneComms.contact({
        id = "leti_vice",
        name = "Leti",
        subtitle = "@leti_vice",
        avatar = avatar_key,
        color = { 255, 45, 168 },
        on_call = function(contact)
            contact:start_call({
                lines = {
                    { text = "You called. Talk to me.", delay_ms = 700 },
                },
            })
        end,
    })
end

local leti = register_leti(nil)
local avatar_loaded = false

local function sms_replies(): { any }
    return {
        { id = "here", label = "I'm here", response = "Good. Don't vanish on me.", delay_ms = 700 },
        { id = "later", label = "Give me a minute", response = "One minute. Then I call.", delay_ms = 700 },
        { id = "where", label = "Where are you?", response = "Ocean Drive. The neon is still on.", delay_ms = 700 },
    }
end

local function send_sms_and_notify()
    if leti == nil then
        return
    end
    leti:send_text("Neon's on. You coming out?", {
        replies = sms_replies(),
    })
    vise.log("test phone: sent native SMS + toast notification from Leti (open Phone -> Messages).")
end

local function incoming_call()
    if leti == nil then
        return
    end
    leti:call_incoming({
        timeout_ms = 14000,
        lines = {
            { text = "Pick up. It's Leti.", delay_ms = 400 },
        },
        missed_text = "You missed me. Text back.",
    })
end

local bridge = MenuBridge.new()
local page = bridge:add_menu(
    "test_phone_social",
    "Test: Phone & Messages",
    "Native 3D Phone Contacts, Messages & Calls for Leti."
)
page:add_action("sms", "Send Test SMS + Notif", "Send a native notification and 2-way SMS from Leti.", send_sms_and_notify)
page:add_action("call", "Trigger Incoming Call", "Start an incoming call from Leti.", incoming_call)
bridge:sync(true)

local sync_accum = 0.0
local world_ready_sec = 0.0
local sent_welcome = false

vise.on_tick(function(dt: number)
    bridge:poll()
    local step = if dt > 0.0 and dt < 0.25 then dt else (1.0 / 60.0)
    sync_accum += step
    if bridge:is_dirty() and sync_accum >= 0.25 then
        sync_accum = 0.0
        bridge:sync(false)
    end
    if not sent_welcome and leti ~= nil then
        if is_in_world() then
            world_ready_sec += step
            if not avatar_loaded and world_ready_sec >= 2.0 then
                avatar_loaded = true
                local gui = (vise :: any).gameui
                if type(gui) == "table" and type(gui.picture_load) == "function" then
                    local ok_pic, pic_key = pcall(gui.picture_load, "examples/ui_kit_examples/contact.png", "leti_vice_avatar")
                    if ok_pic and pic_key ~= nil and pic_key ~= 0 and pic_key ~= "" then
                        leti = register_leti(pic_key)
                    end
                end
            end
            if world_ready_sec >= 4.0 then
                sent_welcome = true
                send_sms_and_notify()
            end
        else
            world_ready_sec = 0.0
        end
    end
end)

vise.on_unload(function(_reason: string)
    PhoneComms.clear()
    local menu = (vise :: any).menu
    if type(menu) == "table" and type(menu.sync) == "function" then
        pcall(menu.sync, '{"menus":[]}')
    end
end)

vise.log("test phone: waiting for in-world spawn; Leti will appear in native 3D Phone Contacts & Messages.")
