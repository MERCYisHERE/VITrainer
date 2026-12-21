--!strict
-- GTA VI Discord Rich Presence Exporter & Live Config Menu for VISE (1.0.2.1)
-- Copyright (C) 2026 michaelpopi1
-- SPDX-License-Identifier: GPL-3.0-only
--
-- Writes live game telemetry + user display toggles atomically to:
--   <Larp/bin/scripts>/.data/discord_rpc.json
-- via VISE's built-in sandboxed `vise.storage` API (zero game files modified).
--
-- Pair with the companion `gta6_rpc.py` bridge (works with native/Flatpak
-- Equibop, Vesktop, and Discord on Linux & Windows).
--
-- In-game configuration:
--   * Open VISE's overlay menu (`vise.ui.on_menu`) for live checkboxes & preview
--   * Or open `vise-menu` -> Extensions -> "Discord Rich Presence"
--
-- Threading contract:
--   * All `vise.native.*` and `vise.gameui.*` calls happen ONLY in `vise.on_tick`.
--   * UI callbacks only read cached state and flip local flags.

local ViseHelpers = require("vise_helpers")
local VehicleHelpers = require("vehicle_helpers")
local MenuBridge = require("menu_bridge")

-- Binary-verified GTA VI 1.0.2.1 protagonist persCharHash constants (joaat32)
local PERSCHAR_JASON = 0x072B3FF4
local PERSCHAR_LUCIA = 0xD058819F

local POLL_INTERVAL_S = 2.0
local HEARTBEAT_INTERVAL_S = 6.0

-- Binary-verified 1.0.2.1 Leonida region anchors (sourced from VISE's leonida_tour.luau)
type RegionAnchor = {
    name: string,
    region: string,
    x: number,
    y: number,
    radius: number,
}

local REGION_ANCHORS: { RegionAnchor } = {
    { name = "Ocean Beach", region = "Ocean Beach", x = 1650.0, y = 750.0, radius = 1050.0 },
    { name = "Washington Beach", region = "Washington Beach", x = 1250.0, y = 2350.0, radius = 1050.0 },
    { name = "Vice Beach", region = "Vice Beach", x = 123.0, y = -1632.0, radius = 1500.0 },
    { name = "Downtown Vice City", region = "Downtown Vice City", x = -500.0, y = -500.0, radius = 1200.0 },
    { name = "Vice City Coast", region = "Vice City", x = -1102.0, y = 790.0, radius = 1650.0 },
    { name = "East Vice City", region = "Vice City", x = -488.0, y = 1450.0, radius = 1500.0 },
    { name = "Waning Sands", region = "Waning Sands", x = 100.0, y = 3950.0, radius = 1150.0 },
    { name = "Ambrosia", region = "Ambrosia", x = -2700.0, y = 4050.0, radius = 1450.0 },
    { name = "Hamlet", region = "Hamlet", x = -2650.0, y = -3350.0, radius = 1100.0 },
    { name = "Watson Bay", region = "Watson Bay", x = -4950.0, y = -3400.0, radius = 1200.0 },
    { name = "Vice Keys", region = "Vice Keys", x = -2450.0, y = -5950.0, radius = 1300.0 },
    { name = "Vice Keys East", region = "Vice Keys", x = -1050.0, y = -5700.0, radius = 1250.0 },
    { name = "Vice Keys West", region = "Vice Keys", x = -5700.0, y = -6600.0, radius = 1650.0 },
    { name = "South Coast", region = "South Coast", x = -3067.0, y = -3686.0, radius = 1800.0 },
    { name = "Grassrivers", region = "Grassrivers", x = -4495.0, y = -1800.0, radius = 2400.0 },
    { name = "Port Gellhorn", region = "Port Gellhorn", x = -6374.0, y = 3600.0, radius = 2400.0 },
    { name = "Mount Kalaga", region = "Mount Kalaga", x = -2868.0, y = 6300.0, radius = 3200.0 },
}

-- Binary-verified GTA VI 1.0.2.1 radio stations (JOAAT32 hash + wheel index)
local RADIO_STATION_BY_HASH: { [number]: string } = {
    [0xF3992334] = "AfroBank FM",
    [0xF2082835] = "Back Country Radio",
    [0x5869FB39] = "The Chamber 106.6",
    [0xE3D4F136] = "Circoloco Records Radio",
    [0xA9A65866] = "Cocoteo FM",
    [0xCBC02B72] = "Dirty South Classics",
    [0x6C585BEC] = "Emotion 98.3",
    [0x89290E4E] = "Flash FM",
    [0xBD3EE99F] = "Gloriana Blues Radio",
    [0xBD4F1E73] = "Honey FM",
    [0xEF31C3E4] = "Kaleidoscope FM",
    [0x1E46DD6F] = "Radio La Ola",
    [0x0D1D1DEF] = "Leonida Jazz Radio",
    [0xFD094486] = "Thrillbilly Mud Club Radio",
    [0x2D31AB60] = "Radio On-U",
    [0xCBECB4F9] = "Stockyard FM",
    [0x52D5C2C4] = "Symphony FM",
    [0x914C61B6] = "The Vault",
    [0xCBCA9AA8] = "The Wipe",
    [0xA7E557A1] = "VCRR",
    [0xF7AA5DA0] = "Vice City FM",
    [0xC93A6878] = "V-Rock",
    [0x8AA15692] = "WKTT",
    [0xACBC6409] = "Worldwide FM",
    [0x48548C26] = "Media Player",
}

local RADIO_STATION_BY_INDEX: { [number]: string } = {
    [0] = "AfroBank FM",
    [1] = "Back Country Radio",
    [2] = "The Chamber 106.6",
    [3] = "Circoloco Records Radio",
    [4] = "Cocoteo FM",
    [5] = "Dirty South Classics",
    [6] = "Emotion 98.3",
    [7] = "Flash FM",
    [8] = "Gloriana Blues Radio",
    [9] = "Honey FM",
    [10] = "Kaleidoscope FM",
    [11] = "Radio La Ola",
    [12] = "Leonida Jazz Radio",
    [13] = "Thrillbilly Mud Club Radio",
    [14] = "Radio On-U",
    [15] = "Stockyard FM",
    [16] = "Symphony FM",
    [17] = "The Vault",
    [18] = "The Wipe",
    [19] = "VCRR",
    [20] = "Vice City FM",
    [21] = "V-Rock",
    [22] = "WKTT",
    [23] = "Worldwide FM",
}

-- Verified GTA VI 1.0.2.1 interactive scenario hashes (ragetools/vi-data scenarios.json)
-- Covers gym exercises, backyard bench press/weights, yoga, meditation, fishing, golf, and watching TV
-- NOTE: Only triggers when the player ped is actively using the scenario (never from walking past props).
local SCENARIO_ACTIVITY_BY_HASH: { [number]: string } = {
    -- worldevents_gym interactive exercises
    [0x80FC0E31] = "Working Out",
    [0xD77C16E4] = "Working Out",
    [0xA3C2DB8B] = "Working Out",
    [0x0F6B742E] = "Working Out",
    [0x01273D3F] = "Working Out",
    -- Bench press, weights, pull-up bars, squat rack, treadmill, exercise bike, calisthenics
    [0x5536868D] = "Working Out", -- prop_benchpress_lift
    [0x81BDCA66] = "Working Out", -- buddy_prop_benchpress_lift
    [0x39A613EC] = "Working Out", -- prop_workoutbench_flat_dumbbellfly
    [0x895F59EF] = "Working Out", -- prop_workoutbench_flat_dumbbellpress
    [0xAAD69EFE] = "Working Out", -- prop_squatrack_squats
    [0x6CD56DAA] = "Working Out", -- buddy_prop_squatrack_squats
    [0x924F0761] = "Working Out", -- prop_pullupbar_pullup_205cm
    [0x8EC5546E] = "Working Out", -- prop_pullupbar_pullup_240cm
    [0x6E9FDFF8] = "Working Out", -- buddy_prop_pullupbar_pullup
    [0x77B9218D] = "Working Out", -- prop_treadmill
    [0x77702E02] = "Working Out", -- buddy_prop_treadmill
    [0xE8E1BA72] = "Working Out", -- prop_exercisebike
    [0x6327F410] = "Working Out", -- buddy_prop_exercisebike
    [0xCE5D1B62] = "Working Out", -- sit_bench_curls_rightarm
    [0xAE721438] = "Working Out", -- sit_bench_curls_leftarm
    [0x1C1FF1BA] = "Working Out", -- stand_curls_botharmsalternating
    [0xF468EA13] = "Working Out", -- stand_barbell_bicepcurls
    [0x66013227] = "Working Out", -- stand_dumbbell_frontraises
    [0xF923C1BB] = "Working Out", -- stand_barbell_deadlift
    [0x21DB11A2] = "Working Out", -- stand_dumbbell_shrug
    [0x72CD03E6] = "Working Out", -- stand_squats
    [0x3C488CD6] = "Working Out", -- kneel_pushups_ground
    [0x30CF8238] = "Working Out", -- lying_ground_situps
    -- Yoga, meditation & fishing scenarios
    [0xEF7C9ECA] = "Doing Yoga",  -- sit_ground_yoga
    [0x49A7A885] = "Meditating",  -- sit_ground_meditate
    [0x9BD450A8] = "Fishing",     -- stand_fishing
    [0x48B57901] = "Fishing",     -- sit_armchair_fishing
    [0x34F5D032] = "Fishing",     -- sit_ledge_fishing
    [0xF37E3366] = "Playing Basketball", -- stand_basketball_hold
    [0xF9BC476C] = "Playing Golf",       -- stand_golf_scorecard
    [0xD74B1EF9] = "Playing Golf",       -- stand_golf_longiron
    [0xC7D108B4] = "Playing Golf",       -- stand_golf_shortiron
    [0x15D77D4C] = "Playing Golf",       -- stand_golf_driver
    -- Watching TV (only triggers when actually seated in a watch-TV scenario)
    [0xA16BAC02] = "Watching TV",        -- sit_sofa_middle_watchtv
    [0x2ED39A75] = "Watching TV",        -- sit_sofa_rightside_watchtv
    [0x5932996B] = "Watching TV",        -- sit_bed_watchtv
    [0x40AE8C07] = "Watching TV",        -- DPS_sit_sofa_watchtv
    [0x3265F0F6] = "Watching TV",        -- DPS_sit_sofa_rightside_watchtv
    [0xC5F1A2A9] = "Watching TV",        -- DPS_sit_bed_watchtv
    [0x988BA86E] = "Watching TV",        -- tyrone_lite_sit_sofa_rightside_watchtv
}

-- Verified GTA VI 1.0.2.1 sports weapon & carried prop hashes (ragetools/vi-data weapons.json & items.json)
local SPORTS_WEAPON_BY_HASH: { [number]: string } = {
    [0x2CB4FDBE] = "Playing Basketball", -- WEAPON_SPORTS_BASKETBALL
    [0x665A20B5] = "Playing Basketball", -- prop_am_basketball_01a (item id)
    [0xF71EAF88] = "Fishing",            -- WEAPON_SPORTS_FISHINGROD
    [0x0B7318B4] = "Playing Golf",       -- WEAPON_SPORTS_GOLFCLUB
    [0x359273AB] = "Playing Tennis",     -- WEAPON_SPORTS_TENNIS_RACKET
    [0xD5AC2328] = "Playing Volleyball", -- WEAPON_SPORTS_VOLLEYBALL
    [0x056AB8BD] = "Playing Football",   -- WEAPON_SPORTS_AMERICAN_FOOTBALL
    [0x19B78236] = "Playing Frisbee",    -- WEAPON_SPORTS_FLYING_DISC
}

local CARRIED_SPORT_MODEL_BY_HASH: { [string]: string } = {
    [string.upper(vise.mm3_64("prop_am_basketball_01a"))] = "Playing Basketball", -- prop_am_basketball_01a
    [string.upper(vise.mm3_64("w_sports_basketball_01"))] = "Playing Basketball", -- w_sports_basketball_01
    [string.upper(vise.mm3_64("w_sports_fishingrod_01"))] = "Fishing",            -- w_sports_fishingrod_01
    [string.upper(vise.mm3_64("w_me_golf_driver_01"))] = "Playing Golf",          -- w_me_golf_driver_01
    [string.upper(vise.mm3_64("prop_am_tennis_racket_01a"))] = "Playing Tennis",  -- prop_am_tennis_racket_01a
    [string.upper(vise.mm3_64("prop_am_volleyball_01a"))] = "Playing Volleyball", -- prop_am_volleyball_01a
    [string.upper(vise.mm3_64("w_sports_football_02"))] = "Playing Football",     -- w_sports_football_02
    [string.upper(vise.mm3_64("prop_am_flying_disc_01a"))] = "Playing Frisbee",   -- prop_am_flying_disc_01a
}

-- Verified GTA VI 1.0.2.1 playable minigame/arcade character ped models (64-bit mm3_64)
local MINIGAME_PED_MODEL_BY_HASH: { [string]: string } = {
    ["0X7FF67E392D62AF11"] = "Playing Tenebrae Lux (JoySystem)", -- vise-validate: model-hash
}

-- ---------------------------------------------------------------------------
-- 1. Persistent user configuration (stored in .data/discord_rpc.json)
-- ---------------------------------------------------------------------------

local function load_bool(key: string, fallback: boolean): boolean
    local v = vise.storage.get(key)
    if type(v) == "boolean" then
        return v
    end
    return fallback
end

local function load_icon_option(): number
    local v = vise.storage.get("cfg_icon_option")
    if type(v) == "number" then
        local n = math.floor(v)
        if n >= 1 and n <= 5 then
            return n
        end
    end
    return 1
end

local cfg = {
    enabled = load_bool("cfg_enabled", true),
    show_mission = load_bool("cfg_show_mission", true),
    show_progress = load_bool("cfg_show_progress", false),
    show_location = load_bool("cfg_show_location", true),
    show_precise_location = load_bool("cfg_show_precise_location", true),
    show_character = load_bool("cfg_show_character", false),
    show_character_icon = load_bool("cfg_show_character_icon", true),
    icon_option = load_icon_option(),
    show_runner_logo = load_bool("cfg_show_runner_logo", false),
    show_activity = load_bool("cfg_show_activity", true),
    show_vehicle = load_bool("cfg_show_vehicle", true),
    show_menu_state = load_bool("cfg_show_menu_state", true),
    show_button_1 = load_bool("cfg_show_button_1", true),
    show_button_2 = load_bool("cfg_show_button_2", false),
    button_2_use_runner = load_bool("cfg_button_2_use_runner", true),
    show_wanted = load_bool("cfg_show_wanted", true),
    show_radio = load_bool("cfg_show_radio", true),
    radio_listening_mode = load_bool("cfg_radio_listening_mode", true),
    radio_station_icon = load_bool("cfg_radio_station_icon", true),
    show_clock = load_bool("cfg_show_clock", false),
    use_12h_clock = load_bool("cfg_use_12h_clock", true),
    show_weather = load_bool("cfg_show_weather", false),
    show_speed = load_bool("cfg_show_speed", false),
    show_elapsed = load_bool("cfg_show_elapsed", true),
    use_mph = load_bool("cfg_use_mph", true),
    check_updates = load_bool("cfg_check_updates", false),
}

local PRESET_FIELDS: { string } = {
    "show_mission",
    "show_progress",
    "show_location",
    "show_precise_location",
    "show_character",
    "show_character_icon",
    "icon_option",
    "show_runner_logo",
    "show_activity",
    "show_vehicle",
    "show_menu_state",
    "show_button_1",
    "show_button_2",
    "button_2_use_runner",
    "show_wanted",
    "show_radio",
    "radio_listening_mode",
    "radio_station_icon",
    "show_clock",
    "use_12h_clock",
    "show_weather",
    "show_speed",
    "show_elapsed",
    "use_mph",
}

local SETTINGS_PRESETS: { [string]: { [string]: any } } = {
    default = {
        show_mission = true,
        show_progress = false,
        show_location = true,
        show_precise_location = true,
        show_character = false,
        show_character_icon = true,
        icon_option = 1,
        show_runner_logo = false,
        show_activity = true,
        show_vehicle = true,
        show_menu_state = true,
        show_button_1 = true,
        show_button_2 = false,
        button_2_use_runner = true,
        show_wanted = true,
        show_radio = true,
        radio_listening_mode = true,
        radio_station_icon = true,
        show_clock = false,
        use_12h_clock = true,
        show_weather = false,
        show_speed = false,
        show_elapsed = true,
        use_mph = true,
    },
    minimal = {
        show_mission = false,
        show_progress = false,
        show_location = true,
        show_precise_location = false,
        show_character = false,
        show_character_icon = false,
        icon_option = 1,
        show_runner_logo = false,
        show_activity = true,
        show_vehicle = false,
        show_menu_state = true,
        show_button_1 = false,
        show_button_2 = false,
        button_2_use_runner = true,
        show_wanted = false,
        show_radio = false,
        radio_listening_mode = false,
        radio_station_icon = false,
        show_clock = false,
        use_12h_clock = true,
        show_weather = false,
        show_speed = false,
        show_elapsed = true,
        use_mph = true,
    },
    max = {
        show_mission = true,
        show_progress = true,
        show_location = true,
        show_precise_location = true,
        show_character = true,
        show_character_icon = true,
        icon_option = 5,
        show_runner_logo = false,
        show_activity = true,
        show_vehicle = true,
        show_menu_state = true,
        show_button_1 = true,
        show_button_2 = true,
        button_2_use_runner = true,
        show_wanted = true,
        show_radio = true,
        radio_listening_mode = true,
        radio_station_icon = true,
        show_clock = true,
        use_12h_clock = true,
        show_weather = true,
        show_speed = true,
        show_elapsed = true,
        use_mph = true,
    },
    streamer = {
        show_mission = false,
        show_progress = false,
        show_location = true,
        show_precise_location = false,
        show_character = false,
        show_character_icon = true,
        icon_option = 1,
        show_runner_logo = false,
        show_activity = true,
        show_vehicle = true,
        show_menu_state = true,
        show_button_1 = true,
        show_button_2 = false,
        button_2_use_runner = true,
        show_wanted = true,
        show_radio = false,
        radio_listening_mode = false,
        radio_station_icon = false,
        show_clock = false,
        use_12h_clock = true,
        show_weather = false,
        show_speed = false,
        show_elapsed = true,
        use_mph = true,
    },
}

local PRESET_ORDER: { { id: string, label: string } } = {
    { id = "default", label = "Default" },
    { id = "minimal", label = "Minimal" },
    { id = "max", label = "Max" },
    { id = "streamer", label = "Streamer" },
}

local reset_confirm_s = 0.0
local pending_save_cfg = false

local function snapshot_cfg(): { [string]: any }
    local snap: { [string]: any } = {}
    for i = 1, #PRESET_FIELDS do
        local f = PRESET_FIELDS[i]
        snap[f] = (cfg :: any)[f]
    end
    return snap
end

local active_preset: string = (function()
    local v = vise.storage.get("cfg_active_preset")
    if v == "minimal" or v == "max" or v == "streamer" or v == "default" then
        return v
    end
    return "default"
end)()

-- Stores the user's editable Default settings so switching to Minimal/Max/Streamer never overwrites them
local user_default_cfg: { [string]: any } = (function()
    local v = vise.storage.get("cfg_user_default")
    if type(v) ~= "table" then
        v = vise.storage.get("cfg_custom_preset")
    end
    if type(v) == "table" then
        local out = snapshot_cfg()
        for i = 1, #PRESET_FIELDS do
            local f = PRESET_FIELDS[i]
            local sv = (v :: any)[f]
            if sv ~= nil then
                out[f] = sv
            end
        end
        return out
    end
    return snapshot_cfg()
end)()

local function apply_settings_preset(id: string)
    if active_preset == "default" and id ~= "default" then
        user_default_cfg = snapshot_cfg()
    end
    local src = if id == "default" then user_default_cfg else SETTINGS_PRESETS[id]
    if src == nil then
        return
    end
    for i = 1, #PRESET_FIELDS do
        local f = PRESET_FIELDS[i]
        local val = src[f]
        if val ~= nil then
            (cfg :: any)[f] = val
        end
    end
    active_preset = id
    reset_confirm_s = 0.0
    pending_save_cfg = true
end

local function restore_factory_defaults()
    local factory = SETTINGS_PRESETS.default
    for i = 1, #PRESET_FIELDS do
        local f = PRESET_FIELDS[i]
        local val = factory[f]
        if val ~= nil then
            (cfg :: any)[f] = val
        end
    end
    user_default_cfg = snapshot_cfg()
    active_preset = "default"
    reset_confirm_s = 0.0
    pending_save_cfg = true
end

local function on_manual_cfg_change()
    if active_preset ~= "default" then
        return
    end
    user_default_cfg = snapshot_cfg()
    pending_save_cfg = true
end

local function active_preset_label(): string
    for i = 1, #PRESET_ORDER do
        if PRESET_ORDER[i].id == active_preset then
            return PRESET_ORDER[i].label
        end
    end
    return "Default"
end

local function persist_config()
    vise.storage.set("cfg_active_preset", active_preset)
    vise.storage.set("cfg_user_default", user_default_cfg)
    vise.storage.set("cfg_enabled", cfg.enabled)
    vise.storage.set("cfg_show_mission", cfg.show_mission)
    vise.storage.set("cfg_show_progress", cfg.show_progress)
    vise.storage.set("cfg_show_location", cfg.show_location)
    vise.storage.set("cfg_show_precise_location", cfg.show_precise_location)
    vise.storage.set("cfg_show_character", cfg.show_character)
    vise.storage.set("cfg_show_character_icon", cfg.show_character_icon)
    vise.storage.set("cfg_icon_option", cfg.icon_option)
    vise.storage.set("cfg_show_runner_logo", cfg.show_runner_logo)
    vise.storage.set("cfg_show_activity", cfg.show_activity)
    vise.storage.set("cfg_show_vehicle", cfg.show_vehicle)
    vise.storage.set("cfg_show_menu_state", cfg.show_menu_state)
    vise.storage.set("cfg_show_button_1", cfg.show_button_1)
    vise.storage.set("cfg_show_button_2", cfg.show_button_2)
    vise.storage.set("cfg_button_2_use_runner", cfg.button_2_use_runner)
    vise.storage.set("cfg_show_wanted", cfg.show_wanted)
    vise.storage.set("cfg_show_radio", cfg.show_radio)
    vise.storage.set("cfg_radio_listening_mode", cfg.radio_listening_mode)
    vise.storage.set("cfg_radio_station_icon", cfg.radio_station_icon)
    vise.storage.set("cfg_show_clock", cfg.show_clock)
    vise.storage.set("cfg_use_12h_clock", cfg.use_12h_clock)
    vise.storage.set("cfg_show_weather", cfg.show_weather)
    vise.storage.set("cfg_show_speed", cfg.show_speed)
    vise.storage.set("cfg_show_elapsed", cfg.show_elapsed)
    vise.storage.set("cfg_use_mph", cfg.use_mph)
    vise.storage.set("cfg_check_updates", cfg.check_updates)
end

-- ---------------------------------------------------------------------------
-- 2. Live telemetry cache (pure data; safe to read in UI render callbacks)
-- ---------------------------------------------------------------------------

local live = {
    active = true,
    online = false,
    protagonist = "Unknown",
    together = false,
    together_in_vehicle = false,
    in_mission = false,
    in_vehicle = false,
    vehicle_model = "",
    paused = false,
    loading = false,
    initial_loading = false,
    phone_open = false,
    on_call = false,
    switching_char = false,
    wasted = false,
    busted = false,
    in_shootout = false,
    in_melee = false,
    minigame = "",
    weather_hash = 0,
    radio_station = "",
    radio_hash = 0,
    radio_track_hash = 0,
    radio_song_text_hash = 0,
    radio_track_time = 0.0,
    radio_track_duration = 0.0,
    activity = "Exploring",
    region = "Leonida",
    landmark = "Leonida",
    x = 0.0,
    y = 0.0,
    z = 0.0,
    wanted_level = 0,
    clock_h = 0,
    clock_m = 0,
    speed_mph = 0,
    speed_kph = 0,
    seq = 0,
    uptime_s = 0,
}

local poll_accum_s = POLL_INTERVAL_S
local heartbeat_accum_s = 0.0
local shoot_check_accum_s = 0.0
local shootout_timer_s = 0.0
local basketball_timer_s = 0.0
local cached_ped: any = nil
local uptime_s = 0.0
local last_signature = ""

-- Demo presets for taking screenshots / testing RPC states (0 = real live game; never persisted)
type DemoPreset = {
    label: string,
    short: string,
    protagonist: string,
    together: boolean,
    in_mission: boolean,
    paused: boolean,
    loading: boolean,
    in_vehicle: boolean,
    vehicle_model: string?,
    phone_open: boolean?,
    on_call: boolean?,
    wasted: boolean?,
    busted: boolean?,
    in_shootout: boolean?,
    minigame: string?,
    weather_hash: number?,
    radio_station: string?,
    radio_track_hash: number?,
    radio_track_time: number?,
    radio_track_duration: number?,
    activity: string,
    region: string,
    x: number,
    y: number,
    z: number,
    wanted_level: number,
    clock_h: number?,
    clock_m: number?,
    speed_mph: number,
    speed_kph: number,
    icon_option: number?,
    hide_buttons: boolean?,
    show_runner_logo: boolean?,
    show_button_2: boolean?,
    show_character: boolean?,
    show_progress: boolean?,
    show_clock: boolean?,
    show_weather: boolean?,
    show_speed: boolean?,
    show_radio: boolean?,
    listening_mode: boolean?,
    radio_station_icon: boolean?,
}

local DEMO_PRESETS: { DemoPreset } = {
    {
        label = "Jason • Safehouse + Progress % (Full Logo)",
        short = "Jason",
        protagonist = "Jason",
        together = false,
        in_mission = false,
        paused = false,
        loading = false,
        in_vehicle = false,
        activity = "On Foot",
        region = "Vice Keys",
        x = -2351.7,
        y = -5527.5,
        z = 7.0,
        wanted_level = 0,
        clock_h = 14,
        clock_m = 20,
        speed_mph = 0,
        speed_kph = 0,
        icon_option = 1,
        show_progress = true,
    },
    {
        label = "Lucia • Banshee Chase (VI Logo, No Buttons)",
        short = "Lucia",
        protagonist = "Lucia",
        together = false,
        in_mission = false,
        paused = false,
        loading = false,
        in_vehicle = true,
        vehicle_model = string.upper(vise.mm3_64("banshee")),
        radio_station = "Flash FM",
        activity = "Driving",
        region = "Vice City",
        x = -488.0,
        y = 1252.0,
        z = 6.5,
        wanted_level = 3,
        clock_h = 22,
        clock_m = 45,
        speed_mph = 88,
        speed_kph = 142,
        icon_option = 2,
        hide_buttons = true,
        show_speed = true,
        show_radio = true,
    },
    {
        label = "Jason & Lucia • Mission + Char Text (Cover Art)",
        short = "Duo",
        protagonist = "Jason",
        together = true,
        in_mission = true,
        paused = false,
        loading = false,
        in_vehicle = true,
        vehicle_model = string.upper(vise.mm3_64("tulip")),
        activity = "Driving",
        region = "South Coast",
        x = -3066.5,
        y = -3686.2,
        z = 3.0,
        wanted_level = 0,
        clock_h = 21,
        clock_m = 15,
        speed_mph = 58,
        speed_kph = 93,
        icon_option = 3,
        show_character = true,
        show_progress = true,
        show_clock = true,
    },
    {
        label = "Shootout • Port Gellhorn (LarpCity Logo + 2 Btns)",
        short = "Larp",
        protagonist = "Jason",
        together = false,
        in_mission = false,
        paused = false,
        loading = false,
        in_vehicle = false,
        in_shootout = true,
        activity = "On Foot",
        region = "Port Gellhorn",
        x = -6374.0,
        y = 3600.0,
        z = 12.0,
        wanted_level = 4,
        clock_h = 23,
        clock_m = 40,
        speed_mph = 0,
        speed_kph = 0,
        icon_option = 1,
        show_runner_logo = true,
        show_button_2 = true,
    },
    {
        label = "Boating • Airboat 09 (Leonida Keys Postcard)",
        short = "Keys",
        protagonist = "Jason",
        together = false,
        in_mission = false,
        paused = false,
        loading = false,
        in_vehicle = true,
        vehicle_model = string.upper(vise.mm3_64("airgator")),
        radio_station = "Vice City FM",
        activity = "Boating",
        region = "Vice Keys",
        x = -2450.0,
        y = -5950.0,
        z = 1.0,
        wanted_level = 0,
        clock_h = 17,
        clock_m = 30,
        speed_mph = 34,
        speed_kph = 55,
        icon_option = 5,
        show_clock = true,
        show_radio = true,
    },
    {
        label = "Radio • Listening Mode (Flash FM Logo)",
        short = "Radio",
        protagonist = "Lucia",
        together = false,
        in_mission = false,
        paused = false,
        loading = false,
        in_vehicle = true,
        vehicle_model = string.upper(vise.mm3_64("banshee")),
        radio_station = "Flash FM",
        radio_track_hash = 0xBC358BC2,
        radio_track_time = 48.0,
        radio_track_duration = 190.5,
        activity = "Driving",
        region = "Vice City",
        x = -488.0,
        y = 1252.0,
        z = 6.5,
        wanted_level = 0,
        clock_h = 19,
        clock_m = 20,
        speed_mph = 45,
        speed_kph = 72,
        icon_option = 5,
        listening_mode = true,
        radio_station_icon = true,
    },
    {
        label = "Basketball • Jason's House (Mono VI, No Buttons)",
        short = "Hoops",
        protagonist = "Jason",
        together = false,
        in_mission = false,
        paused = false,
        loading = false,
        in_vehicle = false,
        minigame = "Playing Basketball",
        weather_hash = 0x065B91AE,
        activity = "On Foot",
        region = "Vice Keys",
        x = -2351.7,
        y = -5527.5,
        z = 7.0,
        wanted_level = 0,
        clock_h = 16,
        clock_m = 15,
        speed_mph = 0,
        speed_kph = 0,
        icon_option = 4,
        hide_buttons = true,
        show_weather = true,
    },
    {
        label = "Wasted • Ambrosia (Postcard + 4 Stars)",
        short = "Wasted",
        protagonist = "Lucia",
        together = false,
        in_mission = false,
        paused = false,
        loading = false,
        in_vehicle = false,
        wasted = true,
        activity = "On Foot",
        region = "Ambrosia",
        x = -2700.0,
        y = 4050.0,
        z = 18.0,
        wanted_level = 4,
        clock_h = 2,
        clock_m = 10,
        speed_mph = 0,
        speed_kph = 0,
        icon_option = 5,
        show_character = true,
        show_clock = true,
    },
    {
        label = "JoySystem • Tenebrae Lux (Cover Art)",
        short = "Joy",
        protagonist = "Jason",
        together = false,
        in_mission = false,
        paused = false,
        loading = false,
        in_vehicle = false,
        minigame = "Playing Tenebrae Lux (JoySystem)",
        activity = "On Foot",
        region = "Vice Keys",
        x = -2351.7,
        y = -5527.5,
        z = 7.0,
        wanted_level = 0,
        clock_h = 20,
        clock_m = 30,
        speed_mph = 0,
        speed_kph = 0,
        icon_option = 3,
    },
    {
        label = "Playing Pool • Vice City (Postcard + Storm)",
        short = "Pool",
        protagonist = "Lucia",
        together = true,
        in_mission = false,
        paused = false,
        loading = false,
        in_vehicle = false,
        minigame = "Playing Pool",
        weather_hash = 0x7C1C4A13,
        activity = "On Foot",
        region = "Vice City",
        x = -500.0,
        y = -500.0,
        z = 6.5,
        wanted_level = 0,
        clock_h = 23,
        clock_m = 15,
        speed_mph = 0,
        speed_kph = 0,
        icon_option = 5,
        show_clock = true,
        show_weather = true,
    },
    {
        label = "Phone Call • Port Gellhorn (Full Logo)",
        short = "Phone",
        protagonist = "Lucia",
        together = false,
        in_mission = false,
        paused = false,
        loading = false,
        in_vehicle = false,
        on_call = true,
        activity = "On Foot",
        region = "Port Gellhorn",
        x = -6374.0,
        y = 3600.0,
        z = 12.0,
        wanted_level = 0,
        clock_h = 11,
        clock_m = 5,
        speed_mph = 0,
        speed_kph = 0,
        icon_option = 1,
        show_character = true,
    },
}

local demo_preset_index = 0 -- 0 = Live Game
local demo_icon_override: number? = nil
local demo_radio_icon_override: boolean? = nil

local function current_view()
    if demo_preset_index >= 1 and demo_preset_index <= #DEMO_PRESETS then
        local d = DEMO_PRESETS[demo_preset_index]
        return {
            active = live.active,
            demo = true,
            online = true,
            protagonist = d.protagonist,
            together = d.together,
            together_in_vehicle = d.together and d.in_vehicle,
            in_mission = d.in_mission,
            in_vehicle = d.in_vehicle,
            vehicle_model = d.vehicle_model or "",
            paused = d.paused,
            loading = d.loading,
            initial_loading = false,
            phone_open = d.phone_open == true,
            on_call = d.on_call == true,
            switching_char = false,
            wasted = d.wasted == true,
            busted = d.busted == true,
            in_shootout = d.in_shootout == true,
            in_melee = false,
            minigame = d.minigame or "",
            weather_hash = d.weather_hash or 0,
            radio_station = d.radio_station or "",
            radio_hash = 0,
            radio_track_hash = d.radio_track_hash or 0,
            radio_song_text_hash = 0,
            radio_track_time = d.radio_track_time or 0.0,
            radio_track_duration = d.radio_track_duration or 0.0,
            demo_show_runner_logo = d.show_runner_logo == true,
            demo_show_button_2 = d.show_button_2 == true,
            demo_show_character = d.show_character == true,
            demo_show_progress = d.show_progress == true,
            demo_show_clock = d.show_clock == true,
            demo_show_weather = d.show_weather == true,
            demo_show_speed = d.show_speed == true,
            demo_show_radio = d.show_radio == true,
            demo_listening_mode = d.listening_mode == true,
            activity = d.activity,
            region = d.region,
            landmark = d.region,
            x = d.x,
            y = d.y,
            z = d.z,
            wanted_level = d.wanted_level,
            clock_h = d.clock_h or 18,
            clock_m = d.clock_m or 45,
            speed_mph = d.speed_mph,
            speed_kph = d.speed_kph,
        }
    end
    return live
end

-- ---------------------------------------------------------------------------
-- 3. Pure helpers (zero native calls)
-- ---------------------------------------------------------------------------

local function resolve_protagonist(char_hash: number): string
    if char_hash == PERSCHAR_JASON then
        return "Jason"
    elseif char_hash == PERSCHAR_LUCIA then
        return "Lucia"
    end
    return "Unknown"
end

local function resolve_region(x: number, y: number, z: number): (string, string)
    -- Southern open waters below the Vice Keys island chain
    if y < -7350.0 or (x > -3900.0 and y < -6950.0) then
        return "Leonida Straits", "Leonida Straits"
    end

    local best_dist = math.huge
    local best_anchor: RegionAnchor? = nil
    for i = 1, #REGION_ANCHORS do
        local a = REGION_ANCHORS[i]
        local dx = x - a.x
        local dy = y - a.y
        local dist = math.sqrt(dx * dx + dy * dy)
        if dist <= a.radius and dist < best_dist then
            best_dist = dist
            best_anchor = a
        end
    end

    if best_anchor ~= nil then
        return best_anchor.region, best_anchor.name
    end

    -- Coarse geographic fallback across Leonida bounds
    if y < -6900.0 then
        return "Leonida Straits", "Leonida Straits"
    elseif y < -4600.0 then
        return "Vice Keys", "Vice Keys"
    elseif y > 4200.0 then
        return "Northern Leonida", "Northern Leonida"
    elseif x < -4200.0 and y > 1200.0 then
        return "Port Gellhorn", "Port Gellhorn"
    elseif x < -3500.0 and y <= 1200.0 then
        return "Grassrivers", "Grassrivers"
    elseif x > -1800.0 and y > -2400.0 and y < 2200.0 then
        return "Vice City", "Vice City"
    elseif z > 220.0 then
        return "Skies of Leonida", "Skies of Leonida"
    end
    return "Leonida", "Leonida"
end

local function format_clock(h: number, m: number, use_12h: boolean): string
    local hh = math.floor(h) % 24
    local mm = math.floor(m) % 60
    if use_12h then
        local ampm = if hh < 12 then "AM" else "PM"
        local h12 = hh % 12
        if h12 == 0 then
            h12 = 12
        end
        return string.format("%d:%02d %s", h12, mm, ampm)
    end
    return string.format("%02d:%02d", hh, mm)
end

local function format_preview(): (string, string)
    if not cfg.enabled then
        return "(RPC Paused)", "Disabled in VISE menu"
    end

    local v = current_view()
    local eff_character = cfg.show_character or ((v :: any).demo_show_character == true)
    local eff_clock = cfg.show_clock or ((v :: any).demo_show_clock == true)
    local eff_weather = cfg.show_weather or ((v :: any).demo_show_weather == true)
    local eff_speed = cfg.show_speed or ((v :: any).demo_show_speed == true)
    local eff_radio = cfg.show_radio or ((v :: any).demo_show_radio == true)
    local eff_listening = cfg.radio_listening_mode or ((v :: any).demo_listening_mode == true)
    local line1 = "Exploring Leonida"
    local is_menu_override = false
    if cfg.show_menu_state and (not v.online or v.initial_loading) then
        line1 = "Main Menu / Loading"
        is_menu_override = true
    elseif cfg.show_menu_state and v.loading then
        line1 = "Loading Screen"
        is_menu_override = true
    elseif cfg.show_menu_state and v.paused then
        line1 = "In Menu"
        is_menu_override = true
    elseif cfg.show_activity and v.switching_char then
        line1 = "Switching Characters"
        is_menu_override = true
    elseif eff_listening and v.online and not v.paused and not v.loading and not v.initial_loading and not v.wasted and not v.busted and v.radio_station ~= "" and (v.radio_track_hash ~= 0 or v.radio_song_text_hash ~= 0) then
        return "Listening to Radio Song", v.radio_station .. " (live track on Discord)"
    elseif cfg.show_activity and v.wasted then
        line1 = if cfg.show_location and v.region ~= "" then ("Wasted in " .. v.region) else "Wasted"
        if eff_character and v.protagonist ~= "Unknown" then
            line1 = line1 .. " as " .. (if v.together then "Jason & Lucia" else v.protagonist)
        end
    elseif cfg.show_activity and v.busted then
        line1 = if cfg.show_location and v.region ~= "" then ("Busted in " .. v.region) else "Busted"
        if eff_character and v.protagonist ~= "Unknown" then
            line1 = line1 .. " as " .. (if v.together then "Jason & Lucia" else v.protagonist)
        end
    elseif cfg.show_activity and v.minigame ~= "" then
        line1 = v.minigame
    elseif cfg.show_activity and v.in_shootout then
        line1 = if cfg.show_location and v.region ~= "" then ("In a Shootout in " .. v.region) else "In a Shootout"
        if eff_character and v.protagonist ~= "Unknown" then
            line1 = line1 .. " as " .. (if v.together then "Jason & Lucia" else v.protagonist)
        end
    elseif cfg.show_activity and v.in_melee then
        line1 = if cfg.show_location and v.region ~= "" then ("In a Fight in " .. v.region) else "In a Fight"
        if eff_character and v.protagonist ~= "Unknown" then
            line1 = line1 .. " as " .. (if v.together then "Jason & Lucia" else v.protagonist)
        end
    elseif cfg.show_activity and v.on_call then
        line1 = if cfg.show_location and v.region ~= "" then ("On a Phone Call in " .. v.region) else "On a Phone Call"
        if eff_character and v.protagonist ~= "Unknown" then
            line1 = line1 .. " as " .. (if v.together then "Jason & Lucia" else v.protagonist)
        end
    elseif cfg.show_activity and v.phone_open then
        line1 = if cfg.show_location and v.region ~= "" then ("On the Phone in " .. v.region) else "On the Phone"
        if eff_character and v.protagonist ~= "Unknown" then
            line1 = line1 .. " as " .. (if v.together then "Jason & Lucia" else v.protagonist)
        end
    else
        if cfg.show_mission and v.in_mission then
            line1 = if cfg.show_location and v.region ~= "" then ("On a Mission in " .. v.region) else "On a Mission"
        elseif cfg.show_activity then
            if cfg.show_location and v.region ~= "" then
                if v.activity == "Flying" then
                    line1 = "Flying over " .. v.region
                elseif v.activity == "Skydiving" then
                    line1 = "Skydiving over " .. v.region
                elseif v.activity == "Parachuting" then
                    line1 = "Parachuting over " .. v.region
                elseif v.activity == "Boating" then
                    line1 = "Boating in " .. v.region
                elseif v.activity == "Diving" then
                    line1 = if v.region == "Leonida" then "Diving in the Ocean" else ("Diving in " .. v.region)
                elseif v.activity == "Swimming" then
                    line1 = if v.region == "Leonida" then "Swimming in the Ocean" else ("Swimming in " .. v.region)
                elseif v.activity == "Driving" then
                    line1 = "Driving in " .. v.region
                else
                    line1 = "Exploring " .. v.region
                end
            else
                line1 = if v.activity == "On Foot" then "Exploring Leonida" else v.activity
            end
        elseif cfg.show_location and v.region ~= "" then
            line1 = "In " .. v.region
        end
        if eff_character and v.protagonist ~= "Unknown" then
            line1 = line1 .. " as " .. (if v.together then "Jason & Lucia" else v.protagonist)
        end
    end
    if not is_menu_override and not v.wasted and not v.busted and eff_speed and cfg.show_activity and v.in_vehicle then
        local spd = if cfg.use_mph then (tostring(v.speed_mph) .. " MPH") else (tostring(v.speed_kph) .. " KM/H")
        line1 = line1 .. " (" .. spd .. ")"
    end

    local bot_parts: { string } = {}
    if not is_menu_override and cfg.show_wanted and v.wanted_level > 0 then
        table.insert(bot_parts, string.rep("*", math.min(5, v.wanted_level)) .. " Wanted")
    end
    if not is_menu_override and not v.wasted and not v.busted and eff_radio and v.radio_station ~= "" then
        table.insert(bot_parts, "Radio: " .. v.radio_station)
    end
    if eff_clock then
        table.insert(bot_parts, format_clock(v.clock_h, v.clock_m, cfg.use_12h_clock))
    end
    if not is_menu_override and eff_weather and v.weather_hash ~= 0 then
        table.insert(bot_parts, "Weather")
    end
    local line2 = if #bot_parts > 0 then table.concat(bot_parts, " | ") else "Story Progress"
    return line1, line2
end

local function write_live_snapshot()
    live.seq += 1
    live.uptime_s = math.floor(uptime_s)
    local v = current_view()
    local demo_p = if demo_preset_index >= 1 and demo_preset_index <= #DEMO_PRESETS then DEMO_PRESETS[demo_preset_index] else nil
    vise.storage.set("live", {
        active = live.active,
        demo = demo_p ~= nil,
        demo_hide_buttons = demo_p ~= nil and demo_p.hide_buttons == true,
        demo_show_runner_logo = demo_p ~= nil and demo_p.show_runner_logo == true,
        demo_show_button_2 = demo_p ~= nil and demo_p.show_button_2 == true,
        demo_show_character = demo_p ~= nil and demo_p.show_character == true,
        demo_show_progress = demo_p ~= nil and demo_p.show_progress == true,
        demo_icon_option = if demo_p ~= nil then (demo_icon_override or cfg.icon_option) else 0,
        demo_show_clock = demo_p ~= nil and demo_p.show_clock == true,
        demo_show_weather = demo_p ~= nil and demo_p.show_weather == true,
        demo_show_speed = demo_p ~= nil and demo_p.show_speed == true,
        demo_show_radio = demo_p ~= nil and demo_p.show_radio == true,
        demo_listening_mode = demo_p ~= nil and demo_p.listening_mode == true,
        demo_radio_station_icon = demo_p ~= nil and (if demo_radio_icon_override ~= nil then demo_radio_icon_override else (demo_p.radio_station_icon == true)),
        online = v.online,
        protagonist = v.protagonist,
        together = v.together,
        together_in_vehicle = v.together_in_vehicle,
        in_mission = v.in_mission,
        in_vehicle = v.in_vehicle,
        vehicle_model = v.vehicle_model,
        paused = v.paused,
        loading = v.loading,
        initial_loading = v.initial_loading,
        phone_open = v.phone_open,
        on_call = v.on_call,
        switching_char = v.switching_char,
        wasted = v.wasted,
        busted = v.busted,
        in_shootout = v.in_shootout,
        in_melee = v.in_melee,
        minigame = v.minigame,
        weather_hash = v.weather_hash,
        radio_station = v.radio_station,
        radio_hash = v.radio_hash,
        radio_track_hash = v.radio_track_hash,
        radio_song_text_hash = v.radio_song_text_hash,
        radio_track_time = math.floor(v.radio_track_time * 10.0 + 0.5) / 10.0,
        radio_track_duration = math.floor(v.radio_track_duration * 10.0 + 0.5) / 10.0,
        activity = v.activity,
        region = v.region,
        landmark = v.landmark,
        x = math.floor(v.x * 10.0 + 0.5) / 10.0,
        y = math.floor(v.y * 10.0 + 0.5) / 10.0,
        z = math.floor(v.z * 10.0 + 0.5) / 10.0,
        wanted_level = v.wanted_level,
        clock_h = v.clock_h,
        clock_m = v.clock_m,
        speed_mph = v.speed_mph,
        speed_kph = v.speed_kph,
        seq = live.seq,
        uptime_s = live.uptime_s,
    })
end

-- ---------------------------------------------------------------------------
-- 4. vise-menu Extensions Bridge (`menu_bridge`)
-- ---------------------------------------------------------------------------

local bridge = MenuBridge.new()
local menu_page = bridge:add_menu(
    "discord_rpc",
    "Discord RPC",
    "Toggle live GTA VI Discord/Equibop Rich Presence fields on or off."
)

local ICON_LABELS: { string } = { "Full Logo", "VI Logo", "Cover Art", "Mono VI", "Postcard" }

local function demo_label(): string
    if demo_preset_index >= 1 and demo_preset_index <= #DEMO_PRESETS then
        return DEMO_PRESETS[demo_preset_index].label
    end
    return "Off (Live Game)"
end

local last_synced_locked: boolean? = nil
local all_menu_items: { any } = {}
local locked_menu_items: { any } = {}

local function sync_menu_bridge()
    menu_page:set_toggle("enabled", cfg.enabled)
    menu_page:set_toggle("show_mission", cfg.show_mission)
    menu_page:set_toggle("show_progress", cfg.show_progress)
    menu_page:set_toggle("show_location", cfg.show_location)
    menu_page:set_toggle("show_precise_location", cfg.show_precise_location)
    menu_page:set_toggle("show_character", cfg.show_character)
    menu_page:set_toggle("show_character_icon", cfg.show_character_icon)
    menu_page:set_toggle("show_runner_logo", cfg.show_runner_logo)
    menu_page:set_label("cycle_preset", "Settings Preset: " .. active_preset_label() .. " (Cycle)")
    menu_page:set_label("preset_locked_notice", "[Locked: " .. active_preset_label() .. " — Switch to Default to edit]")
    menu_page:set_label(
        "restore_factory",
        if reset_confirm_s > 0.0 then "CONFIRM: Click Again to Reset All Defaults" else "Restore Factory Defaults..."
    )
    menu_page:set_label("cycle_icon", "GTA VI Icon: " .. (ICON_LABELS[cfg.icon_option] or ("Option " .. tostring(cfg.icon_option))) .. " (Cycle)")
    menu_page:set_label("cycle_demo", "Demo / Test Mode: " .. demo_label())
    menu_page:set_toggle("show_activity", cfg.show_activity)
    menu_page:set_toggle("show_vehicle", cfg.show_vehicle)
    menu_page:set_toggle("show_menu_state", cfg.show_menu_state)
    menu_page:set_toggle("show_button_1", cfg.show_button_1)
    menu_page:set_toggle("show_button_2", cfg.show_button_2)
    menu_page:set_toggle("button_2_use_runner", cfg.button_2_use_runner)
    menu_page:set_toggle("show_wanted", cfg.show_wanted)
    menu_page:set_toggle("show_radio", cfg.show_radio)
    menu_page:set_toggle("radio_listening_mode", cfg.radio_listening_mode)
    menu_page:set_toggle("radio_station_icon", cfg.radio_station_icon)
    menu_page:set_toggle("show_clock", cfg.show_clock)
    menu_page:set_toggle("use_12h_clock", cfg.use_12h_clock)
    menu_page:set_toggle("show_weather", cfg.show_weather)
    menu_page:set_toggle("show_speed", cfg.show_speed)
    menu_page:set_toggle("show_elapsed", cfg.show_elapsed)
    menu_page:set_toggle("use_mph", cfg.use_mph)
    menu_page:set_toggle("check_updates", cfg.check_updates)
    local is_locked = active_preset ~= "default"
    local force_sync = false
    if #all_menu_items > 0 and last_synced_locked ~= is_locked then
        last_synced_locked = is_locked
        ;(menu_page :: any)._items = if is_locked then locked_menu_items else all_menu_items
        force_sync = true
    end
    bridge:sync(force_sync)
end

local function make_toggle(id: string, label: string, desc: string, field: string)
    menu_page:add_toggle(id, label, desc, (cfg :: any)[field] == true, function(on: boolean)
        if field == "enabled" or field == "check_updates" then
            (cfg :: any)[field] = on
            pending_save_cfg = true
        elseif active_preset == "default" then
            (cfg :: any)[field] = on
            on_manual_cfg_change()
        end
        sync_menu_bridge()
    end)
end

local function make_section(id: string, title: string, desc: string)
    menu_page:add_action(id, "--- " .. title .. " ---", desc, function() end)
end

make_toggle("enabled", "Enable Discord RPC", "Master switch for Discord / Equibop Rich Presence.", "enabled")
make_toggle("check_updates", "Auto-Check for Updates", "Quietly check GitHub Releases for new mod updates every 12 hours.", "check_updates")
menu_page:add_action(
    "cycle_preset",
    "Settings Preset: " .. active_preset_label() .. " (Cycle)",
    "Switch between Default (editable), Minimal, Max, and Streamer presets without overwriting your Default settings.",
    function()
        local cur_idx = 0
        for i = 1, #PRESET_ORDER do
            if PRESET_ORDER[i].id == active_preset then
                cur_idx = i
                break
            end
        end
        local next_entry = PRESET_ORDER[(cur_idx % #PRESET_ORDER) + 1]
        apply_settings_preset(next_entry.id)
        sync_menu_bridge()
    end
)

make_section("sec_core", "CORE DISPLAY", "Mission, location, character, vehicle, and activity settings.")
make_toggle("show_mission", "Show Mission / Free Roam", "Show active mission status and latest story mission.", "show_mission")
make_toggle("show_progress", "Show Story Progress %", "Show story completion percentage from save header.", "show_progress")
make_toggle("show_location", "Show World Location", "Show current Leonida region (Vice City, Vice Keys, etc.).", "show_location")
make_toggle("show_precise_location", "Precise Location (Houses & Shops)", "Show exact safehouses, shops, and landmarks when nearby (e.g. Jason's House).", "show_precise_location")
make_toggle("show_character", "Show Character Text", "Show whether you are playing as Jason or Lucia in text.", "show_character")
make_toggle("show_character_icon", "Character Small Icon (Jason/Lucia)", "Show Jason or Lucia in the Discord RPC small image badge.", "show_character_icon")
make_toggle("show_activity", "Show Activity", "Show On Foot / Driving / Flying / Minigames state.", "show_activity")
make_toggle("show_vehicle", "Show Vehicle Name", "Show the exact vehicle you are driving, riding, flying, or boating (e.g. Driving a Banshee).", "show_vehicle")
make_toggle("show_menu_state", "Show Paused / Loading State", "Show when you are paused, in the main menu, or on a loading screen.", "show_menu_state")

make_section("sec_buttons", "ICONS & BUTTONS", "Large icon style, runner branding, and clickable profile buttons.")
menu_page:add_action(
    "cycle_icon",
    "GTA VI Icon: " .. (ICON_LABELS[cfg.icon_option] or ("Option " .. tostring(cfg.icon_option))) .. " (Cycle)",
    "Cycle GTA VI Large Icon styles: Full Logo, VI Logo, Cover Art, Mono VI, Dynamic Region Postcards.",
    function()
        if active_preset ~= "default" then
            return
        end
        cfg.icon_option = (cfg.icon_option % 5) + 1
        on_manual_cfg_change()
        sync_menu_bridge()
    end
)
make_toggle("show_runner_logo", "Use Runner Logo as Big Icon (If Available)", "Show the detected runner's logo (LarpCity, VODKA, Project ReVIve) as the main Discord image when available; otherwise uses your GTA VI icon.", "show_runner_logo")
make_toggle("show_button_1", "Show Button 1 (Mod Link)", "Show the first clickable profile button on your Discord card.", "show_button_1")
make_toggle("show_button_2", "Show Button 2 (Runner / VISE)", "Show the second clickable profile button on your Discord card.", "show_button_2")
make_toggle("button_2_use_runner", "Button 2: Link to Runner", "Automatically link Button 2 to the detected runner (falls back to VISE when off or unknown).", "button_2_use_runner")

make_section("sec_extras", "RADIO & EXTRAS", "Wanted stars, radio listening mode, timer, clock, weather, and speed.")
make_toggle("show_wanted", "Show Wanted Stars", "Show active wanted level stars when pursued by police.", "show_wanted")
make_toggle("show_radio", "Show Radio Station", "Show the currently playing Leonida radio station when tuned in.", "show_radio")
make_toggle("radio_listening_mode", "Listening To Radio Song", "Switch Discord status to 'Listening to <Song>' with a progress bar when music plays on the radio.", "radio_listening_mode")
make_toggle("radio_station_icon", "Radio Station as Big Icon", "Show the active radio station logo as the big Discord image while listening (falls back to your GTA VI icon if not uploaded).", "radio_station_icon")
make_toggle("show_elapsed", "Show Elapsed Timer", "Show live session elapsed time on Discord.", "show_elapsed")
make_toggle("show_clock", "Show In-Game Clock", "Show current Leonida in-game time.", "show_clock")
make_toggle("use_12h_clock", "Clock Format: 12h (off = 24h)", "Switch displayed in-game clock between 12-hour (6:45 PM) and 24-hour (18:45).", "use_12h_clock")
make_toggle("show_weather", "Show Leonida Weather", "Show current in-game weather (e.g. Clear, Rain, Thunderstorm).", "show_weather")
make_toggle("show_speed", "Show Vehicle Speed", "Show live speed while in a vehicle.", "show_speed")
make_toggle("use_mph", "Speed Units: MPH (off = KM/H)", "Switch displayed vehicle speed between MPH and KM/H.", "use_mph")

make_section("sec_demo", "DEMO & RESET", "Screenshot presets and factory reset.")
menu_page:add_action(
    "cycle_demo",
    "Demo / Test Mode: " .. demo_label(),
    "Push sample RPC presets to Discord/Equibop for testing & screenshots (cycles back to Live Game).",
    function()
        demo_preset_index = (demo_preset_index + 1) % (#DEMO_PRESETS + 1)
        if demo_preset_index > 0 then
            demo_icon_override = DEMO_PRESETS[demo_preset_index].icon_option or cfg.icon_option
            demo_radio_icon_override = DEMO_PRESETS[demo_preset_index].radio_station_icon == true
        else
            demo_icon_override = nil
            demo_radio_icon_override = nil
        end
        pending_save_cfg = true
        sync_menu_bridge()
    end
)
menu_page:add_action(
    "restore_factory",
    "Restore Factory Defaults...",
    "Requires clicking twice within 5 seconds to reset all Default settings back to factory defaults.",
    function()
        if active_preset ~= "default" then
            return
        end
        if reset_confirm_s > 0.0 then
            restore_factory_defaults()
        else
            reset_confirm_s = 5.0
        end
        sync_menu_bridge()
    end
)
menu_page:add_action(
    "preset_locked_notice",
    "[Locked: " .. active_preset_label() .. " — Switch to Default to edit]",
    "Individual display settings are hidden while using Minimal, Max, or Streamer. Cycle Settings Preset back to Default to customize.",
    function() end
)

-- Build full (Default) vs locked (Minimal/Max/Streamer) item lists for vise-menu
do
    local by_id = (menu_page :: any)._items_by_id
    for _, item in ipairs((menu_page :: any)._items) do
        if item.id ~= "preset_locked_notice" then
            table.insert(all_menu_items, item)
        end
    end
    local locked_ids = { "enabled", "check_updates", "cycle_preset", "preset_locked_notice", "sec_demo", "cycle_demo" }
    for _, id in ipairs(locked_ids) do
        if by_id[id] ~= nil then
            table.insert(locked_menu_items, by_id[id])
        end
    end
    local is_locked = active_preset ~= "default"
    last_synced_locked = is_locked
    ;(menu_page :: any)._items = if is_locked then locked_menu_items else all_menu_items
end

-- Only persist defaults on first-ever run (avoids 28 synchronous disk writes on every game boot)
if vise.storage.get("cfg_enabled") == nil then
    persist_config()
end
bridge:sync(true)

-- ---------------------------------------------------------------------------
-- 5. Safe native sampling (ONLY inside vise.on_tick)
-- ---------------------------------------------------------------------------

local function sample_state()
    if not cfg.enabled then
        return
    end
    if not vise.native.available() then
        live.online = false
        return
    end

    -- Loading / initial main-menu / pause checks (binary-verified 1.0.2.1 signatures)
    local ok_init, init_load = pcall(vise.native.call, "DLC::GET_IS_INITIAL_LOADING_SCREEN_ACTIVE", "->b")
    live.initial_loading = ok_init and init_load == true
    local ok_ld, is_load = pcall(vise.native.call, "DLC::GET_IS_LOADING_SCREEN_ACTIVE", "->b")
    live.loading = ok_ld and is_load == true
    if live.initial_loading or live.loading then
        cached_ped = nil
        shootout_timer_s = 0.0
        basketball_timer_s = 0.0
        if live.initial_loading then
            live.online = false
            live.activity = "Main Menu / Loading"
        else
            live.activity = "Loading Screen"
        end
        live.in_vehicle = false
        live.vehicle_model = ""
        live.in_shootout = false
        live.in_melee = false
        live.minigame = ""
        live.radio_station = ""
        live.radio_track_hash = 0
        live.radio_song_text_hash = 0
        return
    end
    local ok_p, is_paused = pcall(vise.native.call, "MISC::_GET_PAUSE_STATE_FLAGS", "->b")
    live.paused = ok_p and is_paused == true

    local ped = ViseHelpers.player_ped()
    if not ped then
        cached_ped = nil
        shootout_timer_s = 0.0
        basketball_timer_s = 0.0
        live.online = false
        live.in_vehicle = false
        live.vehicle_model = ""
        live.in_shootout = false
        live.in_melee = false
        live.minigame = ""
        live.activity = "Main Menu / Loading"
        return
    end
    cached_ped = ped

    live.online = true

    -- Protagonist (Jason / Lucia)
    local ok_ch, char_hash = pcall(vise.native.call, "PLAYER::_GET_PLAYER_CHARACTER_HASH", "i32->u32", 0)
    if ok_ch and type(char_hash) == "number" then
        live.protagonist = resolve_protagonist(char_hash)
    end

    -- Coordinates & Leonida region
    local ok_pos, x, y, z = ViseHelpers.entity_coords(ped, true)
    if ok_pos then
        live.x, live.y, live.z = x, y, z
        live.region, live.landmark = resolve_region(x, y, z)
    end

    -- Vehicle, water & air activity detection (binary-verified single-handle 1.0.2.1 natives)
    local veh = ViseHelpers.current_vehicle(ped)
    if veh ~= nil then
        live.in_vehicle = true
        if cfg.show_vehicle then
            local ok_vm, vmodel = pcall(vise.native.call, "ENTITY::GET_ENTITY_MODEL", "h->u64", veh)
            live.vehicle_model = if ok_vm and type(vmodel) == "string" then string.upper(vmodel) else ""
        else
            live.vehicle_model = ""
        end
        local ok_sp, spd = pcall(vise.native.call, "ENTITY::GET_ENTITY_SPEED", "h->f32", veh)
        local mps = if ok_sp and type(spd) == "number" then math.max(0.0, spd) else 0.0
        live.speed_mph = math.floor(VehicleHelpers.mps_to_mph(mps) + 0.5)
        live.speed_kph = math.floor(VehicleHelpers.mps_to_kmh(mps) + 0.5)
        local ok_bt, in_boat = pcall(vise.native.call, "PED::IS_PED_IN_ANY_BOAT", "h->b", ped)
        if ok_bt and in_boat == true then
            live.activity = "Boating"
        elseif live.z > 95.0 and live.speed_mph >= 25 then
            live.activity = "Flying"
        else
            live.activity = "Driving"
        end
    else
        live.in_vehicle = false
        live.vehicle_model = ""
        live.speed_mph = 0
        live.speed_kph = 0
        local ok_uw, is_uw = pcall(vise.native.call, "PED::IS_PED_SWIMMING_UNDER_WATER", "h->b", ped)
        if ok_uw and is_uw == true then
            live.activity = "Diving"
        else
            local ok_sw, is_sw = pcall(vise.native.call, "PED::IS_PED_SWIMMING", "h->b", ped)
            if ok_sw and is_sw == true then
                live.activity = "Swimming"
            else
                local ok_ff, is_ff = pcall(vise.native.call, "PED::IS_PED_IN_PARACHUTE_FREE_FALL", "h->b", ped)
                if ok_ff and is_ff == true then
                    live.activity = "Skydiving"
                else
                    local ok_ps, pstate = pcall(vise.native.call, "PED::GET_PED_PARACHUTE_STATE", "h->i32", ped)
                    if ok_ps and type(pstate) == "number" and pstate == 2 then
                        live.activity = "Parachuting"
                    else
                        live.activity = "On Foot"
                    end
                end
            end
        end
    end

    -- Detect whether Jason & Lucia are traveling together (same vehicle or within 45m)
    live.together = false
    live.together_in_vehicle = false
    if live.protagonist == "Jason" or live.protagonist == "Lucia" then
        local ok_pp, partner_ped = pcall(vise.native.call, "PLAYER::_GET_PARTNER_PED", "->h")
        if ok_pp and partner_ped ~= nil and partner_ped ~= ped and ViseHelpers.entity_exists(partner_ped) then
            local pveh = ViseHelpers.current_vehicle(partner_ped)
            if veh ~= nil and pveh ~= nil and pveh == veh then
                live.together = true
                live.together_in_vehicle = true
            else
                local ok_ppos, px, py, pz = ViseHelpers.entity_coords(partner_ped, true)
                if ok_ppos then
                    local dx = live.x - px
                    local dy = live.y - py
                    local dz = live.z - pz
                    if (dx * dx + dy * dy + dz * dz) <= (45.0 * 45.0) then
                        live.together = true
                    end
                end
            end
        end
    end

    -- Wanted stars (only query when enabled)
    if cfg.show_wanted then
        local ok_w, wlvl = ViseHelpers.get_wanted_level(ped)
        if ok_w and type(wlvl) == "number" then
            live.wanted_level = math.max(0, math.floor(wlvl))
        else
            live.wanted_level = 0
        end
    else
        live.wanted_level = 0
    end

    -- In-game clock (only query when enabled)
    if cfg.show_clock then
        local ok_clk, ch, cm = ViseHelpers.get_clock()
        if ok_clk then
            live.clock_h = ch
            live.clock_m = cm
        end
    end

    -- Live weather hash (only query when enabled; off by default)
    if cfg.show_weather then
        local ok_wh, w_hash = pcall(vise.native.call, "MISC::GET_PREV_WEATHER_TYPE_HASH_NAME", "->u32")
        live.weather_hash = if ok_wh and type(w_hash) == "number" then w_hash else 0
    else
        live.weather_hash = 0
    end

    -- Live mission flag from VISE GameUI bridge
    if vise.gameui and vise.gameui.mission_flag then
        local ok_m, mflag = pcall(vise.gameui.mission_flag)
        if ok_m and type(mflag) == "boolean" then
            live.in_mission = mflag
        end
    end

    -- In-game phone open, active phone call, and character switching
    live.phone_open = false
    live.on_call = false
    if vise.gameui and vise.gameui.phone then
        if type(vise.gameui.phone.is_open) == "function" then
            local ok_ph, ph_open = pcall(vise.gameui.phone.is_open)
            if ok_ph and ph_open == true then
                live.phone_open = true
            end
        end
        if type(vise.gameui.phone.call_state) == "function" then
            local ok_cs, cs = pcall(vise.gameui.phone.call_state)
            if ok_cs and type(cs) == "table" and (cs :: any).is_on_call == true then
                live.on_call = true
            end
        end
    end
    live.switching_char = ViseHelpers.is_player_switch_in_progress()

    -- Wasted / Busted detection (binary-verified 1.0.2.1 natives)
    local ok_ed, ent_dead = pcall(vise.native.call, "ENTITY::IS_ENTITY_DEAD", "h->b", ped)
    local ok_pd, plr_dead = pcall(vise.native.call, "PLAYER::IS_PLAYER_DEAD", "i32->b", 0)
    live.wasted = (ok_ed and ent_dead == true) or (ok_pd and plr_dead == true)
    if live.wasted then
        live.busted = false
    else
        local ok_ar, is_arr = pcall(vise.native.call, "PLAYER::IS_PLAYER_BEING_ARRESTED", "i32,b->b", 0, true)
        live.busted = ok_ar and is_arr == true
    end

    -- Minigame, JoySystem, sports & interactive scenario detection (read-only; never mutates global script iterators)
    -- Skipped when paused/loading/wasted/busted or when Show Activity is off
    live.minigame = ""
    if cfg.show_activity and not live.paused and not live.loading and not live.initial_loading and not live.wasted and not live.busted then
        -- Detect playable JoySystem/arcade minigames via swapped player ped model
        if veh == nil then
            local ok_pm, ped_model = pcall(vise.native.call, "ENTITY::GET_ENTITY_MODEL", "h->u64", ped)
            if ok_pm and type(ped_model) == "string" then
                local pm_lbl = MINIGAME_PED_MODEL_BY_HASH[string.upper(ped_model)]
                if pm_lbl ~= nil then
                    live.minigame = pm_lbl
                end
            end
            -- Guard Tenebrae Lux enter/exit fade-out: the game swaps the ped back to Jason/Lucia for ~1-2s
            -- while still parked in the off-map Gulf arcade pocket (x < -8800, y in [-4500, -1500]).
            if live.minigame == "" and live.x < -8800.0 and live.y > -4500.0 and live.y < -1500.0 then
                live.minigame = "Playing Tenebrae Lux (JoySystem)"
            end
        end
        if live.minigame == "" and veh == nil then
            local ok_wp, wp_hash = pcall(vise.native.call, "WEAPON::GET_SELECTED_PED_WEAPON", "h->u32", ped)
            if ok_wp and type(wp_hash) == "number" then
                local wp_lbl = SPORTS_WEAPON_BY_HASH[wp_hash]
                if wp_lbl ~= nil then
                    live.minigame = wp_lbl
                end
            end
        end
        if live.minigame == "" and veh == nil then
            local ok_we, we_ent = pcall(vise.native.call, "WEAPON::GET_CURRENT_PED_WEAPON_ENTITY_INDEX", "h,i32->h", ped, 0)
            if ok_we and we_ent ~= nil and ViseHelpers.entity_exists(we_ent) then
                local ok_wm, we_hash = pcall(vise.native.call, "ENTITY::GET_ENTITY_MODEL", "h->u64", we_ent)
                if ok_wm and type(we_hash) == "string" then
                    local wm_lbl = CARRIED_SPORT_MODEL_BY_HASH[string.upper(we_hash)]
                    if wm_lbl ~= nil then
                        live.minigame = wm_lbl
                    end
                end
            end
        end
        if live.minigame == "" and veh == nil then
            local ok_ce, carried = pcall(vise.native.call, "PED::_GET_FIRST_ENTITY_PED_IS_CARRYING", "h->h", ped)
            if ok_ce and carried ~= nil and ViseHelpers.entity_exists(carried) then
                local ok_cm, cm_hash = pcall(vise.native.call, "ENTITY::GET_ENTITY_MODEL", "h->u64", carried)
                if ok_cm and type(cm_hash) == "string" then
                    local cm_lbl = CARRIED_SPORT_MODEL_BY_HASH[string.upper(cm_hash)]
                    if cm_lbl ~= nil then
                        live.minigame = cm_lbl
                    end
                end
            end
        end
        if live.minigame == "" and veh == nil then
            local ok_sc, using_sc = pcall(vise.native.call, "PED::IS_PED_USING_ANY_SCENARIO", "h->b", ped)
            if ok_sc and using_sc == true then
                local ok_st, sc_hash = pcall(vise.native.call, "TASK::_GET_SCENARIO_TYPE_OF_POINT_PED_IS_USING", "h->u32", ped)
                if ok_st and type(sc_hash) == "number" then
                    local sc_lbl = SCENARIO_ACTIVITY_BY_HASH[sc_hash]
                    if sc_lbl ~= nil then
                        live.minigame = sc_lbl
                    end
                end
            end
        end
        if live.minigame == "Playing Basketball" then
            basketball_timer_s = 15.0
        elseif live.minigame ~= "" or veh ~= nil or live.phone_open or live.on_call or shootout_timer_s > 0.0 then
            basketball_timer_s = 0.0
        elseif basketball_timer_s > 0.0 then
            live.minigame = "Playing Basketball"
        end
    else
        basketball_timer_s = 0.0
    end

    -- Combat / Shootout / Melee detection (lightweight 0.25s shooting timer + 2s melee check)
    if live.paused or live.loading or live.initial_loading or live.wasted or live.busted or live.minigame ~= "" then
        shootout_timer_s = 0.0
        live.in_shootout = false
        live.in_melee = false
    else
        live.in_shootout = shootout_timer_s > 0.0
        if cfg.show_activity and veh == nil and not live.in_shootout then
            local ok_mc, in_mc = pcall(vise.native.call, "PED::IS_PED_IN_MELEE_COMBAT", "h->b", ped)
            live.in_melee = ok_mc and in_mc == true
        else
            live.in_melee = false
        end
    end

    -- Radio station & currently playing track detection (only query when radio display or listening mode is enabled)
    live.radio_station = ""
    live.radio_hash = 0
    live.radio_track_hash = 0
    live.radio_song_text_hash = 0
    live.radio_track_time = 0.0
    live.radio_track_duration = 0.0
    if not cfg.show_radio and not cfg.radio_listening_mode then
        return
    end
    local active_station_hash = 0
    if veh ~= nil then
        -- Check whether the vehicle's radio is actually ON (or personal headphones on a radio-less bike/boat).
        -- When the player switches the car radio OFF, GET_PLAYER_RADIO_STATION_INDEX / HASH can still retain
        -- the last tuned station, so gate on _GET_ENTITY_RADIO_IS_ON / _GET_LOCAL_PLAYER_RADIO_IS_ON first.
        local ok_vr, has_veh_radio = pcall(vise.native.call, "AUDIO::DOES_PLAYER_VEH_HAVE_RADIO", "->b")
        local ok_eon, ent_radio_on = pcall(vise.native.call, "AUDIO::_GET_ENTITY_RADIO_IS_ON", "h->b", veh)
        local ok_lon, loc_radio_on = pcall(vise.native.call, "AUDIO::_GET_LOCAL_PLAYER_RADIO_IS_ON", "->b")
        local veh_radio_active = false
        if ok_vr and has_veh_radio == false then
            veh_radio_active = ok_lon and loc_radio_on == true
        elseif ok_eon then
            veh_radio_active = ent_radio_on == true
        else
            veh_radio_active = not (ok_lon and loc_radio_on == false)
        end
        local ok_ri, r_idx = pcall(vise.native.call, "AUDIO::GET_PLAYER_RADIO_STATION_INDEX", "->i32")
        local radio_off = (not veh_radio_active) or (ok_ri and type(r_idx) == "number" and (r_idx == 255 or r_idx < 0))
        if not radio_off then
            local ok_er, er_hash = pcall(vise.native.call, "AUDIO::_GET_ENTITY_RADIO_STATION", "h->u32", veh)
            local ok_rh, p_hash = pcall(vise.native.call, "AUDIO::_GET_PLAYER_RADIO_STATION_HASH", "->u32")
            local r_hash = if ok_er and type(er_hash) == "number" and er_hash ~= 0 then er_hash elseif ok_rh and type(p_hash) == "number" then p_hash else 0
            local st_name = if r_hash ~= 0 then RADIO_STATION_BY_HASH[r_hash] else nil
            if st_name ~= nil then
                live.radio_station = st_name
                active_station_hash = r_hash
            elseif ok_ri and type(r_idx) == "number" then
                local by_idx = RADIO_STATION_BY_INDEX[r_idx]
                if by_idx ~= nil then
                    live.radio_station = by_idx
                    active_station_hash = r_hash
                end
            end
        end
    else
        -- On foot: only activate for personal radio (headphones) turned on by the player,
        -- never ambient/world radios (which do not set local player radio index 0..23).
        local ok_ron, radio_on = pcall(vise.native.call, "AUDIO::_GET_LOCAL_PLAYER_RADIO_IS_ON", "->b")
        local ok_ri, r_idx = pcall(vise.native.call, "AUDIO::GET_PLAYER_RADIO_STATION_INDEX", "->i32")
        local valid_personal_idx = ok_ri and type(r_idx) == "number" and r_idx >= 0 and r_idx <= 24
        if ok_ron and radio_on == true and valid_personal_idx then
            local ok_rh, r_hash = pcall(vise.native.call, "AUDIO::_GET_PLAYER_RADIO_STATION_HASH", "->u32")
            local st_name = if ok_rh and type(r_hash) == "number" then RADIO_STATION_BY_HASH[r_hash] else nil
            if st_name ~= nil and type(r_hash) == "number" then
                live.radio_station = st_name
                active_station_hash = r_hash
            elseif type(r_idx) == "number" then
                local by_idx = RADIO_STATION_BY_INDEX[r_idx]
                if by_idx ~= nil then
                    live.radio_station = by_idx
                    if ok_rh and type(r_hash) == "number" then
                        active_station_hash = r_hash
                    end
                end
            end
        end
    end

    if live.radio_station ~= "" then
        live.radio_hash = active_station_hash
        if active_station_hash ~= 0 then
            local sh_i32 = if active_station_hash >= 0x80000000 then (active_station_hash - 0x100000000) else active_station_hash
            local ok_tr, tr_hash = pcall(vise.native.call, "AUDIO::GET_CURRENT_TRACK_SOUND_NAME", "i32->u32", sh_i32)
            if ok_tr and type(tr_hash) == "number" and tr_hash ~= 0 then
                live.radio_track_hash = tr_hash
            end
            local ok_tt, tr_time = pcall(vise.native.call, "AUDIO::_GET_CURRENT_TRACK_TIME", "u32->f32", active_station_hash)
            if ok_tt and type(tr_time) == "number" and tr_time >= 0.0 and tr_time < 86400.0 then
                live.radio_track_time = tr_time
            end
            local ok_td, tr_dur = pcall(vise.native.call, "AUDIO::_GET_CURRENT_TRACK_DURATION", "u32->f32", active_station_hash)
            if ok_td and type(tr_dur) == "number" and tr_dur > 0.0 and tr_dur < 86400.0 then
                live.radio_track_duration = tr_dur
            end
        end
        if veh ~= nil then
            local ok_st, st_hash = pcall(vise.native.call, "AUDIO::_FIND_ENTITY_RADIO_SONG_TEXT", "h->u32", veh)
            if ok_st and type(st_hash) == "number" and st_hash ~= 0 then
                live.radio_song_text_hash = st_hash
            end
        end
    end
end

vise.on_tick(function(dt: number)
    local safe_dt = ViseHelpers.safe_dt(dt, 0.25)
    uptime_s += safe_dt
    poll_accum_s += safe_dt
    heartbeat_accum_s += safe_dt
    if shootout_timer_s > 0.0 then
        shootout_timer_s = math.max(0.0, shootout_timer_s - safe_dt)
    end
    if basketball_timer_s > 0.0 then
        basketball_timer_s = math.max(0.0, basketball_timer_s - safe_dt)
    end
    if reset_confirm_s > 0.0 then
        reset_confirm_s = math.max(0.0, reset_confirm_s - safe_dt)
        if reset_confirm_s == 0.0 then
            sync_menu_bridge()
        end
    end

    bridge:poll()
    if not cfg.enabled then
        if pending_save_cfg then
            pending_save_cfg = false
            persist_config()
            write_live_snapshot()
        end
        return
    end

    -- Ultra-light shooting check (4 Hz, only while active & unpaused) so brief bursts aren't missed.
    -- Excludes sports equipment (e.g. shooting a basketball uses WEAPON_SPORTS_BASKETBALL!) and unarmed.
    shoot_check_accum_s += safe_dt
    if shoot_check_accum_s >= 0.25 then
        shoot_check_accum_s = 0.0
        if cfg.enabled and cfg.show_activity and live.online and not live.paused and not live.loading and not live.wasted and not live.busted and live.minigame == "" and cached_ped ~= nil and vise.native.available() then
            local ok_sh, shooting = pcall(vise.native.call, "PED::IS_PED_SHOOTING", "h->b", cached_ped)
            if ok_sh and shooting == true then
                local ok_wp, wp_hash = pcall(vise.native.call, "WEAPON::GET_SELECTED_PED_WEAPON", "h->u32", cached_ped)
                local sport_lbl = if ok_wp and type(wp_hash) == "number" then SPORTS_WEAPON_BY_HASH[wp_hash] else nil
                if sport_lbl == "Playing Basketball" then
                    basketball_timer_s = 15.0
                    live.minigame = "Playing Basketball"
                elseif sport_lbl == nil and ok_wp and type(wp_hash) == "number" and wp_hash ~= 0 and wp_hash ~= 0xA2719263 then
                    shootout_timer_s = 12.0
                end
            end
        end
    end

    if pending_save_cfg then
        pending_save_cfg = false
        persist_config()
        write_live_snapshot()
        heartbeat_accum_s = 0.0
    end

    if poll_accum_s >= POLL_INTERVAL_S then
        poll_accum_s = 0.0
        sample_state()

        local sig = string.format(
            "%s|%s|%s|%s|%s|%s|%s|%s|%s|%s|%s|%s|%s|%s|%s|%u|%s|%s|%u|%u|%s|%s|%d|%d|%d|%d|%d|%d",
            tostring(live.online),
            live.protagonist,
            tostring(live.together),
            tostring(live.in_mission),
            tostring(live.paused),
            tostring(live.loading),
            tostring(live.initial_loading),
            tostring(live.phone_open),
            tostring(live.on_call),
            tostring(live.switching_char),
            tostring(live.wasted),
            tostring(live.busted),
            tostring(live.in_shootout),
            tostring(live.in_melee),
            live.minigame,
            if cfg.show_weather then live.weather_hash else 0,
            if cfg.show_vehicle then live.vehicle_model else "",
            if cfg.show_radio or cfg.radio_listening_mode then live.radio_station else "",
            if cfg.radio_listening_mode then live.radio_track_hash else 0,
            if cfg.radio_listening_mode then live.radio_song_text_hash else 0,
            live.activity,
            live.region,
            math.floor(live.x / 20.0),
            math.floor(live.y / 20.0),
            live.wanted_level,
            if cfg.show_clock then live.clock_h * 60 + live.clock_m else 0,
            if cfg.show_speed then live.speed_mph else 0,
            if cfg.enabled then 1 else 0
        )

        if sig ~= last_signature or heartbeat_accum_s >= HEARTBEAT_INTERVAL_S then
            last_signature = sig
            heartbeat_accum_s = 0.0
            write_live_snapshot()
        end
    end
end)

-- ---------------------------------------------------------------------------
-- 6. In-game ImGui overlay configuration window (`vise.ui.on_menu`)
-- ---------------------------------------------------------------------------

local function ui_toggle(label: string, field: string)
    local next_v, changed = vise.ui.checkbox(label, (cfg :: any)[field] == true)
    if changed then
        (cfg :: any)[field] = next_v
        if field == "enabled" or field == "check_updates" then
            pending_save_cfg = true
        else
            on_manual_cfg_change()
        end
        sync_menu_bridge()
    end
end

if vise.ui and vise.ui.on_menu then
    vise.ui.on_menu(function()
        vise.ui.push_color("title_bg", 0.24, 0.12, 0.32, 0.96)
        vise.ui.push_color("border", 0.96, 0.42, 0.68, 0.90)
        vise.ui.push_color("button", 0.30, 0.16, 0.40, 0.92)
        vise.ui.push_color("button_hover", 0.48, 0.24, 0.58, 0.96)

        vise.ui.window("Discord Rich Presence", function()
            ui_toggle("Enable Discord RPC", "enabled")
            ui_toggle("Auto-Check for Updates (GitHub)", "check_updates")
            vise.ui.separator()

            vise.ui.text("Settings Preset: " .. active_preset_label())
            for i = 1, #PRESET_ORDER do
                if i > 1 then
                    vise.ui.same_line()
                end
                local entry = PRESET_ORDER[i]
                local lbl = if active_preset == entry.id then ("[" .. entry.label .. "]") else entry.label
                if vise.ui.button(lbl) then
                    apply_settings_preset(entry.id)
                    sync_menu_bridge()
                end
            end
            vise.ui.separator()

            if active_preset == "default" then
                vise.ui.text("Core Display:")
                ui_toggle("Mission / Free Roam", "show_mission")
                ui_toggle("Story Progress % (from save)", "show_progress")
                ui_toggle("World Location (Leonida Region)", "show_location")
                ui_toggle("Precise Location (Houses & Shops)", "show_precise_location")
                ui_toggle("Character Text (Jason / Lucia)", "show_character")
                ui_toggle("Character Small Icon (Jason / Lucia)", "show_character_icon")
                ui_toggle("Activity & Minigames", "show_activity")
                ui_toggle("Vehicle Name (e.g. Driving a Banshee)", "show_vehicle")
                ui_toggle("Paused / Main Menu / Loading State", "show_menu_state")

                vise.ui.separator()
                vise.ui.text("Icons & Buttons:")
                local shown_icon = if demo_preset_index > 0 and demo_icon_override ~= nil then demo_icon_override else cfg.icon_option
                vise.ui.text("GTA VI Large Icon: " .. (ICON_LABELS[shown_icon] or ("Option " .. tostring(shown_icon))))
                for opt = 1, 5 do
                    if opt > 1 and opt ~= 4 then
                        vise.ui.same_line()
                    end
                    local name = ICON_LABELS[opt] or ("Icon " .. tostring(opt))
                    local label = if shown_icon == opt then ("[" .. name .. "]") else name
                    if vise.ui.button(label) then
                        if demo_preset_index > 0 then
                            demo_icon_override = opt
                            demo_radio_icon_override = false
                        end
                        if cfg.icon_option ~= opt or demo_preset_index > 0 then
                            cfg.icon_option = opt
                            on_manual_cfg_change()
                            sync_menu_bridge()
                        end
                    end
                end
                ui_toggle("Use Runner Logo as Big Icon (If Available)", "show_runner_logo")
                ui_toggle("Profile Button 1 (Mod Link)", "show_button_1")
                ui_toggle("Profile Button 2 (Runner / VISE Link)", "show_button_2")
                if cfg.show_button_2 then
                    ui_toggle("Button 2: Link to Detected Runner", "button_2_use_runner")
                end

                vise.ui.separator()
                vise.ui.text("Radio & Extras:")
                ui_toggle("Wanted Stars", "show_wanted")
                ui_toggle("Radio Station (When Playing)", "show_radio")
                ui_toggle("Listening To Radio Song (Discord)", "radio_listening_mode")
                if cfg.radio_listening_mode then
                    ui_toggle("Use Radio Station Logo as Big Icon", "radio_station_icon")
                end
                ui_toggle("Elapsed Session Timer", "show_elapsed")
                ui_toggle("In-Game Clock", "show_clock")
                if cfg.show_clock then
                    ui_toggle("Use 12-Hour Clock (unchecked = 24h)", "use_12h_clock")
                end
                ui_toggle("Live Leonida Weather", "show_weather")
                ui_toggle("Vehicle Speed", "show_speed")
                if cfg.show_speed then
                    ui_toggle("Use MPH (unchecked = KM/H)", "use_mph")
                end
            else
                vise.ui.text("Preset locked (" .. active_preset_label() .. ").")
                vise.ui.text("Switch to [Default] to edit individual settings.")
            end

            vise.ui.separator()
            vise.ui.text("Demo / Screenshot Presets: " .. demo_label())
            local live_btn = if demo_preset_index == 0 then "[Live]" else "Live"
            if vise.ui.button(live_btn) then
                if demo_preset_index ~= 0 then
                    demo_preset_index = 0
                    demo_icon_override = nil
                    demo_radio_icon_override = nil
                    pending_save_cfg = true
                    sync_menu_bridge()
                end
            end
            for i = 1, #DEMO_PRESETS do
                if i ~= 4 and i ~= 8 then
                    vise.ui.same_line()
                end
                local p = DEMO_PRESETS[i]
                local lbl = if demo_preset_index == i then ("[" .. p.short .. "]") else p.short
                if vise.ui.button(lbl) then
                    if demo_preset_index ~= i then
                        demo_preset_index = i
                        demo_icon_override = p.icon_option or cfg.icon_option
                        demo_radio_icon_override = p.radio_station_icon == true
                        pending_save_cfg = true
                        sync_menu_bridge()
                    end
                end
            end

            vise.ui.separator()
            local p1, p2 = format_preview()
            vise.ui.text("Live Preview:")
            vise.ui.text("  " .. p1)
            vise.ui.text("  " .. p2)
            vise.ui.text(string.format("Coords: (%.0f, %.0f, %.0f) | %s", live.x, live.y, live.z, live.protagonist))
            if active_preset == "default" then
                vise.ui.separator()
                if reset_confirm_s > 0.0 then
                    vise.ui.text("Reset ALL Default settings to factory values?")
                    if vise.ui.button("Cancel") then
                        reset_confirm_s = 0.0
                        sync_menu_bridge()
                    end
                    vise.ui.same_line()
                    if vise.ui.button("Yes, Reset All") then
                        restore_factory_defaults()
                        sync_menu_bridge()
                    end
                else
                    if vise.ui.button("Restore Factory Defaults...") then
                        reset_confirm_s = 5.0
                        sync_menu_bridge()
                    end
                end
            end
        end, {
            x = 40,
            y = 40,
            w = 340,
            auto_resize = true,
            bg = { 0.08, 0.05, 0.11, 0.92 },
        })

        vise.ui.pop_color(4)
    end)
end

vise.on_unload(function(reason: string)
    live.active = false
    pcall(write_live_snapshot)
    vise.log("discord_rpc: unloaded (" .. tostring(reason) .. ")")
end)

vise.log("discord_rpc: loaded (exporting to scripts/.data/discord_rpc.json)")
