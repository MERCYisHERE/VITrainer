//! What every outfit of every person in the game holds (`tools/index-clothing.py`).
//!
//! The game only knows the clothes of people whose wardrobe is loaded. A piece of someone's who
//! isn't around is put on by having the game load an outfit of theirs that has it. This finds the
//! fewest outfits for a whole look.

use alloc::vec;
use alloc::vec::Vec;

/// `u32` items, outfits, extras; the item hashes, sorted; per outfit `(u32 person, u32 outfit, u32
/// first piece)`, and one more first piece; the pieces, as `u16` places among the items; then the
/// items no outfit holds, `(u16 item, u16 outfit)`: they come with the wardrobe of that outfit.
const TABLE: &[u8] = include_bytes!("clothing-owners.bin");

/// An outfit: the hash the game files its owner's outfits under, and the outfit's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outfit {
    pub person: u32,
    pub outfit: u32,
    place: u16,
}

const fn u32_at(at: usize) -> u32 {
    u32::from_le_bytes([TABLE[at], TABLE[at + 1], TABLE[at + 2], TABLE[at + 3]])
}

const fn u16_at(at: usize) -> u16 {
    u16::from_le_bytes([TABLE[at], TABLE[at + 1]])
}

const ITEMS: usize = u32_at(0) as usize;
const OUTFITS: usize = u32_at(4) as usize;
const EXTRAS: usize = u32_at(8) as usize;
const OUTFITS_AT: usize = 12 + ITEMS * 4;
const PIECES_AT: usize = OUTFITS_AT + OUTFITS * 12 + 4;
const EXTRAS_AT: usize = PIECES_AT + u32_at(PIECES_AT - 4) as usize * 2;
const _: () = assert!(EXTRAS_AT + EXTRAS * 4 == TABLE.len());

/// The place of item `hash` among the items.
fn place(hash: u32) -> Option<u16> {
    let (mut low, mut high) = (0, ITEMS);
    while low < high {
        let mid = low + (high - low) / 2;
        match u32_at(12 + mid * 4).cmp(&hash) {
            core::cmp::Ordering::Equal => return Some(mid as u16),
            core::cmp::Ordering::Less => low = mid + 1,
            core::cmp::Ordering::Greater => high = mid,
        }
    }
    None
}

fn first_piece(outfit: usize) -> usize {
    // (The last outfit's end stands where another outfit's person would.)
    if outfit == OUTFITS { u32_at(PIECES_AT - 4) as usize } else { u32_at(OUTFITS_AT + outfit * 12 + 8) as usize }
}

fn pieces(outfit: usize) -> impl Iterator<Item = u16> {
    TABLE[PIECES_AT + first_piece(outfit) * 2..PIECES_AT + first_piece(outfit + 1) * 2]
        .as_chunks::<2>().0.iter().map(|b| u16::from_le_bytes(*b))
}

fn outfit(at: usize) -> Outfit {
    Outfit { person: u32_at(OUTFITS_AT + at * 12), outfit: u32_at(OUTFITS_AT + at * 12 + 4), place: at as u16 }
}

/// The outfit whose wardrobe has an item no outfit holds.
fn extra(item: u16) -> Option<usize> {
    let rows = TABLE[EXTRAS_AT..].as_chunks::<4>().0;
    let at = rows.binary_search_by_key(&item, |r| u16::from_le_bytes([r[0], r[1]])).ok()?;
    Some(usize::from(u16::from_le_bytes([rows[at][2], rows[at][3]])))
}

/// Whether anyone's clothes have item `hash`.
pub fn known(hash: u32) -> bool {
    place(hash).is_some()
}

impl Outfit {
    /// Whether item `hash` comes in with this outfit.
    pub fn has(self, hash: u32) -> bool {
        let me = usize::from(self.place);
        place(hash).is_some_and(|item| pieces(me).any(|p| p == item) || extra(item) == Some(me))
    }
}

/// The fewest outfits that together have the items `hashes`, the one with the most of them first
/// (of those alike, the smallest). Outfits in `not` are left out; items nobody has too.
pub fn cover(hashes: &[u32], not: &[Outfit]) -> Vec<Outfit> {
    let mut wanted = vec![false; ITEMS];
    let mut found: Vec<Outfit> = Vec::new();
    let mut left = 0;
    for item in hashes.iter().filter_map(|&hash| place(hash)) {
        if let Some(at) = extra(item) {
            if !found.iter().any(|o| usize::from(o.place) == at) {
                found.push(outfit(at));
            }
        } else if !core::mem::replace(&mut wanted[usize::from(item)], true) {
            left += 1;
        }
    }
    found.retain(|o| !not.contains(o));
    for o in &found {
        for piece in pieces(usize::from(o.place)) {
            left -= usize::from(core::mem::take(&mut wanted[usize::from(piece)]));
        }
    }
    if left == 0 {
        return found;
    }
    let holds = |at: usize, wanted: &[bool]| pieces(at).filter(|&p| wanted[usize::from(p)]).count();
    let mut some: Vec<usize> = (0..OUTFITS)
        .filter(|&at| holds(at, &wanted) != 0 && !not.iter().any(|o| usize::from(o.place) == at))
        .collect();
    while left != 0 {
        some.retain(|&at| holds(at, &wanted) != 0);
        let best = some.iter().copied().max_by_key(|&at| (holds(at, &wanted), core::cmp::Reverse(first_piece(at + 1) - first_piece(at))));
        let Some(best) = best else { break };
        for piece in pieces(best) {
            left -= usize::from(core::mem::take(&mut wanted[usize::from(piece)]));
        }
        found.push(outfit(best));
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hash_of(piece: u16) -> u32 {
        u32_at(12 + usize::from(piece) * 4)
    }

    #[test]
    fn the_table_has_everyones_clothes() {
        assert!(ITEMS > 50_000 && OUTFITS > 30_000, "{ITEMS} items, {OUTFITS} outfits");
        assert!((1..ITEMS).all(|n| u32_at(12 + n * 4) > u32_at(8 + n * 4)));
        let mut people: Vec<u32> = (0..OUTFITS).map(|at| outfit(at).person).collect();
        people.dedup();
        assert_eq!(people.len(), 2712);
        // Every item is in an outfit, or in the wardrobe of one.
        let mut held = vec![false; ITEMS];
        for piece in (0..OUTFITS).flat_map(pieces) {
            held[usize::from(piece)] = true;
        }
        for item in 0..ITEMS {
            assert_ne!(held[item], extra(item as u16).is_some(), "{:08x}", hash_of(item as u16));
        }
    }

    #[test]
    fn clothes_that_never_loaded_have_an_owner() {
        // SWAT leg armour, body armour and a pirate bandana nobody was known to have.
        for item in [0x88aa_1833, 0xb098_d3c6, 0x67d0_3d13] {
            let found = cover(&[item], &[]);
            assert!(found.len() == 1 && found[0].has(item), "{item:08x}");
            // The game may not have it after all: the next one is tried.
            assert!(cover(&[item], &found).iter().all(|o| *o != found[0]));
        }
        assert!(cover(&[1], &[]).is_empty() && !known(1));
    }

    #[test]
    fn a_whole_look_of_anyones_needs_one_outfit() {
        for at in (0..OUTFITS).step_by(499) {
            let look: Vec<u32> = pieces(at).map(hash_of).collect();
            let found = cover(&look, &[]);
            assert!(found.len() <= 1 && look.iter().all(|&hash| found[0].has(hash)), "{at}: {}", found.len());
        }
    }

    #[test]
    fn every_menu_garment_has_an_owner() {
        let mut lost = Vec::new();
        for garment in crate::openvi_assets::wardrobe() {
            if !known(garment.item.hash) && !lost.contains(&garment.item.hash) {
                lost.push(garment.item.hash);
            }
        }
        // Eight of the archive's are in no person's wardrobe.
        assert!(lost.len() <= 8, "{} {:08x?}", lost.len(), &lost[..lost.len().min(12)]);
    }
}
