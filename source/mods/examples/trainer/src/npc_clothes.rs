//! NPC outfit edits retain the original item variants for restoration.

use alloc::{collections::BTreeMap, rc::Rc, vec, vec::Vec};
use core::cell::RefCell;

use zrox::appearance::{Item, Outfit, with_outfit_tags};
use zrox::{Flow, Game, Page, Ped, Row, ScriptHandle, TaskId};

use crate::{jiggle_pose::Actor, looks, npc_body, openvi_assets, ward_item_key, wardrobe};

pub const PAGE: u32 = 377;
const BATCH: usize = 12;
const MAX_OUTFIT_REQUESTS: usize = 4;
const POLL_MS: u64 = 30;
const DISCOVERY_MS: u64 = 400;
const RETRY_MS: u64 = 1_250;

#[derive(Default)]
struct Settings {
    all: bool,
    female: bool,
}

impl Settings {
    fn removes(&self, female: bool) -> bool {
        self.all || self.female && female
    }

    fn active(&self) -> bool {
        self.all || self.female
    }
}

struct Edited {
    actor: Actor,
    handle: ScriptHandle,
    female: bool,
    original: Vec<Item>,
    body: Vec<Item>,
    repair: bool,
    in_flight: bool,
    retry_at: u64,
    failures: u32,
}

#[derive(Default)]
struct State {
    settings: Settings,
    records: BTreeMap<usize, Edited>,
    visited: BTreeMap<usize, Actor>,
    queue: Vec<(usize, u32)>,
    cursor: usize,
    discover_at: u64,
    requests: usize,
    timer: Option<TaskId>,
    owners: [Option<zrox::__private::rt::engine::PedOutfitRequest>; npc_body::OWNERS.len()],
}

#[derive(Clone, Default)]
pub struct NpcClothes(Rc<RefCell<State>>);

impl NpcClothes {
    pub fn page(&self) -> Page {
        let state = self.0.borrow();
        Page::new(PAGE, "NPCs", vec![
            Row::toggle("Remove All Clothes From All NPCs", state.settings.all)
                .description("Removes clothing from loaded adult NPCs. Turn off to restore their original outfits."),
            Row::toggle("Remove All Clothes From All Female NPCs", state.settings.female)
                .description("Removes clothing from loaded adult female NPCs. Turn off to restore their original outfits unless the all-NPC toggle is on."),
        ])
    }

    pub fn toggle(&self, g: &Game<'_>, row: usize, on: bool, edit: looks::EditState) {
        {
            let mut state = self.0.borrow_mut();
            match row {
                0 => state.settings.all = on,
                1 => state.settings.female = on,
                _ => return,
            }
            state.visited.clear();
            state.queue.clear();
            state.cursor = 0;
            state.discover_at = 0;
            if state.timer.is_none() {
                let this = self.clone();
                let busy = edit.clone();
                state.timer = Some(g.every(POLL_MS, move |g| {
                    if !busy.get().pending {
                        this.tick(g);
                    }
                    let mut state = this.0.borrow_mut();
                    if !state.settings.active() && state.records.is_empty() && state.requests == 0 {
                        state.timer = None;
                        state.visited.clear();
                        state.queue.clear();
                        state.owners = Default::default();
                        return Ok(Flow::Stop);
                    }
                    Ok(Flow::Continue)
                }));
            }
        }
        if !edit.get().pending {
            self.tick(g);
        }
    }

    fn tick(&self, g: &Game<'_>) {
        let Ok(me) = g.player() else { return };
        let player = me.address();
        let parked = g.parked_player().map(|p| p.address());
        let center = me.position().unwrap_or_default();
        let now = g.now_ms();
        let mut state = self.0.borrow_mut();
        if state.settings.active() && state.cursor >= state.queue.len() && now >= state.discover_at {
            state.records.retain(|_, record| record.actor.is_live() || record.in_flight);
            state.visited.retain(|_, actor| actor.is_live());
            let mut nearby: Vec<_> = g.peds().into_iter().filter_map(|ped| {
                let address = ped.address();
                if address == player || Some(address) == parked || state.visited.contains_key(&address)
                    || state.records.contains_key(&address) {
                    return None;
                }
                let position = ped.position().ok()?;
                let delta = position - center;
                Some((delta.dot(delta), address, ped.slot()))
            }).collect();
            nearby.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
            state.queue = nearby.into_iter().map(|(_, address, slot)| (address, slot)).collect();
            state.cursor = 0;
            state.discover_at = now + DISCOVERY_MS;
        }
        if state.settings.active() {
            // A failed capture leaves the NPC eligible for the next discovery pass.
            let stop = (state.cursor + BATCH).min(state.queue.len());
            while state.cursor < stop {
                let (address, slot) = state.queue[state.cursor];
                state.cursor += 1;
                if address == player || Some(address) == parked {
                    continue;
                }
                if let Some(ped) = g.ped_at(address, slot) {
                    strip(g, &mut state, &ped);
                }
            }
        }
        let room = MAX_OUTFIT_REQUESTS.saturating_sub(state.requests);
        let mut ready: Vec<_> = state.records.iter().filter_map(|(&address, record)| {
            if address == player || Some(address) == parked || record.in_flight || record.retry_at > now {
                return None;
            }
            let restore = !state.settings.removes(record.female);
            if !restore && !record.repair {
                return None;
            }
            let at = record.actor.position()?;
            let delta = at - center;
            Some((!restore, delta.dot(delta), address))
        }).collect();
        state.records.retain(|_, record| record.actor.is_live() || record.in_flight);
        ready.sort_unstable_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));
        drop(state);
        for (repair, _, address) in ready.into_iter().take(room) {
            self.apply(g, address, repair);
        }
    }

    fn apply(&self, g: &Game<'_>, address: usize, repair: bool) {
        let (actor, handle, wanted, tag) = {
            let state = self.0.borrow();
            let Some(record) = state.records.get(&address) else { return };
            let wanted = if repair { &record.body } else { &record.original };
            let tag = if record.female { npc_body::FEMALE_TAG } else { npc_body::MALE_TAG };
            (record.actor, record.handle, wanted.clone(), tag)
        };
        let Some(ped) = g.ped_from_handle(handle).filter(|p| p.address() == address) else {
            self.0.borrow_mut().records.remove(&address);
            return;
        };
        let outfit = match Outfit::new(g) {
            Ok(outfit) => outfit,
            Err(error) => {
                self.finished(g, address, actor, repair, Err(error));
                return;
            }
        };
        if !with_outfit_tags(g, &[tag], || wanted.iter().all(|&item| looks::add_item(g, outfit, item))) {
            outfit.release(g);
            self.finished(g, address, actor, repair, Err(zrox::Error::Refused("an outfit item was unavailable")));
            return;
        }
        let keys: Vec<_> = wanted.into_iter().map(ward_item_key).collect();
        {
            let mut state = self.0.borrow_mut();
            state.requests += 1;
            state.records.get_mut(&address).unwrap().in_flight = true;
        }
        let this = self.clone();
        if let Err(error) = outfit.apply_owned_with_tags(g, &ped, vec![tag], move |worn| {
            keys.iter().all(|key| worn.iter().any(|&item| ward_item_key(item) == *key))
        }, move |g, result| {
            this.finished(g, address, actor, repair, result);
            Ok(())
        }) {
            self.finished(g, address, actor, repair, Err(error));
        }
    }

    fn finished(&self, g: &Game<'_>, address: usize, actor: Actor, repair: bool, result: zrox::Result<()>) {
        let mut state = self.0.borrow_mut();
        let Some(record) = state.records.get_mut(&address).filter(|r| r.actor == actor) else { return };
        let release_request = record.in_flight;
        record.in_flight = false;
        if !record.actor.is_live() {
            state.records.remove(&address);
        } else if let Err(error) = result {
            record.failures = record.failures.saturating_add(1);
            record.retry_at = g.now_ms() + RETRY_MS * u64::from(record.failures.min(4));
            // Keep the original until restored or the character leaves, even after a refusal.
            if record.failures == 2 {
                zrox::log!("NPC clothes: outfit edit refused, will retry for {address:#x}: {error}");
            }
            if repair && record.failures >= 6 {
                record.repair = false;
                record.retry_at = g.now_ms();
                record.failures = 0;
            }
        } else if repair {
            record.repair = false;
            record.retry_at = g.now_ms();
            record.failures = 0;
        } else {
            state.records.remove(&address);
            state.visited.remove(&address);
        }
        if release_request {
            state.requests -= 1;
        }
    }
}

fn strip(g: &Game<'_>, state: &mut State, ped: &Ped<'_>) {
    let Some(actor) = Actor::from_entity(ped.entity()) else { return };
    if state.records.contains_key(&actor.address) {
        return;
    }
    let female = actor.is_female_human();
    if !state.settings.removes(female) || ped.is_human().ok() != Some(true) {
        state.visited.insert(actor.address, actor);
        return;
    }
    if ped.ready_to_render().ok() != Some(true) {
        return;
    }
    let (Ok(model), Ok(handle), Ok(worn)) = (ped.model(), ped.handle(), ped.worn_items(g)) else { return };
    let Some(class) = npc_body::adult_class(&worn).filter(|class| (class & 1 != 0) == female) else {
        state.visited.insert(actor.address, actor);
        return;
    };
    let tag = if female { npc_body::FEMALE_TAG } else { npc_body::MALE_TAG };
    let worn = with_outfit_tags(g, &[tag], || ped.worn_items(g)).unwrap_or(worn);
    if npc_body::adult_class(&worn).is_none() {
        state.visited.insert(actor.address, actor);
        return;
    }
    let clothing: Vec<_> = worn.iter().copied().filter(|&item| {
        let (slot, drawable) = wardrobe::part(g, model, item);
        wardrobe::is_clothing(slot, drawable)
    }).collect();
    if clothing.is_empty() {
        state.visited.insert(actor.address, actor);
        return;
    }
    let mut body: Vec<_> = worn.iter().copied().filter(|i| !clothing.iter().any(|c| c.hash == i.hash)).collect();
    let existing = body.len();
    let owners = extend_body(g, ped, model, class, &worn, &mut body);
    for (index, name) in npc_body::OWNERS.iter().enumerate() {
        if owners & (1 << index) != 0 && state.owners[index].is_none() {
            state.owners[index] = zrox::Model::from_asset_name(name).and_then(|model| g.hold_population_outfit(model));
        }
    }
    state.records.insert(actor.address, Edited {
        actor, handle, female, original: worn, repair: body.len() > existing,
        body, in_flight: false, retry_at: g.now_ms(), failures: 0,
    });
    // Nearby NPCs start changing on this tick. The remaining assets are assembled by the queue.
    for item in clothing {
        let _ = ped.take_off(item.hash);
    }
}

/// The undressed look of a confirmed adult character the player plays as: what it wears without
/// its clothing, with the model's own nipples and genitals (from its base outfit, appearance or
/// the wardrobe's matching body layers). `None` for anything but a confirmed adult human. The
/// returned holds keep the body layers' wardrobes loaded; keep them while the look is worn.
pub struct NudeLook {
    pub items: Vec<Item>,
    pub tag: u64,
    pub holds: Vec<zrox::__private::rt::engine::PedOutfitRequest>,
}

/// Verified character-matched anatomy pieces (from GTA 6's wardrobe & BBC Naked Wardrobe)
/// and Rockstar-whitelisted protagonist fallbacks for adult Character-Swapped leads.
const FEMALE_FALLBACK_NIPPLES: u32 = 0xC4A5_0FF5; // Lucia's nipples (SLOT_BODYNIPPLES)
const FEMALE_FALLBACK_GENITALS: u32 = 0x5BA5_864B; // FR1 shared female vagina (SLOT_FEMALE_GENITALS)
const MALE_FALLBACK_GENITALS: u32 = 0x7D49_E472; // Jason's penis (SLOT_BODYGENITALS)

const MANDY_NIPPLES: u32 = 0x768F_20FB;
const MANDY_GENITALS: u32 = 0x1EE1_EFB2;
const VICKI_NIPPLES: u32 = 0xC4F3_ABEA;
const VICKI_AREOLAS: u32 = 0xB6EB_5CA8;
const VICKI_GENITALS: u32 = 0x0D0F_4C0D;

fn is_named_model(model: zrox::Model, names: &[&str]) -> bool {
    names.iter().any(|name| zrox::Model::from_asset_name(name) == Some(model))
}

pub struct SwapAnatomyPlan {
    pub items_to_add: Vec<Item>,
    pub items_to_remove: Vec<u32>,
    pub holds: Vec<zrox::__private::rt::engine::PedOutfitRequest>,
    pub owner_models: Vec<zrox::Model>,
}

/// Determines the actual biological sex (`true` = female, `false` = male) of `effective_model`,
/// checking archive body fit, adult head class, model asset name, and live actor sex before
/// falling back to the lead slot.
pub fn detect_female(
    ped: &Ped<'_>,
    effective_model: zrox::Model,
    worn: &[Item],
    fallback_female: bool,
) -> bool {
    if let Some(assets) = openvi_assets::model(effective_model) {
        if assets.fit == 2 {
            return true;
        }
        if assets.fit == 1 {
            return false;
        }
    }
    if let Some(class) = npc_body::adult_class(worn) {
        return class & 1 != 0;
    }
    if let Some(name) = openvi_assets::model_name(effective_model) {
        let lower = name.to_ascii_lowercase();
        if lower.contains("_f_") || lower.ends_with("_f") || lower.contains("female") {
            return true;
        }
        if lower.contains("_m_") || lower.ends_with("_m") || lower.contains("male") {
            return false;
        }
    }
    if let Some(actor) = Actor::from_entity(ped.entity()) {
        return actor.is_female_human();
    }
    fallback_female
}

/// Whether `item` is an anatomy piece belonging to the opposite sex (`!female`).
fn is_wrong_sex_anatomy(g: &Game<'_>, swapped_model: zrox::Model, actor_model: zrox::Model, female: bool, item: Item) -> bool {
    if female && item.hash == MALE_FALLBACK_GENITALS {
        return true;
    }
    if !female && matches!(item.hash, FEMALE_FALLBACK_GENITALS | FEMALE_FALLBACK_NIPPLES | MANDY_GENITALS | MANDY_NIPPLES | VICKI_GENITALS | VICKI_NIPPLES | VICKI_AREOLAS) {
        return true;
    }
    let (mut slot, mut drawable) = wardrobe::part(g, swapped_model, item);
    if slot == 0 && drawable.is_empty() {
        let (s2, d2) = wardrobe::part(g, actor_model, item);
        slot = s2;
        drawable = d2;
    }
    if slot == 0 {
        if let Some(w) = openvi_assets::wardrobe_item(item) {
            slot = w.slot;
            drawable = w.drawable;
        }
    }
    // `0x2A7A_13A4` = male Body Genitals; `0xC8BC_4E01` / `0x560B_FB65` / `0xDC6B_933B` = female genitals/nipples.
    match slot {
        0x2A7A_13A4 => female,
        0xC8BC_4E01 | 0x560B_FB65 | 0xDC6B_933B => !female,
        _ => {
            let _ = drawable;
            false
        }
    }
}

/// Ensures an adult character (lead or Character-Swapped) has skin-color-matched genitalia
/// (vagina for females, penis for males) and nipples for females:
/// 1. Explicit Mandy/Vicki character-matched pieces (matching BBC Naked Wardrobe)
/// 2. The character's own archive looks (`openvi_assets`)
/// 3. Skin-color-matched `npc_body::layers` matched strictly against the character's worn
///    skin/body meshes (never polluted by the underlying lead's base outfit!)
/// 4. Rockstar-whitelisted lead fallbacks only if the ped still lacks nipples or genitalia.
/// Checks coverage strictly on `worn` (never fooled by phantom tagged base items), strips any
/// opposite-sex anatomy piece, and holds any borrowed `npc_body::OWNERS` wardrobes loaded.
pub fn swap_anatomy_plan(
    g: &Game<'_>,
    ped: &Ped<'_>,
    swapped_model: zrox::Model,
    fallback_female: bool,
    worn: &[Item],
) -> Option<SwapAnatomyPlan> {
    swap_anatomy_plan_inner(g, ped, swapped_model, fallback_female, worn, true)
}

/// Like [`swap_anatomy_plan`], but skips allocating separate `PedOutfitRequest` handles because
/// the caller passes `plan.owner_models` into `looks::restore_with_donors` (deduplicated cache).
pub fn swap_anatomy_plan_for_restore(
    g: &Game<'_>,
    ped: &Ped<'_>,
    swapped_model: zrox::Model,
    fallback_female: bool,
    worn: &[Item],
) -> Option<SwapAnatomyPlan> {
    swap_anatomy_plan_inner(g, ped, swapped_model, fallback_female, worn, false)
}

fn swap_anatomy_plan_inner(
    g: &Game<'_>,
    ped: &Ped<'_>,
    swapped_model: zrox::Model,
    fallback_female: bool,
    worn: &[Item],
    alloc_holds: bool,
) -> Option<SwapAnatomyPlan> {
    if ped.is_human().ok() != Some(true) || npc_body::has_child_items(worn) {
        return None;
    }
    let actor_model = ped.model().ok()?;
    let female = detect_female(ped, swapped_model, worn, fallback_female);
    let tag = if female { npc_body::FEMALE_TAG } else { npc_body::MALE_TAG };
    let tagged_worn = with_outfit_tags(g, &[tag], || ped.worn_items(g)).unwrap_or_else(|_| worn.to_vec());

    // Remove any wrong-sex anatomy carried over from a cross-gender swap or old saved outfit.
    let mut items_to_remove: Vec<u32> = Vec::new();
    let mut target: Vec<Item> = Vec::with_capacity(worn.len() + 3);
    for &item in worn {
        if is_wrong_sex_anatomy(g, swapped_model, actor_model, female, item) {
            if !items_to_remove.contains(&item.hash) {
                items_to_remove.push(item.hash);
            }
        } else {
            target.push(item);
        }
    }

    // Check coverage STRICTLY on `target` (actual worn items — NOT phantom `tagged_worn`!), so a
    // swapped character or saved outfit missing real genitalia is never skipped.
    let mut covered: Vec<&'static str> = target
        .iter()
        .filter_map(|&item| anatomy(g, swapped_model, item).or_else(|| anatomy(g, actor_model, item)))
        .collect();
    let need_nipples = female;
    let has_nipples = !need_nipples || covered.contains(&"Nipples & areolae");
    let has_genitals = covered.contains(&"Genitals");
    if has_nipples && has_genitals && items_to_remove.is_empty() {
        return None;
    }

    let base_len = target.len();
    let mut hold_swapped = false;
    fn add_piece(
        covered: &mut Vec<&'static str>,
        target: &mut Vec<Item>,
        hold_swapped: &mut bool,
        area: &'static str,
        item: Item,
        from_swapped: bool,
    ) {
        if !covered.contains(&area) && !target.iter().any(|t| t.hash == item.hash) {
            covered.push(area);
            target.push(item);
            if from_swapped {
                *hold_swapped = true;
            }
        }
    }

    // 1. Dedicated Mandy & Vicki skin-matched anatomy (matches BBC Naked Wardrobe).
    if female {
        if is_named_model(swapped_model, &["cs_mandy", "ig_mandy"]) {
            add_piece(&mut covered, &mut target, &mut hold_swapped, "Nipples & areolae", Item { hash: MANDY_NIPPLES, variant: openvi_assets::DEFAULT_VARIANT }, true);
            add_piece(&mut covered, &mut target, &mut hold_swapped, "Genitals", Item { hash: MANDY_GENITALS, variant: openvi_assets::DEFAULT_VARIANT }, true);
        } else if is_named_model(swapped_model, &["cs_vicki", "ig_vicki"]) {
            add_piece(&mut covered, &mut target, &mut hold_swapped, "Nipples & areolae", Item { hash: VICKI_NIPPLES, variant: openvi_assets::DEFAULT_VARIANT }, true);
            if !target.iter().any(|t| t.hash == VICKI_AREOLAS) {
                target.push(Item { hash: VICKI_AREOLAS, variant: openvi_assets::DEFAULT_VARIANT });
                hold_swapped = true;
            }
            add_piece(&mut covered, &mut target, &mut hold_swapped, "Genitals", Item { hash: VICKI_GENITALS, variant: openvi_assets::DEFAULT_VARIANT }, true);
        }
    }

    // 2. Check the character's own archive looks (never polluted by the other lead's base outfit!).
    let mut candidates: Vec<Item> = target.clone();
    for &item in &tagged_worn {
        if !is_wrong_sex_anatomy(g, swapped_model, actor_model, female, item)
            && !candidates.iter().any(|c| c.hash == item.hash)
        {
            candidates.push(item);
        }
    }
    if let Some(assets) = openvi_assets::model(swapped_model) {
        if let Some(closest) = assets.closest_look(&candidates) {
            for item in closest {
                if !candidates.iter().any(|c| c.hash == item.hash) {
                    candidates.push(item);
                }
                if !is_wrong_sex_anatomy(g, swapped_model, actor_model, female, item) {
                    if let Some(area) = anatomy(g, swapped_model, item).or_else(|| anatomy(g, actor_model, item)) {
                        add_piece(&mut covered, &mut target, &mut hold_swapped, area, item, true);
                    }
                }
            }
        }
        if (need_nipples && !covered.contains(&"Nipples & areolae")) || !covered.contains(&"Genitals") {
            for look_idx in 0..assets.outfits as usize {
                for item in assets.look(look_idx) {
                    if !is_wrong_sex_anatomy(g, swapped_model, actor_model, female, item) {
                        if let Some(area) = anatomy(g, swapped_model, item).or_else(|| anatomy(g, actor_model, item)) {
                            add_piece(&mut covered, &mut target, &mut hold_swapped, area, item, true);
                        }
                    }
                }
                if (!need_nipples || covered.contains(&"Nipples & areolae")) && covered.contains(&"Genitals") {
                    break;
                }
            }
        }
    }

    // 3. Skin-color-matched `npc_body::layers` matched strictly against the character's body meshes.
    let mut owners = 0u16;
    let detected_class = npc_body::adult_class(&candidates)
        .or_else(|| npc_body::adult_class(worn))
        .filter(|c| (c & 1 != 0) == female);
    let try_classes: [u8; 3] = match detected_class {
        Some(c) => [c, u8::from(female), u8::from(female) | 2],
        None => [u8::from(female), u8::from(female) | 2, u8::from(female)],
    };
    for class in try_classes {
        for layer in npc_body::layers(class, &candidates).into_iter().flatten() {
            let area = ["Nipples & areolae", "Genitals"][layer.region];
            if !covered.contains(&area) && !target.iter().any(|t| t.hash == layer.item.hash) {
                covered.push(area);
                owners |= layer.owners;
                target.push(layer.item);
            }
        }
        if (!need_nipples || covered.contains(&"Nipples & areolae")) && covered.contains(&"Genitals") {
            break;
        }
    }

    // 4. Universal guaranteed fallbacks only if still missing after steps 1–3.
    if female {
        add_piece(&mut covered, &mut target, &mut hold_swapped, "Nipples & areolae", Item { hash: FEMALE_FALLBACK_NIPPLES, variant: openvi_assets::DEFAULT_VARIANT }, false);
        add_piece(&mut covered, &mut target, &mut hold_swapped, "Genitals", Item { hash: FEMALE_FALLBACK_GENITALS, variant: openvi_assets::DEFAULT_VARIANT }, false);
    } else {
        add_piece(&mut covered, &mut target, &mut hold_swapped, "Genitals", Item { hash: MALE_FALLBACK_GENITALS, variant: openvi_assets::DEFAULT_VARIANT }, false);
    }

    let items_to_add = target.split_off(base_len);
    if items_to_add.is_empty() && items_to_remove.is_empty() {
        return None;
    }
    let mut owner_models: Vec<zrox::Model> = npc_body::OWNERS
        .iter()
        .enumerate()
        .filter(|(index, _)| owners & (1 << index) != 0)
        .filter_map(|(_, name)| zrox::Model::from_asset_name(name))
        .collect();
    if hold_swapped && swapped_model != actor_model && !owner_models.contains(&swapped_model) {
        owner_models.push(swapped_model);
    }
    let holds: Vec<_> = if alloc_holds {
        owner_models
            .iter()
            .filter_map(|&owner| g.hold_population_outfit(owner))
            .collect()
    } else {
        Vec::new()
    };
    Some(SwapAnatomyPlan { items_to_add, items_to_remove, holds, owner_models })
}

/// Restores `items` onto `ped`, automatically attaching skin-color-matched genitalia (vagina for
/// females, penis for males) and female nipples whenever missing and holding any borrowed anatomy
/// wardrobes in `looks`' shared donor cache (zero sequential wait when already loaded).
pub fn restore_with_anatomy(
    g: &Game<'_>,
    ped: &Ped<'_>,
    effective_model: zrox::Model,
    mut items: Vec<Item>,
    state: crate::looks::EditState,
) -> zrox::Result<()> {
    let fallback_female = crate::character_swap::active_swap(g)
        .map_or_else(
            || Actor::from_entity(ped.entity()).is_some_and(|a| a.is_female_human()),
            |(lead, _)| lead == crate::character_swap::LUCIA_LEAD,
        );
    let Some(plan) = swap_anatomy_plan_for_restore(g, ped, effective_model, fallback_female, &items) else {
        return crate::looks::restore(g, items, state);
    };
    if !plan.items_to_remove.is_empty() {
        items.retain(|it| !plan.items_to_remove.contains(&it.hash));
    }
    let need_stream = plan
        .items_to_add
        .iter()
        .any(|it| !g.item_wardrobe_info(it.hash).exists);
    items.extend(plan.items_to_add);
    // Always hold borrowed anatomy owner wardrobes so GTA VI doesn't evict them later,
    // but only wait on them in `restore_with_donors` if an added anatomy item isn't registered yet.
    for &owner in &plan.owner_models {
        let _ = crate::looks::hold_donor_model(g, owner);
    }
    let wait_donors = if need_stream { plan.owner_models } else { Vec::new() };
    crate::looks::restore_with_donors(g, items, wait_donors, state)
}

pub fn nude_look(g: &Game<'_>, ped: &Ped<'_>) -> Option<NudeLook> {
    let actor = Actor::from_entity(ped.entity())?;
    if ped.is_human().ok() != Some(true) {
        return None;
    }
    let swap = crate::character_swap::active_swap(g);
    let model = ped.model().ok()?;
    let worn = ped.worn_items(g).ok()?;
    if npc_body::has_child_items(&worn) {
        return None;
    }
    let effective_model = swap.map_or(model, |(_, m)| m);
    let fallback_female = swap.map_or_else(|| actor.is_female_human(), |(lead, _)| lead == crate::character_swap::LUCIA_LEAD);
    let female = detect_female(ped, effective_model, &worn, fallback_female);
    let class = npc_body::adult_class(&worn).filter(|class| (class & 1 != 0) == female);
    if swap.is_none() && class.is_none() {
        return None;
    }
    let tag = if female { npc_body::FEMALE_TAG } else { npc_body::MALE_TAG };
    let worn = with_outfit_tags(g, &[tag], || ped.worn_items(g)).unwrap_or(worn);
    if npc_body::has_child_items(&worn) {
        return None;
    }
    let mut body: Vec<_> = worn.iter().copied().filter(|&item| {
        let (slot, drawable) = wardrobe::part(g, model, item);
        !wardrobe::is_clothing(slot, drawable)
    }).collect();
    if let Some(plan) = swap_anatomy_plan(g, ped, effective_model, female, &body) {
        if !plan.items_to_remove.is_empty() {
            body.retain(|it| !plan.items_to_remove.contains(&it.hash));
        }
        body.extend(plan.items_to_add);
        return Some(NudeLook { items: body, tag, holds: plan.holds });
    }
    let mut owners = 0u16;
    if let Some(class) = class {
        owners = extend_body(g, ped, model, class, &worn, &mut body);
    }
    let holds = npc_body::OWNERS.iter().enumerate()
        .filter(|(index, _)| owners & (1 << index) != 0)
        .filter_map(|(_, name)| zrox::Model::from_asset_name(name).and_then(|owner| g.hold_population_outfit(owner)))
        .collect();
    Some(NudeLook { items: body, tag, holds })
}

fn anatomy(g: &Game<'_>, model: zrox::Model, item: Item) -> Option<&'static str> {
    let (mut slot, mut drawable) = wardrobe::part(g, model, item);
    if slot == 0 && drawable.is_empty() {
        if let Some(w) = openvi_assets::wardrobe_item(item) {
            slot = w.slot;
            drawable = w.drawable;
        }
    }
    if ["hair", "cull", "blank", "hidden"].iter().any(|tag| drawable.contains(tag)) {
        return None;
    }
    wardrobe::core_region(slot, drawable).filter(|area| matches!(*area, "Genitals" | "Nipples & areolae"))
}

fn extend_body(g: &Game<'_>, ped: &Ped<'_>, model: zrox::Model, class: u8, worn: &[Item], target: &mut Vec<Item>) -> u16 {
    let mut covered: Vec<_> = target.iter().filter_map(|&item| anatomy(g, model, item)).collect();
    if covered.contains(&"Genitals") && covered.contains(&"Nipples & areolae") {
        return 0;
    }
    let base = ped.base_outfit_items(g).unwrap_or_default();
    let appearance = ped.appearance_items(g).unwrap_or_default();
    let archive = openvi_assets::model(model).and_then(|assets| assets.closest_look(worn));
    let mut candidates = worn.to_vec();
    for item in base.into_iter().chain(appearance) {
        candidates.push(item);
        if let Some(area) = anatomy(g, model, item) {
            if !covered.contains(&area) {
                covered.push(area);
                target.push(item);
            }
        }
    }
    for item in archive.into_iter().flatten() {
        if let Some(area) = anatomy(g, model, item) {
            if !covered.contains(&area) {
                covered.push(area);
                target.push(item);
            }
        }
    }
    let mut owners = 0;
    for layer in npc_body::layers(class, &candidates).into_iter().flatten() {
        let area = ["Nipples & areolae", "Genitals"][layer.region];
        if !covered.contains(&area) && !target.iter().any(|item| item.hash == layer.item.hash) {
            covered.push(area);
            owners |= layer.owners;
            target.push(layer.item);
        }
    }
    owners
}

#[cfg(test)]
mod tests {
    use super::Settings;

    #[test]
    fn both_toggles_keep_their_own_scope() {
        let mut settings = Settings { all: true, female: true };
        assert!(settings.removes(true) && settings.removes(false));
        settings.all = false;
        assert!(settings.removes(true));
        assert!(!settings.removes(false));
        settings.female = false;
        assert!(!settings.removes(true));
    }
}
