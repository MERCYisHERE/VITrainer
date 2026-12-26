--!strict
-- Snapmatic-style phone feed. Two profiles, three posts, comments, and replies.
-- Sam Ortega is linked to a phone contact from the tick once the phone bridge is up.
-- F8 opens a preview even when the phone is closed. Other examples also bind F8
-- (world_director advances the clock, native_inspector cycles bookmarks).
--
-- Copy this file and `lib/social_feed.luau` into the scripts folder.
-- The overlay has to be enabled (`enable_overlay = true` in vise.ini).

local SocialFeed = require("social_feed")

local function now_seconds(): number
	local ok, value = pcall(function()
		return vise.time.now()
	end)
	if ok and type(value) == "number" then
		return value
	end
	return 0
end

local function short_log(message: string)
	if #message > 180 then
		message = string.sub(message, 1, 180)
	end
	vise.log(message)
end

SocialFeed.configure({
	title = "Snapmatic",
	accent = { 0.93, 0.22, 0.48, 1 },
	card_style = "photo",
	max_visible_comments = 2,
	persist = true,
	mod_id = "snapmatic_demo",
	icon_path = "examples/ui_kit_examples/icon_heart.png",
	open_key = "F8",
	player = { id = "jason", handle = "jason", name = "Jason" },
	tabs = {
		{ id = "for_you", label = "For You", kind = "all" },
		{ id = "following", label = "Following", kind = "following" },
		{ id = "saved", label = "Saved", kind = "saved" },
		{ id = "night", label = "Night", tag = "night" },
	},
})

local now = now_seconds()

local sam = SocialFeed.profile({
	id = "sam",
	handle = "@SamOrtega",
	name = "Sam Ortega",
	bio = "Ocean Drive after dark. Vice City, always.",
	avatar = "examples/ui_kit_examples/contact.png",
	banner = "examples/ui_kit_examples/banner.png",
	verified = true,
	followers = 12840,
	following = 340,
	on_call = function()
		short_log("snap call Sam Ortega")
	end,
	on_text = function()
		short_log("snap text Sam Ortega")
	end,
})

local dre = SocialFeed.profile({
	id = "dre",
	handle = "dremars",
	name = "Dre Marsh",
	bio = "Port Gellhorn docks. Boats, cranes, bad coffee.",
	avatar = "examples/ui_kit_examples/icon_pin.png",
	verified = false,
	followers = 860,
	following = 120,
})

if sam ~= nil then
	sam:post({
		id = "ocean",
		image = "examples/ui_kit_examples/sky_sunset.png",
		caption = "Last light on Ocean Drive. The water goes copper and then it's gone.",
		location = "Ocean Drive",
		timestamp = now - 3600,
		likes = 248,
		comments = {
			{ author_handle = "dremars", author_name = "Dre Marsh", text = "Save me a spot on the wall." },
			{ author_handle = "mira", author_name = "Mira", text = "That sky is unreal." },
		},
		reply_choices = { "Wish I was there", "Ocean Drive hits different", "Sending this to the group" },
		on_like = function(liked: boolean, post: any)
			short_log("snap like " .. tostring(post.id) .. " " .. tostring(liked))
		end,
		on_comment = function(comment: any, post: any)
			short_log("snap comment " .. tostring(post.id) .. " " .. string.sub(tostring(comment.text), 1, 48))
		end,
	})
	sam:post({
		id = "roof",
		image = "examples/ui_kit_examples/sky_night.png",
		caption = "Rooftop, Vice City. The grid looks like it was poured out of a glass.",
		location = "Vice City",
		timestamp = now - 7200,
		likes = 512,
		tags = { "night" },
		comments = {
			{ author_name = "Nia", author_handle = "nia", text = "Stay up there." },
		},
		reply_choices = { "The city looks small", "Coming up", "Night shift" },
		on_like = function(liked: boolean, post: any)
			short_log("snap like " .. tostring(post.id) .. " " .. tostring(liked))
		end,
		on_comment = function(comment: any, post: any)
			short_log("snap comment " .. tostring(post.id) .. " " .. string.sub(tostring(comment.text), 1, 48))
		end,
	})
end

if dre ~= nil then
	dre:post({
		id = "dock",
		image = "examples/ui_kit_examples/sky_clear.png",
		caption = "Port Gellhorn before the shift. Cranes up, coffee down.",
		location = "Port Gellhorn",
		timestamp = now - 5400,
		likes = 96,
		comments = {
			{ author_name = "Sam Ortega", author_handle = "samortega", text = "Bring the good thermos.", verified = true },
			{ author_name = "Dockhand", author_handle = "dock", text = "Gate 4 is open." },
		},
		reply_choices = { "On my way", "Save a cup", "Rough water today" },
		on_like = function(liked: boolean, post: any)
			short_log("snap like " .. tostring(post.id) .. " " .. tostring(liked))
		end,
		on_comment = function(comment: any, post: any)
			short_log("snap comment " .. tostring(post.id) .. " " .. string.sub(tostring(comment.text), 1, 48))
		end,
	})
end

SocialFeed.mount()
short_log("Snapmatic ready")

local linked = false
local elapsed = 0
local next_contact = 0.4

vise.on_tick(function(dt: number)
	elapsed += dt
	if not linked and sam ~= nil and elapsed >= next_contact then
		next_contact = elapsed + 2
		local gui = (vise :: any).gameui
		if type(gui) == "table" and type(gui.available) == "function" and type(gui.phone) == "table" then
			local ready_ok, ready = pcall(gui.available)
			if ready_ok and ready == true and type(gui.phone.contact_add) == "function" then
				local add_ok, id = pcall(gui.phone.contact_add, "Sam Ortega", "Snapmatic", nil, nil, true)
				if add_ok and type(id) == "number" then
					sam:link_contact(id)
					linked = true
					short_log("snap linked Sam Ortega")
				end
			end
		end
	end
	SocialFeed.tick(dt)
end)

vise.ui.on_hud(function()
	SocialFeed.draw()
end)
