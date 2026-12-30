//! ModMee Character Editor wardrobe catalog, exact 43 categories, slot mapping,
//! layering/conflict rules, cropped-shirt state fix, and preview auto-uncover masks.

use crate::openvi_assets;

const CATALOG: &str = include_str!("modmee-catalog.txt");

/// Exact 43 ModMee wardrobe categories (`wd::CATS` in `wardrobe.inc`).
pub const CATS: [&str; 43] = [
    "T-Shirts & Tops",          // 0
    "Shirts",                   // 1
    "Sweatshirts",              // 2
    "Hoodies",                  // 3
    "Jackets & Coats",          // 4
    "Vests & Gilets",           // 5
    "Bras & Bikini Tops",       // 6
    "Bodysuits & Swimsuits",    // 7
    "Dresses & Jumpsuits",      // 8
    "Coveralls & Unitards",     // 9
    "Pants",                    // 10
    "Shorts",                   // 11
    "Skirts",                   // 12
    "Bikini Bottoms & Leggings",// 13
    "Leggings",                 // 14
    "Shoes",                    // 15
    "Socks",                    // 16
    "Hats & Caps",              // 17
    "Helmets",                  // 18
    "Masks",                    // 19
    "Glasses",                  // 20
    "Headphones & Earbuds",     // 21
    "Necklaces & Chains",       // 22
    "Watches",                  // 23
    "Bracelets",                // 24
    "Rings",                    // 25
    "Gloves",                   // 26
    "Bags",                     // 27
    "Body Armor",               // 28
    "Outfits & Uniforms",       // 29
    "Other",                    // 30 (Other Clothing)
    "Hairstyles",               // 31
    "Hair Color",               // 32
    "Facial Hair",              // 33
    "Facial Hair & Brow Color", // 34
    "Eyebrows",                 // 35
    "Makeup",                   // 36
    "Nails",                    // 37
    "Tattoos",                  // 38
    "Piercings & Earrings",     // 39
    "Grills",                   // 40
    "Chest Hair",               // 41
    "Other",                    // 42 (Other Accessories)
];

/// Exact category lists for ModMee's top-level tabs (`WD_PAGES` in `wear.inc`).
pub const CLOTHES_CATS: [u8; 22] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 29, 10, 11, 12, 13, 14, 15, 16, 26, 27, 28, 30,
];
pub const ACCESSORIES_CATS: [u8; 12] = [17, 18, 19, 20, 21, 22, 23, 24, 25, 39, 40, 42];
pub const HAIR_BEARD_CATS: [u8; 6] = [31, 32, 33, 34, 35, 41];
pub const MAKEUP_NAILS_CATS: [u8; 2] = [36, 37];

#[derive(Clone, Copy, Debug)]
pub struct ModmeeEntry {
    pub cat: u8,
    /// ModMee sex encoding: 0 = anyone/unisex, 1 = male, 2 = female.
    pub sex: u8,
    pub slot: u32,
    pub name: &'static str,
    pub variant: Option<&'static str>,
}

impl ModmeeEntry {
    /// Converts ModMee sex encoding (`0=any, 1=male, 2=female`) to VITrainer bitmask (`3=both, 1=male, 2=female`).
    pub const fn sex_mask(self) -> u8 {
        match self.sex {
            1 => 1,
            2 => 2,
            _ => 3,
        }
    }

    pub const fn cat_name(self) -> &'static str {
        cat_name(self.cat)
    }

    pub const fn legacy_group(self) -> usize {
        cat_to_legacy_group(self.cat)
    }
}

pub const fn cat_name(cat: u8) -> &'static str {
    if (cat as usize) < CATS.len() {
        CATS[cat as usize]
    } else {
        "Other"
    }
}

/// Maps a ModMee category (0..42) to VITrainer's legacy showcase/group index (0..11).
pub const fn cat_to_legacy_group(cat: u8) -> usize {
    match cat {
        31 | 32 => 0,             // Hair
        35..=37 | 40 => 1,        // Face & Makeup (Eyebrows, Makeup, Nails, Grills)
        17..=21 => 2,             // Hats & Eyewear
        0..=9 | 28 | 29 => 3,     // Tops & Outfits
        10..=14 => 4,             // Bottoms
        15 | 16 => 5,             // Shoes
        22..=27 | 39 | 42 => 6,   // Accessories
        38 => 7,                  // Tattoos
        33 | 34 | 41 => 8,        // Body Hair
        _ => 11,                  // Other
    }
}

/// Camera showcase focus hint for a ModMee category.
pub const fn showcase_for_cat(cat: u8) -> &'static str {
    match cat {
        31 | 32 | 33 | 34 | 35 | 36 | 40 | 17..=21 | 39 => "Heads & faces",
        0..=6 | 28 | 41 => "Tops & Outfits",
        10..=14 => "Bottoms",
        15 | 16 => "Shoes",
        22..=27 | 37 => "Accessories",
        _ => "Full",
    }
}

fn parse_row(row: &'static str) -> Option<ModmeeEntry> {
    let mut fields = row.split('|');
    let cat: u8 = fields.next()?.parse().ok()?;
    let sex: u8 = fields.next()?.parse().ok()?;
    let slot = u32::from_str_radix(fields.next()?, 16).ok()?;
    let name = fields.next()?;
    let variant = fields.next().map(str::trim).filter(|s| !s.is_empty());
    Some(ModmeeEntry { cat, sex, slot, name, variant })
}

/// Zero-allocation binary search in `modmee-catalog.txt` by item hash.
pub fn find(hash: u32) -> Option<ModmeeEntry> {
    let val = crate::reference_data::find(CATALOG, hash)?;
    parse_row(val)
}

/// Iterates every entry in `modmee-catalog.txt`.
pub fn all() -> impl Iterator<Item = (u32, ModmeeEntry)> {
    CATALOG.lines().filter_map(|line| {
        let (hex, rest) = line.split_once('|')?;
        let hash = u32::from_str_radix(hex, 16).ok()?;
        Some((hash, parse_row(rest)?))
    })
}

/// Exact ModMee cropped-shirt base state fix (`wd_needs_state` / `wd_catalog_item` in `wear.inc`):
/// Character kit `028f536d` (`shirtcrop_fr1_008`) has no `WD_BASE` state; requesting `0x44e21c90`
/// hides the midriff. Use `0x4d27f6a9` unless an explicit alternate state was chosen.
pub const fn needs_cropped_state(hash: u32) -> bool {
    matches!(
        hash,
        0xe044_705e | 0x0512_39f9 | 0xcf6e_4eb2 | 0xfb4e_2551 | 0x2507_79e3 | 0x16d3_dd7c
    )
}

pub const fn catalog_variant(hash: u32, variant: u32) -> u32 {
    if needs_cropped_state(hash) && (variant == 0 || variant == openvi_assets::DEFAULT_VARIANT) {
        0x4d27_f6a9
    } else if variant == 0 {
        openvi_assets::DEFAULT_VARIANT
    } else {
        variant
    }
}

/// Stacking categories (`wd_stack` in `wear.inc`): multiple pieces can coexist in distinct slots.
pub const fn is_stacking(cat: u8) -> bool {
    matches!(cat, 22 | 23 | 24 | 25 | 36 | 37 | 38 | 39)
}

/// Categories that can be removed cleanly with a "Remove" row (`wd_can_none` in `wear.inc`).
pub const fn can_remove_category(cat: u8) -> bool {
    !matches!(cat, 31 | 32 | 34 | 35)
}

/// Categories considered clothing/wearable garments (used for layering & conflict checks).
pub const fn is_clothing_cat(cat: u8) -> bool {
    cat <= 30 || cat == 39 || cat == 40 || cat == 42
}

const fn bit(cat: u8) -> u64 {
    if cat < 64 { 1u64 << cat } else { 0 }
}

/// Exact ModMee category conflict bitmask (`wd_alternatives` in `wear.inc` + Hat/Helmet exclusion).
/// When equipping an item of category `cat`, any currently worn item whose category bit is set
/// in this mask is displaced (while jackets/vests layer cleanly over tops/shirts/hoodies/bras!).
pub const fn alternatives_mask(cat: u8) -> u64 {
    const ONE: u64 = bit(7) | bit(8) | bit(9) | bit(29);
    const TOPS: u64 = bit(0) | bit(1);
    const MID: u64 = bit(2) | bit(3);
    const UPPER: u64 = TOPS | MID | bit(4) | bit(5) | bit(6);
    const LOWER: u64 = bit(10) | bit(11) | bit(12) | bit(13) | bit(14);
    let self_bit = bit(cat);
    if self_bit & ONE != 0 {
        return (ONE | UPPER | LOWER) & !self_bit;
    }
    if self_bit & LOWER != 0 {
        return (ONE | LOWER) & !self_bit;
    }
    if self_bit & TOPS != 0 {
        return (ONE | TOPS | bit(6)) & !self_bit;
    }
    if self_bit & MID != 0 {
        return (ONE | MID | bit(6)) & !self_bit;
    }
    if cat == 6 {
        return ONE | TOPS | MID;
    }
    if self_bit & UPPER != 0 {
        return ONE;
    }
    if cat == 17 {
        return bit(18);
    }
    if cat == 18 {
        return bit(17);
    }
    0
}

/// Exact ModMee auto-uncover mask (`su_covers` in `creator.inc`):
/// Outer layers temporarily hidden ONLY during live try-on preview so under-layers
/// (shirts under jackets, bras under tops, pants under dresses, socks inside shoes) are visible!
pub const fn preview_uncover_mask(cat: u8) -> u64 {
    match cat {
        0 | 1 => bit(2) | bit(3) | bit(4) | bit(5),
        2 | 3 => bit(4) | bit(5),
        5 => bit(4),
        6 => bit(0) | bit(1) | bit(2) | bit(3) | bit(4) | bit(5),
        10 | 11 | 12 | 14 => bit(8) | bit(9),
        16 => bit(15),
        _ => 0,
    }
}

/// ModMee slot-to-category map (`wd_more_places` + `people_slots.inc::PLACES` + tattoo slots).
pub const fn slot_to_cat(slot: u32) -> Option<u8> {
    Some(match slot {
        // wd_more_places + special mask/pigment/grillz slots
        0x485E_E834 => 5,  // Vests & Gilets
        0xEABE_0032 => 26, // Gloves
        0xA0D2_7180 => 27, // Backpacks -> Bags
        0x9EE0_C21A => 27, // Duffels -> Bags
        0xF8BB_65BE => 28, // Body Armor
        0xCB93_90D3 => 30, // Belt attachments -> Other (Clothing)
        0x7505_EF42 | 0xBF71_8B3A => 19, // Masks / face wraps
        0x83BC_550A => 32, // Hair Color
        0xAE8A_68C5 | 0xB1B1_9590 => 40, // Grills
        0x206F_73E8 => 18, // Costume helmets
        0x723D_F010 | 0xB0BE_5649 => 17, // Horns, headlamps, shower caps
        0x5650_51D5 | 0x800A_AB53 => 30, // Costume pieces
        0x2BBA_24D3 | 0x5374_A87E | 0xD3B8_0D0F | 0xF833_735A => 42, // Belt buckles, patches, cases, pins

        // people_slots.inc::PLACES
        0x0242_A48F | 0x637B_C818 | 0xD45C_C3CE => 36, // Makeup
        0x0F32_7CC6 | 0x1B2A_E76C | 0xCC22_98F7 => 39, // Piercings & Earrings
        0x119F_1244 => 18, // Helmets
        0x129C_4311 | 0x44D2_709F | 0xF693_CF81 => 33, // Facial Hair
        0x192E_2C0B | 0x7FE8_4E9E => 23, // Watches
        0x1B3E_549C => 1,  // Shirts
        0x1D4C_528A => 10, // Pants
        0x1FA3_2872 => 7,  // Bodysuits & Swimsuits
        0x284F_1925 => 22, // Necklaces & Chains
        0x3459_6CE1 | 0x3F50_F104 | 0x96B7_9275 | 0xB717_4333 => 0, // T-Shirts & Tops
        0x435C_1AA9 => 34, // Facial Hair & Brow Color
        0x4E34_7DC1 | 0x9173_11A8 => 11, // Shorts
        0x5438_003C | 0x864B_03AE => 31, // Hairstyles
        0x596D_BAB8 => 29, // Outfits & Uniforms
        0x690F_FEE0 => 2,  // Sweatshirts
        0x70D4_BE6A => 3,  // Hoodies
        0x768B_C00A => 13, // Bikini Bottoms & Leggings
        0x7751_84B7 => 41, // Chest Hair
        0x777E_C6EF | 0xD7C6_BADD => 15, // Shoes
        0x7939_AA29 => 25, // Rings
        0x7A4C_DFC3 | 0xAA76_2282 | 0xD49A_5421 => 20, // Glasses
        0x7B42_0F92 => 16, // Socks
        0x9925_C067 | 0xB8F8_D0AE => 17, // Hats & Caps
        0xA0E3_AB7F => 12, // Skirts
        0xA997_270C => 6,  // Bras & Bikini Tops
        0xAC64_1C9A => 5,  // Vests & Gilets
        0xAC82_AD6B | 0xE067_789F => 8,  // Dresses & Jumpsuits
        0xB7F3_ECA1 | 0xC946_9A2B => 37, // Nails
        0xB82D_0DBA => 4,  // Jackets & Coats
        0xBCC9_A791 => 21, // Headphones & Earbuds
        0xE42F_A6F7 => 24, // Bracelets

        // Additional named tattoo slots (wd_more_places)
        0xABB2_213B | 0xFD51_EE81 | 0x6905_7228 | 0x9AB1_C4DE | 0xF3A5_6B84
        | 0x8EC4_F0AA | 0x7892_5E45 | 0xDB28_20CB | 0xE85F_0996 | 0x766E_F65A
        | 0x9F28_E232 | 0x5969_339C | 0x0FE6_2D1B | 0xA34E_73FA | 0xF969_C61B
        | 0xEB40_99EE | 0x66DF_DB06 | 0xED13_B364 | 0xF1BA_7686 | 0x1F1E_163B
        | 0xFDE1_C3B3 | 0xE9E4_A2EB | 0xC795_0F0F => 38,

        s if tattoo_place_name(s).is_some() => 38,
        _ => return None,
    })
}

/// Resolves the ModMee category (0..42) for any item hash + slot.
pub fn cat_for_item(hash: u32, slot: u32) -> Option<u8> {
    if let Some(m) = find(hash) {
        return Some(m.cat);
    }
    if let Some(c) = slot_to_cat(slot) {
        return Some(c);
    }
    if let Some(r) = crate::reference_data::appearance(hash) {
        if r.category < CATS.len() as u8 {
            return Some(r.category);
        }
    }
    None
}

/// Exact ModMee tattoo place names (`SU_TAT_PLACES` in `ui1.inc`).
pub const fn tattoo_place_name(slot: u32) -> Option<&'static str> {
    Some(match slot {
        0x012a_53de => "Leg sleeve, right",
        0x082c_ae2b => "Ear, right lower",
        0x089b_9d09 => "Arm sleeve, right",
        0x0c40_1bc2 => "Lower back",
        0x0d1f_1b4d => "Whole back",
        0x0d9b_4bc4 => "Back",
        0x1292_6679 => "Neck, front",
        0x1309_0c0c => "Upper back",
        0x1509_eaff => "Hand, left",
        0x16af_092e => "Chest, left",
        0x17c0_9418 => "Upper arm, right back",
        0x17ca_fac2 => "Hip, right",
        0x1f58_90a9 => "Hip, left",
        0x256a_3a62 => "Ankle, left outer",
        0x25c3_fbe2 => "Lower back, centre",
        0x2828_6d14 => "Chest, centre",
        0x2b32_474f => "Middle of the back",
        0x2e3f_f261 => "Arm sleeve, left",
        0x2efc_9cdc => "Upper back, left",
        0x302a_6ad5 => "Ribs, right",
        0x375c_d11a => "Ear, left lower",
        0x399a_9c28 => "Stomach",
        0x399f_b475 => "Neck, right",
        0x3a34_4dd0 => "Wrist, left back",
        0x3e31_b83c => "Collarbone, centre",
        0x4052_0ccd => "Knee, right back",
        0x413d_a039 => "Lower leg, left",
        0x4226_6c96 => "Whole collarbone",
        0x44eb_5200 => "Neck, left",
        0x4a15_1301 => "Forearm, right back",
        0x4c32_8051 => "Upper arm, right outer",
        0x5093_45d4 => "Lower leg, right",
        0x50c9_6f0a => "Elbow, right back",
        0x5939_ffe0 => "Lower leg, right outer",
        0x5cfb_929b => "Stomach, centre",
        0x63e6_86b7 => "Thigh, left front",
        0x6594_d21d => "Lower leg, left back",
        0x65cd_c12b => "Wrist, right back",
        0x67c2_24c3 => "Lower leg, left front",
        0x68a2_bd50 => "Chest, right",
        0x69da_bb8b => "Whole chest",
        0x7054_a1bb => "Upper back, right",
        0x70c9_9fc5 => "Wrist, left front",
        0x75eb_5122 => "Leg sleeve, left",
        0x764d_8a26 => "Upper arm, left back",
        0x7bb4_3cd5 => "Temple, right",
        0x7fea_21f5 => "Forearm, right",
        0x8111_acbd => "Fingers, left",
        0x822a_4d8c => "Shoulder, left",
        0x86cc_072b => "Forearm, right outer",
        0x8cf6_10fc => "Ear, right front",
        0x9410_e79c => "Thigh, right outer",
        0x97d5_8b97 => "Wrist, left",
        0x980c_20e1 => "Upper back, centre",
        0x99ad_9136 => "Thigh, left outer",
        0xa87a_2e0f => "Ribs, left",
        0xaa69_96b4 => "Thigh, right back",
        0xab86_a011 => "Lower leg, left outer",
        0xad66_6f11 => "Upper arm, left front",
        0xb0ea_2a38 => "Thigh, right front",
        0xb249_c93b => "Shoulder, right",
        0xb28d_1f1a => "Hand, right",
        0xb302_4c9f => "Wrist, right",
        0xb933_9a05 => "Upper arm, left outer",
        0xbba3_35b4 => "Forearm, left outer",
        0xbef4_a1e0 => "Lower leg, right back",
        0xc671_acaf => "Ankle, right outer",
        0xcdd2_0c03 => "Torso, front",
        0xd069_da5a => "Thumb, right",
        0xd249_82fd => "Back of the neck",
        0xd37f_7931 => "Torso, centre",
        0xd5b7_625f => "Knee, left",
        0xd5cf_893b => "Torso, right",
        0xd75a_045f => "Fingers, right",
        0xd775_abe6 => "Elbow, left back",
        0xdbd8_d6c2 => "Ankle, left back",
        0xe125_1173 => "Forearm, left back",
        0xeb63_6bb7 => "Thigh, left back",
        0xec45_046e => "Eyebrow, left",
        0xf13c_c158 => "Foot, left",
        0xf4a6_aca1 => "Knee, right",
        0xfcc0_c531 => "Ear, left back",
        0xfd86_6d63 => "Wrist, left outer",
        _ => return None,
    })
}
