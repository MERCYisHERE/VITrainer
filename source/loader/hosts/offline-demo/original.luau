local ticks = 0
vise.log("Original script loaded")

vise.on_tick(function(_dt)
    ticks += 1
    vise.log("Original script tick " .. ticks)
end)
