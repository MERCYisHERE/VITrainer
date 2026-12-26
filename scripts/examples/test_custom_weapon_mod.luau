--!strict
-- Standalone custom weapon test mod (`vise.weapon.register`).
-- Waits until spawned in-world so both weapon catalogs and ITEMDATABASE are loaded.
-- Registers "VISE Neon Pulse Pistol" (cloned from live 1.0.2.1 weaponspec_pistol_polymer_default),
-- then gives, equips, and fills the reserve and magazine.
-- VISE Menu: Extensions & Custom Menus -> "Test: Custom Weapon".

local MenuBridge = require("menu_bridge")
local Shop = require("shop")

-- In GTA VI 1.0.2.1, catalog A (0x0A922FC0) and ITEMDATABASE share the weaponspec_* key,
-- so using the same name/spec puts the identical hash in both catalogs and ITEMDATABASE.
local WEAPON_NAME = "weaponspec_pistol_neon_pulse_default"
local SPEC_NAME = "weaponspec_pistol_neon_pulse_default"
local PRIMARY_TEMPLATE = "weaponspec_pistol_polymer_default"
local WEAPON_LABEL = "VISE Neon Pulse Pistol"
local WEAPON_PRICE = 2500
local ACQUIRE_REASON = 0xE5191663
local PAWN_GUN_SPOT = { name = "Pawn & Gun - Crosstown", x = -759.80, y = 651.20, z = 3.90 }
local CHUCKS_SPOT = { name = "Chuck's Tackle & Shot", x = -2143.30, y = -5533.00, z = 5.90 }
local pending_tp: { x: number, y: number, z: number, label: string }? = nil

local registration: any = nil
local attempts = 0
local MAX_ATTEMPTS = 30
local retry_accum = 0.0
local give_requested = false
local equip_requested = false
local ammo_attempts = 0
local requested_type = 0

local function request_ammo()
    if ammo_attempts == 0 then
        requested_type = 0
        ammo_attempts = 30
    end
end

local logged_waiting = false

local function hex32(value: any): string
    if type(value) ~= "number" then
        return "0x00000000"
    end
    return string.format("0x%08X", value)
end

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

local function weapon_api(): any
    local api = (vise :: any).weapon
    if type(api) ~= "table" then
        return nil
    end
    return api
end

local function try_register(): boolean
    if registration ~= nil then
        return true
    end
    local api = weapon_api()
    if api == nil or type(api.register) ~= "function" then
        return false
    end
    if type(api.can_register) == "function" then
        local ok_ready, ready = pcall(api.can_register)
        if not ok_ready or ready ~= true then
            if not logged_waiting then
                logged_waiting = true
                vise.log("test_custom_weapon: waiting for weapon catalogs")
            end
            return false
        end
    end
    attempts += 1
    local tpl = PRIMARY_TEMPLATE
    local ok_call, registered, info = pcall(api.register, {
        name = WEAPON_NAME,
        spec = SPEC_NAME,
        template = tpl,
        label = WEAPON_LABEL,
        icon = tpl,
        droppable = true,
    })
    if not ok_call or registered ~= true or type(info) ~= "table" then
        if attempts == 1 or attempts == 7 or attempts == MAX_ATTEMPTS then
            vise.log(string.format(
                "test_custom_weapon: register attempt %d/%d (%s) -> %s",
                attempts,
                MAX_ATTEMPTS,
                tpl,
                tostring(if ok_call then info else registered)
            ))
        end
        return false
    end
    registration = info
    local shop_ok, shop_res = Shop.add_item(WEAPON_NAME, {
        filter_mask_match = 0,
        price_override = WEAPON_PRICE,
        force_unlock = true,
    })
    local price_ok, price_res = pcall(
        vise.native.call,
        "VISE::_STORE_ITEM_ADD",
        "u64,u64,u64->i32",
        info.weapon_hash,
        WEAPON_PRICE,
        info.template_weapon_hash
    )
    local set_ok, set_res = pcall(
        vise.native.call,
        "VISE::_ITEM_SET_ADD_LIKE",
        "u64,u64->i32",
        info.weapon_hash,
        info.template_weapon_hash
    )
    vise.log(string.format(
        "test_custom_weapon: READY! %s (%s) cloned from %s (%s / %s, shop=%s/%s, price=$%d/%s, item_set=%s)",
        WEAPON_LABEL,
        WEAPON_NAME,
        tpl,
        hex32(info.template_weapon_hash),
        hex32(info.template_spec_hash),
        tostring(shop_ok),
        tostring(shop_res),
        WEAPON_PRICE,
        tostring(price_ok and price_res or false),
        tostring(set_ok and set_res or false)
    ))
    return true
end

local function player_ped(): any
    if not vise.native.available() then
        return nil
    end
    local ok_ped, ped = pcall(vise.native.call, "PLAYER::PLAYER_PED_ID", "->h")
    if ok_ped and vise.native.handle_valid(ped) then
        return ped
    end
    return nil
end

local function item_hash(): number?
    if type(registration) ~= "table" then
        return nil
    end
    local hash = registration.weapon_hash
    if type(hash) == "number" and hash ~= 0 then
        return hash
    end
    hash = registration.item_hash
    if type(hash) == "number" and hash ~= 0 then
        return hash
    end
    return nil
end

local function give_and_equip()
    if not try_register() then
        give_requested = true
        return
    end
    local ped = player_ped()
    local hash = item_hash()
    if ped == nil or hash == nil then
        give_requested = true
        return
    end
    local ok_give, result = pcall(
        vise.native.call,
        "VISE::_GIVE_ITEM_TO_PED",
        "h,u32,i32,i32->i32",
        ped,
        hash,
        1,
        2
    )
    vise.log(string.format(
        "test_custom_weapon: give %s (0x%08X) -> %s",
        WEAPON_LABEL,
        hash,
        tostring(ok_give and result or false)
    ))
    give_requested = false
    equip_requested = true
    request_ammo()
end

local function equip_current()
    local ped = player_ped()
    local hash = item_hash()
    if ped == nil or hash == nil then
        return
    end
    local ok_has, has = pcall(
        vise.native.call,
        "WEAPON::HAS_PED_GOT_WEAPON",
        "h,u32,i32,b->b",
        ped,
        hash,
        0,
        false
    )
    if not ok_has or has ~= true then
        return
    end
    pcall(
        vise.native.call,
        "WEAPON::SET_CURRENT_PED_WEAPON",
        "h,u32,b,i32,b,b,i32->",
        ped,
        hash,
        true,
        0,
        false,
        false,
        0
    )
    equip_requested = false
    vise.log("test_custom_weapon: equipped " .. WEAPON_LABEL)
end

local function refill_ammo(): boolean
    local ped = player_ped()
    local weapon = item_hash()
    if ped == nil or weapon == nil then
        return false
    end

    -- Equip can finish on a later tick. Never apply the pistol's capacity to the previous gun.
    local current = buffer.create(4)
    if not vise.native.call("WEAPON::GET_CURRENT_PED_WEAPON", "h,buf,i32,b->b", ped, current, 0, false)
        or buffer.readu32(current, 0) ~= weapon then
        return false
    end
    local guid = buffer.create(16)
    if not vise.native.call("WEAPON::_GET_CURRENT_PED_WEAPON_GUID", "h,buf->b", ped, guid) then
        return false
    end

    local ammo = vise.native.call("WEAPON::_GET_CURRENT_AMMO_TYPE_FROM_GUID", "h,buf->u32", ped, guid)
    if ammo == 0 then
        ammo = vise.native.call("WEAPON::GET_PED_AMMO_TYPE_FROM_WEAPON", "h,u32->u32", ped, weapon)
    end
    if ammo == 0 then
        ammo = vise.native.call("WEAPON::_GET_DEFAULT_AMMO_TYPE_FOR_WEAPON", "u32->u32", weapon)
    end
    if ammo == 0 then
        return false
    end
    local limit = buffer.create(4)
    if not vise.native.call("WEAPON::GET_MAX_AMMO_BY_TYPE", "h,buf,u32->b", ped, limit, ammo)
        or buffer.readi32(limit, 0) <= 0 then
        if not vise.native.call("WEAPON::GET_MAX_AMMO", "h,buf,u32->b", ped, limit, weapon) then
            return false
        end
    end
    local capacity = buffer.readi32(limit, 0)
    local inventory = vise.native.call("INVENTORY::_INVENTORY_GET_INVENTORY_ID_FROM_PED", "h->i32", ped)
    local clip = 0
    if inventory ~= -1 then
        clip = vise.native.call("WEAPON::_GET_MAX_AMMO_IN_CLIP_BY_GUID", "i32,buf->i32", inventory, guid)
    end
    if clip <= 0 then
        clip = vise.native.call("WEAPON::GET_MAX_AMMO_IN_CLIP", "h,u32->i32", ped, weapon)
    end
    if capacity <= 0 or clip <= 0 then
        return false
    end
    if vise.native.call("WEAPON::GET_PED_AMMO_BY_TYPE", "h,u32->i32", ped, ammo) < capacity then
        -- Poll the inventory transaction on later ticks without submitting the same delta again.
        if requested_type ~= ammo then
            vise.native.call("WEAPON::SET_PED_AMMO_BY_TYPE", "h,u32,i32,u32->", ped, ammo, capacity, ACQUIRE_REASON)
            requested_type = ammo
        end
        return false
    end
    clip = math.min(clip, capacity)
    local loaded = buffer.create(4)
    local function full(): boolean
        return vise.native.call("WEAPON::GET_AMMO_IN_CLIP_BY_INVENTORY_UID", "h,buf,buf->b", ped, loaded, guid)
            and buffer.readi32(loaded, 0) >= clip
    end
    return full() or (vise.native.call("WEAPON::SET_AMMO_IN_CLIP", "h,buf,i32->b", ped, guid, clip) and full())
end

local bridge = MenuBridge.new()
local page = bridge:add_menu(
    "test_custom_weapon",
    "Test: Custom Weapon",
    "VISE Neon Pulse Pistol (cloned from Klose K17)."
)
page:add_action("give", "Give Custom Weapon", "Register, give, and equip VISE Neon Pulse Pistol.", give_and_equip)
page:add_action("ammo", "Refill Ammo", "Fill the equipped Neon Pulse's reserve and magazine.", request_ammo)
page:add_action("tp_pawn", "Teleport to Pawn & Gun", "Crosstown Pawn & Gun (-759.8, 651.2, 3.9).", function()
    pending_tp = { x = PAWN_GUN_SPOT.x, y = PAWN_GUN_SPOT.y, z = PAWN_GUN_SPOT.z, label = PAWN_GUN_SPOT.name }
end)
page:add_action("tp_chucks", "Teleport to Chuck's Gun Shop", "Chuck's Tackle & Shot (-2143.3, -5533.0, 5.9).", function()
    pending_tp = { x = CHUCKS_SPOT.x, y = CHUCKS_SPOT.y, z = CHUCKS_SPOT.z, label = CHUCKS_SPOT.name }
end)
page:add_action("log_hash", "Log Weapon Hashes", "Print weapon/spec/template hashes.", function()
    vise.log(string.format(
        "test_custom_weapon: %s | hash=%s",
        WEAPON_LABEL,
        hex32(item_hash())
    ))
end)
bridge:sync(true)

local sync_accum = 0.0
local world_ready_sec = 0.0

vise.on_tick(function(dt: number)
    bridge:poll()
    local step = if dt > 0.0 and dt < 0.25 then dt else (1.0 / 60.0)
    sync_accum += step
    if bridge:is_dirty() and sync_accum >= 0.25 then
        sync_accum = 0.0
        bridge:sync(false)
    end
    if registration == nil and attempts < MAX_ATTEMPTS then
        if is_in_world() then
            world_ready_sec += step
            retry_accum += step
            if world_ready_sec >= 2.0 and (attempts == 0 or retry_accum >= 1.5) then
                retry_accum = 0.0
                try_register()
            end
        else
            world_ready_sec = 0.0
        end
    end
    if give_requested then
        give_and_equip()
    end
    if equip_requested then
        equip_current()
    end
    if ammo_attempts > 0 and not equip_requested then
        ammo_attempts -= 1
        local ok, filled = pcall(refill_ammo)
        if ok and filled then
            ammo_attempts = 0
            vise.log("test_custom_weapon: ammo refilled")
        elseif not ok then
            ammo_attempts = 0
            vise.log("test_custom_weapon: refill failed " .. tostring(filled))
        elseif ammo_attempts == 0 then
            vise.log("test_custom_weapon: refill not confirmed, check equipped weapon")
        end
    end
    local spot = pending_tp
    if spot ~= nil and vise.native.available() then
        local ped = player_ped()
        if ped ~= nil then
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
                pending_tp = nil
                vise.log("test_custom_weapon: teleported to " .. spot.label)
            end
        end
    end
end)

vise.on_unload(function(_reason: string)
    Shop.clear()
    local menu = (vise :: any).menu
    if type(menu) == "table" and type(menu.sync) == "function" then
        pcall(menu.sync, '{"menus":[]}')
    end
end)

vise.log("test_custom_weapon: waiting for in-world spawn to register " .. WEAPON_LABEL .. ".")
