//! Vehicle Customization sessions: parts previewed live as you move through a list (kept only
//! when you choose them), the vehicle's own factory parts for Remove, and an undo history per
//! vehicle that goes back as far as you like.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::{Cell, RefCell};

use zrox::{Error, Game, Result, ScriptHandle};

fn read_parts(g: &Game<'_>, key: &str) -> alloc::collections::BTreeSet<u32> {
    g.store().get(key).unwrap_or_default().split(',')
        .filter_map(|part| u32::from_str_radix(part.trim(), 16).ok()).collect()
}

fn write_parts(g: &Game<'_>, key: &str, parts: &alloc::collections::BTreeSet<u32>) {
    if parts.is_empty() {
        g.store().remove(key);
    } else {
        let list: Vec<String> = parts.iter().map(|part| alloc::format!("{part:08x}")).collect();
        let _ = g.store().set(key, list.join(","));
    }
}

fn breaks_key(model: u64) -> String {
    alloc::format!("vehicle.breaks.{model:016x}")
}

/// Parts that broke vehicles of `model` (took wheels off): never listed again.
pub fn breaking(g: &Game<'_>, model: u64) -> alloc::collections::BTreeSet<u32> {
    read_parts(g, &breaks_key(model))
}

/// Notes that `parts` broke a vehicle of `model`.
pub fn mark_breaking(g: &Game<'_>, model: u64, parts: &[u32]) {
    let mut known = breaking(g, model);
    let before = known.len();
    known.extend(parts.iter().copied());
    if known.len() != before {
        write_parts(g, &breaks_key(model), &known);
    }
}

/// Whether a part change broke the vehicle: it had wheels before and has fewer now.
pub fn lost_wheels(before: u32, after: Option<u32>) -> bool {
    before > 0 && after.is_some_and(|after| after < before)
}

/// How long a new part has to come on before the change counts as failed.
pub const LOAD_WAIT_MS: u64 = 5000;
/// How long a change of options whose pieces aren't known is given to show.
const UNKNOWN_WAIT_MS: u64 = 1500;

/// The parts fitted in each slot: `(slot, parts)`.
pub type Fit = Vec<(u32, Vec<u32>)>;

/// A complete vehicle appearance, read once per preview or kept batch.
#[derive(Clone, Debug, PartialEq)]
pub struct Appearance {
    slots: Fit,
    installed: Vec<u32>,
    paint: Option<[[f32; 3]; 2]>,
    tint: Option<(u8, u8, u8)>,
}

impl Appearance {
    pub fn capture(vehicle: &zrox::Vehicle<'_>) -> Result<Self> {
        Self::capture_slots(vehicle, core::iter::empty())
    }

    pub fn capture_slots(vehicle: &zrox::Vehicle<'_>, extra_slots: impl IntoIterator<Item = u32>) -> Result<Self> {
        let mut slots = BTreeMap::<u32, Vec<u32>>::new();
        // The live definitions already contain the current physical parts. Cataloguing every
        // choice here used to synchronously generate the entire shop on each apply and rollback.
        let active = vehicle.custom_items()?;
        for item in active.iter().filter(|item| item.installed) {
            slots.entry(item.slot).or_default().push(item.hash);
        }
        for slot in extra_slots {
            let equipped = vehicle.shop_equipped(slot)?;
            let list = slots.entry(slot).or_default();
            if equipped != 0 && equipped != u32::MAX {
                list.push(equipped);
            }
        }
        let installed = vehicle.installed_custom_hashes()?;
        for &hash in &installed {
            if slots.values().any(|parts| parts.contains(&hash)) {
                continue;
            }
            if let Some(slot) = crate::vehicle_assets::live_slot(hash) {
                slots.entry(slot).or_default().push(hash);
            }
        }
        let slots = slots.into_iter().map(|(slot, mut parts)| {
            parts.sort_unstable();
            parts.dedup();
            (slot, parts)
        }).collect();
        Ok(Self { slots, installed, paint: vehicle.body_paint().ok(), tint: vehicle.tint().ok() })
    }

    fn parts(&self) -> impl Iterator<Item = u32> + '_ {
        self.installed.iter().copied().chain(self.slots.iter().flat_map(|(_, hashes)| hashes.iter().copied()))
            .filter(|&id| id != 0 && id != u32::MAX)
    }

    fn edits(&self, current: &Self) -> (Vec<u32>, Vec<u32>) {
        let target: BTreeSet<_> = self.parts().collect();
        let existing: BTreeSet<_> = current.parts().collect();
        let remove = existing.difference(&target).copied().collect();
        let mut seen = BTreeSet::new();
        let fit = self.parts().filter(|id| !existing.contains(id) && seen.insert(*id)).collect();
        (remove, fit)
    }

    pub fn same_appearance(&self, other: &Self) -> bool {
        self.edits(other) == (Vec::new(), Vec::new()) && self.paint == other.paint && self.tint == other.tint
    }

    /// Restore the committed look between options when the previous preview
    /// displaced parts in another slot. Ordinary changes keep their fast path.
    pub fn displaced_other_slots(&self, vehicle: &zrox::Vehicle<'_>, slot: u32) -> bool {
        let physical_slot = if slot == crate::paint::LIVERY_COLOR { crate::paint::LIVERY } else { slot };
        let Ok(now) = vehicle.installed_custom_hashes() else { return true };
        self.slots.iter().any(|(category, parts)| {
            *category != physical_slot && parts.iter().any(|part| {
                self.installed.contains(part) && !now.contains(part)
            })
        })
    }

    fn fitted(&self, slot: u32) -> &[u32] {
        self.slots.iter().find(|(id, _)| *id == slot).map_or(&[], |(_, parts)| parts)
    }


}

fn fit_item_allowing_cross_kit(v: &zrox::Vehicle<'_>, part: u32) -> Result<()> {
    v.add_custom_item(part)?;
    let needs_direct = v.resolved_shop_parts(part).unwrap_or_default().is_empty()
        && !v.installed_custom_hashes().unwrap_or_default().contains(&part);
    if needs_direct {
        let _ = v.add_custom_item_direct(part);
    }
    Ok(())
}

pub fn restore_appearance(
    g: &Game<'_>, handle: ScriptHandle, appearance: Appearance,
    busy: Rc<Cell<bool>>, done: Box<dyn FnOnce(&Game<'_>, bool)>,
) -> Result<()> {
    if busy.get() {
        return Err(Error::Refused("wait for the current part change to finish"));
    }
    let vehicle = g.vehicle_from_handle(handle).ok_or(Error::Refused("the vehicle is no longer available"))?;
    let current = Appearance::capture_slots(&vehicle, appearance.slots.iter().map(|(slot, _)| *slot))?;
    let (remove, fit) = appearance.edits(&current);
    // Restore a displaced roof part or livery only after the incompatible preview
    // has been removed; regular physical replacements retain their safe add-first order.
    let target_slots: BTreeSet<_> = fit.iter().copied().filter_map(crate::vehicle_assets::live_slot).collect();
    let mut displaced = Vec::new();
    for &hash in &remove {
        if let Some(slot) = crate::vehicle_assets::live_slot(hash) {
            if crate::paint::conflicts_with(slot, &target_slots) {
                if let Err(error) = vehicle.remove_custom_item(hash) {
                    for &part in &displaced { let _ = vehicle.add_custom_item(part); }
                    return Err(error);
                }
                displaced.push(hash);
            }
        }
    }
    for (index, &hash) in fit.iter().enumerate() {
        if let Err(error) = fit_item_allowing_cross_kit(&vehicle, hash) {
            for &part in &fit[..index] { let _ = vehicle.remove_custom_item(part); }
            for &part in &displaced { let _ = fit_item_allowing_cross_kit(&vehicle, part); }
            return Err(error);
        }
    }

    busy.set(true);
    let mut next_read = 0;
    let mut removal_submitted = remove.is_empty();
    g.when(LOAD_WAIT_MS, move |g| {
        let Some(vehicle) = g.vehicle_from_handle(handle) else { return true };
        if g.now_ms() < next_read {
            return false;
        }
        next_read = g.now_ms() + 90;
        let Ok(installed) = vehicle.installed_custom_hashes() else { return false };
        if !fit.iter().all(|part| installed.contains(part)) {
            return false;
        }
        if remove.iter().all(|part| !installed.contains(part)) {
            return true;
        }
        if !removal_submitted {
            removal_submitted = true;
            // A replacement can have already removed the old part in the game's own fitter.
            for &hash in remove.iter().filter(|hash| installed.contains(hash)) {
                let _ = vehicle.remove_custom_item(hash);
            }
        }
        false
    }, move |g, finished| {
        let restored = finished && g.vehicle_from_handle(handle).is_some_and(|vehicle| {
            if !vehicle.installed_custom_hashes().is_ok_and(|now| {
                appearance.installed.iter().all(|part| now.contains(part))
            }) {
                return false;
            }
            let paint = appearance.paint.is_none_or(|paint| {
                vehicle.body_paint().is_ok_and(|now| now == paint) || vehicle.set_body_paint(paint).is_ok()
            });
            let tint = appearance.tint.is_none_or(|(r, green, b)| {
                vehicle.tint().is_ok_and(|now| now == (r, green, b)) || vehicle.set_tint(r, green, b).is_ok()
            });
            paint && tint
        });
        busy.set(false);
        done(g, restored);
        Ok(())
    });
    Ok(())
}

/// One kept change: what the slots it touched held before it.
#[derive(Clone)]
pub struct Change {
    pub label: String,
    pub before: Fit,
    pub appearance: Option<(Appearance, Appearance)>,
}

/// A slot page being browsed: what the slot held when the page opened (or at the last choice),
/// and which row the vehicle shows now.
#[derive(Clone)]
pub struct Preview {
    pub handle: ScriptHandle,
    pub slot: u32,
    pub committed: Vec<u32>,
    pub appearance: Option<Appearance>,
    pub whole_look: bool,
    /// The row whose parts the vehicle shows (`None`: the committed parts).
    pub shown: Option<usize>,
    /// The highlighted row and since when (ms), so a part is only fitted once the highlight rests.
    pub wanted: usize,
    pub since: u64,
    /// Whether the highlight has moved since the page opened (opening a page fits nothing).
    pub moved: bool,
    /// A row chosen while a change was still loading: fitted and kept when the game is ready.
    pub choose: Option<(usize, String)>,
    /// The last row whose parts the game couldn't load (shown as such, not as previewing).
    pub failed: Option<usize>,
}

/// A row rests this long before its part is fitted (scrolling through a list fits nothing).
pub const SETTLE_MS: u64 = 120;
/// The most changes kept per vehicle.
const MAX_STEPS: usize = 400;

#[derive(Default)]
pub struct Garage {
    baselines: BTreeMap<[u64; 2], Fit>,
    history: BTreeMap<[u64; 2], Vec<Change>>,
    /// Undone changes, newest last: the change and what its slots held with it (Redo).
    redo: BTreeMap<[u64; 2], Vec<(Change, Fit)>>,
    pub preview: Option<Preview>,
    /// Pages left with a preview on the vehicle while a change was still loading: put back next.
    reverts: Vec<Preview>,
    /// The page whose kept parts are being put back right now.
    reverting: Option<Preview>,
}

struct ResolvedSelection {
    vehicle: ScriptHandle,
    slot: u32,
    hash: u32,
    parts: Vec<u32>,
}

static RESOLVED_SELECTIONS: zrox::host::Mutex<Vec<ResolvedSelection>> = zrox::host::Mutex::new(Vec::new());

fn remember_fit(vehicle: ScriptHandle, expected: &[(u32, u32, Vec<u32>)]) {
    let mut recent = RESOLVED_SELECTIONS.lock();
    for (slot, hash, parts) in expected {
        if parts.is_empty() || parts.as_slice() == [*hash] {
            continue;
        }
        recent.retain(|entry| (entry.vehicle, entry.slot, entry.hash) != (vehicle, *slot, *hash));
        if recent.len() >= 96 {
            recent.remove(0);
        }
        recent.push(ResolvedSelection { vehicle, slot: *slot, hash: *hash, parts: parts.clone() });
    }
}

/// The parts of `items` the vehicle has fitted in `slot`. Shop bundles are represented by
/// their selection ID when their resolved physical parts are all fitted.
pub fn fitted_in(v: &zrox::Vehicle<'_>, installed: &[zrox::VehicleCustomItem], slot: u32, items: &[u32]) -> Vec<u32> {
    let equipped = v.shop_equipped(slot).unwrap_or(0);
    let vehicle = v.handle().ok();
    let recent = RESOLVED_SELECTIONS.lock();
    let active = |hash| installed.iter().any(|item| item.hash == hash && item.installed);
    let direct: Vec<_> = items.iter().copied().filter(|&hash| hash == equipped || active(hash)).collect();
    if !direct.is_empty() {
        return direct;
    }
    // Two catalogue names can resolve to the same parts. Prefer the one chosen most recently.
    recent.iter().rev().find(|entry| {
        Some(entry.vehicle) == vehicle && entry.slot == slot && items.contains(&entry.hash)
            && entry.parts.iter().copied().all(active)
    }).map_or_else(Vec::new, |entry| alloc::vec![entry.hash])
}

impl Garage {
    /// Remembers the vehicle's parts the first time it is customized: its factory parts, which
    /// Remove and "Restore Factory Parts" put back.
    pub fn note_vehicle(&mut self, handle: ScriptHandle, fit: Fit) {
        self.baselines.entry(handle.0).or_insert(fit);
    }

    pub fn factory(&self, handle: ScriptHandle, slot: u32) -> Vec<u32> {
        self.baselines.get(&handle.0)
            .and_then(|fit| fit.iter().find(|(s, _)| *s == slot))
            .map(|(_, parts)| parts.clone())
            .unwrap_or_default()
    }

    pub fn factory_fit(&self, handle: ScriptHandle) -> Fit {
        self.baselines.get(&handle.0).cloned().unwrap_or_default()
    }

    pub fn record(&mut self, handle: ScriptHandle, change: Change) {
        if change.before.is_empty() && change.appearance.is_none() {
            return;
        }
        // A new change: nothing undone can be redone any more.
        self.redo.remove(&handle.0);
        self.keep(handle, change);
    }

    fn keep(&mut self, handle: ScriptHandle, change: Change) {
        let steps = self.history.entry(handle.0).or_default();
        steps.push(change);
        if steps.len() > MAX_STEPS {
            steps.remove(0);
        }
    }

    /// The kept changes, oldest first.
    pub fn steps(&self, handle: ScriptHandle) -> &[Change] {
        self.history.get(&handle.0).map_or(&[], Vec::as_slice)
    }

    /// What the slots held before the newest `count` changes: undoing them puts this back.
    pub fn undo_target(&self, handle: ScriptHandle, count: usize) -> Fit {
        let steps = self.steps(handle);
        let mut target: Fit = Vec::new();
        // Newest first, so an older step's "before" wins for a slot several steps touched.
        for change in steps.iter().rev().take(count) {
            for (slot, parts) in &change.before {
                match target.iter_mut().find(|(s, _)| s == slot) {
                    Some(entry) => entry.1 = parts.clone(),
                    None => target.push((*slot, parts.clone())),
                }
            }
        }
        target
    }

    /// Starts a slot page's preview. A page left before its preview could be put back is queued
    /// to be put back; for the same slot, what it kept (not what the vehicle shows) stays kept.
    pub fn begin(&mut self, mut preview: Preview) {
        let same = |p: &Preview| p.handle == preview.handle && p.slot == preview.slot;
        if let Some(old) = self.preview.take() {
            if same(&old) {
                preview.committed = old.committed;
                preview.appearance = old.appearance;
            } else {
                if old.handle == preview.handle {
                    preview.appearance = old.appearance.clone();
                    if let Some(snapshot) = &preview.appearance {
                        preview.committed = snapshot.slots.iter().find(|(slot, _)| *slot == preview.slot)
                            .map_or_else(Vec::new, |(_, parts)| parts.clone());
                    }
                }
                self.reverts.push(old);
            }
        }
        if let Some(at) = self.reverts.iter().position(|p| same(p)) {
            let old = self.reverts.remove(at);
            preview.committed = old.committed;
            preview.appearance = old.appearance;
        } else if let Some(back) = self.reverting.as_ref().filter(|p| same(p)) {
            preview.committed = back.committed.clone();
            preview.appearance = back.appearance.clone();
        }
        self.preview = Some(preview);
    }

    /// Whether a left page's preview is still to be put back, or being put back.
    pub fn reverting(&self) -> bool {
        !self.reverts.is_empty() || self.reverting.is_some()
    }

    /// The newest change was undone: `after` is what its slots held with it, for Redo.
    pub fn undone(&mut self, handle: ScriptHandle, after: Fit) {
        let Some(change) = self.history.get_mut(&handle.0).and_then(Vec::pop) else { return };
        let redo = self.redo.entry(handle.0).or_default();
        redo.push((change, after));
        if redo.len() > MAX_STEPS {
            redo.remove(0);
        }
    }

    /// The newest undone change: what to fit again, and its label.
    pub fn redo_target(&self, handle: ScriptHandle) -> Option<(Fit, String)> {
        self.redo.get(&handle.0)?.last().map(|(change, after)| (after.clone(), change.label.clone()))
    }

    pub fn redo_appearance(&self, handle: ScriptHandle) -> Option<Appearance> {
        let (change, _) = self.redo.get(&handle.0)?.last()?;
        change.appearance.as_ref().map(|(_, after)| after.clone())
    }

    pub fn redo_count(&self, handle: ScriptHandle) -> usize {
        self.redo.get(&handle.0).map_or(0, Vec::len)
    }

    /// The newest undone change was fitted again: it is a kept change again.
    pub fn redone(&mut self, handle: ScriptHandle) {
        if let Some((change, _)) = self.redo.get_mut(&handle.0).and_then(Vec::pop) {
            self.keep(handle, change);
        }
    }

    /// Forgets the newest `count` changes (after they were undone).
    #[cfg(test)]
    pub fn drop_steps(&mut self, handle: ScriptHandle, count: usize) {
        if let Some(steps) = self.history.get_mut(&handle.0) {
            let keep = steps.len().saturating_sub(count);
            steps.truncate(keep);
        }
    }
}

/// Puts each slot of `want` to exactly its parts: the new parts go on first and the old ones
/// come off once the game shows the new ones, so the vehicle is never left without a part the
/// change didn't mean to take away. `busy` is held until the game has finished; `done` gets
/// whether every part ended up as asked.
pub fn apply(
    g: &Game<'_>,
    handle: ScriptHandle,
    want: Fit,
    busy: Rc<Cell<bool>>,
    done: Box<dyn FnOnce(&Game<'_>, bool)>,
) -> Result<()> {
    apply_noting(g, handle, want, busy, None, done)
}

/// [`apply`], and when it fails because parts never came on, the parts that didn't (only those:
/// parts of the change that did load, or were already on, aren't blamed) go into `missing`.
/// Nothing goes there when the vehicle went away.
pub fn apply_noting(
    g: &Game<'_>,
    handle: ScriptHandle,
    want: Fit,
    busy: Rc<Cell<bool>>,
    missing: Option<Rc<RefCell<Vec<u32>>>>,
    done: Box<dyn FnOnce(&Game<'_>, bool)>,
) -> Result<()> {
    if busy.get() {
        return Err(Error::Refused("wait for the current part change to finish"));
    }
    // Respray choices fit their recipe's pieces (crate::paint).
    let v = g.vehicle_from_handle(handle).ok_or(Error::Refused("the vehicle is no longer available"))?;
    let want = crate::paint::expand(handle, want);
    let installed = v.custom_items()?;
    let original = Appearance::capture(&v)?;
    let want = crate::paint::replace_conflicts(&v, &installed, want);
    let before = v.installed_custom_hashes()?;
    let expected: Vec<_> = want.iter().flat_map(|(slot, parts)| {
        parts.iter().map(|part| (*slot, *part))
    }).map(|(slot, part)| {
        let fitted = v.shop_equipped(slot).unwrap_or(0);
        // The parts the game fits for the selection. Empty when it can't say: then the
        // selection is fitted once the vehicle gains parts it didn't have (a shop option made of
        // model-specific pieces, such as seats, upholstery or tints, is never itself installed).
        let resolved = if fitted == part || before.contains(&part) {
            alloc::vec![part]
        } else {
            v.resolved_shop_parts(part).unwrap_or_default()
        };
        (slot, part, resolved)
    }).collect();
    let protected: BTreeSet<_> = expected.iter().flat_map(|(_, selection, parts)| {
        core::iter::once(*selection).chain(parts.iter().copied())
    }).collect();
    let mut extra_slots = BTreeMap::<u32, Vec<u32>>::new();
    for part in before.iter().copied().filter(|part| !installed.iter().any(|item| item.hash == *part)) {
        if let Some(slot) = crate::vehicle_assets::live_slot(part) {
            extra_slots.entry(slot).or_default().push(part);
        }
    }
    let mut add = Vec::new();
    let mut remove = Vec::new();
    for (slot, part, _) in &expected {
        if !before.contains(part) && v.shop_equipped(*slot)? != *part && !add.iter().any(|&(_, hash)| hash == *part) {
            add.push((*slot, *part));
        }
    }
    // The pieces earlier choices of this kind brought (remembered when they were fitted).
    let earlier: BTreeMap<u32, Vec<u32>> = {
        let recent = RESOLVED_SELECTIONS.lock();
        let mut map = BTreeMap::<u32, Vec<u32>>::new();
        for entry in recent.iter().filter(|e| e.vehicle == handle) {
            map.entry(entry.slot).or_default().extend(entry.parts.iter().copied().filter(|p| before.contains(p)));
        }
        map
    };
    for (slot, _) in &want {
        let equipped = v.shop_equipped(*slot)?;
        let current = installed.iter().filter(|item| item.installed && item.slot == *slot).map(|item| item.hash)
            .chain((equipped != 0 && equipped != u32::MAX).then_some(equipped))
            .chain(extra_slots.get(slot).into_iter().flatten().copied())
            .chain(earlier.get(slot).into_iter().flatten().copied());
        for old in current {
            if !protected.contains(&old) && !remove.iter().any(|&(_, h)| h == old) {
                remove.push((*slot, old));
            }
        }
    }
    // Cross-category removals are necessary before the shop accepts the new option.
    // Physical slot overlap comes from the game's resolver, rather than names or menu positions.
    let occupied: BTreeSet<u32> = expected.iter().flat_map(|(_, selection, parts)| {
        core::iter::once(*selection).chain(parts.iter().copied())
    }).filter_map(crate::vehicle_assets::live_slot).collect();
    for item in &installed {
        if occupied.contains(&item.slot) && !protected.contains(&item.hash)
            && !remove.iter().any(|&(_, hash)| hash == item.hash) {
            remove.push((item.slot, item.hash));
        }
    }
    let mut cleared = Vec::new();
    for &(slot, part) in &remove {
        let replacing_wrap = slot == crate::paint::LIVERY
            && expected.iter().any(|(target, _, _)| *target == crate::paint::LIVERY_STYLE)
            && !crate::paint::is_custom_livery_color(part);
        if replacing_wrap || !expected.iter().any(|(target, _, _)| *target == slot) {
            if let Err(error) = v.remove_custom_item(part) {
                for &old in &cleared { let _ = v.add_custom_item(old); }
                return Err(error);
            }
            cleared.push(part);
        }
    }
    // A removal alone is not evidence that an unknown new selection loaded.
    let before_fit = v.installed_custom_hashes().unwrap_or_else(|_| before.clone());
    zrox::__private::rt::diagnostics::record(2, format_args!(
        "vehicle-fit request={handle:?} expected={expected:08x?} add={add:08x?} remove={remove:08x?}"
    ));
    if add.is_empty() && remove.is_empty() {
        let expected = settle(&v, expected, &before);
        remember_fit(handle, &expected);
        done(g, true);
        return Ok(());
    }
    for (n, &(_, part)) in add.iter().enumerate() {
        if let Err(error) = fit_item_allowing_cross_kit(&v, part) {
            // Take back what this change already put on, so the vehicle stays as it was.
            for &(_, fitted) in &add[..n] { let _ = v.remove_custom_item(fitted); }
            for &old in &cleared { let _ = fit_item_allowing_cross_kit(&v, old); }
            return Err(error);
        }
    }
    // Most parts are on at once: then the old ones come off in the same moment.
    if all_on(&v, &expected, &before_fit) {
        let expected = settle(&v, expected, &before);
        take_off(&v, &remove);
        if all_off(&v, &remove) && all_on(&v, &expected, &before) {
            remember_fit(handle, &expected);
            done(g, true);
            return Ok(());
        }
        busy.set(true);
        wait_off(g, handle, expected, remove, before, busy, done);
        return Ok(());
    }
    busy.set(true);
    // Only options whose pieces aren't known: the vehicle changes within moments if the game
    // fits them, and doesn't change at all when it already looks that way (the option's pieces
    // are already on), so a shorter wait settles it.
    let unknown_only = expected.iter().all(|(_, part, resolved)| resolved.is_empty() && !before.contains(part));
    // Some parts (paint finishes among them) take a while to stream in: give them time.
    let check = expected.clone();
    let check_before = before_fit.clone();
    let last_check = Cell::new(0);
    g.when(if unknown_only { UNKNOWN_WAIT_MS } else { LOAD_WAIT_MS }, move |g| {
        let now = g.now_ms();
        if now < last_check.get() {
            return false;
        }
        last_check.set(now + 90);
        g.vehicle_from_handle(handle).is_none_or(|v| all_on(&v, &check, &check_before))
    }, move |g, fitted| {
        let Some(car) = g.vehicle_from_handle(handle) else {
            busy.set(false);
            done(g, false);
            return Ok(());
        };
        if !fitted && unknown_only && cleared.is_empty() && same_parts(&car.installed_custom_hashes().unwrap_or_default(), &before) {
            // Nothing changed: the option's pieces were already on. It is what the vehicle has.
            zrox::__private::rt::diagnostics::record(2, format_args!("vehicle-fit unchanged vehicle={handle:?} expected={expected:08x?}: already fitted"));
            busy.set(false);
            done(g, true);
            return Ok(());
        }
        if !fitted && !all_on(&car, &expected, &before_fit) {
            let installed = car.installed_custom_hashes().unwrap_or_default();
            let failures: Vec<_> = expected.iter().filter_map(|(slot, part, resolved)| {
                (!part_is_fitted(&car, &installed, *slot, *part, resolved, &before)).then(|| {
                    (*slot, *part, car.shop_equipped(*slot).ok(), resolved.clone())
                })
            }).collect();
            if let Some(missing) = &missing {
                missing.borrow_mut().extend(failures.iter().map(|(_, part, _, _)| *part));
            }
            zrox::log!("vehicle-fit unconfirmed vehicle={handle:?} (slot, selection, equipped, expected)={failures:08x?} before={before:08x?} after={installed:08x?}");
            busy.set(false);
            let completed = Rc::new(RefCell::new(Some(done)));
            let callback = completed.clone();
            if restore_appearance(g, handle, original, busy.clone(), Box::new(move |g, _| {
                if let Some(done) = callback.borrow_mut().take() { done(g, false); }
            })).is_err() {
                busy.set(false);
                if let Some(done) = completed.borrow_mut().take() { done(g, false); }
            }
            return Ok(());
        }
        let expected = settle(&car, expected, &before);
        zrox::__private::rt::diagnostics::record(2, format_args!("vehicle-fit verified vehicle={handle:?} expected={expected:08x?}"));
        take_off(&car, &remove);
        if all_off(&car, &remove) && all_on(&car, &expected, &before) {
            remember_fit(handle, &expected);
            busy.set(false);
            done(g, true);
            return Ok(());
        }
        wait_off(g, handle, expected, remove, before, busy, done);
        Ok(())
    });
    Ok(())
}

/// Whether a selection is fitted: it is installed or the shop's current item, or its parts are;
/// or, when its parts aren't known (`parts` empty), the vehicle gained parts it didn't have
/// `before` (the game fitted the selection's pieces).
fn part_is_fitted(v: &zrox::Vehicle<'_>, installed: &[u32], slot: u32, item: u32, parts: &[u32], before: &[u32]) -> bool {
    installed.contains(&item)
        || (!parts.is_empty() && parts.iter().all(|p| installed.contains(p)))
        || v.shop_equipped(slot).is_ok_and(|equipped| equipped == item)
        || (parts.is_empty() && installed.iter().any(|hash| !before.contains(hash)))
}

/// Whether two part lists hold the same parts.
fn same_parts(a: &[u32], b: &[u32]) -> bool {
    a.len() == b.len() && a.iter().all(|p| b.contains(p))
}

/// Whether all requested physical parts are fitted.
fn all_on(v: &zrox::Vehicle<'_>, want: &[(u32, u32, Vec<u32>)], before: &[u32]) -> bool {
    let Ok(installed) = v.installed_custom_hashes() else { return false };
    want.iter().all(|(slot, part, resolved)| part_is_fitted(v, &installed, *slot, *part, resolved, before))
}

/// Fills in the parts of selections whose parts weren't known: what the vehicle gained (once
/// fitted), so the selection is recognised as fitted afterwards ([`fitted_in`]).
fn settle(v: &zrox::Vehicle<'_>, mut expected: Vec<(u32, u32, Vec<u32>)>, before: &[u32]) -> Vec<(u32, u32, Vec<u32>)> {
    let installed = v.installed_custom_hashes().unwrap_or_default();
    let direct: Vec<u32> = expected.iter().map(|(_, part, _)| *part).collect();
    let gained: Vec<u32> = installed.iter().copied().filter(|p| !before.contains(p) && !direct.contains(p)).collect();
    for (_, part, resolved) in &mut expected {
        if resolved.is_empty() {
            if installed.contains(part) {
                *resolved = alloc::vec![*part];
            } else if !gained.is_empty() {
                *resolved = gained.clone();
            }
        }
    }
    expected
}

/// Takes the old parts off (those still fitted).
fn take_off(v: &zrox::Vehicle<'_>, remove: &[(u32, u32)]) {
    for &(slot, old) in remove {
        if v.has_shop_item(slot, old).unwrap_or(false) {
            let _ = v.remove_custom_item(old);
        }
    }
}

/// Whether the old parts are off.
fn all_off(v: &zrox::Vehicle<'_>, remove: &[(u32, u32)]) -> bool {
    remove.iter().all(|&(slot, old)| v.has_shop_item(slot, old).is_ok_and(|present| !present))
}

/// Waits for the old parts to come off; the new ones are on either way.
fn wait_off(g: &Game<'_>, handle: ScriptHandle, expected: Vec<(u32, u32, Vec<u32>)>, remove: Vec<(u32, u32)>, before: Vec<u32>, busy: Rc<Cell<bool>>, done: Box<dyn FnOnce(&Game<'_>, bool)>) {
    let pending = remove.clone();
    let wanted = expected.clone();
    let earlier = before.clone();
    g.when(1500, move |g| g.vehicle_from_handle(handle).is_none_or(|v| all_off(&v, &pending) && all_on(&v, &wanted, &earlier)), move |g, finished| {
        busy.set(false);
        let verified = g.vehicle_from_handle(handle).is_some_and(|v| {
            finished || (all_off(&v, &remove) && all_on(&v, &expected, &before))
        });
        if !verified {
            zrox::log!("vehicle-fit replacement incomplete vehicle={handle:?} expected={expected:08x?} remove={remove:08x?}");
        } else {
            remember_fit(handle, &expected);
        }
        done(g, verified);
        Ok(())
    });
}

/// Puts back the kept parts of the next page left with a preview on the vehicle: a page queued
/// by [`Garage::begin`] first, then (with `open`) the page now open. One at a time.
pub fn revert_next(g: &Game<'_>, garage: &Rc<RefCell<Garage>>, open: bool, busy: Rc<Cell<bool>>, refresh: Rc<Cell<bool>>) {
    if busy.get() || garage.borrow().reverting.is_some() {
        return;
    }
    let preview = {
        let mut garage = garage.borrow_mut();
        if garage.reverts.is_empty() {
            if open { garage.preview.take() } else { None }
        } else {
            Some(garage.reverts.remove(0))
        }
    };
    let Some(preview) = preview else { return };
    garage.borrow_mut().reverting = Some(preview.clone());
    let back = garage.clone();
    let done = Box::new(move |_: &Game<'_>, ok: bool| {
        back.borrow_mut().reverting = None;
        refresh.set(true);
        if !ok {
            zrox::log!("customization: the previewed vehicle appearance could not be restored");
        }
    });
    let result = if let Some(appearance) = preview.appearance {
        if preview.whole_look && preview.shown.is_some() {
            let prepared = appearance.clone();
            let rest = busy.clone();
            let back_on_error = garage.clone();
            let handle = preview.handle;
            let slot = preview.slot;
            apply(g, handle, alloc::vec![(slot, preview.committed)], busy, Box::new(move |g, _| {
                if let Err(error) = restore_appearance(g, handle, prepared, rest, done) {
                    back_on_error.borrow_mut().reverting = None;
                    zrox::log!("customization: {error}");
                }
            }))
        } else {
            restore_appearance(g, preview.handle, appearance, busy, done)
        }
    } else {
        apply(g, preview.handle, alloc::vec![(preview.slot, preview.committed)], busy, done)
    };
    if let Err(error) = result {
        garage.borrow_mut().reverting = None;
        zrox::log!("customization: {error}");
    }
}

/// Natural order for names: "Stage 2" before "Stage 10", case ignored.
pub fn natural_cmp(a: &str, b: &str) -> core::cmp::Ordering {
    let (mut x, mut y) = (a.as_bytes(), b.as_bytes());
    loop {
        match (x.first(), y.first()) {
            (None, None) => return core::cmp::Ordering::Equal,
            (None, _) => return core::cmp::Ordering::Less,
            (_, None) => return core::cmp::Ordering::Greater,
            (Some(c), Some(d)) if c.is_ascii_digit() && d.is_ascii_digit() => {
                let n = x.iter().take_while(|b| b.is_ascii_digit()).count();
                let m = y.iter().take_while(|b| b.is_ascii_digit()).count();
                let value = |digits: &[u8]| digits.iter().fold(0u64, |v, d| v.saturating_mul(10).saturating_add(u64::from(d - b'0')));
                let order = value(&x[..n]).cmp(&value(&y[..m]));
                if order != core::cmp::Ordering::Equal {
                    return order;
                }
                x = &x[n..];
                y = &y[m..];
            }
            (Some(c), Some(d)) => {
                let order = c.to_ascii_lowercase().cmp(&d.to_ascii_lowercase());
                if order != core::cmp::Ordering::Equal {
                    return order;
                }
                x = &x[1..];
                y = &y[1..];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn random_look_undo_restores_raw_parts_and_empties_new_slots() {
        let before = Appearance {
            slots: alloc::vec![(7, alloc::vec![11]), (8, Vec::new())],
            installed: alloc::vec![90, 92, 11],
            paint: Some([[0.4; 3], [0.5; 3]]),
            tint: Some((1, 2, 3)),
        };
        let after = Appearance {
            slots: alloc::vec![(7, alloc::vec![12]), (8, alloc::vec![13])],
            installed: alloc::vec![90, 99, 12, 13],
            paint: Some([[0.7; 3], [0.8; 3]]),
            tint: Some((3, 2, 1)),
        };
        assert_eq!(before.edits(&after), (alloc::vec![12, 13, 99], alloc::vec![92, 11]));
        assert_eq!(after.edits(&before), (alloc::vec![11, 92], alloc::vec![99, 12, 13]));
        let mut garage = Garage::default();
        let handle = ScriptHandle([7, 1]);
        garage.record(handle, Change { label: "Random Look".into(), before: Vec::new(), appearance: Some((before, after.clone())) });
        garage.undone(handle, Vec::new());
        assert!(garage.redo_appearance(handle).is_some_and(|saved| saved.same_appearance(&after)));
    }

    #[test]
    fn a_change_that_takes_wheels_off_breaks_the_vehicle() {
        assert!(lost_wheels(4, Some(0)));
        assert!(lost_wheels(4, Some(2)));
        assert!(!lost_wheels(4, Some(4)));
        assert!(!lost_wheels(0, Some(0)));
        assert!(!lost_wheels(4, None));
    }

    #[test]
    fn slow_parts_get_time_to_load() {
        assert!(LOAD_WAIT_MS >= 5000);
    }

    #[test]
    fn names_sort_naturally_and_case_blind() {
        let mut names = ["Stage 10", "stage 2", "Carbon Spoiler", "Stage 1", "ducktail"];
        names.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(names, ["Carbon Spoiler", "ducktail", "Stage 1", "stage 2", "Stage 10"]);
    }

    #[test]
    fn undo_goes_back_to_the_oldest_state_of_each_slot() {
        let mut garage = Garage::default();
        let car = ScriptHandle([7, 1]);
        garage.record(car, Change { label: "a".into(), appearance: None, before: alloc::vec![(1, alloc::vec![10])] });
        garage.record(car, Change { label: "b".into(), appearance: None, before: alloc::vec![(1, alloc::vec![11]), (2, alloc::vec![])] });
        garage.record(car, Change { label: "c".into(), appearance: None, before: alloc::vec![(2, alloc::vec![20])] });
        assert_eq!(garage.undo_target(car, 1), alloc::vec![(2, alloc::vec![20])]);
        let two = garage.undo_target(car, 2);
        assert!(two.contains(&(1, alloc::vec![11])) && two.contains(&(2, alloc::vec![])));
        let all = garage.undo_target(car, 3);
        assert!(all.contains(&(1, alloc::vec![10])) && all.contains(&(2, alloc::vec![])));
        garage.drop_steps(car, 2);
        assert_eq!(garage.steps(car).len(), 1);
    }

    #[test]
    fn redo_fits_undone_changes_again_until_a_new_change() {
        let mut garage = Garage::default();
        let car = ScriptHandle([7, 1]);
        for n in 0..70u32 {
            garage.record(car, Change { label: alloc::format!("Part {n}"), appearance: None, before: alloc::vec![(1, alloc::vec![n])] });
        }
        for n in (0..70u32).rev() {
            garage.undone(car, alloc::vec![(1, alloc::vec![n + 1])]);
        }
        assert_eq!((garage.steps(car).len(), garage.redo_count(car)), (0, 70));
        for n in 0..65u32 {
            assert_eq!(garage.redo_target(car), Some((alloc::vec![(1, alloc::vec![n + 1])], alloc::format!("Part {n}"))));
            garage.redone(car);
        }
        assert_eq!((garage.steps(car).len(), garage.redo_count(car)), (65, 5));
        garage.record(car, Change { label: "New".into(), appearance: None, before: alloc::vec![(2, alloc::vec![])] });
        assert_eq!(garage.redo_count(car), 0);
    }

    fn page(slot: u32, committed: u32, shown: Option<usize>) -> Preview {
        Preview {
            handle: ScriptHandle([7, 1]), slot, committed: alloc::vec![committed], appearance: None, whole_look: false, shown, wanted: 0, since: 0,
            moved: false, choose: None, failed: None,
        }
    }

    #[test]
    fn a_page_left_while_loading_is_put_back_and_keeps_what_it_kept() {
        let mut garage = Garage::default();
        garage.begin(page(1, 10, Some(2)));
        // Another slot opened before the first page's preview could be put back: it waits its turn.
        garage.begin(page(2, 20, None));
        assert!(garage.reverting());
        assert_eq!(garage.reverts[0].slot, 1);
        // The first slot again: the vehicle may still show the preview, but 10 is what was kept.
        garage.begin(page(1, 99, None));
        assert_eq!(garage.preview.as_ref().unwrap().committed, alloc::vec![10]);
        assert_eq!(garage.reverts.len(), 1);
        assert_eq!(garage.reverts[0].slot, 2);
    }
}
