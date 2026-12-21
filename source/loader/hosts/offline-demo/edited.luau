local ticks = 0
vise.log("Edited script loaded")

vise.on_tick(function(_dt)
    ticks += 1
    vise.log("Edited script tick " .. ticks)
end)
