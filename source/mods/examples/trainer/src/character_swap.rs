//! Character Swap in the menu: Lucia or Jason plays as another character (any person in the Model
//! Changer of their own build) and stays themselves to the game: their moves, phone, money,
//! weapons, missions and cutscenes. The engine is `zrox::character_swap` (the Protagonist Swap
//! mod by way of bbc-mods); this keeps the choices in the trainer's saved settings and works out
//! each character's own body pieces from the game's wardrobe index.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use zrox::appearance::{Item, Outfit};
use zrox::character_swap::{State, JASON, JASON_KEY, LUCIA, LUCIA_KEY, MANDY_VICKI_BODY};
use zrox::{Error, Flow, Game, Model, Page, Result, Row};

use crate::{item_list, looks, npc_body, openvi_assets, parse_item_list, person_label, say};

/// The Character Swap page and its "plays as" lists.
pub const PAGE: u32 = 477;
pub const LIST: u32 = 478;
pub const CATEGORIES_PAGE: u32 = 486;
pub const LUCIA_LEAD: usize = LUCIA;
/// Whether picking someone in the Model Changer puts them on Jason or Lucia (on) or loads the
/// model itself (off).
pub const MODEL_CHANGER_KEY: &str = "pref.model_changer_swap";
const ON_KEY: &str = "swap.on";
/// Whether the other lead keeps their hat, glasses, mask and vest when yours change.
const OWN_GEAR_KEY: &str = "swap.own_gear";
const NEARBY_OUTFIT: &str = "nearby_outfit";
const SAVED_OUTFIT: &str = "saved_outfit";
const SAVED_OUTFIT_MODEL: &str = "saved_outfit_model";
const COPIED_BODY: &str = "copied_body";
const LEAD_OUTFIT: &str = "lead_outfit";
const BBC_WAS_ON_KEY: &str = "swap.bbc_was_on";
/// "Swap Places" is gone from the menu; a choice saved before is cleared.
const PLACES_KEY: &str = "swap.places";

/// Exclusive head and eye component hashes for Lucia and Jason (verified unique across all 575
/// archived models: present in ~99% of each lead's outfits and in 0 other models).
const LUCIA_HEAD: u32 = 0x144e_6ee3;
const LUCIA_EYES: u32 = 0x9b09_8d4e;
const JASON_HEAD: u32 = 0x1ffa_54dc;
const JASON_EYES: u32 = 0x9035_5d25;

/// Wardrobe category slots for structural core body meshes (head, eyes, upper skin, lower skin).
const HEAD_SLOT: u32 = 0x378a_d10c;
const EYES_SLOT: u32 = 0xea24_b45e;
const HANDS_SLOT: u32 = 0x3817_131d;
const FEET_SLOT: u32 = 0x4492_5bfd;

/// Prevents live clothes snapshotting from overwriting a saved outfit before restore finishes.
static RESTORING: [AtomicBool; 2] = [AtomicBool::new(false), AtomicBool::new(false)];
static RESTORING_LEAD: [AtomicBool; 2] = [AtomicBool::new(false), AtomicBool::new(false)];
static OUTFIT_GENERATION: [AtomicU32; 2] = [AtomicU32::new(0), AtomicU32::new(0)];

/// Cached last fast-captured ped state for `snapshot_clothes` so we avoid calling
/// `vitrainer_core_wardrobe_worn` every 3s when nothing on the ped changed.
struct SnapshotCache {
    lead: usize,
    swapped: u64,
    native_rev: u32,
    base: Vec<Item>,
}

static LAST_SNAPSHOT: zrox::host::Mutex<Option<SnapshotCache>> = zrox::host::Mutex::new(None);

fn same_item_set(a: &[Item], b: &[Item]) -> bool {
    a.len() == b.len()
        && a.iter().all(|&x| b.iter().any(|&y| crate::ward_item_key(x) == crate::ward_item_key(y)))
}

pub const ROW_ON: usize = 0;
pub const ROW_SAVED: usize = 1;
pub const ROW_LUCIA: usize = 2;
pub const ROW_JASON: usize = 3;
pub const ROW_LUCIA_SELF: usize = 4;
pub const ROW_JASON_SELF: usize = 5;
pub const ROW_OWN_GEAR: usize = 6;
pub const ROW_MODEL_CHANGER: usize = 7;

pub fn lead_name(lead: usize) -> &'static str {
    if lead == LUCIA { "Lucia" } else { "Jason" }
}

fn lead_id(lead: usize) -> &'static str {
    if lead == LUCIA { "lucia" } else { "jason" }
}

pub fn lead_model(lead: usize) -> Model {
    Model::from_hash(if lead == LUCIA { LUCIA_KEY } else { JASON_KEY })
}

pub(crate) fn key(lead: usize, what: &str) -> String {
    format!("swap.{}.{what}", lead_id(lead))
}

/// The lead the player is now, if Jason or Lucia.
pub fn playing(g: &Game<'_>) -> Option<usize> {
    let model = g.player().ok()?.model().ok()?;
    lead_of(model)
}

fn lead_of(model: Model) -> Option<usize> {
    [LUCIA, JASON].into_iter().find(|&lead| lead_model(lead) == model)
}

pub fn lead_of_model(model: Model) -> Option<usize> {
    lead_of(model)
}

/// A model's build: `Some(LUCIA)` for a woman's, `Some(JASON)` for a man's, `None` when it is no
/// person the leads can wear (an animal, a child) or `Err` when the build isn't known.
/// Whether a person's name or file name says they are a child: the leads never play as them.
pub fn named_like_child(text: &str) -> bool {
    const WORDS: [&str; 14] = [
        "kid", "kids", "child", "children", "baby", "babies", "toddler", "infant", "teen", "teens", "teenager", "boy", "girl", "minor",
    ];
    let lower = text.to_ascii_lowercase();
    lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|w| WORDS.contains(&w) || w.starts_with("schoolboy") || w.starts_with("schoolgirl"))
}

pub fn build_of(model: Model, asset: &str) -> core::result::Result<Option<usize>, ()> {
    if model == lead_model(LUCIA) {
        return Ok(Some(LUCIA));
    }
    if model == lead_model(JASON) {
        return Ok(Some(JASON));
    }
    let name = asset.to_ascii_lowercase();
    if named_like_child(&name) {
        return Ok(None);
    }
    if name.starts_with("a_c_") || (name.starts_with("cr") && name.as_bytes().get(3) == Some(&b'_')) {
        return Ok(None);
    }
    if let Some(m) = openvi_assets::model(model) {
        let look: Vec<_> = if m.outfits > 0 { m.look(0).collect() } else { Vec::new() };
        if npc_body::has_child_items(&look) {
            return Ok(None);
        }
        return match m.fit {
            2 => Ok(Some(LUCIA)),
            1 => Ok(Some(JASON)),
            _ => Ok(None),
        };
    }
    if name.contains("_f_") {
        Ok(Some(LUCIA))
    } else if name.contains("_m_") {
        Ok(Some(JASON))
    } else {
        Err(())
    }
}

/// A character's own body pieces: the pieces in every one of its looks (head, body, skin, morphs),
/// or with one look, the pieces of it that are no clothing. Empty when the index has no looks.
pub fn own_body(model: Model) -> Vec<u32> {
    let Some(m) = openvi_assets::model(model) else { return Vec::new() };
    let looks = (m.outfits as usize).min(64);
    if looks == 0 {
        return Vec::new();
    }
    let first: Vec<_> = m.look(0).collect();
    if looks == 1 {
        return first
            .iter()
            .filter(|item| {
                m.part(**item).is_none_or(|p| {
                    let d = p.drawable;
                    d.is_empty() || ["head_", "hand_", "feet_", "body", "eyecaps", "teeth"].iter().any(|k| d.starts_with(k))
                })
            })
            .map(|item| item.hash)
            .collect();
    }
    let rest: Vec<Vec<u32>> = (1..looks).map(|i| m.look(i).map(|item| item.hash).collect()).collect();
    let mut body: Vec<u32> = first.iter().map(|item| item.hash).filter(|h| rest.iter().all(|look| look.contains(h))).collect();
    body.dedup();
    body
}

/// True when `(slot, drawable)` is one of the 3rd-person structural core body meshes
/// (head, eyes, upper-body skin, lower-body skin — never first-person arms, clothes, hair, or sliders).
fn is_structural_body_mesh(slot: u32, drawable: &str) -> bool {
    if drawable.ends_with("_fp") {
        return false;
    }
    if matches!(slot, HEAD_SLOT | EYES_SLOT | HANDS_SLOT | FEET_SLOT) {
        return true;
    }
    ["head_", "hand_", "feet_"].iter().any(|k| drawable.starts_with(k))
}

/// A character's visible 3rd-person core body meshes (head, eyes, upper skin, lower skin) for a
/// specific outfit variant `look` (or look 0). Unlike `own_body`, this excludes brows, lashes,
/// morphs, and body-shape sliders so changing clothes/hair/makeup in the in-game wardrobe or shops
/// never falsely trips `bodiless`.
pub fn core_body_for_look(model: Model, look: usize) -> Vec<u32> {
    let Some(m) = openvi_assets::model(model) else { return Vec::new() };
    let count = m.outfits as usize;
    if count == 0 {
        return Vec::new();
    }
    let idx = look.min(count - 1);
    let mut core = Vec::new();
    for item in m.look(idx) {
        let (slot, drawable) = m
            .part(item)
            .map(|p| (p.slot, p.drawable))
            .or_else(|| openvi_assets::wardrobe_item(item).map(|g| (g.slot, g.drawable)))
            .unwrap_or((0, ""));
        if is_structural_body_mesh(slot, drawable) && !core.contains(&item.hash) {
            core.push(item.hash);
        }
    }
    core
}

/// A character's visible core body meshes (head, eyes, hands/upper body, feet/lower body).
/// Used to detect when the game strips a swapped character's body into floating clothes.
pub fn core_body(model: Model) -> Vec<u32> {
    let from_look = core_body_for_look(model, 0);
    if !from_look.is_empty() {
        return from_look;
    }
    let Some(m) = openvi_assets::model(model) else { return Vec::new() };
    let mut core = Vec::new();
    for h in own_body(model) {
        let item = Item { hash: h, variant: openvi_assets::DEFAULT_VARIANT };
        let (slot, drawable) = m
            .part(item)
            .map(|p| (p.slot, p.drawable))
            .or_else(|| openvi_assets::wardrobe_item(item).map(|g| (g.slot, g.drawable)))
            .unwrap_or((0, ""));
        if is_structural_body_mesh(slot, drawable) && !core.contains(&h) {
            core.push(h);
        }
    }
    core
}

pub fn is_lead_exclusive_head_or_eyes(hash: u32) -> bool {
    matches!(hash, LUCIA_HEAD | LUCIA_EYES | JASON_HEAD | JASON_EYES)
}

/// Extracts a swapped NPC's 3rd-person core body meshes (`head`, `eyes`, `hand`, `feet`) from raw
/// component hashes using archive wardrobe data and live game category info. Excludes Lucia/Jason's
/// exclusive head & eyes hashes so a default lead's body can never masquerade as a swapped NPC.
pub fn extract_npc_core_body(g: &Game<'_>, actor: Model, hashes: &[u32]) -> Vec<u32> {
    let mut core = Vec::new();
    for &h in hashes {
        if is_lead_exclusive_head_or_eyes(h) {
            continue;
        }
        let item = Item { hash: h, variant: openvi_assets::DEFAULT_VARIANT };
        let (slot, drawable) = crate::wardrobe::part(g, actor, item);
        let is_core = is_structural_body_mesh(slot, drawable)
            || matches!(
                crate::wardrobe::core_region(slot, drawable),
                Some("Heads & faces" | "Eyes" | "Upper body skin" | "Lower body skin")
            );
        if is_core && !drawable.ends_with("_fp") && !core.contains(&h) {
            core.push(h);
        }
    }
    core
}

/// Resolves and registers the active swapped NPC's core body meshes into `zrox-rt`'s Character Swap
/// hook engine (`CHARACTER[lead].body`). Essential for the 1,000+ ambient NPCs not in
/// `openvi-models.bin` (like Cashcity, Cellerica Mansion, Activewear) so in-game wardrobes and
/// clothing stores pass `has_body()` instead of snapping back to default look 0.
pub fn sync_runtime_body(g: &Game<'_>, lead: usize, fallback_items: &[Item]) -> Vec<u32> {
    let model_hash = chosen_model(g, lead);
    if model_hash == 0 {
        return Vec::new();
    }
    let npc = Model::from_hash(model_hash);
    // The live or saved appearance is authoritative. A catalog preset may
    // have a different face/body variant from the NPC that was copied.
    let saved_copy = g.store().get(&key(lead, COPIED_BODY)).and_then(|_| g.store().get(&key(lead, SAVED_OUTFIT))).map(|s| parse_item_list(&s)).unwrap_or_default();
    let exact = if fallback_items.is_empty() { &saved_copy } else { fallback_items };
    if !exact.is_empty() {
        let hashes: Vec<u32> = exact.iter().map(|i| i.hash).collect();
        let core = extract_npc_core_body(g, npc, &hashes);
        if !core.is_empty() {
            g.update_swap_body(lead, core.clone());
            return core;
        }
    }
    let archived = core_body_for_look(npc, look_of(g, lead));
    if !archived.is_empty() {
        g.update_swap_body(lead, archived.clone());
        return archived;
    }
    let actor = lead_model(lead);
    let from_engine = g.swap_wearing_pieces(lead);
    let mut core = extract_npc_core_body(g, actor, &from_engine);
    if core.is_empty() && !fallback_items.is_empty() && !is_valid_lead_outfit(g, lead, fallback_items) {
        let hashes: Vec<u32> = fallback_items.iter().map(|i| i.hash).collect();
        core = extract_npc_core_body(g, actor, &hashes);
    }
    if !core.is_empty() {
        g.update_swap_body(lead, core.clone());
    }
    core
}

/// True when `worn` still includes the visible core body meshes of the active character (either the
/// swapped NPC's `core_body` or the actor's base head/skin slots).
pub fn has_intact_body(g: &Game<'_>, actor: Model, swapped: Option<Model>, worn: &[Item]) -> bool {
    if worn.is_empty() {
        return false;
    }
    if let Some(npc) = swapped {
        let core = lead_of(actor)
            .map(|lead| sync_runtime_body(g, lead, &[]))
            .filter(|c| !c.is_empty())
            .unwrap_or_else(|| core_body(npc));
        if !core.is_empty() {
            let present = core.iter().filter(|&&h| worn.iter().any(|item| item.hash == h)).count();
            return present * 3 >= core.len() * 2;
        }
    }
    worn.iter().any(|&item| {
        let (slot, drawable) = crate::wardrobe::part(g, actor, item);
        matches!(
            crate::wardrobe::core_region(slot, drawable),
            Some("Heads & faces" | "Upper body skin" | "Lower body skin")
        )
    })
}

/// Detects whether an outfit saved under `lead`'s model hash actually contains a Character-Swapped
/// NPC's body meshes (e.g. a saved character created while Lucia was playing as Mandy).
pub fn detect_swapped_model_in_items(g: &Game<'_>, lead: usize, items: &[Item]) -> Option<Model> {
    let own = own_items(lead);
    let mut candidates = worn_list(g, lead);
    for known in [0x9546_0bfd_b390_7738u64, 0x7ff7_023d_7d45_26d2u64] {
        if !candidates.contains(&known) {
            candidates.push(known);
        }
    }
    let mut best: Option<(usize, Model)> = None;
    for key in candidates {
        let candidate = Model::from_hash(key);
        if candidate == lead_model(lead) {
            continue;
        }
        let distinct: Vec<u32> = core_body(candidate)
            .into_iter()
            .filter(|h| own.binary_search(h).is_err())
            .collect();
        if distinct.is_empty() {
            continue;
        }
        let hits = distinct.iter().filter(|&&h| items.iter().any(|i| i.hash == h)).count();
        if hits >= distinct.len().min(2) && hits * 2 >= distinct.len() {
            if best.is_none_or(|(b, _)| hits > b) {
                best = Some((hits, candidate));
            }
        }
    }
    best.map(|(_, m)| m)
}

/// Every piece of the lead's own looks (never taken for another character's body).
fn own_items(lead: usize) -> Vec<u32> {
    let Some(m) = openvi_assets::model(lead_model(lead)) else { return Vec::new() };
    let mut all: Vec<u32> = (0..m.outfits as usize).flat_map(|i| m.look(i).map(|item| item.hash).collect::<Vec<_>>()).collect();
    all.sort_unstable();
    all.dedup();
    all
}

fn worn_list(g: &Game<'_>, lead: usize) -> Vec<u64> {
    g.store()
        .get(&key(lead, "worn"))
        .map(|s| s.split(',').filter_map(|h| u64::from_str_radix(h.trim(), 16).ok()).collect())
        .unwrap_or_default()
}

/// The own body pieces of every character the lead has worn, but none of the lead's own pieces.
fn worn_before(g: &Game<'_>, lead: usize) -> Vec<u32> {
    let own = own_items(lead);
    let mut pieces: Vec<u32> = worn_list(g, lead)
        .into_iter()
        .flat_map(|key| own_body(Model::from_hash(key)))
        .chain(MANDY_VICKI_BODY)
        .filter(|p| own.binary_search(p).is_err())
        .collect();
    pieces.sort_unstable();
    pieces.dedup();
    pieces
}

/// The character a lead plays as (0: themselves) and its name, from the saved settings.
pub fn chosen(g: &Game<'_>, lead: usize) -> (u64, String) {
    let model = chosen_model(g, lead);
    // A name saved as the model's id (before names were looked up everywhere) is named again.
    let saved = g.store().get(&key(lead, "name")).filter(|n| !is_id(n));
    let name = saved.unwrap_or_else(|| crate::model_changer::named_label(Model::from_hash(model)).unwrap_or_else(|| person_label(Model::from_hash(model))));
    (model, name)
}

fn chosen_model(g: &Game<'_>, lead: usize) -> u64 {
    g.store().get(&key(lead, "model")).and_then(|h| u64::from_str_radix(h.trim(), 16).ok()).unwrap_or(0)
}

/// Whether `s` is a model id as the menu printed it (16 hex digits).
fn is_id(s: &str) -> bool {
    s.len() == 16 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn look_of(g: &Game<'_>, lead: usize) -> usize {
    g.store().get(&key(lead, "look")).and_then(|n| n.trim().parse().ok()).unwrap_or(0)
}

/// Hands one lead's saved choice to the engine.
fn push(g: &Game<'_>, lead: usize) {
    let (model, name) = chosen(g, lead);
    let look = look_of(g, lead);
    let body = if model == 0 {
        Vec::new()
    } else {
        let m = Model::from_hash(model);
        let core = core_body_for_look(m, look);
        if core.is_empty() { own_body(m) } else { core }
    };
    g.set_swap_character(lead, model, &name, body);
    if g.store().get(&key(lead, COPIED_BODY)).is_some() { let _ = sync_runtime_body(g, lead, &[]); }
    g.set_swap_look(lead, look);
    g.set_swap_swapped(lead, g.store().get_bool(&key(lead, "swapped")).unwrap_or(false));
    g.set_swap_worn_before(lead, worn_before(g, lead));
    if lead == LUCIA {
        let _ = zrox::bbc_mods::set_switch(&format!("wardrobe.identity.{model:016x}"), true);
    }
}

pub fn model_changer_preference(g: &Game<'_>) -> bool {
    g.store().get_bool(MODEL_CHANGER_KEY).unwrap_or(true)
}

pub fn use_for_model_changer(g: &Game<'_>) -> bool {
    g.character_swap_on() && model_changer_preference(g)
}

/// True when VITrainer has Character Swap enabled and at least one lead is swapped to a
/// non-default playable NPC (not Lucia or Jason).
pub fn any_npc_swapped(g: &Game<'_>) -> bool {
    g.character_swap_on() && (chosen_model(g, LUCIA) != 0 || chosen_model(g, JASON) != 0)
}

/// True when `model` is a default lead currently wearing a swapped NPC via Character Swap.
pub fn is_lead_swapped(g: &Game<'_>, model: Model) -> bool {
    lead_of(model).is_some_and(|lead| g.character_swap_on() && chosen_model(g, lead) != 0)
}

/// Active Character Swap `(lead, npc_model)` for the player right now, if any.
pub fn active_swap(g: &Game<'_>) -> Option<(usize, Model)> {
    if g.player_model_changed() || !g.character_swap_on() {
        return None;
    }
    let lead = playing(g)?;
    let model = chosen_model(g, lead);
    (model != 0).then(|| (lead, Model::from_hash(model)))
}

/// Active Character-Swapped NPC model for the player right now, if any.
pub fn active_model(g: &Game<'_>) -> Option<Model> {
    active_swap(g).map(|(_, model)| model)
}

pub(crate) fn appearance_generation(lead: usize) -> u32 {
    OUTFIT_GENERATION[lead].load(Ordering::Acquire)
}

/// True while the saved look of the lead being played (as themselves or as someone else) is still going on.
pub fn is_restoring(g: &Game<'_>) -> bool {
    waits_for(playing(g), [LUCIA, JASON].map(|lead| {
        RESTORING[lead].load(Ordering::Acquire) || RESTORING_LEAD[lead].load(Ordering::Acquire)
    }))
}

/// A saved look only holds back the lead it is for: the other one's waits for them to be played,
/// however long that takes. (Nobody known to be played: either counts.)
fn waits_for(played: Option<usize>, restoring: [bool; 2]) -> bool {
    match played {
        Some(lead) => restoring.get(lead).copied().unwrap_or(false),
        None => restoring.contains(&true),
    }
}

/// True when `items` contains `lead`'s exclusive head and eyes meshes (`LUCIA_HEAD` + `LUCIA_EYES`
/// or `JASON_HEAD` + `JASON_EYES`), verified unique to that protagonist across all archived models.
pub fn has_lead_head_and_eyes(lead: usize, items: &[Item]) -> bool {
    let (head, eyes) = if lead == LUCIA {
        (LUCIA_HEAD, LUCIA_EYES)
    } else {
        (JASON_HEAD, JASON_EYES)
    };
    items.iter().any(|i| i.hash == head) && items.iter().any(|i| i.hash == eyes)
}

/// True when `items` is a genuine outfit of `lead` themselves (contains `lead`'s exclusive head
/// and eyes meshes and no swapped NPC body meshes), preventing an NPC outfit (including non-indexed
/// ambient NPCs like Cellerica Mansion / Cashcity / Activewear) from ever polluting
/// `swap.<lead>.lead_outfit` or `outfit.<lead>`.
pub fn is_valid_lead_outfit(g: &Game<'_>, lead: usize, items: &[Item]) -> bool {
    if items.is_empty()
        || !has_intact_body(g, lead_model(lead), None, items)
        || detect_swapped_model_in_items(g, lead, items).is_some()
    {
        return false;
    }
    has_lead_head_and_eyes(lead, items)
}

/// Captures `lead`'s own outfit while they are playing as themselves (before swapping to an NPC).
fn capture_lead_outfit(g: &Game<'_>, lead: usize) {
    if g.player_model_changed()
        || playing(g) != Some(lead)
        || chosen_model(g, lead) != 0
        || g.character_swap_pending_revert()
        || RESTORING_LEAD[lead].load(Ordering::Acquire)
    {
        return;
    }
    if let Ok(me) = g.player() {
        if let Ok(base) = me.worn_items(g) {
            if !is_valid_lead_outfit(g, lead, &base) {
                return;
            }
            let items = crate::wardrobe_piece::worn_with_base(&me, base);
            if !is_valid_lead_outfit(g, lead, &items) {
                return;
            }
            let list = item_list(&items);
            let k = key(lead, LEAD_OUTFIT);
            if g.store().get(&k).as_deref() != Some(list.as_str()) {
                let _ = g.store().set(&k, &list);
                zrox::log!("character swap: remembered {}'s own outfit ({} items)", lead_name(lead), items.len());
            }
        }
    }
}

/// Restores `lead`'s saved own outfit (or explicit `override_items`) after reverting from a swap.
/// When `direct` is true, applies the saved outfit immediately without waiting for `take_off()` to
/// flash the lead's default outfit first.
fn watch_restore_lead_outfit_items(g: &Game<'_>, lead: usize, outfit: String, direct: bool, edit: looks::EditState) {
    if outfit.is_empty() {
        return;
    }
    RESTORING_LEAD[lead].store(true, Ordering::Release);
    g.set_swap_bypass_way_back(lead, true);
    let mut ready_since = None;
    let mut submitted = false;
    let mut tries = 0u8;
    let mut next_try = 0u64;
    let started = g.now_ms();
    g.every(33, move |g| {
        if g.character_swap_on() && chosen_model(g, lead) != 0 {
            g.set_swap_bypass_way_back(lead, false);
            RESTORING_LEAD[lead].store(false, Ordering::Release);
            return Ok(Flow::Stop);
        }
        let now = g.now_ms();
        if now.saturating_sub(started) >= 15_000 {
            g.set_swap_skip_next_dress(lead, false);
            g.set_swap_bypass_way_back(lead, false);
            RESTORING_LEAD[lead].store(false, Ordering::Release);
            return Ok(Flow::Stop);
        }
        if !direct && g.character_swap_pending_revert() {
            ready_since = None;
            return Ok(Flow::Continue);
        }
        if submitted {
            if !edit.get().pending {
                // Verify the lead actually received their own outfit (not still wearing an NPC or
                // refused transiently); retry up to 3 times if not.
                let items = parse_item_list(&outfit);
                let still_wrong = g
                    .player()
                    .ok()
                    .and_then(|me| crate::wardrobe_piece::worn(g, &me).ok())
                    .is_some_and(|worn| !is_valid_lead_outfit(g, lead, &worn) || !not_on(&worn, &items).is_empty());
                if still_wrong && tries < 3 {
                    submitted = false;
                    ready_since = None;
                    next_try = now + 500;
                    return Ok(Flow::Continue);
                }
                g.set_swap_bypass_way_back(lead, false);
                RESTORING_LEAD[lead].store(false, Ordering::Release);
                return Ok(Flow::Stop);
            }
            return Ok(Flow::Continue);
        }
        if now < next_try {
            return Ok(Flow::Continue);
        }
        if g.player_model_changed()
            || playing(g) != Some(lead)
            || !g.player().is_ok_and(|ped| ped.ready_to_render().unwrap_or(false))
        {
            ready_since = None;
            return Ok(Flow::Continue);
        }
        let settled = *ready_since.get_or_insert(now);
        let wait_ms = if direct { 0 } else { 50 };
        if edit.get().pending || now.saturating_sub(settled) < wait_ms {
            return Ok(Flow::Continue);
        }
        let items = parse_item_list(&outfit);
        let count = items.len();
        if !items.is_empty() {
            g.set_swap_bypass_way_back(lead, true);
            tries += 1;
            let res = if let Ok(ped) = g.player() {
                crate::npc_clothes::restore_with_anatomy(g, &ped, lead_model(lead), items, edit.clone())
            } else {
                looks::restore(g, items, edit.clone())
            };
            match res {
                Ok(()) => {
                    zrox::log!("character swap: restoring {}'s own outfit ({} items, try {})", lead_name(lead), count, tries);
                    submitted = true;
                    return Ok(Flow::Continue);
                }
                Err(e) => {
                    zrox::log!("character swap: could not restore {}'s own outfit: {e}", lead_name(lead));
                    if tries < 3 {
                        next_try = now + 500;
                        return Ok(Flow::Continue);
                    }
                }
            }
        }
        // Fallback: if restoring the saved lead outfit failed, allow `take_off()` to put on default look.
        g.set_swap_skip_next_dress(lead, false);
        g.set_swap_bypass_way_back(lead, false);
        RESTORING_LEAD[lead].store(false, Ordering::Release);
        Ok(Flow::Stop)
    });
}

/// Finds a validated pre-swap outfit saved for `lead` (clearing any corrupted NPC outfit entry).
fn valid_saved_lead_outfit(g: &Game<'_>, lead: usize) -> Option<String> {
    let lead_k = key(lead, LEAD_OUTFIT);
    if let Some(s) = g.store().get(&lead_k).filter(|s| !s.is_empty()) {
        let items = parse_item_list(&s);
        if is_valid_lead_outfit(g, lead, &items) {
            return Some(s);
        }
        zrox::log!("character swap: discarding polluted saved lead outfit for {}", lead_name(lead));
        let _ = g.store().remove(&lead_k);
    }
    let fallback_key = format!("outfit.{:016x}", lead_model(lead).hash());
    if let Some(s) = g.store().get(&fallback_key).filter(|s| !s.is_empty()) {
        let items = parse_item_list(&s);
        if is_valid_lead_outfit(g, lead, &items) {
            return Some(s);
        }
    }
    None
}

/// Restores `lead`'s saved own outfit after reverting from a Character Swap or Model Changer swap.
/// Returns `true` when a valid saved outfit restore was started.
fn watch_restore_lead_outfit(g: &Game<'_>, lead: usize, direct: bool, edit: looks::EditState) -> bool {
    if let Some(outfit) = valid_saved_lead_outfit(g, lead) {
        watch_restore_lead_outfit_items(g, lead, outfit, direct, edit);
        true
    } else {
        false
    }
}

/// VITrainer takes over Character Swap when a non-default playable NPC is active:
/// suspends BBC's `character-swap.ini` (when BBC is loaded, remembering if it was on) and installs
/// VITrainer hooks.
fn vitrainer_take_over(g: &Game<'_>) -> Result<()> {
    if zrox::__private::rt::bbc_compat::is_bbc_present()
        && zrox::__private::rt::bbc_compat::bbc_character_swap_ini_on() == Some(true)
    {
        let _ = g.store().set(BBC_WAS_ON_KEY, true);
        zrox::__private::rt::bbc_compat::set_bbc_character_swap_ini(false);
    }
    g.character_swap_install()
}

/// Yields Character Swap back to BBC when both leads are set to default (Jason/Lucia) or off
/// AND BBC (`bbc_mods.dll`) is actually loaded. When BBC is not loaded, keeps VITrainer's hooks
/// installed so `lucia_way_back` / `jason_way_back` continue blocking stale startup-NPC wardrobe
/// outfits.
fn bbc_take_over(g: &Game<'_>, immediate_uninstall: bool) {
    if !zrox::__private::rt::bbc_compat::is_bbc_present() {
        return;
    }
    let bbc_was_on = g.store().get_bool(BBC_WAS_ON_KEY).unwrap_or(false);
    if bbc_was_on {
        zrox::__private::rt::bbc_compat::set_bbc_character_swap_ini(true);
        let _ = g.store().remove(BBC_WAS_ON_KEY);
    }
    // Its own swap being off, VITrainer's hooks stay: they keep both leads in their own looks.
    let has_bbc_swap = bbc_was_on || zrox::__private::rt::bbc_compat::bbc_character_swap_ini_on() == Some(true);
    if !has_bbc_swap || !g.character_swap_installed() {
        return;
    }
    if immediate_uninstall {
        g.character_swap_uninstall();
        zrox::log!("character swap: default leads active — BBC mod takes over");
    } else {
        // Wait for VITrainer's `CHARACTER_FRAME_CALL` hook to finish `take_off()` and for the
        // lead's own pre-swap outfit to finish restoring before releasing hooks.
        let started = g.now_ms();
        g.every(250, move |g| {
            if any_npc_swapped(g) || !g.character_swap_installed() {
                return Ok(Flow::Stop);
            }
            let elapsed = g.now_ms().saturating_sub(started);
            let pending_revert = g.character_swap_pending_revert();
            let restoring = RESTORING_LEAD[LUCIA].load(Ordering::Acquire)
                || RESTORING_LEAD[JASON].load(Ordering::Acquire);
            if (pending_revert && elapsed < 12_000) || (restoring && elapsed < 18_000) || elapsed < 600 {
                return Ok(Flow::Continue);
            }
            g.character_swap_uninstall();
            zrox::log!("character swap: default leads active — BBC mod takes over");
            Ok(Flow::Stop)
        });
    }
}

/// The pieces of `wanted` that aren't among `worn`. A piece the game never lists, such as makeup, is
/// not counted, and one that goes on by itself matches in any variant.
pub(crate) fn not_on(worn: &[Item], wanted: &[Item]) -> Vec<Item> {
    wanted
        .iter()
        .copied()
        .filter(|&item| {
            !crate::wardrobe_piece::is_non_readback_overlay(item.hash)
                && !worn.iter().any(|&w| crate::ward_item_key(w) == crate::ward_item_key(item)
                    || (w.hash == item.hash && crate::reference_data::appearance(item.hash).is_some()))
        })
        .collect()
}

pub(crate) fn note_missing(what: &str, missing: &[Item], of: usize) {
    if missing.is_empty() {
        return;
    }
    let names: Vec<String> = missing.iter().take(12).map(|i| format!("{} ({:08x}:{:08x})", crate::item_label(i.hash), i.hash, i.variant)).collect();
    zrox::log!("character swap: {what}: {} of {of} piece(s) didn't go on: {}", missing.len(), names.join(", "));
}

/// After a saved look went on without some of its pieces: what is worn now isn't saved over it
/// until something changes.
fn keep_saved_look(g: &Game<'_>, lead: usize, model: u64) {
    if let Some(base) = g.player().ok().and_then(|me| me.worn_items(g).ok()) {
        let native_rev = crate::wardrobe_piece::native_revision();
        *LAST_SNAPSHOT.lock() = Some(SnapshotCache { lead, swapped: model, native_rev, base });
    }
}

/// Has the clothes of a saved look loaded while the character itself is still on its way, so they
/// go on right after. Lets go of them once the look is on or another one is chosen.
fn stream_ahead(g: &Game<'_>, lead: usize, items: &[Item]) {
    let generation = OUTFIT_GENERATION[lead].load(Ordering::Acquire);
    let mut started = false;
    looks::stream_ahead(g, items.to_vec(), move |_| {
        let restoring = RESTORING[lead].load(Ordering::Acquire);
        started |= restoring;
        OUTFIT_GENERATION[lead].load(Ordering::Acquire) == generation && (restoring || !started)
    });
}

/// Snapshots the currently worn clothes of either an active swapped NPC (for restart persistence)
/// or a default lead (so restoring original character brings back the exact pre-swap outfit).
pub fn snapshot_clothes(g: &Game<'_>, force_save: bool) {
    let model = if g.character_swap_on() { chosen_model(g, LUCIA) } else { 0 };
    let _ = zrox::bbc_mods::set_switch(&format!("wardrobe.identity.{model:016x}"), true);
    // The native wardrobe can temporarily redress the player until its exit request settles.
    if zrox::bbc_mods::get_switch("wardrobe.transition") == Some(true) { return; }
    if !g.player_model_changed() {
        if let Some(lead) = playing(g) {
            let model = if g.character_swap_on() { chosen_model(g, lead) } else { 0 };
            let native_rev = crate::wardrobe_piece::native_revision();
            if let Ok(me) = g.player() {
                if let Ok(base) = me.worn_items(g) {
                    let unchanged = !force_save
                        && LAST_SNAPSHOT.lock().as_ref().is_some_and(|c| {
                            c.lead == lead
                                && c.swapped == model
                                && c.native_rev == native_rev
                                && same_item_set(&c.base, &base)
                        });
                    if !unchanged {
                        if model == 0 {
                            if !g.character_swap_pending_revert()
                                && !RESTORING_LEAD[lead].load(Ordering::Acquire)
                                && is_valid_lead_outfit(g, lead, &base)
                            {
                                let items = crate::lead_looks::current(lead, 0)
                                    .unwrap_or_else(|| crate::wardrobe_piece::worn_with_base(&me, base.clone()));
                                if is_valid_lead_outfit(g, lead, &items) {
                                    let list = item_list(&items);
                                    let k = key(lead, LEAD_OUTFIT);
                                    if g.store().get(&k).as_deref() != Some(list.as_str()) {
                                        let _ = g.store().set(&k, &list);
                                        zrox::log!("character swap: remembered {}'s own outfit ({} items)", lead_name(lead), items.len());
                                    }
                                    *LAST_SNAPSHOT.lock() = Some(SnapshotCache { lead, swapped: 0, native_rev, base });
                                }
                            }
                        } else if !RESTORING[lead].load(Ordering::Acquire) && ready(g, lead) {
                            if !base.is_empty() && has_intact_body(g, lead_model(lead), Some(Model::from_hash(model)), &base) {
                                let items = if let Some(kept) = crate::lead_looks::current(lead, model) { kept }
                                    else if g.store().get(&key(lead, COPIED_BODY)).is_some() { base.clone() }
                                    else { crate::wardrobe_piece::worn_with_base(&me, base.clone()) };
                                let list = item_list(&items);
                                let model_hex = format!("{model:016x}");
                                let outfit_k = key(lead, SAVED_OUTFIT);
                                let model_k = key(lead, SAVED_OUTFIT_MODEL);
                                // Guard against a late post-load save-file reset overwriting an
                                // already-saved custom outfit with the NPC's unmodified default look
                                // during the first 15 seconds of a session.
                                let existing_same_model = g.store().get(&model_k).as_deref() == Some(model_hex.as_str())
                                    && g.store().get(&outfit_k).is_some_and(|s| !s.is_empty());
                                let default_pieces = g.swap_wearing_pieces(lead);
                                let looks_like_default = !default_pieces.is_empty()
                                    && items.len() <= default_pieces.len() + 2
                                    && default_pieces.iter().filter(|&&h| base.iter().any(|w| w.hash == h)).count() * 10
                                        >= default_pieces.len() * 9;
                                if !force_save && existing_same_model && looks_like_default && g.now_ms() < 15_000 {
                                    *LAST_SNAPSHOT.lock() = Some(SnapshotCache { lead, swapped: model, native_rev, base });
                                } else if g.store().get(&outfit_k).as_deref() != Some(list.as_str())
                                    || g.store().get(&model_k).as_deref() != Some(model_hex.as_str())
                                {
                                    let _ = g.store().set(&outfit_k, &list);
                                    let _ = g.store().set(&model_k, &model_hex);
                                    zrox::log!(
                                        "character swap: saved {}'s clothes ({} items)",
                                        lead_name(lead),
                                        items.len()
                                    );
                                    *LAST_SNAPSHOT.lock() = Some(SnapshotCache { lead, swapped: model, native_rev, base });
                                } else {
                                    *LAST_SNAPSHOT.lock() = Some(SnapshotCache { lead, swapped: model, native_rev, base });
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    if force_save {
        let _ = g.store().save();
    }
}

/// Called on game shutdown (`on_unload`): captures the swapped character's exact clothes and
/// flushes settings to disk.
pub fn on_unload(g: &Game<'_>) {
    snapshot_clothes(g, true);
}

/// Ensures an active swapped adult character spawns with both nipples and genitalia (Vagina for
/// women, Penis for men), waiting for the swap look to settle and holding any borrowed population
/// wardrobes loaded for the duration of the swap.
fn watch_swap_anatomy(g: &Game<'_>, lead: usize, model: u64, edit: looks::EditState) {
    if model == 0 {
        return;
    }
    let started = g.now_ms();
    let generation = OUTFIT_GENERATION[lead].load(Ordering::Acquire);
    let mut ready_since: Option<u64> = None;
    g.every(50, move |g| {
        if OUTFIT_GENERATION[lead].load(Ordering::Acquire) != generation || !g.character_swap_on() || chosen_model(g, lead) != model {
            return Ok(Flow::Stop);
        }
        let now = g.now_ms();
        if now.saturating_sub(started) >= 20_000 {
            return Ok(Flow::Stop);
        }
        if playing(g) != Some(lead)
            || !ready(g, lead)
            || g.character_swap_pending_apply(lead)
            || is_restoring(g)
            || edit.get().pending
            || !g.player().is_ok_and(|ped| ped.ready_to_render().unwrap_or(false))
        {
            ready_since = None;
            return Ok(Flow::Continue);
        }
        let settled = *ready_since.get_or_insert(now);
        if now.saturating_sub(settled) < 100 {
            return Ok(Flow::Continue);
        }
        let Ok(me) = g.player() else { return Ok(Flow::Continue) };
        let Ok(base) = me.worn_items(g) else { return Ok(Flow::Continue) };
        if base.is_empty() || !has_intact_body(g, lead_model(lead), Some(Model::from_hash(model)), &base) {
            return Ok(Flow::Continue);
        }
        let full = crate::wardrobe_piece::worn_with_base(&me, base);
        let Some(plan) = crate::npc_clothes::swap_anatomy_plan_for_restore(g, &me, Model::from_hash(model), lead == LUCIA, &full) else {
            return Ok(Flow::Stop);
        };
        let add_count = plan.items_to_add.len();
        let need_stream = plan
            .items_to_add
            .iter()
            .any(|it| !g.item_wardrobe_info(it.hash).exists);
        let mut merged = full;
        if !plan.items_to_remove.is_empty() {
            merged.retain(|it| !plan.items_to_remove.contains(&it.hash));
        }
        merged.extend(plan.items_to_add);
        for &owner in &plan.owner_models {
            let _ = looks::hold_donor_model(g, owner);
        }
        let wait_donors = if need_stream { plan.owner_models } else { Vec::new() };
        looks::quietly(&edit);
        match looks::restore_with_donors(g, merged, wait_donors, edit.clone()) {
            Ok(()) => {
                zrox::log!(
                    "character swap: attached {} anatomy piece(s) for {} ({:016x})",
                    add_count,
                    lead_name(lead),
                    model
                );
            }
            Err(e) => zrox::log!("character swap: couldn't attach anatomy: {e}"),
        }
        Ok(Flow::Stop)
    });
}

fn watch_saved_outfit(g: &Game<'_>, lead: usize, model: u64, outfit: String, edit: looks::EditState) {
    let generation = OUTFIT_GENERATION[lead].load(Ordering::Acquire);
    let target_items = parse_item_list(&outfit);
    if target_items.is_empty() {
        RESTORING[lead].store(false, Ordering::Release);
        watch_swap_anatomy(g, lead, model, edit);
        return;
    }
    RESTORING[lead].store(true, Ordering::Release);
    let mut ready_since: Option<u64> = None;
    let mut submitted = false;
    let mut submitted_at = 0u64;
    let mut verified_since: Option<u64> = None;
    let mut verify_start = 0u64;
    let mut expected_rev: Option<u32> = None;
    let mut retries: u8 = 0;
    let mut next_retry_at = 0u64;
    let boot_started = g.now_ms();
    let model_id = Model::from_hash(model);
    let saved_hair: Vec<Item> = target_items.iter().copied()
        .filter(|item| crate::wardrobe::Entry::worn(g, model_id, *item).is_hairstyle())
        .collect();
    stream_ahead(g, lead, &target_items);

    g.every(100, move |g| {
        if OUTFIT_GENERATION[lead].load(Ordering::Acquire) != generation { return Ok(Flow::Stop); }
        if model == 0 || !g.character_swap_on() || chosen_model(g, lead) != model {
            RESTORING[lead].store(false, Ordering::Release);
            return Ok(Flow::Stop);
        }
        let now = g.now_ms();

        // Phase 1: waiting for our submitted `looks::restore` call to finish.
        if submitted {
            let status = edit.get();
            if status.pending && now.saturating_sub(submitted_at) < 12_000 {
                return Ok(Flow::Continue);
            }
            submitted = false;
            expected_rev = Some(status.revision);
            if verify_start == 0 {
                verify_start = now;
            }
            verified_since = Some(now);
            return Ok(Flow::Continue);
        }

        // Phase 2: post-restore verification window — catches GTA VI's late post-load save-file
        // dress (~2-6s after boot) that would otherwise trigger `Lead::worn` and reset the swapped
        // character back to their default outfit.
        if let Some(rev) = expected_rev {
            let status = edit.get();
            // User intentionally changed clothes in the menu: stop guarding immediately.
            if status.revision != rev {
                RESTORING[lead].store(false, Ordering::Release);
                return Ok(Flow::Stop);
            }
            if status.pending {
                return Ok(Flow::Continue);
            }
            let elapsed_verify = now.saturating_sub(verify_start);
            let elapsed_boot = now.saturating_sub(boot_started);
            if playing(g) == Some(lead) && ready(g, lead) {
                if let Ok(me) = g.player() {
                    if let Ok(base) = me.worn_items(g) {
                        let worn = crate::wardrobe_piece::worn_with_base(&me, base);
                        let missing = not_on(&worn, &target_items);
                        let matched = target_items.len() - missing.len();
                        let hair_ready = not_on(&worn, &saved_hair).is_empty();
                        let matches_saved = !worn.is_empty() && missing.is_empty();
                        if !matches_saved {
                            verified_since = None;
                            if retries < 4 && now >= next_retry_at {
                                retries += 1;
                                next_retry_at = now + 700;
                                let _ = sync_runtime_body(g, lead, &target_items);
                                looks::quietly(&edit);
                                match looks::restore(g, target_items.clone(), edit.clone()) {
                                    Ok(()) => {
                                        zrox::log!(
                                            "character swap: re-applying saved look for {} ({}/{} matched, hair ready: {}, retry {})",
                                            lead_name(lead),
                                            matched,
                                            target_items.len(),
                                            hair_ready,
                                            retries
                                        );
                                        submitted = true;
                                        submitted_at = now;
                                        return Ok(Flow::Continue);
                                    }
                                    Err(e) => zrox::log!(
                                        "character swap: retry {} for {} saved clothes failed: {e}",
                                        retries,
                                        lead_name(lead)
                                    ),
                                }
                            }
                        } else {
                            let steady_since = *verified_since.get_or_insert(now);
                            // Held steady for 5s AND past the 9s post-load window (or 14s max).
                            if (now.saturating_sub(steady_since) >= 5_000 && elapsed_boot >= 9_000)
                                || elapsed_verify >= 14_000
                            {
                                RESTORING[lead].store(false, Ordering::Release);
                                watch_swap_anatomy(g, lead, model, edit.clone());
                                return Ok(Flow::Stop);
                            }
                        }
                    }
                }
            }
            if elapsed_verify >= 16_000 {
                RESTORING[lead].store(false, Ordering::Release);
                if let Some(worn) = g.player().ok().and_then(|me| crate::wardrobe_piece::worn(g, &me).ok()) {
                    let missing = not_on(&worn, &target_items);
                    if !missing.is_empty() {
                        note_missing("saved clothes", &missing, target_items.len());
                        keep_saved_look(g, lead, model);
                    }
                }
                watch_swap_anatomy(g, lead, model, edit.clone());
                return Ok(Flow::Stop);
            }
            return Ok(Flow::Continue);
        }

        // Phase 0: wait for swap character to be active and settled before initial restore.
        if playing(g) != Some(lead)
            || !ready(g, lead)
            || !g.player().is_ok_and(|ped| ped.ready_to_render().unwrap_or(false))
        {
            ready_since = None;
            return Ok(Flow::Continue);
        }
        let settled = *ready_since.get_or_insert(now);
        if edit.get().pending || now.saturating_sub(settled) < 200 {
            return Ok(Flow::Continue);
        }
        let count = target_items.len();
        let _ = sync_runtime_body(g, lead, &target_items);
        match looks::restore(g, target_items.clone(), edit.clone()) {
            Ok(()) => {
                zrox::log!(
                    "character swap: restoring saved clothes for {} ({} items)",
                    lead_name(lead),
                    count
                );
                submitted = true;
                submitted_at = now;
                return Ok(Flow::Continue);
            }
            Err(e) => {
                zrox::log!(
                    "character swap: could not restore saved clothes for {}: {e}",
                    lead_name(lead)
                );
                if retries < 3 && now >= next_retry_at {
                    retries += 1;
                    next_retry_at = now + 700;
                    return Ok(Flow::Continue);
                }
            }
        }
        RESTORING[lead].store(false, Ordering::Release);
        watch_swap_anatomy(g, lead, model, edit.clone());
        Ok(Flow::Stop)
    });
}

/// At the start: the saved choices go to the engine. When a non-default NPC is saved, VITrainer
/// takes over and restores that character with its exact saved clothes; when both leads are default
/// (Jason/Lucia), BBC Character Swap takes over.
pub fn start(g: &Game<'_>, edit: looks::EditState) {
    for lead in [LUCIA, JASON] {
        RESTORING[lead].store(false, Ordering::Release);
        // A child saved by an earlier version: the lead is themselves again.
        let (model, name) = chosen(g, lead);
        if model != 0 && named_like_child(&name) {
            for k in ["model", "name", "look", "swapped", NEARBY_OUTFIT, SAVED_OUTFIT, SAVED_OUTFIT_MODEL, COPIED_BODY] {
                let _ = g.store().remove(&key(lead, k));
            }
            zrox::log!("character swap: {} plays as themselves again (a child was chosen before)", lead_name(lead));
        }
        push(g, lead);
    }
    // Swap Places is no longer offered: always off.
    if g.store().get(PLACES_KEY).is_some() {
        let _ = g.store().remove(PLACES_KEY);
    }
    g.set_swap_places(false);
    let bbc_present = zrox::__private::rt::bbc_compat::is_bbc_present();
    zrox::log!(
        "bbc compat: {}",
        if bbc_present {
            "bbc_mods.dll detected — BBC compatibility active"
        } else {
            "bbc_mods.dll not present — running standalone"
        }
    );
    g.set_own_gear(g.store().get_bool(OWN_GEAR_KEY).unwrap_or(false));
    let on = g.store().get_bool(ON_KEY).unwrap_or(true);
    g.set_character_swap(on);
    if any_npc_swapped(g) {
        let _ = vitrainer_take_over(g);
    } else if bbc_present && zrox::__private::rt::bbc_compat::bbc_character_swap_ini_on() == Some(true) {
        bbc_take_over(g, true);
    } else {
        // Always install lightweight dress observation hooks when BBC isn't owning Character Swap
        // so `INITIAL_GAME_OUTFIT` and `outfit_entered` track GTA VI's internal outfit deltas for
        // default leads as well as swapped characters.
        let _ = g.character_swap_install();
    }
    crate::lead_looks::start(g, [LUCIA, JASON].map(|lead| {
        let model = if on { chosen_model(g, lead) } else { 0 };
        let same = g.store().get(&key(lead, SAVED_OUTFIT_MODEL)).as_deref() == Some(format!("{model:016x}").as_str());
        g.store().get(&key(lead, SAVED_OUTFIT)).filter(|s| model != 0 && same && !s.is_empty()).map(|s| (model, s))
    }));
    for lead in [LUCIA, JASON] {
        if on && resume_copied_outfit(g, lead, edit.clone()) { continue; }
        if let Some(outfit) = g.store().get(&key(lead, NEARBY_OUTFIT)) {
            watch_nearby_outfit(g, lead, outfit, edit.clone());
            continue;
        }
        let model = chosen_model(g, lead);
        if on && model != 0 {
            let model_hex = format!("{model:016x}");
            let saved_model = g.store().get(&key(lead, SAVED_OUTFIT_MODEL));
            let saved_outfit = g.store().get(&key(lead, SAVED_OUTFIT));
            if saved_model.as_deref() == Some(model_hex.as_str()) {
                if let Some(outfit) = saved_outfit.filter(|s| !s.is_empty()) {
                    watch_saved_outfit(g, lead, model, outfit, edit.clone());
                    continue;
                }
            }
            watch_swap_anatomy(g, lead, model, edit.clone());
        }
    }
    // Keep the swapped character's exact clothes saved periodically so even a hard exit keeps them.
    g.every(3_000, |g| {
        looks::keep_known(g);
        snapshot_clothes(g, false);
        Ok(Flow::Continue)
    });
    // A new choice of character shows as soon as its files are in.
    g.every(1, |g| {
        g.character_swap_sync();
        Ok(Flow::Continue)
    });
}

/// The lead `model` goes on: by its build, else the lead being played.
pub fn lead_for(g: &Game<'_>, model: Model, asset: &str) -> Result<usize> {
    if crate::model_changer::named_label(model).is_some_and(|n| named_like_child(&n)) {
        return Err(Error::Refused("Jason and Lucia can only play as grown-up people"));
    }
    match build_of(model, asset) {
        Ok(Some(lead)) => Ok(lead),
        Ok(None) => Err(Error::Refused("Jason and Lucia can only play as grown-up people")),
        Err(()) => playing(g).ok_or(Error::Refused("this model's build isn't known: play as Jason or Lucia to pick who wears it")),
    }
}

/// `lead` plays as `model` from now on (its first look), with Character Swap on.
pub fn wear(g: &Game<'_>, lead: usize, model: Model, name: &str, edit: looks::EditState) -> Result<()> {
    wear_look(g, lead, model, 0, name, &[], edit)
}

/// `lead` plays as `model` in outfit variant `look` (from 0), with Character Swap on.
/// When `items` is non-empty and the lead is already on the same `(model, look)`, restores those
/// exact variant pieces immediately (so re-selecting Outfit 1 replaces custom clothes).
pub fn wear_look(
    g: &Game<'_>,
    lead: usize,
    model: Model,
    look: usize,
    name: &str,
    items: &[Item],
    edit: looks::EditState,
) -> Result<()> {
    wear_look_inner(g, lead, model, look, name, items, edit, true, true, true)
}

#[allow(clippy::too_many_arguments)]
fn wear_look_inner(
    g: &Game<'_>,
    lead: usize,
    model: Model,
    look: usize,
    name: &str,
    items: &[Item],
    edit: looks::EditState,
    apply_default_look: bool,
    ensure_anatomy: bool,
    save_store: bool,
) -> Result<()> {
    OUTFIT_GENERATION[lead].fetch_add(1, Ordering::AcqRel);
    zrox::bbc_mods::clear_naked_guard();
    if model == lead_model(lead) {
        return be_self(g, lead, edit);
    }
    if named_like_child(name) {
        return Err(Error::Refused("Jason and Lucia can only play as grown-up people"));
    }
    crate::lead_looks::forget(g, lead, true);
    // Capture the lead's own outfit right before swapping away from them so restoring brings it back.
    capture_lead_outfit(g, lead);
    RESTORING_LEAD[lead].store(false, Ordering::Release);
    vitrainer_take_over(g)?;
    let prev_model = chosen_model(g, lead);
    let prev_look = look_of(g, lead);
    let was_on = g.character_swap_on();
    let store = g.store();
    store.set(&key(lead, "model"), format!("{:016x}", model.hash()))?;
    store.set(&key(lead, "name"), name)?;
    store.set(&key(lead, "look"), look)?;
    store.set(&key(lead, "swapped"), true)?;
    store.remove(&key(lead, NEARBY_OUTFIT));
    RESTORING[lead].store(false, Ordering::Release);
    store.remove(&key(lead, SAVED_OUTFIT));
    store.remove(&key(lead, SAVED_OUTFIT_MODEL));
    store.remove(&key(lead, COPIED_BODY));
    let mut worn = worn_list(g, lead);
    if !worn.contains(&model.hash()) {
        worn.push(model.hash());
        let list: Vec<String> = worn.iter().map(|k| format!("{k:016x}")).collect();
        store.set(&key(lead, "worn"), list.join(","))?;
    }
    store.set(ON_KEY, true)?;
    if save_store {
        let _ = store.save();
    }
    push(g, lead);
    g.set_swap_skip_next_dress(lead, !apply_default_look);
    g.set_character_swap(true);
    g.character_swap_sync();
    // Playing as a model of the Model Changer: back to the lead, who then wears the character.
    if g.player_model_changed() {
        g.restore_player_model()?;
    } else if apply_default_look
        && !items.is_empty()
        && was_on
        && prev_model == model.hash()
        && prev_look == look
        && playing(g) == Some(lead)
    {
        let _ = looks::restore(g, items.to_vec(), edit.clone());
    }
    if ensure_anatomy {
        watch_swap_anatomy(g, lead, model.hash(), edit);
    }
    let who = lead_name(lead);
    if playing(g).is_none_or(|now| now == lead) {
        say(g, &format!("{who} plays as {name}"));
    } else {
        say(g, &format!("{who} plays as {name} (shows when you play as {who})"));
    }
    Ok(())
}

pub fn wear_nearby(g: &Game<'_>, lead: usize, model: Model, name: &str, items: &[Item], edit: looks::EditState) -> Result<()> {
    let custom = !items.is_empty() && model != lead_model(lead);
    // Fast path: already actively swapped to this exact NPC model — skip forcing a default-look
    // dress cycle and apply the saved look + anatomy directly in one pass.
    if custom
        && !named_like_child(name)
        && g.character_swap_on()
        && chosen_model(g, lead) == model.hash()
        && playing(g) == Some(lead)
        && !g.player_model_changed()
        && ready(g, lead)
        && !g.character_swap_pending_apply(lead)
    {
        if let Ok(ped) = g.player() {
            OUTFIT_GENERATION[lead].fetch_add(1, Ordering::AcqRel);
            zrox::bbc_mods::clear_naked_guard();
            RESTORING[lead].store(false, Ordering::Release);
            let outfit = item_list(items);
            let store = g.store();
            store.set(&key(lead, "name"), name)?;
            store.remove(&key(lead, NEARBY_OUTFIT));
            store.remove(&key(lead, COPIED_BODY));
            store.set(&key(lead, SAVED_OUTFIT), &outfit)?;
            store.set(&key(lead, SAVED_OUTFIT_MODEL), format!("{:016x}", model.hash()))?;
            let _ = store.save();
            let _ = sync_runtime_body(g, lead, items);
            crate::npc_clothes::restore_with_anatomy(g, &ped, model, items.to_vec(), edit)?;
            say(g, &format!("{} plays as {name}", lead_name(lead)));
            return Ok(());
        }
    }
    // Always let `CHARACTER_DRESS_WRAPPER` (`put_on`) run first so the game's internal wardrobe
    // and clothing-store base outfit switches to `model` (instead of staying on the startup NPC),
    // then `watch_nearby_outfit` applies the exact saved clothes once `pending_apply` clears.
    wear_look_inner(g, lead, model, 0, name, &[], edit.clone(), true, !custom, !custom)?;
    if custom {
        let outfit = item_list(items);
        g.store().set(&key(lead, NEARBY_OUTFIT), &outfit)?;
        g.store().set(&key(lead, SAVED_OUTFIT), &outfit)?;
        g.store().set(&key(lead, SAVED_OUTFIT_MODEL), format!("{:016x}", model.hash()))?;
        let _ = g.store().save();
        watch_nearby_outfit(g, lead, outfit, edit);
        stream_ahead(g, lead, items);
    }
    Ok(())
}

/// Keep a native copy of the live NPC's complete outfit. Applying the game's
/// original collection avoids rebuilding individual items and remapping their variants.
pub fn wear_live_nearby(g: &Game<'_>, lead: usize, ped: &zrox::Ped<'_>, name: &str, edit: looks::EditState) -> Result<()> {
    if edit.get().pending { return Err(Error::Refused("wait for the current appearance change")); }
    let model = ped.model()?;
    let body = crate::physique::capture(ped);
    let snapshot = Outfit::of(g, ped)?;
    let items = snapshot.items(g);
    if items.is_empty() {
        snapshot.release(g);
        return Err(Error::Refused("the person's appearance has not loaded"));
    }
    if model == lead_model(lead) {
        snapshot.release(g);
        return be_self_with_outfit(g, lead, name, items, edit);
    }
    let begin = wear_look_inner(g, lead, model, 0, name, &[], edit.clone(), true, false, false);
    if let Err(error) = begin { snapshot.release(g); return Err(error); }
    if let Err(error) = crate::physique::reset_for_copy(g, lead, model) { snapshot.release(g); return Err(error); }
    let encoded = item_list(&items);
    let pending = key(lead, NEARBY_OUTFIT);
    let store = g.store();
    let stored = store.set(&pending, &encoded)
        .and_then(|_| store.set(&key(lead, SAVED_OUTFIT), &encoded))
        .and_then(|_| store.set(&key(lead, SAVED_OUTFIT_MODEL), format!("{:016x}", model.hash())))
        .and_then(|_| store.set(&key(lead, COPIED_BODY), crate::physique::encode(&body)));
    if let Err(error) = stored { snapshot.release(g); return Err(error); }
    let _ = store.save();
    let _ = sync_runtime_body(g, lead, &items);
    watch_copied_outfit(g, lead, model, items, Some(snapshot), body, String::from(name), edit);
    Ok(())
}

/// Apply the captured collection when the matching protagonist is ready. On a
/// later launch or character switch, reconstruct it using the original native
/// item IDs and variants, never the wardrobe catalog's preferred variants.
fn watch_copied_outfit(g: &Game<'_>, lead: usize, model: Model, items: Vec<Item>, mut snapshot: Option<Outfit>, body: Vec<crate::physique::Dof>, name: String, edit: looks::EditState) {
    let generation = OUTFIT_GENERATION[lead].load(Ordering::Acquire);
    let mut active_since = None;
    let mut ready_since = None;
    let pending = key(lead, NEARBY_OUTFIT);
    // After a restart the pieces come from wardrobes that have to be loaded first.
    let mut donors: Option<(Vec<looks::Donor>, u64)> = None;
    RESTORING[lead].store(playing(g) == Some(lead), Ordering::Release);
    g.every(50, move |g| {
        if OUTFIT_GENERATION[lead].load(Ordering::Acquire) != generation {
            if let Some(outfit) = snapshot.take() { outfit.release(g); }
            return Ok(Flow::Stop);
        }
        if !g.character_swap_on() || chosen_model(g, lead) != model.hash() {
            if let Some(outfit) = snapshot.take() { outfit.release(g); }
            RESTORING[lead].store(false, Ordering::Release);
            return Ok(Flow::Stop);
        }
        if playing(g) != Some(lead) {
            if let Some(outfit) = snapshot.take() { outfit.release(g); }
            RESTORING[lead].store(false, Ordering::Release);
            active_since = None;
            ready_since = None;
            return Ok(Flow::Continue);
        }
        RESTORING[lead].store(true, Ordering::Release);
        let now = g.now_ms();
        if now.saturating_sub(*active_since.get_or_insert(now)) >= 18_000 {
            if let Some(outfit) = snapshot.take() { outfit.release(g); }
            RESTORING[lead].store(false, Ordering::Release);
            say(g, "The NPC appearance did not become ready");
            return Ok(Flow::Stop);
        }
        if !ready(g, lead) || g.character_swap_pending_apply(lead) || edit.get().pending {
            ready_since = None;
            return Ok(Flow::Continue);
        }
        let Ok(me) = g.player() else { return Ok(Flow::Continue) };
        if !me.ready_to_render().unwrap_or(false) { ready_since = None; return Ok(Flow::Continue); }
        if now.saturating_sub(*ready_since.get_or_insert(now)) < 200 { return Ok(Flow::Continue); }
        let outfit = match snapshot.take() {
            Some(outfit) => outfit,
            None => {
                let (from, since) = donors.get_or_insert_with(|| (looks::hold_donors_of(g, &items), now));
                let late = now.saturating_sub(*since) >= 6_000;
                if !late && !looks::donors_ready(from) {
                    return Ok(Flow::Continue);
                }
                let Ok(outfit) = Outfit::new(g) else { return Ok(Flow::Continue) };
                let missing: Vec<Item> = items.iter().copied().filter(|&item| {
                    let _ = g.prepare_item(item);
                    outfit.add(g, item).is_err()
                }).collect();
                if !missing.is_empty() {
                    if !late || missing.len() == items.len() {
                        outfit.release(g);
                        return Ok(Flow::Continue);
                    }
                    note_missing(&name, &missing, items.len());
                }
                outfit
            }
        };
        if let Err(error) = looks::begin(&edit) {
            outfit.release(g);
            RESTORING[lead].store(false, Ordering::Release);
            return Err(error);
        }
        let _ = sync_runtime_body(g, lead, &items);
        let on = outfit.items(g);
        let expected: Vec<Item> = items.iter().copied().filter(|item| on.iter().any(|have| have.hash == item.hash)).collect();
        let done_edit = edit.clone();
        let done_name = name.clone();
        let done_pending = pending.clone();
        let body = body.clone();
        let result = outfit.apply_owned_waiting(g, &me, alloc::vec![crate::npc_body::FEMALE_TAG, crate::npc_body::MALE_TAG],
            zrox::appearance::Wait::FULL,
            move || OUTFIT_GENERATION[lead].load(Ordering::Acquire) == generation,
            move |have| expected.iter().all(|item| have.iter().any(|w| crate::ward_item_key(*w) == crate::ward_item_key(*item))),
            move |g, result| {
                let mut result = result;
                if OUTFIT_GENERATION[lead].load(Ordering::Acquire) == generation {
                    if result.is_ok() {
                        result = g.player().and_then(|ped| crate::physique::apply(&ped, &body));
                        if result.is_ok() {
                            g.store().remove(&done_pending);
                            let _ = g.store().save();
                        }
                    }
                    RESTORING[lead].store(false, Ordering::Release);
                }
                match result {
                    Ok(()) => looks::finish(g, &done_edit, &format!("Copied {done_name}'s appearance")),
                    Err(zrox::appearance::REPLACED) => looks::finish(g, &done_edit, ""),
                    Err(error) => looks::finish(g, &done_edit, &format!("Couldn't copy {done_name}'s appearance ({error})")),
                }
                Ok(())
            });
        if let Err(error) = result {
            RESTORING[lead].store(false, Ordering::Release);
            looks::finish(g, &edit, &format!("Couldn't copy {name}'s appearance ({error})"));
        }
        Ok(Flow::Stop)
    });
}

fn resume_copied_outfit(g: &Game<'_>, lead: usize, edit: looks::EditState) -> bool {
    let model = chosen_model(g, lead);
    let Some(body) = g.store().get(&key(lead, COPIED_BODY)) else { return false };
    let Some(outfit) = g.store().get(&key(lead, SAVED_OUTFIT)) else { return false };
    if model == 0 || g.store().get(&key(lead, SAVED_OUTFIT_MODEL)).as_deref() != Some(format!("{model:016x}").as_str()) { return false; }
    let items = parse_item_list(&outfit);
    if items.is_empty() { return false; }
    let (_, name) = chosen(g, lead);
    watch_copied_outfit(g, lead, Model::from_hash(model), items, None, crate::physique::decode(&body), name, edit);
    true
}

fn watch_nearby_outfit(g: &Game<'_>, lead: usize, outfit: String, edit: looks::EditState) {
    let generation = OUTFIT_GENERATION[lead].load(Ordering::Acquire);
    RESTORING[lead].store(true, Ordering::Release);
    let pending = key(lead, NEARBY_OUTFIT);
    let model = chosen_model(g, lead);
    let target_items = parse_item_list(&outfit);
    let mut active_since = None;
    let mut ready_since = None;
    let mut submitted = false;
    let mut submitted_at = 0u64;
    let mut landed_at: Option<u64> = None;
    let mut whole_since: Option<u64> = None;
    let mut retries = 0u8;
    g.every(33, move |g| {
        if OUTFIT_GENERATION[lead].load(Ordering::Acquire) != generation { return Ok(Flow::Stop); }
        if model == 0 || chosen_model(g, lead) != model {
            RESTORING[lead].store(false, Ordering::Release);
            return Ok(Flow::Stop);
        }
        let now = g.now_ms();
        if submitted {
            if edit.get().pending {
                if now.saturating_sub(submitted_at) >= 12_000 {
                    RESTORING[lead].store(false, Ordering::Release);
                    keep_saved_look(g, lead, model);
                    return Ok(Flow::Stop);
                }
                return Ok(Flow::Continue);
            }
            // Every piece has to be on, and stay on for a moment: the game may still put the
            // character's usual look on late.
            let landed = *landed_at.get_or_insert(now);
            if playing(g) != Some(lead) || target_items.is_empty() {
                RESTORING[lead].store(false, Ordering::Release);
                return Ok(Flow::Stop);
            }
            let Some(me) = g.player().ok() else { return Ok(Flow::Continue) };
            let Ok(worn) = crate::wardrobe_piece::worn(g, &me) else { return Ok(Flow::Continue) };
            let missing = not_on(&worn, &target_items);
            if missing.is_empty() {
                if now.saturating_sub(*whole_since.get_or_insert(now)) >= 600 {
                    RESTORING[lead].store(false, Ordering::Release);
                    return Ok(Flow::Stop);
                }
                return Ok(Flow::Continue);
            }
            whole_since = None;
            if now.saturating_sub(landed) < 200 {
                return Ok(Flow::Continue);
            }
            if retries < 3 {
                retries += 1;
                landed_at = None;
                submitted_at = now;
                looks::quietly(&edit);
                let _ = crate::npc_clothes::restore_with_anatomy(g, &me, Model::from_hash(model), target_items.clone(), edit.clone());
                return Ok(Flow::Continue);
            }
            note_missing("saved look", &missing, target_items.len());
            RESTORING[lead].store(false, Ordering::Release);
            keep_saved_look(g, lead, model);
            return Ok(Flow::Stop);
        }
        if g.store().get(&pending).as_deref() != Some(outfit.as_str()) {
            RESTORING[lead].store(false, Ordering::Release);
            return Ok(Flow::Stop);
        }
        if !g.character_swap_on() || playing(g) != Some(lead) {
            active_since = None;
            ready_since = None;
            return Ok(Flow::Continue);
        }
        let first = *active_since.get_or_insert(now);
        if now.saturating_sub(first) >= 8_000 {
            g.store().remove(&pending);
            RESTORING[lead].store(false, Ordering::Release);
            say(g, "The NPC outfit couldn't load on the protagonist");
            return Ok(Flow::Stop);
        }
        if !ready(g, lead) || g.character_swap_pending_apply(lead) {
            ready_since = None;
            return Ok(Flow::Continue);
        }
        if !g.player().is_ok_and(|ped| ped.ready_to_render().unwrap_or(false)) {
            ready_since = None;
            return Ok(Flow::Continue);
        }
        let settled = *ready_since.get_or_insert(now);
        if edit.get().pending || now.saturating_sub(settled) < 50 {
            return Ok(Flow::Continue);
        }
        g.store().remove(&pending);
        if !target_items.is_empty() {
            let _ = sync_runtime_body(g, lead, &target_items);
            let res = if let Ok(me) = g.player() {
                crate::npc_clothes::restore_with_anatomy(
                    g,
                    &me,
                    Model::from_hash(model),
                    target_items.clone(),
                    edit.clone(),
                )
            } else {
                looks::restore(g, target_items.clone(), edit.clone())
            };
            if let Err(e) = res {
                RESTORING[lead].store(false, Ordering::Release);
                return Err(e);
            }
            submitted = true;
            submitted_at = now;
            return Ok(Flow::Continue);
        }
        RESTORING[lead].store(false, Ordering::Release);
        Ok(Flow::Stop)
    });
}

/// `lead` is themselves again and wears `items` (used when loading a Saved Character of Lucia or
/// Jason without replacing the ped or losing phone/money/weapons).
pub fn be_self_with_outfit(g: &Game<'_>, lead: usize, name: &str, items: Vec<Item>, edit: looks::EditState) -> Result<()> {
    OUTFIT_GENERATION[lead].fetch_add(1, Ordering::AcqRel);
    zrox::bbc_mods::clear_naked_guard();
    let was_swapped = chosen_model(g, lead) != 0;
    crate::lead_looks::forget(g, lead, true);
    if !items.is_empty() {
        crate::lead_looks::forget(g, lead, false);
    }
    RESTORING[lead].store(false, Ordering::Release);
    g.store().set(&key(lead, "model"), "0")?;
    g.store().set(&key(lead, "look"), 0)?;
    g.store().remove(&key(lead, NEARBY_OUTFIT));
    g.store().remove(&key(lead, SAVED_OUTFIT));
    g.store().remove(&key(lead, SAVED_OUTFIT_MODEL));
    g.store().remove(&key(lead, COPIED_BODY));
    // Always run `take_off()` (`CHARACTER_DRESS_WRAPPER(own_look)`) so the game's internal
    // wardrobe & clothing-store base resets from the startup/swapped NPC back to the lead.
    g.set_swap_skip_next_dress(lead, false);
    push(g, lead);
    g.character_swap_sync();
    if g.player_model_changed() {
        g.restore_player_model()?;
    }
    if !items.is_empty() {
        let list = item_list(&items);
        if is_valid_lead_outfit(g, lead, &items) {
            let _ = g.store().set(&key(lead, LEAD_OUTFIT), &list);
        }
        if was_swapped || g.player_model_changed() || playing(g) != Some(lead) {
            watch_restore_lead_outfit_items(g, lead, list, false, edit);
        } else if let Ok(ped) = g.player() {
            crate::npc_clothes::restore_with_anatomy(g, &ped, lead_model(lead), items, edit)?;
        } else {
            looks::restore(g, items, edit)?;
        }
    }
    if !any_npc_swapped(g) {
        bbc_take_over(g, false);
    }
    let _ = g.store().save();
    say(g, &format!("Playing as {name}"));
    Ok(())
}

/// `lead` is themselves again: resets the game's internal wardrobe/shop base via `take_off()`,
/// then immediately restores the exact outfit they wore before swapping.
pub fn be_self(g: &Game<'_>, lead: usize, edit: looks::EditState) -> Result<()> {
    OUTFIT_GENERATION[lead].fetch_add(1, Ordering::AcqRel);
    zrox::bbc_mods::clear_naked_guard();
    let was_swapped = chosen_model(g, lead) != 0;
    crate::lead_looks::forget(g, lead, true);
    RESTORING[lead].store(false, Ordering::Release);
    g.store().set(&key(lead, "model"), "0")?;
    g.store().set(&key(lead, "look"), 0)?;
    g.store().remove(&key(lead, NEARBY_OUTFIT));
    g.store().remove(&key(lead, SAVED_OUTFIT));
    g.store().remove(&key(lead, SAVED_OUTFIT_MODEL));
    g.store().remove(&key(lead, COPIED_BODY));
    // Always let `take_off()` run so the game's internal wardrobe/shop state switches back to
    // Lucia/Jason instead of staying stuck on the character loaded at startup.
    g.set_swap_skip_next_dress(lead, false);
    push(g, lead);
    g.character_swap_sync();
    if was_swapped {
        let _ = watch_restore_lead_outfit(g, lead, false, edit);
    }
    if !any_npc_swapped(g) {
        bbc_take_over(g, false);
    }
    let _ = g.store().save();
    let who = lead_name(lead);
    say(g, &format!("{who} is {} again", if lead == LUCIA { "herself" } else { "himself" }));
    Ok(())
}

pub fn restore_original(g: &Game<'_>, edit: looks::EditState) -> Result<()> {
    zrox::bbc_mods::clear_naked_guard();
    if g.player_model_changed() {
        let orig_lead = g.original_player_model().and_then(lead_of);
        // Clear any appearance replacement on the parked lead before the game dresses them.
        if let Some(lead) = orig_lead {
            be_self(g, lead, edit.clone())?;
        }
        g.restore_player_model()?;
        if let Some(lead) = orig_lead {
            let _ = watch_restore_lead_outfit(g, lead, false, edit);
        }
        return Ok(());
    }
    let lead = playing(g).ok_or(Error::Refused("the game couldn't identify the active protagonist"))?;
    be_self(g, lead, edit)
}

/// Whether the character `lead` plays as is dressed and ready.
pub fn ready(g: &Game<'_>, lead: usize) -> bool {
    chosen_model(g, lead) != 0 && g.swap_status(lead).0 == State::Ready
}

pub fn set_on(g: &Game<'_>, on: bool, edit: looks::EditState) -> Result<()> {
    let was_on = g.character_swap_on();
    g.store().set(ON_KEY, on)?;
    if on && (chosen_model(g, LUCIA) != 0 || chosen_model(g, JASON) != 0) {
        if let Some(lead) = playing(g) {
            if !was_on && chosen_model(g, lead) != 0 {
                capture_lead_outfit(g, lead);
            }
        }
        g.set_character_swap(true);
        vitrainer_take_over(g)?;
        if !was_on {
            for lead in [LUCIA, JASON] { let _ = resume_copied_outfit(g, lead, edit.clone()); }
        }
    } else {
        if was_on {
            if let Some(lead) = playing(g) {
                if chosen_model(g, lead) != 0 {
                    g.set_swap_skip_next_dress(lead, false);
                }
            }
        }
        g.set_character_swap(false);
        if was_on {
            if let Some(lead) = playing(g) {
                if chosen_model(g, lead) != 0 {
                    let _ = watch_restore_lead_outfit(g, lead, false, edit);
                }
            }
        }
        bbc_take_over(g, false);
    }
    let _ = g.store().save();
    let bbc_present = zrox::__private::rt::bbc_compat::is_bbc_present();
    say(g, &format!("Character Swap: {}", if on {
        "on"
    } else if bbc_present {
        "off: Jason and Lucia are themselves (BBC takes over)"
    } else {
        "off: Jason and Lucia are themselves"
    }));
    Ok(())
}

/// The Character Swap page.
pub fn page(g: &Game<'_>) -> Page {
    let on = g.character_swap_on();
    let hooked = g.character_swap_installed();
    let bbc_present = zrox::__private::rt::bbc_compat::is_bbc_present();
    let (lucia, lucia_name) = chosen(g, LUCIA);
    let (jason, jason_name) = chosen(g, JASON);
    let who = |model: u64, name: String, own: &str| if model == 0 { String::from(own) } else { name };
    let rows = alloc::vec![
        Row::toggle("Character Swap", on).description(if hooked || !on || (lucia == 0 && jason == 0) {
            if bbc_present && any_npc_swapped(g) {
                "Active: VITrainer (playable NPC swap; exact clothes auto-saved across restarts). Reset both leads to default to hand control back to BBC."
            } else if bbc_present && zrox::__private::rt::bbc_compat::has_character_swap_ini() {
                "Active: BBC Mod (default leads). Pick a playable NPC below for VITrainer to take over."
            } else {
                "Jason or Lucia plays as someone else: that person's face, body, hair and outfits, with their own moves, phone, money, missions and cutscenes. Off: both are themselves."
            }
        } else {
            "The game's dressing code is changed by another mod in a way VITrainer can't share. VITrainer.log says which part."
        }),
        Row::submenu("Saved Characters"),
        Row::submenu("Lucia Plays As").detail(who(lucia, lucia_name, "Herself"))
            .description("Pick any woman from the Model Changer's people. The game's wardrobe, barber and shops dress her."),
        Row::submenu("Jason Plays As").detail(who(jason, jason_name, "Himself"))
            .description("Pick any man from the Model Changer's people. The game's wardrobe, barber and shops dress him."),
        Row::action("Lucia As Herself").description("Lucia stops playing as someone else."),
        Row::action("Jason As Himself").description("Jason stops playing as someone else."),
        Row::toggle("Independent Hats, Masks & Vests", g.own_gear())
            .description("On: putting on or taking off a hat, glasses, mask, vest or bag only changes the character you're playing. Off: the other one copies you, as the game does."),
        Row::toggle("Model Changer Uses Character Swap", model_changer_preference(g))
            .description("With both settings enabled, picking a person keeps Jason's or Lucia's inventory, phone and story progress."),
    ];
    Page::new(PAGE, "Character Swap", rows)
}

/// Whether hats, glasses, masks, vests and bags only change on the character being played.
pub fn set_own_gear(g: &Game<'_>, on: bool) -> Result<()> {
    if on {
        // (The hooks are out while bbc_mods.dll runs its own Character Swap.)
        g.character_swap_install()?;
    }
    g.set_own_gear(on);
    g.store().set(OWN_GEAR_KEY, on)?;
    let _ = g.store().save();
    say(g, if on { "Hats, masks and vests: only on who you play" } else { "Hats, masks and vests: the other one copies you" });
    Ok(())
}

/// The row of a page to show again after a change on it.
pub fn refresh(g: &Game<'_>, menu: &mut zrox::menu::Menu) {
    let fresh = page(g);
    if let Some(p) = menu.open_page_mut(PAGE) {
        p.set_rows(fresh.rows);
    }
}

/// Lines for the log at the start: what the saved settings ask for.
pub fn describe(g: &Game<'_>) -> String {
    let (lucia, lucia_name) = chosen(g, LUCIA);
    let (jason, jason_name) = chosen(g, JASON);
    format!(
        "character swap: {}, Lucia as {}, Jason as {}",
        if g.character_swap_on() { "on" } else { "off" },
        if lucia == 0 { "herself" } else { &lucia_name },
        if jason == 0 { "himself" } else { &jason_name },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_other_leads_saved_look_holds_nobody_back() {
        // Lucia plays as someone else, but Jason is played: her look waits for her, his goes on.
        assert!(!waits_for(Some(JASON), [true, false]));
        assert!(waits_for(Some(LUCIA), [true, false]));
        assert!(waits_for(Some(JASON), [false, true]));
        assert!(waits_for(None, [true, false]));
        assert!(!waits_for(None, [false, false]));
    }


    #[test]
    fn people_go_to_the_lead_of_their_build() {
        let mandy = Model::from_hash(0x9546_0bfd_b390_7738);
        let cal = Model::from_hash(0x78b2_6fde_4636_0cd8);
        assert_eq!(build_of(mandy, "cs_mandy"), Ok(Some(LUCIA)));
        assert_eq!(build_of(cal, "cs_cal"), Ok(Some(JASON)));
        assert_eq!(build_of(lead_model(LUCIA), ""), Ok(Some(LUCIA)));
        // Not in the index: the archive name's marker, else not known.
        assert_eq!(build_of(Model::from_hash(1), "s_f_y_unknown_01"), Ok(Some(LUCIA)));
        assert_eq!(build_of(Model::from_hash(2), "g_m_y_unknown_01"), Ok(Some(JASON)));
        assert_eq!(build_of(Model::from_hash(3), "cs_somebody"), Err(()));
        assert_eq!(build_of(Model::from_hash(4), "a_c_dog_01"), Ok(None));
        assert_eq!(build_of(Model::from_hash(5), "cs_tomas_kid"), Ok(None));
        assert!(named_like_child("Tomas Kid") && named_like_child("Arcade Schoolgirl (F)") && named_like_child("Teen #2"));
        assert!(!named_like_child("Kidman") && !named_like_child("Brittney Billysgang") && !named_like_child("Bar Dancer"));
    }

    #[test]
    fn every_indexed_person_has_a_build_and_animals_none() {
        let mut women = 0;
        let mut men = 0;
        let mut children = 0;
        for model in openvi_assets::all_models() {
            let name = openvi_assets::model_name(model).unwrap_or("");
            match build_of(model, name) {
                Ok(Some(LUCIA)) => women += 1,
                Ok(Some(_)) => men += 1,
                Ok(None) => {
                    let m = openvi_assets::model(model).unwrap();
                    let child = m.outfits > 0 && npc_body::has_child_items(&m.look(0).collect::<Vec<_>>());
                    assert!(child || (m.fit != 1 && m.fit != 2) || name.starts_with("a_c_") || name.starts_with("cr"), "{name}");
                    if child {
                        children += 1;
                    }
                }
                Err(()) => panic!("{name}: an indexed model always has a build"),
            }
        }
        assert!(women > 50 && men > 150, "{women} women, {men} men");
        assert!(children < 20, "{children} children left out");
    }

    #[test]
    fn a_characters_own_body_is_what_all_its_looks_share() {
        let mandy = Model::from_hash(0x9546_0bfd_b390_7738);
        let body = own_body(mandy);
        // Her head, hands and feet are in every look; her denim shorts are not.
        for piece in [0xda41_b1ae, 0x806b_7d17, 0x2d33_8191] {
            assert!(body.contains(&piece), "{piece:08x}");
        }
        assert!(!body.contains(&0xf7b4_7268));
        // Lucia's own pieces never count as another character's.
        let lucia = own_items(LUCIA);
        assert!(!lucia.is_empty());
    }
}
