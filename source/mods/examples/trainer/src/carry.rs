//! Playing as another model keeps what belongs to the story character: the money the character
//! carries goes along to the model (and what you earn or spend as it comes back when you return),
//! and the model's own wardrobe stays loaded so its clothes can always go back on.
//!
//! The weapons and tools the character carries go along too (its owned weapons, with their ammo
//! and the attachments in each weapon's kit; weapons kept elsewhere, such as a trunk, stay). What goes is read the moment a model is picked,
//! while the story character is still the player: the game's own equipped test runs on the story
//! character then. The model gets one weapon at a time, without drawing each (giving a dozen at
//! once with a draw each crashed the game); the weapon the character held is drawn at the end.
//!
use alloc::vec::Vec;

use zrox::{Game, Item, Ped, ScriptHandle, Weapon};


/// Wait this long after giving before reading what the model holds (the game adds a moment later).
const SETTLE_MS: u64 = 1_500;

struct Carried {
    original: ScriptHandle,
    model: ScriptHandle,
    /// What the character carried when the swap began.
    baseline: Vec<(Item, u32)>,
    /// What the model carried when last read.
    last: Vec<(Item, u32)>,
    read_after: u64,
}

/// The item IDs of weapon attachments, camos and finishes (tools/index-weapon-mods.py).
static WEAPON_MODS: &[u8] = include_bytes!("weapon-mods.bin");

fn is_weapon_mod(hash: u32) -> bool {
    let count = u32::from_le_bytes(WEAPON_MODS[..4].try_into().unwrap()) as usize;
    let ids = &WEAPON_MODS[4..4 + count * 4];
    let (mut low, mut high) = (0, count);
    while low < high {
        let mid = (low + high) / 2;
        let id = u32::from_le_bytes(ids[mid * 4..mid * 4 + 4].try_into().unwrap());
        match id.cmp(&hash) {
            core::cmp::Ordering::Less => low = mid + 1,
            core::cmp::Ordering::Greater => high = mid,
            core::cmp::Ordering::Equal => return true,
        }
    }
    false
}

/// A weapon the story character has equipped, and the attachments on it (`(item, slot)`).
#[derive(Clone)]
struct KitWeapon {
    hash: u32,
    ammo: u32,
    /// Its kits (`slotid_weaponkit_…` rows: `(item, slot)`) and the attachments in each.
    kits: Vec<((u32, u32), Vec<(u32, u32)>)>,
}

/// Where the story inventory keeps what a character carries: weapons in the weapon container's
/// `slotid_owned_weapons_0` (weapons kept elsewhere, such as a trunk, are in other slots), tools
/// such as the flashlight in the character's `slotid_tool`.
const OWNED_WEAPONS: u32 = 0x7A78_C04D;
const TOOLS: u32 = 0xC4DE_1C03;

/// The row that holds the phone's case, wallpaper, ringtone and tint (`phone_mod_container`).
const PHONE_MODS: u32 = 0xA211_D786;

/// What goes to a played model besides money: read from the story character before the swap.
#[derive(Clone, Default)]
pub struct Kit {
    weapons: Vec<KitWeapon>,
    /// The phone's case, wallpaper, ringtone and tint (`(item, slot)`).
    phone: Vec<(u32, u32)>,
    held: Option<Weapon>,
}

/// The kit read when a model was picked, waiting for the swap to finish.
static PENDING: zrox::host::Mutex<Option<Kit>> = zrox::host::Mutex::new(None);

fn is_weapon(hash: u32) -> bool {
    use zrox::__private::rt::{engine, layout::game as layout};
    engine::item_def(hash).is_some_and(|(kind, _)| kind == layout::ITEM_TYPE_WEAPON)
}

/// Reads what the player (the story character) has equipped: call it right before the swap.
pub fn record(g: &Game<'_>) {
    use zrox::__private::rt::engine;
    if g.player_model_changed() {
        return; // already a model: the kit read from the story character stays
    }
    let Ok(me) = g.player() else { return };
    // SAFETY: the player is live (just looked up); its inventory is checked before use.
    let rows = unsafe {
        let inv = engine::inventory(me.address());
        if inv == 0 {
            return;
        }
        engine::inventory_rows(inv)
    };
    let mut kit = Kit {
        held: me.weapon_in_hand().ok().flatten(),
        ..Kit::default()
    };
    // SAFETY: as above.
    let character = unsafe { engine::character_row(engine::inventory(me.address())) };
    let character = rows.iter().position(|r| r.row == character);
    // Whether a row is in the story character's own part of the inventory.
    let own = |mut at: usize| {
        let Some(character) = character else { return true };
        for _ in 0..32 {
            if at == character {
                return true;
            }
            match rows[at].parent {
                Some(parent) => at = parent,
                None => return false,
            }
        }
        false
    };
    let phones: Vec<usize> = (0..rows.len()).filter(|&i| rows[i].item == PHONE_MODS && own(i)).collect();
    if let [phone] = phones[..] {
        kit.phone = rows.iter().filter(|r| r.parent == Some(phone) && r.item != 0).map(|r| (r.item, r.slot)).collect();
    }
    zrox::log!("carry: {} phone container(s) of the character's, {} phone item(s) go along", phones.len(), kit.phone.len());
    let mut stored = 0;
    for (index, row) in rows.iter().enumerate() {
        if row.item == 0 || !is_weapon(row.item) {
            continue;
        }
        let weapon = Weapon::from_hash(row.item);
        let carried = own(index) && matches!(row.slot, OWNED_WEAPONS | TOOLS) || kit.held == Some(weapon);
        let kits: Vec<((u32, u32), Vec<(u32, u32)>)> = (0..rows.len())
            .filter(|&k| rows[k].parent == Some(index) && rows[k].item != 0)
            .map(|k| {
                let mods = rows.iter().filter(|m| m.parent == Some(k) && is_weapon_mod(m.item)).map(|m| (m.item, m.slot)).collect();
                ((rows[k].item, rows[k].slot), mods)
            })
            .filter(|(_, mods): &(_, Vec<_>)| !mods.is_empty())
            .collect();
        let attachments: usize = kits.iter().map(|(_, mods)| mods.len()).sum();
        let parent = row.parent.map_or(0, |p| rows[p].item);
        zrox::log!(
            "carry: weapon {:#010x} {} (slot {:#010x}, under {parent:#010x}, {attachments} attachment(s))",
            row.item,
            if carried { "carried" } else if own(index) { "kept elsewhere" } else { "the other character's" },
            row.slot,
        );
        if carried && !kit.weapons.iter().any(|w| w.hash == row.item) {
            kit.weapons.push(KitWeapon { hash: row.item, ammo: me.ammo(weapon).unwrap_or(0), kits });
        } else if !carried {
            stored += 1;
        }
    }
    zrox::log!("carry: {} carried weapon(s) and tool(s) go to the model ({stored} kept elsewhere stay)", kit.weapons.len());
    *PENDING.lock() = Some(kit);
}

/// One thing to hand the model, one per tick.
enum Step {
    Weapon(KitWeapon),
    /// Puts items in slots under the model's row at `path` (row items from the top, each with the
    /// slot it sits in) once it has one (tries left); `create`: add the missing rows.
    Fill { path: Vec<(u32, u32)>, items: Vec<(u32, u32)>, tries: u8, create: bool },
    Draw(Option<Weapon>),
}

/// The steps for a kit, in the order they run (popped from the end).
fn steps(kit: &Kit) -> Vec<Step> {
    let mut steps = alloc::vec![Step::Draw(kit.held)];
    steps.extend(kit.weapons.iter().rev().cloned().map(Step::Weapon));
    if !kit.phone.is_empty() {
        steps.push(Step::Fill { path: alloc::vec![(PHONE_MODS, 0)], items: kit.phone.clone(), tries: 8, create: true });
    }
    steps
}

/// Hands the model one step of the kit; may queue a follow-up step.
fn hand(ped: &Ped<'_>, step: Step, steps: &mut Vec<Step>) {
    use zrox::__private::rt::{engine, layout::game as layout};
    // SAFETY: the ped is live (just looked up); its inventory is checked before use.
    let inv = unsafe { engine::inventory(ped.address()) };
    match step {
        Step::Weapon(weapon) => {
            // SAFETY: a live inventory.
            unsafe {
                if inv != 0 && engine::find_item(inv, weapon.hash) == 0 && !engine::add_weapon_item(inv, weapon.hash, weapon.ammo) {
                    zrox::log!("carry: the model's inventory didn't take weapon {:#010x}", weapon.hash);
                    return;
                }
            }
            for (kit, mods) in weapon.kits {
                steps.push(Step::Fill { path: alloc::vec![(weapon.hash, 0), kit], items: mods, tries: 8, create: true });
            }
        }
        Step::Fill { path, items, tries, create } => {
            if inv == 0 || path.is_empty() {
                return;
            }
            let holder = path[path.len() - 1].0;
            // SAFETY: a live inventory; rows are read and used within this call.
            unsafe {
                let rows = engine::inventory_rows(inv);
                // Down the path: the first row of the top item, then each child in its slot.
                let mut at = rows.iter().position(|r| r.item == path[0].0);
                let mut depth = 1;
                while let (Some(parent), Some(&(item, slot))) = (at, path.get(depth)) {
                    match rows.iter().position(|r| r.parent == Some(parent) && r.item == item) {
                        Some(found) => {
                            at = Some(found);
                            depth += 1;
                        }
                        None => {
                            // The model's copy lacks this row (or has another in its slot).
                            if create && tries == 8 {
                                if let Some(old) = rows.iter().find(|r| r.parent == Some(parent) && r.slot == slot) {
                                    engine::remove_item(inv, old.row, layout::ITEM_REMOVE_REASON);
                                }
                                let place = engine::Placement { parent: rows[parent].id, slot, count: 1 };
                                engine::add_items_at(inv, item, &[place], layout::ITEM_ADD_REASON);
                            }
                            at = None;
                        }
                    }
                }
                let Some(at) = at.filter(|_| depth == path.len()) else {
                    if create && tries == 8 && depth == 1 {
                        let places = engine::place_items(inv, path[0].0, 1, 0);
                        if places.is_empty() || !engine::add_items_at(inv, path[0].0, &places[..1], layout::ITEM_ADD_REASON) {
                            zrox::log!("carry: the model's inventory has no place for {:#010x}", path[0].0);
                            return;
                        }
                    }
                    if tries > 0 {
                        steps.push(Step::Fill { path, items, tries: tries - 1, create }); // not there yet
                    } else {
                        zrox::log!("carry: {holder:#010x} never arrived on the model, so what goes in it didn't");
                    }
                    return;
                };
                let mut put = 0;
                for &(item, slot) in &items {
                    let there = rows.iter().find(|r| r.parent == Some(at) && r.slot == slot);
                    if there.is_some_and(|r| r.item == item) {
                        put += 1;
                        continue;
                    }
                    if let Some(old) = there {
                        engine::remove_item(inv, old.row, layout::ITEM_REMOVE_REASON);
                    }
                    let place = engine::Placement { parent: rows[at].id, slot, count: 1 };
                    if engine::add_items_at(inv, item, &[place], layout::ITEM_ADD_REASON) {
                        put += 1;
                    } else {
                        zrox::log!("carry: {item:#010x} didn't go in {holder:#010x}");
                    }
                }
                zrox::log!("carry: {holder:#010x} got {put} of {} item(s)", items.len());
            }
        }
        Step::Draw(held) => {
            let _ = match held {
                Some(weapon) => ped.select_weapon(weapon),
                None => ped.holster_weapon(),
            };
        }
    }
}

#[derive(Default)]
pub struct Carry {
    /// What is still to be handed to the model, and to which ped.
    steps: Vec<Step>,
    steps_for: Option<ScriptHandle>,
    /// What every model of this swap gets (read from the story character).
    kit: Option<Kit>,
    carried: Option<Carried>,
    /// The played model's wardrobe, held loaded while playing as it.
    hold: Option<(u64, zrox::__private::rt::engine::PedOutfitRequest)>,
    /// The story character's own wardrobe, held loaded while it waits parked, so it shows at once
    /// when it comes back.
    original_hold: Option<zrox::__private::rt::engine::PedOutfitRequest>,
    /// Back as the story character: check it is drawn (`(ped, when, tries)`), and if not, dress it
    /// again in what it wears so its pieces load.
    revive: Option<(ScriptHandle, u64, u8)>,
}

/// Every currency the game defines (cash first).
fn currencies(g: &Game<'_>) -> Vec<Item> {
    let mut all = alloc::vec![Item::CURRENCY_CASH];
    all.extend(g.currencies().into_iter().map(|info| info.item));
    all
}

/// What `ped` holds of each currency (all of them, zero included).
fn amounts(g: &Game<'_>, ped: &Ped<'_>) -> Vec<(Item, u32)> {
    currencies(g).into_iter().map(|item| (item, ped.item_count(item).unwrap_or(0))).collect()
}

/// Gives or takes so `ped` holds exactly `amounts`.
fn set_amounts(ped: &Ped<'_>, amounts: &[(Item, u32)]) {
    for &(item, want) in amounts {
        let have = ped.item_count(item).unwrap_or(0);
        let result = if want > have {
            ped.give_currency(item, want - have)
        } else if have > want {
            ped.take_currency(item, have - want)
        } else {
            Ok(())
        };
        if let Err(error) = result {
            zrox::log!("carry: couldn't move money ({error})");
        }
    }
}

impl Carry {
    /// Keeps the carried things in step; call it every half second or so.
    pub fn tick(&mut self, g: &Game<'_>) {
        let Ok(me) = g.player() else { return };
        let Ok(handle) = me.handle() else { return };
        let swapped = g.player_model_changed();
        let now = g.now_ms();
        // The played model's wardrobe stays loaded while playing as it.
        let model = me.model().map(|m| m.hash()).unwrap_or(0);
        if !swapped {
            self.hold = None;
        } else if self.hold.as_ref().is_none_or(|(held, _)| *held != model) {
            self.hold = me.model().ok().and_then(|m| g.hold_population_outfit(m)).map(|hold| (model, hold));
        }
        // One piece of the kit per tick, to the model it was meant for.
        if self.steps_for == Some(handle) {
            if let Some(step) = self.steps.pop() {
                hand(&me, step, &mut self.steps);
            }
        } else {
            self.steps.clear();
        }
        if let Some((who, at, tries)) = self.revive {
            if swapped || handle != who {
                // Another model again before the check: nothing to check.
                self.revive = None;
            } else if now >= at {
                if me.ready_to_render().unwrap_or(true) {
                    if tries > 0 {
                        zrox::log!("carry: the story character shows again");
                    }
                    self.revive = None;
                    self.original_hold = None;
                } else if tries >= 4 {
                    zrox::log!("carry: the story character still isn't drawn after {tries} tries");
                    self.revive = None;
                    self.original_hold = None;
                } else {
                    zrox::log!("carry: the story character isn't drawn yet: dressing it again so its pieces load");
                    let _ = me.entity().set_visible(true);
                    if let Ok(outfit) = zrox::appearance::Outfit::of(g, &me) {
                        let result = outfit.apply_owned(g, &me, |_| true, |_, result| {
                            if let Err(error) = result {
                                zrox::log!("carry: dressing the story character again: {error}");
                            }
                            Ok(())
                        });
                        if let Err(error) = result {
                            zrox::log!("carry: couldn't dress the story character again ({error})");
                        }
                    }
                    self.revive = Some((who, now + 1_500, tries + 1));
                }
            }
        }
        match self.carried.as_mut() {
            None => {
                if !swapped {
                    return;
                }
                let Some(original) = g.parked_player() else { return };
                let Ok(original_handle) = original.handle() else { return };
                if original_handle == handle {
                    return;
                }
                let baseline = amounts(g, &original);
                set_amounts(&me, &baseline);
                self.original_hold = original.model().ok().and_then(|model| g.hold_population_outfit(model));
                self.kit = PENDING.lock().take();
                if self.kit.is_none() {
                    zrox::log!("carry: no weapons were read before the swap, so none go along");
                }
                self.give_kit(&me, handle);
                zrox::log!("carry: the model carries the character's money");
                self.carried = Some(Carried {
                    original: original_handle, model: handle, last: baseline.clone(), baseline, read_after: now + SETTLE_MS,
                });
            }
            Some(carried) if swapped && handle != carried.original => {
                if handle != carried.model {
                    // Another model: it carries what the last one had.
                    set_amounts(&me, &carried.last);
                    carried.model = handle;
                    let kit = self.kit.clone();
                    if let Some(kit) = kit {
                        self.steps = steps(&kit);
                        self.steps_for = Some(handle);
                        // SAFETY: the player is live (looked up this tick).
                        unsafe { zrox::__private::rt::engine::set_carry_limits_lifted(me.address(), true) };
                    }
                    carried.read_after = now + SETTLE_MS;
                } else if now >= carried.read_after {
                    carried.last = amounts(g, &me);
                }
            }
            Some(_) => self.settle(g),
        }
    }

    /// Starts handing the kit to the model.
    fn give_kit(&mut self, me: &Ped<'_>, handle: ScriptHandle) {
        let Some(kit) = self.kit.as_ref() else { return };
        // The model takes everything the character carries: a model's own limits (one weapon
        // per wheel slot) would refuse some of it.
        // SAFETY: the player is live (looked up this tick).
        unsafe { zrox::__private::rt::engine::set_carry_limits_lifted(me.address(), true) };
        self.steps = steps(kit);
        self.steps_for = Some(handle);
    }

    /// Back as the character (or unloading): it gets what was earned or spent as the model.
    pub fn settle(&mut self, g: &Game<'_>) {
        self.steps.clear();
        self.steps_for = None;
        self.kit = None;
        let Some(carried) = self.carried.take() else { return };
        self.hold = None;
        // Check shortly that the character is drawn (its pieces may have to load again).
        self.revive = Some((carried.original, g.now_ms() + 800, 0));
        let Some(original) = g.ped_from_handle(carried.original) else {
            zrox::log!("carry: the story character is gone; money changes as the model weren't kept");
            return;
        };
        for (&(item, before), &(_, after)) in carried.baseline.iter().zip(&carried.last) {
            let result = if after > before {
                original.give_currency(item, after - before)
            } else if before > after {
                original.take_currency(item, before - after)
            } else {
                Ok(())
            };
            if let Err(error) = result {
                zrox::log!("carry: couldn't settle money ({error})");
            }
        }
        zrox::log!("carry: back as the story character");
    }
}
