//! Applying wardrobe edits and rebuilding saved looks on an initialized character.

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::Cell;

use alloc::boxed::Box;

use zrox::appearance::{Item, Outfit, Wait};
use zrox::{Error, Flow, Game, Model, Result, ScriptHandle};

use crate::{clothing_owners, openvi_assets, say, ward_item_key, wardrobe};

/// Clothes read from disk for the first time can take a few seconds; nothing waits longer than it
/// has to.
const MODEL_WARDROBE_WAIT_MS: u64 = 6_000;
const DONOR_SETTLE_MS: u64 = 150;
/// How long a look must stay the same before pieces the game doesn't list are taken as on.
const UNLISTED_SETTLE_MS: u64 = 700;
/// How long a look that changes nothing is waited for.
const NO_CHANGE_MS: u64 = 2_500;

type Hold = zrox::__private::rt::engine::PedOutfitRequest;

/// Whose clothes have to be loaded for a piece to go on.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Donor {
    /// An outfit that holds the very piece.
    Outfit(clothing_owners::Outfit),
    /// A person's usual clothes.
    Person(Model),
}

impl Donor {
    /// Asks for the clothes, without waiting for them.
    pub fn ask(self, g: &Game<'_>) -> Option<Hold> {
        match self {
            Donor::Outfit(o) => g.hold_wardrobe_outfit(o.person, o.outfit),
            Donor::Person(model) => g.hold_population_outfit(model),
        }
    }

    /// Whether item `hash` comes in with it.
    pub fn has(self, hash: u32) -> bool {
        match self {
            Donor::Outfit(o) => o.has(hash),
            Donor::Person(model) => person_with(hash) == Some(model),
        }
    }
}

/// Asks, through `ask`, for the fewest clothes that have the items `hashes`. An outfit the game
/// won't load is replaced by the next best.
pub fn ask_for(hashes: &[u32], mut ask: impl FnMut(Donor) -> bool) -> Vec<Donor> {
    const MOST_ROUNDS: usize = 4;
    let mut left = hashes.to_vec();
    let (mut asked, mut refused) = (Vec::new(), Vec::new());
    for _ in 0..MOST_ROUNDS {
        for outfit in clothing_owners::cover(&left, &refused) {
            if ask(Donor::Outfit(outfit)) {
                left.retain(|&hash| !outfit.has(hash));
                asked.push(Donor::Outfit(outfit));
            } else {
                refused.push(outfit);
            }
        }
        if left.is_empty() {
            return asked;
        }
    }
    for donor in left.iter().filter_map(|&hash| person_with(hash)).map(Donor::Person) {
        if !asked.contains(&donor) && ask(donor) {
            asked.push(donor);
        }
    }
    asked
}

/// Whether anyone's clothes are known to have item `hash`.
pub fn has_donor(hash: u32) -> bool {
    clothing_owners::known(hash) || person_with(hash).is_some()
}

fn person_with(hash: u32) -> Option<Model> {
    openvi_assets::wardrobe_item_by_hash(hash).and_then(|garment| garment.source)
}

/// Keeps the clothes of the people pieces come from loaded, so that the game keeps knowing the
/// pieces (holsters, helmets, armour, heels...).
static DONOR_HOLDS: zrox::host::Mutex<Vec<(Donor, Hold)>> = zrox::host::Mutex::new(Vec::new());
const MOST_DONORS: usize = 24;

pub fn clear_donor_holds() {
    DONOR_HOLDS.lock().clear();
}

pub fn hold_donor_model(g: &Game<'_>, src: Model) -> bool {
    hold_donor(g, Donor::Person(src))
}

pub fn donor_model_ready(src: Model) -> bool {
    donor_ready(Donor::Person(src))
}

fn hold_donor(g: &Game<'_>, donor: Donor) -> bool {
    let mut held = DONOR_HOLDS.lock();
    if held.iter().any(|(d, _)| *d == donor) {
        return true;
    }
    let Some(hold) = donor.ask(g) else { return false };
    if held.len() >= MOST_DONORS {
        held.remove(0);
    }
    held.push((donor, hold));
    true
}

/// Holds the clothes the items `hashes` come from; those already held come first.
fn hold_for(g: &Game<'_>, hashes: &[u32]) -> Vec<Donor> {
    let held: Vec<Donor> = DONOR_HOLDS.lock().iter().map(|(donor, _)| *donor)
        .filter(|donor| hashes.iter().any(|&hash| donor.has(hash)))
        .collect();
    let left: Vec<u32> = hashes.iter().copied().filter(|&hash| !held.iter().any(|donor| donor.has(hash))).collect();
    let mut all = held;
    if !left.is_empty() {
        all.extend(ask_for(&left, |donor| hold_donor(g, donor)));
    }
    all
}

fn donor_ready(donor: Donor) -> bool {
    DONOR_HOLDS.lock().iter().find(|(d, _)| *d == donor).is_none_or(|(_, hold)| hold.ready())
}

pub fn donors_ready(donors: &[Donor]) -> bool {
    donors.iter().all(|&donor| donor_ready(donor))
}

/// A try-on waits less: once the items are in, the game dresses the character within a frame or
/// two, so a piece it hasn't put on by then won't go on (it doesn't fit this character).
const PREVIEW_WAIT: Wait = Wait { load_ms: 6_000, change_ms: 1_200 };

/// What the game says when a ped didn't change into an outfit in time.
const DIDNT_CHANGE: Error = Error::Refused("the ped didn't change in time");

/// The waits of the change about to start, and whether it is still wanted: a try-on (a quiet
/// change) is dropped while it streams in as soon as a newer try-on is asked for.
fn waits(state: &EditState) -> (Wait, Box<dyn Fn() -> bool>) {
    let status = state.get();
    if status.quiet {
        let generation = status.try_on;
        let state = state.clone();
        (PREVIEW_WAIT, Box::new(move || state.get().try_on == generation))
    } else {
        (Wait::FULL, Box::new(|| true))
    }
}

/// Marks the try-on asked for so far as no longer wanted (a newer one is coming).
pub fn supersede(state: &EditState) {
    let mut status = state.get();
    status.try_on = status.try_on.wrapping_add(1);
    state.set(status);
}

/// The item of the last try-on the game wouldn't put on (it doesn't fit), once.
pub fn take_refused(state: &EditState) -> Option<u32> {
    let mut status = state.get();
    let refused = status.refused.take();
    state.set(status);
    refused
}

fn same(a: Item, b: Item) -> bool {
    ward_item_key(a) == ward_item_key(b)
}

fn includes(have: &[Item], items: &[Item]) -> bool {
    items.iter().all(|&item| have.iter().any(|&w| same(w, item)))
}

fn active(g: &Game<'_>, target: ScriptHandle) -> bool {
    g.player().is_ok_and(|p| p.handle().ok() == Some(target))
}

/// Starts loading `items` before they are asked to go on, so that putting them on is quick. They are
/// kept loaded while `wanted` holds (at most [`AHEAD_MS`]).
pub fn stream_ahead(g: &Game<'_>, items: Vec<Item>, mut wanted: impl FnMut(&Game<'_>) -> bool + 'static) {
    const AHEAD_MS: u64 = 20_000;
    let donors = hold_donors_of(g, &items);
    let started = g.now_ms();
    let mut held: Option<Outfit> = None;
    g.every(1, move |g| {
        let waited = g.now_ms().saturating_sub(started);
        if waited >= AHEAD_MS || !wanted(g) {
            if let Some(outfit) = held.take() {
                outfit.release(g);
            }
            return Ok(Flow::Stop);
        }
        if held.is_some() {
            return Ok(Flow::Continue);
        }
        // The character's own wardrobe comes in with its look: the rest waits for that.
        let known = items.iter().all(|item| g.item_wardrobe_info(item.hash).exists);
        if waited < MODEL_WARDROBE_WAIT_MS && !(known && donors_ready(&donors)) {
            return Ok(Flow::Continue);
        }
        let outfit = Outfit::new(g)?;
        let tags = [crate::npc_body::FEMALE_TAG, crate::npc_body::MALE_TAG];
        let asked = zrox::appearance::with_outfit_tags(g, &tags, || {
            for &item in &items {
                let _ = add_item(g, outfit, item);
            }
            outfit.stream(g)
        });
        if !asked {
            outfit.release(g);
            return Ok(Flow::Stop);
        }
        held = Some(outfit);
        Ok(Flow::Continue)
    });
}

/// Asks for the clothes `items` come from, where the game doesn't know the items yet. Gives the
/// donors still loading.
pub fn hold_donors_of(g: &Game<'_>, items: &[Item]) -> Vec<Donor> {
    let missing: Vec<u32> = items.iter().map(|item| item.hash).filter(|&hash| !g.item_wardrobe_info(hash).exists).collect();
    if missing.is_empty() {
        return Vec::new();
    }
    let before = DONOR_HOLDS.lock().len();
    let donors = hold_for(g, &missing);
    if DONOR_HOLDS.lock().len() != before {
        zrox::log!("wardrobe: {} piece(s) not loaded: {} outfit(s) asked for", missing.len(), donors.len());
    }
    donors.into_iter().filter(|&donor| !donor_ready(donor)).collect()
}

/// Keeps the clothes the player wears known to the game: a piece whose owner's wardrobe has gone is
/// left out by the next change of clothes. Call it now and then.
pub fn keep_known(g: &Game<'_>) {
    if let Some(worn) = g.player().ok().and_then(|me| me.worn_items(g).ok()) {
        let _ = hold_donors_of(g, &worn);
    }
}

fn prepare(g: &Game<'_>, mut item: Item) -> Item {
    item.variant = crate::modmee_catalog::catalog_variant(item.hash, item.variant);
    zrox::bbc_mods::allow_content_tag(item.hash, item.variant);
    let _ = g.prepare_item(item);
    item
}

pub(super) fn add_item(g: &Game<'_>, outfit: Outfit, item: Item) -> bool {
    let item = prepare(g, item);
    add_prepared(g, outfit, item)
}

fn add_prepared(g: &Game<'_>, outfit: Outfit, item: Item) -> bool {
    if outfit.add(g, item).is_ok() {
        return true;
    }
    // Some default-only wardrobe records take the engine's implicit default selector.
    if item.variant == openvi_assets::DEFAULT_VARIANT && outfit.add(g, Item { variant: 0, ..item }).is_ok() {
        return true;
    }
    outfit.items(g).iter().any(|&existing| same(existing, item))
}


// Reuse the current outfit for a small edit. Keep the full rebuild as the fallback
// for looks whose body components cannot be reproduced by editing in place.
fn edit_current(g: &Game<'_>, ped: &zrox::Ped<'_>, wanted: &[Item]) -> Option<Outfit> {
    let outfit = Outfit::of(g, ped).ok()?;
    let current = outfit.items(g);
    let mut changed = 0;
    for have in &current {
        if !wanted.iter().any(|want| want.hash == have.hash) {
            changed += 1;
            if changed > 4 || outfit.remove(g, have.hash).is_err() {
                outfit.release(g);
                return None;
            }
        }
    }
    for &want in wanted {
        let ok = match current.iter().find(|have| have.hash == want.hash) {
            Some(&have) if same(have, want) => true,
            Some(_) => outfit.set_variant(g, prepare(g, want)).is_ok(),
            None => add_item(g, outfit, want),
        };
        if !ok {
            outfit.release(g);
            return None;
        }
    }
    let actual = outfit.items(g);
    if includes(&actual, wanted) && includes(wanted, &actual) {
        Some(outfit)
    } else {
        outfit.release(g);
        None
    }
}

pub fn add_tattoo(g: &Game<'_>, item: Item, state: EditState) -> Result<()> {
    let ped = g.player()?;
    let outfit = Outfit::of(g, &ped)?;
    if !add_item(g, outfit, item) {
        outfit.release(g);
        return Err(Error::Refused("the game did not accept this tattoo for the active character"));
    }
    begin(&state).inspect_err(|_| outfit.release(g))?;
    let finished = state.clone();
    let result = outfit.apply_owned(g, &ped, move |have| includes(have, &[item]), move |g, result| {
        match result {
            Ok(()) => finish(g, &finished, "Tattoo applied"),
            Err(error) => finish(g, &finished, &format!("Couldn't apply tattoo ({error})")),
        }
        Ok(())
    });
    if let Err(error) = result {
        finish(g, &state, &format!("Couldn't apply tattoo ({error})"));
    }
    Ok(())
}

#[derive(Clone, Copy, Default)]
pub struct EditStatus {
    pub pending: bool,
    pub revision: u32,
    /// The change is a try-on preview: its outcome isn't announced.
    pub quiet: bool,
    /// True while this change is a live highlight preview (temporarily hides outer covering layers).
    pub uncover: bool,
    /// Counts try-ons asked for: one that streams in after a newer was asked for is dropped.
    pub try_on: u32,
    /// The item of a try-on the game didn't put on.
    pub refused: Option<u32>,
}

/// Makes the next change a quiet one (a try-on preview).
pub fn quietly(state: &EditState) {
    let mut status = state.get();
    status.quiet = true;
    status.uncover = false;
    state.set(status);
}

/// Marks the next quiet change as a live highlight preview (enables ModMee auto-uncover).
pub fn previewing(state: &EditState) {
    let mut status = state.get();
    status.quiet = true;
    status.uncover = true;
    state.set(status);
}
 
pub type EditState = Rc<Cell<EditStatus>>;

pub(super) fn begin(state: &EditState) -> Result<()> {
    let mut status = state.get();
    if status.pending {
        return Err(Error::Refused("an appearance change is still loading"));
    }
    status.pending = true;
    status.revision = status.revision.wrapping_add(1);
    state.set(status);
    Ok(())
}

pub(super) fn finish(g: &Game<'_>, state: &EditState, message: &str) {
    let mut status = state.get();
    let quiet = core::mem::take(&mut status.quiet);
    if !quiet {
        // A deliberate change (a saved outfit, the wardrobe): the BBC Undress mod keeps what is now
        // worn on instead of taking off again pieces it had taken off before.
        let _ = zrox::bbc_mods::set_switch("undress.accept_worn", true);
    }
    status.uncover = false;
    status.pending = false;
    status.revision = status.revision.wrapping_add(1);
    state.set(status);
    if message.is_empty() {
        return;
    }
    if quiet && !message.starts_with("Couldn't") && !message.starts_with("The game kept ")
        && !message.contains("couldn't be restored") && !message.starts_with("Removal cancelled") {
        zrox::log!("try-on: {message}");
    } else {
        say(g, message);
    }
}

pub fn can_layer(g: &Game<'_>, entry: &wardrobe::Entry, worn: &[Item]) -> bool {
    if !entry.is_clothing() || entry.slot == 0 || worn.iter().any(|old| old.hash == entry.item.hash) {
        return false;
    }
    let Ok(me) = g.player() else { return false };
    let Ok(model) = me.model() else { return false };
    let layers: Vec<_> = worn.iter().copied()
        .filter(|&old| wardrobe::part(g, model, old).0 == entry.slot)
        .collect();
    if layers.is_empty() {
        return false;
    }
    let Ok(outfit) = Outfit::of(g, &me) else { return false };
    let fits = add_item(g, outfit, entry.item) && includes(&outfit.items(g), &layers);
    outfit.release(g);
    fits
}

pub fn wear(g: &Game<'_>, entry: wardrobe::Entry, replace: bool, dye: Option<Item>, state: EditState) -> Result<()> {
    wear_over(g, entry, replace, dye, None, state)
}

/// [`wear`] onto `base` (a look, as a try-on starts from what was kept) instead of what the
/// character wears now: one change, whatever was tried on before.
pub fn wear_over(
    g: &Game<'_>,
    entry: wardrobe::Entry,
    replace: bool,
    dye: Option<Item>,
    base: Option<Vec<Item>>,
    state: EditState,
) -> Result<()> {
    let me = g.player()?;
    let target = me.handle()?;
    let item = entry.item;
    if !replace && (!entry.is_clothing() || me.worn_items(g)?.iter().any(|i| i.hash == item.hash)) {
        return Err(Error::Refused("choose a different clothing item to add another layer"));
    }
    begin(&state)?;
    // Use native inventory-piece loading directly only for grills or items absent from
    // the outfit collection table without a donor model; all other ModMee catalog items
    // flow through `apply_wear` (with content-tag unlock + ModMee conflict/layering rules),
    // and still fall back to `wardrobe_piece::try_wear` if the collection refuses them.
    let needs_native_first = entry.is_grill()
        || (!g.item_wardrobe_info(item.hash).exists && !has_donor(item.hash) && entry.uses_native_piece());
    if replace && needs_native_first
        && crate::wardrobe_piece::try_wear(g, target, &entry, &state) {
        return Ok(());
    }
    // A piece of someone's who isn't around: their clothes are loaded first.
    // So are those of what is worn, or the change would leave it out.
    let mut needed = base.clone().unwrap_or_default();
    needed.extend(me.worn_items(g).unwrap_or_default());
    needed.push(item);
    let donors = hold_donors_of(g, &needed);
    if !donors.is_empty() {
        say(g, "Loading the wardrobe item…");
        let ready_since: Cell<Option<u64>> = Cell::new(None);
        g.when(
            MODEL_WARDROBE_WAIT_MS,
            move |g| {
                if !active(g, target) || needed.iter().all(|i| g.item_wardrobe_info(i.hash).exists) {
                    return true;
                }
                if !donors_ready(&donors) {
                    return false;
                }
                let now = g.now_ms();
                let since = ready_since.get().unwrap_or(now);
                ready_since.set(Some(since));
                now.saturating_sub(since) >= DONOR_SETTLE_MS
            },
            move |g, _| {
                apply_wear(g, target, entry, replace, dye, base, state, None);
                Ok(())
            },
        );
        return Ok(());
    }
    apply_wear(g, target, entry, replace, dye, base, state, None);
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn apply_wear(
    g: &Game<'_>,
    target: ScriptHandle,
    entry: wardrobe::Entry,
    replace: bool,
    dye: Option<Item>,
    base: Option<Vec<Item>>,
    state: EditState,
    source: Option<Model>,
) {
    zrox::bbc_mods::clear_naked_guard();
    let label = entry.label.clone();
    let done_state = state.clone();
    let result = (|| {
        if !active(g, target) {
            return Err(Error::Refused("the player changed while the item was loading"));
        }
        let me = g.player()?;
        let model = me.model()?;
        // From the kept look when every piece of it goes back into an outfit; else from what the
        // character wears now (so nothing it wears is lost).
        let fresh = match &base {
            Some(look) => if let Some(outfit) = edit_current(g, &me, look) {
                Some(outfit)
            } else {
                let outfit = Outfit::new(g)?;
                if look.iter().all(|&piece| add_item(g, outfit, piece)) {
                    Some(outfit)
                } else {
                    outfit.release(g);
                    None
                }
            }
            None => None,
        };
        let outfit = match fresh {
            Some(outfit) => outfit,
            None => Outfit::of(g, &me)?,
        };
        let item = prepare(g, entry.item);
        let existing = outfit.items(g);
        let entry_cat = entry
            .modmee_cat()
            .or_else(|| crate::modmee_catalog::cat_for_item(item.hash, entry.slot));
        // Only immutable head/body/hair/morph attribute slots replace their own single slot.
        // Every clothing, footwear, headwear, mask, eyewear, bag, armor, jewelry, accessory,
        // makeup, nail, tattoo, facial-hair, chest-hair, and grill item stacks freely without
        // automatically removing any other equipped item (even across conflicting or identical
        // categories such as Bodysuit + Jacket, multiple tops, or multiple necklaces/bracelets).
        let single_slot_attribute = entry.is_body_part()
            || wardrobe::is_body_setting(entry.slot)
            || entry.slot == wardrobe::HAIR_STYLE_SLOT
            || entry.slot == wardrobe::HAIR_COLOR_SLOT
            || matches!(entry_cat, Some(31 | 32 | 34 | 35));
        let same_category = |old: Item| entry.slot != 0 && wardrobe::part(g, model, old).0 == entry.slot;
        let replaced: Vec<_> = existing
            .iter()
            .copied()
            .filter(|&old| {
                if old.hash == item.hash {
                    return false;
                }
                let (old_slot, old_drawable) = wardrobe::part(g, model, old);
                if dye.is_some_and(|color| color.hash != old.hash && old_slot == wardrobe::HAIR_COLOR_SLOT) {
                    return true;
                }
                if !replace || !single_slot_attribute {
                    return false;
                }
                // Never strip core body meshes or body-shape/anatomy settings unless equipping that body part.
                if (wardrobe::core_slot(old_slot, old_drawable) || wardrobe::is_body_setting(old_slot))
                    && !entry.is_body_part()
                    && !wardrobe::is_body_setting(entry.slot)
                {
                    return false;
                }
                if same_category(old) {
                    return true;
                }
                if let Some(old_cat) = crate::modmee_catalog::cat_for_item(old.hash, old_slot) {
                    if entry_cat == Some(old_cat) {
                        return true;
                    }
                }
                false
            })
            .collect();
        // Protect core body meshes (head, hands, feet, eyes, body skin) from accidental loss,
        // without blocking or rolling back when the game's own engine replaces a same-slot
        // makeup/nail/overlay item on apply.
        let protected: Vec<_> = existing
            .iter()
            .copied()
            .filter(|&old| {
                if old.hash == item.hash || replaced.contains(&old) {
                    return false;
                }
                let (slot, drawable) = wardrobe::part(g, model, old);
                wardrobe::core_slot(slot, drawable)
            })
            .collect();
        for old in &replaced {
            if let Err(e) = outfit.remove(g, old.hash) {
                outfit.release(g);
                return Err(e);
            }
        }
        let prior = existing.iter().find(|i| i.hash == item.hash);
        let edited = if let Some(&prior) = prior {
            same(prior, item) || outfit.set_variant(g, item).is_ok()
        } else {
            add_prepared(g, outfit, item)
        };
        if !edited {
            outfit.release(g);
            if replace && crate::wardrobe_piece::try_wear(g, target, &entry, &done_state) {
                if let Some(source) = source {
                    g.release_model(source);
                }
                return Ok(());
            }
            let reason = if g.item_wardrobe_info(item.hash).exists {
                "this item or style doesn't fit the current character"
            } else {
                "the game couldn't load this item's wardrobe definition"
            };
            return Err(Error::Refused(reason));
        }
        if let Some(dye) = dye {
            if !add_item(g, outfit, dye) {
                outfit.release(g);
                return Err(Error::Refused("the saved hair color isn't available on this model"));
            }
        }
        if !protected.is_empty() && !protected.iter().all(|p| outfit.items(g).iter().any(|w| w.hash == p.hash)) {
            outfit.release(g);
            return Err(Error::Refused("the game would discard a core body layer"));
        }
        let changing_variant = prior.is_some();
        let is_overlay = crate::wardrobe_piece::is_non_readback_overlay(item.hash);
        let applied_outfit_items = outfit.items(g);
        let previous = Outfit::of(g, &me).inspect_err(|_| outfit.release(g))?;
        let previous_items = previous.items(g);
        let done = done_state.clone();
        let (wait, wanted) = waits(&done_state);
        let overlay_polls = Cell::new(0u8);
        let result = outfit.apply_owned_observed(
            g,
            &me,
            Vec::new(),
            wait,
            wanted,
            |g, ped| ped.worn_items(g),
            move |have| {
                let item_ok = if changing_variant {
                    have.iter().any(|&w| {
                        same(w, item)
                            || (w.hash == item.hash
                                && (w.variant == item.variant
                                    || w.variant == 0
                                    || item.variant == 0
                                    || w.variant == openvi_assets::DEFAULT_VARIANT))
                    })
                } else {
                    have.iter().any(|w| w.hash == item.hash)
                };
                let settled_overlay = if is_overlay && !item_ok {
                    // GTA VI visibly applies face makeup/overlay shaders on `PED_APPLY_OUTFIT_REQUEST`
                    // without echoing their item hashes back in `OUTFIT_CAPTURE_PED`. Once the
                    // request has settled a few frames with core body intact, accept it.
                    let n = overlay_polls.get().saturating_add(1);
                    overlay_polls.set(n);
                    n >= 4
                } else {
                    false
                };
                (item_ok || settled_overlay)
                    && protected.iter().all(|p| have.iter().any(|w| w.hash == p.hash))
                    && dye.is_none_or(|dye| includes(have, &[dye]))
                    && replaced.iter().all(|i| have.iter().all(|w| i.hash != w.hash))
            },
            move |g, result| {
                if let Some(source) = source {
                    g.release_model(source);
                }
                match result {
                    Ok(()) => {
                        previous.release(g);
                        let mut tracked = applied_outfit_items;
                        if is_overlay && !tracked.iter().any(|w| w.hash == item.hash) {
                            tracked.push(item);
                        }
                        crate::wardrobe_piece::sync_applied_overlays(target, &tracked);
                        if let Some(dye) = dye.or((entry.slot == wardrobe::HAIR_COLOR_SLOT).then_some(item)) {
                            let _ = g.store().set(wardrobe::HAIR_COLOR_KEY, crate::item_list(&[dye]));
                        }
                        finish(g, &done, if replace { "Equipped" } else { "Layer equipped" });
                    }
                    Err(e) => {
                        if e == DIDNT_CHANGE && done.get().quiet {
                            let mut status = done.get();
                            status.refused = Some(item.hash);
                            done.set(status);
                        }
                        rollback(g, target, previous, previous_items, done, &format!("Couldn't wear {} ({e})", entry.label));
                    }
                }
                Ok(())
            },
        );
        if result.is_err() {
            previous.release(g);
        }
        result
    })();
    if let Err(e) = result {
        if let Some(source) = source {
            g.release_model(source);
        }
        finish(g, &state, &format!("Couldn't wear {label} ({e})"));
    }
}

pub fn remove(g: &Game<'_>, items: Vec<Item>, state: EditState) -> Result<()> {
    let me = g.player()?;
    let target = me.handle()?;
    let outfit = Outfit::of(g, &me)?;
    let have = outfit.items(g);
    let requested_hashes: Vec<u32> = items.iter().map(|i| i.hash).collect();
    let overlay_removed = crate::wardrobe_piece::remove_applied_overlays(target, &requested_hashes);
    let items: Vec<_> = items.into_iter().filter(|&i| have.iter().any(|&w| same(w, i))).collect();
    if items.is_empty() {
        if overlay_removed {
            // Re-applying the captured outfit (without the removed makeup overlay) clears the face shader.
            begin(&state).inspect_err(|_| outfit.release(g))?;
            let done_state = state.clone();
            let (wait, wanted) = waits(&state);
            let polls = Cell::new(0u8);
            let _ = outfit.apply_owned_waiting(
                g,
                &me,
                Vec::new(),
                wait,
                wanted,
                move |_| {
                    let n = polls.get().saturating_add(1);
                    polls.set(n);
                    n >= 3
                },
                move |g, _| {
                    finish(g, &done_state, "Removed");
                    Ok(())
                },
            );
            return Ok(());
        }
        outfit.release(g);
        return Err(Error::Refused("the selected clothing isn't worn"));
    }
    begin(&state).inspect_err(|_| outfit.release(g))?;
    let expected: Vec<_> = have.into_iter().filter(|i| !items.iter().any(|w| w.hash == i.hash)).collect();
    for item in &items {
        let _ = outfit.remove(g, item.hash);
    }
    let edited = outfit.items(g);
    if expected.is_empty() || !includes(&edited, &expected) || edited.iter().any(|p| items.iter().any(|i| i.hash == p.hash)) {
        outfit.release(g);
        strip_and_check(g, target, items, state);
        return Ok(());
    }
    let absent = items.clone();
    let fallback = items.clone();
    let done_state = state.clone();
    let removed = move |have: &[Item]| have.iter().all(|w| absent.iter().all(|i| i.hash != w.hash)) && includes(have, &expected);
    let (wait, wanted) = waits(&state);
    if outfit
        .apply_owned_waiting(g, &me, Vec::new(), wait, wanted, removed, move |g, result| {
            match result {
                Ok(()) => finish(g, &done_state, "Removed"),
                Err(e) if e == zrox::appearance::REPLACED => finish(g, &done_state, "Replaced by a newer try-on"),
                Err(_) => strip_and_check(g, target, fallback, done_state),
            }
            Ok(())
        })
        .is_err()
    {
        strip_and_check(g, target, items, state);
    }
    Ok(())
}

/// Some native parts can only be stripped from the live ped. Recheck one at a time so the
/// game's asynchronous appearance changes cannot cause requests to overwrite each other.
fn strip_and_check(g: &Game<'_>, target: ScriptHandle, items: Vec<Item>, state: EditState) {
    let mut index = 0;
    let mut attempts = 0;
    g.every(100, move |g| {
        if !active(g, target) {
            finish(g, &state, "Removal cancelled because the player changed");
            return Ok(Flow::Stop);
        }
        let me = g.player()?;
        let worn = match me.worn_items(g) {
            Ok(worn) => worn,
            Err(e) => {
                finish(g, &state, &format!("Couldn't check clothing ({e})"));
                return Ok(Flow::Stop);
            }
        };
        while let Some(&item) = items.get(index) {
            let present = worn.iter().any(|&w| same(w, item));
            if present && attempts < 2 {
                let _ = me.take_off(item.hash);
                attempts += 1;
                return Ok(Flow::Continue);
            }
            index += 1;
            attempts = 0;
        }
        let left = items.iter().filter(|&&i| worn.iter().any(|&w| same(w, i))).count();
        if left == 0 {
            finish(g, &state, "Removed");
        } else {
            finish(g, &state, &format!("The game kept {left} piece(s) on this character"));
        }
        Ok(Flow::Stop)
    });
}

pub fn restore(g: &Game<'_>, items: Vec<Item>, state: EditState) -> Result<()> {
    restore_with_donors(g, items, Vec::new(), state)
}

pub fn restore_with_donors(
    g: &Game<'_>,
    items: Vec<Item>,
    extra_donors: Vec<Model>,
    state: EditState,
) -> Result<()> {
    zrox::bbc_mods::clear_naked_guard();
    let me = g.player()?;
    let target = me.handle()?;
    let actor_model = me.model().ok();
    begin(&state)?;
    // Preload donor population wardrobes (NOT plain `request_model`, which omits the NPC's
    // wardrobe archive!) in parallel for any anatomy owners or saved items whose definitions
    // aren't registered in memory yet. Only wait for donors that are actually still streaming;
    // already-ready donors never stall for native-only items that won't enter `item_wardrobe_info`.
    let missing_items: Vec<u32> = items.iter().map(|item| item.hash)
        .filter(|&hash| !g.item_wardrobe_info(hash).exists && has_donor(hash))
        .collect();
    let mut pending_donors = hold_donors_of(g, &items);
    for donor in extra_donors.into_iter().filter(|&src| actor_model != Some(src)).map(Donor::Person) {
        if hold_donor(g, donor) && !donor_ready(donor) && !pending_donors.contains(&donor) {
            pending_donors.push(donor);
        }
    }
    if !pending_donors.is_empty() {
        let wait_items = missing_items;
        let wait_donors = pending_donors;
        let ready_since: Cell<Option<u64>> = Cell::new(None);
        g.when(
            MODEL_WARDROBE_WAIT_MS,
            move |g| {
                if !active(g, target) {
                    return true;
                }
                if !wait_items.is_empty()
                    && wait_items.iter().all(|&h| g.item_wardrobe_info(h).exists)
                    && donors_ready(&wait_donors)
                {
                    return true;
                }
                if donors_ready(&wait_donors) {
                    if wait_items.is_empty() {
                        return true;
                    }
                    let now = g.now_ms();
                    let since = ready_since.get().unwrap_or_else(|| {
                        ready_since.set(Some(now));
                        now
                    });
                    return now.saturating_sub(since) >= DONOR_SETTLE_MS;
                }
                false
            },
            move |g, _| {
                apply_restore(g, target, items, state);
                Ok(())
            },
        );
        return Ok(());
    }
    apply_restore(g, target, items, state);
    Ok(())
}

fn apply_restore(g: &Game<'_>, target: ScriptHandle, items: Vec<Item>, state: EditState) {
    let done_state = state.clone();
    let r = (|| {
        if !active(g, target) {
            return Err(Error::Refused("the player changed while the outfit was loading"));
        }
        let me = g.player()?;
        let body_tags = [crate::npc_body::FEMALE_TAG, crate::npc_body::MALE_TAG];
        // Edit the ped's current outfit in place in a single pass (only removing/adding the diff)
        // so we preserve model-bound body/head items and avoid O(N^2) rebuilds and double adds.
        let (outfit, expected) = zrox::appearance::with_outfit_tags(g, &body_tags, || {
            let current = Outfit::of(g, &me)?;
            let current_items = current.items(g);
            let mut removed_all = true;
            for have in &current_items {
                if !items.iter().any(|want| want.hash == have.hash)
                    && current.remove(g, have.hash).is_err()
                {
                    removed_all = false;
                }
            }
            for &piece in &items {
                match current_items.iter().find(|have| have.hash == piece.hash) {
                    Some(&have) if same(have, piece) => {}
                    Some(_) => {
                        if current.set_variant(g, prepare(g, piece)).is_err() {
                            let _ = add_item(g, current, piece);
                        }
                    }
                    None => {
                        let _ = add_item(g, current, piece);
                    }
                }
            }
            let after = current.items(g);
            if !after.is_empty() && (removed_all || includes(&after, &items)) {
                return Ok((current, after));
            }
            // Rare fallback: an unremovable item on the current outfit blocked the swap, or the
            // resulting outfit was empty — build a clean outfit from scratch and keep the better one.
            let fresh = Outfit::new(g)?;
            for &piece in &items {
                let _ = add_item(g, fresh, piece);
            }
            let fresh_items = fresh.items(g);
            let current_hits = items.iter().filter(|&&want| after.iter().any(|&h| same(h, want))).count();
            let fresh_hits = items.iter().filter(|&&want| fresh_items.iter().any(|&h| same(h, want))).count();
            if fresh_hits > current_hits || after.is_empty() {
                current.release(g);
                if fresh_items.is_empty() {
                    fresh.release(g);
                    return Err(Error::Refused("the look's pieces are no longer loaded"));
                }
                Ok((fresh, fresh_items))
            } else {
                fresh.release(g);
                Ok((current, after))
            }
        })?;
        let verify_expected: Vec<Item> = expected
            .iter()
            .copied()
            .filter(|piece| !crate::wardrobe_piece::is_non_readback_overlay(piece.hash))
            .collect();
        let has_overlays = verify_expected.len() < expected.len();
        let overlay_items = expected.clone();
        let native_missing: Vec<Item> = items
            .iter()
            .copied()
            .filter(|piece| !expected.iter().any(|&have| same(have, *piece)))
            .collect();
        if !native_missing.is_empty() {
            zrox::log!(
                "outfit restore: requested {} items, outfit accepted {}, trying native fallback for {} item(s)",
                items.len(),
                expected.len(),
                native_missing.len()
            );
        }
        let (wait, wanted) = waits(&done_state);
        let wait = Wait { change_ms: wait.change_ms.max(2_500), ..wait };
        let restore_polls = Cell::new(0u8);
        let before = me.worn_items(g).unwrap_or_default();
        let settling: Cell<Option<(usize, u64)>> = Cell::new(None);
        let unchanged: Cell<Option<u64>> = Cell::new(None);
        // `verify_expected` excludes non-readback face overlays (Makeup cat 36), so every checked
        // piece is observable through fast `ped.worn_items(g)` (~0.07 ms).
        g.time("wardrobe.outfit-submit", || outfit.apply_owned_waiting(
            g,
            &me,
            alloc::vec![crate::npc_body::FEMALE_TAG, crate::npc_body::MALE_TAG],
            wait,
            wanted,
            move |have| {
                let n = restore_polls.get().saturating_add(1);
                restore_polls.set(n);
                let on = verify_expected.iter().filter(|&&item| have.iter().any(|&w| same(w, item))).count();
                if on == verify_expected.len() {
                    return !has_overlays || n >= 3;
                }
                // The change is on, but the game doesn't list some of it: that is not waited out.
                let now = zrox::__private::rt::sys::now_ms();
                match settling.get() {
                    // Nothing has changed (yet): perhaps nothing will.
                    _ if includes(have, &before) && includes(&before, have) => {
                        settling.set(None);
                        let since = unchanged.get().unwrap_or(now);
                        unchanged.set(Some(since));
                        return now.saturating_sub(since) >= NO_CHANGE_MS;
                    }
                    Some((was, since)) if was == on => return now.saturating_sub(since) >= UNLISTED_SETTLE_MS,
                    _ => settling.set(Some((on, now))),
                }
                false
            },
            move |g, result| {
                match result {
                    Ok(()) => {
                        crate::wardrobe_piece::sync_applied_overlays(target, &overlay_items);
                        if !native_missing.is_empty() {
                            let finish_state = done_state.clone();
                            crate::wardrobe_piece::equip_native_items(
                                g,
                                target,
                                native_missing,
                                Box::new(move |g| finish(g, &finish_state, "Previous look restored")),
                            );
                        } else {
                            finish(g, &done_state, "Previous look restored");
                        }
                    }
                    Err(zrox::appearance::REPLACED) => finish(g, &done_state, ""),
                    Err(e) => finish(g, &done_state, &format!("Couldn't restore the look ({e})")),
                }
                Ok(())
            },
        ))
    })();
    if let Err(e) = r {
        finish(g, &state, &format!("Couldn't restore the look ({e})"));
    }
}

/// Dresses the character in exactly `items`, with the outfit content tag `tag` on (the body
/// layers of another model's wardrobe need it), as one change.
pub fn dress_tagged(g: &Game<'_>, items: Vec<Item>, tag: u64, label: &'static str, state: EditState) -> Result<()> {
    zrox::bbc_mods::clear_naked_guard();
    let me = g.player()?;
    begin(&state)?;
    let done_state = state.clone();
    let result = (|| {
        let outfit = Outfit::new(g)?;
        if !zrox::appearance::with_outfit_tags(g, &[tag], || items.iter().all(|&item| add_item(g, outfit, item))) {
            outfit.release(g);
            return Err(Error::Refused("a body piece of this model isn't loaded"));
        }
        let keys: Vec<_> = items.iter().map(|&item| ward_item_key(item)).collect();
        outfit.apply_owned_with_tags(g, &me, alloc::vec![tag], move |worn| {
            keys.iter().all(|key| worn.iter().any(|&item| ward_item_key(item) == *key))
        }, move |g, result| {
            match result {
                Ok(()) => finish(g, &done_state, label),
                Err(e) => finish(g, &done_state, &format!("Couldn't change the look ({e})")),
            }
            Ok(())
        })
    })();
    if let Err(e) = result {
        finish(g, &state, &format!("Couldn't change the look ({e})"));
    }
    Ok(())
}

fn rollback(g: &Game<'_>, target: ScriptHandle, previous: Outfit, items: Vec<Item>, state: EditState, message: &str) {
    let Some(ped) = g.ped_from_handle(target) else {
        previous.release(g);
        finish(g, &state, message);
        return;
    };
    if items.is_empty()
        || ped
            .worn_items(g)
            .is_ok_and(|have| includes(&have, &items) && includes(&items, &have))
    {
        previous.release(g);
        finish(g, &state, message);
        return;
    }
    let notice = String::from(message);
    let done = state.clone();
    let r = previous.apply_owned(
        g,
        &ped,
        move |have| includes(have, &items),
        move |g, result| {
            if let Err(e) = result {
                finish(g, &done, &format!("{notice}. The previous look couldn't be restored ({e})"));
            } else {
                finish(g, &done, &notice);
            }
            Ok(())
        },
    );
    if let Err(e) = r {
        finish(g, &state, &format!("{message}. The previous look couldn't be restored ({e})"));
    }
}
