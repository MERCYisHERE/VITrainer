--!strict
-- Custom clothing item in the game's real Wardrobe and Suburban Clothing Store.
-- Uses a verified 1.0.2.1 T-Shirt template (0x42A8120A) present in ITEMDATABASE,
-- Suburban's real T-Shirts rack (0x28ABCF3B), and Jason's Wardrobe!
--   * Item name: "VISE Neon Vice Tee" ($0 / Free)
--   * Rack/Cat:  T-Shirts (Suburban T-Shirts rack + Jason's House Wardrobe)
--   * Locations: Suburban (-548.40, -45.00, 5.80) | Jason's House Wardrobe (-2351.60, -5522.80, 8.40)
-- VISE Menu: Extensions & Custom Menus -> "Test: Custom Clothing".

local WardrobeShop = require("wardrobe_shop")
local MenuBridge = require("menu_bridge")

local ITEM_ID = "vise_neon_vice_tee"
local ITEM_NAME = "VISE Neon Vice Tee"
local CATEGORY = "t-shirts"
local TEMPLATE = 0x42A8120A -- verified live 1.0.2.1 T-Shirt in Suburban + Jason's Wardrobe

local CLOTHING_STORE = { name = "Suburban", x = -548.40, y = -45.00, z = 5.80 }
local WARDROBE_SPOT = { name = "Jason's House", x = -2351.60, y = -5522.80, z = 8.40 }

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

local function location_line(): string
    return string.format(
        "%s | rack %s | template 0x%08X | wardrobe %s (%.2f, %.2f, %.2f) | store %s (%.2f, %.2f, %.2f)",
        ITEM_NAME,
        CATEGORY,
        TEMPLATE,
        WARDROBE_SPOT.name,
        WARDROBE_SPOT.x,
        WARDROBE_SPOT.y,
        WARDROBE_SPOT.z,
        CLOTHING_STORE.name,
        CLOTHING_STORE.x,
        CLOTHING_STORE.y,
        CLOTHING_STORE.z
    )
end

local registered = false
local attempts = 0
local MAX_ATTEMPTS = 30
local retry_accum = 0.0

local function try_register(): boolean
    if registered then
        return true
    end
    attempts += 1
    local ok_item, item_or_err = WardrobeShop.register_item({
        id = ITEM_ID,
        name = ITEM_NAME,
        label = ITEM_NAME,
        description = ITEM_NAME,
        template = TEMPLATE,
        section = CATEGORY,
        price = 0,
        protagonist = "jason",
    })
    if not ok_item then
        if attempts == 1 or attempts == MAX_ATTEMPTS then
            vise.log(string.format(
                "test clothing: register attempt %d/%d waiting (%s)",
                attempts,
                MAX_ATTEMPTS,
                tostring(item_or_err)
            ))
        end
        return false
    end
    local store_ok, store_or_err = WardrobeShop.register_store({
        id = "vise_neon_vice",
        name = ITEM_NAME,
        items = { ITEM_ID },
        prices = { vise_neon_vice_tee = 0 },
        section = CATEGORY,
        counter = {
            x = CLOTHING_STORE.x,
            y = CLOTHING_STORE.y,
            z = CLOTHING_STORE.z,
            max_dist = 25,
        },
    })
    registered = store_ok == true
    vise.log("test clothing: READY! " .. location_line())
    vise.log(string.format(
        "test clothing: item=true (%s) store=%s (%s)",
        ITEM_NAME,
        tostring(store_ok),
        tostring(if store_ok then "Suburban T-Shirts rack" else store_or_err)
    ))
    return true
end

local pending: { x: number, y: number, z: number, label: string }? = nil

local function queue_teleport(spot: { name: string, x: number, y: number, z: number })
    pending = { x = spot.x, y = spot.y, z = spot.z, label = spot.name }
end

local function equip_now()
    try_register()
    local ok, result = WardrobeShop.equip_item(ITEM_ID)
    vise.log(string.format("test clothing: equip %s -> ok=%s (%s)", ITEM_NAME, tostring(ok), tostring(result)))
end

local bridge = MenuBridge.new()
local page = bridge:add_menu(
    "test_custom_clothing",
    "Test: Custom Clothing",
    "VISE Neon Vice Tee in Suburban T-Shirts rack and Jason's Wardrobe."
)
page:add_action("equip", "Equip Now", "Grant and equip VISE Neon Vice Tee immediately.", equip_now)
page:add_action("tp_store", "Teleport to Suburban Store", "Suburban clothing store (-548.4, -45.0, 5.8) — check T-Shirts rack.", function()
    queue_teleport(CLOTHING_STORE)
end)
page:add_action("tp_wardrobe", "Teleport to Jason's Wardrobe", "Jason's House safehouse (-2351.6, -5522.8, 8.4).", function()
    queue_teleport(WARDROBE_SPOT)
end)
page:add_action("open_store", "Open Store Menu Now", "Open the clothing store menu for this pack.", function()
    try_register()
    local ok, err = WardrobeShop.open_store("vise_neon_vice")
    vise.log(string.format("test clothing: open_store -> %s (%s)", tostring(ok), tostring(err or "ok")))
end)
page:add_action("log_location", "Log Exact Location & Rack", "Print name, rack, and both spots.", function()
    vise.log(location_line())
end)
bridge:sync(true)

local sync_accum = 0.0

vise.on_tick(function(dt: number)
    bridge:poll()
    local step = if dt > 0.0 and dt < 0.25 then dt else (1.0 / 60.0)
    sync_accum += step
    if bridge:is_dirty() and sync_accum >= 0.25 then
        sync_accum = 0.0
        bridge:sync(false)
    end
    if not registered and attempts < MAX_ATTEMPTS then
        if is_in_world() then
            retry_accum += step
            if attempts == 0 or retry_accum >= 1.5 then
                retry_accum = 0.0
                try_register()
            end
        end
    end
    local spot = pending
    if spot == nil or not vise.native.available() then
        return
    end
    local ok_ped, ped = pcall(vise.native.call, "PLAYER::PLAYER_PED_ID", "->h")
    if not ok_ped or not vise.native.handle_valid(ped) then
        return
    end
    pcall(vise.native.call, "STREAMING::REQUEST_COLLISION_AT_COORD", "v3->", spot.x, spot.y, spot.z)
    local moved = pcall(
        vise.native.call,
        "ENTITY::SET_ENTITY_COORDS_NO_OFFSET",
        "h,v3,b,b,b,f32->",
        ped,
        spot.x,
        spot.y,
        spot.z,
        false,
        false,
        false,
        0.0
    )
    if moved then
        pending = nil
        vise.log(string.format("test clothing: teleported to %s", spot.label))
    end
end)

vise.on_unload(function(_reason: string)
    WardrobeShop.cleanup()
    local menu = (vise :: any).menu
    if type(menu) == "table" and type(menu.sync) == "function" then
        pcall(menu.sync, '{"menus":[]}')
    end
end)

vise.log("test clothing: waiting for in-world spawn to register " .. ITEM_NAME .. ".")
