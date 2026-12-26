--!strict
-- Minimal clothing pack in the game's wardrobe and clothing store.
-- F6 opens the pack on the nearest store rack. See docs/ui/wardrobe-shop-sdk.md.
-- The worn mesh comes from the stock glove this clones. A new model needs its own item record.

local WardrobeShop = require("wardrobe_shop")

local GLOVE = 0x20F4D4A8

local function piece(id: string, name: string, price: number)
    WardrobeShop.register_item({
        id = id,
        name = name,
        template = GLOVE,
        section = "Vice Gloves",
        price = price,
        protagonist = "both",
        description = name,
        label = name,
    })
end

piece("vice_glove", "Vice Glove", 120)
piece("vice_mitt", "Vice Mitt", 90)

WardrobeShop.register_store({
    id = "vice_gloves",
    name = "Vice Gloves",
    items = { "vice_glove", "vice_mitt" },
    counter = { x = 0.0, y = 0.0, z = 0.0 },
})

WardrobeShop.on_purchase(function(item, price)
    vise.log(item.name .. " purchased for $" .. tostring(price))
end)

vise.on_tick(function()
    local input = vise.input
    if input ~= nil and input.just_pressed("F6") then
        WardrobeShop.open_store("vice_gloves")
    end
end)
