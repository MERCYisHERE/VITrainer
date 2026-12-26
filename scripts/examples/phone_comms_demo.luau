--!strict
-- Phone contacts, texts, and calls (`scripts/examples/phone_comms_demo.luau`)
--
-- Registers one contact, Manny. A few seconds in he sends a notification and a
-- text with three replies, and the thread opens. Later he rings. Nothing here
-- writes a game save: the thread stays in this script, including on a host
-- with no natives.
--
-- NUMPAD1  Open Manny's thread
-- NUMPAD2  Incoming call from Manny
-- NUMPAD3  Another text from Manny
-- ENTER / A   Answer, or send the highlighted reply
-- BKSP / B    Back, decline, or hang up
--
-- NUMPAD1–3 are also used by session_logger_hud.luau. Run one of those scripts
-- at a time.

local PhoneComms = require("phone_comms")

local manny = PhoneComms.contact({
    id = "manny",
    name = "Manny",
    subtitle = "The Handler",
    color = { 46, 196, 120 },
    on_call = function(contact)
        contact:start_call({
            lines = {
                { text = "You called. Talk.", delay_ms = 700 },
            },
        })
    end,
    on_reply = function(reply_id, contact, _thread)
        if reply_id == "where" then
            contact:send_text("The yard on Prosperity. Don't be late.", { delay_ms = 700 })
        end
    end,
})

PhoneComms.mount_messages_app({ id = "phone_comms_messages", label = "Messages" })

if manny ~= nil then
    vise.timer.after(400, function()
        manny:notify("You around?")
        manny:send_text("Job's on. You in?", {
            replies = {
                { id = "yes", label = "On my way", response = "Cool, hurry up", delay_ms = 800 },
                { id = "no", label = "Not tonight", response = "Your loss." },
                { id = "where", label = "Where?" },
            },
        })
        manny:open_thread()
    end)

    vise.timer.after(12000, function()
        manny:call_incoming({
            timeout_ms = 14000,
            lines = {
                { text = "Pick up. It's Manny.", delay_ms = 400 },
            },
            missed_text = "You missed me. Call back.",
        })
    end)
end

vise.on_tick(function()
    if manny == nil then
        return
    end
    if vise.input.just_pressed("NUMPAD1") then
        manny:open_thread()
    elseif vise.input.just_pressed("NUMPAD2") then
        manny:call_incoming({
            timeout_ms = 14000,
            lines = {
                { text = "Pick up. It's Manny.", delay_ms = 400 },
            },
            missed_text = "You missed me. Call back.",
        })
    elseif vise.input.just_pressed("NUMPAD3") then
        manny:send_text("Still waiting on you.", {
            replies = {
                { id = "yes", label = "On my way", response = "Cool, hurry up", delay_ms = 800 },
            },
        })
    end
end)

vise.log("phone comms: Manny is in Contacts. NUMPAD1 thread, NUMPAD2 call, NUMPAD3 text.")
