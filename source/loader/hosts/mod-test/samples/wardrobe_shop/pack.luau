--!strict
-- Driver for the wardrobe shop tests. Registration waits for an event so the
-- test can install native fakes first. This VM is not the test VM.

local WardrobeShop = require("wardrobe_shop")

local function reply(op: string, ok: boolean, detail: any)
    vise.events.emit("ws:result", { op = op, ok = ok, detail = detail })
end

local function once(op: string, fn: () -> (boolean, any))
    local passed = false
    local detail: any = nil
    local ok, err = pcall(function()
        local first, second = fn()
        passed = first == true
        detail = second
    end)
    if not ok then
        reply(op, false, tostring(err))
        return
    end
    reply(op, passed, detail)
end

WardrobeShop.on_purchase(function(item, price)
    vise.events.emit("ws:cb", { id = item.id, price = price })
    if item.id == "refuse_me" then
        return false
    end
    return true
end)

vise.events.on("ws:register_item", function(spec)
    once("register_item", function()
        return WardrobeShop.register_item(spec)
    end)
end)

vise.events.on("ws:register_store", function(spec)
    once("register_store", function()
        return WardrobeShop.register_store(spec)
    end)
end)

vise.events.on("ws:open", function(payload: any)
    local id = if type(payload) == "table" then payload.id else nil
    once("open", function()
        return WardrobeShop.open_store(id)
    end)
end)

vise.events.on("ws:close", function()
    once("close", function()
        return WardrobeShop.close_store()
    end)
end)

vise.events.on("ws:grant", function(payload: any)
    local id = if type(payload) == "table" then payload.id else ""
    once("grant", function()
        return WardrobeShop.grant_item(id)
    end)
end)

vise.events.on("ws:equip", function(payload: any)
    local id = if type(payload) == "table" then payload.id else ""
    once("equip", function()
        return WardrobeShop.equip_item(id)
    end)
end)

vise.events.on("ws:has", function(payload: any)
    local id = if type(payload) == "table" then payload.id else ""
    local owned = false
    local ok, err = pcall(function()
        owned = WardrobeShop.has_item(id)
    end)
    if not ok then
        reply("has", false, tostring(err))
        return
    end
    reply("has", true, owned)
end)

vise.events.on("ws:list", function()
    local items: { any } = {}
    local ok, err = pcall(function()
        items = WardrobeShop.list_items()
    end)
    if not ok then
        reply("list", false, tostring(err))
        return
    end
    reply("list", true, items)
end)

vise.events.on("ws:purchase", function(payload: any)
    local id = if type(payload) == "table" then payload.id else ""
    local opts = if type(payload) == "table" then payload.opts else nil
    once("purchase", function()
        return WardrobeShop.purchase(id, opts)
    end)
end)

vise.events.on("ws:offline", function(spec)
    local prev = WardrobeShop.hooks.native
    WardrobeShop.hooks.native = false
    once("offline", function()
        return WardrobeShop.register_item(spec)
    end)
    WardrobeShop.hooks.native = prev
end)
