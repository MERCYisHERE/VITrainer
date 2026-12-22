//! Respray, the way the mod shop does it.
//!
//! A shop color is a recipe, found in the game's part definitions (Find Vehicle Part Names,
//! 2.4.36-2.4.39): a Respray color (slot `RESPRAY`, "Skydiver") lists three premix parts
//! (primary, secondary, pearlescent), and each premix lists two paint pieces (the channel's color
//! and its finish). The shop fits those six pieces; so does this. A finish ("Premium Metallic",
//! slot `FINISH`) lists three paint-type pieces, one per channel. A part's list is its tag's:
//! the tag pointers at definition +0x28 (count) / +0x30, the tag's entry at +0x10, and in a
//! list entry the count (twice) at +0x10 and the values at +0x18.
//!
//! A rim color ("Rim Colorway", slot `RIM_COLOR`, "Ice") lists its six rim color pieces directly,
//! one per rim channel (`RIM_SLOTS`); the shop swaps those six (VITrainer-VehicleSnapshot.log,
//! 2.4.40: on a Sultan each color removed the six old pieces and added its own). Motorcycles use
//! the same channels.
//!
//! Reads memory only (checked readable first); the recipes are read once.
use alloc::vec::Vec;
use zrox::host;
use zrox::__private::rt::engine;
use crate::part_names::{u32_at, u64_at, Reader};

/// The Respray colors and the finishes: list slots of the Customization page (not game slots
/// the vehicle fits: choosing one fits its pieces).
pub const RESPRAY: u32 = 0x4508_0836;
pub const FINISH: u32 = 0x1b06_0a0c;
/// The curated livery, which the shop takes off with a respray (it would hide the paint).
pub const LIVERY: u32 = 0x805d_8f10;
pub const LIVERY_STYLE: u32 = 0x4626_8fee;
/// Menu-only list for the first layer of a customizable livery.
pub const LIVERY_COLOR: u32 = 0x5649_4c43;

pub fn is_custom_livery_color(part: u32) -> bool {
    if crate::paint_groups::group(part) != 12 { return true; }
    crate::customization_labels::archived(part).is_some_and(|(_, name)| {
        name.starts_with("Camo ") || name.starts_with("Alternate Camo ")
            || matches!(name, "Dirt Track" | "Fractured" | "Mariana" | "Harbor" | "Gator" | "Moss" | "Granite" | "Slate")
    })
}

pub fn conflicts_with(slot: u32, target: &alloc::collections::BTreeSet<u32>) -> bool {
    const SCOOP: u32 = 0xa44b_452a;
    const ATTACHMENTS: u32 = 0xff4f_b4a6;
    const LIGHTS: u32 = 0x2532_70ab;
    match slot {
        SCOOP => target.contains(&ATTACHMENTS) || target.contains(&LIGHTS),
        ATTACHMENTS | LIGHTS => target.contains(&SCOOP),
        LIVERY | LIVERY_STYLE => target.contains(&LIVERY) || target.contains(&LIVERY_STYLE),
        _ => false,
    }
}

/// The native shop explicitly removed the fitted scoop before fitting roof lights,
/// then added the stripe and its underlying color together when replacing a curated wrap.
/// The same physical slots are shared by every model that exposes these choices.
pub fn replace_conflicts(
    v: &zrox::Vehicle<'_>, installed: &[zrox::VehicleCustomItem], mut want: crate::garage::Fit,
) -> crate::garage::Fit {
    const SCOOP: u32 = 0xa44b_452a;
    const ROOF_ATTACHMENTS: u32 = 0xff4f_b4a6;
    const ROOF_LIGHTS: u32 = 0x2532_70ab;
    let mut clear = Vec::new();
    let current = |slot| installed.iter().find(|item| item.slot == slot && item.installed).map(|item| item.hash);
    let default_part = |slot, name: &str| v.shop_options(slot).ok().and_then(|parts| {
        parts.into_iter().find(|&part| crate::customization_labels::archived(part).is_some_and(|(_, text)| text == name))
    });
    let mut add = Vec::new();
    for (slot, parts) in &mut want {
        if *slot == LIVERY_COLOR {
            *slot = LIVERY;
            if !parts.is_empty() && current(LIVERY_STYLE).is_none() {
                if let Some(style) = default_part(LIVERY_STYLE, "Twin Stripe") {
                    add.push((LIVERY_STYLE, alloc::vec![style]));
                }
            }
        } else if *slot == LIVERY_STYLE && !parts.is_empty() {
            if !current(LIVERY).is_some_and(is_custom_livery_color) {
                if let Some(color) = default_part(LIVERY, "Gunmetal") {
                    add.push((LIVERY, alloc::vec![color]));
                }
            }
        } else if *slot == LIVERY && (parts.is_empty() || parts.first().is_some_and(|part| !is_custom_livery_color(*part))) {
            clear.push(LIVERY_STYLE);
        }
        if !parts.is_empty() {
            match *slot {
                SCOOP => clear.extend([ROOF_ATTACHMENTS, ROOF_LIGHTS]),
                ROOF_ATTACHMENTS | ROOF_LIGHTS => clear.push(SCOOP),
                _ => {}
            }
        }
    }
    for slot in clear {
        if !want.iter().any(|(s, _)| *s == slot) {
            want.push((slot, Vec::new()));
        }
    }
    for row in add {
        if !want.iter().any(|(slot, _)| *slot == row.0) {
            want.push(row);
        }
    }
    want
}
/// The paint channels the recipes fill: primary color and finish, secondary, pearlescent.
pub const PAINT_SLOTS: [u32; 6] = [0xfdb5_08cb, 0xace6_8306, 0x9685_3611, 0x7f52_0968, 0x5a3d_8325, 0x0527_1c29];
pub const FINISH_SLOTS: [u32; 3] = [0xc22b_0bd3, 0x1fd5_96cb, 0xdd9e_4400];
/// The rim colors (a list slot too: choosing one fits its six pieces) and the rim color channels.
pub const RIM_COLOR: u32 = 0xe3bf_b1ac;
pub const RIM_SLOTS: [u32; 6] = [0x8ac0_8784, 0x5dea_4cac, 0x8384_41f1, 0x4fdc_ec19, 0xdd63_a61f, 0x37f7_6518];
const DEF_HASH: usize = 0x20;
const DEF_CATEGORY: usize = 0x10;
const CATEGORY_SLOT: usize = 0x0C;

/// A shop color or finish and the pieces it fits: (slot, part).
#[derive(Clone, Debug)]
pub struct Recipe {
    pub item: u32,
    pub pieces: Vec<(u32, u32)>,
    /// The palette index of its first piece: the game's color order.
    pub order: u32,
}

struct Book {
    colors: Vec<Recipe>,
    finishes: Vec<Recipe>,
    rims: Vec<Recipe>,
}

impl Book {
    fn list(&self, list: u32) -> &[Recipe] {
        match list {
            RESPRAY => &self.colors,
            FINISH => &self.finishes,
            RIM_COLOR => &self.rims,
            _ => &[],
        }
    }
}

/// The lists this module turns into pieces, and the channels each one fills.
pub fn handles(list: u32) -> bool {
    matches!(list, RESPRAY | FINISH | RIM_COLOR)
}

fn channels(list: u32) -> &'static [u32] {
    match list {
        RESPRAY => &PAINT_SLOTS,
        FINISH => &FINISH_SLOTS,
        RIM_COLOR => &RIM_SLOTS,
        _ => &[],
    }
}

static BOOK: host::Mutex<Option<Book>> = host::Mutex::new(None);
/// Each vehicle's paint, finish and rim color pieces when it was first customized: Stock puts them back.
static ORIGINAL: host::Mutex<Vec<([u64; 2], Vec<(u32, u32)>)>> = host::Mutex::new(Vec::new());

/// A part's list: what its tag's list entry holds.
fn listed(reader: &mut Reader, def: usize) -> Vec<u32> {
    let b = reader.read(def, 0x38);
    let n = (u32_at(&b, 0x28).unwrap_or(0) as usize).min(8);
    let list = u64_at(&b, 0x30).unwrap_or(0) as usize;
    if n == 0 || !engine::plausible(list) { return Vec::new(); }
    let tags = reader.read(list, n * 8);
    for e in 0..tags.len() / 8 {
        let tag = u64_at(&tags, e * 8).unwrap_or(0) as usize;
        if !engine::plausible(tag) { continue; }
        let entry = u64_at(&reader.read(tag + 0x10, 8), 0).unwrap_or(0) as usize;
        if !engine::plausible(entry) { continue; }
        let en = reader.read(entry, 0x20);
        let (c1, c2) = (u32_at(&en, 0x10).unwrap_or(0), u32_at(&en, 0x14).unwrap_or(1));
        let values = u64_at(&en, 0x18).unwrap_or(0) as usize;
        if c1 == c2 && c1 > 0 && c1 <= 16 && values > 0x10000 {
            let v = reader.read(values, c1 as usize * 4);
            return (0..v.len() / 4).filter_map(|i| u32_at(&v, i * 4)).collect();
        }
    }
    Vec::new()
}

/// A piece's palette index (its tag entry's +0x32), for ordering.
fn palette_index(reader: &mut Reader, def: usize) -> u32 {
    let b = reader.read(def, 0x38);
    let list = u64_at(&b, 0x30).unwrap_or(0) as usize;
    let tag = u64_at(&reader.read(list, 8), 0).unwrap_or(0) as usize;
    if !engine::plausible(tag) { return u32::MAX; }
    let entry = u64_at(&reader.read(tag + 0x10, 8), 0).unwrap_or(0) as usize;
    if !engine::plausible(entry) { return u32::MAX; }
    reader.read(entry + 0x32, 2).get(..2).map_or(u32::MAX, |b| u16::from_le_bytes([b[0], b[1]]) as u32)
}

fn build() -> Option<Book> {
    let (list, count, base) = crate::part_names::table().ok()?;
    let mut reader = Reader::new();
    let offsets = reader.read(list, count * 4);
    // Every definition: (hash, address, slot), sorted by hash.
    let mut defs: Vec<(u32, usize, u32)> = Vec::with_capacity(count);
    for i in 0..offsets.len() / 4 {
        let offset = u32_at(&offsets, i * 4).unwrap_or(0) as usize;
        if offset == 0 { continue; }
        let def = base + offset;
        let b = reader.read(def, 0x28);
        let Some(hash) = u32_at(&b, DEF_HASH).filter(|&h| h != 0) else { continue };
        let slot = u64_at(&b, DEF_CATEGORY).map(|p| p as usize).filter(|&p| engine::plausible(p))
            .and_then(|p| u32_at(&reader.read(p + CATEGORY_SLOT, 4), 0)).unwrap_or(0);
        defs.push((hash, def, slot));
    }
    defs.sort_unstable_by_key(|d| d.0);
    let find = |h: u32| defs.binary_search_by_key(&h, |d| d.0).ok().map(|i| defs[i]);
    let mut colors = Vec::new();
    let mut finishes = Vec::new();
    let mut rims = Vec::new();
    for &(hash, def, slot) in defs.iter().filter(|d| handles(d.2)) {
        let members = listed(&mut reader, def);
        let mut pieces = Vec::new();
        if slot == RESPRAY {
            // Three premixes, each a color piece and a finish piece.
            if members.len() != 3 { continue; }
            for premix in members {
                let Some((_, premix_def, _)) = find(premix) else { continue };
                for piece in listed(&mut reader, premix_def) {
                    if let Some((_, _, piece_slot)) = find(piece).filter(|p| PAINT_SLOTS.contains(&p.2)) {
                        pieces.push((piece_slot, piece));
                    }
                }
            }
            if pieces.len() != 6 { continue; }
        } else {
            // A finish's three paint-type pieces, or a rim color's six channel pieces (rim
            // colorways that list other pieces are not colors the shop offers here).
            let wanted = channels(slot);
            for piece in members {
                if let Some((_, _, piece_slot)) = find(piece).filter(|p| wanted.contains(&p.2)) {
                    pieces.push((piece_slot, piece));
                }
            }
            if pieces.is_empty() { continue; }
        }
        let order = find(pieces[0].1).map_or(u32::MAX, |(_, d, _)| palette_index(&mut reader, d));
        let recipe = Recipe { item: hash, pieces, order };
        match slot {
            RESPRAY => colors.push(recipe),
            FINISH => finishes.push(recipe),
            _ => rims.push(recipe),
        }
    }
    colors.sort_by_key(|r| (r.order, r.item));
    finishes.sort_by_key(|r| (r.order, r.item));
    rims.sort_by_key(|r| (r.order, r.item));
    zrox::log!("respray: {} colors, {} finishes, {} rim colors from the game's recipes", colors.len(), finishes.len(), rims.len());
    Some(Book { colors, finishes, rims })
}

/// The Respray colors (`RESPRAY`), finishes (`FINISH`) or rim colors (`RIM_COLOR`), in the
/// game's color order.
pub fn recipes(list: u32) -> Vec<Recipe> {
    let mut book = BOOK.lock();
    if book.is_none() {
        *book = build();
    }
    book.as_ref().map(|b| b.list(list).to_vec()).unwrap_or_default()
}

fn recipe(list: u32, item: u32) -> Option<Recipe> {
    let book = BOOK.lock();
    book.as_ref()?.list(list).iter().find(|r| r.item == item).cloned()
}

/// Whether a list's option has pieces to fit (a rim color without its six pieces is left out).
pub fn has_recipe(list: u32, item: u32) -> bool {
    if BOOK.lock().is_none() {
        let _ = recipes(list);
    }
    recipe(list, item).is_some()
}

/// Remembers the vehicle's paint and finish pieces the first time its Respray opens.
pub fn remember_original(handle: zrox::ScriptHandle, items: &[zrox::VehicleCustomItem]) {
    let mut original = ORIGINAL.lock();
    if original.iter().any(|(h, _)| *h == handle.0) { return; }
    let pieces = items.iter().filter(|i| i.installed
            && (PAINT_SLOTS.contains(&i.slot) || FINISH_SLOTS.contains(&i.slot) || RIM_SLOTS.contains(&i.slot)))
        .map(|i| (i.slot, i.hash)).collect();
    original.push((handle.0, pieces));
}

/// The color or finish the vehicle has: the one whose pieces are all fitted.
pub fn fitted(list: u32, installed: &[u32]) -> Vec<u32> {
    let book = BOOK.lock();
    let Some(b) = book.as_ref() else { return Vec::new() };
    b.list(list).iter().find(|r| r.pieces.iter().all(|(_, p)| installed.contains(p))).map(|r| alloc::vec![r.item]).unwrap_or_default()
}

/// Turns a Respray, finish or rim color choice into the pieces it fits (what the shop does):
/// every channel of the recipe set to its piece; a Respray color also takes the curated livery
/// off. Nothing chosen (Stock) puts back the pieces the vehicle had. Other slots are left as
/// they are.
pub fn expand(handle: zrox::ScriptHandle, want: crate::garage::Fit) -> crate::garage::Fit {
    if !want.iter().any(|(slot, _)| handles(*slot)) {
        return want;
    }
    let mut out: crate::garage::Fit = Vec::new();
    for (slot, parts) in want {
        if !handles(slot) {
            out.push((slot, parts));
            continue;
        }
        let channels = channels(slot);
        let pieces: Vec<(u32, u32)> = match parts.first().and_then(|&item| recipe(slot, item)) {
            Some(r) => r.pieces,
            None => ORIGINAL.lock().iter().find(|(h, _)| *h == handle.0)
                .map(|(_, p)| p.iter().copied().filter(|(s, _)| channels.contains(s)).collect()).unwrap_or_default(),
        };
        if pieces.is_empty() { continue; }
        for &channel in channels.iter() {
            let set: Vec<u32> = pieces.iter().filter(|(s, _)| *s == channel).map(|&(_, p)| p).collect();
            if !set.is_empty() { out.push((channel, set)); }
        }
        if slot == RESPRAY && !parts.is_empty() {
            out.push((LIVERY, Vec::new()));
        }
    }
    out
}
