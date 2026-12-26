-- Example: Roblox R15 Character Swap for Jason (`scripts/examples/ped_rig_roblox.luau`)
-- Requires streamed limb drawables (`roblox_jason_*.zdr` + `.ztyp`) built by
-- `scripts/stream-ped/ped_rig_pack.py --preset roblox_jason` and placed under
-- `<runner>/mods/stream/addon/` (or packaged via `vise.mod.json`).
--
-- Press F9 in-game to toggle the Roblox R15 rig on/off live without restarting.
-- Jason's stock mesh is only hidden once the rig parts load and is restored
-- automatically during cutscenes, character switches, or script unload.

local BodyRig = require("body_rig")

local rig = BodyRig.roblox_r15({
    id = "roblox_jason",
    model_prefix = "roblox_jason",
    target_models = { "player_jason" },
    include_bandana = true,
    include_goatee = true,
    hide_mode = "alpha",
    min_worn_to_hide = 4,
    suspend_in_cutscene = true,
    start_wait = 3,
    log = function(line: string)
        vise.log(line)
    end,
    on_state_change = function(phase: string, worn: number, total: number)
        vise.log(string.format("[roblox_jason] phase=%s (%d/%d parts)", phase, worn, total))
    end,
})

vise.on_tick(function(dt: number)
    if vise.input.just_pressed("F9") then
        local on = rig:toggle()
        vise.log("[roblox_jason] toggled " .. (if on then "ON" else "OFF"))
    end

    rig:update(dt)
end)

vise.on_unload(function(reason: string?)
    rig:remove(reason)
end)
