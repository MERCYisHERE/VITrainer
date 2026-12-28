--!strict
local T = require("vise_test")
local PhoneComms = require("phone_comms")

local function fresh()
    PhoneComms.clear()
    T.clear_events()
end

T.test("contact registers, rejects a bad name, and refreshes the same thread", function()
    fresh()
    T.equal(PhoneComms.contact({ name = "" }), nil)
    T.equal(PhoneComms.contact({ name = "\n\t" }), nil)
    T.equal(PhoneComms.contact({ id = "x", name = "\0" }), nil)

    local sam = PhoneComms.contact({ id = "sam", name = "Sam", subtitle = "Pal" })
    T.truthy(sam)
    T.equal(sam.id, "sam")
    T.equal(sam.name, "Sam")
    T.truthy(PhoneComms.find("sam") == sam)
    T.equal(PhoneComms.find("missing"), nil)

    local added = T.events("vise.phone.contact_added")
    T.truthy(#added >= 1)
    T.equal(added[1].payload.id, "sam")
    T.equal(added[1].payload.name, "Sam")

    sam:send_text("one", { silent = true })
    local again = PhoneComms.contact({ id = "sam", name = "Samantha", subtitle = "Handler" })
    T.truthy(again == sam)
    T.equal(sam.name, "Samantha")
    T.equal(sam.subtitle, "Handler")
    T.equal(#sam:get_thread(), 1)
    T.equal(sam:get_thread()[1].text, "one")
end)

T.test("send_text stores a copy, an unread count, and sms_received", function()
    fresh()
    local lee = PhoneComms.contact({ id = "lee", name = "Lee" })
    T.clear_events()
    local ok = lee:send_text("hello there", {
        silent = true,
        replies = {
            { id = "yes", label = "On my way" },
        },
    })
    T.equal(ok, true)
    T.equal(lee:unread_count(), 1)
    local thread = lee:get_thread()
    T.equal(#thread, 1)
    T.equal(thread[1].from, "contact")
    T.equal(thread[1].text, "hello there")
    thread[1].text = "mutated"
    T.equal(lee:get_thread()[1].text, "hello there")

    local got = T.events("vise.phone.sms_received")
    T.equal(#got, 1)
    T.equal(got[1].payload.id, "lee")
    T.equal(got[1].payload.body, "hello there")
    T.equal(got[1].payload.unread, 1)
end)

T.test("open_thread marks the thread read and reports the screen", function()
    fresh()
    local opened = false
    local lee = PhoneComms.contact({
        id = "lee",
        name = "Lee",
        on_text_open = function()
            opened = true
        end,
    })
    lee:send_text("hey", { silent = true })
    local ok = lee:open_thread()
    T.equal(ok, true)
    T.equal(lee:unread_count(), 0)
    T.equal(opened, true)
    T.equal(PhoneComms.screen(), "thread")
    lee:mark_read()
    T.equal(lee:unread_count(), 0)
end)

T.test("send_reply matches an id or a label, then the contact answers", function()
    fresh()
    local seen: string? = nil
    local saw_player = false
    local pat = PhoneComms.contact({
        id = "pat",
        name = "Pat",
        on_reply = function(reply_id, _contact, thread)
            seen = reply_id
            saw_player = thread[#thread].from == "player"
        end,
    })
    pat:send_text("Go?", {
        silent = true,
        replies = {
            { id = "yes", label = "On my way", response = "Cool, hurry up", delay_ms = 200 },
            { id = "no", label = "Not tonight", response = "Your loss.", delay_ms = 200 },
        },
    })
    pat:send_reply("yes")
    T.equal(seen, "yes")
    T.equal(saw_player, true)
    T.equal(pat:get_thread()[#pat:get_thread()].from, "player")
    T.equal(pat:get_thread()[#pat:get_thread()].reply_id, "yes")
    local replied = T.events("vise.phone.sms_replied")
    T.equal(replied[1].payload.reply_id, "yes")
    T.wait(500)
    T.equal(pat:get_thread()[#pat:get_thread()].text, "Cool, hurry up")
    T.equal(pat:get_thread()[#pat:get_thread()].from, "contact")

    pat:send_text("Again?", {
        silent = true,
        replies = {
            { id = "yes", label = "On my way", response = "Cool, hurry up", delay_ms = 200 },
            { id = "no", label = "Not tonight", response = "Your loss.", delay_ms = 200 },
        },
    })
    pat:send_reply("Not tonight")
    T.equal(seen, "no")
    T.wait(500)
    T.equal(pat:get_thread()[#pat:get_thread()].text, "Your loss.")
end)

T.test("an unknown reply is free text and does not invent a response", function()
    fresh()
    local pat = PhoneComms.contact({ id = "pat", name = "Pat" })
    pat:send_text("Go?", {
        silent = true,
        replies = { { id = "yes", label = "On my way", response = "Cool, hurry up", delay_ms = 200 } },
    })
    pat:send_reply("whatever")
    local thread = pat:get_thread()
    T.equal(thread[#thread].from, "player")
    T.equal(thread[#thread].text, "whatever")
    T.wait(500)
    T.equal(pat:get_thread()[#pat:get_thread()].text, "whatever")
end)

T.test("notify shakes, hints, and does not write a save unless asked", function()
    fresh()
    T.reset()
    T.clear_events()
    local lee = PhoneComms.contact({ id = "lee", name = "Lee" })
    T.clear_events()
    T.reset()
    local ok = lee:notify("You around?")
    T.equal(ok, true)
    T.equal(#T.calls("VISE::_SHOW_HINT"), 0)
    T.truthy(#T.calls("PAD::SET_CONTROL_SHAKE") >= 1)
    T.equal(#T.calls("VISE::_ADD_TEXT_MESSAGE"), 0)
    local notes = T.events("vise.phone.notify")
    T.equal(#notes, 1)
    T.equal(notes[1].payload.body, "You around?")
    T.equal(notes[1].payload.id, "lee")

    T.reset()
    lee:notify("quiet", { vibrate = false })
    T.equal(#T.calls("PAD::SET_CONTROL_SHAKE"), 0)

    T.reset()
    lee:notify("Meet me at the pier.", {
        deliver = true,
        label = true,
        message_hash = 0xF26D2F0F,
        vibrate = false,
    })
    T.truthy(#T.calls("VISE::_ADD_TEXT_MESSAGE") >= 1)
    T.truthy(#T.calls("VISE::_SET_TEXT_LABEL") >= 1)
end)

T.test("notify and send_sms take a contact or id and honor SMS options", function()
    fresh()
    T.reset()
    local lee = PhoneComms.contact({ id = "lee", name = "Lee", avatar = "0x123456789ABCDEF0" })
    T.truthy(PhoneComms.notify("lee", "Hi", { vibrate = false }))
    T.truthy(PhoneComms.send_sms(lee, "Where?", { vibrate = false, seconds = 2.5 }))
    T.equal(#T.events("vise.phone.notify"), 2)
    T.equal(#T.calls("PAD::SET_CONTROL_SHAKE"), 0)
    T.equal(#lee:get_thread(), 1)
    T.equal(PhoneComms.send_sms("unknown", "Hi"), false)
end)

T.test("closed phone accepts Up and D-pad Up, then Back or B ends the session", function()
    fresh()
    T.reset()
    local tara = PhoneComms.contact({ id = "tara", name = "Tara" })
    local answers, declines, ends = 0, 0, 0
    local opts = {
        on_answer = function() answers += 1 end,
        on_decline = function() declines += 1 end,
        on_hangup = function() ends += 1 end,
    }
    T.truthy(tara:call_incoming(opts))
    T.equal(tara:call_info().status, "Incoming Call")
    T.press("UP")
    T.wait(100)
    T.equal(tara:call_info().phase, "connected")
    T.equal(answers, 1)
    T.press("BACKSPACE")
    T.wait(100)
    T.equal(tara:call_info(), nil)
    T.truthy(tara:call_incoming(opts))
    T.pad_press("DPAD_UP")
    T.wait(100)
    T.equal(tara:call_info().phase, "connected")
    T.pad_press("B")
    T.wait(100)
    T.equal(tara:call_info(), nil)
    T.truthy(tara:call_incoming(opts))
    T.press("DOWN")
    T.wait(100)
    T.equal(tara:call_info(), nil)
    T.equal(answers, 2)
    T.equal(declines, 1)
    T.equal(ends, 3)
    T.reset()
end)

T.test("an incoming call rings, times out, and files a missed line", function()
    fresh()
    local tara = PhoneComms.contact({ id = "tara", name = "Tara" })
    local ok = tara:call_incoming({
        timeout_ms = 300,
        missed_text = "Missed your call.",
    })
    T.equal(ok, true)
    T.equal(tara:call_info().phase, "ringing")
    T.equal(tara:call_info().direction, "in")
    T.equal(PhoneComms.screen(), "call")
    T.equal(#T.events("vise.phone.call_started"), 1)
    T.equal(T.events("vise.phone.call_started")[1].payload.direction, "in")
    T.wait(600)
    T.equal(tara:call_info(), nil)
    local ended = T.events("vise.phone.call_ended")
    T.equal(#ended, 1)
    T.equal(ended[1].payload.reason, "timeout")
    T.equal(tara:get_thread()[#tara:get_thread()].text, "Missed your call.")
    T.equal(tara:unread_count(), 1)
end)

T.test("answer connects, hangup reports hangup, decline reports decline", function()
    fresh()
    local answered = false
    local reason = ""
    local tara = PhoneComms.contact({ id = "tara", name = "Tara" })
    tara:call_incoming({
        timeout_ms = 20000,
        lines = { { text = "Pick up. It's Tara.", delay_ms = 100 } },
        on_answer = function()
            answered = true
        end,
        on_hangup = function(_contact, why)
            reason = why
        end,
    })
    T.equal(tara:answer(), true)
    T.equal(answered, true)
    T.equal(tara:call_info().phase, "connected")
    T.wait(250)
    T.equal(tara:hangup(), true)
    T.equal(reason, "hangup")
    T.equal(tara:call_info(), nil)
    T.equal(T.events("vise.phone.call_ended")[1].payload.reason, "hangup")

    fresh()
    local declined = false
    tara = PhoneComms.contact({ id = "tara", name = "Tara" })
    tara:call_incoming({
        on_decline = function()
            declined = true
        end,
    })
    T.equal(tara:decline(), true)
    T.equal(declined, true)
    T.equal(T.events("vise.phone.call_ended")[1].payload.reason, "decline")
end)

T.test("incoming calls accept an id or handle and time only the connected phase", function()
    fresh()
    local sam = PhoneComms.contact({ id = "sam", name = "Sam" })
    T.equal(PhoneComms.incoming_call("missing"), false)
    T.equal(PhoneComms.incoming_call("sam"), true)
    T.equal(sam:answer(), true)
    T.equal(sam:call_info().status, "00:00")
    T.wait(1150)
    T.equal(sam:call_info().status, "00:01")
    T.equal(sam:hangup(), true)
    T.equal(PhoneComms.incoming_call(sam), true)
    PhoneComms.clear()
    T.equal(PhoneComms.screen(), "none")
    T.equal(sam:call_info(), nil)
end)

T.test("an outgoing call connects, and a second incoming is busy", function()
    fresh()
    local tara = PhoneComms.contact({ id = "tara", name = "Tara" })
    T.equal(tara:start_call({ connect_ms = 100 }), true)
    T.equal(tara:call_info().direction, "out")
    T.equal(tara:call_info().phase, "ringing")
    T.equal(tara:call_info().status, "Calling...")
    local ok, why = tara:call_incoming({ missed_text = "dropped" })
    T.equal(ok, false)
    T.equal(why, "busy")
    T.equal(tara:call_info().direction, "out")
    T.equal(#T.events("vise.phone.call_started"), 1)
    T.equal(#T.events("vise.phone.call_ended"), 0)
    T.equal(tara:get_thread()[#tara:get_thread()].text, "dropped")
    T.wait(400)
    T.equal(tara:call_info().phase, "connected")
    tara:hangup()
    T.equal(T.events("vise.phone.call_ended")[1].payload.reason, "hangup")
end)

T.test("open_thread is refused during a call", function()
    fresh()
    local tara = PhoneComms.contact({ id = "tara", name = "Tara" })
    tara:call_incoming({ timeout_ms = 20000 })
    local ok, why = tara:open_thread()
    T.equal(ok, false)
    T.equal(why, "on a call")
    T.equal(PhoneComms.screen(), "call")
end)

T.test("message previews do not cut a UTF-8 character in half", function()
    fresh()
    local ada = PhoneComms.contact({ id = "ada", name = "Ada" })
    local function check(text: string, expected: string)
        ada:send_text(text, { silent = true })
        T.equal(PhoneComms.hub_rows()[1].preview, expected)
        local thread = ada:get_thread()
        T.equal(thread[#thread].text, text)
    end
    local prefix = string.rep("a", 40)
    check(prefix .. "é", prefix .. "é")
    check(prefix .. "abc", prefix .. "a…")
    check(prefix .. "é!", prefix .. "…")
    check(prefix .. "中", prefix .. "…")
    check(string.rep("a", 38) .. "中!!", string.rep("a", 38) .. "中…")
    check(string.rep("a", 39) .. "📞", string.rep("a", 39) .. "…")
end)

T.test("messages hub, caps, textable, callable, remove, and clear", function()
    fresh()
    local ok, why = PhoneComms.mount_messages_app({ label = "Messages" })
    T.equal(ok, true)
    T.truthy(why == nil or type(why) == "string")

    local quiet = PhoneComms.contact({ id = "quiet", name = "Quiet", callable = false })
    T.equal(quiet.native_id, nil)
    local mute = PhoneComms.contact({ id = "mute", name = "Mute", textable = false })
    local refused, refused_why = mute:send_text("hi")
    T.equal(refused, false)
    T.equal(refused_why, "not textable")

    local ada = PhoneComms.contact({ id = "ada", name = "Ada" })
    local bea = PhoneComms.contact({ id = "bea", name = "Bea" })
    ada:send_text("first note", { silent = true })
    bea:send_text("second note", { silent = true })
    local rows = PhoneComms.hub_rows()
    T.equal(rows[1].id, "bea")
    T.equal(rows[1].unread, 1)
    T.truthy(string.find(rows[1].preview, "second", 1, true) ~= nil)

    T.equal(PhoneComms.open_messages(), true)
    T.equal(PhoneComms.screen(), "hub")

    ada:call_incoming({ timeout_ms = 20000 })
    ada:remove()
    T.equal(T.events("vise.phone.call_ended")[#T.events("vise.phone.call_ended")].payload.reason, "removed")
    T.equal(ada:send_text("nope"), false)
    T.equal(ada:remove(), true)
    T.equal(PhoneComms.find("ada"), nil)

    PhoneComms.clear()
    T.equal(PhoneComms.find("bea"), nil)
    T.equal(PhoneComms.screen(), "none")

    fresh()
    for i = 1, 32 do
        local made = PhoneComms.contact({ id = "c" .. tostring(i), name = "C" .. tostring(i) })
        T.truthy(made)
    end
    T.equal(PhoneComms.contact({ id = "overflow", name = "Overflow" }), nil)
    local renamed = PhoneComms.contact({ id = "c1", name = "Renamed" })
    T.truthy(renamed)
    T.equal(renamed.name, "Renamed")
end)
