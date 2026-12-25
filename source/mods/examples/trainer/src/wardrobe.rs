//! The clothing and customization browser. The archive supplies item IDs, exact variants,
//! garment slots, labels and fit evidence. The game remains responsible for applying items.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::String;
use alloc::vec::Vec;
use alloc::{format, vec};

use zrox::appearance::Item;
use zrox::menu::{Event, Menu, Page, Row};
use zrox::{Game, Model, Result};

use crate::{catalog_data, garment_names, modmee_catalog, openvi_assets, presets, ward_item_key, wd_tables, CLOTHES, WARDROBE, WARDROBE_ITEM, WARDROBE_LIST};

pub const GROUP: u32 = 38;
const FILTER: u32 = 39;
pub const BODY_VALUES: u32 = 501;
/// Clothes & customization > All Clothes: every clothing item in the game.
pub const ALL_CLOTHES: u32 = 475;
/// Clothes & customization > Models Default Clothes: what this model's own looks use.
pub const DEFAULT_CLOTHES: u32 = 476;
/// Clothes & customization > Body & Face: body shapes, anatomy, heads, eyes, teeth, skin & effects.
pub const FACE_BODY_HAIR: u32 = 479;
/// Character Customization > ModMee category tab (Clothes, Jewellery & Accessories, Hair & Beard, Makeup & Nails).
pub const MODMEE_TAB: u32 = 930;
/// The groups on Body & Face, in the order shown: Body, Face & Makeup (heads/eyes/teeth), Effects.
const FACE_GROUPS: [usize; 3] = [10, 1, 9];
/// The clothing groups (hats & eyewear, tops & outfits, bottoms, shoes, accessories).
const CLOTHING_GROUPS: core::ops::RangeInclusive<usize> = 2..=6;
const PAGE_SIZE: usize = 72;
const TATTOOS: usize = 7;
pub const HAIR_COLOR_SLOT: u32 = 0x83bc_550a;
pub(crate) const HAIR_STYLE_SLOT: u32 = 0x864b_03ae;
pub const HAIR_COLOR_KEY: &str = "wardrobe.hair-color";
const GROUPS: [&str; 12] = [
    "Hair",
    "Face & Makeup",
    "Hats & Eyewear",
    "Tops & Outfits",
    "Bottoms",
    "Shoes",
    "Accessories",
    "Tattoos",
    "Body Hair",
    "Effects",
    "Body",
    "Other",
];
const GROUP_ORDER: [usize; 12] = [3, 4, 5, 2, 6, 10, 1, 0, 8, 7, 9, 11];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Fit {
    #[default]
    Both,
    Male,
    Female,
}

impl Fit {
    const OPTIONS: [Self; 3] = [Self::Both, Self::Male, Self::Female];

    fn matches(self, sex: u8) -> bool {
        match self {
            Self::Both => true,
            Self::Male => sex == 0 || (sex & 1) != 0,
            Self::Female => sex == 0 || (sex & 2) != 0,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Both => "Both",
            Self::Male => "Male",
            Self::Female => "Female",
        }
    }
}

#[derive(Clone)]
pub struct Entry {
    pub item: Item,
    pub slot: u32,
    pub label: String,
    pub source: Option<Model>,
    drawable: &'static str,
    family: u32,
    color: Option<&'static str>,
    texture: u32,
    style: u32,
    imported: bool,
    group: usize,
    section: &'static str,
    /// Exact ModMee category index (0..42), or `None` for body parts / body shapes / effects.
    cat: Option<u8>,
    sex: u8,
    search: String,
}

#[derive(Clone, Copy)]
struct Known {
    slot: u32,
    name: &'static str,
    sex: u8,
}

/// The game's body shape categories (its `bodyshape…` wardrobe categories, by hash, sorted). Each
/// holds values of one shape of the shared body, which men and women alike use: a model built on
/// that body takes any of them, not only the ones its own looks use.
const BODY_SHAPES: [u32; 37] = [
    0x06AC_E83B, 0x0D1E_1E17, 0x0FB7_213C, 0x127B_FC6A, 0x1760_2C9C, 0x19E0_80D1, 0x1BF7_ABF8, 0x1F4B_44FB,
    0x209F_6D73, 0x2F4A_4518, 0x3D02_1A99, 0x4267_DD15, 0x455C_2057, 0x472D_14AF, 0x5CD3_731A, 0x6A11_0F78,
    0x6DD0_C267, 0x7676_01EE, 0x79E3_B7FC, 0x7ADB_761F, 0x7AE5_DD5E, 0x7BEA_1930, 0x8908_2BAE, 0x8B6E_D8A8,
    0x90DC_C65A, 0xA024_7E2D, 0xAF40_1FA6, 0xB9CB_66E9, 0xBD8B_3095, 0xC3F0_FF7D, 0xE52A_2D00, 0xE6DD_D8D7,
    0xE740_422F, 0xF40F_8855, 0xFABD_7980, 0xFC5D_B08D, 0xFEC9_C3CD,
];

/// The game's anatomy categories (`bodygenitals`, `bodynipples`, `bodygenitals2`, `bodynipples2`):
/// settings of the shared body like the shapes, each used by one sex's body only (`true`: the
/// female body). Their values cover the nipples with their areolae, and the genitals.
const ANATOMY: [(u32, bool); 4] = [
    (0x2A7A_13A4, false),
    (0x560B_FB65, true),
    (0xC8BC_4E01, true),
    (0xDC6B_933B, true),
];

/// Jason's and Lucia's own models (adults).
const STORY_MODELS: [u64; 2] = [0xFBF1_DAE4_1545_B75D, 0x6B13_B6B4_3F95_9856];

/// The anatomy category `slot` belongs to (`Some(female)`), if any.
fn anatomy_of(slot: u32) -> Option<bool> {
    ANATOMY.iter().find(|(s, _)| *s == slot).map(|&(_, female)| female)
}

/// Which body's anatomy every value of fits a model (`Some(female)`): one whose own looks use that
/// body's anatomy and that is a confirmed adult (Jason, Lucia, or an adult head the game's data
/// confirms). `None`: only the model's own anatomy values.
fn anatomy_for(model: Model, archive: Option<openvi_assets::ModelAssets>, items: &[Item]) -> Option<bool> {
    let adult = STORY_MODELS.contains(&model.hash()) || crate::npc_body::adult_class(items).is_some();
    if !adult {
        return None;
    }
    let own = |item: Item| {
        openvi_assets::wardrobe_item(item).and_then(|g| anatomy_of(g.slot))
    };
    items.iter().find_map(|&item| own(item)).or_else(|| {
        let assets = archive?;
        openvi_assets::wardrobe().filter(|g| anatomy_of(g.slot).is_some()).find(|g| assets.part(g.item).is_some()).and_then(|g| anatomy_of(g.slot))
    })
}

/// Whether `slot` holds a setting of the body itself: a body shape, or a nipple or genital setting.
pub fn is_body_setting(slot: u32) -> bool {
    is_body_shape(slot) || anatomy_of(slot).is_some()
}

/// Whether `slot` is one of the body shape categories.
pub fn is_body_shape(slot: u32) -> bool {
    BODY_SHAPES.binary_search(&slot).is_ok()
}

/// Whether a model is built on the shared body (its looks or what it wears use a body shape), so
/// every body shape value fits it.
fn uses_body_shapes(archive: Option<openvi_assets::ModelAssets>, items: &[Item]) -> bool {
    items.iter().any(|&item| openvi_assets::wardrobe_item(item).is_some_and(|g| is_body_shape(g.slot)))
        || archive.is_some_and(|assets| {
            openvi_assets::wardrobe().any(|g| is_body_shape(g.slot) && assets.part(g.item).is_some())
        })
}

fn body_area(name: &str) -> &'static str {
    let name = name.to_ascii_lowercase();
    for (words, area) in [
        (&["nipple", "areola"][..], "Nipples & areolae"),
        (&["genital", "groin"], "Genitals"),
        (&["butt", "glute"], "Butt"),
        (&["belly", "stomach", "abdomen", "oblique", "waist"], "Stomach & waist"),
        (&["breast", "chest", "pectoral"], "Chest"),
        (&["hip"], "Hips"),
        (&["thigh", "calf", "leg", "knee"], "Legs"),
        (&["arm", "shoulder", "elbow"], "Arms & shoulders"),
        (&["neck"], "Neck"),
        (&["back"], "Back"),
        (&["height", "build", "full body", "muscle", "weight"], "Build & proportions"),
        (&["skin", "complexion"], "Skin & complexion"),
    ] {
        if words.iter().any(|word| name.contains(word)) {
            return area;
        }
    }
    "Other body settings"
}

pub fn classify(slot: u32, drawable: &str) -> (usize, &'static str) {
    if drawable.starts_with("hand_") && drawable.contains("_nude") {
        return (10, "Upper body skin");
    }
    if drawable.starts_with("feet_") && drawable.contains("_nude") {
        return (10, "Lower body skin");
    }
    if drawable.starts_with("bodygenitals") {
        return (10, "Genitals");
    }
    if drawable.starts_with("bodynipples") {
        return (10, "Nipples & areolae");
    }
    let table = wd_tables::category(slot).filter(|(name, _)| !name.starts_with("Category ") && !name.contains(" ? "));
    if table.is_none() {
        if let Some((_, group, section)) = crate::garment_names::category(slot) {
            return (group as usize, section);
        }
    }
    let (category, group) = table.or_else(|| wd_tables::category(slot)).unwrap_or(("", 11));
    let group = group as usize;
    match category {
        "Heads" => (1, "Heads & faces"),
        "Eyes" => (1, "Eyes"),
        "Teeth" => (1, "Teeth"),
        "Blood Head" | "Dirtdefinition" => (9, "Blood & dirt"),
        "Loot Bag" => (6, "Bags"),
        "T-Shirt" => (3, "T-shirts"),
        _ if group == 10 => (10, body_area(category)),
        _ if !category.is_empty() && !category.starts_with("Category ") => (group, category),
        _ => (group, OTHER_SECTIONS[group.min(OTHER_SECTIONS.len() - 1)]),
    }
}

/// Where items of a category nobody has named go, by group.
const OTHER_SECTIONS: [&str; 12] = [
    "More hair options", "More face options", "More headwear", "More tops", "More bottoms", "More footwear",
    "More accessories", "More tattoos", "More body hair", "More effects", "More body settings", "More items",
];
/// What one item of such a category is called, by group ("Body Setting 4").
const OTHER_ITEMS: [&str; 12] = [
    "Hair Option", "Face Option", "Headwear Option", "Top", "Bottoms", "Footwear",
    "Accessory", "Tattoo", "Body Hair Option", "Effect", "Body Setting", "Wardrobe Option",
];

/// The name an item without a mesh shares with the rest of its category: the category's own name.
fn category_label(slot: u32) -> Option<&'static str> {
    wd_tables::category(slot)
        .map(|(name, _)| match name {
            "Bodygenitals2" => "Genitals",
            "Bodynipples2" => "Nipples",
            "Dirtdefinition" => "Dirt",
            name => name,
        })
        .filter(|name| !name.starts_with("Category ") && !name.contains(" ? "))
        .or_else(|| crate::garment_names::category(slot).map(|(name, _, _)| name))
}

/// True for the layers required to assemble a character's base appearance.
pub fn core_slot(slot: u32, drawable: &str) -> bool {
    core_region(slot, drawable).is_some()
}

pub fn core_region(slot: u32, drawable: &str) -> Option<&'static str> {
    let (_, section) = classify(slot, drawable);
    matches!(
        section,
        "Heads & faces" | "Eyes" | "Teeth" | "Genitals" | "Nipples & areolae" | "Upper body skin" | "Lower body skin"
    )
    .then_some(section)
}

pub fn appearance_required(slot: u32, drawable: &str) -> bool {
    let (group, _) = classify(slot, drawable);
    core_slot(slot, drawable) || matches!(group, 0..=5 | 7 | 8 | 10)
}

pub fn is_clothing(slot: u32, drawable: &str) -> bool {
    matches!(classify(slot, drawable).0, 2..=6)
        && !core_slot(slot, drawable)
        && wd_tables::category(slot).is_none_or(|(name, _)| !matches!(name, "Hands" | "Feet"))
}

/// True for persistent character identity layers (hair, hair color, face/makeup, brows, lashes,
/// nails, tattoos, body hair, body shapes, anatomy, and core body meshes) that must stick when
/// the game changes clothes, hats, glasses, or mission outfits outside the trainer.
pub fn is_identity_slot(slot: u32, drawable: &str) -> bool {
    if core_slot(slot, drawable)
        || is_body_setting(slot)
        || slot == HAIR_STYLE_SLOT
        || slot == HAIR_COLOR_SLOT
    {
        return true;
    }
    let lower = drawable.to_ascii_lowercase();
    if lower.contains("fingernail")
        || lower.contains("toenail")
        || lower.starts_with("head_")
        || lower.starts_with("hand_")
        || lower.starts_with("feet_")
        || lower.starts_with("hair")
        || lower.starts_with("brow")
        || lower.starts_with("lash")
        || lower.starts_with("beard")
        || lower.starts_with("makeup")
    {
        return true;
    }
    let (group, _) = classify(slot, drawable);
    matches!(group, 0 | 1 | 7 | 8 | 10)
}

/// True for headwear, masks, eyewear, gloves, bags, and similar accessories toggled from the
/// in-game ITEMS wheel (never core body meshes or hair).
pub fn is_quick_accessory(g: &Game<'_>, model: Model, item: Item) -> bool {
    let (slot, drawable) = part(g, model, item);
    if core_slot(slot, drawable) || slot == HAIR_STYLE_SLOT || slot == HAIR_COLOR_SLOT || is_body_setting(slot) {
        return false;
    }
    if matches!(classify(slot, drawable).0, 2 | 6) {
        return true;
    }
    if crate::reference_data::appearance(item.hash).is_some_and(|r| matches!(r.category, 17..=27)) {
        return true;
    }
    let lower = drawable.to_ascii_lowercase();
    ["hat", "cap", "mask", "balaclava", "glass", "shades", "visor", "helmet", "bandana", "scarf", "goggle", "glove", "bag"]
        .iter()
        .any(|k| lower.contains(k))
}

/// Slot information for an equipped item, preferring the same model's archived appearance.
pub fn part(g: &Game<'_>, model: Model, item: Item) -> (u32, &'static str) {
    let archived = openvi_assets::model(model)
        .and_then(|assets| assets.part(item))
        .map(|part| (part.slot, part.drawable))
        .or_else(|| openvi_assets::wardrobe_item(item).map(|part| (part.slot, part.drawable)));
    let runtime = g.item_wardrobe_info(item.hash).category;
    archived.map_or((runtime, ""), |(slot, mesh)| (if slot != 0 { slot } else { runtime }, mesh))
}

fn garment_label(garment: openvi_assets::Garment, known: Option<Known>, section: &str) -> String {
    let name = known.map(|k| k.name).or_else(|| wd_tables::item_name(garment.item.hash));
    if let Some(name) = name {
        return readable_name(name);
    }
    let color = wd_tables::word(garment.color);
    let style = wd_tables::word(garment.style);
    let category = wd_tables::category(garment.slot)
        .map(|(label, _)| label)
        .filter(|name| !name.starts_with("Category ") && !name.contains(" ? "))
        .unwrap_or(section);
    let (_, section) = classify(garment.slot, garment.drawable);
    let label = match section {
        "Upper body skin" | "Lower body skin" | "Genitals" | "Nipples & areolae" => section,
        _ => category,
    };
    let mut words = Vec::new();
    if let Some(color) = color {
        words.push(color);
    }
    if let Some(style) = style.filter(|w| !label.to_ascii_lowercase().contains(&w.to_ascii_lowercase())) {
        words.push(style);
    }
    words.push(if label == "Unclassified" { "Wardrobe item" } else { label });
    words.join(" ")
}

fn readable_name(name: &str) -> String {
    let clean = name.trim_end_matches(|c: char| c.is_ascii_digit() || c == '#' || c == ' ');
    if clean.is_empty() || clean.contains('_') {
        String::new()
    } else {
        String::from(clean)
    }
}

/// The unnumbered name a garment family is listed under.
fn clothing_family_label(label: &str) -> &str {
    let Some((base, number)) = label.rsplit_once(' ') else { return label };
    let digits = number.trim_start_matches('#');
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return label;
    }
    let stem = base.trim_end_matches([' ', '·', '-', '#']);
    if stem.is_empty() { label } else { stem }
}

impl Entry {
    pub fn modmee_cat(&self) -> Option<u8> {
        self.cat
    }

    pub fn uses_native_piece(&self) -> bool {
        !self.is_body_part()
            && matches!(self.item.variant, 0 | openvi_assets::DEFAULT_VARIANT)
            && crate::reference_data::appearance(self.item.hash).is_some()
    }

    pub fn is_grill(&self) -> bool {
        self.cat == Some(40)
            || self.slot == 0xAE8A_68C5
            || crate::reference_data::appearance(self.item.hash).is_some_and(|piece| piece.category == 40)
    }

    pub fn is_facial_hair(&self) -> bool {
        self.cat == Some(33)
            || self.section.eq_ignore_ascii_case("Facial Hair")
            || crate::reference_data::appearance(self.item.hash)
                .is_some_and(|piece| piece.section.eq_ignore_ascii_case("Facial Hair"))
    }

    fn modeled_clothing(&self) -> bool {
        !self.is_body_part() && (self.cat.is_some_and(|c| c != 38) || (matches!(self.group, 2..=6) && (self.imported || self.is_clothing())))
    }

    fn family_label(&self) -> &str {
        if self.modeled_clothing() { clothing_family_label(&self.label) } else { &self.label }
    }

    fn model_style(&self) -> (u32, u32, &'static str) {
        if self.modeled_clothing() {
            if let Some(m) = modmee_catalog::find(self.item.hash) {
                if !m.name.is_empty() {
                    return (zrox::hash::joaat(m.name), self.style, "");
                }
            }
            if let Some(record) = crate::reference_data::appearance(self.item.hash) {
                if !record.name.is_empty() {
                    return (zrox::hash::joaat(record.name), self.style, "");
                }
            }
            if !self.drawable.is_empty() {
                return (0, self.style, self.drawable);
            }
            return (zrox::hash::joaat(&self.label), self.style, "");
        }
        (self.family, self.style, self.drawable)
    }

    /// The game's colour or print name of this style, if it has one.
    pub fn color(&self) -> Option<&'static str> {
        self.color
    }

    /// Its mesh (file) name.
    pub fn drawable(&self) -> &'static str {
        self.drawable
    }

    fn from_archive(mut garment: openvi_assets::Garment, known: Option<Known>) -> Self {
        let modmee = modmee_catalog::find(garment.item.hash);
        if garment.slot == 0 {
            if let Some(slot) = modmee.map(|m| m.slot).filter(|&s| s != 0) {
                garment.slot = slot;
            } else if let Some(known) = known {
                garment.slot = known.slot;
            }
        }
        let (legacy_group, legacy_section) = classify(garment.slot, garment.drawable);
        let is_body = legacy_group == 10 || core_slot(garment.slot, garment.drawable) || is_body_setting(garment.slot);
        let is_effect = legacy_group == 9;
        let reference = crate::reference_data::appearance(garment.item.hash);

        let cat = if is_body || is_effect {
            None
        } else if let Some(m) = modmee {
            Some(m.cat)
        } else if let Some(c) = modmee_catalog::slot_to_cat(garment.slot) {
            Some(c)
        } else if let Some(r) = reference.filter(|r| (r.category as usize) < modmee_catalog::CATS.len()) {
            Some(r.category)
        } else {
            match legacy_group {
                0 => Some(31),
                2 => Some(17),
                3 => Some(0),
                4 => Some(10),
                5 => Some(15),
                6 => Some(42),
                7 => Some(38),
                8 => Some(33),
                11 => Some(30),
                _ => None,
            }
        };

        let (group, section) = if let Some(c) = cat {
            (modmee_catalog::cat_to_legacy_group(c), modmee_catalog::cat_name(c))
        } else {
            (legacy_group, legacy_section)
        };

        let catalog = garment_names::catalog_label(garment.item.hash);
        let official = crate::customization_labels::archived(garment.item.hash).map(|(_, name)| name)
            .filter(|name| catalog.name.is_some() || catalog.style != Some(*name));
        let mesh = crate::garment_names::mesh_label(garment.drawable);
        let clothing = (2..=6).contains(&group);
        let (fallback_label, fallback_style) = match (official, mesh) {
            (Some(name), Some(mesh)) if clothing => (Some(mesh), Some(name)),
            (Some(name), _) => (Some(String::from(name)), None),
            (None, mesh) => (mesh, None),
        };
        let known_category = !section.starts_with("More ") && section != "Other body settings";

        let label = if let Some(m) = modmee.filter(|m| !m.name.is_empty()) {
            String::from(m.name)
        } else {
            reference.filter(|r| !r.name.is_empty()).map(|r| String::from(r.name))
                .or_else(|| catalog.name.map(String::from)).or(fallback_label)
                .or_else(|| {
                    let name = known.map(|k| k.name).or_else(|| wd_tables::item_name(garment.item.hash))?;
                    Some(readable_name(name)).filter(|n| !n.is_empty())
                })
                .or_else(|| (!garment.drawable.is_empty() && known_category).then(|| garment_label(garment, known, section)))
                .or_else(|| category_label(garment.slot).map(String::from))
                .unwrap_or_default()
        };
        let style = modmee.and_then(|m| m.variant)
            .or_else(|| reference.and_then(|r| r.texture))
            .or(catalog.style)
            .or(fallback_style)
            .or_else(|| wd_tables::word(garment.color));

        let sex = if let Some(m) = modmee {
            m.sex_mask()
        } else if garment.sex != 0 {
            garment.sex
        } else {
            reference.map_or(0, |r| r.sex)
        };

        let item = Item {
            hash: garment.item.hash,
            variant: modmee_catalog::catalog_variant(garment.item.hash, garment.item.variant),
        };
        let imported = modmee.is_some() || reference.is_some();
        let search = format!("{label} {} {section} {} {}", style.unwrap_or(""), GROUPS[group], garment.drawable)
            .to_ascii_lowercase();
        Self {
            item,
            label,
            slot: garment.slot,
            source: garment.source,
            drawable: garment.drawable,
            family: garment.family,
            color: style,
            texture: garment.color,
            style: if imported && (clothing || cat.is_some()) {
                if item.variant == openvi_assets::DEFAULT_VARIANT || item.variant == 0x4d27_f6a9 { 0 } else { item.variant }
            } else { garment.style },
            imported,
            sex,
            group,
            section,
            cat,
            search,
        }
    }

    pub fn worn(g: &Game<'_>, model: Model, item: Item) -> Self {
        let (mut slot, drawable) = part(g, model, item);
        let modmee = modmee_catalog::find(item.hash);
        if slot == 0 {
            if let Some(s) = modmee.map(|m| m.slot).filter(|&s| s != 0) {
                slot = s;
            }
        }
        let (legacy_group, legacy_section) = classify(slot, drawable);
        let is_body = legacy_group == 10 || core_slot(slot, drawable) || is_body_setting(slot);
        let is_effect = legacy_group == 9;
        let archived = openvi_assets::wardrobe_item(item);
        let reference = crate::reference_data::appearance(item.hash);
        let cat = if is_body || is_effect {
            None
        } else if let Some(m) = modmee {
            Some(m.cat)
        } else if let Some(c) = modmee_catalog::slot_to_cat(slot) {
            Some(c)
        } else if let Some(r) = reference.filter(|r| (r.category as usize) < modmee_catalog::CATS.len()) {
            Some(r.category)
        } else {
            None
        };
        let (group, section) = if let Some(c) = cat {
            (modmee_catalog::cat_to_legacy_group(c), modmee_catalog::cat_name(c))
        } else {
            (legacy_group, legacy_section)
        };
        let catalog = garment_names::catalog_label(item.hash);
        let official = if modmee.is_none() && catalog.name.is_none() {
            crate::customization_labels::name(g, item.hash).filter(|name| catalog.style != Some(name.as_str()))
        } else {
            None
        };
        let mesh = crate::garment_names::mesh_label(drawable);
        let clothing = (2..=6).contains(&group) && mesh.is_some();
        let style = crate::customization_labels::archived(item.hash).map(|(_, name)| name).filter(|_| clothing);
        let mut label = if let Some(m) = modmee.filter(|m| !m.name.is_empty()) {
            String::from(m.name)
        } else if let Some(row) = reference.filter(|r| !r.name.is_empty()) {
            String::from(row.name)
        } else if let Some(name) = catalog.name {
            String::from(name)
        } else if let (true, Some(mesh)) = (clothing, &mesh) {
            mesh.clone()
        } else if let Some(official) = &official {
            official.clone()
        } else if let Some(mesh) = mesh {
            mesh
        } else if let Some(archived) = archived.filter(|a| !a.drawable.is_empty()) {
            garment_label(archived, None, section)
        } else {
            let (known, named) = crate::wardrobe_label(g, item);
            if named && !known.contains(" #") && !known.contains("(style ") {
                readable_name(&known)
            } else {
                category_label(slot).map_or_else(|| String::from(section), String::from)
            }
        };
        if label.is_empty() {
            label = String::from(section);
        }
        Self {
            item,
            label,
            slot,
            source: None,
            drawable,
            group,
            section,
            cat,
            family: archived.map_or(item.hash, |a| a.family),
            color: modmee.and_then(|m| m.variant)
                .or_else(|| archived.and_then(|a| wd_tables::word(a.color)))
                .or_else(|| reference.and_then(|r| r.texture))
                .or(catalog.style)
                .or(style),
            texture: archived.map_or(0, |a| a.color),
            style: archived.map_or(0, |a| a.style),
            imported: modmee.is_some() || reference.is_some(),
            sex: modmee.map_or(0, |m| m.sex_mask()),
            search: String::new(),
        }
    }

    fn family_key(&self) -> (u32, usize, u32, &'static str) {
        if let Some(c) = self.cat {
            let name = modmee_catalog::find(self.item.hash).map(|m| m.name).unwrap_or("");
            if !name.is_empty() {
                return (u32::from(c) + 1, self.group, 0, name);
            }
        }
        if self.drawable.is_empty() && self.imported {
            let name = crate::reference_data::appearance(self.item.hash).map_or("", |r| r.name);
            if !name.is_empty() {
                return (self.slot, self.group, 0, name);
            }
        }
        if self.drawable.is_empty() || self.family != self.item.hash {
            (self.slot, self.group, self.family, "")
        } else {
            (self.slot, self.group, 0, self.drawable)
        }
    }

    fn texture_key(&self) -> (u32, Option<&'static str>, u32) {
        if self.cat.is_some() || self.is_clothing() || (self.imported && matches!(self.group, 2..=6)) {
            (self.texture, self.color, self.item.hash)
        } else if self.color.is_some() {
            (self.texture, self.color, 0)
        } else if self.texture != 0 {
            (self.texture, None, 0)
        } else {
            (0, None, self.item.hash)
        }
    }

    pub fn same_garment(&self, item: Item) -> bool {
        if self.item.hash == item.hash {
            return true;
        }
        openvi_assets::wardrobe_item(item).is_some_and(|other| {
            self.slot == other.slot && (self.family == other.family
                || (!self.drawable.is_empty() && self.drawable == other.drawable))
        })
    }

    pub fn is_clothing(&self) -> bool {
        self.cat.is_some_and(modmee_catalog::is_clothing_cat) || is_clothing(self.slot, self.drawable)
    }

    pub fn is_hairstyle(&self) -> bool {
        self.cat == Some(31) || self.slot == HAIR_STYLE_SLOT
    }

    /// A part of the body itself (head, eyes, teeth, skin, body shape): never taken off. Hair,
    /// makeup, nails, tattoos and body hair are looks and can be removed like clothing.
    pub fn is_body_part(&self) -> bool {
        core_slot(self.slot, self.drawable) || self.group == 10
    }

    fn row(&self, worn: bool, style: Option<&str>) -> Row {
        self.row_with(if worn { "Equipped" } else { "Not Equipped" }, style)
    }

    fn row_with(&self, state: &str, style: Option<&str>) -> Row {
        let detail = style.map_or_else(|| String::from(state), |style| format!("{style} · {state}"));
        Row::submenu(self.label.clone()).detail(detail).description(self.section)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tab {
    Clothes,
    Accessories,
    HairBeard,
    MakeupNails,
}

impl Tab {
    fn title(self) -> &'static str {
        match self {
            Self::Clothes => "Clothes",
            Self::Accessories => "Jewellery & Accessories",
            Self::HairBeard => "Hair & Beard",
            Self::MakeupNails => "Makeup & Nails",
        }
    }

    fn cats(self) -> &'static [u8] {
        match self {
            Self::Clothes => &modmee_catalog::CLOTHES_CATS,
            Self::Accessories => &modmee_catalog::ACCESSORIES_CATS,
            Self::HairBeard => &modmee_catalog::HAIR_BEARD_CATS,
            Self::MakeupNails => &modmee_catalog::MAKEUP_NAILS_CATS,
        }
    }

    fn search_label(self) -> &'static str {
        match self {
            Self::Clothes => "Search Clothes",
            Self::Accessories => "Search Jewellery & Accessories",
            Self::HairBeard => "Search Hair & Beard",
            Self::MakeupNails => "Search Makeup & Nails",
        }
    }
}

#[derive(Clone, Copy)]
enum List {
    All,
    Tab(Tab),
    Cat(u8),
    Section(usize, &'static str),
}

#[derive(Clone, Copy)]
enum ListRow {
    Undo,
    Redo,
    Item(usize),
    BodyValues(usize),
    /// Take off what is worn in the section / category.
    Remove,
    Previous,
    Next,
}

#[derive(Default)]
pub struct Browser {
    fit: Fit,
    catalog: Vec<Entry>,
    catalog_items: BTreeSet<(u32, u32)>,
    families: BTreeMap<(u32, usize, u32, &'static str), Vec<usize>>,
    parents: BTreeMap<(u32, usize, u32), (u32, usize, u32, &'static str)>,
    row_variants: BTreeMap<usize, usize>,
    groups: Vec<usize>,
    group: usize,
    sections: Vec<&'static str>,
    active_tab: Option<Tab>,
    tab_cats: Vec<u8>,
    list: Option<List>,
    page: usize,
    list_rows: Vec<ListRow>,
    body_values: Vec<usize>,
    worn: Vec<Entry>,
    variants: Vec<Entry>,
    selected_variant: usize,
    chosen_textures: BTreeMap<(u32, u32, &'static str), usize>,
    selected_label: String,
    hair_palette: Vec<usize>,
    compatible: BTreeSet<(u32, u32)>,
    preview: Option<Entry>,
    /// A list row's style changed (D-pad Left / Right): try the row on again.
    restyled: bool,
    /// What the character wore before the try-on now running (`None`: no try-on).
    committed: Option<Vec<Item>>,
    observed: Option<Vec<Item>>,
    /// The Undo row's detail: the last change and how many there are.
    undo: (Option<String>, usize),
    /// The Redo row's detail: the last undone change and how many there are.
    redo: (Option<String>, usize),
    /// Browsing ModMee catalog categories (every item matching the Show filter) rather than the
    /// model's Body & Face items.
    all: bool,
    /// Body & Face is open (with `all` off).
    face: bool,
}

impl Browser {
    pub fn open(&mut self, g: &Game<'_>, source: Option<Model>) -> Page {
        self.ensure_catalog(g);
        self.compatible.clear();
        let Ok(ped) = g.player() else { return self.root() };
        let Ok(actor) = ped.model() else { return self.root() };
        let model = source.unwrap_or(actor);
        let swapped = source.is_none().then(|| crate::character_swap::active_model(g)).flatten();
        let worn = crate::wardrobe_piece::worn(g, &ped).unwrap_or_default();
        let learned = crate::model_items(g, model);
        let archive = openvi_assets::model(model);
        let swapped_archive = swapped.and_then(openvi_assets::model);
        let known: Vec<Item> = worn.iter().chain(learned.iter()).copied().collect();
        // Every body shape value, not only the model's own, for a model built on the shared body.
        let shaped = uses_body_shapes(archive, &known) || uses_body_shapes(swapped_archive, &known);
        // Every nipple and genital value of the model's body, for a confirmed adult.
        let anatomy = if shaped { anatomy_for(model, archive, &known) } else { None };
        let body_fit = archive.map(|a| a.fit).filter(|fit| matches!(fit, 1 | 2)).unwrap_or_else(|| known.iter().filter_map(|&item| openvi_assets::wardrobe_item(item))
            .filter(|part| matches!(part.sex, 1 | 2))
            .fold(0, |sex, part| sex | part.sex));
        let mut registered = BTreeMap::new();
        for entry in &self.catalog {
            let shape = shaped && is_body_shape(entry.slot) && entry.drawable.is_empty()
                || anatomy.is_some_and(|female| anatomy_of(entry.slot) == Some(female) && entry.drawable.is_empty());
            let cosmetic = entry.imported
                && matches!(entry.group, 0 | 1 | 8)
                && (entry.sex == 0 || entry.sex == 3 || entry.sex & body_fit != 0);
            let in_archive = archive.is_some_and(|a| a.part(entry.item).is_some())
                || swapped_archive.is_some_and(|a| a.part(entry.item).is_some());
            if cosmetic || (shape || in_archive)
                && *registered.entry(entry.item.hash).or_insert_with(|| g.item_wardrobe_info(entry.item.hash).exists)
                && (entry.item.variant == openvi_assets::DEFAULT_VARIANT || g.wardrobe_variant_exists(entry.item))
            {
                self.compatible.insert(ward_item_key(entry.item));
            }
        }
        let mut added = false;
        for item in worn.into_iter().chain(learned) {
            let key = ward_item_key(item);
            self.compatible.insert(key);
            if self.catalog_items.insert(key) {
                let mut entry = Entry::worn(g, model, item);
                entry.search = format!("{} {} {}", entry.label, entry.color.unwrap_or(""), entry.section).to_ascii_lowercase();
                self.catalog.push(entry);
                added = true;
            }
        }
        if added {
            self.sort_catalog();
        }
        self.root()
    }

    fn group_key(&self, entry: &Entry) -> (u32, usize, u32, &'static str) {
        if is_body_shape(entry.slot) || anatomy_of(entry.slot).is_some() {
            return (entry.slot, entry.group, 0, "");
        }
        if entry.modeled_clothing() && !entry.label.is_empty() {
            return (0, entry.group, zrox::hash::joaat(entry.family_label()), entry.section);
        }
        self.parents.get(&(entry.slot, entry.group, entry.family)).copied()
            .unwrap_or_else(|| entry.family_key())
    }

    fn shows(&self, entry: &Entry) -> bool {
        if entry.cat == Some(38) || entry.group == TATTOOS {
            return false;
        }
        if self.face {
            return FACE_GROUPS.contains(&entry.group) && self.compatible.contains(&ward_item_key(entry.item));
        }
        if self.all {
            return entry.cat.is_some() && !entry.is_body_part() && self.fit.matches(entry.sex);
        }
        // Fallback for non-face compatible browsing (e.g. unit tests)
        !FACE_GROUPS.contains(&entry.group) && self.compatible.contains(&ward_item_key(entry.item))
    }

    fn ensure_catalog(&mut self, g: &Game<'_>) {
        if self.catalog.is_empty() {
            self.fit = Fit::OPTIONS
                .get(g.store().get("wardrobe.fit").and_then(|s| s.parse::<usize>().ok()).unwrap_or(0))
                .copied()
                .unwrap_or_default();
            self.load_catalog(Some(g));
        }
    }

    fn load_catalog(&mut self, game: Option<&Game<'_>>) {
        let mut known = BTreeMap::new();
        for &(hash, slot, _, sex, name) in &catalog_data::WARDROBE {
            let sex = [1, 2, 3][sex as usize];
            known
                .entry(hash)
                .and_modify(|k: &mut Known| k.sex |= sex)
                .or_insert(Known { slot, name, sex });
        }
        let mut archived_ids = BTreeSet::new();
        for item in openvi_assets::wardrobe() {
            self.catalog_items.insert(ward_item_key(item.item));
            archived_ids.insert(item.item.hash);
            self.catalog.push(Entry::from_archive(item, known.get(&item.item.hash).copied()));
        }
        for (hash, data) in known {
            if !archived_ids.contains(&hash) {
                let item = Item {
                    hash,
                    variant: openvi_assets::DEFAULT_VARIANT,
                };
                self.catalog_items.insert(ward_item_key(item));
                self.catalog.push(Entry::from_archive(
                    openvi_assets::Garment {
                        item,
                        slot: data.slot,
                        drawable: "",
                        color: 0,
                        style: 0,
                        sex: data.sex,
                        source: None,
                        family: hash,
                    },
                    Some(data),
                ));
            }
        }
        // Load all ModMee Character Editor catalog & library pieces not already in the archive index
        // (including hairstyles, hair colors, facial hair, makeup, nails, grills, featured masks,
        // Lucia's Own Hair, backpacks, mascot suits, etc.).
        for (hash, m) in modmee_catalog::all() {
            let item = Item {
                hash,
                variant: modmee_catalog::catalog_variant(hash, openvi_assets::DEFAULT_VARIANT),
            };
            if self.catalog_items.contains(&ward_item_key(item)) {
                continue;
            }
            let runtime_slot = game.map_or(0, |g| g.item_wardrobe_info(hash).category);
            let slot = if m.slot != 0 {
                m.slot
            } else if m.cat == 32 {
                HAIR_COLOR_SLOT
            } else if m.cat == 40 {
                0xAE8A_68C5
            } else if runtime_slot != 0 {
                runtime_slot
            } else {
                zrox::hash::joaat(m.cat_name())
            };
            self.catalog_items.insert(ward_item_key(item));
            self.catalog.push(Entry::from_archive(
                openvi_assets::Garment {
                    item,
                    slot,
                    drawable: "",
                    color: 0,
                    style: 0,
                    sex: m.sex_mask(),
                    source: None,
                    family: hash,
                },
                None,
            ));
        }
        // Registry-backed items can be absent from the unpacked mesh index (e.g. cosmetic teeth).
        for (hash, row) in crate::reference_data::appearances() {
            let Some(g) = game else { break };
            if row.name.is_empty() {
                continue;
            }
            let item = Item { hash, variant: openvi_assets::DEFAULT_VARIANT };
            if self.catalog_items.contains(&ward_item_key(item)) {
                continue;
            }
            let info = g.item_wardrobe_info(hash);
            let grillz = row.category == 40;
            let section_slot = zrox::hash::joaat(row.section);
            self.catalog_items.insert(ward_item_key(item));
            self.catalog.push(Entry::from_archive(openvi_assets::Garment {
                item, slot: if grillz { 0xAE8A_68C5 } else if row.category == 32 { HAIR_COLOR_SLOT }
                    else if info.category != 0 { info.category } else { section_slot },
                drawable: "", color: 0, style: 0,
                sex: row.sex, source: None, family: hash,
            }, None));
        }
        // Categories nobody has named: "Body Setting 1", "Body Setting 2", ... (one number per
        // category, in hash order), shared by the category's items, which are cycled as styles.
        let mut unnamed: BTreeMap<(usize, u32), usize> = BTreeMap::new();
        for e in self.catalog.iter().filter(|e| e.label.is_empty()) {
            unnamed.entry((e.group, e.slot)).or_insert(0);
        }
        let mut counters = [0usize; GROUPS.len()];
        for (&(group, _), n) in unnamed.iter_mut() {
            counters[group] += 1;
            *n = counters[group];
        }
        for e in self.catalog.iter_mut().filter(|e| e.label.is_empty()) {
            let n = unnamed[&(e.group, e.slot)];
            e.label = format!("{} {n}", OTHER_ITEMS[e.group.min(OTHER_ITEMS.len() - 1)]);
            e.search = format!("{} {} {}", e.label, e.section, GROUPS[e.group]).to_ascii_lowercase();
        }
        self.sort_catalog();
    }

    fn sort_catalog(&mut self) {
        self.catalog.sort_by(|a, b| {
            a.group
                .cmp(&b.group)
                .then_with(|| a.section.cmp(b.section))
                .then_with(|| crate::garage::natural_cmp(&a.label, &b.label))
                .then_with(|| crate::garage::natural_cmp(a.color.unwrap_or(""), b.color.unwrap_or("")))
                .then_with(|| a.search.cmp(&b.search))
                .then_with(|| ward_item_key(a.item).cmp(&ward_item_key(b.item)))
        });
        self.families.clear();
        self.parents.clear();
        for entry in &self.catalog {
            if entry.family == entry.item.hash && !entry.drawable.is_empty() {
                self.parents.insert((entry.slot, entry.group, entry.family), entry.family_key());
            }
        }
        self.row_variants.clear();
        self.hair_palette.clear();
        for (i, item) in self.catalog.iter().enumerate() {
            self.families.entry(self.group_key(item)).or_default().push(i);
            if item.slot == HAIR_COLOR_SLOT && item.sex == 3 {
                self.hair_palette.push(i);
            }
        }
    }

    fn variants_for(&self, entry: &Entry) -> &[usize] {
        self.families.get(&self.group_key(entry)).map(Vec::as_slice).unwrap_or(&[])
    }

    fn modeling_match(a: &Entry, b: &Entry) -> bool {
        a.sex == 0 || b.sex == 0 || a.sex & b.sex != 0
    }

    fn list_styles(&self, entry: &Entry, current: usize) -> Vec<usize> {
        let picked = &self.catalog[current];
        let mut seen = BTreeSet::new();
        self.variants_for(entry).iter().copied().filter(|&i| {
            let option = &self.catalog[i];
            self.shows(option) && Self::modeling_match(picked, option) && seen.insert(option.model_style())
        }).collect()
    }

    fn texture_for_style(&self, entry: &Entry, style: usize, seed: u64) -> usize {
        let picked = &self.catalog[style];
        let choices: Vec<_> = self.variants_for(entry).iter().copied().filter(|&i| {
            let option = &self.catalog[i];
            self.shows(option) && Self::modeling_match(picked, option) && option.model_style() == picked.model_style()
        }).collect();
        choices.get(seed as usize % choices.len().max(1)).copied().unwrap_or(style)
    }

    fn item_options(&self, texture: bool) -> Vec<usize> {
        let Some(current) = self.choice() else { return Vec::new() };
        if texture {
            let mut seen = BTreeSet::new();
            self.variants.iter().enumerate().filter_map(|(index, entry)| {
                (entry.model_style() == current.model_style() && seen.insert(entry.texture_key())).then_some(index)
            }).collect()
        } else {
            let mut styles = BTreeMap::new();
            for (index, entry) in self.variants.iter().enumerate() {
                let key = entry.model_style();
                let best = styles.entry(key).or_insert(index);
                if index == self.selected_variant || (key != current.model_style()
                    && entry.color == current.color && self.variants[*best].color != current.color) {
                    *best = index;
                }
            }
            let mut indices: Vec<_> = styles.into_values().collect();
            indices.sort_by(|&a, &b| crate::garage::natural_cmp(&self.variants[a].label, &self.variants[b].label));
            indices
        }
    }

    fn list_color_variants(&self, entry: &Entry) -> Vec<usize> {
        let mut seen = BTreeSet::new();
        self.variants_for(entry).iter().copied().filter(|&i| {
            let option = &self.catalog[i];
            self.shows(option) && seen.insert(option.texture_key())
        }).collect()
    }

    /// The wardrobe section the showcase camera frames for this page (`None`: not a wardrobe page).
    pub fn showcase_section(&self, page: u32) -> Option<&'static str> {
        match page {
            WARDROBE | FILTER | CLOTHES | ALL_CLOTHES | DEFAULT_CLOTHES => Some("Full"),
            MODMEE_TAB => Some(match self.active_tab {
                Some(Tab::HairBeard | Tab::MakeupNails) => "Heads & faces",
                _ => "Full",
            }),
            GROUP => Some(GROUPS[self.group.min(GROUPS.len() - 1)]),
            WARDROBE_LIST => Some(match self.list {
                Some(List::Cat(cat)) => modmee_catalog::showcase_for_cat(cat),
                Some(List::Tab(Tab::HairBeard | Tab::MakeupNails)) => "Heads & faces",
                Some(List::Section(_, section)) => section,
                _ => "Full",
            }),
            WARDROBE_ITEM => Some(self.choice().map_or("Full", |entry| {
                entry.cat.map_or(entry.section, modmee_catalog::showcase_for_cat)
            })),
            crate::stash_bags::PAGE => Some("Full"),
            _ => None,
        }
    }

    pub fn take_preview(&mut self) -> Option<Entry> {
        self.preview.take()
    }

    fn counts(&self) -> [usize; GROUPS.len()] {
        let mut counts = [0; GROUPS.len()];
        for variants in self.families.values() {
            if let Some(entry) = variants.iter().map(|&i| &self.catalog[i]).find(|e| self.shows(e)) {
                counts[entry.group] += 1;
            }
        }
        counts
    }

    fn cat_counts(&self) -> [usize; modmee_catalog::CATS.len()] {
        let mut counts = [0usize; modmee_catalog::CATS.len()];
        for variants in self.families.values() {
            if let Some(entry) = variants.iter().map(|&i| &self.catalog[i]).find(|e| self.shows(e)) {
                if let Some(c) = entry.cat {
                    if c == 27 && entry.slot == crate::stash_bags::DUFFEL_SLOT_HASH {
                        continue;
                    }
                    if (c as usize) < counts.len() {
                        counts[c as usize] += 1;
                    }
                }
            }
        }
        counts
    }

    /// Number of wearable backpack/parachute clothing items (excluding kit-object duffel bags).
    pub fn backpack_count(&self) -> usize {
        self.cat_counts()[27]
    }

    /// ModMee category index for a row on `MODMEE_TAB`, if any.
    pub fn tab_cat_for_row(&self, row: usize) -> Option<u8> {
        row.checked_sub(3).and_then(|i| self.tab_cats.get(i).copied())
    }

    /// Opens the wearable Parachute & Backpacks list (`cat == 27`, excluding non-wearable duffel kits).
    pub fn open_backpacks_list(&mut self, g: &Game<'_>, menu: &mut Menu) {
        self.all = true;
        self.face = false;
        self.page = 0;
        let list = List::Cat(27);
        self.list = Some(list);
        let mut page = self.list_page(g, list, "");
        page.title = String::from("Parachute & Backpacks");
        menu.push(page);
    }

    /// The wardrobe page's Undo and Redo rows.
    pub fn undo_rows(&self) -> [Row; 2] {
        let (last, steps) = self.undo.clone();
        let (undone, redo) = self.redo.clone();
        [
            Row::action("Undo Last Change")
                .detail(last.map_or_else(|| String::from("Nothing To Undo"), |label| format!("{label} · {steps} Left")))
                .description("Takes back the last clothing, hair or tattoo change. Press again to keep going back."),
            Row::action("Redo Last Change")
                .detail(undone.map_or_else(|| String::from("Nothing To Redo"), |label| format!("{label} · {redo} Left")))
                .description("Puts back the last change you undid. Press again to keep going forward, as far as you went back."),
        ]
    }

    /// Sets what the Undo and Redo rows show: the last change (and the last undone one) and how
    /// many there are.
    pub fn set_undo(&mut self, last: Option<String>, count: usize, undone: Option<String>, redo: usize) {
        self.undo = (last, count);
        self.redo = (undone, redo);
    }

    /// What is worn of a section's items.
    fn worn_in_section(&self, g: &Game<'_>, section: &str, worn: &[Item]) -> Vec<Item> {
        let Ok(model) = g.player().and_then(|p| p.model()) else { return Vec::new() };
        worn.iter().copied().filter(|&item| {
            let (slot, drawable) = part(g, model, item);
            let (_, here) = classify(slot, drawable);
            here == section && !core_slot(slot, drawable)
        }).collect()
    }

    /// What is worn in an exact ModMee category.
    fn worn_in_cat(&self, g: &Game<'_>, cat: u8, worn: &[Item]) -> Vec<Item> {
        let Ok(model) = g.player().and_then(|p| p.model()) else { return Vec::new() };
        worn.iter().copied().filter(|&item| {
            let (slot, drawable) = part(g, model, item);
            if core_slot(slot, drawable) || is_body_setting(slot) {
                return false;
            }
            modmee_catalog::cat_for_item(item.hash, slot) == Some(cat)
        }).collect()
    }

    /// The wardrobe entry a list row shows, in its chosen style.
    fn row_entry(&self, row: usize) -> Option<&Entry> {
        match self.list_rows.get(row).copied()? {
            ListRow::Item(i) => self.catalog.get(self.row_variants.get(&i).copied().unwrap_or(i)),
            _ => None,
        }
    }

    /// What trying on a list row does, against what was worn before the preview (`committed`).
    pub fn try_on_action(&self, g: &Game<'_>, row: usize, committed: &[Item]) -> crate::dressing::Action {
        use crate::dressing::Action;
        match self.list_rows.get(row).copied() {
            Some(ListRow::Item(_)) => {
                let Some(entry) = self.row_entry(row) else { return Action::Nothing };
                if committed.iter().any(|&w| ward_item_key(w) == ward_item_key(entry.item)) {
                    return Action::Details;
                }
                let dye = if entry.is_hairstyle() && !entry.uses_native_piece() {
                    self.hair_color(g).map(|e| e.item)
                } else {
                    None
                };
                Action::Wear(entry.clone(), dye)
            }
            Some(ListRow::Remove) => match self.list {
                Some(List::Cat(cat)) => {
                    let items = self.worn_in_cat(g, cat, committed);
                    if items.is_empty() { Action::Nothing } else { Action::Remove(items) }
                }
                Some(List::Section(_, section)) => {
                    let items = self.worn_in_section(g, section, committed);
                    if items.is_empty() { Action::Nothing } else { Action::Remove(items) }
                }
                _ => Action::Nothing,
            },
            _ => Action::Nothing,
        }
    }


    /// The label for keeping a list row ("Wore Black Fedora").
    pub fn try_on_label(&self, row: usize) -> String {
        match (self.list_rows.get(row).copied(), self.row_entry(row)) {
            (Some(ListRow::Remove), _) => match self.list {
                Some(List::Cat(cat)) => format!("Removed {}", modmee_catalog::cat_name(cat)),
                Some(List::Section(_, section)) => format!("Took off {section}"),
                _ => String::from("Took off items"),
            },
            (_, Some(entry)) => match entry.color {
                Some(style) => format!("Wore {} ({style})", entry.label),
                None => format!("Wore {}", entry.label),
            },
            _ => String::from("Changed clothing"),
        }
    }

    /// Opens the item page of a list row (A on what you already wear).
    pub fn open_row_details(&mut self, g: &Game<'_>, menu: &mut Menu, row: usize, pending: bool) -> Result<()> {
        let Some(entry) = self.row_entry(row).cloned() else { return Ok(()) };
        let label = menu.page().and_then(|p| p.rows.get(row)).map_or_else(|| entry.label.clone(), |r| r.label.clone());
        self.choose(entry, label, false);
        if let Some(page) = self.item_page(g, pending)? {
            menu.push(page);
        }
        Ok(())
    }

    /// Marks the look kept before a try-on, so the list tells kept items from tried-on ones.
    pub fn set_committed(&mut self, committed: Option<Vec<Item>>) {
        self.committed = committed;
    }

    /// The pieces the game wouldn't put on this character (shown as "Doesn't Fit").
    /// The highlighted list row's entry (in its chosen style), for the picture window.
    pub fn row_item(&self, row: usize) -> Option<&Entry> {
        self.row_entry(row)
    }

    /// Whether a list row's style changed since this was last asked.
    pub fn take_restyled(&mut self) -> bool {
        core::mem::take(&mut self.restyled)
    }

    fn root(&mut self) -> Page {
        self.all = true;
        self.face = false;
        let counts = self.cat_counts();
        let tab_total = |tab: Tab| -> usize { tab.cats().iter().map(|&c| counts[c as usize]).sum() };
        let all_total: usize = counts.iter().sum();
        let [undo, redo] = self.undo_rows();
        let rows = vec![
            undo,
            redo,
            Row::submenu("Camera Settings")
                .description("Turn the customization camera and its movement on or off, and adjust it."),
            Row::submenu("Worn Now")
                .description("Inspect, adjust or remove any item currently worn on your character."),
            Row::submenu("Saved Outfits")
                .description("Save, apply, rename or delete an outfit."),
            Row::submenu("Show")
                .detail(self.fit.label())
                .description("Filter catalog items for men, women, or both."),
            Row::submenu("Search All Items")
                .detail(format!("{all_total}"))
                .description("Search every clothing, accessory, hair, beard, makeup and nail item by name or ID."),
            Row::submenu("Clothes")
                .detail(format!("{}", tab_total(Tab::Clothes)))
                .description("T-Shirts & Tops, Shirts, Hoodies, Jackets, Dresses, Pants, Shorts, Skirts, Shoes, Bags and more."),
            Row::submenu("Jewellery & Accessories")
                .detail(format!("{}", tab_total(Tab::Accessories)))
                .description("Hats & Caps, Helmets, Masks, Glasses, Headphones, Necklaces, Watches, Bracelets, Rings, Piercings and Grills."),
            Row::submenu("Hair & Beard")
                .detail(format!("{}", tab_total(Tab::HairBeard)))
                .description("Hairstyles, Hair Color, Facial Hair, Facial Hair & Brow Color, Eyebrows and Chest Hair."),
            Row::submenu("Makeup & Nails")
                .detail(format!("{}", tab_total(Tab::MakeupNails)))
                .description("Makeup and nail styles."),
            Row::submenu("Tattoos")
                .description("Browse, preview, apply or remove tattoos by body area."),
            Row::submenu("Body & Face")
                .description("Body shapes, heads & faces, eyes, teeth, skin and effects."),
            Row::submenu("Physique").description("Strength, body composition, individual muscle and fat regions, and training ranks."),
        ];
        Page::new(WARDROBE, "Character Customization", rows)
    }

    /// ModMee category tab page (Clothes, Jewellery & Accessories, Hair & Beard, Makeup & Nails).
    fn tab_page(&mut self, tab: Tab) -> Page {
        self.all = true;
        self.face = false;
        self.active_tab = Some(tab);
        let counts = self.cat_counts();
        self.tab_cats = tab
            .cats()
            .iter()
            .copied()
            .filter(|&c| counts[c as usize] > 0 || c == 27)
            .collect();
        let bag_extra = if self.tab_cats.contains(&27) {
            zrox::stash_bag::CURATED_BAGS.len()
        } else {
            0
        };
        let total: usize = self.tab_cats.iter().map(|&c| counts[c as usize]).sum::<usize>() + bag_extra;
        let [undo, redo] = self.undo_rows();
        let mut rows = vec![
            undo,
            redo,
            Row::submenu(tab.search_label())
                .detail(format!("{total}"))
                .description("Search every item in this section by name, color or hash."),
        ];
        rows.extend(self.tab_cats.iter().map(|&c| {
            let count = if c == 27 {
                zrox::stash_bag::CURATED_BAGS.len() + counts[c as usize]
            } else {
                counts[c as usize]
            };
            let desc = if c == 27 {
                "Preview and customize duffel/stash bag colors & textures, plus wearable backpacks."
            } else {
                "Browse and live-preview items in this category."
            };
            Row::submenu(modmee_catalog::cat_name(c))
                .detail(format!("{count}"))
                .description(desc)
        }));
        Page::new(MODMEE_TAB, tab.title(), rows)
    }

    /// All Clothes (`all`) or Models Default Clothes: a search over just that, then its groups A-Z.
    fn scope_page(&mut self, all: bool) -> Page {
        self.all = all;
        self.face = false;
        let counts = self.counts();
        self.groups = GROUP_ORDER.into_iter().filter(|&i| counts[i] > 0).collect();
        self.groups.sort_by(|&a, &b| crate::garage::natural_cmp(GROUPS[a], GROUPS[b]));
        let total = counts.iter().sum::<usize>();
        let mut rows = Vec::new();
        if all {
            rows.push(Row::submenu("Show").detail(self.fit.label()).description("Which clothes to list: for men, women or both."));
            rows.push(Row::submenu("Search all items").detail(format!("{total}"))
                .description("Search every clothing item in the game."));
        } else {
            rows.push(Row::submenu("Search all items").detail(format!("{total}"))
                .description("Search only this model's own clothes and customization."));
        }
        rows.extend(self.groups.iter().map(|&i| Row::submenu(GROUPS[i]).detail(format!("{}", counts[i]))));
        if all {
            Page::new(ALL_CLOTHES, "All Clothes", rows)
        } else {
            Page::new(DEFAULT_CLOTHES, "Models Default Clothes", rows)
        }
    }

    /// Body & Face: body shapes, anatomy (nipples & genitals), heads/faces, eyes, teeth, skin & effects.
    fn face_page(&mut self) -> Page {
        self.all = false;
        self.face = true;
        let counts = self.counts();
        self.groups = FACE_GROUPS.into_iter().filter(|&i| counts[i] > 0).collect();
        let total: usize = self.groups.iter().map(|&i| counts[i]).sum();
        let [undo, redo] = self.undo_rows();
        let mut rows = vec![
            undo,
            redo,
            Row::submenu("Search all items").detail(format!("{total}"))
                .description("Search this model's body shapes, anatomy, heads, eyes, teeth and effects."),
        ];
        rows.extend(self.groups.iter().map(|&i| Row::submenu(GROUPS[i]).detail(format!("{}", counts[i]))));
        Page::new(FACE_BODY_HAIR, "Body & Face", rows)
    }

    /// The first group row of the open scope page.
    fn first_group_row(&self) -> usize {
        if self.face { 3 } else if self.all { 2 } else { 1 }
    }

    fn group_page(&mut self, group: usize) -> Page {
        self.group = group;
        let mut sections = BTreeMap::new();
        for variants in self.families.values() {
            if let Some(e) = variants
                .iter()
                .map(|&i| &self.catalog[i])
                .find(|e| e.group == group && self.shows(e))
            {
                *sections.entry(e.section).or_insert(0usize) += 1;
            }
        }
        self.sections = sections.keys().copied().collect();
        let [undo, redo] = self.undo_rows();
        let mut rows = vec![undo, redo];
        rows.extend(sections.into_iter().map(|(name, n)| Row::submenu(name).detail(format!("{n}"))));
        Page::new(GROUP, GROUPS[group], rows)
    }

    fn garment_row(&self, index: usize, selected: usize, worn: &[Item]) -> Row {
        let entry = &self.catalog[index];
        let current = &self.catalog[selected];
        let kept = self.committed.as_deref().unwrap_or(worn);
        let wearing = |items: &[Item]| items.iter().any(|&w| ward_item_key(w) == ward_item_key(current.item));
        let equipped = wearing(kept);
        let trying = !equipped && wearing(worn);
        let styles = self.list_styles(entry, selected);
        let colors = self.list_color_variants(entry);
        let (grouped, at, total, is_color_cycle) = if styles.len() > 1 {
            let at = styles.iter().position(|&idx| self.catalog[idx].model_style() == current.model_style()).unwrap_or(0);
            (true, at, styles.len(), false)
        } else if colors.len() > 1 {
            let at = colors.iter().position(|&idx| idx == selected || self.catalog[idx].texture_key() == current.texture_key()).unwrap_or(0);
            (true, at, colors.len(), true)
        } else {
            (false, 0, 1, false)
        };
        let detail = if grouped {
            current.color.map_or_else(
                || format!("{} {} / {total}", if is_color_cycle { "Variant" } else { "Style" }, at + 1),
                |color| format!("{} / {total} · {color}", at + 1),
            )
        } else {
            current.color.map_or_else(String::new, String::from)
        };
        let state = if equipped {
            "Equipped"
        } else if trying {
            "Trying On"
        } else {
            "Not Equipped"
        };
        let mut row = Row::submenu(entry.family_label())
            .detail(if detail.is_empty() { String::from(state) } else { format!("{detail} · {state}") });
        if grouped {
            row = row.with_slider((100 * at / (total - 1)) as u8)
                .description("Highlight to preview. D-pad Left / Right cycles colors & styles. Select to Wear or Remove.");
        } else {
            row = row.description("Highlight to preview. Select to Wear or Remove.");
        }
        row
    }

    fn list_page(&mut self, g: &Game<'_>, list: List, query: &str) -> Page {
        let query = query.trim().to_ascii_lowercase();
        let words: Vec<_> = query.split_whitespace().collect();
        let id = query.trim_start_matches("0x");
        let hex_query = id.len() >= 4 && id.bytes().all(|b| b.is_ascii_hexdigit());
        let mut families = BTreeSet::new();
        let matches: Vec<_> = self
            .catalog
            .iter()
            .enumerate()
            .filter(|(_, e)| {
                self.shows(e)
                    && match list {
                        List::All => e.slot != crate::stash_bags::DUFFEL_SLOT_HASH,
                        List::Tab(tab) => e.cat.is_some_and(|c| tab.cats().contains(&c)) && e.slot != crate::stash_bags::DUFFEL_SLOT_HASH,
                        List::Cat(27) => e.cat == Some(27) && e.slot != crate::stash_bags::DUFFEL_SLOT_HASH,
                        List::Cat(cat) => e.cat == Some(cat),
                        List::Section(group, section) => e.group == group && e.section == section,
                    }
                    && (words.iter().all(|w| e.search.contains(w)) || (hex_query && format!("{:08x}", e.item.hash).contains(id)))
            })
            .filter(|(_, e)| families.insert(self.group_key(e)))
            .map(|(i, _)| i)
            .collect();
        let there = matches.len();
        self.page = self.page.min(there.saturating_sub(1) / PAGE_SIZE);
        let start = self.page * PAGE_SIZE;
        let end = (start + PAGE_SIZE).min(there);
        let worn = g.player().and_then(|ped| crate::wardrobe_piece::worn(g, &ped)).unwrap_or_default();
        self.list_rows.clear();
        let [undo, redo] = self.undo_rows();
        self.list_rows.push(ListRow::Undo);
        self.list_rows.push(ListRow::Redo);
        let mut rows = vec![undo, redo];
        match list {
            List::Cat(cat) if modmee_catalog::can_remove_category(cat) => {
                let worn_here = self.worn_in_cat(g, cat, &worn).len();
                self.list_rows.push(ListRow::Remove);
                rows.push(Row::action("Remove")
                    .detail(if worn_here == 0 { String::from("Nothing Worn") } else { format!("{worn_here} Worn") })
                    .description("Takes off everything you wear in this category. Highlight to preview, select to keep."));
            }
            List::Section(group, section) if group != 10 => {
                let worn_here = self.worn_in_section(g, section, &worn).len();
                self.list_rows.push(ListRow::Remove);
                rows.push(Row::action("Remove")
                    .detail(if worn_here == 0 { String::from("Nothing Worn") } else { format!("{worn_here} Worn") })
                    .description("Takes off everything you wear in this section. Highlight to preview, select to keep."));
            }
            _ => {}
        }
        if start > 0 {
            self.list_rows.push(ListRow::Previous);
            rows.push(Row::action("Previous page"));
        }
        if end < there {
            self.list_rows.push(ListRow::Next);
            rows.push(Row::action("Next page").detail(format!("{}–{} of {there}", end + 1, (end + PAGE_SIZE).min(there))));
        }
        for &i in &matches[start..end] {
            let entry = &self.catalog[i];
            if is_body_shape(entry.slot) || anatomy_of(entry.slot).is_some() {
                let values: Vec<_> = self.variants_for(entry).iter().copied().filter(|&n| self.shows(&self.catalog[n])).collect();
                let detail = self.body_group_detail(entry, &values, &worn);
                self.list_rows.push(ListRow::BodyValues(i));
                rows.push(Row::submenu(entry.label.clone()).detail(detail));
                continue;
            }
            self.list_rows.push(ListRow::Item(i));
            let variants: Vec<_> = self.variants_for(entry).iter().copied()
                .filter(|&n| self.shows(&self.catalog[n])).collect();
            let selected = self.row_variants.get(&i).copied().filter(|n| variants.contains(n)).unwrap_or_else(|| {
                variants.iter().copied().find(|&n| worn.iter().any(|&w| ward_item_key(w) == ward_item_key(self.catalog[n].item))).unwrap_or(i)
            });
            self.row_variants.insert(i, selected);
            rows.push(self.garment_row(i, selected, &worn));
        }
        if rows.len() <= 2 {
            rows.push(Row::action("No matches").description("Try a shorter name or change the Show filter."));
        }
        let title = match list {
            List::All => "All Items",
            List::Tab(tab) => tab.title(),
            List::Cat(cat) => modmee_catalog::cat_name(cat),
            List::Section(_, section) => section,
        };
        let mut page = Page::new(WARDROBE_LIST, format!("{title} ({there})"), rows).with_search().with_verbatim_text();
        page.search = Some(query);
        page
    }

    pub fn worn_page(&mut self, g: &Game<'_>) -> Result<Page> {
        self.ensure_catalog(g);
        let me = g.player()?;
        let model = me.model()?;
        self.worn = me.worn_items(g)?.into_iter().map(|item| Entry::worn(g, model, item)).collect();
        self.worn.sort_by(|a, b| {
            a.group
                .cmp(&b.group)
                .then_with(|| a.section.cmp(b.section))
                .then_with(|| a.label.cmp(&b.label))
        });
        let [undo, redo] = self.undo_rows();
        let mut rows: Vec<_> = vec![undo, redo];
        rows.extend(self.worn.iter()
            .map(|e| e.row(true, e.color.or_else(|| garment_names::catalog_label(e.item.hash).style))));
        if rows.len() <= 2 {
            rows.push(Row::action("No worn items reported"));
        }
        Ok(Page::new(CLOTHES, "Worn Now", rows).with_verbatim_text())
    }

    fn body_group_detail(&self, group: &Entry, values: &[usize], worn: &[Item]) -> String {
        if let Some((i, &index)) = values.iter().enumerate().find(|(_, &n)| {
            worn.iter().any(|&item| ward_item_key(item) == ward_item_key(self.catalog[n].item))
        }) {
            let value = &self.catalog[index];
            let label = if value.label == group.label {
                value.color.map_or_else(|| format!("Value {}", i + 1), String::from)
            } else {
                value.label.clone()
            };
            format!("{label} · Equipped")
        } else {
            format!("{} Values", values.len())
        }
    }

    pub fn body_value(&self, row: usize) -> Option<&Entry> {
        row.checked_sub(2).and_then(|i| self.body_values.get(i)).and_then(|&index| self.catalog.get(index))
    }

    fn body_values_page(&mut self, g: &Game<'_>, entry: usize) -> Page {
        let group = &self.catalog[entry];
        self.body_values = self.variants_for(group).iter().copied()
            .filter(|&index| self.shows(&self.catalog[index])).collect();
        let worn = g.player().and_then(|ped| crate::wardrobe_piece::worn(g, &ped)).unwrap_or_default();
        let mut options: Vec<_> = self.body_values.iter().copied().enumerate().map(|(i, index)| {
            let value = &self.catalog[index];
            let label = if value.label == group.label {
                value.color.map_or_else(|| format!("Value {}", i + 1), String::from)
            } else {
                value.label.clone()
            };
            Row::action(label).detail(if worn.iter().any(|&item| ward_item_key(item) == ward_item_key(value.item)) {
                "Equipped"
            } else { "" }).description("Select to apply this value.")
        }).collect();
        let mut seen = BTreeSet::new();
        for (index, option) in options.iter_mut().enumerate() {
            if !seen.insert(option.label.clone()) {
                option.label = format!("{} ({})", option.label, index + 1);
            }
        }
        let selected = self.body_values.iter().position(|&index| {
            worn.iter().any(|&item| ward_item_key(item) == ward_item_key(self.catalog[index].item))
        }).unwrap_or(0);
        let [undo, redo] = self.undo_rows();
        let mut rows = vec![undo, redo];
        rows.extend(options);
        Page::new(BODY_VALUES, group.label.clone(), rows).with_selected(selected + 2).with_verbatim_text()
    }

    fn refresh_body_values(&self, g: &Game<'_>, page: &mut Page) {
        let worn = g.player().and_then(|ped| crate::wardrobe_piece::worn(g, &ped)).unwrap_or_default();
        for (row, &index) in self.body_values.iter().enumerate() {
            if let (Some(value), Some(r)) = (self.catalog.get(index), page.rows.get_mut(row + 2)) {
                r.detail = if worn.iter().any(|&item| ward_item_key(item) == ward_item_key(value.item)) {
                    String::from("Equipped")
                } else {
                    String::new()
                };
            }
        }
    }

    pub fn choice(&self) -> Option<&Entry> {
        self.variants.get(self.selected_variant)
    }

    fn hair_color_index(&self, g: &Game<'_>, worn: &[Item]) -> Option<usize> {
        let saved = g
            .store()
            .get(HAIR_COLOR_KEY)
            .and_then(|v| crate::parse_item_list(&v).first().copied());
        let find = |item: Item| {
            self.hair_palette
                .iter()
                .position(|&i| ward_item_key(item) == ward_item_key(self.catalog[i].item))
        };
        saved.and_then(find).or_else(|| worn.iter().copied().find_map(find))
    }

    pub fn hair_color(&self, g: &Game<'_>) -> Option<Entry> {
        let worn = g.player().and_then(|me| me.worn_items(g)).unwrap_or_default();
        let current = self.hair_color_index(g, &worn)?;
        Some(self.catalog[self.hair_palette[current]].clone())
    }

    pub fn cycle_hair_color(&self, g: &Game<'_>, right: bool) -> Option<Entry> {
        if self.hair_palette.is_empty() || !self.choice()?.is_hairstyle() {
            return None;
        }
        let worn = g.player().and_then(|me| me.worn_items(g)).unwrap_or_default();
        let n = self.hair_palette.len();
        let next = self
            .hair_color_index(g, &worn)
            .map_or(0, |i| (i + if right { 1 } else { n - 1 }) % n);
        Some(self.catalog[self.hair_palette[next]].clone())
    }

    fn choose(&mut self, entry: Entry, label: String, _from_worn: bool) {
        self.variants.clear();
        self.chosen_textures.clear();
        self.variants = self.variants_for(&entry)
                    .iter()
                    .map(|&i| &self.catalog[i])
                    .filter(|e| self.shows(e))
                    .cloned()
                    .collect();
        self.variants
            .sort_by(|a, b| (a.color, &a.label, ward_item_key(a.item)).cmp(&(b.color, &b.label, ward_item_key(b.item))));
        self.selected_variant = self
            .variants
            .iter()
            .position(|e| ward_item_key(e.item) == ward_item_key(entry.item))
            .unwrap_or_else(|| {
                self.variants.push(entry);
                self.variants.len() - 1
            });
        self.selected_label = label;
        if let Some(style) = self.choice().map(Entry::model_style) {
            self.chosen_textures.insert(style, self.selected_variant);
        }
    }

    pub fn item_page(&self, g: &Game<'_>, pending: bool) -> Result<Option<Page>> {
        let Some(choice) = self.choice() else { return Ok(None) };
        let worn = crate::wardrobe_piece::worn(g, &*g.player()?)?;
        let has = |items: &[Item]| items.iter().any(|&i| ward_item_key(i) == ward_item_key(choice.item));
        // What was kept before the try-on decides Equipped; what the character shows now, Trying On.
        let present = has(self.committed.as_deref().unwrap_or(&worn));
        let trying = !present && has(&worn);
        let detail = if present {
            "Equipped"
        } else if trying {
            "Trying On"
        } else if pending {
            "Loading…"
        } else {
            "Not Equipped"
        };
        let remove = if choice.is_body_part() {
            "Body Part"
        } else if self.committed.as_deref().unwrap_or(&worn).iter().any(|&item| choice.same_garment(item)) {
            "Equipped"
        } else {
            "Not Equipped"
        };
        let texture_row = |label, names: &[usize], value: Option<&str>, current: usize| {
            let count = names.len();
            let at = names.iter().position(|&i| i == current).unwrap_or(0);
            let mut text = value.map_or_else(
                || if count < 2 { String::from("Default") } else { format!("{} / {count}", at + 1) },
                String::from,
            );
            if value.is_some() && count > 1 {
                text.push_str(&format!(" · {} / {count}", at + 1));
            }
            let row = Row::action(label).detail(text);
            if count > 1 {
                row.with_slider((100 * at / (count - 1)) as u8).with_horizontal_adjustment(true)
                    .description("Use D-pad Left or Right to preview the selection.")
            } else {
                row
            }
        };
        let texture = if choice.is_hairstyle() && !self.hair_palette.is_empty() {
            let dye = self.hair_color_index(g, &worn).unwrap_or(0);
            let palette: Vec<_> = (0..self.hair_palette.len()).collect();
            texture_row("Texture", &palette, Some(&self.catalog[self.hair_palette[dye]].label), dye)
        } else {
            texture_row("Texture", &self.item_options(true), choice.color, self.selected_variant)
        };
        let [undo, redo] = self.undo_rows();
        let mut rows = vec![
            undo,
            redo,
            Row::action("Wear").detail(detail)
                .description("Keep this item with the selected texture and style."),
            texture,
        ];
        let styles = self.item_options(false);
        if styles.len() > 1 {
            rows.push(texture_row("Style", &styles,
                if choice.modeled_clothing() && choice.label != choice.family_label() { Some(choice.label.as_str()) }
                else { wd_tables::word(choice.style) }, self.selected_variant));
        }
        rows.push(Row::action("Remove Item").detail(remove)
            .description("Take off the equipped item from this garment."));
        Ok(Some(Page::new(WARDROBE_ITEM, self.selected_label.clone(), rows).with_selected(2).with_verbatim_text()))
    }

    pub fn show_commit(&self, menu: &mut Menu, worn: &[Item]) {
        let Some(choice) = self.choice() else { return };
        let Some(page) = menu.open_page_mut(WARDROBE_ITEM) else { return };
        let equipped = worn.iter().any(|&piece| ward_item_key(piece) == ward_item_key(choice.item));
        if let Some(wear) = page.rows.get_mut(2) {
            wear.detail = if equipped { "Equipped" } else { "Not Equipped" }.into();
        }
        if !choice.is_body_part() {
            if let Some(remove) = page.rows.last_mut() {
                remove.detail = if worn.iter().any(|&piece| choice.same_garment(piece)) {
                    "Equipped"
                } else {
                    "Not Equipped"
                }.into();
            }
        }
    }

    /// Reuses the snapshot already captured when the preview transaction settled.
    pub fn note_observed(&mut self, worn: Option<Vec<Item>>) {
        self.observed = worn;
    }

    fn refresh_list_labels(&self, g: &Game<'_>, page: &mut Page) {
        let fallback;
        let worn = if let Some(worn) = &self.observed { worn }
            else {
                fallback = g.player().and_then(|ped| crate::wardrobe_piece::worn(g, &ped)).unwrap_or_default();
                &fallback
            };
        let kept = self.committed.as_ref().unwrap_or(worn);
        for row in 0..page.rows.len() {
            let Some(detail) = page.rows.get_mut(row).map(|r| &mut r.detail) else { continue; };
            if let Some(entry) = self.row_entry(row) {
                let key = ward_item_key(entry.item);
                let matches = |items: &[Item]| items.iter().any(|&item| ward_item_key(item) == key);
                let state = if matches(kept) { "Equipped" }
                    else if matches(worn) { "Trying On" } else { "Not Equipped" };
                let current = detail.rsplit(" · ").next().unwrap_or_default();
                if current != state {
                    *detail = detail.rsplit_once(" · ").map_or_else(|| String::from(state), |(style, _)| format!("{style} · {state}"));
                }
            } else if let Some(ListRow::BodyValues(index)) = self.list_rows.get(row).copied() {
                if let Some(group) = self.catalog.get(index) {
                    let values: Vec<_> = self.variants_for(group).iter().copied().filter(|&n| self.shows(&self.catalog[n])).collect();
                    *detail = self.body_group_detail(group, &values, worn);
                }
            } else if matches!(self.list_rows.get(row), Some(ListRow::Remove)) {
                match self.list {
                    Some(List::Cat(cat)) => {
                        let count = self.worn_in_cat(g, cat, kept).len();
                        *detail = if count == 0 { String::from("Nothing Worn") } else { format!("{count} Worn") };
                    }
                    Some(List::Section(_, section)) => {
                        let count = self.worn_in_section(g, section, kept).len();
                        *detail = if count == 0 { String::from("Nothing Worn") } else { format!("{count} Worn") };
                    }
                    _ => {}
                }
            }
        }
    }

    pub fn refresh(&mut self, g: &Game<'_>, menu: &mut Menu, pending: bool) {
        let Some(visible) = menu.page().map(|page| page.id) else { return };
        if !pending {
            if let Some(page) = menu.page_mut().filter(|_| visible == CLOTHES) {
                if let Ok(updated) = self.worn_page(g) {
                    page.set_rows(updated.rows);
                }
            }
            if let Some(page) = menu.page_mut().filter(|_| visible == WARDROBE_LIST) {
                self.refresh_list_labels(g, page);
            }
            if let Some(page) = menu.page_mut().filter(|_| visible == BODY_VALUES) {
                self.refresh_body_values(g, page);
            }
        }
        if let Some(page) = menu.page_mut().filter(|_| visible == WARDROBE_ITEM) {
            if let Ok(Some(updated)) = self.item_page(g, pending) {
                page.title = updated.title;
                page.set_rows(updated.rows);
            }
        }
    }

    pub fn event(&mut self, g: &Game<'_>, menu: &mut Menu, event: &Event, pending: bool) -> Result<bool> {
        match *event {
            // Undo, Redo and Camera Settings: the trainer's.
            Event::Selected { page: WARDROBE, row: 0..=2 } => return Ok(false),
            Event::Selected { page: WARDROBE, row: 3 } => menu.push(self.worn_page(g)?),
            Event::Selected { page: WARDROBE, row: 4 } => menu.push(presets::outfits_page(g)),
            Event::Selected { page: WARDROBE, row: 5 } => {
                self.all = true;
                self.face = false;
                let rows = Fit::OPTIONS
                    .iter()
                    .map(|&fit| Row::action(fit.label()).detail(if fit == self.fit { "Selected" } else { "" }))
                    .collect();
                menu.push(Page::new(FILTER, "Show", rows));
            }
            Event::Selected { page: WARDROBE, row: 6 } => {
                self.all = true;
                self.face = false;
                self.active_tab = None;
                self.page = 0;
                self.list = Some(List::All);
                menu.push(self.list_page(g, List::All, ""));
            }
            Event::Selected { page: WARDROBE, row: 7 } => menu.push(self.tab_page(Tab::Clothes)),
            Event::Selected { page: WARDROBE, row: 8 } => menu.push(self.tab_page(Tab::Accessories)),
            Event::Selected { page: WARDROBE, row: 9 } => menu.push(self.tab_page(Tab::HairBeard)),
            Event::Selected { page: WARDROBE, row: 10 } => menu.push(self.tab_page(Tab::MakeupNails)),
            Event::Selected { page: WARDROBE, row: 11 } => menu.push(crate::tattoos::page()),
            Event::Selected { page: WARDROBE, row: 12 } => menu.push(self.face_page()),
            Event::Selected { page: MODMEE_TAB, row: 0 | 1 } => return Ok(false),
            Event::Selected { page: MODMEE_TAB, row } => {
                self.all = true;
                self.face = false;
                if row == 2 {
                    if let Some(tab) = self.active_tab {
                        self.page = 0;
                        let list = List::Tab(tab);
                        self.list = Some(list);
                        menu.push(self.list_page(g, list, ""));
                    }
                } else if let Some(&cat) = row.checked_sub(3).and_then(|i| self.tab_cats.get(i)) {
                    self.page = 0;
                    let list = List::Cat(cat);
                    self.list = Some(list);
                    menu.push(self.list_page(g, list, ""));
                }
            }
            Event::Selected { page: FACE_BODY_HAIR, row: 0 | 1 } => return Ok(false),
            Event::Selected { page: ALL_CLOTHES, row: 0 } => {
                self.all = true;
                let rows = Fit::OPTIONS
                    .iter()
                    .map(|&fit| Row::action(fit.label()).detail(if fit == self.fit { "Selected" } else { "" }))
                    .collect();
                menu.push(Page::new(FILTER, "Show", rows));
            }
            Event::Selected { page: page @ (ALL_CLOTHES | DEFAULT_CLOTHES | FACE_BODY_HAIR), row } => {
                self.all = page == ALL_CLOTHES;
                self.face = page == FACE_BODY_HAIR;
                let first = self.first_group_row();
                if row + 1 == first {
                    self.page = 0;
                    self.list = Some(List::All);
                    menu.push(self.list_page(g, List::All, ""));
                } else if let Some(&group) = row.checked_sub(first).and_then(|i| self.groups.get(i)) {
                    menu.push(self.group_page(group));
                }
            }
            Event::Selected { page: FILTER, row } => {
                if let Some(&fit) = Fit::OPTIONS.get(row) {
                    self.fit = fit;
                    let _ = g.store().set("wardrobe.fit", row);
                    // Stay on the choices (the new one marked); update Character Customization & any open tab.
                    if let Some(page) = menu.page_mut() {
                        for (k, r) in page.rows.iter_mut().enumerate() {
                            r.detail = if k == row { "Selected".into() } else { alloc::string::String::new() };
                        }
                    }
                    let root_rows = self.root().rows;
                    if let Some(page) = menu.open_page_mut(WARDROBE) {
                        page.set_rows(root_rows);
                    }
                    if let Some(tab) = self.active_tab {
                        let tab_rows = self.tab_page(tab).rows;
                        if let Some(page) = menu.open_page_mut(MODMEE_TAB) {
                            page.set_rows(tab_rows);
                        }
                    }
                }
            }
            Event::Selected { page: GROUP, row: 0 | 1 } => return Ok(false),
            Event::Selected { page: GROUP, row } => {
                if let Some(&section) = row.checked_sub(2).and_then(|i| self.sections.get(i)) {
                    let list = List::Section(self.group, section);
                    self.list = Some(list);
                    self.page = 0;
                    menu.push(self.list_page(g, list, ""));
                }
            }
            Event::Search {
                page: WARDROBE_LIST,
                ref text,
            } => {
                self.page = 0;
                if let (Some(list), Some(page)) = (self.list, menu.page_mut()) {
                    let updated = self.list_page(g, list, text);
                    page.title = updated.title;
                    page.set_rows(updated.rows);
                }
            }
            Event::Selected { page: WARDROBE_LIST, row } => match self.list_rows.get(row).copied() {
                // Undo/Redo and Keep are handled by the trainer.
                Some(ListRow::Undo | ListRow::Redo | ListRow::Item(_) | ListRow::Remove) => return Ok(false),
                Some(ListRow::BodyValues(index)) => menu.push(self.body_values_page(g, index)),
                Some(nav @ (ListRow::Next | ListRow::Previous)) => {
                    self.page = if matches!(nav, ListRow::Previous) {
                        self.page.saturating_sub(1)
                    } else {
                        self.page + 1
                    };
                    if let (Some(list), Some(page)) = (self.list, menu.page_mut()) {
                        let search = page.search.as_deref().unwrap_or("");
                        *page = self.list_page(g, list, search);
                    }
                }
                None => {}
            },
            Event::Adjust { page: WARDROBE_LIST, right } => {
                let Some(page) = menu.page_mut() else { return Ok(true) };
                let Some(&ListRow::Item(index)) = self.list_rows.get(page.selected()) else { return Ok(true) };
                let from = self.row_variants.get(&index).copied().unwrap_or(index);
                let entry = &self.catalog[index];
                let styles = self.list_styles(entry, from);
                let next_opt = if styles.len() > 1 {
                    let count = styles.len();
                    let at = styles.iter().position(|&n| self.catalog[n].model_style() == self.catalog[from].model_style()).unwrap_or(0);
                    let style = styles[(at + if right { 1 } else { count - 1 }) % count];
                    let seed = u64::from(self.catalog[style].item.hash).wrapping_mul(0x9E37_79B9);
                    Some(self.texture_for_style(entry, style, seed >> 12))
                } else {
                    let colors = self.list_color_variants(entry);
                    if colors.len() > 1 {
                        let count = colors.len();
                        let at = colors.iter().position(|&n| n == from || self.catalog[n].texture_key() == self.catalog[from].texture_key()).unwrap_or(0);
                        Some(colors[(at + if right { 1 } else { count - 1 }) % count])
                    } else {
                        None
                    }
                };
                if let Some(next) = next_opt {
                    self.row_variants.insert(index, next);
                    self.restyled = true;
                    let worn = self.observed.as_deref().or(self.committed.as_deref()).unwrap_or(&[]);
                    let row = page.selected();
                    page.rows[row] = self.garment_row(index, next, worn);
                }
            }
            Event::Selected { page: CLOTHES, row: 0 | 1 } => return Ok(false),
            Event::Selected { page: CLOTHES, row } => {
                if let Some(item) = row.checked_sub(2).and_then(|i| self.worn.get(i)).cloned() {
                    let label = item.label.clone();
                    self.choose(item, label, true);
                    if let Some(page) = self.item_page(g, pending)? {
                        menu.push(page);
                    }
                }
            }
            Event::Adjust {
                page: WARDROBE_ITEM,
                right,
            } => {
                let row = menu.page().map_or(0, |page| page.selected());
                let options = match row {
                    3 => self.item_options(true),
                    4 => self.item_options(false),
                    _ => return Ok(true),
                };
                let n = options.len();
                if n > 1 {
                    let current = self.choice().unwrap();
                    let index = options.iter().position(|&i| {
                        let item = &self.variants[i];
                        if row == 3 { item.texture_key() == current.texture_key() } else { item.model_style() == current.model_style() }
                    }).unwrap_or(0);
                    let next = options[(index + if right { 1 } else { n - 1 }) % n];
                    let style = self.variants[next].model_style();
                    self.selected_variant = if row == 4 {
                        self.chosen_textures.get(&style).copied().unwrap_or(next)
                    } else {
                        next
                    };
                    self.chosen_textures.insert(style, self.selected_variant);
                    self.preview = self.choice().cloned();
                    if let (Some(page), Some(updated)) = (menu.page_mut(), self.item_page(g, pending)?) {
                        page.title = updated.title;
                        page.set_rows(updated.rows);
                    }
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}

pub const DRESSED_NPC: u8 = 0b111;

/// Face, torso clothing, and lower clothing are independently required on modular humans.
pub fn npc_appearance_bits(slot: u32, mesh: &str) -> u8 {
    let (group, area) = classify(slot, mesh);
    if area == "Heads & faces" || mesh.starts_with("head_") {
        return 0b001;
    }
    if mesh.contains("_nude") || mesh.contains("underwear") || !is_clothing(slot, mesh) {
        return 0;
    }
    if group == 3 {
        let full = mesh.starts_with("dress_") || mesh.contains("jumpsuit") || mesh.contains("fullbody")
            || (area.contains("Dress") && !area.contains("Shirt"));
        return if full { 0b110 } else { 0b010 };
    }
    if group == 4 { 0b100 } else { 0 }
}

pub fn is_tattoo(slot: u32, mesh: &str) -> bool {
    classify(slot, mesh).0 == TATTOOS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flannel_colors_share_default_style_across_catalog_sources() {
        let gray = Item { hash: 0xd8f1_9181, variant: openvi_assets::DEFAULT_VARIANT };
        let archived = openvi_assets::wardrobe_item(gray).unwrap();
        let brown = openvi_assets::Garment {
            item: Item { hash: 0xc0ed_168f, variant: openvi_assets::DEFAULT_VARIANT },
            drawable: "",
            color: 0,
            style: 0,
            family: 0xc0ed_168f,
            ..archived
        };
        let brown = Entry::from_archive(brown, None);
        let gray = Entry::from_archive(archived, None);
        let open = Entry::from_archive(openvi_assets::wardrobe_item(Item {
            hash: gray.item.hash, variant: 0x055e_0d5d,
        }).unwrap(), None);
        assert_eq!(gray.model_style(), brown.model_style());
        assert_ne!(gray.texture_key(), brown.texture_key());
        assert_ne!(gray.model_style(), open.model_style());
    }

    #[test]
    fn anatomy_is_grouped_by_area() {
        assert_eq!(classify(0x127b_fc6a, ""), (10, "Butt"));
        assert_eq!(classify(0x79e3_b7fc, ""), (10, "Stomach & waist"));
        assert_eq!(classify(0x560b_fb65, ""), (10, "Nipples & areolae"));
        assert_eq!(classify(0, "hand_fr1_000_nude_cull"), (10, "Upper body skin"));
        assert!(core_slot(0x378a_d10c, ""));
        assert!(!is_clothing(0x560b_fb65, ""));
        assert!(is_clothing(0xb82d_0dba, ""));
    }

    #[test]
    fn modular_spawn_waits_for_faces_and_clothing() {
        for model in [0x6b13_b6b4_3f95_9856, 0xfbf1_dae4_1545_b75d] {
            let assets = openvi_assets::model(Model::from_hash(model)).unwrap();
            assert!((0..assets.outfits as usize).any(|index| {
                assets.look(index).filter_map(|item| assets.part(item)).fold(0, |bits, part| {
                    bits | npc_appearance_bits(part.slot, part.drawable)
                }) == DRESSED_NPC
            }), "{} must have at least one fully dressed look", assets.name);
        }
        assert_eq!(npc_appearance_bits(0, "hand_fr1_000_nude_cull"), 0);
        assert_eq!(npc_appearance_bits(0, "head_fr1_010"), 1);
    }

    #[test]
    fn every_player_item_has_a_name_and_a_category() {
        for model in [0x6b13_b6b4_3f95_9856u64, 0xfbf1_dae4_1545_b75d] {
            let mut browser = Browser::default();
            browser.load_catalog(None);
            let assets = openvi_assets::model(Model::from_hash(model)).unwrap();
            browser.compatible = browser.catalog.iter().filter(|e| assets.part(e.item).is_some())
                .map(|e| ward_item_key(e.item)).collect();
            for e in browser.catalog.iter().filter(|e| browser.shows(e)) {
                assert!(!e.label.is_empty(), "{:08x} has no name", e.item.hash);
                assert!(!e.label.to_ascii_lowercase().contains("unnamed"), "{}", e.label);
                assert!(!e.section.is_empty() && e.section != "Unclassified", "{} has no category", e.label);
                assert!(!e.label.contains('_'), "{} reads like a raw asset name", e.label);
            }
        }
    }

    #[test]
    fn clothing_is_listed_by_garment_with_the_game_name_as_its_style() {
        let mut browser = Browser::default();
        browser.load_catalog(None);
        let boots: Vec<_> = browser.catalog.iter().filter(|e| e.drawable == "bootswork_fr1_005_mid_fh_full").collect();
        assert!(boots.iter().any(|e| e.label == "Work Boots 6"));
        assert!(boots.iter().any(|e| e.label == "Ankle Work Boots" && e.color == Some("Black Leather")));
        let shirt = browser.catalog.iter().find(|e| e.item.hash == 0xc04c_0dec).unwrap();
        assert_eq!(shirt.label, "247 Big Chug T-Shirt");
        assert_eq!(shirt.color, Some("Light Pink"));
        assert!(shirt.search.contains("light pink"));
        assert_eq!(shirt.row(true, shirt.color).detail, "Light Pink · Equipped");
    }

    #[test]
    fn fit_filters_keep_shared_items_and_hide_unknowns() {
        for (sex, male, female) in [(0, false, false), (1, true, false), (2, false, true), (3, true, true)] {
            assert!(Fit::Both.matches(sex));
            assert_eq!(Fit::Male.matches(sex), male);
            assert_eq!(Fit::Female.matches(sex), female);
        }
    }

    #[test]
    fn catalog_is_available_before_meeting_any_npc() {
        let mut browser = Browser::default();
        browser.load_catalog(None);
        assert!(browser.catalog.len() > 100_000);
        assert_eq!(0, browser.counts().iter().sum::<usize>());
        let lucia = openvi_assets::model(Model::from_hash(0x6b13_b6b4_3f95_9856)).unwrap();
        browser.compatible = browser.catalog.iter().filter(|e| lucia.part(e.item).is_some())
            .map(|e| ward_item_key(e.item)).collect();
        let counts = browser.counts();
        assert!(counts[3] > 0 && counts[4] > 0 && counts[10] == 0, "the body is on Face, Body & Hair");
        browser.face = true;
        assert!(browser.counts()[10] > 0);
        browser.face = false;
        assert!(counts.iter().sum::<usize>() < browser.catalog.len());
        assert!(browser.catalog.iter().any(|item| item.group == 3 && !browser.shows(item)));
        assert!(browser.catalog.iter().any(|e| e.group == 10 && e.section == "Butt"));
        assert!(browser.catalog.iter().any(|e| e.group == 10 && e.section == "Stomach & waist"));
        assert!(browser.hair_palette.len() > 100);
        assert!(browser.families.values().any(|indices| {
            let Some((&first, rest)) = indices.split_first() else {
                return false;
            };
            let entry = &browser.catalog[first];
            entry.is_clothing() && rest.iter().any(|&i| browser.catalog[i].item.hash != entry.item.hash)
        }));
    }

    #[test]
    fn every_body_shape_fits_models_built_on_the_shared_body() {
        let named = |name: &str| openvi_assets::all_models().into_iter().find(|&m| openvi_assets::model_name(m) == Some(name)).unwrap();
        assert!(BODY_SHAPES.windows(2).all(|w| w[0] < w[1]));
        for name in ["cs_vicki", "cs_mandy", "player_story000_00", "player_story000_01"] {
            assert!(uses_body_shapes(openvi_assets::model(named(name)), &[]), "{name}");
        }
        assert!(!uses_body_shapes(openvi_assets::model(named("crm_dog_shepherdgerman_m_00")), &[]));
        let mut browser = Browser::default();
        browser.load_catalog(None);
        let shapes: Vec<_> = browser.catalog.iter().filter(|e| is_body_shape(e.slot)).collect();
        assert!(shapes.len() >= 400);
        for e in &shapes {
            assert!(e.drawable.is_empty() && e.group == 10 && e.is_body_part(), "{}", e.label);
            assert!(!e.label.contains('?') && !e.label.starts_with("Body Setting"), "{}", e.label);
            assert!(e.section != "Other body settings", "{}", e.label);
        }
        // Vicki's own looks use one Weight: Butt value; all of them are offered now.
        let vicki = openvi_assets::model(named("cs_vicki")).unwrap();
        let own = shapes.iter().filter(|e| e.slot == 0x7676_01ee && vicki.part(e.item).is_some()).count();
        let all = shapes.iter().filter(|e| e.slot == 0x7676_01ee).count();
        assert!(own < all && all >= 20 && shapes.iter().any(|e| e.slot == 0x127b_fc6a && e.section == "Butt"));
    }

    #[test]
    fn anatomy_values_follow_each_body_and_only_for_adults() {
        let models = openvi_assets::all_models();
        // Every model whose looks use an anatomy category has the body that category belongs to.
        for m in &models {
            let assets = openvi_assets::model(*m).unwrap();
            for g in openvi_assets::wardrobe().filter(|g| anatomy_of(g.slot).is_some()) {
                if assets.part(g.item).is_some() {
                    assert_eq!(anatomy_of(g.slot), Some(assets.fit == 2), "{} {:08x}", assets.name, g.slot);
                }
            }
        }
        let lucia = Model::from_hash(0x6b13_b6b4_3f95_9856);
        let jason = Model::from_hash(0xfbf1_dae4_1545_b75d);
        assert_eq!(anatomy_for(lucia, openvi_assets::model(lucia), &[]), Some(true));
        assert_eq!(anatomy_for(jason, openvi_assets::model(jason), &[]), Some(false));
        // An unconfirmed model gets only its own values.
        let vicki = models.iter().copied().find(|&m| openvi_assets::model_name(m) == Some("cs_vicki")).unwrap();
        assert_eq!(anatomy_for(vicki, openvi_assets::model(vicki), &[]), None);
        let mut browser = Browser::default();
        browser.load_catalog(None);
        let nipples = browser.catalog.iter().filter(|e| e.slot == 0x560b_fb65).count();
        assert!(nipples >= 8 && browser.catalog.iter().filter(|e| e.slot == 0x2a7a_13a4).count() >= 14);
        assert!(browser.catalog.iter().filter(|e| anatomy_of(e.slot).is_some()).all(|e| e.group == 10 && e.is_body_part()));
    }

    #[test]
    fn all_clothes_lists_every_garment_and_default_clothes_only_the_models() {
        let mut browser = Browser::default();
        browser.load_catalog(None);
        let lucia = openvi_assets::model(Model::from_hash(0x6b13_b6b4_3f95_9856)).unwrap();
        browser.compatible = browser.catalog.iter().filter(|e| lucia.part(e.item).is_some()).map(|e| ward_item_key(e.item)).collect();
        let own = browser.scope_page(false);
        assert_eq!(own.id, DEFAULT_CLOTHES);
        assert_eq!(own.rows[0].label, "Search all items");
        let own_count = browser.counts().iter().sum::<usize>();
        assert!(!browser.groups.contains(&10), "the model's body is on Face, Body & Hair");
        let all = browser.scope_page(true);
        assert_eq!((all.id, all.rows[0].label.as_str(), all.rows[1].label.as_str()), (ALL_CLOTHES, "Show", "Search all items"));
        let counts = browser.counts();
        assert!(counts.iter().enumerate().all(|(group, &n)| n == 0 || CLOTHING_GROUPS.contains(&group)));
        assert!(counts.iter().sum::<usize>() > own_count, "every garment in the game, not only Lucia's");
        let names: Vec<_> = all.rows[2..].iter().map(|r| r.label.clone()).collect();
        let mut sorted = names.clone();
        sorted.sort_by(|a, b| crate::garage::natural_cmp(a, b));
        assert_eq!(names, sorted, "groups A-Z");
        let root = browser.root();
        assert_eq!(root.rows[6].label, "Face, Body & Hair");
        assert_eq!(root.rows[7].label, "All Clothes");
        assert_eq!(root.rows[8].label, "Models Default Clothes");
    }

    #[test]
    fn face_body_and_hair_take_their_groups_out_of_default_clothes() {
        let mut browser = Browser::default();
        browser.load_catalog(None);
        let lucia = openvi_assets::model(Model::from_hash(0x6b13_b6b4_3f95_9856)).unwrap();
        browser.compatible = browser.catalog.iter().filter(|e| lucia.part(e.item).is_some()).map(|e| ward_item_key(e.item)).collect();
        let face = browser.face_page();
        assert_eq!(face.id, FACE_BODY_HAIR);
        assert_eq!(face.rows[0].label, "Search all items");
        let shown: Vec<&str> = face.rows[1..].iter().map(|r| r.label.as_str()).collect();
        let order = ["Hair", "Face & Makeup", "Body", "Body Hair", "Effects"];
        assert!(!shown.is_empty() && shown.iter().all(|s| order.contains(s)));
        let mut positions: Vec<usize> = shown.iter().map(|s| order.iter().position(|o| o == s).unwrap()).collect();
        let sorted = { let mut p = positions.clone(); p.sort(); p };
        assert_eq!(positions, sorted, "in the set order");
        positions.clear();
        assert!(shown.contains(&"Body") && shown.contains(&"Hair"));
        let own = browser.scope_page(false);
        let default_groups: Vec<&str> = own.rows[1..].iter().map(|r| r.label.as_str()).collect();
        assert!(default_groups.iter().all(|g| !order.contains(g)), "{default_groups:?}");
        assert!(!default_groups.is_empty());
    }
}
