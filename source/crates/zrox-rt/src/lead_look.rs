//! What Lucia and Jason each wear, kept by the trainer and handed to the game wherever it dresses or
//! builds them itself.
//!
//! The game keeps one outfit per lead of its own, and knows nothing of what was put on in the trainer:
//! leaving a house, a change of character or the other lead's change of clothes made it dress a lead in
//! that outfit again. The trainer holds the whole look of each lead as an outfit of the game's (loaded,
//! under an id), and [`crate::character_swap`]'s hooks put that id in place of the game's.
//!
//! The lead who isn't played is never changed by the game at all: only the trainer and the companion
//! plugins (a scene, say) dress them.
//!
//! The game's wardrobe tries clothes on a copy of the lead being played, and waits until each outfit it asked
//! for is on. Such a copy is built in the lead's own look like everyone else of their model, and from then on
//! the game dresses it as it likes (`dressed_copy` there): held back, the wardrobe never got to its tabs.

use alloc::vec::Vec;

/// {component, variant} pairs.
pub type Pieces = Vec<(u32, u32)>;

/// A lead's look, as the game knows it: the first 12 of the 16 bytes at `at` name it.
#[derive(Clone)]
pub struct Kept {
    /// The character the lead plays as in it (model key; 0: themselves).
    pub who: u64,
    /// 16 bytes that stay where they are.
    pub at: usize,
    pub pieces: Pieces,
}

/// What a lead's ped was last dressed in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wears {
    Unknown,
    /// Their own look.
    Kept,
    /// Something a companion plugin put on them, made from what they wore.
    Plugins,
    /// Something of the game's (or another change of the trainer's).
    Other,
    /// Nothing, on purpose (the shower).
    Bare,
}

/// What becomes of a request of the game's to dress the lead who isn't played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    /// The game's outfit goes on.
    Game,
    /// Nothing changes.
    Leave,
    /// The lead's own look goes on in its place.
    Kept,
}

#[derive(Clone, Copy, Debug)]
pub struct Request {
    /// It is the trainer's, or a companion plugin's.
    pub ours: bool,
    /// Whether the lead's look is known, and whether it can go on now.
    pub kept: bool,
    pub ready: bool,
    pub wears: Wears,
    /// One piece on top of what is worn.
    pub one_piece: bool,
    /// An outfit put together piece by piece.
    pub composed: bool,
    /// It holds something to wear.
    pub clothed: bool,
    /// The lead is themselves, not another character.
    pub themselves: bool,
}

pub fn for_the_other_lead(r: Request) -> Turn {
    if r.ours || !r.kept {
        return Turn::Game;
    }
    if !r.clothed && !r.composed && !r.one_piece && r.themselves {
        return Turn::Game; // undressed on purpose (a shower)
    }
    if r.one_piece || matches!(r.wears, Wears::Kept | Wears::Plugins) {
        return Turn::Leave;
    }
    if r.ready { Turn::Kept } else { Turn::Game }
}

/// Whether a request can be one a plugin made from what the lead wears: a quarter of their look is in it
/// (undressed, and without the pieces the game's copy leaves out).
pub fn made_from_worn(asked: &[(u32, u32)], kept: &[(u32, u32)]) -> bool {
    kept.iter().filter(|k| asked.iter().any(|a| a.0 == k.0)).count() * 4 >= kept.len()
}

/// The same pieces, whatever their order.
pub fn same(a: &[(u32, u32)], b: &[(u32, u32)]) -> bool {
    a.len() == b.len() && a.iter().all(|p| b.iter().any(|q| q.0 == p.0 && (q.1 == p.1 || q.1 == 0 || p.1 == 0)))
}

/// Slots of tops, bottoms, dresses and underwear.
const CLOTHES: [u32; 18] = [
    0xb717_4333, 0x3f50_f104, 0x1b3e_549c, 0x70d4_be6a, 0xb82d_0dba, 0xac64_1c9a, 0x690f_fee0, 0x96b7_9275, 0xe067_789f, 0xac82_ad6b,
    0xa997_270c, 0x3459_6ce1, 0xb26e_035d, 0x1fa3_2872, 0x1d4c_528a, 0x9173_11a8, 0xa0e3_ab7f, 0x768b_c00a,
];

pub fn is_clothes_category(slot: u32) -> bool {
    CLOTHES.contains(&slot)
}

/// How far a look's files have to be in, from the low bits of its flag byte (`0x055B1FC0`).
pub fn loaded(state: u8, flags: u8) -> bool {
    let need = if flags & 8 != 0 { 0xf } else if flags & 4 != 0 { 7 } else if flags & 2 != 0 { 3 } else { 1 };
    state & need == need
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask() -> Request {
        Request { ours: false, kept: true, ready: true, wears: Wears::Kept, one_piece: false, composed: true, clothed: true, themselves: false }
    }

    #[test]
    fn the_other_lead_is_left_alone() {
        // Jason puts on an outfit, a hat or a vest: the game asks for Lucia's stored outfit, then for one
        // piece after another. None of it reaches her.
        assert_eq!(for_the_other_lead(ask()), Turn::Leave);
        assert_eq!(for_the_other_lead(Request { one_piece: true, wears: Wears::Unknown, ..ask() }), Turn::Leave);
        assert_eq!(for_the_other_lead(Request { composed: false, clothed: false, ..ask() }), Turn::Leave);
        // Not in her own look (just built, or dressed by the game before it was ready): it goes on.
        for wears in [Wears::Unknown, Wears::Other, Wears::Bare] {
            assert_eq!(for_the_other_lead(Request { wears, ..ask() }), Turn::Kept);
            assert_eq!(for_the_other_lead(Request { wears, ready: false, ..ask() }), Turn::Game);
        }
    }

    #[test]
    fn scenes_and_the_trainer_still_dress_her() {
        assert_eq!(for_the_other_lead(Request { ours: true, ..ask() }), Turn::Game);
        // What a scene made of her stays until it is over.
        assert_eq!(for_the_other_lead(Request { wears: Wears::Plugins, ..ask() }), Turn::Leave);
        // Nothing known of her look: as the game has it.
        assert_eq!(for_the_other_lead(Request { kept: false, wears: Wears::Unknown, ..ask() }), Turn::Game);
        // The shower.
        assert_eq!(for_the_other_lead(Request { composed: false, clothed: false, themselves: true, ..ask() }), Turn::Game);
    }

    #[test]
    fn a_plugins_request_starts_from_what_is_worn() {
        let look: Pieces = (0..30).map(|i| (i, 1)).collect();
        assert!(made_from_worn(&look[..8], &look), "undressed, the body is still there");
        assert!(!made_from_worn(&[(1, 1), (90, 1), (91, 1)], &look));
        assert!(same(&look, &look.iter().rev().map(|p| (p.0, 0)).collect::<Vec<_>>()));
        assert!(!same(&look, &look[1..]) && !same(&[(1, 2)], &[(1, 3)]));
    }

    #[test]
    fn a_look_counts_as_loaded_when_its_files_are_in() {
        assert!(loaded(0b0001, 0) && !loaded(0b0010, 0));
        assert!(loaded(0b0011, 2) && !loaded(0b0001, 2));
        assert!(loaded(0b0111, 4) && !loaded(0b0111, 8) && loaded(0b1111, 8));
    }
}
