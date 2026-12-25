//! Duffel / Stash Bag selector integrated into `Character Customization > Clothes > Bags`.
//!
//! Lists every verified duffel/stash bag color & texture in GTA VI (plus any additional valid
//! duffel bag kits present in the live game's Kit Catalog), live-previews each bag on the
//! character when browsing (while not carrying a real bag), saves the chosen bag per character
//! and inside Saved Outfits, applies it to all future loot bags automatically, and live-swaps
//! any already-carried duffel bag while preserving all drugs, jewelry, marked bills, and cash.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;

use zrox::menu::{Event, Menu, Page, Row};
use zrox::stash_bag::{self, SwapStatus, CURATED_BAGS};
use zrox::{Game, Model, Result};

use crate::{catalog_data, character_swap, customization_labels, say};

/// Menu page ID for `Character Customization > Clothes > Bags`.
pub const PAGE: u32 = 931;

/// Category hash of duffel/loot bag entries in `catalog_data::WARDROBE`.
pub const DUFFEL_SLOT_HASH: u32 = 0x9EE0_C21A;

/// Store key prefix for per-character saved duffel bag style (`stash_bag.<model_hex>`).
const STORE_PREFIX: &str = "stash_bag.";

#[derive(Clone, Debug)]
pub struct BagStyle {
    pub primary: u32,
    pub fallback: u32,
    pub label: String,
}

#[derive(Default)]
struct EnforceState {
    last_ped: [u64; 2],
    last_hash: u32,
    last_apply_ms: u64,
    initialized: bool,
}

#[derive(Default)]
pub struct Browser {
    styles: Vec<BagStyle>,
    discovered: bool,
    has_backpacks: bool,
    enforce: RefCell<EnforceState>,
}

/// Returns the store key for the currently active character (swapped NPC model if active, else ped model).
fn active_model(g: &Game<'_>) -> Option<Model> {
    character_swap::active_model(g).or_else(|| g.player().ok().and_then(|p| p.model().ok()))
}

fn store_key_for(model: Model) -> String {
    format!("{STORE_PREFIX}{:016x}", model.hash())
}

/// Reads the saved duffel bag hash (`0` = character's default) for the active character.
pub fn saved_hash(g: &Game<'_>) -> u32 {
    let Some(model) = active_model(g) else { return 0 };
    g.store()
        .get(&store_key_for(model))
        .and_then(|v| u32::from_str_radix(v.trim().trim_start_matches("0x"), 16).ok())
        .unwrap_or(0)
}

/// Saves the duffel bag hash (`0` = character's default) for the active character and applies it.
pub fn save_and_apply(g: &Game<'_>, hash: u32, swap_if_carried: bool) -> Result<bool> {
    let Some(model) = active_model(g) else {
        return Ok(false);
    };
    let key = store_key_for(model);
    if hash == 0 {
        g.store().remove(&key);
    } else {
        g.store().set(&key, format!("{hash:08x}"))?;
    }
    let Ok(ped) = g.player() else {
        return Ok(false);
    };
    let fallback = stash_bag::fallback_for(hash);
    let _ = stash_bag::set_ped_style(&ped, hash, fallback);
    if swap_if_carried && hash != 0 {
        if let Ok(Some((old_bag, current_hash))) = stash_bag::carried_real_bag(&ped) {
            if !stash_bag::hash_matches(current_hash, hash, fallback) {
                return stash_bag::request_live_swap(&ped, old_bag, hash, fallback, g.now_ms());
            }
        }
    }
    Ok(false)
}

/// Restores a duffel bag hash saved inside a Saved Outfit (`0` = keep/reset to default).
pub fn apply_from_outfit(g: &Game<'_>, hash: u32) {
    let _ = save_and_apply(g, hash, true);
}

/// Whether `name` looks like a meaningful descriptive color/style name from the game's GXT2 table
/// rather than a placeholder like `"Stash Bag"`, `"Bag 3"`, `"Duffel Bag #051"`, or a raw code name.
fn useful_game_name(name: &str) -> bool {
    let t = name.trim();
    if t.is_empty() || t.contains('_') || t.starts_with("0x") {
        return false;
    }
    let lower = t.to_ascii_lowercase();
    if lower == "stash bag" || lower == "duffel bag" || lower == "duffle bag" || lower == "bag" {
        return false;
    }
    if lower.starts_with("bag ") && lower[4..].trim().bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    if lower.starts_with("duffel bag #") || lower.starts_with("stash bag ") {
        return false;
    }
    true
}

fn label_for_bag(g: &Game<'_>, index: usize, primary: u32, fallback: u32) -> String {
    let candidate = g
        .item_display_name(primary)
        .filter(|s| useful_game_name(s))
        .or_else(|| (fallback != 0).then(|| g.item_display_name(fallback)).flatten().filter(|s| useful_game_name(s)))
        .or_else(|| customization_labels::name(g, primary).filter(|s| useful_game_name(s)))
        .or_else(|| (fallback != 0).then(|| customization_labels::name(g, fallback)).flatten().filter(|s| useful_game_name(s)));
    match candidate {
        Some(name) => format!("Duffel Bag {:02} · {}", index, name.trim()),
        None => format!("Duffel Bag {:02}", index),
    }
}

impl Browser {
    /// Populates the 19 curated GTA VI duffel bags plus any additional valid duffel bag kits found
    /// in the live game's Kit Catalog (`0x014739B0`) under category `0x9EE0C21A`.
    pub fn ensure_discovered(&mut self, g: &Game<'_>) {
        if self.discovered {
            return;
        }
        self.styles.clear();
        for bag in CURATED_BAGS {
            self.styles.push(BagStyle {
                primary: bag.primary,
                fallback: bag.fallback,
                label: label_for_bag(g, bag.index as usize, bag.primary, bag.fallback),
            });
        }
        // Probe any remaining `0x9EE0C21A` duffel hashes against the live Kit Catalog so if the
        // running game has extra valid duffel kits beyond the 19 curated ones, they appear too.
        let mut next_index = self.styles.len() + 1;
        for (hash, cat, _, _, _) in catalog_data::WARDROBE {
            if cat != DUFFEL_SLOT_HASH {
                continue;
            }
            let already = self
                .styles
                .iter()
                .any(|s| s.primary == hash || (s.fallback != 0 && s.fallback == hash));
            if already {
                continue;
            }
            if stash_bag::kit_catalog_contains(hash) {
                self.styles.push(BagStyle {
                    primary: hash,
                    fallback: 0,
                    label: label_for_bag(g, next_index, hash, 0),
                });
                next_index += 1;
            }
        }
        self.discovered = true;
    }

    /// Builds the `Character Customization > Clothes > Bags` page.
    pub fn page(&mut self, g: &Game<'_>, undo_rows: [Row; 2], backpack_count: usize) -> Page {
        self.ensure_discovered(g);
        self.has_backpacks = backpack_count > 0;
        let saved = saved_hash(g);
        let carried = g
            .player()
            .ok()
            .and_then(|ped| stash_bag::carried_real_bag(&ped).ok().flatten())
            .map(|(_, h)| h);
        let carrying = carried.is_some();

        let mut rows = vec![
            undo_rows[0].clone(),
            undo_rows[1].clone(),
            Row::action("Default (Character's Usual Bag)")
                .detail(if saved == 0 { "Selected" } else { "" })
                .description(
                    "Use this character's usual duffel bag when picking up drugs, jewelry, marked bills, or loot.",
                ),
        ];

        for style in &self.styles {
            let is_saved = saved != 0 && stash_bag::hash_matches(saved, style.primary, style.fallback);
            let is_carried = carried.is_some_and(|ch| stash_bag::hash_matches(ch, style.primary, style.fallback));
            let detail = match (is_saved, is_carried) {
                (true, true) => "Selected · Carried",
                (true, false) => "Selected",
                (false, true) => "Carried",
                (false, false) => "",
            };
            let desc = if carrying {
                "Select to swap your carried duffel bag live (preserves all drugs, jewelry, cash, and loot) and set it as your default."
            } else {
                "Highlight to preview on your character. Select to save so this bag is worn whenever you pick up drugs, jewelry, marked bills, or loot."
            };
            rows.push(Row::action(style.label.clone()).detail(detail).description(desc));
        }

        if self.has_backpacks {
            rows.push(
                Row::submenu("Parachute & Backpacks")
                    .detail(format!("{backpack_count}"))
                    .description("Wearable parachute bags and backpacks from the clothing catalog."),
            );
        }

        Page::new(PAGE, "Bags", rows).with_selected(2)
    }

    /// Refreshes the `"Selected"` / `"Carried"` details on the open `Bags` page without moving the cursor.
    pub fn refresh_page(&self, g: &Game<'_>, menu: &mut Menu) {
        let Some(page) = menu.open_page_mut(PAGE) else { return };
        let saved = saved_hash(g);
        let carried = g
            .player()
            .ok()
            .and_then(|ped| stash_bag::carried_real_bag(&ped).ok().flatten())
            .map(|(_, h)| h);
        if let Some(default_row) = page.rows.get_mut(2) {
            default_row.detail = if saved == 0 { String::from("Selected") } else { String::new() };
        }
        for (i, style) in self.styles.iter().enumerate() {
            let Some(row) = page.rows.get_mut(3 + i) else { break };
            let is_saved = saved != 0 && stash_bag::hash_matches(saved, style.primary, style.fallback);
            let is_carried = carried.is_some_and(|ch| stash_bag::hash_matches(ch, style.primary, style.fallback));
            row.detail = String::from(match (is_saved, is_carried) {
                (true, true) => "Selected · Carried",
                (true, false) => "Selected",
                (false, true) => "Carried",
                (false, false) => "",
            });
        }
    }

    /// Handles row selection on `PAGE`. Returns:
    /// * `Ok(Selection::Unhandled)` for rows 0/1 (Undo/Redo handled by trainer) or other pages.
    /// * `Ok(Selection::OpenBackpacks)` when the user selects `Parachute & Backpacks`.
    /// * `Ok(Selection::Handled)` when a duffel bag or Default was chosen.
    pub fn event(&mut self, g: &Game<'_>, menu: &mut Menu, event: &Event) -> Result<Selection> {
        let Event::Selected { page: PAGE, row } = *event else {
            return Ok(Selection::Unhandled);
        };
        if row <= 1 {
            return Ok(Selection::Unhandled);
        }
        if row == 2 {
            save_and_apply(g, 0, false)?;
            self.enforce.borrow_mut().last_hash = 0;
            stash_bag::clear_preview();
            self.refresh_page(g, menu);
            say(g, "Duffel bag reset to character default");
            return Ok(Selection::Handled);
        }
        let idx = row - 3;
        if let Some(style) = self.styles.get(idx).cloned() {
            let swapping = save_and_apply(g, style.primary, true)?;
            {
                let mut e = self.enforce.borrow_mut();
                e.last_hash = style.primary;
                e.last_apply_ms = g.now_ms();
            }
            self.refresh_page(g, menu);
            if swapping {
                say(g, &format!("Swapping carried bag to {} (keeping loot)…", style.label));
            } else {
                say(g, &format!("{} saved for duffel bags", style.label));
            }
            return Ok(Selection::Handled);
        }
        if self.has_backpacks && idx == self.styles.len() {
            stash_bag::clear_preview();
            return Ok(Selection::OpenBackpacks);
        }
        Ok(Selection::Handled)
    }

    /// Called every trainer menu tick while the menu is open.
    pub fn menu_tick(&mut self, g: &Game<'_>, menu: &mut Menu) {
        self.poll_swap_feedback(g, Some(menu));
        let Ok(ped) = g.player() else {
            stash_bag::clear_preview();
            return;
        };
        let on_page = menu.page().filter(|p| p.id == PAGE);
        let wanted = on_page.and_then(|page| {
            let idx = page.selected().checked_sub(3)?;
            let style = self.styles.get(idx)?;
            // Only preview when NOT already carrying a real loot bag.
            if stash_bag::carried_real_bag(&ped).ok().flatten().is_some() {
                None
            } else {
                Some((style.primary, style.fallback))
            }
        });
        stash_bag::tick(&ped, wanted, g.now_ms());
    }

    /// Called periodically in the background (even when the menu is closed) to:
    /// 1. Keep `[CPedCarriableComponent + 0x314]` synced with the active character's saved duffel bag.
    /// 2. Finish any in-flight live swap started right before closing the menu.
    /// 3. Ensure no temporary preview bag lingers when the menu is closed.
    pub fn background_tick(&self, g: &Game<'_>, menu_open: bool) {
        if !menu_open {
            self.poll_swap_feedback(g, None);
            if let Ok(ped) = g.player() {
                stash_bag::tick(&ped, None, g.now_ms());
            } else {
                stash_bag::clear_preview();
            }
        }
        let Ok(ped) = g.player() else { return };
        let Ok(handle) = ped.handle() else { return };
        let saved = saved_hash(g);
        let now = g.now_ms();
        let mut e = self.enforce.borrow_mut();
        let ped_changed = handle.0 != e.last_ped;
        let hash_changed = saved != e.last_hash;
        if saved == 0 && !ped_changed && !hash_changed && e.initialized {
            return;
        }
        if ped_changed || hash_changed || !e.initialized || now.saturating_sub(e.last_apply_ms) >= 2_000 {
            let fallback = stash_bag::fallback_for(saved);
            if stash_bag::set_ped_style(&ped, saved, fallback).unwrap_or(false) {
                e.last_ped = handle.0;
                e.last_hash = saved;
                e.last_apply_ms = now;
                e.initialized = true;
            }
        }
    }

    fn poll_swap_feedback(&self, g: &Game<'_>, menu: Option<&mut Menu>) {
        match stash_bag::take_swap_status() {
            SwapStatus::Succeeded(_) => {
                if let Some(m) = menu {
                    self.refresh_page(g, m);
                }
                say(g, "Carried duffel bag updated (loot preserved)");
            }
            SwapStatus::Failed => {
                say(g, "Could not swap carried bag right now; saved for your next bag");
            }
            SwapStatus::Idle | SwapStatus::InProgress => {}
        }
    }

    /// Cleanly removes any temporary preview bag on trainer unload.
    pub fn unload() {
        stash_bag::clear_preview();
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Selection {
    Unhandled,
    Handled,
    OpenBackpacks,
}
