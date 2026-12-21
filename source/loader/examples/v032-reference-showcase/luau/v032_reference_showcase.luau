--!strict
-- VISE v0.3.2 Flagship Luau Reference Showcase (`v032_reference_showcase.luau`)
--
-- Demonstrates the modern GTA VI 1.0.2.1 Luau mod architecture:
--   1. `VISE::_SHOW_HINT` native HUD type-7 hint box with NUL-terminated buffers
--      and clean dismissal via `HUD::_CLEAR_MESSAGE_REQUEST(7, id)`
--   2. `Prompt` (`scripts/lib/prompt_helpers.luau`) world & entity interaction prompts
--   3. `ListMenu` (`scripts/lib/list_menu_helpers.luau`) native vertical list menu
--      with dynamic row enable/disable state
--   4. `ViseHelpers` (`scripts/lib/vise_helpers.luau`) safe ped/vehicle/clock/
--      weather/time-scale/model_hash64 helpers
--   5. Deterministic unload & reset restoration (time scale, menu, prompts, hints)
--
-- Controls (live runtime):
--   F6  : Open / toggle the native Reference Showcase list menu
--   F7  : Place a world interaction prompt 1.8 m ahead of the player (or on car)
--   F8  : Show a live telemetry HUD hint box via VISE::_SHOW_HINT
--   F10 : Restore all modified states (time scale, menu, prompts, hint)

local Prompt = require("prompt_helpers")
local ListMenu = require("list_menu_helpers")
local ViseHelpers = require("vise_helpers")

local LOG_PREFIX = "v032_reference_showcase: "
local HUD_HINT_TYPE = 7
local SLOW_MO_SCALE = 0.35
local PROMPT_OFFSET_AHEAD = 1.8
local VEHICLE_PROMPT_OFFSET_Z = 1.1

local function log(message: string)
    vise.log(LOG_PREFIX .. message)
end

if not vise.native.available() then
    log("natives unavailable (offline host); standing by cleanly")
    return
end

type ActivePrompt = {
    id: number,
    label: string,
    presses: number,
}

local slow_motion_active = false
local last_hint_id: number = 0
local world_prompt: ActivePrompt? = nil
local last_in_vehicle = false
local vehicle_check_timer = 0.0

local function make_cstr_buffer(raw_text: string): buffer
    local clean = string.gsub(raw_text, "[%c\127]", " ")
    local b = buffer.create(#clean + 1)
    buffer.writestring(b, 0, clean)
    return b
end

local function clear_active_hint()
    if last_hint_id ~= 0 then
        pcall(vise.native.call, "HUD::_CLEAR_MESSAGE_REQUEST", "i32,i32->", HUD_HINT_TYPE, last_hint_id)
        last_hint_id = 0
    end
end

local function show_hint(title: string, body: string, duration_sec: number): boolean
    clear_active_hint()
    local clamped_sec = ViseHelpers.clamp(duration_sec, 0.0, 60.0)
    local title_buf = make_cstr_buffer(title)
    local body_buf = make_cstr_buffer(body)
    local ok, msg_id = pcall(
        vise.native.call,
        "VISE::_SHOW_HINT",
        "buf,buf,f32,u32,u32,u32,u32->i32",
        title_buf,
        body_buf,
        clamped_sec,
        0,
        0,
        0,
        0
    )
    if ok and type(msg_id) == "number" and msg_id ~= 0 then
        last_hint_id = msg_id
        return true
    end
    return false
end

local function show_live_telemetry_hint()
    local ped = ViseHelpers.player_ped()
    if ped == nil then
        log("player ped not ready for telemetry hint")
        return
    end

    local ok_pos, x, y, z = ViseHelpers.entity_coords(ped, true)
    local ok_hdg, hdg_rad = ViseHelpers.entity_heading(ped)
    local ok_clk, hour, minute = ViseHelpers.get_clock()
    local veh = ViseHelpers.current_vehicle(ped)

    local hdg_deg = if ok_hdg then (math.deg(hdg_rad) % 360.0) else 0.0
    local clock_str = if ok_clk then string.format("%02d:%02d", hour, minute) else "--:--"
    local pos_str = if ok_pos then string.format("%.1f, %.1f, %.1f", x, y, z) else "n/a"
    local mode_str = if veh ~= nil then "Vehicle" else "On Foot"
    local body = string.format(
        "%s | Pos (%s) | Hdg %.0f deg | Clock %s",
        mode_str,
        pos_str,
        hdg_deg,
        clock_str
    )

    if not show_hint("VISE v0.3.2 Telemetry", body, 5.0) then
        log(body)
    end
end

local function repair_and_wash_current_vehicle()
    local ped = ViseHelpers.player_ped()
    local veh = if ped ~= nil then ViseHelpers.current_vehicle(ped) else nil
    if veh == nil then
        show_hint("Vehicle Service", "Enter a vehicle to repair and wash it.", 3.5)
        return
    end

    local ok_fix = pcall(vise.native.call, "VEHICLE::SET_VEHICLE_FIXED", "h->", veh)
    -- GTA VI 1.0.2.1 dirt level uses normalized [0.0..1.0] scale.
    local ok_wash = pcall(vise.native.call, "VEHICLE::SET_VEHICLE_DIRT_LEVEL", "h,f32->", veh, 0.0)
    if ok_fix and ok_wash then
        show_hint("Vehicle Service", "Current vehicle repaired and washed.", 3.5)
    else
        log("vehicle repair/wash partially failed")
    end
end

local function toggle_slow_motion()
    local next_state = not slow_motion_active
    local target_scale = if next_state then SLOW_MO_SCALE else 1.0
    if ViseHelpers.set_time_scale(target_scale) then
        slow_motion_active = next_state
        local msg = if slow_motion_active
            then "Slow-motion enabled (0.35x)."
            else "Time scale restored to 1.0x."
        show_hint("Time Scale", msg, 3.5)
    else
        log("failed to update time scale")
    end
end

local function apply_golden_hour()
    local clk_ok = ViseHelpers.set_clock(18, 30, 0, false)
    local wth_ok = ViseHelpers.set_weather("extrasunny", 2.0)
    if clk_ok and wth_ok then
        show_hint("Environment Preset", "Golden Hour (18:30) and Extra Sunny applied.", 4.0)
    else
        log("failed to apply Golden Hour preset")
    end
end

local function clear_wanted()
    local ped = ViseHelpers.player_ped()
    if ped == nil then
        return
    end
    if ViseHelpers.clear_wanted_level(ped) then
        show_hint("Wanted Level", "Wanted level cleared.", 3.0)
    end
end

local function remove_world_prompt()
    if world_prompt ~= nil then
        Prompt.remove(world_prompt.id)
        world_prompt = nil
    end
end

local function place_context_prompt()
    local ped = ViseHelpers.player_ped()
    if ped == nil then
        return
    end

    remove_world_prompt()

    local veh = ViseHelpers.current_vehicle(ped)
    if veh ~= nil then
        local id, err = Prompt.on(veh, "INSPECT VEHICLE", 0.0, 0.0, VEHICLE_PROMPT_OFFSET_Z)
        if id ~= nil then
            world_prompt = { id = id, label = "VEHICLE", presses = 0 }
            show_hint("Interaction Prompt", "Attached prompt above your current vehicle.", 3.5)
        else
            log("could not attach vehicle prompt: " .. tostring(err))
        end
        return
    end

    local ok, x, y, z = pcall(
        vise.native.call,
        "ENTITY::GET_OFFSET_FROM_ENTITY_IN_WORLD_COORDS",
        "h,v3->v3",
        ped,
        0.0,
        PROMPT_OFFSET_AHEAD,
        0.0
    )
    if not ok or type(x) ~= "number" or type(y) ~= "number" or type(z) ~= "number" then
        return
    end

    local id, err = Prompt.at(x, y, z, "INSPECT WAYPOINT")
    if id ~= nil then
        world_prompt = { id = id, label = "WAYPOINT", presses = 0 }
        show_hint("Interaction Prompt", "Placed world prompt 1.8 m ahead of you.", 3.5)
    else
        log("could not place world prompt: " .. tostring(err))
    end
end

local function watch_prompt()
    local p = world_prompt
    if p == nil then
        return
    end
    if not Prompt.exists(p.id) then
        Prompt.remove(p.id)
        world_prompt = nil
        return
    end
    if Prompt.pressed(p.id) then
        p.presses += 1
        local updated = string.format("INSPECT %s (%d)", p.label, p.presses)
        Prompt.set_text(p.id, updated)
        show_hint("Prompt Triggered", string.format("%s interacted %d time(s).", p.label, p.presses), 3.0)
    end
end

local function cleanup_and_restore()
    if slow_motion_active then
        ViseHelpers.set_time_scale(1.0)
        slow_motion_active = false
    end
    if ListMenu.is_open() then
        ListMenu.close()
    end
    Prompt.remove_all()
    world_prompt = nil
    clear_active_hint()
    log("clean unload restoration complete")
end

local MENU_ROW_REPAIR = 4

local function open_showcase_menu()
    local ped = ViseHelpers.player_ped()
    local in_vehicle = (ped ~= nil) and (ViseHelpers.current_vehicle(ped) ~= nil)
    last_in_vehicle = in_vehicle

    local rows: { ListMenu.Row } = {
        "Golden Hour + Extra Sunny",
        "Toggle Slow-Motion (0.35x)",
        "Clear Wanted Level",
        { text = "Repair & Wash Vehicle", enabled = in_vehicle },
        "Place Context Prompt",
        "Show Telemetry Hint",
        "Restore All & Close",
    }

    local ok, err = ListMenu.open(rows, { highlight = ListMenu.highlighted(), stay_open = true })
    if not ok then
        log("could not open showcase menu: " .. tostring(err))
    end
end

local function handle_menu_pick(row: number)
    if row == 1 then
        apply_golden_hour()
    elseif row == 2 then
        toggle_slow_motion()
    elseif row == 3 then
        clear_wanted()
    elseif row == MENU_ROW_REPAIR then
        repair_and_wash_current_vehicle()
    elseif row == 5 then
        place_context_prompt()
    elseif row == 6 then
        show_live_telemetry_hint()
    elseif row == 7 then
        cleanup_and_restore()
    end
end

local on_unload = (vise :: any).on_unload
if type(on_unload) == "function" then
    on_unload(cleanup_and_restore)
end

log(
    string.format(
        "ready (F6=Menu, F7=Prompt, F8=Hint, F10=Restore | banshee=%s)",
        ViseHelpers.model_hash64("banshee")
    )
)

vise.on_tick(function(dt: number)
    local safe_dt = ViseHelpers.safe_dt(dt)

    local event, row = ListMenu.update()
    if event == "picked" and row ~= nil then
        handle_menu_pick(row)
    elseif event == "blocked" and row == MENU_ROW_REPAIR then
        show_hint("Vehicle Service", "Sit in a vehicle first to enable repair.", 3.0)
    end

    if ListMenu.is_open() then
        vehicle_check_timer += safe_dt
        if vehicle_check_timer >= 0.5 then
            vehicle_check_timer = 0.0
            local ped = ViseHelpers.player_ped()
            local in_vehicle = (ped ~= nil) and (ViseHelpers.current_vehicle(ped) ~= nil)
            if in_vehicle ~= last_in_vehicle then
                last_in_vehicle = in_vehicle
                ListMenu.set_enabled(MENU_ROW_REPAIR, in_vehicle)
            end
        end
    end

    if vise.input.just_pressed("F6") then
        if ListMenu.is_open() then
            ListMenu.close()
        else
            open_showcase_menu()
        end
    elseif vise.input.just_pressed("F7") then
        place_context_prompt()
    elseif vise.input.just_pressed("F8") then
        show_live_telemetry_hint()
    elseif vise.input.just_pressed("F10") then
        cleanup_and_restore()
    end

    watch_prompt()
end)
