//! What Jason and Lucia each wear: one look per lead (one as themselves, one as the character they play
//! as), kept from what the player last put on them and held ready in the game.
//!
//! The outfit keeper tells what the lead being played wears ([`remember`]). The game puts that on wherever
//! it dresses or builds them itself (see `zrox_rt::lead_look`), the other lead is never changed by it, and
//! a lead who still shows something else, after loading a game say, is put right here ([`tick`]).

use alloc::string::String;
use alloc::vec::Vec;

use zrox::appearance::{Item, Outfit};
use zrox::character_swap::{Wears, JASON, LUCIA};
use zrox::{Game, Model, Ped};

use crate::character_swap::{self, key, lead_model, lead_name};
use crate::outfit_plan::{Kind, Piece};
use crate::{item_list, looks, parse_item_list, ward_item_key};

/// The lead's own look, in the settings.
const OWN_LOOK: &str = "own_look";
/// The game may still be reading an outfit that has just been replaced.
const LET_GO_MS: u64 = 5_000;
/// How long the pieces of a look from the settings may take to load before it goes on without some.
const PIECES_MS: u64 = 8_000;
const RETRY_MS: u64 = 5_000;
const CHECK_MS: u64 = 1_000;
const MOST_PUT_RIGHT: u8 = 4;
/// A lead farther away than this (m) is put right once they are nearer.
const NEAR: f32 = 80.0;

struct Look {
    who: u64,
    items: Vec<Item>,
    /// The game's outfit of it, and whether the game was told.
    outfit: Option<Outfit>,
    told: bool,
    since: u64,
    next: u64,
}

struct Looks {
    /// Per lead: as themselves, and as another character.
    of: [[Option<Look>; 2]; 2],
    let_go: Vec<(Outfit, u64)>,
    /// The other lead: their ped, how often they were put right, and when to look again.
    other: (usize, u8, u64),
    /// Gear the other lead took off with the player's, by its place.
    off_with_you: [Vec<(u32, Item)>; 2],
}

static LOOKS: zrox::host::Mutex<Looks> = zrox::host::Mutex::new(Looks {
    of: [const { [const { None }; 2] }; 2],
    let_go: Vec::new(),
    other: (0, 0, 0),
    off_with_you: [Vec::new(), Vec::new()],
});

const TAGS: [u64; 2] = [crate::npc_body::FEMALE_TAG, crate::npc_body::MALE_TAG];

fn slot(who: u64) -> usize {
    usize::from(who != 0)
}

pub fn same_items(a: &[Item], b: &[Item]) -> bool {
    a.len() == b.len() && a.iter().all(|&x| b.iter().any(|&y| ward_item_key(x) == ward_item_key(y)))
}

/// Who `lead` plays as now (0: themselves).
fn who_now(g: &Game<'_>, lead: usize) -> u64 {
    if g.character_swap_on() { character_swap::chosen(g, lead).0 } else { 0 }
}

/// What `lead` wears, playing as `who`.
pub fn current(lead: usize, who: u64) -> Option<Vec<Item>> {
    LOOKS.lock().of.get(lead)?[slot(who)].as_ref().filter(|l| l.who == who).map(|l| l.items.clone())
}

/// Keeps `items` as what `lead` wears, playing as `who`. `ped`: the lead, wearing them now.
pub fn remember(g: &Game<'_>, lead: usize, who: u64, items: &[Item], ped: Option<&Ped<'_>>) {
    if lead > 1 || items.is_empty() {
        return;
    }
    let had = LOOKS.lock().of[lead][slot(who)].as_ref().map(|l| l.who == who && same_items(&l.items, items));
    if had == Some(true) {
        return;
    }
    let outfit = ped.and_then(|ped| Outfit::of(g, ped).ok()).and_then(|outfit| stream(g, outfit));
    let now = g.now_ms();
    let mut all = LOOKS.lock();
    if let Some(old) = all.of[lead][slot(who)].take().and_then(|l| l.outfit) {
        all.let_go.push((old, now + LET_GO_MS));
    }
    all.of[lead][slot(who)] = Some(Look { who, items: items.to_vec(), outfit, told: false, since: now, next: now });
    drop(all);
    if who == 0 {
        let list = item_list(items);
        if g.store().get(&key(lead, OWN_LOOK)).as_deref() != Some(list.as_str()) {
            let _ = g.store().set(&key(lead, OWN_LOOK), &list);
        }
    }
    zrox::log!("looks: {} wears {} pieces of your choice{}", lead_name(lead), items.len(), if who == 0 { "" } else { " (as someone else)" });
}

/// `lead` playing as `who` starts anew: another character or a saved one was chosen.
pub fn forget(g: &Game<'_>, lead: usize, swapped: bool) {
    let mut all = LOOKS.lock();
    if let Some(look) = all.of[lead][usize::from(swapped)].take() {
        g.forget_lead_look(lead, look.who);
        if let Some(old) = look.outfit {
            all.let_go.push((old, g.now_ms() + LET_GO_MS));
        }
    }
    drop(all);
    if !swapped {
        let _ = g.store().remove(&key(lead, OWN_LOOK));
    }
}

/// The looks of the last session. `swapped`: the saved clothes of the character each lead plays as.
pub fn start(g: &Game<'_>, swapped: [Option<(u64, String)>; 2]) {
    for (lead, saved) in [LUCIA, JASON].into_iter().zip(swapped) {
        if let Some((who, list)) = saved {
            remember(g, lead, who, &parse_item_list(&list), None);
        }
        let own = g.store().get(&key(lead, OWN_LOOK)).map(|list| parse_item_list(&list)).unwrap_or_default();
        if character_swap::is_valid_lead_outfit(g, lead, &own) {
            remember(g, lead, 0, &own, None);
        } else if !own.is_empty() {
            zrox::log!("looks: {}'s saved look isn't their own body's: left out", lead_name(lead));
        }
    }
}

/// Lets the game go of everything (the trainer is being unloaded).
pub fn end(g: &Game<'_>) {
    let mut all = LOOKS.lock();
    for look in all.of.iter_mut().flatten().filter_map(Option::take) {
        g.forget_lead_look(LUCIA, look.who);
        g.forget_lead_look(JASON, look.who);
    }
    all.let_go.clear();
}

/// Has the game load `outfit`; it stays loaded for as long as it is held.
fn stream(g: &Game<'_>, outfit: Outfit) -> Option<Outfit> {
    if zrox::appearance::with_outfit_tags(g, &TAGS, || outfit.stream(g)) {
        Some(outfit)
    } else {
        outfit.release(g);
        None
    }
}

/// The game's outfit of a look nobody wears now. `None`: some of its pieces aren't loaded yet.
fn build(g: &Game<'_>, lead: usize, look: &Look, now: u64) -> Option<Outfit> {
    let waiting = !looks::hold_donors_of(g, &look.items).is_empty();
    if waiting && now.saturating_sub(look.since) < PIECES_MS {
        return None;
    }
    let outfit = Outfit::new(g).ok()?;
    let missing = zrox::appearance::with_outfit_tags(g, &TAGS, || {
        look.items.iter().filter(|&&item| !looks::add_item(g, outfit, item)).count()
    });
    let got = outfit.items(g);
    let whole = missing == 0 || now.saturating_sub(look.since) >= PIECES_MS;
    let body = character_swap::has_intact_body(g, lead_model(lead), (look.who != 0).then(|| Model::from_hash(look.who)), &got);
    if !whole || !body || missing * 5 > look.items.len() {
        outfit.release(g);
        return None;
    }
    if missing != 0 {
        zrox::log!("looks: {missing} of {} pieces of {}'s look couldn't be loaded", look.items.len(), lead_name(lead));
    }
    stream(g, outfit)
}

/// Call often. Has the game keep each look ready, and puts the lead who isn't played right.
pub fn tick(g: &Game<'_>) {
    let now = g.now_ms();
    let mut all = LOOKS.lock();
    while let Some(at) = all.let_go.iter().position(|(_, until)| now >= *until) {
        all.let_go.swap_remove(at).0.release(g);
    }
    for lead in [LUCIA, JASON] {
        for look in all.of[lead].iter_mut().flatten() {
            if now < look.next {
                continue;
            }
            let Some(outfit) = look.outfit else {
                look.next = now + 500;
                look.outfit = build(g, lead, look, now);
                if look.outfit.is_none() && now.saturating_sub(look.since) >= PIECES_MS {
                    look.next = now + RETRY_MS;
                }
                continue;
            };
            let pieces = outfit.items(g);
            if pieces.is_empty() {
                // Loading a game empties the game's outfits.
                g.forget_lead_look(lead, look.who);
                (look.outfit, look.told, look.since) = (None, false, now);
                continue;
            }
            if !look.told && outfit.loaded(g) {
                g.keep_lead_look(lead, look.who, outfit.id(g), &pieces);
                look.told = true;
                // The one being played: once they are the other lead, the game leaves them so.
                if character_swap::playing(g) == Some(lead) && who_now(g, lead) == look.who {
                    if let Ok(me) = g.player() {
                        if shows(g, &me, outfit) {
                            g.lead_wears_own_look(lead, &me);
                        }
                    }
                }
            } else if look.told {
                look.next = now + CHECK_MS;
            }
        }
    }
    let (ped, tries, next) = all.other;
    drop(all);
    if now >= next {
        let checked = put_right(g, ped, tries);
        LOOKS.lock().other = (checked.0, checked.1, now + CHECK_MS);
    }
}

/// Whether `ped` wears what is in `outfit` (the game may have added a holster or a strap).
fn shows(g: &Game<'_>, ped: &Ped<'_>, outfit: Outfit) -> bool {
    let kept = outfit.items(g);
    ped.worn_items(g).is_ok_and(|worn| character_swap::not_on(&worn, &kept).is_empty())
}

/// The lead who isn't played, if they are near.
fn other_lead<'g>(g: &'g Game<'_>) -> Option<(usize, Ped<'g>)> {
    let lead = 1 - character_swap::playing(g)?;
    let me = g.player().ok()?.handle().ok();
    let ped = g.nearby_peds(NEAR).ok()?.into_iter()
        .find(|p| p.model().is_ok_and(|m| m == lead_model(lead)) && p.handle().ok() != me)?;
    Some((lead, ped))
}

/// Puts the other lead's own look on them where they show another. Gives their ped and how often that
/// was tried for them.
fn put_right(g: &Game<'_>, ped_before: usize, tries: u8) -> (usize, u8) {
    let Some((lead, ped)) = other_lead(g) else { return (ped_before, tries) };
    let at = ped.address();
    let tries = if at == ped_before { tries } else { 0 };
    if tries >= MOST_PUT_RIGHT || !matches!(g.lead_wears(lead, &ped), Wears::Unknown | Wears::Other) || !ped.ready_to_render().unwrap_or(false) {
        return (at, tries);
    }
    let who = who_now(g, lead);
    let Some(outfit) = LOOKS.lock().of[lead][slot(who)].as_ref().filter(|l| l.who == who && l.told).and_then(|l| l.outfit) else {
        return (at, tries);
    };
    if shows(g, &ped, outfit) {
        g.lead_wears_own_look(lead, &ped);
        return (at, 0);
    }
    match outfit.put_on(g, &ped, &TAGS) {
        Ok(()) => zrox::log!("looks: {}'s own look goes back on (try {})", lead_name(lead), tries + 1),
        Err(error) => zrox::log!("looks: {}'s own look couldn't go on ({error})", lead_name(lead)),
    }
    (at, tries + 1)
}

/// What the other lead wears once they take off and put on what the player did: only gear, and only what
/// they had on themselves. `aside` holds what they took off.
fn with_you(theirs: &[Piece], off: &[u32], on: &[u32], aside: &mut Vec<(u32, Item)>) -> Option<Vec<Item>> {
    let mut now: Vec<Item> = Vec::new();
    let mut changed = false;
    for piece in theirs {
        if piece.kind == Kind::Accessory && piece.place != 0 && off.contains(&piece.place) {
            aside.push((piece.place, piece.item));
            changed = true;
        } else {
            now.push(piece.item);
        }
    }
    let back: Vec<(u32, Item)> = aside.iter().copied().filter(|(place, _)| on.contains(place) && !off.contains(place)).collect();
    aside.retain(|(place, _)| !on.contains(place) || off.contains(place));
    for (place, item) in back {
        if !theirs.iter().any(|p| p.place == place) {
            now.push(item);
            changed = true;
        }
    }
    changed.then_some(now)
}

/// The player took gear of the places `off` off and put gear of the places `on` on: the other lead does
/// the same.
pub fn mirror(g: &Game<'_>, player: usize, off: &[u32], on: &[u32], pieces: impl Fn(Model, &[Item]) -> Vec<Piece>) {
    let lead = 1 - player;
    let who = who_now(g, lead);
    let Some(theirs) = current(lead, who) else { return };
    let theirs = pieces(lead_model(lead), &theirs);
    let Some(now) = with_you(&theirs, off, on, &mut LOOKS.lock().off_with_you[lead]) else { return };
    zrox::log!("looks: {} does the same with their gear ({} pieces)", lead_name(lead), now.len());
    remember(g, lead, who, &now, None);
    // It goes on once it is loaded.
    LOOKS.lock().other = (0, 0, 0);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(hash: u32, kind: Kind, place: u32) -> Piece {
        Piece { item: Item { hash, variant: 1 }, kind, place, category: 0, instead_of: 0 }
    }

    #[test]
    fn the_other_lead_takes_off_only_their_own_gear() {
        let theirs = [p(1, Kind::Body, 5), p(2, Kind::Clothes, 6), p(3, Kind::Accessory, 7), p(4, Kind::Accessory, 8)];
        let mut aside = Vec::new();
        let now = with_you(&theirs, &[7], &[], &mut aside).unwrap();
        assert_eq!(now.iter().map(|i| i.hash).collect::<Vec<_>>(), [1, 2, 4]);
        assert_eq!(aside, [(7, Item { hash: 3, variant: 1 })]);
        // Nothing of that kind on: nothing happens, whatever the player does.
        let bare = [p(1, Kind::Body, 5), p(2, Kind::Clothes, 6), p(4, Kind::Accessory, 8)];
        assert_eq!(with_you(&bare, &[7, 9], &[], &mut aside), None);
        // Back on: the same piece, once.
        let back = with_you(&bare, &[], &[7, 9], &mut aside).unwrap();
        assert_eq!(back.iter().map(|i| i.hash).collect::<Vec<_>>(), [1, 2, 4, 3]);
        assert!(aside.is_empty());
        assert_eq!(with_you(&bare, &[], &[7], &mut aside), None);
        // A place that is part of their clothes is never touched.
        assert_eq!(with_you(&theirs, &[6], &[], &mut aside), None);
    }

    #[test]
    fn looks_are_compared_whatever_their_order() {
        let a = [Item { hash: 1, variant: 0 }, Item { hash: 2, variant: 9 }];
        let b = [Item { hash: 2, variant: 9 }, Item { hash: 1, variant: crate::openvi_assets::DEFAULT_VARIANT }];
        assert!(same_items(&a, &b));
        assert!(!same_items(&a, &a[..1]) && !same_items(&a, &[a[0], Item { hash: 2, variant: 8 }]));
    }
}
