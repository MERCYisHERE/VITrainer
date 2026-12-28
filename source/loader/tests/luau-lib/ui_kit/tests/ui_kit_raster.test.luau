--!strict
local T = require("vise_test")
local Draw = require("ui_kit_draw")

T.test("ui_kit raster backend records rect and text and repeats the bytes", function()
    Draw.use("raster")
    Draw.set_screen(1920, 1080)
    local calls: { string } = {}
    Draw.hooks.raster_frame = function(_name: string, _w: number, _h: number, bytes: buffer)
        table.insert(calls, buffer.tostring(bytes))
        return "0x00000000000000AA", nil
    end
    Draw.begin_frame(0.016)
    Draw.rect(0, 0, 10, 10, { 255, 0, 0, 1 })
    Draw.text("Hi", 0, 0, { size = 16 })
    Draw.end_frame()
    T.equal(#calls, 1)
    T.equal(string.byte(calls[1], 1), 1)
    local hi = string.find(calls[1], "Hi", 1, true)
    T.equal(type(hi), "number")
    T.equal(string.byte(calls[1], (hi :: number) - 25), 5)
    Draw.begin_frame(0.016)
    Draw.rect(0, 0, 10, 10, { 255, 0, 0, 1 })
    Draw.text("Hi", 0, 0, { size = 16 })
    Draw.end_frame()
    T.equal(#calls, 2)
    T.equal(calls[2], calls[1])
    Draw.hooks.raster_frame = nil
    Draw.use(nil)
end)

T.test("ui_kit logs the host sprite budget once", function()
    Draw.use("record")
    Draw.hooks.sprite_budget = function()
        return { current = 360, cap = 400, warn = 360, frame = 1, peak = 360, over = false }
    end
    local before = T.log_count("script sprites")
    Draw.begin_frame(0.016)
    Draw.end_frame()
    Draw.begin_frame(0.016)
    Draw.end_frame()
    T.equal(T.log_count("script sprites"), before + 1)
    Draw.hooks.sprite_budget = nil
    Draw.use(nil)
end)
