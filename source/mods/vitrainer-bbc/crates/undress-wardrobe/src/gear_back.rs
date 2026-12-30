//! Hats, masks, glasses, headphones and vests on the wheel's ITEMS tab: taken off and put back on by us.
//!
//! The game takes a piece off with a gesture that often doesn't play (a gun in hand, say), after which it
//! stays on while the wheel says "off"; and it only puts back what is in the outfit it keeps itself, where
//! nothing put on in VITrainer is. So a press on a tile changes the piece at once, and what came off is
//! kept here, in the style it was worn in, for as long as nothing else is worn in its place.

/// A worn piece: item, variant (the style), wardrobe slot.
pub type Gear = (u32, u32, u32);

/// The wardrobe slots behind each of the tab's eight tiles, from the top clockwise. The outfits, the
/// empty one and the throwables are the game's alone.
const TILES: [&[u32]; 8] = [
    &[0x7505_ef42, 0xbf71_8b3a],                           // masks; neck gaiters, balaclavas and other wraps
    &[0xbcc9_a791, 0x45a9_7776, 0xb2ad_c02d, 0xa6ad_4665], // headphones and earpieces
    &[0x9925_c067, 0x9043_c230, 0x119f_1244, 0xb8f8_d0ae], // hats, helmets, bandanas
    &[],
    &[],
    &[0xf8bb_65be, 0x2385_8dce, 0x8e88_bcde],              // armour: torso, arms, legs
    &[0xaa76_2282, 0x05cb_9f45, 0xd49a_5421, 0x7a4c_dfc3], // glasses, sunglasses, goggles
    &[],
];
/// The vest's tile: armour the player carries is put on there by the game.
pub const VEST: usize = 5;

/// How long a press may take to show on the person.
const TURN_MS: u64 = 2_500;

pub fn is_gear(slot: u32) -> bool {
    TILES.iter().any(|slots| slots.contains(&slot))
}

pub fn is_tile(tile: usize) -> bool {
    TILES.get(tile).is_some_and(|slots| !slots.is_empty())
}

/// What a press on a tile does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Press {
    /// Not ours: nothing worn there, nothing to put back.
    Nothing,
    Off(Vec<Gear>),
    On(Vec<Gear>),
}

#[derive(Clone, Default)]
pub struct Tiles {
    kept: [Vec<Gear>; 8],
    /// What the last press asked for (on or off), and when, until it shows.
    turn: [Option<(bool, u64)>; 8],
}

impl Tiles {
    pub const fn new() -> Self {
        Self { kept: [const { Vec::new() }; 8], turn: [None; 8] }
    }

    fn here<'a>(tile: usize, worn: &'a [Gear]) -> impl Iterator<Item = &'a Gear> {
        worn.iter().filter(move |g| TILES[tile].contains(&g.2))
    }

    /// Whether the tile's gear is on, or about to be.
    pub fn is_on(&self, now: u64, tile: usize, worn: &[Gear]) -> bool {
        match self.turn[tile] {
            Some((on, at)) if now.saturating_sub(at) < TURN_MS => on,
            _ => Self::here(tile, worn).next().is_some(),
        }
    }

    pub fn can_put_back(&self, now: u64, tile: usize, worn: &[Gear]) -> bool {
        !self.kept[tile].is_empty() && !self.is_on(now, tile, worn)
    }

    pub fn press(&mut self, now: u64, tile: usize, worn: &[Gear]) -> Press {
        if !is_tile(tile) {
            return Press::Nothing;
        }
        if self.is_on(now, tile, worn) {
            let pieces: Vec<Gear> = Self::here(tile, worn).copied().collect();
            // (Just put back and not on yet: the same pieces, off again.)
            if !pieces.is_empty() {
                self.kept[tile] = pieces;
            }
            self.turn[tile] = Some((false, now));
            return Press::Off(self.kept[tile].clone());
        }
        if self.kept[tile].is_empty() {
            return Press::Nothing;
        }
        self.turn[tile] = Some((true, now));
        Press::On(self.kept[tile].clone())
    }

    /// Looks at the gear worn now. Something on where a piece came off: that one is forgotten.
    pub fn settle(&mut self, now: u64, worn: &[Gear]) {
        for tile in 0..TILES.len() {
            let on = Self::here(tile, worn).next().is_some();
            match self.turn[tile] {
                Some((wanted, at)) if wanted != on && now.saturating_sub(at) < TURN_MS => {}
                _ => {
                    self.turn[tile] = None;
                    if on {
                        self.kept[tile].clear();
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WRAPS: u32 = 0xbf71_8b3a;
    const HATS: u32 = 0x9925_c067;
    const MASK: Gear = (100, 7, WRAPS);
    const HAT: Gear = (200, 1, HATS);

    #[test]
    fn a_mask_comes_off_and_goes_back_on_in_its_style() {
        let mut t = Tiles::new();
        t.settle(0, &[MASK, HAT]);
        assert_eq!(t.press(100, 0, &[MASK, HAT]), Press::Off(vec![MASK]));
        // At once "off", though it is still on for a moment, and still so when it is gone.
        assert!(!t.is_on(150, 0, &[MASK, HAT]) && t.can_put_back(150, 0, &[MASK, HAT]));
        t.settle(200, &[MASK, HAT]);
        t.settle(400, &[HAT]);
        t.settle(90_000, &[HAT]);
        assert!(t.can_put_back(90_000, 0, &[HAT]));
        assert_eq!(t.press(90_100, 0, &[HAT]), Press::On(vec![MASK]));
        assert!(t.is_on(90_150, 0, &[HAT]));
        t.settle(90_400, &[HAT, MASK]);
        assert!(t.is_on(95_000, 0, &[HAT, MASK]) && !t.can_put_back(95_000, 0, &[HAT, MASK]));
        // The hat never moved.
        assert_eq!(t.press(95_000, 2, &[HAT, MASK]), Press::Off(vec![HAT]));
    }

    #[test]
    fn quick_presses_end_as_the_last_one_says() {
        let mut t = Tiles::new();
        assert!(matches!(t.press(0, 2, &[HAT]), Press::Off(_)));
        assert_eq!(t.press(100, 2, &[HAT]), Press::On(vec![HAT]));
        assert_eq!(t.press(200, 2, &[]), Press::Off(vec![HAT]));
        t.settle(300, &[]);
        t.settle(9_000, &[]);
        assert_eq!(t.press(9_100, 2, &[]), Press::On(vec![HAT]));
        // It never went on: the press can be made again.
        t.settle(20_000, &[]);
        assert_eq!(t.press(20_100, 2, &[]), Press::On(vec![HAT]));
    }

    #[test]
    fn a_different_hat_replaces_the_one_kept() {
        let mut t = Tiles::new();
        t.press(0, 2, &[HAT]);
        t.settle(300, &[]);
        let other = (201, 1, HATS);
        t.settle(10_000, &[other]);
        t.settle(20_000, &[]);
        assert_eq!(t.press(20_100, 2, &[]), Press::Nothing);
    }

    #[test]
    fn tiles_that_are_the_games_stay_the_games() {
        let mut t = Tiles::new();
        for tile in [3, 4, 7, 8, 99] {
            assert_eq!(t.press(0, tile, &[MASK, HAT]), Press::Nothing);
            assert!(!is_tile(tile));
        }
        assert_eq!(t.press(0, 6, &[MASK, HAT]), Press::Nothing);
        assert!(is_gear(HATS) && is_gear(0xf8bb_65be) && !is_gear(0xb717_4333));
        // No slot is on two tiles.
        let mut all: Vec<u32> = TILES.concat();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), TILES.concat().len());
    }
}
