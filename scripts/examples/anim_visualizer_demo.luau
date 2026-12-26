--!strict
-- Live AnimGraph canvas for a four-state machine.
-- F4 hides the HUD. F5 turns on keyboard and pad editing.
-- Copy this file and scripts/lib into the watched scripts folder.
-- The smoke clips live in vise_anim_smoke (static_pose, wave_test, salute_test).

local AnimVisualizer = require("anim_visualizer")

local vis = AnimVisualizer.new({
	title = "ANIM",
	bind_player = true,
	auto_publish = true,
	publish_interval = 0.25,
})

local attached = vis:attach({
	name = "anim_visualizer_demo",
	default = "idle",
	params = {
		do_wave = { type = "trigger" },
		saluting = { type = "boolean", default = false },
		energy = { type = "number", default = 0.2 },
		pace = { type = "number", default = 0 },
	},
	states = {
		idle = {
			dict = "vise_anim_smoke",
			clip = "static_pose",
			loop = true,
			duration = 1.0,
		},
		wave_in = {
			dict = "vise_anim_smoke",
			clip = "wave_test",
			loop = false,
			duration = 1.6,
			blend_in = 0.2,
			blend_out = 0.15,
			ease = "smoothstep",
			upper_body = true,
			pose_overrides = {
				skel_r_upperarm = {
					rot = { x = 0, y = 0, z = 0.38, w = 0.925 },
					weight = 1,
				},
			},
		},
		salute = {
			dict = "vise_anim_smoke",
			clip = "salute_test",
			loop = true,
			duration = 1.3,
			rate = 0.6,
			upper_body = true,
			secondary = true,
		},
		walk = {
			dict = "vise_anim_smoke",
			clip = "static_pose",
			loop = true,
			duration = 0.8,
			rate = 1.4,
		},
	},
	transitions = {
		{
			from = "idle",
			to = "wave_in",
			when = { { param = "do_wave" } },
			priority = 10,
		},
		{
			from = "wave_in",
			to = "idle",
			has_exit_time = true,
			exit_time = 0.92,
		},
		{
			from = "idle",
			to = "walk",
			when = { { param = "pace", op = ">", value = 0.4 } },
			priority = 5,
		},
		{
			from = "walk",
			to = "idle",
			when = { { param = "pace", op = "<=", value = 0.15 } },
		},
		{
			from = "*",
			to = "salute",
			when = {
				{ param = "saluting", op = "==", value = true },
				{ param = "energy", op = ">=", value = 0.5 },
			},
			priority = 30,
		},
		{
			from = "salute",
			to = "idle",
			when = { { param = "saluting", op = "==", value = false } },
		},
	},
})

local watched_mrf = false

local function watch_one_mrf()
	if watched_mrf then
		return
	end
	watched_mrf = true
	local anim = if type(vise) == "table" then vise.anim else nil
	local graph = if type(anim) == "table" then anim.graph else nil
	if type(graph) ~= "table" or type(graph.list) ~= "function" then
		return
	end
	local ok, assets = pcall(graph.list)
	if not ok or type(assets) ~= "table" then
		return
	end
	local asset = assets[1]
	if type(asset) ~= "table" or type(asset.signals) ~= "table" then
		return
	end
	local sig = asset.signals[1]
	if type(sig) ~= "table" or type(sig.name) ~= "string" then
		return
	end
	local kind = if type(sig.kind) == "string" then sig.kind else "bool"
	vis:watch(sig.name, kind, "mrf")
end

if not attached then
	vise.log("anim visualizer demo: graph did not attach")
else
	vise.on_tick(function()
		watch_one_mrf()
	end)
	if not vis:mount() then
		vise.log("anim visualizer demo: hud did not mount")
	end
end
