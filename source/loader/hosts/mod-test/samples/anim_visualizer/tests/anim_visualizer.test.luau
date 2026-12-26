--!strict
local T = require("vise_test")
local AnimGraph = require("anim_graph")
local AnimVisualizer = require("anim_visualizer")

local function machine()
	return {
		name = "viz_test",
		default = "idle",
		params = {
			do_wave = { type = "trigger" },
			energy = { type = "number", default = 0 },
			pace = { type = "number", default = 0 },
			saluting = { type = "boolean", default = false },
		},
		states = {
			idle = {
				dict = "vise_anim_smoke",
				clip = "static_pose",
				loop = true,
				duration = 1,
			},
			wave = {
				dict = "vise_anim_smoke",
				clip = "wave_test",
				loop = false,
				duration = 1,
				blend_in = 0.2,
				ease = "smoothstep",
				pose_overrides = {
					skel_r_upperarm = { rot = { x = 0, y = 0, z = 0.38, w = 0.925 } },
				},
			},
			salute = {
				dict = "vise_anim_smoke",
				clip = "salute_test",
				loop = true,
				upper_body = true,
				duration = 1.3,
			},
			walk = {
				dict = "vise_anim_smoke",
				clip = "static_pose",
				loop = true,
				rate = 1.4,
				duration = 1,
			},
		},
		transitions = {
			{ from = "idle", to = "wave", when = { { param = "do_wave" } }, priority = 10 },
			{ from = "wave", to = "idle", has_exit_time = true, exit_time = 0.9 },
			{ from = "idle", to = "walk", when = { { param = "pace", op = ">", value = 0.4 } } },
			{ from = "walk", to = "idle", when = { { param = "pace", op = "<=", value = 0.15 } } },
			{
				from = "*",
				to = "salute",
				when = {
					{ param = "saluting", op = "==", value = true },
					{ param = "energy", op = ">=", value = 0.5 },
				},
				priority = 30,
			},
			{ from = "salute", to = "idle", when = { { param = "saluting", op = "==", value = false } } },
		},
	}
end

local function node_named(layout: any, name: string): any
	for _, node in ipairs(layout.nodes) do
		if node.name == name then
			return node
		end
	end
	return nil
end

local function overlaps(a: any, b: any): boolean
	return a.x < b.x + b.w and b.x < a.x + a.w and a.y < b.y + b.h and b.y < a.y + a.h
end

local function trace_text(vis: any, needle: string): string?
	for _, row in ipairs(vis:trace()) do
		if type(row.text) == "string" and string.find(row.text, needle, 1, true) ~= nil then
			return row.text
		end
	end
	return nil
end

local function sane(value: any, seen: { [any]: boolean })
	local kind = type(value)
	if kind == "function" or kind == "thread" or kind == "userdata" then
		error("snapshot holds a " .. kind)
	end
	if kind == "number" and (value ~= value or value == math.huge or value == -math.huge) then
		error("snapshot holds a non-finite number")
	end
	if kind ~= "table" then
		return
	end
	if seen[value] then
		error("snapshot cycle")
	end
	seen[value] = true
	for key, item in pairs(value) do
		sane(key, seen)
		sane(item, seen)
	end
	seen[value] = nil
end

local function tap(key: string, vis: any)
	T.hold(key)
	vis:step(0.016)
	T.release(key)
	vis:step(0.016)
end

local function release_input()
	for _, key in ipairs({ "DOWN", "UP", "LEFT", "RIGHT", "ENTER", "TAB", "F4", "F5", "R", "M", "N", "SHIFT" }) do
		T.release(key)
	end
	for _, pad in ipairs({ "DPAD_DOWN", "DPAD_UP", "DPAD_LEFT", "DPAD_RIGHT", "A", "B", "X", "Y", "RB" }) do
		T.pad_release(pad)
	end
	T.pad_axis("LX", 0)
end

local function cleanup(vis: any)
	release_input()
	if vis ~= nil then
		vis:destroy()
	end
	AnimVisualizer.hooks.ui = nil
	AnimVisualizer.hooks.anim = nil
	AnimVisualizer.hooks.input = nil
	AnimVisualizer.hooks.events = nil
	AnimVisualizer.hooks.storage = nil
	AnimVisualizer.hooks.exports = nil
	AnimVisualizer.on_snapshot = nil
	AnimVisualizer.latest = nil
	local hooks = AnimGraph.hooks
	hooks.play = nil
	hooks.stop = nil
	hooks.is_playing = nil
	hooks.pose_set = nil
	hooks.pose_clear = nil
	hooks.ped_exists = nil
	hooks.list_custom = nil
end

T.test("lays out a four-state machine without overlap", function()
	local vis = AnimVisualizer.new({ title = "LAY" })
	T.equal(vis:attach({}), false)
	T.equal(vis:attach(machine()), true)
	local layout = vis:layout()
	local again = vis:layout()
	T.equal(again, layout)
	T.equal(layout.entry, "idle")
	T.equal(#layout.nodes, 4)
	local idle = node_named(layout, "idle")
	local wave = node_named(layout, "wave")
	local walk = node_named(layout, "walk")
	local salute = node_named(layout, "salute")
	T.truthy(idle)
	T.truthy(wave)
	T.truthy(walk)
	T.truthy(salute)
	T.equal(idle.x < wave.x, true)
	T.equal(idle.x < walk.x, true)
	T.equal(wave.x < salute.x, true)
	T.equal(walk.x, wave.x)
	T.equal(walk.y < wave.y, true)
	T.equal(idle.x, 16)
	T.equal(walk.x, 244)
	T.equal(salute.x, 472)
	local nodes = layout.nodes
	for i = 1, #nodes do
		for j = i + 1, #nodes do
			T.equal(overlaps(nodes[i], nodes[j]), false, nodes[i].name .. " overlaps " .. nodes[j].name)
		end
	end
	cleanup(vis)
end)

T.test("records transition traces with event labels", function()
	local vis = AnimVisualizer.new()
	T.equal(vis:attach(machine()), true)
	T.equal(vis:fire("do_wave"), true)
	vis:step(0.18)
	T.equal(trace_text(vis, "idle -> wave"), "idle -> wave [evt:do_wave] 180ms")
	T.truthy(trace_text(vis, "fire do_wave"))
	local snap = vis:snapshot()
	T.equal(snap.active.state, "wave")
	T.equal(snap.last_transition.from, "idle")
	T.equal(snap.last_transition.to, "wave")
	cleanup(vis)
end)

T.test("watches and mutates bool float and trigger signals", function()
	local vis = AnimVisualizer.new()
	T.equal(vis:attach(machine()), true)
	T.equal(vis:set_signal("energy", 1.5), true)
	T.near(vis:get_signal("energy"), 1.5)
	T.equal(vis:set_signal("energy", 1.6), true)
	T.equal(vis:set_signal("saluting", true), true)
	T.equal(vis:get_signal("saluting"), true)
	vis:step(0.05)
	local energy = vis._watches.energy
	T.truthy(energy)
	T.equal(energy.count >= 2, true)
	T.equal(vis:watch("badge", "bool"), true)
	T.equal(vis:get_signal("badge"), nil)
	T.equal(vis:unwatch("badge"), true)
	T.equal(vis:unwatch("badge"), false)
	T.truthy(trace_text(vis, "energy 1.50 -> 1.60"))
	T.truthy(trace_text(vis, "saluting true -> false") == nil)
	vis:set_signal("saluting", false)
	T.truthy(trace_text(vis, "saluting true -> false"))
	cleanup(vis)
end)

T.test("serializes a snapshot and publishes it", function()
	local vis = AnimVisualizer.new({ title = "SNAP" })
	T.equal(vis:attach(machine()), true)
	local snap = vis:snapshot()
	T.equal(snap.schema, "vise.anim_visualizer.snapshot.v1")
	T.equal(snap.name, "SNAP")
	T.equal(snap.active.state, "idle")
	T.equal(snap.running, true)
	sane(snap, {})
	local json = vis:snapshot_json()
	T.equal(string.sub(json, 1, 1), "{")
	T.truthy(string.find(json, "vise.anim_visualizer.snapshot.v1", 1, true))
	T.truthy(string.find(json, "idle", 1, true))
	local seen: any = nil
	AnimVisualizer.on_snapshot = function(payload: any)
		seen = payload
	end
	local published = vis:publish()
	T.equal(seen.schema, published.schema)
	T.equal(AnimVisualizer.latest.active.state, "idle")
	local events = T.events("anim_visualizer:snapshot")
	T.equal(#events >= 1, true)
	T.equal(events[1].payload.schema, "vise.anim_visualizer.snapshot.v1")
	local saved = vise.storage.get("anim_visualizer.snapshot")
	T.truthy(saved)
	T.equal(saved.schema, "vise.anim_visualizer.snapshot.v1")
	cleanup(vis)
end)

T.test("draws through the hud and survives a missing overlay", function()
	local vis = AnimVisualizer.new()
	T.equal(vis:attach(machine()), true)
	T.equal(vis:draw(), false)
	local calls: { string } = {}
	local mode = "ok"
	local ui = {
		viewport_size = function()
			return 1920, 1080
		end,
		draw_rect_gradient = function()
			table.insert(calls, "draw_rect_gradient")
			if mode == "throw" then
				error("gradient down")
			end
			return mode ~= "fallback"
		end,
		draw_text_px = function()
			table.insert(calls, "draw_text_px")
			return true
		end,
		measure_text_px = function()
			table.insert(calls, "measure_text_px")
			return 48, 16
		end,
		push_clip_rect = function()
			table.insert(calls, "push_clip_rect")
		end,
		pop_clip_rect = function()
			table.insert(calls, "pop_clip_rect")
		end,
		draw_rect = function()
			table.insert(calls, "draw_rect")
		end,
		draw_rect_outline = function()
			table.insert(calls, "draw_rect_outline")
		end,
		draw_line = function()
			table.insert(calls, "draw_line")
		end,
		draw_text = function()
			table.insert(calls, "draw_text")
		end,
	}
	AnimVisualizer.hooks.ui = ui
	T.equal(vis:draw(), true)
	local function saw(name: string): boolean
		for _, call_name in ipairs(calls) do
			if call_name == name then
				return true
			end
		end
		return false
	end
	T.equal(saw("push_clip_rect"), true)
	T.equal(saw("pop_clip_rect"), true)
	T.equal(saw("draw_rect_gradient"), true)
	T.equal(saw("draw_text_px"), true)
	T.equal(saw("measure_text_px"), true)
	table.clear(calls)
	mode = "fallback"
	T.equal(vis:draw(), true)
	T.equal(saw("draw_rect_gradient"), true)
	T.equal(saw("draw_rect"), true)
	mode = "throw"
	T.equal(vis:draw(), false)
	mode = "ok"
	vis:set_visible(false)
	table.clear(calls)
	T.equal(vis:draw(), false)
	T.equal(#calls, 0)
	vis:set_visible(true)
	T.equal(vis:draw(), true)
	cleanup(vis)
	T.equal(vis:draw(), false)
end)

T.test("scrubs pose weights and resets them", function()
	local sets: { any } = {}
	local clears = 0
	-- A ped with no real clip would otherwise end the one-shot on the first tick.
	AnimGraph.hooks.is_playing = function()
		return true
	end
	AnimVisualizer.hooks.anim = {
		pose = {
			set = function(ped: any, bone: any, opts: any)
				table.insert(sets, { ped = ped, bone = bone, weight = opts.weight })
				return true
			end,
			clear = function(_ped: any)
				clears += 1
				return true
			end,
		},
	}
	local vis = AnimVisualizer.new()
	T.equal(vis:attach(machine()), true)
	T.equal(vis:set_ped(7), true)
	T.equal(vis:jump("wave"), true)
	T.equal(vis:snapshot().active.state, "wave")
	T.equal(vis:snapshot().clip.name, "wave_test")
	T.equal(vis:snapshot().clip.dict, "vise_anim_smoke")
	T.equal(vis:snapshot().clip.ease, "smoothstep")
	T.near(vis:snapshot().clip.blend, 0)
	T.equal(vis:set_pose_weight("skel_r_upperarm", 0.4), true)
	T.near(vis:snapshot().pose[1].weight, 0.4)
	T.equal(vis:snapshot().pose[1].bone, "skel_r_upperarm")
	T.equal(vis:mute("skel_r_upperarm", true), true)
	T.near(vis:snapshot().pose[1].weight, 0)
	T.equal(vis:snapshot().pose[1].muted, true)
	T.equal(vis:solo("skel_r_upperarm", true), true)
	T.equal(vis:snapshot().pose[1].solo, true)
	local before = #sets
	T.equal(vis:reset_pose(), true)
	T.equal(clears >= 1, true)
	T.equal(#sets > before, true)
	T.near(sets[#sets].weight, 1)
	T.equal(sets[#sets].bone, "skel_r_upperarm")
	T.equal(sets[#sets].ped, 7)
	T.near(vis:snapshot().pose[1].weight, 1)
	T.equal(vis:snapshot().pose[1].muted, false)
	vis:step(0.1)
	T.equal(vis:snapshot().active.state, "wave")
	T.near(vis:snapshot().clip.blend, 0.5, 0.02)
	cleanup(vis)
end)

T.test("interactive keys jump state and toggle signals", function()
	local vis = AnimVisualizer.new()
	T.equal(vis:attach(machine()), true)
	vis:set_interactive(true)
	tap("DOWN", vis)
	tap("DOWN", vis)
	T.equal(vis:selection().id, "wave")
	tap("ENTER", vis)
	T.equal(vis:snapshot().active.state, "wave")
	T.truthy(trace_text(vis, "[jump]"))
	tap("TAB", vis)
	T.equal(vis:selection().id, "do_wave")
	tap("DOWN", vis)
	T.equal(vis:selection().id, "energy")
	tap("RIGHT", vis)
	T.near(vis:get_signal("energy"), 0.05)
	T.pad_axis("LX", 0.8)
	vis:step(0.016)
	T.pad_axis("LX", 0)
	T.near(vis:get_signal("energy"), 0.1)
	tap("DOWN", vis)
	tap("DOWN", vis)
	T.equal(vis:selection().id, "saluting")
	tap("ENTER", vis)
	T.equal(vis:get_signal("saluting"), true)
	cleanup(vis)

	local pad = AnimVisualizer.new()
	T.equal(pad:attach(machine()), true)
	pad:set_interactive(true)
	T.pad_hold("DPAD_DOWN")
	pad:step(0.016)
	T.pad_release("DPAD_DOWN")
	pad:step(0.016)
	T.equal(pad:selection().id, "walk")
	cleanup(pad)
end)

T.test("reads mounted mrf blackboard values", function()
	local store: { [string]: boolean } = { IsAiming = true }
	AnimVisualizer.hooks.anim = {
		graph = {
			list = function()
				return {
					{ name = "move_test", version = 19, state_count = 4, signal_count = 2 },
				}
			end,
			get_bool = function(_ped: any, name: string)
				return store[name] == true
			end,
			set_bool = function(_ped: any, name: string, value: boolean)
				store[name] = value
				return true
			end,
		},
	}
	local vis = AnimVisualizer.new()
	T.equal(vis:attach(machine()), true)
	T.equal(vis:watch("IsAiming", "bool", "mrf"), true)
	T.equal(vis:set_ped(7), true)
	vis:step(0.016)
	T.equal(vis:get_signal("IsAiming"), true)
	T.equal(vis:set_signal("IsAiming", false), true)
	T.equal(vis:get_signal("IsAiming"), false)
	T.equal(store.IsAiming, false)
	local snap = vis:snapshot()
	T.equal(snap.mrf[1].name, "move_test")
	T.equal(snap.mrf[1].version, 19)
	T.equal(snap.mrf[1].state_count, 4)
	T.equal(snap.mrf[1].signal_count, 2)
	cleanup(vis)
end)
