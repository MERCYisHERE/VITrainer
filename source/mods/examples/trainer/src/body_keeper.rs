//! Unified outfit persistence engine for VITrainer (default leads AND Character-Swapped characters).
//!
//! ## How GTA VI applies clothes (and why naive restoration fails)
//! GTA VI keeps its own internal wardrobe state in the Outfit Director (`player_lucia` /
//! `player_jason`: stored appearance `0x3DB5F65A` + active wardrobe slot) completely separate from
//! outfits applied to the live ped via `PED_APPLY_OUTFIT_REQUEST`. Whenever you toggle a hat,
//! glasses, or mask on the Radial ITEMS Wheel, change a shirt in a wardrobe/clothing store, or a
//! mission swaps a garment, GTA VI recomposes a full outfit from its **stale** internal state plus
//! or minus that single change.
//!
//! ## How `BodyKeeper` solves this cleanly
//! We track two authoritative lists:
//! 1. `desired`: the character's true current look (all persistent identity pieces + exact chosen
//!    clothes/accessories — or empty clothing slots for nude/custom outfits).
//! 2. `game_baseline[lead]`: GTA VI's own internal outfit for Lucia/Jason, seeded directly from
//!    GTA VI's Outfit Director (`director_outfit_baseline`) / session boot (`initial_game_outfit`),
//!    and updated ONLY when GTA VI itself dresses the lead.
//!
//! Whenever GTA VI sends a genuine non-trainer dress `G_new` (caught in `outfit_entered` after
//! filtering out VITrainer's own `mark_trainer_request` calls), we compute the exact in-game
//! garment delta:
//!     `added   = garments(G_new) \ garments(game_baseline[lead])`
//!     `removed = garments(game_baseline[lead]) \ garments(G_new)`
//! Stale shorts, shirts, shoes, and stock accessories already in `game_baseline` cancel out
//! completely. Only `added` / `removed` are applied onto `desired` (never touching identity:
//! head, eyes, skin, hair, makeup, brows, lashes, nails, tattoos, body hair, body shapes, or
//! anatomy), and `game_baseline[lead]` advances to `G_new`.

use alloc::string::String;
use alloc::vec::Vec;

use zrox::appearance::Item;
use zrox::{Game, Model};

use crate::outfit_plan::{self, Change, Kind, Meaning, Piece};
use crate::{character_swap, lead_looks, looks, modmee_catalog, openvi_assets, ward_item_key, wardrobe, wardrobe_piece};

const RETRY_MS: u64 = 3_000;
const GUARD_RETRY_MS: u64 = 1_000;
const DRESS_DEBOUNCE_MS: u64 = 50;
const DRESS_RETRY_MS: u64 = 250;
const DRESS_MAX_TRIES: u8 = 6;
const MAX_TRIES: u8 = 3;
const PAUSE_MS: u64 = 15_000;

#[derive(Default)]
pub struct BodyKeeper {
    model: u64,
    /// Active Character-Swapped NPC model hash (`0` when playing as a default lead).
    swapped: u64,
    /// Cached `character_swap::core_body` hashes for `swapped`.
    core_body: Vec<u32>,
    /// Last seen trainer edit revision (`looks::EditState`).
    revision: Option<u32>,
    /// Last seen `wardrobe_piece::native_revision()`.
    native_rev: u32,
    /// Last fast-captured `ped.worn_items(g)` set; avoids expensive `VirtualQuery` polling on idle ticks.
    last_base: Vec<Item>,
    /// True while a `BodyKeeper`-initiated `looks::restore` is in flight.
    restoring: bool,
    /// The user's authoritative current outfit (identity + exact garments/accessories, or nude).
    desired: Vec<Item>,
    /// True once the user has customized their look/clothes via VITrainer or is Character-Swapped.
    customized: bool,
    /// GTA VI's own internal outfit for each lead (`LUCIA=0`, `JASON=1`).
    /// Never polluted by VITrainer edits or Character Swaps.
    game_baseline: [Vec<Item>; 2],
    /// What was worn when the game took the clothes off (the shower), and the game's own outfit
    /// then: put back when it dresses the player again.
    before_bare: Option<(Vec<Item>, Vec<Item>)>,
    /// Where the player opened a wardrobe, how long it has been open (in ticks), and whether it
    /// showed the plugin's own tab, whose pieces go straight onto the player.
    wardrobe_spot: Option<zrox::Vec3>,
    wardrobe_ticks: u32,
    wardrobe_custom: bool,
    /// Until when a change of clothes is what was picked in it.
    picked_until: u64,
    /// When the look was last put back, so that the game is never fought for long.
    put_back: Vec<u64>,
    /// The companions' own outfit requests seen so far, and when the last one came.
    companion: (u32, u64),
    /// Last processed sequence from `zrox::Game::peek_swap_wardrobe_intercept`.
    dress_seq: u64,
    dress_tries: u8,
    dress_wait_until: u64,
    /// Target outfit waiting to be verified on the live ped.
    pending_target: Option<Vec<Item>>,
    pending_verify_tries: u8,
    tries: u8,
    wait_until: u64,
    guard_tries: u8,
    guard_wait_until: u64,
    /// While nothing is being put back, only every fourth check is made.
    rested: u8,
    /// The ped the player is: the game makes a new one of the same lead when a house is left, say.
    ped: Option<zrox::ScriptHandle>,
    /// Until when the game may still be dressing a lead it just made, or the player just became: nothing
    /// it puts on then was picked by the player.
    fresh_until: u64,
    /// The lead's own look while it still has to come back on (a game just loaded, say), and until when
    /// that is tried. Until then nothing they show is taken for the player's choice.
    coming_back: Option<(Vec<Item>, u64)>,
    /// How long until it is tried again, once the first tries are over.
    back_wait: u64,
    /// The menu was open since then: a change may be the player's.
    menu_opened: bool,
    /// The menu is or was just open: the edit revision that stands for no change of the player's in it.
    menu_from: Option<u32>,
    /// Since when what is worn differs from the look last kept for the lead.
    unshared_since: u64,
    /// The lead's own look last told to Character Swap, and whose it is.
    own_told: (usize, Vec<Item>),
}

fn body_key(model: u64) -> String {
    alloc::format!("body.{model:016x}")
}

fn item_part_fallback(g: &Game<'_>, model: Model, item: Item) -> (u32, &'static str) {
    let (slot, drawable) = wardrobe::part(g, model, item);
    if !drawable.is_empty() {
        return (slot, drawable);
    }
    if let Some(w) = openvi_assets::wardrobe_item(Item {
        hash: item.hash,
        variant: openvi_assets::DEFAULT_VARIANT,
    }) {
        return (if slot != 0 { slot } else { w.slot }, w.drawable);
    }
    (slot, drawable)
}

/// True for persistent character identity pieces (head, eyes, teeth, skin, hair, hair color,
/// face/makeup, brows, lashes, nails, tattoos, body hair, body shapes, anatomy) that MUST NOT
/// be reverted or replaced by in-game clothes/accessories/missions.
fn is_identity_item(g: &Game<'_>, model: Model, item: Item) -> bool {
    if character_swap::is_lead_exclusive_head_or_eyes(item.hash)
        || zrox::character_swap::LUCIA_BODY.contains(&item.hash)
        || zrox::character_swap::MANDY_VICKI_BODY.contains(&item.hash)
    {
        return true;
    }
    let (slot, drawable) = item_part_fallback(g, model, item);
    wardrobe::is_identity_slot(slot, drawable)
}

/// True when `item` is a wearable garment or accessory (never an identity/body/hair piece).
fn is_garment(g: &Game<'_>, model: Model, item: Item) -> bool {
    if is_identity_item(g, model, item) {
        return false;
    }
    let (slot, drawable) = item_part_fallback(g, model, item);
    wardrobe::is_clothing(slot, drawable)
        || wardrobe::is_quick_accessory(g, model, item)
        || modmee_catalog::cat_for_item(item.hash, slot)
            .is_some_and(|c| c <= 30)
}

fn identity_of(g: &Game<'_>, model: Model, worn: &[Item]) -> Vec<Item> {
    let mut id: Vec<Item> = worn
        .iter()
        .copied()
        .filter(|&item| is_identity_item(g, model, item))
        .collect();
    id.sort_by_key(|&item| ward_item_key(item));
    id
}

fn body_of(g: &Game<'_>, model: Model, worn: &[Item]) -> Vec<Item> {
    let mut body: Vec<Item> = worn
        .iter()
        .copied()
        .filter(|&item| wardrobe::is_body_setting(wardrobe::part(g, model, item).0))
        .collect();
    body.sort_by_key(|&item| ward_item_key(item));
    body
}

fn garments_of(g: &Game<'_>, model: Model, items: &[Item]) -> Vec<Item> {
    items
        .iter()
        .copied()
        .filter(|&item| is_garment(g, model, item))
        .collect()
}

fn same_sorted(a: &[Item], b: &[Item]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| ward_item_key(*x) == ward_item_key(*y))
}

fn same_set(a: &[Item], b: &[Item]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().all(|&x| b.iter().any(|&y| ward_item_key(x) == ward_item_key(y)))
}

fn same_garment_set(g: &Game<'_>, model: Model, a: &[Item], b: &[Item]) -> bool {
    let ga = garments_of(g, model, a);
    let gb = garments_of(g, model, b);
    same_set(&ga, &gb)
}

/// True if `existing` occupies the exact same slot as `target` (never true for identity pieces,
/// and never uses cross-category `alternatives_mask` so adding a hat/glasses/mask or changing one
/// garment in-game NEVER removes unrelated layered clothing such as bodysuit + jacket).
fn conflicts_with(g: &Game<'_>, model: Model, existing: Item, target: Item) -> bool {
    if is_identity_item(g, model, existing) {
        return false;
    }
    if existing.hash == target.hash {
        return true;
    }
    let target_acc = wardrobe::is_quick_accessory(g, model, target);
    let existing_acc = wardrobe::is_quick_accessory(g, model, existing);
    // Quick accessories (hat / glasses / mask / gloves / bag) ONLY ever replace another quick
    // accessory in the exact same slot/category — never tops, bottoms, bodysuits, or jackets.
    if target_acc != existing_acc {
        return false;
    }
    let (t_slot, _) = item_part_fallback(g, model, target);
    let (e_slot, _) = item_part_fallback(g, model, existing);
    let t_cat = modmee_catalog::cat_for_item(target.hash, t_slot);
    let e_cat = modmee_catalog::cat_for_item(existing.hash, e_slot);
    let stacking = t_cat.is_some_and(modmee_catalog::is_stacking);
    if !stacking && t_slot != 0 && e_slot == t_slot {
        return true;
    }
    if let (Some(tc), Some(ec)) = (t_cat, e_cat) {
        if !stacking && tc == ec {
            return true;
        }
    }
    false
}

/// Body armour and parachutes, which come off like a hat.
fn is_gear(slot: u32, drawable: &str, cat: Option<u8>) -> bool {
    let lower = drawable.to_ascii_lowercase();
    matches!(cat, Some(17..=28))
        || crate::wd_tables::category(slot).is_some_and(|(name, _)| name.starts_with("Armor") || name == "Back Packs" || name == "Bag Straps")
        || ["armor", "armour", "parachute", "chute", "bulletproof"].iter().any(|word| lower.contains(word))
}

/// What `item` is, for [`outfit_plan`].
fn piece(g: &Game<'_>, model: Model, item: Item) -> Piece {
    let (slot, drawable) = item_part_fallback(g, model, item);
    let cat = modmee_catalog::cat_for_item(item.hash, slot);
    let kind = if is_identity_item(g, model, item) {
        if wardrobe::core_slot(slot, drawable) || wardrobe::is_body_setting(slot)
            || character_swap::is_lead_exclusive_head_or_eyes(item.hash)
            || zrox::character_swap::LUCIA_BODY.contains(&item.hash)
        {
            Kind::Body
        } else {
            Kind::Look
        }
    } else if wardrobe::is_quick_accessory(g, model, item) || is_gear(slot, drawable, cat) {
        Kind::Accessory
    } else if is_garment(g, model, item) {
        let name = crate::wd_tables::category(slot).map_or("", |(name, _)| name);
        if matches!(cat, Some(6 | 16)) || matches!(name, "Underwear" | "Socks" | "Towel") { Kind::Under } else { Kind::Clothes }
    } else {
        Kind::Other
    };
    let place = match cat {
        // A body shape is the player's own choice: never filled in from the game's outfit.
        _ if kind == Kind::Body => if wardrobe::is_body_shape(slot) { 0 } else { slot },
        Some(cat) if modmee_catalog::is_stacking(cat) => 0,
        Some(cat) => 0x100 + u32::from(cat),
        None => slot,
    };
    let known = cat.filter(|&cat| cat < 43);
    Piece {
        item,
        kind,
        place,
        category: known.map_or(0, |cat| 1 << cat),
        instead_of: known.map_or(0, modmee_catalog::alternatives_mask),
    }
}

fn pieces(g: &Game<'_>, model: Model, items: &[Item]) -> Vec<Piece> {
    items.iter().map(|&item| piece(g, model, item)).collect()
}

/// The look is put back at most this often in this long.
const PUT_BACK_MOST: usize = 12;
const PUT_BACK_SPAN_MS: u64 = 20_000;
/// How long a wardrobe's or the CLOTHES wheel's outfit may take to go on.
const PICKED_MS: u64 = 3_000;
/// How long the game takes to be done dressing a lead anew.
const FRESH_MS: u64 = 15_000;
/// How long a look that has to come back is tried, and how often.
const COMING_BACK_MS: u64 = 90_000;
const COMING_BACK_EVERY_MS: u64 = 3_000;
/// Farther than this from where it was opened (m), a wardrobe is closed, whatever the plugin says.
const WARDROBE_REACH: f32 = 3.0;

/// Pieces that go on but that the game never lists as worn.
fn never_listed(hash: u32) -> bool {
    crate::reference_data::appearance(hash).is_some()
}

/// Computes the exact garment delta between GTA VI's previous internal outfit `old_game` and its
/// newly composed outfit `new_game`, and applies ONLY that delta onto `desired`.
///
/// - Any stale shirt, shorts, shoes, or accessories that were ALREADY in `old_game` cancel out
///   completely and are NEVER added back onto a nude or custom outfit.
/// - Identity layers (body, head, skin, hair, makeup, nails, tattoos, body hair, morphs) are
///   NEVER touched by in-game outfit changes.
fn apply_game_delta(
    g: &Game<'_>,
    model: Model,
    desired: &[Item],
    old_game: &[Item],
    new_game: &[Item],
) -> (Vec<Item>, usize, usize) {
    let old_g = garments_of(g, model, old_game);
    let new_g = garments_of(g, model, new_game);

    let added: Vec<Item> = new_g
        .iter()
        .copied()
        .filter(|&n| !old_g.iter().any(|&o| ward_item_key(o) == ward_item_key(n)))
        .collect();
    let removed: Vec<Item> = old_g
        .iter()
        .copied()
        .filter(|&o| !new_g.iter().any(|&n| n.hash == o.hash))
        .collect();

    let mut merged = desired.to_vec();

    // 1. Apply intentional removals from GTA VI (e.g. taking off a hat/glasses/mask on the radial
    //    wheel, or selecting "None" for a garment in the safehouse wardrobe).
    for &rem in &removed {
        merged.retain(|&x| x.hash != rem.hash);

        // If `added` already replaces this slot/category, Step 2 handles conflict replacement.
        let replaced_by_added = added.iter().any(|&a| conflicts_with(g, model, rem, a));
        if replaced_by_added {
            continue;
        }

        // Taking off a hat/glasses/mask/gloves/bag on the radial wheel removes whatever item is in
        // that same accessory slot on `desired` (even if that item was equipped from VITrainer).
        let (rem_slot, _) = item_part_fallback(g, model, rem);
        let rem_cat = modmee_catalog::cat_for_item(rem.hash, rem_slot);
        let rem_acc = wardrobe::is_quick_accessory(g, model, rem);
        if rem_acc {
            merged.retain(|&x| {
                if is_identity_item(g, model, x) || !wardrobe::is_quick_accessory(g, model, x) {
                    return true;
                }
                let (x_slot, _) = item_part_fallback(g, model, x);
                let x_cat = modmee_catalog::cat_for_item(x.hash, x_slot);
                let same_cat = rem_cat.is_some()
                    && rem_cat == x_cat
                    && !rem_cat.is_some_and(modmee_catalog::is_stacking);
                let same_slot = rem_slot != 0 && x_slot == rem_slot;
                !(same_cat || same_slot)
            });
        } else if removed.len() <= 2 && added.is_empty() {
            // Small explicit removal of a garment (e.g. removing shirt/pants in safehouse wardrobe).
            merged.retain(|&x| {
                if is_identity_item(g, model, x) {
                    return true;
                }
                let (x_slot, _) = item_part_fallback(g, model, x);
                let x_cat = modmee_catalog::cat_for_item(x.hash, x_slot);
                let same_cat = rem_cat.is_some()
                    && rem_cat == x_cat
                    && !rem_cat.is_some_and(modmee_catalog::is_stacking);
                let same_slot = rem_slot != 0 && x_slot == rem_slot;
                !(same_cat || same_slot)
            });
        }
    }

    // 2. Apply intentional additions from GTA VI (radial wheel hat/glasses/mask, wardrobe/shop
    //    purchase, or mission garment) while removing only conflicting slots in `merged`.
    for &add in &added {
        // Shorts instead of trousers, a dress instead of both: kinds that can't be worn together.
        let new = piece(g, model, add);
        merged.retain(|&x| {
            if conflicts_with(g, model, x, add) {
                return false;
            }
            let old = piece(g, model, x);
            !matches!(old.kind, Kind::Clothes | Kind::Under)
                || !matches!(new.kind, Kind::Clothes | Kind::Under)
                || old.category & new.instead_of == 0
                || new_game.iter().any(|n| n.hash == x.hash)
        });
        if !merged.iter().any(|x| x.hash == add.hash) {
            merged.push(add);
        }
    }

    (merged, added.len(), removed.len())
}

/// Whether the game shows a loading screen or has faded the picture out.
fn screen_hidden() -> bool {
    const LOADING_SCREEN: u64 = 0x6F9A_64F3_8E2B_40A7;
    const FADED_OUT: u64 = 0x20D0_07B8_0AB8_D37F;
    [LOADING_SCREEN, FADED_OUT].into_iter().any(|hash| {
        zrox::core_plugin::call_native_hash(hash, &zrox::__private::rt::command::Args::new()).is_some_and(|r| r.bool())
    })
}

impl BodyKeeper {
    /// Call while the menu is open.
    pub fn menu_open(&mut self, state: &looks::EditState) {
        self.menu_opened = true;
        if self.menu_from.is_none() {
            let status = state.get();
            // A look of ours still going on counts one up by itself.
            self.menu_from = Some(status.revision.wrapping_add(u32::from(status.pending && self.restoring)));
        }
    }

    /// `look` has to come back on, whatever the game shows for now.
    fn bring_back(&mut self, look: &[Item], now: u64) {
        if self.coming_back.is_none() {
            self.coming_back = Some((look.to_vec(), now + COMING_BACK_MS));
            self.back_wait = COMING_BACK_EVERY_MS;
            self.menu_opened = false;
        }
    }

    /// Whether the look may be put back now: not if it already was again and again, as when a
    /// mission insists on its own clothes.
    fn may_put_back(&mut self, now: u64) -> bool {
        self.put_back.retain(|&at| now.saturating_sub(at) < PUT_BACK_SPAN_MS);
        if self.put_back.len() >= PUT_BACK_MOST {
            if self.put_back.len() == PUT_BACK_MOST {
                self.put_back.push(now);
                zrox::log!("outfit keeper: the game insists on its own outfit; leaving it for now");
            }
            return false;
        }
        self.put_back.push(now);
        true
    }

    fn has_intact_body_cached(&self, g: &Game<'_>, actor: Model, items: &[Item]) -> bool {
        if items.is_empty() {
            return false;
        }
        if self.swapped != 0 && !self.core_body.is_empty() {
            let present = self.core_body.iter().filter(|&&h| items.iter().any(|item| item.hash == h)).count();
            return present * 3 >= self.core_body.len() * 2;
        }
        if self.swapped == 0
            && zrox::__private::rt::bbc_compat::bbc_character_swap_ini_on() != Some(true)
        {
            if let Some(lead) = character_swap::lead_of_model(actor) {
                if !self.desired.is_empty()
                    && character_swap::has_lead_head_and_eyes(lead, &self.desired)
                    && !character_swap::has_lead_head_and_eyes(lead, items)
                {
                    return false;
                }
            }
        }
        items.iter().any(|&item| {
            let (slot, drawable) = wardrobe::part(g, actor, item);
            matches!(
                wardrobe::core_region(slot, drawable),
                Some("Heads & faces" | "Upper body skin" | "Lower body skin")
            )
        })
    }

    /// Seeds `self.game_baseline[lead]` from GTA VI's Outfit Director / boot snapshot if empty.
    /// When `prefer_boot` is true (a game dress already happened before baseline was read), prefers
    /// `initial_game_outfit` (guaranteed pre-dress) over the live Outfit Director.
    fn ensure_game_baseline(
        &mut self,
        g: &Game<'_>,
        lead: usize,
        me: &zrox::Ped<'_>,
        fallback: &[Item],
        prefer_boot: bool,
    ) {
        if lead >= 2 || !self.game_baseline[lead].is_empty() {
            return;
        }
        let mut seeded = if prefer_boot {
            let boot = g.initial_game_outfit(lead);
            if !boot.is_empty() { boot } else { g.director_outfit_baseline(lead) }
        } else {
            let dir = g.director_outfit_baseline(lead);
            if !dir.is_empty() { dir } else { g.initial_game_outfit(lead) }
        };
        if seeded.is_empty() && self.swapped == 0 {
            if let Ok(base) = me.base_outfit_items(g) {
                if !base.is_empty() {
                    seeded = base;
                }
            }
        }
        if seeded.is_empty() && self.swapped == 0 && !self.customized && !fallback.is_empty() {
            seeded = fallback.to_vec();
        }
        if !seeded.is_empty() {
            zrox::log!(
                "outfit keeper: seeded {} game baseline ({} items)",
                character_swap::lead_name(lead),
                seeded.len()
            );
            self.game_baseline[lead] = seeded;
        }
    }

    /// Call periodically while the trainer menu is closed.
    pub fn tick(&mut self, g: &Game<'_>, state: &looks::EditState) {
        self.keep_up(g, state);
        self.share(g, state);
    }

    /// Keeps what the player wears as the look of the lead they play, once it is on.
    fn share(&mut self, g: &Game<'_>, state: &looks::EditState) {
        // How long a piece that doesn't go on is waited for.
        const SETTLE_MS: u64 = 4_000;
        if !self.customized || self.desired.is_empty() || self.coming_back.is_some() || self.restoring || self.pending_target.is_some() || self.before_bare.is_some()
            || self.wardrobe_spot.is_some() || state.get().pending || character_swap::is_restoring(g) || g.player_model_changed()
        {
            self.unshared_since = 0;
            return;
        }
        let Some(lead) = character_swap::lead_of_model(Model::from_hash(self.model)) else { return };
        if self.unshared_since == 0 && lead_looks::current(lead, self.swapped).is_some_and(|kept| lead_looks::same_items(&kept, &self.desired)) {
            return;
        }
        let Ok(me) = g.player() else { return };
        if me.model().ok().map(Model::hash) != Some(self.model) || me.handle().ok() != self.ped || !me.ready_to_render().unwrap_or(false) {
            return;
        }
        let Ok(worn) = wardrobe_piece::worn(g, &me) else { return };
        if !self.has_intact_body_cached(g, Model::from_hash(self.model), &worn) {
            return;
        }
        let now = g.now_ms();
        if self.unshared_since == 0 {
            self.unshared_since = now;
        }
        if character_swap::not_on(&worn, &self.desired).is_empty() && character_swap::not_on(&self.desired, &worn).is_empty() {
            lead_looks::remember(g, lead, self.swapped, &self.desired, Some(&me));
        } else if now.saturating_sub(self.unshared_since) >= SETTLE_MS {
            lead_looks::remember(g, lead, self.swapped, &worn, Some(&me));
        } else {
            return;
        }
        self.unshared_since = 0;
    }

    fn keep_up(&mut self, g: &Game<'_>, state: &looks::EditState) {
        let status = state.get();
        if status.pending || character_swap::is_restoring(g) {
            return;
        }
        // Reading the clothes goes through the game's shared script lock, which can hold up its own
        // scripts (see `zrox::controls`).
        self.rested = (self.rested + 1) % 4;
        let Ok(me) = g.player() else { return };
        let dressed = me.model().ok().and_then(character_swap::lead_of_model)
            .is_some_and(|lead| g.swap_wardrobe_intercept_seq(lead) > self.dress_seq);
        if self.rested != 0 && !self.restoring && self.pending_target.is_none() && !dressed {
            return;
        }
        let (Ok(model), Ok(base_worn)) = (me.model(), me.worn_items(g)) else { return };
        if base_worn.is_empty() {
            return;
        }
        let now = g.now_ms();
        if now < self.fresh_until && screen_hidden() {
            // What the game does behind a loading screen isn't the player's doing, however long it takes.
            self.fresh_until = now + FRESH_MS;
            if let Some((_, until)) = self.coming_back.as_mut() {
                *until = now + COMING_BACK_MS;
            }
        }
        let lead_idx = character_swap::lead_of_model(model);
        let active_swap = character_swap::active_swap(g);
        if let Some(lead) = lead_idx.filter(|&lead| {
            active_swap.is_none() && self.swapped == 0 && self.model == model.hash()
                && character_swap::has_lead_head_and_eyes(lead, &self.desired)
        }) {
            if self.own_told.0 != lead || self.own_told.1 != self.desired {
                g.set_swap_own_look(lead, self.desired.iter().map(|item| item.hash).collect());
                self.own_told = (lead, self.desired.clone());
            }
        }
        // A wardrobe shows the clothes one after another on the player: nothing is put back until it
        // closes, then what was picked goes onto the player's own look.
        if zrox::bbc_mods::get_switch("wardrobe.transition") == Some(true) {
            if let Ok(here) = me.position() {
                let spot = *self.wardrobe_spot.get_or_insert(here);
                let (x, y, z) = (here.x - spot.x, here.y - spot.y, here.z - spot.z);
                if x * x + y * y + z * z < WARDROBE_REACH * WARDROBE_REACH {
                    self.wardrobe_ticks += 1;
                    if active_swap.is_some() && zrox::bbc_mods::get_switch("wardrobe.custom_transition") == Some(true) {
                        self.wardrobe_custom = true;
                        self.dress_seq = lead_idx.map_or(0, |lead| g.swap_wardrobe_intercept_seq(lead));
                    }
                    self.pending_target = None;
                    self.pending_verify_tries = 0;
                    self.dress_tries = 0;
                    self.guard_tries = 0;
                    return;
                }
            }
        } else {
            self.wardrobe_spot = None;
        }
        // (A tick or two is the plugin being busy, not a wardrobe.)
        if core::mem::take(&mut self.wardrobe_ticks) > 3 {
            self.picked_until = g.now_ms() + PICKED_MS;
        }
        let companion = zrox::__private::rt::outfit_requests::from_companions();
        if companion != self.companion.0 {
            self.companion = (companion, g.now_ms());
        }
        let clothes = if g.now_ms() < self.picked_until {
            Change::Wardrobe
        } else if self.companion.1 != 0 && g.now_ms().saturating_sub(self.companion.1) < PICKED_MS {
            Change::Wheel
        } else {
            Change::Kept
        };
        let swapped = active_swap.map(|(_, m)| m);
        let swapped_hash = swapped.map_or(0, Model::hash);
        let native_rev = wardrobe_piece::native_revision();
        let ped = me.handle().ok();
        let actor_changed = model.hash() != self.model || swapped_hash != self.swapped || ped != self.ped;
        let rev_changed = self.revision != Some(status.revision) || native_rev != self.native_rev;
        // Pieces the game or another mod changed, with the menu never open, are no choice of the player's.
        let not_theirs = self.coming_back.is_some() && !self.menu_opened && self.revision == Some(status.revision);
        let base_changed = !same_set(&self.last_base, &base_worn);

        if actor_changed {
            if !me.ready_to_render().unwrap_or(true) {
                return;
            }
            self.ped = ped;
            self.fresh_until = g.now_ms() + FRESH_MS;
            self.unshared_since = 0;
            self.model = model.hash();
            self.swapped = swapped_hash;
            self.core_body = active_swap
                .map(|(lead, _)| character_swap::sync_runtime_body(g, lead, &base_worn))
                .unwrap_or_default();
            self.revision = Some(status.revision);
            self.native_rev = native_rev;
            self.last_base = base_worn.clone();
            self.restoring = false;
            self.dress_seq = lead_idx.map_or(0, |l| g.swap_wardrobe_intercept_seq(l));
            self.dress_tries = 0;
            self.dress_wait_until = 0;
            self.pending_target = None;
            self.pending_verify_tries = 0;
            self.tries = 0;
            self.guard_tries = 0;
            self.before_bare = None;
            self.wardrobe_custom = false;
            self.picked_until = 0;
            self.coming_back = None;
            self.menu_opened = false;
            self.menu_from = None;
            let intact_now = self.has_intact_body_cached(g, model, &base_worn);
            self.desired = if intact_now {
                wardrobe_piece::worn_with_base(&me, base_worn.clone())
            } else {
                Vec::new()
            };
            if let Some(lead) = lead_idx {
                self.ensure_game_baseline(g, lead, &me, &self.desired.clone(), false);
                // What the game changed in its own outfit for this lead meanwhile isn't the player's doing.
                let meanwhile = g.game_outfit_of(lead);
                if !meanwhile.is_empty() {
                    self.game_baseline[lead] = meanwhile;
                }
                let differs_from_game = !self.desired.is_empty()
                    && !self.game_baseline[lead].is_empty()
                    && !same_garment_set(g, model, &self.desired, &self.game_baseline[lead]);
                // Hair, makeup or tattoos of the player's own count as much as clothes.
                let own_look = !self.game_baseline[lead].is_empty()
                    && outfit_plan::look_lost(&pieces(g, model, &self.desired), &pieces(g, model, &self.game_baseline[lead]), |_| false);
                self.customized = swapped.is_some() || differs_from_game || own_look;
                // What the player last put on this lead, wherever the game shows something else.
                if let Some(own) = lead_looks::current(lead, swapped_hash) {
                    let shown = wardrobe_piece::worn_with_base(&me, base_worn.clone());
                    self.customized = true;
                    if !character_swap::not_on(&shown, &own).is_empty() || !character_swap::not_on(&own, &shown).is_empty() {
                        zrox::log!("outfit keeper: {} is back in your own look ({} pieces)", character_swap::lead_name(lead), own.len());
                        self.pending_target = Some(own.clone());
                        self.dress_wait_until = g.now_ms();
                        self.bring_back(&own, g.now_ms());
                    }
                    self.desired = own;
                }
            } else {
                self.customized = true;
            }
            return;
        }

        // Seed game_baseline early on the first calm tick if still empty.
        if let Some(lead) = lead_idx {
            if self.game_baseline[lead].is_empty() {
                self.ensure_game_baseline(g, lead, &me, &base_worn, false);
            }
        }

        if let Some((lead, _)) = active_swap {
            if self.core_body.is_empty() && character_swap::ready(g, lead) {
                self.core_body = character_swap::sync_runtime_body(g, lead, &base_worn);
            }
        }

        // 1. Handle intentional trainer edits first so `self.desired` is ALWAYS up to date before
        //    processing any subsequent in-game dress event. Also advance `dress_seq` past any
        //    companion-mod (`vi_body [composer]`) or in-menu intercepts so closing the menu never
        //    replays a stale intercept over what the user just equipped.
        if self.menu_from.take().is_some_and(|from| status.revision != from) {
            // Something was changed in the menu: that is what counts now, not a look still going on.
            self.restoring = false;
        }
        if rev_changed {
            self.revision = Some(status.revision);
            self.native_rev = native_rev;
            self.last_base = base_worn.clone();
            let intact_now = self.has_intact_body_cached(g, model, &base_worn);
            let full = if intact_now {
                wardrobe_piece::worn_with_base(&me, base_worn.clone())
            } else {
                base_worn.clone()
            };
            if core::mem::take(&mut self.restoring) || not_theirs {
                if self.pending_target.is_none() && self.coming_back.is_none() && intact_now {
                    self.desired = full;
                }
                self.guard_tries = 0;
            } else {
                self.coming_back = None;
                self.dress_seq = lead_idx.map_or(0, |l| g.swap_wardrobe_intercept_seq(l));
                self.dress_tries = 0;
                self.pending_target = None;
                self.pending_verify_tries = 0;
                if intact_now {
                    self.desired = full.clone();
                    self.customized = true;
                    self.before_bare = None;
                }
                if swapped.is_none()
                    && character_swap::lead_of_model(model)
                        .is_none_or(|lead| character_swap::is_valid_lead_outfit(g, lead, &base_worn))
                {
                    let body = body_of(g, model, &full);
                    if !body.is_empty() {
                        let _ = g.store().set(&body_key(model.hash()), crate::item_list(&body));
                    }
                }
                self.tries = 0;
                self.guard_tries = 0;
                return;
            }
        }

        if core::mem::take(&mut self.wardrobe_custom) && !self.desired.is_empty()
            && self.has_intact_body_cached(g, model, &base_worn)
        {
            // The clothes chosen in the wardrobe, on the player's own body and look.
            let own = self.desired.iter().copied().filter(|&item| !is_garment(g, model, item));
            let chosen = wardrobe_piece::worn_with_base(&me, base_worn.clone());
            self.desired = own.chain(garments_of(g, model, &chosen)).collect();
            self.before_bare = None;
            self.coming_back = None;
        }

        // 2. Process any genuine GTA VI game dress caught by `outfit_entered` (Radial ITEMS Wheel,
        //    Safehouse Wardrobe, Clothing Store, Mission Outfit, Cutscene).
        let pending_dress = lead_idx.and_then(|l| g.peek_swap_wardrobe_intercept(l, self.dress_seq));
        if let (Some(lead), Some((seq, ts, game_pieces))) = (lead_idx, pending_dress) {
            let now = g.now_ms();
            if now.saturating_sub(ts) < DRESS_DEBOUNCE_MS || now < self.dress_wait_until {
                return;
            }
            let game_items: Vec<Item> = game_pieces
                .into_iter()
                .map(|(hash, variant)| Item {
                    hash,
                    variant: if variant == 0 { openvi_assets::DEFAULT_VARIANT } else { variant },
                })
                .collect();

            if self.desired.is_empty() && self.has_intact_body_cached(g, model, &base_worn) {
                self.desired = wardrobe_piece::worn_with_base(&me, base_worn.clone());
            }
            self.ensure_game_baseline(g, lead, &me, &[], true);

            // Companion mods like `vi_body [composer]` (CBBE skin tier updates) re-compose the
            // active player ped directly via `PED_APPLY_OUTFIT_REQUEST`. They are NOT GTA VI's
            // native Outfit Director (on a swapped character they carry the swapped character's
            // own body, whereas GTA VI always sends Lucia/Jason's body; on any character they
            // leave all garments identical to `self.desired`). Never let them pollute
            // `game_baseline` or strip clothes via `apply_game_delta`.
            // The same clothes with hair, makeup or tattoos missing is a copy the game made of the
            // look, not a companion's: that one is put right below.
            let want = pieces(g, model, &self.desired);
            let seen = pieces(g, model, &game_items);
            let from_companion_composer = !self.desired.is_empty()
                && same_garment_set(g, model, &game_items, &self.desired)
                && !outfit_plan::look_lost(&want, &seen, never_listed);
            if from_companion_composer {
                self.dress_seq = seq;
                self.dress_tries = 0;
                self.last_base = base_worn.clone();
                if self.coming_back.is_none()
                    && self.has_intact_body_cached(g, model, &base_worn)
                    && same_garment_set(g, model, &base_worn, &self.desired)
                {
                    // Accept CBBE skin/body mesh updates cleanly while keeping every garment.
                    self.desired = wardrobe_piece::worn_with_base(&me, base_worn);
                }
                return;
            }

            // If the user has NOT customized anything via VITrainer (default lead in stock game
            // state), simply track the new game outfit as both `game_baseline` and `desired`.
            if !self.customized || self.desired.is_empty() {
                self.game_baseline[lead] = game_items;
                if self.has_intact_body_cached(g, model, &base_worn) {
                    self.desired = wardrobe_piece::worn_with_base(&me, base_worn.clone());
                }
                self.dress_seq = seq;
                self.dress_tries = 0;
                self.last_base = base_worn;
                return;
            }

            // What the game meant by it, applied to the player's own look.
            let old_baseline = self.game_baseline[lead].clone();
            let base = pieces(g, model, &old_baseline);
            let meant = outfit_plan::meaning(&want, &base, &seen, self.before_bare.is_some());
            let anew = now < self.fresh_until && clothes == Change::Kept && !g.wheel_lately();
            let merged = match meant {
                Meaning::Toggled | Meaning::GameOutfit if anew => self.desired.clone(),
                Meaning::Toggled => outfit_plan::toggled(&want, &seen, clothes),
                Meaning::Undressed => {
                    self.before_bare = Some((self.desired.clone(), old_baseline.clone()));
                    outfit_plan::undressed(&want, &seen, self.swapped == 0)
                }
                Meaning::Dressed => {
                    let (before, baseline) = self.before_bare.take().unwrap_or_default();
                    let was = pieces(g, model, &before);
                    // The outfit from before, unless the game has put another one on since.
                    if baseline.is_empty()
                        || outfit_plan::meaning(&was, &pieces(g, model, &baseline), &seen, false) == Meaning::Toggled
                    {
                        before
                    } else {
                        apply_game_delta(g, model, &before, &baseline, &game_items).0
                    }
                }
                Meaning::GameOutfit => apply_game_delta(g, model, &self.desired, &old_baseline, &game_items).0,
            };

            let intact_now = self.has_intact_body_cached(g, model, &base_worn);
            let full_now = if intact_now {
                wardrobe_piece::worn_with_base(&me, base_worn.clone())
            } else {
                base_worn.clone()
            };
            let live_matches = intact_now && same_set(&full_now, &merged);

            // Without "Independent Hats, Masks & Vests", the other lead does the same with their gear.
            if meant == Meaning::Toggled && clothes != Change::Wardrobe && !g.own_gear() {
                let gear = |all: &[Piece], but: &[Piece]| -> Vec<u32> {
                    all.iter().filter(|p| p.kind == Kind::Accessory && p.place != 0 && !but.iter().any(|q| q.place == p.place)).map(|p| p.place).collect()
                };
                let after = pieces(g, model, &merged);
                let (off, on) = (gear(&want, &after), gear(&after, &want));
                if !off.is_empty() || !on.is_empty() {
                    lead_looks::mirror(g, lead, &off, &on, |model, items| pieces(g, model, items));
                }
            }

            // Only an outfit of the game's own tells what it takes the lead to wear.
            if meant == Meaning::GameOutfit || (meant == Meaning::Dressed && self.swapped == 0 && !game_items.is_empty()
                && same_garment_set(g, model, &game_items, &old_baseline))
            {
                self.game_baseline[lead] = game_items;
            }
            self.desired = merged.clone();
            self.last_base = base_worn;
            if self.coming_back.as_ref().is_some_and(|(own, _)| !same_set(own, &merged)) {
                self.coming_back = None;
            } else if anew && !live_matches {
                self.bring_back(&merged, now);
            }

            if live_matches {
                self.dress_seq = seq;
                self.dress_tries = 0;
                self.pending_target = None;
                return;
            }

            if !self.may_put_back(now) {
                self.dress_seq = seq;
                self.dress_tries = 0;
                return;
            }
            looks::quietly(state);
            let put_on = if meant == Meaning::Undressed {
                // Nothing on: the body under the clothes has to be whole.
                let body = swapped.unwrap_or(model);
                crate::npc_clothes::restore_with_anatomy(g, &me, body, merged.clone(), state.clone())
            } else {
                looks::restore(g, merged.clone(), state.clone())
            };
            match put_on {
                Ok(()) => {
                    self.restoring = true;
                    self.pending_target = Some(merged);
                    self.pending_verify_tries = 0;
                    self.dress_seq = seq;
                    self.dress_tries = 0;
                    self.dress_wait_until = now + DRESS_RETRY_MS;
                    zrox::log!(
                        "outfit keeper: the game dressed you ({meant:?}, {} pieces): your own look with {} pieces goes on (seq {seq})",
                        seen.len(),
                        self.desired.len()
                    );
                }
                Err(error) => {
                    self.dress_tries += 1;
                    if self.dress_tries >= DRESS_MAX_TRIES {
                        zrox::log!(
                            "outfit keeper: giving up on seq {} after {} tries ({error})",
                            seq,
                            self.dress_tries
                        );
                        self.dress_seq = seq;
                        self.dress_tries = 0;
                    } else {
                        self.dress_wait_until = now + DRESS_RETRY_MS;
                    }
                }
            }
            return;
        }

        // The player's own look isn't on yet: it is asked for again, now and then.
        if self.pending_target.is_none() {
            if let Some((own, until)) = self.coming_back.clone() {
                let now = g.now_ms();
                if now < self.dress_wait_until {
                    return;
                }
                if now >= until {
                    let shown = wardrobe_piece::worn_with_base(&me, base_worn.clone());
                    character_swap::note_missing("your own look", &character_swap::not_on(&shown, &own), own.len());
                    self.coming_back = None;
                    self.last_base = base_worn;
                    return;
                }
                self.pending_target = Some(own);
                self.pending_verify_tries = DRESS_MAX_TRIES - 1;
            }
        }

        // 3. Verify any recently applied delta target stuck on the live ped (in-game menus can
        //    transiently refuse `PED_APPLY_OUTFIT_REQUEST` until settled).
        if let Some(target) = self.pending_target.clone() {
            let now = g.now_ms();
            let intact_now = self.has_intact_body_cached(g, model, &base_worn);
            let full_now = if intact_now {
                wardrobe_piece::worn_with_base(&me, base_worn.clone())
            } else {
                base_worn.clone()
            };
            let target_garments: Vec<Item> = target
                .iter()
                .copied()
                .filter(|&item| is_garment(g, model, item) && crate::reference_data::appearance(item.hash).is_none())
                .collect();
            let matched = target_garments
                .iter()
                .filter(|item| full_now.iter().any(|w| w.hash == item.hash))
                .count();
            let extra_unwanted = full_now
                .iter()
                .filter(|&&w| is_garment(g, model, w) && !target.iter().any(|t| t.hash == w.hash))
                .count();
            let target_id = identity_of(g, model, &target);
            let current_id = identity_of(g, model, &full_now);
            let id_ok = target_id.iter().all(|ti| {
                crate::reference_data::appearance(ti.hash).is_some()
                    || current_id.iter().any(|ci| ward_item_key(*ci) == ward_item_key(*ti))
            });
            // A look that comes back has to be on to the last piece and colour (some the game never
            // lists: those are not waited for).
            let back = self.coming_back.is_some();
            if intact_now
                && id_ok
                && extra_unwanted == 0
                && (target_garments.is_empty() || matched == target_garments.len())
                && (!back || self.pending_verify_tries >= 2 || character_swap::not_on(&full_now, &target).is_empty())
            {
                if back {
                    self.coming_back = None;
                    self.desired = target;
                    zrox::log!("outfit keeper: your own look is back on ({} pieces)", self.desired.len());
                } else {
                    self.desired = full_now;
                }
                self.pending_target = None;
                self.pending_verify_tries = 0;
            } else if now >= self.dress_wait_until {
                if self.pending_verify_tries >= DRESS_MAX_TRIES {
                    self.pending_target = None;
                    self.pending_verify_tries = 0;
                    if back {
                        self.dress_wait_until = now + self.back_wait;
                        self.back_wait *= 2;
                        return;
                    }
                } else {
                    self.pending_verify_tries += 1;
                    self.dress_wait_until = now + DRESS_RETRY_MS;
                    looks::quietly(state);
                    if looks::restore(g, target, state.clone()).is_ok() {
                        self.restoring = true;
                        zrox::log!(
                            "outfit keeper: re-applying target look ({}/{} matched, {} unwanted, try {})",
                            matched,
                            target_garments.len(),
                            extra_unwanted,
                            self.pending_verify_tries
                        );
                    }
                    return;
                }
            } else {
                return;
            }
        }

        // Fast path: nothing changed on the ped or in trainer edits since the last tick.
        if !base_changed && self.tries == 0 && self.guard_tries == 0 {
            return;
        }

        self.last_base = base_worn.clone();
        let intact_now = self.has_intact_body_cached(g, model, &base_worn);

        if self.desired.is_empty() {
            if intact_now {
                self.desired = wardrobe_piece::worn_with_base(&me, base_worn.clone());
            }
            return;
        }

        // 4. Fallback drift guard (handles unhooked game paths such as `PED_STRIP_ITEM` hat knockoff
        //    or native scripts modifying the ped outside `outfit_entered`).
        if base_changed || self.guard_tries > 0 {
            let full_now = if intact_now {
                wardrobe_piece::worn_with_base(&me, base_worn.clone())
            } else {
                base_worn.clone()
            };

            // If nothing meaningfully drifted (same set), we're clean.
            if intact_now && same_set(&self.desired, &full_now) {
                self.guard_tries = 0;
                return;
            }

            // If the player hasn't customized via VITrainer and body is intact, follow the game.
            if !self.customized && intact_now {
                self.desired = full_now.clone();
                if let Some(lead) = lead_idx {
                    self.game_baseline[lead] = full_now;
                }
                self.guard_tries = 0;
                return;
            }

            // What the player meant by it (a hat knocked off, a parachute dropped), on their own
            // look; nothing to do if that is what they have.
            let anew = g.now_ms() < self.fresh_until && clothes == Change::Kept && !g.wheel_lately();
            let target = if intact_now && !anew {
                outfit_plan::toggled(&pieces(g, model, &self.desired), &pieces(g, model, &full_now), clothes)
            } else {
                self.desired.clone()
            };
            if intact_now && same_set(&target, &full_now) {
                self.desired = full_now;
                self.guard_tries = 0;
                return;
            }

            let now = g.now_ms();
            if now < self.guard_wait_until {
                return;
            }
            if self.guard_tries >= MAX_TRIES {
                self.guard_tries = 0;
                self.guard_wait_until = now + PAUSE_MS;
                return;
            }

            if !self.may_put_back(now) {
                self.guard_wait_until = now + PAUSE_MS;
                return;
            }
            looks::quietly(state);
            match looks::restore(g, target.clone(), state.clone()) {
                Ok(()) => {
                    self.restoring = true;
                    self.guard_tries += 1;
                    self.desired = target.clone();
                    if anew {
                        self.bring_back(&target, now);
                    }
                    self.pending_target = Some(target);
                    self.pending_verify_tries = 0;
                    self.dress_wait_until = now + DRESS_RETRY_MS;
                    zrox::log!(
                        "outfit keeper: repaired drifted outfit (intact={}, try {})",
                        intact_now,
                        self.guard_tries
                    );
                }
                Err(error) => {
                    self.guard_tries += 1;
                    zrox::log!("outfit keeper: couldn't repair outfit ({error})");
                }
            }
            self.guard_wait_until = now + GUARD_RETRY_MS;
            return;
        }

        // 5. Default lead body-shape persistence across restarts when `desired` wasn't customized yet.
        if swapped.is_some()
            || character_swap::lead_of_model(model)
                .is_some_and(|lead| !character_swap::is_valid_lead_outfit(g, lead, &base_worn))
        {
            return;
        }
        let body = body_of(g, model, &base_worn);
        let mut saved = g
            .store()
            .get(&body_key(model.hash()))
            .map(|list| crate::parse_item_list(&list))
            .unwrap_or_default();
        saved.sort_by_key(|&item| ward_item_key(item));
        if saved.is_empty() || same_sorted(&saved, &body) {
            self.tries = 0;
            return;
        }
        let now = g.now_ms();
        if now < self.wait_until {
            return;
        }
        if self.tries >= MAX_TRIES {
            self.tries = 0;
            self.wait_until = now + PAUSE_MS;
            return;
        }
        let worn = wardrobe_piece::worn_with_base(&me, base_worn);
        let mut look: Vec<Item> = worn
            .iter()
            .copied()
            .filter(|&item| !wardrobe::is_body_setting(wardrobe::part(g, model, item).0))
            .collect();
        look.extend(saved.iter().copied());
        looks::quietly(state);
        match looks::restore(g, look, state.clone()) {
            Ok(()) => {
                self.restoring = true;
                self.tries += 1;
                zrox::log!("body: restored saved body settings (try {})", self.tries);
            }
            Err(error) => {
                self.tries += 1;
                zrox::log!("body: couldn't put your body settings back ({error})");
            }
        }
        self.wait_until = now + RETRY_MS;
    }
}
