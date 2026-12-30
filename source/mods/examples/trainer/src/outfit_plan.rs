//! What the player should wear after the game dressed them, decided without touching the game.
//!
//! When a hat, glasses, mask, parachute or armour comes off, the game copies what the player wears,
//! takes the one piece out and dresses them in the copy. Its copy leaves out every piece it doesn't
//! know for that lead: hair, makeup, tattoos, body and clothes chosen in the trainer. So only the
//! piece the player meant is taken from it, and everything else stays as it was.
//!
//! An outfit with no clothes left (the shower) is different: the clothes come off, and are kept to
//! be put back when the game dresses the player again.

use alloc::vec::Vec;
use zrox::appearance::Item;

/// What a worn piece is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The body: head, eyes, teeth, skin, anatomy, body shapes.
    Body,
    /// The look: hair, makeup, brows, nails, tattoos, body hair.
    Look,
    /// Tops, bottoms, dresses, shoes.
    Clothes,
    /// Bras, underwear, socks, towels.
    Under,
    /// Hats, glasses, masks, gloves, bags, parachutes, armour, jewellery.
    Accessory,
    /// Blood, dirt and the like: the game's own.
    Other,
}

#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub item: Item,
    pub kind: Kind,
    /// Pieces of one place can't be worn together (0: anywhere).
    pub place: u32,
    /// The catalog's category as a bit, and the categories that can't be worn with it.
    pub category: u64,
    pub instead_of: u64,
}

/// What may change the clothes (a hat or a mask may always).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// Nothing did: clothes missing from the game's copy were lost by it.
    Kept,
    /// The CLOTHES wheel: a piece off or on again.
    Wheel,
    /// A wardrobe or a shop: something else put on.
    Wardrobe,
}

impl Piece {
    fn worn_in(&self, all: &[Piece]) -> bool { all.iter().any(|p| p.item.hash == self.item.hash) }
    fn garment(&self) -> bool { matches!(self.kind, Kind::Clothes | Kind::Under | Kind::Accessory) }
}

/// What the game's outfit was made from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Meaning {
    /// A copy of what the player wears, with a piece more or less.
    Toggled,
    /// The clothes came off.
    Undressed,
    /// The clothes go back on.
    Dressed,
    /// The game's own outfit for the lead: the change since its last one counts.
    GameOutfit,
}

fn garments(all: &[Piece]) -> impl Iterator<Item = &Piece> { all.iter().filter(|p| p.garment()) }
fn clothed(all: &[Piece]) -> bool { all.iter().any(|p| p.kind == Kind::Clothes) }

/// How many garments are in one and not the other.
fn difference(a: &[Piece], b: &[Piece]) -> usize {
    garments(a).filter(|p| !p.worn_in(b)).count() + garments(b).filter(|p| !p.worn_in(a)).count()
}

/// What the game meant by dressing the player in `seen`: `desired` is what they are to wear,
/// `baseline` the game's own last outfit, `undressed` whether their clothes came off before.
pub fn meaning(desired: &[Piece], baseline: &[Piece], seen: &[Piece], undressed: bool) -> Meaning {
    if undressed && clothed(seen) {
        return Meaning::Dressed;
    }
    // A piece nobody knows could be clothes.
    let unknown = seen.iter().any(|p| p.kind == Kind::Other && !p.worn_in(desired) && !p.worn_in(baseline));
    if !clothed(seen) && clothed(desired) && !unknown {
        return Meaning::Undressed;
    }
    if baseline.is_empty() || difference(desired, seen) <= difference(baseline, seen) {
        Meaning::Toggled
    } else {
        Meaning::GameOutfit
    }
}

/// `desired` with what the player meant taken off or put on, and nothing else changed.
pub fn toggled(desired: &[Piece], seen: &[Piece], clothes: Change) -> Vec<Item> {
    let changes = |kind: fn(Kind) -> bool| {
        let off: Vec<Piece> = garments(desired).filter(|p| kind(p.kind) && !p.worn_in(seen)).copied().collect();
        let on: Vec<Piece> = garments(seen).filter(|p| kind(p.kind) && !p.worn_in(desired)).copied().collect();
        (off, on)
    };
    let (mut off, mut on) = changes(|k| k == Kind::Accessory);
    let (clothes_off, clothes_on) = changes(|k| k != Kind::Accessory);
    match clothes {
        Change::Wheel if off.is_empty() && on.is_empty() => (off, on) = (clothes_off, clothes_on),
        Change::Wardrobe => {
            // Several new pieces are a new outfit; one goes over the rest.
            if clothes_on.iter().filter(|p| p.kind == Kind::Clothes).count() > 1 {
                off.extend(clothes_off);
            }
            on.extend(clothes_on);
        }
        _ => {}
    }
    let mut now: Vec<Piece> = desired.iter().filter(|p| !p.worn_in(&off)).copied().collect();
    for piece in on {
        now.retain(|p| {
            !p.garment() || !((p.place != 0 && p.place == piece.place)
                || (piece.kind != Kind::Accessory && p.kind != Kind::Accessory && p.category & piece.instead_of != 0 && !p.worn_in(seen)))
        });
        now.push(piece);
    }
    // The wheel's "Change Style": the same piece in another variant.
    for piece in &mut now {
        if piece.kind == Kind::Accessory || (piece.garment() && clothes == Change::Wardrobe) {
            if let Some(shown) = seen.iter().find(|p| p.item.hash == piece.item.hash && p.item.variant != 0) {
                piece.item.variant = shown.item.variant;
            }
        }
    }
    now.into_iter().map(|p| p.item).collect()
}

/// `desired` without clothes and accessories: the player's own body and look, and what little the
/// game leaves on (a towel). `own_body`: `seen` is made for this body, so parts of it that were
/// only hidden under the clothes come from there.
pub fn undressed(desired: &[Piece], seen: &[Piece], own_body: bool) -> Vec<Item> {
    let mut now: Vec<Piece> = desired.iter().filter(|p| !p.garment()).copied().collect();
    for piece in seen {
        let part = own_body && piece.kind == Kind::Body && piece.place != 0
            && !now.iter().any(|p| p.kind == Kind::Body && p.place == piece.place);
        if (part || piece.kind == Kind::Under) && !piece.worn_in(&now) {
            now.push(*piece);
        }
    }
    now.into_iter().map(|p| p.item).collect()
}

/// Whether `seen` lacks some of the player's own look (hair, makeup, tattoos and so on).
/// `silent` pieces never show in what the game reports.
pub fn look_lost(desired: &[Piece], seen: &[Piece], silent: impl Fn(u32) -> bool) -> bool {
    desired.iter().any(|p| p.kind == Kind::Look && !p.worn_in(seen) && !silent(p.item.hash))
}

#[cfg(test)]
mod tests {
    use super::*;
    use Kind::*;

    fn p(hash: u32, kind: Kind, place: u32) -> Piece { Piece { item: Item { hash, variant: 1 }, kind, place, category: 0, instead_of: 0 } }
    fn hashes(items: &[Item]) -> Vec<u32> {
        let mut h: Vec<u32> = items.iter().map(|i| i.hash).collect();
        h.sort_unstable();
        h
    }

    const HEAD: u32 = 1;
    const SKIN: u32 = 2;
    const HAIR: u32 = 10;
    const TATTOO: u32 = 11;
    const LIPS: u32 = 12;
    const TOP: u32 = 20;
    const JEANS: u32 = 21;
    const BOOTS: u32 = 22;
    const PANTIES: u32 = 23;
    const CAP: u32 = 30;
    const SHADES: u32 = 31;
    const VEST: u32 = 32;
    const MASK: u32 = 33;

    /// Someone made in the trainer.
    fn mine() -> Vec<Piece> {
        alloc::vec![p(HEAD, Body, 100), p(SKIN, Body, 101), p(HAIR, Look, 110), p(TATTOO, Look, 111), p(LIPS, Look, 112),
            p(TOP, Clothes, 120), p(JEANS, Clothes, 121), p(BOOTS, Clothes, 122), p(PANTIES, Under, 123),
            p(CAP, Accessory, 130), p(SHADES, Accessory, 131), p(VEST, Accessory, 132)]
    }
    /// The game's own idea of the lead.
    fn game() -> Vec<Piece> {
        alloc::vec![p(HEAD, Body, 100), p(SKIN, Body, 101), p(40, Look, 110),
            p(50, Clothes, 120), p(51, Clothes, 121), p(52, Clothes, 122), p(53, Accessory, 131)]
    }
    fn without(all: &[Piece], gone: &[u32]) -> Vec<Piece> {
        all.iter().filter(|p| !gone.contains(&p.item.hash)).copied().collect()
    }
    fn all_but(gone: &[u32]) -> Vec<u32> {
        hashes(&without(&mine(), gone).iter().map(|p| p.item).collect::<Vec<_>>())
    }

    #[test]
    fn only_the_piece_that_was_meant_comes_off() {
        for piece in [CAP, SHADES, VEST] {
            // The game's copy lost the hair, the makeup, the tattoo and the boots as well.
            let seen = without(&mine(), &[piece, HAIR, TATTOO, LIPS, BOOTS]);
            assert_eq!(meaning(&mine(), &game(), &seen, false), Meaning::Toggled);
            assert_eq!(hashes(&toggled(&mine(), &seen, Change::Kept)), all_but(&[piece]));
            assert!(look_lost(&mine(), &seen, |_| false));
        }
    }

    #[test]
    fn a_mask_goes_on_and_replaces_only_its_own_place() {
        let mut seen = without(&mine(), &[SHADES, HAIR]);
        seen.push(p(MASK, Accessory, 131));
        let mut wanted = all_but(&[SHADES]);
        wanted.push(MASK);
        wanted.sort_unstable();
        assert_eq!(hashes(&toggled(&mine(), &seen, Change::Kept)), wanted);
    }

    #[test]
    fn another_style_of_a_mask_stays_on() {
        let mut worn = mine();
        worn.push(p(MASK, Accessory, 133));
        // The game's copy: the mask in its next style, a top in another variant, the hair lost.
        let mut seen = without(&worn, &[HAIR]);
        for piece in &mut seen {
            if [MASK, TOP].contains(&piece.item.hash) { piece.item.variant = 7; }
        }
        assert_eq!(meaning(&worn, &game(), &seen, false), Meaning::Toggled);
        let variant = |items: &[Item], hash: u32| items.iter().find(|i| i.hash == hash).map(|i| i.variant);
        let now = toggled(&worn, &seen, Change::Kept);
        assert_eq!((variant(&now, MASK), variant(&now, CAP), variant(&now, TOP)), (Some(7), Some(1), Some(1)));
        assert_eq!(now.len(), worn.len());
        // In a wardrobe the clothes' styles count too.
        assert_eq!(variant(&toggled(&worn, &seen, Change::Wardrobe), TOP), Some(7));
        // A copy that doesn't say keeps the player's own.
        for piece in &mut seen { piece.item.variant = 0; }
        assert_eq!(variant(&toggled(&worn, &seen, Change::Kept), MASK), Some(1));
    }

    #[test]
    fn a_copy_that_only_lost_things_changes_nothing() {
        let seen = without(&mine(), &[HAIR, TOP, TATTOO]);
        assert_eq!(meaning(&mine(), &game(), &seen, false), Meaning::Toggled);
        assert_eq!(hashes(&toggled(&mine(), &seen, Change::Kept)), all_but(&[]));
        // The CLOTHES wheel took the top off.
        assert_eq!(hashes(&toggled(&mine(), &seen, Change::Wheel)), all_but(&[TOP]));
    }

    #[test]
    fn a_wardrobe_puts_on_what_was_picked() {
        // One new top, and the copy lost the boots and the hair: only the top changes.
        let mut seen = without(&mine(), &[TOP, BOOTS, HAIR]);
        seen.push(p(70, Clothes, 120));
        let mut wanted = all_but(&[TOP]);
        wanted.push(70);
        assert_eq!(hashes(&toggled(&mine(), &seen, Change::Wardrobe)), wanted);
        // The same outside a wardrobe: the copy's doing.
        assert_eq!(hashes(&toggled(&mine(), &seen, Change::Kept)), all_but(&[]));
        // A dress goes on instead of a top and trousers.
        let mut dress = p(71, Clothes, 125);
        dress.instead_of = 0b11;
        let mut worn = mine();
        for piece in &mut worn {
            piece.category = match piece.item.hash { TOP => 1, JEANS => 2, _ => 0 };
        }
        let mut seen = without(&worn, &[TOP, JEANS, TATTOO]);
        seen.push(dress);
        let mut wanted = all_but(&[TOP, JEANS]);
        wanted.push(71);
        assert_eq!(hashes(&toggled(&worn, &seen, Change::Wardrobe)), wanted);
        // A whole outfit replaces all clothes; body, hair and tattoos stay.
        let mut seen = without(&mine(), &[TOP, JEANS, BOOTS, PANTIES, HAIR]);
        seen.extend([p(72, Clothes, 120), p(73, Clothes, 121)]);
        let mut wanted = all_but(&[TOP, JEANS, BOOTS, PANTIES]);
        wanted.extend([72, 73]);
        assert_eq!(hashes(&toggled(&mine(), &seen, Change::Wardrobe)), wanted);
        // Looked and left.
        assert_eq!(hashes(&toggled(&mine(), &without(&mine(), &[HAIR, LIPS]), Change::Wardrobe)), all_but(&[]));
    }

    #[test]
    fn the_shower_takes_everything_off_and_dressing_brings_it_back() {
        let bare = alloc::vec![p(HEAD, Body, 100), p(3, Body, 101), p(4, Body, 102), p(40, Look, 110)];
        assert_eq!(meaning(&mine(), &game(), &bare, false), Meaning::Undressed);
        // Own head, skin and look; the part that was under the clothes from the game.
        assert_eq!(hashes(&undressed(&mine(), &bare, true)), [HEAD, SKIN, 4, HAIR, TATTOO, LIPS]);
        // Playing as someone else, the lead's body is not theirs.
        let naked = undressed(&mine(), &bare, false);
        assert_eq!(hashes(&naked), [HEAD, SKIN, HAIR, TATTOO, LIPS]);
        let naked = without(&mine(), &[TOP, JEANS, BOOTS, PANTIES, CAP, SHADES, VEST]);
        // Still bare: nothing to do but stay so.
        assert_eq!(meaning(&naked, &game(), &bare, true), Meaning::Toggled);
        assert_eq!(hashes(&toggled(&naked, &bare, Change::Kept)), [HEAD, SKIN, HAIR, TATTOO, LIPS]);
        // Exit and dress, in the game's own outfit or in a copy of what was worn.
        assert_eq!(meaning(&naked, &game(), &game(), true), Meaning::Dressed);
        assert_eq!(meaning(&naked, &game(), &without(&mine(), &[HAIR]), true), Meaning::Dressed);
        // Something unknown on: not taken for bare.
        let mut odd = bare.clone();
        odd.push(p(61, Other, 0));
        assert_ne!(meaning(&mine(), &game(), &odd, false), Meaning::Undressed);
        // A towel is worn, not clothes.
        let mut towel = bare.clone();
        towel.push(p(60, Under, 140));
        assert_eq!(meaning(&mine(), &game(), &towel, false), Meaning::Undressed);
        assert!(hashes(&undressed(&mine(), &towel, false)).contains(&60));
    }

    #[test]
    fn the_games_own_outfits_are_told_apart() {
        // The hat off in the game's own outfit.
        assert_eq!(meaning(&mine(), &game(), &without(&game(), &[53]), false), Meaning::GameOutfit);
        // Not known yet: only what is worn can be compared.
        assert_eq!(meaning(&mine(), &[], &without(&mine(), &[CAP]), false), Meaning::Toggled);
        assert!(!look_lost(&mine(), &without(&mine(), &[TATTOO]), |hash| hash == TATTOO));
    }
}
