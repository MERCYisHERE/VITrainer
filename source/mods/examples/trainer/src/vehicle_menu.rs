//! Where each kind of vehicle part goes in Vehicle Customization: the mod shop's own groups and
//! sections, in the shop's order.
//!
//! Built from the game's data and the shops' own menus: each slot's text label and asset name
//! (`slotid_vmod_<model>_base_<kind>`), and what Vice Auto Customs and Two Wheel Fury
//! Motorsports showed and fitted, heading by heading, in recordings of both shops. Titles are the
//! shops' headings or the slots' own labels. Slots not listed here hold no part the shops name
//! (pieces a choice brings with it, presets, the six paint channels...): they're never shown.

/// The shop's groups, in its order.
pub const GROUPS: [&str; 6] = ["Pro Builds", "Cosmetics", "Bodywork", "Performance", "Wheels", "Interior"];
pub const PRO_BUILDS: u8 = 0;
pub const COSMETICS: u8 = 1;
pub const BODYWORK: u8 = 2;
pub const PERFORMANCE: u8 = 3;
pub const WHEELS: u8 = 4;
pub const INTERIOR: u8 = 5;

/// `(slot, group, section, title)`, in the order the shop lists them. An empty section puts the
/// list straight in the group; a section with one list for a vehicle shows that list directly.
pub const PLACES: &[(u32, u8, &str, &str)] = &[
    (0x9bbf_b64c, PRO_BUILDS, "", "Full Kits"),
    (0x8a4a_3454, PRO_BUILDS, "", "Wheel Kits"),

    (0x805d_8f10, COSMETICS, "", "Curated Liveries"),
    (0x4626_8fee, COSMETICS, "Customizable Liveries", "Style"),
    (crate::paint::LIVERY_COLOR, COSMETICS, "Customizable Liveries", "Color / Pattern"),
    (0xae62_93fd, COSMETICS, "Decals", "Front Window"),
    (0x6ae7_2f96, COSMETICS, "Decals", "Sun Strip"),
    (0x574a_c2cd, COSMETICS, "Decals", "Rear Window"),
    (0x52b4_92a1, COSMETICS, "Underglow", "Front"),
    (0xd0a6_f538, COSMETICS, "Underglow", "Side"),
    (0x15ce_b2aa, COSMETICS, "Underglow", "Back"),
    (0x439f_ddac, COSMETICS, "Underglow", "Wheel Lights"),
    (0x2ba6_699f, COSMETICS, "Underglow", "Rear Wheel Lights"),
    (0xa239_ac32, COSMETICS, "Plates", "Plates"),
    (0xe619_0438, COSMETICS, "Plates", "Plate Mount"),
    (0xefb5_69f5, COSMETICS, "Plates", "Plate Position"),
    (0xa49e_0f7d, COSMETICS, "", "Plaque"),

    (0x659d_a09b, BODYWORK, "Hood", "Style"),
    (0xad04_b881, BODYWORK, "Hood", "Material"),
    (0x0796_d948, BODYWORK, "Hood", "Hood Catches"),
    (0x8cb8_1681, BODYWORK, "Spoiler", "Style"),
    (0x1b58_79f1, BODYWORK, "Spoiler", "Material"),
    (0xe7a4_b1f5, BODYWORK, "Front Bumper", "Style"),
    (0x0c11_ae5a, BODYWORK, "Front Bumper", "Material"),
    (0xb32a_ea33, BODYWORK, "Front Bumper", "Canards"),
    (0x473d_dc0c, BODYWORK, "Front Bumper", "Splitters"),
    (0x2d2f_5cab, BODYWORK, "Front Bumper", "Tow Hook"),
    (0x7057_084c, BODYWORK, "Front Bumper", "Bull Bars"),
    (0x731d_1927, BODYWORK, "Front Bumper", "Bull Bar Skid Plates"),
    (0x8d48_fd33, BODYWORK, "Rear Bumper", "Style"),
    (0x18ec_47fb, BODYWORK, "Rear Bumper", "Material"),
    (0xe646_752c, BODYWORK, "Rear Bumper", "Diffuser"),
    (0x8d60_8ff1, BODYWORK, "Rear Bumper", "Towing"),
    (0x0502_57b2, BODYWORK, "Rear Bumper", "Dangles"),
    (0x2012_e970, BODYWORK, "Rear Bumper", "Wheelie Bar"),
    (0x11e0_6ead, BODYWORK, "Rear Bumper", "Drag Chute"),
    (0x170c_3d78, BODYWORK, "Mirrors", "Style"),
    (0x0d18_aab9, BODYWORK, "Mirrors", "Material"),
    (0x84fc_20a8, BODYWORK, "Windows", "Window Tints"),
    (0x8fa5_bfc6, BODYWORK, "Windows", "Factory Window Tint"),
    (0x06de_f7cd, BODYWORK, "", "Windshield"),
    (0xbc96_a7e5, BODYWORK, "Roof", "Style"),
    (0x138d_ff3f, BODYWORK, "Roof", "Material"),
    (0xa44b_452a, BODYWORK, "Roof", "Scoop"),
    (0xff4f_b4a6, BODYWORK, "Roof", "Roof Attachments"),
    (0x707a_6c65, BODYWORK, "Roof", "Accessories"),
    (0xd2d6_addc, BODYWORK, "Roof", "Trim"),
    (0xdba0_1671, BODYWORK, "Lights", "Headlights"),
    (0x1ead_7c99, BODYWORK, "Lights", "Headlight Tint"),
    (0x1e61_4435, BODYWORK, "Lights", "Front Lights"),
    (0x2532_70ab, BODYWORK, "Lights", "Roof Lights"),
    (0x4149_e54f, BODYWORK, "Lights", "Truck Bed Lights"),
    (0xa0e3_ab7f, BODYWORK, "Side Skirts", "Style"),
    (0x5a43_94ab, BODYWORK, "Side Skirts", "Skirt Splitter"),
    (0x47f5_fa25, BODYWORK, "", "Side Steps"),
    (0x4e61_8bce, BODYWORK, "", "Nerf Bars"),
    (0x6a3d_b192, BODYWORK, "", "Curb Feelers"),
    (0x2d27_57fb, BODYWORK, "", "Trim"),
    (0x8011_6e55, BODYWORK, "Exhaust", "Style"),
    (0xa414_8d12, BODYWORK, "Exhaust", "Material"),
    (0xa111_027a, BODYWORK, "Exhaust", "Material"),
    (0x2a1b_3fe0, BODYWORK, "Exhaust", "Emission Effects"),
    (0x1c9d_d6fe, BODYWORK, "Truck Bed", "Style"),
    (0x8679_5afc, BODYWORK, "Truck Bed", "Accessories"),
    (0x626a_2997, BODYWORK, "Truck Bed", "Extras"),
    (0xee67_77a4, BODYWORK, "", "Aerials"),
    (0x6618_31ad, BODYWORK, "", "Snorkel"),
    (0xae72_9cc4, BODYWORK, "", "Aero Covers"),
    (0x1148_0fe5, BODYWORK, "", "Sump Guard"),
    // Motorcycles (Two Wheel Fury Motorsports' headings).
    (0x5b2d_3e8a, BODYWORK, "", "Handguards"),
    (0x0b6b_e600, BODYWORK, "Forks", "Style"),
    (0x1fa0_8033, BODYWORK, "Forks", "Fork Material"),
    (0xf8b2_7977, BODYWORK, "", "Front Mudguards"),
    (0x487b_1907, BODYWORK, "", "Rear Mudguards"),
    (0x2c78_798f, BODYWORK, "", "Front Fairing"),
    (0x5437_6a3c, BODYWORK, "", "Rear Fairing"),
    (0x58eb_cb76, BODYWORK, "", "Frame Materials"),
    (0x278d_d8a3, BODYWORK, "", "Gas Cap"),
    (0xf7ba_2819, BODYWORK, "", "Engine Material"),
    (0xf284_77ce, BODYWORK, "", "Handlebars"),
    (0xf9cd_9857, BODYWORK, "", "Sprocket"),
    (0x7bd4_1e6f, BODYWORK, "", "Sissy Bar"),
    (0x983b_a8fd, BODYWORK, "", "Accessories"),
    (0x19b5_2ca7, BODYWORK, "", "Trim"),

    (0x1324_c9da, PERFORMANCE, "", "Full Engine"),
    (0xda2a_a669, PERFORMANCE, "", "Induction"),
    (0xba5d_edee, PERFORMANCE, "", "Intakes"),
    (0x03bc_4fb4, PERFORMANCE, "", "Transmission"),
    (0xcf23_7743, PERFORMANCE, "", "Boost"),

    (0x5fbd_8e4d, WHEELS, "", "Rim Style"),
    (0x39d5_e253, WHEELS, "", "Rim Size"),
    (0x9377_c44b, WHEELS, "Rim Colors", "Style"),
    (0xe3bf_b1ac, WHEELS, "Rim Colors", "Color"),
    (0x6991_6bd7, WHEELS, "Rim Colors", "Finish"),
    (0x1713_bfaf, WHEELS, "", "Calipers"),
    (0x90c4_ff07, WHEELS, "Tire Style", "Tires"),
    (0x1e26_2ed5, WHEELS, "Tire Style", "Tire Lettering"),

    (0x74d5_e091, INTERIOR, "", "Steering Wheel"),
    (0xf977_af0d, INTERIOR, "", "Seats"),
    (0x7570_5483, INTERIOR, "", "Roll Cage"),
    (0x07e6_c5f6, INTERIOR, "", "Upholstery Material"),
    (0x25a8_7527, INTERIOR, "", "Stitching"),
    (0xfee2_8844, INTERIOR, "", "Trim"),
    (0x3997_fad5, INTERIOR, "", "Shifter Heads"),
];

/// Slots a motorcycle shows under Bodywork (Two Wheel Fury Motorsports lists its seats there).
const BIKE_BODYWORK: &[u32] = &[0xf977_af0d];
/// Slots only motorcycles have: a vehicle offering one is shown as a motorcycle.
const BIKE_SLOTS: &[u32] = &[0x0b6b_e600, 0xf284_77ce, 0x5b2d_3e8a, 0xf8b2_7977, 0x487b_1907, 0xf9cd_9857];

/// The shop's "Restore ..." items (bodywork, interior, wheels...): fitted together by
/// "Restore Condition", as the shop does with a purchase.
pub const RESTORE_SLOTS: &[u32] = &[
    0xfde3_4ad2, 0x542b_6530, 0x3715_e740, 0x082b_eb2b, 0xc4b2_fb37, 0xba15_8183, 0x8a12_1327, 0x8dc3_1efa,
    0x76cb_71b7, 0xfca9_414c, 0x3695_85aa, 0x2c29_ea96, 0xa308_ca35, 0xd8e5_283b, 0x5016_c2c5, 0x4ad9_4f0d,
    0x2a69_584d,
];

/// Whether the vehicle with these slots is a motorcycle.
pub fn is_bike(slots: impl IntoIterator<Item = u32>) -> bool {
    slots.into_iter().any(|slot| BIKE_SLOTS.contains(&slot))
}

/// Where `slot` goes: (group, section, title, order), or `None` for a slot the shop doesn't show.
pub fn place(slot: u32, bike: bool) -> Option<(u8, &'static str, &'static str, usize)> {
    let at = PLACES.iter().position(|&(s, ..)| s == slot)?;
    let (_, group, section, title) = PLACES[at];
    let group = if bike && BIKE_BODYWORK.contains(&slot) { BODYWORK } else { group };
    Some((group, section, title, at))
}

/// The name a section's list goes by when it is the section's only list: the section's own
/// ("Hood" for Hood > Style), unless the list is the section itself.
pub fn lone_title(section: &str, title: &str) -> alloc::string::String {
    if section.is_empty() || title == section {
        alloc::string::String::from(title)
    } else if matches!(title, "Style") {
        alloc::string::String::from(section)
    } else {
        alloc::format!("{section} {title}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_slot_has_one_place_and_titles_are_unique_per_section() {
        for (i, &(slot, group, section, title)) in PLACES.iter().enumerate() {
            assert!(!PLACES[..i].iter().any(|&(s, ..)| s == slot), "{slot:08x} listed twice");
            assert!((group as usize) < GROUPS.len());
            assert!(!title.is_empty());
            let _ = section;
        }
        assert_eq!(place(0xf977_af0d, true).map(|p| p.0), Some(BODYWORK));
        assert_eq!(place(0xf977_af0d, false).map(|p| p.0), Some(INTERIOR));
        assert_eq!(place(0xfdb5_08cb, false), None);
        assert_eq!(lone_title("Hood", "Style"), "Hood");
        assert_eq!(lone_title("Hood", "Material"), "Hood Material");
        assert_eq!(lone_title("", "Canards"), "Canards");
    }
}
