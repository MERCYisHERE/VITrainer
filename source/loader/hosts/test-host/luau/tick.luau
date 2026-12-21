local ticks = 0

vise.on_tick(function(dt_seconds)
    ticks += 1
    vise.log("offline Luau tick " .. ticks .. " at " .. dt_seconds)
end)
