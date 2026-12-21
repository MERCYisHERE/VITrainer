-- A handler runs until it returns or yields with vise.wait.
vise.log("hello from Luau")

local ticks = 0
vise.on_tick(function(dt)
    ticks += 1
    vise.log("invocation " .. ticks .. ", host delta " .. dt)
    vise.wait(1000)
    vise.log("one second of host time elapsed")
end)
