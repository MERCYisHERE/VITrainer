-- VISE Example: Standalone custom weapon (`scripts/examples/custom_weapon_demo.luau`)
-- Registers a new GTA VI 1.0.2.1 weapon hash and weaponspec/item hash from a stock
-- template, with its own label, icon swap and native drop identity. Press F9 to
-- give one to the player (with VISE::_GIVE_ITEM_TO_PED). Rows stay until VISE shuts down.

local WEAPON_NAME = "weapon_melee_katana"
local SPEC_NAME = "weaponspec_melee_katana_default"
local TEMPLATE = "weaponspec_melee_machete_default" -- stock Machete weaponspec/item
local ICON_TEXTURE = "weaponspec_melee_katana_default"

local registration = nil
local refused = false
local logged_idle = false

vise.on_tick(function(_dt)
    if registration == nil and not refused then
        if not vise.weapon.can_register() then
            if not logged_idle then
                logged_idle = true
                vise.log("custom_weapon_demo: weapon catalogs are not ready yet")
            end
            return
        end
        local ok, info = vise.weapon.register({
            name = WEAPON_NAME,
            spec = SPEC_NAME,
            template = TEMPLATE,
            label = "Katana",
            icon = ICON_TEXTURE,
            droppable = true,
        })
        if not ok then
            refused = true
            vise.log("custom_weapon_demo: register refused (" .. tostring(info) .. ")")
            return
        end
        registration = info
        vise.log(string.format(
            "custom_weapon_demo: %s / %s registered from %s / %s (icon swapped %d)",
            WEAPON_NAME, SPEC_NAME,
            string.format("0x%08X", info.template_weapon_hash),
            string.format("0x%08X", info.template_spec_hash),
            info.icon_swapped
        ))
        return
    end

    if registration ~= nil and vise.input.just_pressed("F9") and vise.native.available() then
        local ok_ped, ped = pcall(vise.native.call, "PLAYER::PLAYER_PED_ID", "->h")
        if ok_ped and vise.native.handle_valid(ped) then
            local ok_give, result = pcall(vise.native.call, "VISE::_GIVE_ITEM_TO_PED",
                                           "h,u32,i32->i32", ped, registration.item_hash, 1)
            vise.log(string.format("custom_weapon_demo: give %s -> %s",
                                   SPEC_NAME, tostring(ok_give and result or false)))
        end
    end
end)
