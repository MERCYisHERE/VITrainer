//! "Gear only for who you play": when the player takes a hat, glasses, a mask, a vest or the like
//! off or puts it on, the game has the other lead do the same with theirs. With this on, that request
//! is answered "done" and left out; everything else the game dresses the other lead in goes on.
//!
//! Decided from the requests themselves: one that comes around a change of the player's own gear (or
//! while the loadout wheel is up) and puts nothing but gear on the other lead is that copy.

use alloc::vec::Vec;

type Pieces = Vec<(u32, u32)>;

/// How long after the player's own change the other lead's may come.
pub const AFTER_MS: u64 = 4_000;

/// Wardrobe categories of what the ITEMS wheel takes off and puts on.
const GEAR: [u32; 16] = [
    0x119F_1244, // helmets
    0x5FC2_9285, // neckwear
    0x7505_EF42, // masks
    0x7A4C_DFC3, // goggles
    0x9043_C230, // more headwear
    0x9925_C067, // hats
    0xAA76_2282, // glasses
    0xB8F8_D0AE, // bandanas
    0xBCC9_A791, // headphones
    0xBF71_8B3A, // wraps
    0xD49A_5421, // sunglasses
    0x2385_8DCE, // armour, arms
    0x8E88_BCDE, // armour, legs
    0xF8BB_65BE, // armour, torso
    0xA0D2_7180, // back packs
    0x36F7_8B53, // bag straps
];

pub fn is_gear_category(category: u32) -> bool {
    GEAR.contains(&category)
}

/// What the other lead was last dressed in.
pub struct Known {
    /// By anyone.
    pub worn: Pieces,
    /// By the game.
    pub game: Pieces,
    /// The request that was left out, while the game goes on asking for it.
    pub held: Pieces,
}

impl Known {
    pub const NEW: Known = Known { worn: Vec::new(), game: Vec::new(), held: Vec::new() };
}

/// What came with the request.
#[derive(Clone, Copy)]
pub struct Around {
    /// The game changed the player's own clothes just before.
    pub player_changed: bool,
    /// The loadout wheel is up, or was a moment ago.
    pub wheel: bool,
    /// The request is one piece on top of what is worn, not a whole outfit.
    pub one_piece: bool,
}

/// Whether `want` is the other lead copying the player's change of gear.
pub fn is_copy(known: &Known, want: &Pieces, around: Around, gear: impl Fn(u32) -> bool) -> bool {
    if want.is_empty() {
        return false;
    }
    if !known.held.is_empty() && known.held == *want {
        return true;
    }
    if !around.player_changed && !around.wheel {
        return false;
    }
    if around.one_piece {
        return want.iter().all(|p| gear(p.0));
    }
    // Something else, with nothing but gear added to what was there before.
    let only_gear = |before: &Pieces| {
        !before.is_empty()
            && before != want
            && want.iter().filter(|p| !before.contains(p)).all(|p| gear(p.0))
            && (want.iter().any(|p| gear(p.0) && !before.contains(p)) || before.iter().any(|p| gear(p.0) && !want.contains(p)))
    };
    if only_gear(&known.worn) || only_gear(&known.game) {
        return true;
    }
    // Nothing known of them yet: the player's own change tells.
    known.worn.is_empty() && known.game.is_empty() && around.player_changed
}

#[cfg(test)]
mod tests {
    use super::*;

    const HAT: (u32, u32) = (30, 1);
    const SHADES: (u32, u32) = (31, 1);
    fn gear(hash: u32) -> bool { (30..40).contains(&hash) }
    fn clothes(more: &[(u32, u32)]) -> Pieces {
        let mut all: Pieces = alloc::vec![(1, 1), (2, 1), (20, 1), (21, 1)];
        all.extend(more);
        all
    }
    fn known(worn: Pieces) -> Known { Known { game: worn.clone(), worn, held: Vec::new() } }
    const PLAYER: Around = Around { player_changed: true, wheel: false, one_piece: false };
    const WHEEL: Around = Around { player_changed: false, wheel: true, one_piece: false };
    const NOTHING: Around = Around { player_changed: false, wheel: false, one_piece: false };

    #[test]
    fn a_copied_change_of_gear_is_told_from_everything_else() {
        let has_hat = known(clothes(&[HAT]));
        for around in [PLAYER, WHEEL] {
            assert!(is_copy(&has_hat, &clothes(&[]), around, gear), "hat off");
            assert!(is_copy(&has_hat, &clothes(&[HAT, SHADES]), around, gear), "glasses on");
            assert!(is_copy(&has_hat, &clothes(&[(30, 2)]), around, gear), "another style of the hat");
            // The game's copy can lack pieces it doesn't know.
            assert!(is_copy(&has_hat, &alloc::vec![(1, 1), (20, 1)], around, gear));
            // Other clothes, and the same again: the game's own business.
            assert!(!is_copy(&has_hat, &alloc::vec![(1, 1), (2, 1), (22, 1), (21, 1)], around, gear), "a mission's outfit");
            assert!(!is_copy(&has_hat, &clothes(&[HAT]), around, gear), "nothing changes");
        }
        assert!(!is_copy(&has_hat, &clothes(&[]), NOTHING, gear), "not around a change of the player's");
    }

    #[test]
    fn one_piece_on_top_counts_by_what_it_is() {
        let one = Around { one_piece: true, ..PLAYER };
        assert!(is_copy(&known(clothes(&[])), &alloc::vec![SHADES], one, gear));
        assert!(!is_copy(&known(clothes(&[])), &alloc::vec![(22, 1)], one, gear));
    }

    #[test]
    fn a_left_out_request_stays_left_out_while_it_is_repeated() {
        let mut k = known(clothes(&[HAT]));
        k.held = clothes(&[]);
        assert!(is_copy(&k, &clothes(&[]), NOTHING, gear));
        assert!(!is_copy(&k, &alloc::vec![(1, 1), (22, 1)], NOTHING, gear));
    }

    #[test]
    fn a_look_made_in_the_trainer_is_kept_when_the_game_copies_from_its_own() {
        // Worn: the trainer's. The game asks for its own last outfit without the hat.
        let k = Known { worn: alloc::vec![(1, 1), (25, 1), (26, 1), HAT], game: clothes(&[HAT]), held: Vec::new() };
        assert!(is_copy(&k, &clothes(&[]), PLAYER, gear));
    }

    #[test]
    fn someone_not_seen_yet_is_left_alone_only_for_the_players_own_change() {
        assert!(is_copy(&Known::NEW, &clothes(&[]), PLAYER, gear));
        assert!(!is_copy(&Known::NEW, &clothes(&[]), WHEEL, gear));
    }
}
