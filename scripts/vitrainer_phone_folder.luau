--!strict
-- vitrainer-apps: the phone folder. One icon on the phone for every mod app; vitrainer_core keeps
-- the other apps' icons in it (the apps are not changed).
-- Based on vise-apps by bagelshootingvertigo (https://github.com/bagelshootingvertigo/vise-apps).
-- The folder itself is scripts/lib/vitrainer_phone_folder_app.luau.
local ok, Folder = pcall(require, "vitrainer_phone_folder_app")
if not ok or type(Folder) ~= "table" then
    vitrainer.log("vitrainer_phone_folder: scripts/lib/vitrainer_phone_folder_app.luau is missing or broken: " .. tostring(Folder))
    return
end
local folder = Folder.new()
vitrainer.on_tick(function(dt: number)
    folder.tick(dt)
end)
if type((vitrainer :: any).on_unload) == "function" then
    (vitrainer :: any).on_unload(function(reason: string)
        folder.unload(reason)
    end)
end
