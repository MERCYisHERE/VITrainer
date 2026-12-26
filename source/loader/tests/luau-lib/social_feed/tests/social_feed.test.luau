--!strict
local T = require("vise_test")
local SocialFeed = require("social_feed")

vise.on_tick(function(dt: number)
	SocialFeed.tick(dt)
end)

local function must_profile(spec: any)
	local profile, err = SocialFeed.profile(spec)
	if profile == nil then
		T.fail(err or "profile")
	end
	return profile
end

local function must_post(profile: any, spec: any)
	local post, err = profile:post(spec)
	if post == nil then
		T.fail(err or "post")
	end
	return post
end

local function find_bus(kind: string, action: string?): any
	for _, event in T.events("vise.social_feed") :: { any } do
		local payload = event.payload
		if type(payload) == "table" and payload.kind == kind then
			if action == nil or payload.action == action then
				return payload
			end
		end
	end
	return nil
end

T.test("rejects a profile, post, or comment that is missing required fields", function()
	SocialFeed.clear()
	local missing_id, id_err = SocialFeed.profile({ handle = "ann", name = "Ann" })
	T.equal(missing_id, nil)
	T.truthy(type(id_err) == "string")
	local missing_handle, handle_err = SocialFeed.profile({ id = "a", name = "Ann" })
	T.equal(missing_handle, nil)
	T.truthy(type(handle_err) == "string")
	local missing_name, name_err = SocialFeed.profile({ id = "a", handle = "ann" })
	T.equal(missing_name, nil)
	T.truthy(type(name_err) == "string")
	local profile = must_profile({ id = "a", handle = "@Ann", name = "Ann" })
	local missing_caption, caption_err = profile:post({})
	T.equal(missing_caption, nil)
	T.equal(caption_err, "caption required")
	local post = must_post(profile, { id = "p", caption = "hello" })
	local missing_text, text_err = post:add_comment({})
	T.equal(missing_text, nil)
	T.equal(text_err, "text required")
end)

T.test("profile fields, followers, contact link, and follow flag", function()
	SocialFeed.clear()
	local profile = must_profile({
		id = "sam",
		handle = "@SamOrtega",
		name = "Sam Ortega",
		bio = "Ocean Drive",
		verified = true,
		followers = 10,
		following = 2,
	})
	T.equal(profile.handle, "samortega")
	T.equal(profile.name, "Sam Ortega")
	T.equal(profile.bio, "Ocean Drive")
	T.equal(profile.verified, true)
	T.equal(profile.followers, 10)
	T.truthy(profile:set_followers(12, 4))
	T.equal(profile.followers, 12)
	T.equal(profile.following, 4)
	T.equal(profile:set_followers(-1), false)
	T.equal(profile.followers, 12)
	T.equal(profile:set_followers(3, -2), false)
	T.equal(profile.followers, 12)
	T.equal(profile.following, 4)
	T.truthy(profile:link_contact(7))
	T.equal(profile.contact_id, 7)
	T.equal(profile:link_contact(0), false)
	T.equal(profile.contact_id, 7)
	T.truthy(profile:link_contact(nil))
	T.equal(profile.contact_id, nil)
	T.truthy(profile:set_followed(false))
	T.equal(profile.followed, false)
end)

T.test("seed comments do not notify, added comments do, and copies stay detached", function()
	SocialFeed.clear()
	local fired = 0
	local profile = must_profile({ id = "a", handle = "ann", name = "Ann" })
	local post = must_post(profile, {
		id = "p",
		caption = "caption",
		comments = { { text = "seed", author_name = "Ann", author_handle = "ann" } },
		on_comment = function()
			fired += 1
		end,
	})
	T.equal(fired, 0)
	T.equal(#post:get_comments(), 1)
	local copy = post:get_comments()
	copy[1].text = "mutated"
	T.equal(post:get_comments()[1].text, "seed")
	local added = post:add_comment({ text = "hi", author_name = "Jay", author_handle = "jay" })
	T.truthy(added ~= nil)
	T.equal(fired, 1)
	T.equal(#post:get_comments(), 2)
	T.equal(post:get_comments()[2].text, "hi")
end)

T.test("like toggles once and a removed post ignores later likes", function()
	SocialFeed.clear()
	local hits = 0
	local last_liked = false
	local profile = must_profile({ id = "a", handle = "ann", name = "Ann" })
	local post = must_post(profile, {
		id = "p",
		caption = "caption",
		likes = 5,
		liked = false,
		on_like = function(liked: boolean, handle: any)
			hits += 1
			last_liked = liked
			T.equal(handle.id, "p")
			T.equal(handle.likes, if liked then 6 else 5)
		end,
	})
	T.equal(post:like(true), true)
	T.equal(post.likes, 6)
	T.equal(post.liked, true)
	T.equal(post:like(true), true)
	T.equal(post.likes, 6)
	T.equal(hits, 1)
	T.equal(post:like(false), true)
	T.equal(post.likes, 5)
	T.equal(post.liked, false)
	T.equal(hits, 2)
	T.equal(last_liked, false)
	T.truthy(post:remove())
	T.equal(post:like(true), false)
	T.equal(hits, 2)
end)

T.test("removing a profile drops its posts and a removed handle is inert", function()
	SocialFeed.clear()
	local profile = must_profile({ id = "a", handle = "ann", name = "Ann" })
	local other = must_profile({ id = "b", handle = "bob", name = "Bob" })
	local kept = must_post(other, { id = "keep", caption = "stay" })
	local dropped = must_post(profile, { id = "gone", caption = "bye" })
	T.truthy(profile:remove())
	T.equal(profile:post({ caption = "nope" }), nil)
	T.equal(dropped:like(true), false)
	T.equal(#SocialFeed.posts("for_you"), 1)
	T.equal(SocialFeed.posts("for_you")[1].id, "keep")
	T.truthy(kept:remove())
	T.equal(#SocialFeed.posts("for_you"), 0)
	T.equal(kept:remove(), false)
end)

T.test("tabs, follow, save, and the comment preview cap", function()
	SocialFeed.clear()
	SocialFeed.configure({
		title = "Night Feed",
		accent = { 255, 20, 80 },
		card_style = "compact",
		max_visible_comments = 99,
		background = { 0.1, 0.1, 0.12, 1 },
		tabs = {
			{ id = "for_you", label = "For You", kind = "all" },
			{ id = "following", label = "Following", kind = "following" },
			{ id = "saved", label = "Saved", kind = "saved" },
			{ id = "night", label = "Night", tag = "night" },
		},
	})
	T.equal(SocialFeed.state().title, "Night Feed")
	T.equal(SocialFeed.state().card_style, "compact")
	T.equal(SocialFeed.state().max_visible_comments, 8)
	SocialFeed.configure({ max_visible_comments = -3 })
	T.equal(SocialFeed.state().max_visible_comments, 0)
	SocialFeed.configure({ max_visible_comments = 1 })
	local ann = must_profile({ id = "a", handle = "ann", name = "Ann" })
	local bob = must_profile({ id = "b", handle = "bob", name = "Bob" })
	T.truthy(bob:set_followed(false))
	local night = must_post(ann, {
		id = "night1",
		caption = "rooftop",
		tags = { "night" },
		comments = { { text = "one" }, { text = "two" } },
	})
	local day = must_post(bob, { id = "day1", caption = "dock" })
	T.equal(#SocialFeed.posts("for_you"), 2)
	T.equal(#SocialFeed.posts("following"), 1)
	T.equal(SocialFeed.posts("following")[1].id, "night1")
	T.equal(#SocialFeed.posts("night"), 1)
	T.equal(SocialFeed.posts("night")[1].id, "night1")
	T.truthy(day:save(true))
	T.equal(#SocialFeed.posts("saved"), 1)
	T.equal(SocialFeed.posts("saved")[1].id, "day1")
	T.equal(#night:get_comments(), 2)
	T.equal(SocialFeed.state().max_visible_comments, 1)
end)

T.test("navigation opens a post, a profile, a preset reply, and a typed comment", function()
	SocialFeed.clear()
	SocialFeed.configure({
		mod_id = "test_a",
		player_name = "Jason",
		player_handle = "jason",
		player_id = "jason",
	})
	SocialFeed.mount()
	T.truthy(SocialFeed.open())
	local fired = 0
	local last_text = ""
	local ann = must_profile({ id = "a", handle = "ann", name = "Ann", verified = true })
	local bob = must_profile({ id = "b", handle = "bob", name = "Bob" })
	must_post(ann, {
		id = "old",
		caption = "older",
		timestamp = 10,
		reply_choices = { "Nice", "Wow" },
		on_comment = function(comment: any)
			fired += 1
			last_text = comment.text
			T.equal(comment.is_player, true)
		end,
	})
	must_post(bob, {
		id = "new",
		caption = "newer",
		timestamp = 20,
		reply_choices = { "Hey" },
	})
	local rows = SocialFeed.rows()
	T.equal(rows[1].kind, "post")
	T.equal(rows[1].id, "new")
	T.equal(rows[2].id, "old")
	SocialFeed.move(1)
	T.equal(SocialFeed.state().index, 2)
	T.truthy(SocialFeed.activate())
	T.equal(SocialFeed.state().view, "post")
	T.truthy(SocialFeed.state().post_key ~= nil)
	SocialFeed.back()
	T.equal(SocialFeed.state().view, "feed")
	T.truthy(SocialFeed.focus_kind("post", 1))
	T.truthy(SocialFeed.quick("author"))
	T.equal(SocialFeed.state().part, "author")
	T.truthy(SocialFeed.activate())
	T.equal(SocialFeed.state().view, "profile")
	SocialFeed.back()
	T.truthy(SocialFeed.focus_kind("post", 2))
	T.truthy(SocialFeed.activate())
	T.equal(SocialFeed.state().view, "post")
	T.truthy(SocialFeed.focus_kind("reply", 1))
	T.truthy(SocialFeed.activate())
	T.equal(fired, 1)
	T.equal(last_text, "Nice")
	local after_reply = SocialFeed.posts("for_you")
	local old_post: any = nil
	for _, post in after_reply do
		if post.id == "old" then
			old_post = post
		end
	end
	T.truthy(old_post ~= nil)
	T.equal(old_post:get_comments()[1].is_player, true)
	T.truthy(SocialFeed.focus_kind("write", 1))
	T.truthy(SocialFeed.activate())
	T.equal(SocialFeed.state().view, "compose")
	T.truthy(SocialFeed.compose_type("yo"))
	T.truthy(SocialFeed.compose_submit())
	T.equal(SocialFeed.state().view, "post")
	T.equal(fired, 2)
	T.equal(last_text, "yo")
	T.equal(#old_post:get_comments(), 2)
end)

T.test("call and text emit once and an unlinked profile has no buttons", function()
	SocialFeed.clear()
	SocialFeed.configure({ mod_id = "test_a" })
	SocialFeed.mount()
	T.truthy(SocialFeed.open())
	local calls = 0
	local texts = 0
	local sam = must_profile({
		id = "sam",
		handle = "sam",
		name = "Sam",
		contact_id = 7,
		on_call = function()
			calls += 1
		end,
		on_text = function()
			texts += 1
		end,
	})
	must_post(sam, { id = "p", caption = "hi", timestamp = 5 })
	T.truthy(SocialFeed.quick("author"))
	T.truthy(SocialFeed.activate())
	T.equal(SocialFeed.state().view, "profile")
	T.clear_events()
	T.truthy(SocialFeed.focus_kind("call", 1))
	T.truthy(SocialFeed.activate())
	local call_events = T.events("vise.phone.open_contact_call") :: { any }
	T.equal(#call_events, 1)
	T.equal(call_events[1].payload.contact_id, 7)
	T.equal(call_events[1].payload.profile_id, "sam")
	T.equal(call_events[1].payload.handle, "sam")
	T.equal(call_events[1].payload.name, "Sam")
	T.equal(calls, 1)
	T.truthy(SocialFeed.focus_kind("message", 1))
	T.truthy(SocialFeed.activate())
	local sms_events = T.events("vise.phone.open_contact_sms") :: { any }
	T.equal(#sms_events, 1)
	T.equal(texts, 1)
	SocialFeed.back()
	local dre = must_profile({ id = "dre", handle = "dre", name = "Dre" })
	must_post(dre, { id = "d", caption = "dock", timestamp = 9 })
	T.truthy(SocialFeed.focus_post("d"))
	T.truthy(SocialFeed.quick("author"))
	T.truthy(SocialFeed.activate())
	T.equal(SocialFeed.state().view, "profile")
	local buttons = false
	for _, row in SocialFeed.rows() do
		if row.kind == "call" or row.kind == "message" then
			buttons = true
		end
	end
	T.equal(buttons, false)
end)

T.test("remote posts join the feed and an inbound like or comment hits the owner", function()
	SocialFeed.clear()
	SocialFeed.configure({ mod_id = "test_a" })
	SocialFeed.mount()
	T.truthy(SocialFeed.open())
	T.clear_events()
	vise.events.emit("vise.social_feed", {
		v = 1,
		kind = "profile_put",
		owner = "mod_b",
		profile = {
			id = "bea",
			handle = "bea",
			name = "Bea",
			bio = "",
			verified = false,
			followers = 1,
			following = 1,
			followed = true,
		},
	})
	vise.events.emit("vise.social_feed", {
		v = 1,
		kind = "post_put",
		owner = "mod_b",
		post = {
			id = "remote1",
			profile_id = "bea",
			caption = "from b",
			timestamp = 30,
			likes = 2,
			liked = false,
			seq = 4,
			comment_count = 0,
		},
	})
	T.equal(#SocialFeed.posts("for_you"), 1)
	T.equal(SocialFeed.posts("for_you")[1].id, "remote1")
	T.clear_events()
	T.truthy(SocialFeed.quick("like"))
	T.equal(SocialFeed.posts("for_you")[1].liked, true)
	T.equal(SocialFeed.posts("for_you")[1].likes, 3)
	local action = find_bus("action", "like")
	T.truthy(action ~= nil)
	T.equal(action.to, "mod_b")
	T.equal(action.liked, true)
	T.equal(action.post_id, "remote1")
	vise.events.emit("vise.social_feed", { v = 1, kind = "bye", owner = "mod_b" })
	T.equal(#SocialFeed.posts("for_you"), 0)

	local hits = 0
	local profile = must_profile({ id = "a", handle = "ann", name = "Ann" })
	local post = must_post(profile, {
		id = "local1",
		caption = "ours",
		likes = 1,
		liked = false,
		on_like = function(liked: boolean)
			hits += 1
			T.equal(liked, true)
		end,
		on_comment = function(comment: any)
			T.equal(comment.author_name, "Bea")
			T.equal(comment.text, "from b")
		end,
	})
	T.clear_events()
	vise.events.emit("vise.social_feed", {
		v = 1,
		kind = "action",
		owner = "mod_b",
		to = "test_a",
		action = "like",
		post_id = "local1",
		liked = true,
	})
	T.equal(post.likes, 2)
	T.equal(post.liked, true)
	T.equal(hits, 1)
	vise.events.emit("vise.social_feed", {
		v = 1,
		kind = "action",
		owner = "mod_b",
		to = "test_a",
		action = "comment",
		post_id = "local1",
		text = "from b",
		author_name = "Bea",
		author_handle = "bea",
		author_id = "bea",
	})
	T.equal(post:get_comments()[1].text, "from b")
	T.equal(post:get_comments()[1].author_handle, "bea")
end)

T.test("the lowest mounted owner is the host", function()
	SocialFeed.clear()
	SocialFeed.configure({ mod_id = "test_a" })
	SocialFeed.mount()
	T.equal(SocialFeed.state().host, true)
	T.equal(SocialFeed.state().mounted, true)
	vise.events.emit("vise.social_feed", { v = 1, kind = "host", owner = "aaa", on = true })
	T.equal(SocialFeed.state().host, false)
	T.equal(SocialFeed.state().mounted, true)
	T.equal(SocialFeed.open(), false)
	vise.events.emit("vise.social_feed", { v = 1, kind = "bye", owner = "aaa" })
	T.equal(SocialFeed.state().host, true)
	T.truthy(SocialFeed.open())
end)

T.test("likes and player comments survive clear when persist is on", function()
	vise.storage.remove("sf_persist_case")
	SocialFeed.clear()
	SocialFeed.configure({
		persist = true,
		storage_key = "sf_persist_case",
		mod_id = "test_a",
		player_name = "Jason",
		player_handle = "jason",
		player_id = "jason",
	})
	local profile = must_profile({ id = "a", handle = "ann", name = "Ann" })
	local post = must_post(profile, { id = "p1", caption = "hi", likes = 3, liked = false })
	T.truthy(post:like(true))
	local comment = post:add_comment({ text = "nice", is_player = true })
	T.truthy(comment ~= nil)
	local blob = vise.storage.get("sf_persist_case")
	T.truthy(type(blob) == "table")
	T.equal(blob.liked.p1, true)
	SocialFeed.clear()
	local kept = vise.storage.get("sf_persist_case")
	T.truthy(type(kept) == "table")
	T.equal(kept.liked.p1, true)
	SocialFeed.configure({
		persist = true,
		storage_key = "sf_persist_case",
		mod_id = "test_a",
		player_name = "Jason",
		player_handle = "jason",
		player_id = "jason",
	})
	local again_profile = must_profile({ id = "a", handle = "ann", name = "Ann" })
	local again = must_post(again_profile, { id = "p1", caption = "hi", likes = 3, liked = false })
	T.equal(again.liked, true)
	T.equal(again.likes, 4)
	local restored = again:get_comments()
	T.equal(#restored, 1)
	T.equal(restored[1].text, "nice")
	T.equal(restored[1].is_player, true)
	vise.storage.remove("sf_persist_case")
end)

T.test("draw covers the feed, a post, a profile, and the composer", function()
	SocialFeed.clear()
	SocialFeed.configure({ mod_id = "test_a", title = "Snap", card_style = "photo" })
	SocialFeed.mount()
	T.truthy(SocialFeed.open())
	SocialFeed.draw()
	local profile = must_profile({
		id = "a",
		handle = "ann",
		name = "Ann Vale",
		bio = "Hello",
		verified = true,
		contact_id = 3,
		followers = 1200,
		following = 4,
	})
	must_post(profile, {
		id = "pic",
		caption = "file",
		image = "examples/ui_kit_examples/sky_clear.png",
		location = "Ocean Drive",
		comments = { { text = "hi", author_name = "Ann" } },
	})
	must_post(profile, {
		id = "uv",
		caption = "atlas",
		image_uv = { 0, 0, 0.2, 0.2 },
		timestamp = 2,
	})
	must_post(profile, { id = "none", caption = "empty frame", timestamp = 1 })
	SocialFeed.draw()
	T.truthy(SocialFeed.activate())
	SocialFeed.draw()
	T.truthy(SocialFeed.focus_kind("author", 1))
	T.truthy(SocialFeed.activate())
	T.equal(SocialFeed.state().view, "profile")
	SocialFeed.draw()
	SocialFeed.back()
	T.truthy(SocialFeed.focus_kind("write", 1))
	T.truthy(SocialFeed.activate())
	T.equal(SocialFeed.state().view, "compose")
	SocialFeed.compose_type("hi")
	SocialFeed.draw()
	SocialFeed.configure({ card_style = "list" })
	SocialFeed.back()
	SocialFeed.draw()
	SocialFeed.configure({ card_style = "compact" })
	SocialFeed.draw()
end)

T.test("a repeated id keeps the handle and updates the caption", function()
	SocialFeed.clear()
	local profile = must_profile({ id = "a", handle = "ann", name = "Ann" })
	local first = must_post(profile, { id = "p", caption = "one" })
	local second = must_post(profile, { id = "p", caption = "two" })
	T.equal(first.caption, "two")
	T.equal(second.caption, "two")
	T.equal(#SocialFeed.posts(), 1)
end)

T.test("down on the feed moves the highlight", function()
	SocialFeed.clear()
	SocialFeed.configure({ mod_id = "test_a" })
	SocialFeed.mount()
	T.truthy(SocialFeed.open())
	local profile = must_profile({ id = "a", handle = "ann", name = "Ann" })
	must_post(profile, { id = "p1", caption = "one", timestamp = 1 })
	must_post(profile, { id = "p2", caption = "two", timestamp = 2 })
	T.equal(SocialFeed.state().index, 1)
	T.equal(SocialFeed.rows()[1].id, "p2")
	T.press("DOWN")
	T.wait(500)
	T.equal(SocialFeed.state().index, 2)
	SocialFeed.move(-1)
	T.equal(SocialFeed.state().index, 1)
end)
