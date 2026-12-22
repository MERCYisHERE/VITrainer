//! Color families from the 1.0.2.1 shop snapshot. Native item lookups reveal the
//! additional colors even when the localized text logger suppresses repeated labels.
pub const GROUPS: [&str; 13] = ["Blacks", "Greys", "Whites", "Reds", "Blues", "Greens", "Pinks", "Purples", "Oranges", "Yellows", "Browns", "Beiges", "Other Colors"];

pub fn group(part: u32) -> usize {
    let Some((_, name)) = crate::customization_labels::archived(part) else { return 12 };
    // Archived English text selects the same family even with translated display names.
    match name {
        "Black" | "Charcoal" | "Ebony" | "Graphite" | "Grease" | "Gunmetal" | "Ink" | "Licorice" | "Oil" | "Onyx" | "Orion" | "Phantom" | "Raven" | "Twilight" => 0,
        "Abyss" | "Ash" | "Blade" | "Carbon" | "Cement" | "Cloud" | "Dove" | "Elephant" | "Frost" | "Granite" | "Gray" | "Industrial" | "Iron" | "Lead" | "Mercury" | "Misty" | "Quartz" | "Rhino" | "Shadow" | "Shark" | "Slate" | "Smoke" | "Somber" | "Stormy" | "Vigilante" | "Void" => 1,
        "Chalk" | "Ice" | "Pearl" | "Powder" | "Yacht" => 2,
        "Barnyard" | "Bitter Plum" | "Burgundy" | "Cabernet" | "Candy Apple" | "Cherry Pie" | "Cranberry" | "Crimson" | "Diablo" | "Dynamite" | "Flamenco" | "Garnet" | "Guilty Red" | "Ladybug" | "Lava" | "Lipstick Kiss" | "Maroon" | "Paprika" | "Pomegranate" | "Red" | "Rouge" | "Ruby" | "Torero" => 3,
        "Admiral" | "Aquatic" | "Assassin" | "Atlantic" | "Azure" | "Blue" | "Blueberry" | "Breakfast" | "Cadet" | "Capri" | "Caribbean" | "Cerulean" | "Cloudy Blue" | "Cosmic" | "Denim" | "Diver" | "Dolphin" | "Electric" | "Fog" | "Galaxy" | "Harbor" | "Intense" | "Jackals" | "Kyanite" | "Lagoon" | "Liberty" | "London" | "Marine" | "Mermaid" | "Midnight" | "Moody" | "Moonlight" | "Navy" | "Neptune" | "Nightshade" | "Peacock" | "Planet" | "Poly" | "Regal" | "Regiment" | "Royal" | "Sapphire" | "Seafare" | "Seafoam" | "Siren" | "Sky" | "Skydiver" | "Steel" | "Surfer" | "The Keys" | "Tropical" | "True Blue" | "Ultra" => 4,
        "Absinthe" | "Acid" | "Artichoke" | "Cactus" | "Camouflage" | "Clover" | "Crocodile" | "Emerald" | "Fairway" | "Foliage" | "Forest" | "Frosted" | "Gasoline" | "Gator" | "Green" | "Hunter" | "Ivy" | "Jade" | "Jungle" | "Kalaga" | "Lime" | "Lizard" | "Marauder" | "Mariana" | "Matcha" | "Moss" | "Olive" | "Parakeet" | "Pear" | "Pine" | "Pistachio" | "Racing Green" | "Rainforest" | "Reptile" | "Sage" | "Sea Wash" | "Seaweed" | "Slime" | "Uniform" | "Viper" => 5,
        "Amaranth" | "Aristocrat" | "Blossom" | "Blush Pink" | "Cheeky" | "Coral" | "Dried Rose" | "Flamingo" | "Flesh" | "Fuchsia" | "Hibiscus" | "Hot Pink" | "Lingerie" | "Orchid" | "Pale Rose" | "Salmon" | "Sleazy" | "Vice" => 6,
        "Berry" | "Eggplant" | "Grape Soda" | "Indigo" | "Juicy" | "Nocturnal" | "Pimp" | "Violet" => 7,
        "Chocolate Deluxe" | "Clay" | "Copper" | "Flaming" | "Mandarin" | "Pumpkin" | "Rust" | "Rusted" | "Saddle" | "Sunset" => 8,
        "Amber" | "Canary" | "Dirty Peach" | "Haystack" | "Honey" | "Mustard" | "Sour Lemon" | "Sunnyside" | "Sunrise" | "Sunshine" | "Tangy" | "Taxi" | "Tuscan" => 9,
        "Antler" | "Aztec" | "Bark" | "Beechwood" | "Caramel" | "Cedar" | "Cocoa" | "Coffee" | "Dusty" | "Earthy" | "Fudge" | "Gravel" | "Hazelnut" | "Hot Chocolate" | "Latte" | "Leather" | "Mahogany" | "Meteor" | "Mud" | "Mushroom" | "Oyster" | "Peanut" | "Pebble" | "Relic" | "Sunstone" | "Terracotta" | "Toffee" | "Tumbleweed" | "Tweed" => 10,
        "Almond" | "Camel" | "Cameo" | "Champagne" | "Crème Brûlée" | "Desert Storm" | "Dirty Champagne" | "Fossil" | "Ivory" | "Oat" | "Safari" | "Sandstone" | "Savannah" | "Straw" | "Tan" | "Toasted" => 11,
        _ => 12,
    }
}
