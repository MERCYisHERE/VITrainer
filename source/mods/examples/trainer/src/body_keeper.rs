//! Keeps the body and intact outfit you set on a character (both default leads and Character-Swapped
//! characters):
//! 1. When the game's ITEMS tab (putting on/off a mask, hat, glasses, etc.) strips a swapped
//!    character's body meshes, hair, nails, or custom outfit pieces (causing floating clothes),
//!    merges the newly toggled accessory onto the last intact outfit and restores it immediately.
//! 2. When the game's clothing stores or wardrobe reset body shapes / anatomy on a default lead,
//!    puts the saved body settings back over the new clothes.

use alloc::string::String;
use alloc::vec::Vec;

use zrox::appearance::Item;
use zrox::{Game, Model};

use crate::{character_swap, looks, ward_item_key, wardrobe, wardrobe_piece};

/// Wait this long between putting the body back; after this many tries in a row, wait longer
/// (a store or changing room may keep dressing the character while you're in it).
const RETRY_MS: u64 = 3_000;
const GUARD_RETRY_MS: u64 = 1_200;
const WARDROBE_DEBOUNCE_MS: u64 = 120;
const WARDROBE_RETRY_MS: u64 = 250;
const WARDROBE_MAX_TRIES: u8 = 6;
const MAX_TRIES: u8 = 3;
const PAUSE_MS: u64 = 15_000;

#[derive(Default)]
pub struct BodyKeeper {
    model: u64,
    /// Active Character-Swapped NPC model hash (`0` when playing as a default lead).
    swapped: u64,
    /// Cached `character_swap::core_body` hashes for `swapped` so we don't scan archive looks every tick.
    core_body: Vec<u32>,
    /// The trainer's edit revision last seen.
    revision: Option<u32>,
    /// Last seen `wardrobe_piece::native_revision()`.
    native_rev: u32,
    /// Last fast-captured `ped.worn_items(g)` set; avoids expensive `vitrainer_core_wardrobe_worn`
    /// (`VirtualQuery`) polling when nothing on the ped changed.
    last_base: Vec<Item>,
    /// A change of ours that puts the body/outfit back is under way (its result isn't saved as a new user edit).
    restoring: bool,
    /// Last observed complete outfit with intact body meshes for `(model, swapped)`.
    intact_look: Vec<Item>,
    /// Last applied sequence from `zrox::Game::peek_swap_wardrobe_intercept`.
    wardrobe_seq: u64,
    wardrobe_tries: u8,
    wardrobe_wait_until: u64,
    /// Target outfit from the wardrobe bridge waiting to be verified on the ped (retries if the
    /// in-game wardrobe transiently rejected `SET_PED_OUTFIT` while the menu was open).
    wardrobe_target: Option<Vec<Item>>,
    wardrobe_verify_tries: u8,
    tries: u8,
    wait_until: u64,
    guard_tries: u8,
    guard_wait_until: u64,
}

fn key(model: u64) -> String {
    alloc::format!("body.{model:016x}")
}

/// The body settings among `worn`, sorted.
fn body_of(g: &Game<'_>, model: Model, worn: &[Item]) -> Vec<Item> {
    let mut body: Vec<Item> = worn
        .iter()
        .copied()
        .filter(|&item| wardrobe::is_body_setting(wardrobe::part(g, model, item).0))
        .collect();
    body.sort_by_key(|&item| ward_item_key(item));
    body
}

fn same(a: &[Item], b: &[Item]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| ward_item_key(*x) == ward_item_key(*y))
}

fn same_set(a: &[Item], b: &[Item]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().all(|&x| b.iter().any(|&y| ward_item_key(x) == ward_item_key(y)))
}

fn item_part_fallback(g: &Game<'_>, model: Model, item: Item) -> (u32, &'static str) {
    let (slot, drawable) = wardrobe::part(g, model, item);
    if !drawable.is_empty() {
        return (slot, drawable);
    }
    if let Some(w) = crate::openvi_assets::wardrobe_item(Item {
        hash: item.hash,
        variant: crate::openvi_assets::DEFAULT_VARIANT,
    }) {
        return (if slot != 0 { slot } else { w.slot }, w.drawable);
    }
    (slot, drawable)
}

/// True when `item` is a wearable garment or accessory from an in-game wardrobe/clothing store
/// (tops, bottoms, dresses, outfits, shoes, hats, eyewear, masks, gloves, bags, jewelry) and NEVER
/// a character's body mesh, head, eyes, skin, hair, brows, lashes, nails, morph, or body setting.
fn is_wardrobe_garment(g: &Game<'_>, model: Model, item: Item) -> bool {
    if character_swap::is_lead_exclusive_head_or_eyes(item.hash)
        || zrox::character_swap::LUCIA_BODY.contains(&item.hash)
        || zrox::character_swap::MANDY_VICKI_BODY.contains(&item.hash)
    {
        return false;
    }
    let (slot, drawable) = item_part_fallback(g, model, item);
    if wardrobe::core_slot(slot, drawable)
        || wardrobe::is_body_setting(slot)
        || slot == wardrobe::HAIR_STYLE_SLOT
        || slot == wardrobe::HAIR_COLOR_SLOT
        || drawable.starts_with("head_")
        || drawable.starts_with("hand_")
        || drawable.starts_with("feet_")
        || drawable.starts_with("fingernails")
        || drawable.starts_with("brows")
        || drawable.starts_with("lashes")
        || drawable.starts_with("hair")
    {
        return false;
    }
    wardrobe::is_clothing(slot, drawable) || wardrobe::is_quick_accessory(g, model, item)
}

/// Keeps the active character's entire non-clothing identity (head, eyes, skin, hair, brows, lashes,
/// makeup, nails, tattoos, body hair, body shapes, anatomy) from `intact`, and applies all clothing
/// and accessories from an in-game wardrobe/store outfit `wardrobe_items`.
fn apply_wardrobe_clothes(g: &Game<'_>, model: Model, intact: &[Item], wardrobe_items: &[Item]) -> (Vec<Item>, usize) {
    let mut merged: Vec<Item> = intact
        .iter()
        .copied()
        .filter(|&item| !is_wardrobe_garment(g, model, item))
        .collect();
    let mut added_count = 0usize;
    for &item in wardrobe_items {
        if !is_wardrobe_garment(g, model, item) {
            continue;
        }
        if !merged.iter().any(|existing| existing.hash == item.hash) {
            merged.push(item);
            added_count += 1;
        }
    }
    (merged, added_count)
}

/// Builds a repaired outfit from `intact` by preserving the user's intentional ITEMS-tab accessory
/// toggle (or newly equipped clothing item from an in-game wardrobe/store) while restoring all
/// stripped body meshes, hair, nails, anatomy, and saved clothes.
fn merge_item_toggle(g: &Game<'_>, model: Model, intact: &[Item], worn: &[Item]) -> Vec<Item> {
    let added: Vec<Item> = worn
        .iter()
        .copied()
        .filter(|&w| !intact.iter().any(|&old| old.hash == w.hash))
        .collect();
    let removed: Vec<Item> = intact
        .iter()
        .copied()
        .filter(|&old| !worn.iter().any(|&w| w.hash == old.hash))
        .collect();

    let mut merged = intact.to_vec();

    // Remove accessories the user intentionally took off via the ITEMS tab (never core body or hair).
    for &rem in &removed {
        if wardrobe::is_quick_accessory(g, model, rem) {
            merged.retain(|item| item.hash != rem.hash);
        }
    }

    // Count newly added clothing garments; if only 1-3 garments were added (e.g. equipping an item
    // in an in-game wardrobe/store that stripped the swapped body), keep them too.
    let added_clothes: Vec<Item> = added
        .iter()
        .copied()
        .filter(|&add| {
            let (slot, drawable) = wardrobe::part(g, model, add);
            wardrobe::is_clothing(slot, drawable) && !wardrobe::is_quick_accessory(g, model, add)
        })
        .collect();
    let keep_clothes = !added_clothes.is_empty() && added_clothes.len() <= 3;

    // Apply accessories (and small wardrobe/store clothing changes) the user intentionally put on.
    for &add in &added {
        let is_acc = wardrobe::is_quick_accessory(g, model, add);
        let is_cloth = keep_clothes && added_clothes.iter().any(|c| c.hash == add.hash);
        if !is_acc && !is_cloth {
            continue;
        }
        let (add_slot, _) = wardrobe::part(g, model, add);
        if add_slot != 0 {
            merged.retain(|&existing| {
                if existing.hash == add.hash {
                    return false;
                }
                let (slot, drawable) = wardrobe::part(g, model, existing);
                !(slot == add_slot
                    && !wardrobe::core_slot(slot, drawable)
                    && slot != wardrobe::HAIR_STYLE_SLOT
                    && slot != wardrobe::HAIR_COLOR_SLOT)
            });
        }
        if !merged.iter().any(|item| item.hash == add.hash) {
            merged.push(add);
        }
    }

    merged
}

impl BodyKeeper {
    fn has_intact_body_cached(&self, g: &Game<'_>, actor: Model, items: &[Item]) -> bool {
        if items.is_empty() {
            return false;
        }
        if self.swapped != 0 && !self.core_body.is_empty() {
            let present = self.core_body.iter().filter(|&&h| items.iter().any(|item| item.hash == h)).count();
            return present * 3 >= self.core_body.len() * 2;
        }
        // When playing as a default lead (Lucia/Jason) whose last intact look had their true
        // head & eyes (and BBC Character Swap is not active), catch any in-game wardrobe/store
        // revert back into a stale startup-swapped NPC body.
        if self.swapped == 0
            && zrox::__private::rt::bbc_compat::bbc_character_swap_ini_on() != Some(true)
        {
            if let Some(lead) = character_swap::lead_of_model(actor) {
                if !self.intact_look.is_empty()
                    && character_swap::has_lead_head_and_eyes(lead, &self.intact_look)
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

    /// Call periodically while the trainer menu is closed.
    pub fn tick(&mut self, g: &Game<'_>, state: &looks::EditState) {
        let status = state.get();
        if status.pending || character_swap::is_restoring() {
            return;
        }
        let Ok(me) = g.player() else { return };
        let (Ok(model), Ok(base_worn)) = (me.model(), me.worn_items(g)) else { return };
        if base_worn.is_empty() {
            return;
        }
        let lead_idx = character_swap::lead_of_model(model);
        let active_swap = character_swap::active_swap(g);
        if active_swap.is_some() && zrox::bbc_mods::get_switch("wardrobe.custom_transition") == Some(true) {
            // Custom wardrobe owns the preview and exit transaction. Discard the native
            // borrowed-item request, which otherwise gets replayed after a confirmed preset.
            self.wardrobe_seq = lead_idx.map_or(0, |lead| g.swap_wardrobe_intercept_seq(lead));
            self.wardrobe_target = None;
            self.wardrobe_verify_tries = 0;
            self.wardrobe_tries = 0;
            return;
        }
        let swapped = active_swap.map(|(_, m)| m);
        let swapped_hash = swapped.map_or(0, Model::hash);
        let native_rev = wardrobe_piece::native_revision();
        let actor_changed = model.hash() != self.model || swapped_hash != self.swapped;
        let rev_changed = self.revision != Some(status.revision) || native_rev != self.native_rev;
        let base_changed = !same_set(&self.last_base, &base_worn);

        if actor_changed {
            self.model = model.hash();
            self.swapped = swapped_hash;
            self.core_body = active_swap
                .map(|(lead, _)| character_swap::sync_runtime_body(g, lead, &base_worn))
                .unwrap_or_default();
            self.revision = Some(status.revision);
            self.native_rev = native_rev;
            self.last_base = base_worn.clone();
            self.restoring = false;
            self.wardrobe_seq = lead_idx.map_or(0, |l| g.swap_wardrobe_intercept_seq(l));
            self.wardrobe_tries = 0;
            self.wardrobe_wait_until = 0;
            self.wardrobe_target = None;
            self.wardrobe_verify_tries = 0;
            self.tries = 0;
            self.guard_tries = 0;
            let intact_now = self.has_intact_body_cached(g, model, &base_worn);
            self.intact_look = if intact_now {
                wardrobe_piece::worn_with_base(&me, base_worn)
            } else {
                Vec::new()
            };
            return;
        }

        // For non-indexed ambient NPCs, populate `core_body` (and push to the Character Swap hook
        // engine) as soon as the NPC's look finishes loading.
        if let Some((lead, _)) = active_swap {
            if self.core_body.is_empty() && character_swap::ready(g, lead) {
                self.core_body = character_swap::sync_runtime_body(g, lead, &base_worn);
            }
        }

        // Handle any in-game wardrobe/store composed outfit intercepted by `outfit_entered`
        // (happens when GTA VI's internal wardrobe base holds Lucia or a startup-swapped NPC
        // instead of the currently active character). Check this BEFORE updating `intact_look` so
        // the fallback default-look dress never overwrites the user's hair/body/morphs.
        let pending_wardrobe = lead_idx.and_then(|l| g.peek_swap_wardrobe_intercept(l, self.wardrobe_seq));
        if let Some((seq, ts, pieces)) = pending_wardrobe {
            let now = g.now_ms();
            if now.saturating_sub(ts) < WARDROBE_DEBOUNCE_MS || now < self.wardrobe_wait_until {
                return;
            }
            if self.intact_look.is_empty() && self.has_intact_body_cached(g, model, &base_worn) {
                self.intact_look = wardrobe_piece::worn_with_base(&me, base_worn.clone());
            }
            if self.intact_look.is_empty() {
                self.wardrobe_seq = seq;
                self.wardrobe_tries = 0;
                return;
            }
            let wardrobe_items: Vec<Item> = pieces
                .into_iter()
                .map(|(hash, variant)| Item {
                    hash,
                    variant: if variant == 0 { crate::openvi_assets::DEFAULT_VARIANT } else { variant },
                })
                .collect();
            let (merged, garment_count) = apply_wardrobe_clothes(g, model, &self.intact_look, &wardrobe_items);
            if garment_count == 0 || merged.is_empty() {
                self.wardrobe_seq = seq;
                self.wardrobe_tries = 0;
                return;
            }
            looks::quietly(state);
            match looks::restore(g, merged.clone(), state.clone()) {
                Ok(()) => {
                    self.restoring = true;
                    self.intact_look = merged.clone();
                    self.wardrobe_target = Some(merged);
                    self.wardrobe_verify_tries = 0;
                    self.wardrobe_seq = seq;
                    self.wardrobe_tries = 0;
                    self.wardrobe_wait_until = now + WARDROBE_RETRY_MS;
                    self.last_base = base_worn;
                    zrox::log!(
                        "wardrobe bridge: applied {} wardrobe garment(s) onto active character (seq {})",
                        garment_count,
                        seq
                    );
                }
                Err(error) => {
                    self.wardrobe_tries += 1;
                    if self.wardrobe_tries >= WARDROBE_MAX_TRIES {
                        zrox::log!("wardrobe bridge: giving up on seq {} after {} tries ({error})", seq, self.wardrobe_tries);
                        self.wardrobe_seq = seq;
                        self.wardrobe_tries = 0;
                    } else {
                        self.wardrobe_wait_until = now + WARDROBE_RETRY_MS;
                    }
                }
            }
            return;
        }

        // Verify any recently applied wardrobe bridge target actually stuck on the ped (in-game
        // wardrobe menus can transiently refuse `SET_PED_OUTFIT` until closed or settled).
        if let Some(target) = self.wardrobe_target.clone() {
            let now = g.now_ms();
            let target_garments: Vec<Item> = target
                .iter()
                .copied()
                .filter(|&item| is_wardrobe_garment(g, model, item) && crate::reference_data::appearance(item.hash).is_none())
                .collect();
            let matched = target_garments
                .iter()
                .filter(|item| base_worn.iter().any(|w| w.hash == item.hash))
                .count();
            let intact_now = self.has_intact_body_cached(g, model, &base_worn);
            if intact_now && (target_garments.is_empty() || matched * 5 >= target_garments.len() * 4) {
                self.wardrobe_target = None;
                self.wardrobe_verify_tries = 0;
            } else if now >= self.wardrobe_wait_until {
                if self.wardrobe_verify_tries >= WARDROBE_MAX_TRIES {
                    self.wardrobe_target = None;
                    self.wardrobe_verify_tries = 0;
                } else {
                    self.wardrobe_verify_tries += 1;
                    self.wardrobe_wait_until = now + WARDROBE_RETRY_MS;
                    looks::quietly(state);
                    if looks::restore(g, target, state.clone()).is_ok() {
                        self.restoring = true;
                        zrox::log!(
                            "wardrobe bridge: re-applying selected wardrobe clothes ({}/{} matched, try {})",
                            matched,
                            target_garments.len(),
                            self.wardrobe_verify_tries
                        );
                    }
                    return;
                }
            } else {
                return;
            }
        }

        // Fast path: nothing on the ped or in trainer edits changed since the last tick.
        // Avoids calling `vitrainer_core_wardrobe_worn` (dozens of `VirtualQuery` syscalls).
        if !rev_changed && !base_changed && self.tries == 0 && self.guard_tries == 0 {
            return;
        }

        self.last_base = base_worn.clone();
        let intact_now = self.has_intact_body_cached(g, model, &base_worn);

        if rev_changed {
            self.revision = Some(status.revision);
            self.native_rev = native_rev;
            let full = if intact_now {
                wardrobe_piece::worn_with_base(&me, base_worn.clone())
            } else {
                base_worn.clone()
            };
            if core::mem::take(&mut self.restoring) {
                if intact_now {
                    self.intact_look = full;
                    self.guard_tries = 0;
                }
            } else {
                // Intentional edit from the trainer (Saved Outfit, Wardrobe, Hair, Body, etc.).
                self.wardrobe_target = None;
                self.wardrobe_verify_tries = 0;
                if intact_now {
                    self.intact_look = full.clone();
                }
                if swapped.is_none()
                    && character_swap::lead_of_model(model)
                        .is_none_or(|lead| character_swap::is_valid_lead_outfit(g, lead, &base_worn))
                {
                    let body = body_of(g, model, &full);
                    if !body.is_empty() {
                        let _ = g.store().set(&key(model.hash()), crate::item_list(&body));
                    }
                }
                self.tries = 0;
                self.guard_tries = 0;
                return;
            }
        }

        if self.intact_look.is_empty() {
            if intact_now {
                self.intact_look = wardrobe_piece::worn_with_base(&me, base_worn.clone());
            }
        } else if base_changed || self.guard_tries > 0 {
            // Only intervene when the character's core body meshes were actually stripped or
            // replaced (e.g. ITEMS tab floating clothes, or wardrobe reverting to Lucia / another
            // NPC). Never revert intact clothing changes from in-game wardrobes or clothing stores.
            if !intact_now {
                let now = g.now_ms();
                if now < self.guard_wait_until {
                    return;
                }
                if self.guard_tries >= MAX_TRIES {
                    self.guard_tries = 0;
                    self.guard_wait_until = now + PAUSE_MS;
                    return;
                }
                // Detect whether the game replaced the character's head with a different character
                // (e.g. wardrobe reverting restored Lucia to a startup NPC when hooks are out):
                // if so, transfer all selected wardrobe clothes onto the active character's body;
                // otherwise (ITEMS tab stripped body into floating clothes), merge accessory toggle.
                let has_other_head = base_worn.iter().any(|&item| {
                    let (slot, drawable) = item_part_fallback(g, model, item);
                    matches!(wardrobe::core_region(slot, drawable), Some("Heads & faces"))
                });
                let merged = if has_other_head {
                    let (rebuilt, count) = apply_wardrobe_clothes(g, model, &self.intact_look, &base_worn);
                    if count > 0 { rebuilt } else { merge_item_toggle(g, model, &self.intact_look, &base_worn) }
                } else {
                    merge_item_toggle(g, model, &self.intact_look, &base_worn)
                };
                looks::quietly(state);
                match looks::restore(g, merged.clone(), state.clone()) {
                    Ok(()) => {
                        self.restoring = true;
                        self.guard_tries += 1;
                        self.intact_look = merged;
                        zrox::log!(
                            "outfit guard: game stripped body/outfit ({} -> {} items, intact={}); restoring intact look (try {})",
                            self.intact_look.len(),
                            base_worn.len(),
                            intact_now,
                            self.guard_tries
                        );
                    }
                    Err(error) => {
                        self.guard_tries += 1;
                        zrox::log!("outfit guard: couldn't repair outfit ({error})");
                    }
                }
                self.guard_wait_until = now + GUARD_RETRY_MS;
                return;
            }
            // Legitimate intact change (e.g. changing clothes at a shop/wardrobe): track it.
            self.intact_look = wardrobe_piece::worn_with_base(&me, base_worn.clone());
            self.guard_tries = 0;
        }

        // Default lead body-shape keeper (preserves weight/muscle/anatomy across in-game shops).
        if swapped.is_some()
            || character_swap::lead_of_model(model)
                .is_some_and(|lead| !character_swap::is_valid_lead_outfit(g, lead, &base_worn))
        {
            return;
        }
        let body = body_of(g, model, &base_worn);
        let mut saved = g
            .store()
            .get(&key(model.hash()))
            .map(|list| crate::parse_item_list(&list))
            .unwrap_or_default();
        saved.sort_by_key(|&item| ward_item_key(item));
        if saved.is_empty() || same(&saved, &body) {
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
                zrox::log!("body: the game changed this character's body; putting yours back on (try {})", self.tries);
            }
            Err(error) => {
                self.tries += 1;
                zrox::log!("body: couldn't put your body settings back ({error})");
            }
        }
        self.wait_until = now + RETRY_MS;
    }
}
