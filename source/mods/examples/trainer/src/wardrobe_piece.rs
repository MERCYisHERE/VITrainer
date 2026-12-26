//! Native catalog-piece loading and current MetaPed appearance.
use alloc::{format, vec, vec::Vec};
use core::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use zrox::appearance::Item;
use zrox::{Game, Result, ScriptHandle};
use zrox::__private::rt::{command::Args, win32};

use crate::{looks, openvi_assets, reference_data, wardrobe};

type Stream = unsafe extern "C" fn(usize, u32, u32, u32, *mut u64, *mut u32) -> i32;
type Read = unsafe extern "C" fn(usize, *mut Component, u32) -> i32;

static WORN_FN: AtomicUsize = AtomicUsize::new(0);
static PIECE_FN: AtomicUsize = AtomicUsize::new(0);
static NATIVE_REVISION: AtomicU32 = AtomicU32::new(0);
/// Tracks non-readback face overlay items (such as Makeup, ModMee cat 36) that GTA VI visibly
/// applies via `PED_APPLY_OUTFIT_REQUEST` without echoing back in `OUTFIT_CAPTURE_PED`.
static APPLIED_OVERLAYS: zrox::host::Mutex<Option<(ScriptHandle, Vec<Item>)>> =
    zrox::host::Mutex::new(None);

pub fn is_non_readback_overlay(hash: u32) -> bool {
    crate::modmee_catalog::cat_for_item(hash, 0) == Some(36)
}

/// Synchronizes tracked non-readback overlay items for `target` to the overlays present in `items`.
pub fn sync_applied_overlays(target: ScriptHandle, items: &[Item]) {
    let overlays: Vec<Item> = items
        .iter()
        .copied()
        .filter(|i| is_non_readback_overlay(i.hash))
        .collect();
    let mut guard = APPLIED_OVERLAYS.lock();
    if overlays.is_empty() {
        if guard.as_ref().is_some_and(|(h, _)| *h == target) {
            *guard = None;
        }
    } else {
        *guard = Some((target, overlays));
    }
}

pub fn remove_applied_overlays(target: ScriptHandle, hashes: &[u32]) -> bool {
    let mut guard = APPLIED_OVERLAYS.lock();
    let Some((h, list)) = guard.as_mut() else { return false };
    if *h != target {
        return false;
    }
    let before = list.len();
    list.retain(|item| !hashes.contains(&item.hash));
    let removed = list.len() != before;
    if list.is_empty() {
        *guard = None;
    }
    removed
}

pub fn clear_applied_overlays() {
    *APPLIED_OVERLAYS.lock() = None;
}

pub fn native_revision() -> u32 {
    NATIVE_REVISION.load(Ordering::Acquire)
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Component {
    lo: u64,
    hi: u32,
    category: u32,
    item: u32,
    reserved: u32,
}

fn components(ped: usize) -> Option<Vec<Component>> {
    let mut addr = WORN_FN.load(Ordering::Relaxed);
    if addr == 0 {
        addr = unsafe { win32::resolve_proc("vise_core.dll", "vitrainer_core_wardrobe_worn") }
            .map_or(1, |p| p as usize);
        WORN_FN.store(addr, Ordering::Relaxed);
    }
    if addr <= 1 {
        return None;
    }
    let read: Read = unsafe { core::mem::transmute(addr) };
    let mut rows = vec![Component::default(); 512];
    let used = unsafe { read(ped, rows.as_mut_ptr(), rows.len() as u32) };
    if used < 0 || used as usize > rows.len() {
        return None;
    }
    rows.truncate(used as usize);
    Some(rows)
}

pub fn worn_with_base(ped: &zrox::Ped<'_>, mut items: Vec<Item>) -> Vec<Item> {
    if let Some(rows) = components(ped.address()) {
        for row in rows {
            let native = Item { hash: row.item, variant: openvi_assets::DEFAULT_VARIANT };
            if row.item != 0
                && (crate::modmee_catalog::find(row.item).is_some()
                    || reference_data::appearance(row.item).is_some())
                && !items.iter().any(|item| item.hash == native.hash) {
                items.push(native);
            }
        }
    }
    if let Ok(handle) = ped.handle() {
        if let Some((tracked, overlays)) = APPLIED_OVERLAYS.lock().as_ref() {
            if *tracked == handle {
                for &ov in overlays {
                    if !items.iter().any(|item| item.hash == ov.hash) {
                        items.push(ov);
                    }
                }
            }
        }
    }
    items
}

pub fn worn(g: &Game<'_>, ped: &zrox::Ped<'_>) -> Result<Vec<Item>> {
    Ok(worn_with_base(ped, ped.worn_items(g)?))
}

#[derive(Clone, Copy)]
struct Piece {
    stream: Stream,
    item: u32,
    lo: u64,
    hi: u32,
}

impl Piece {
    fn stream() -> Option<Stream> {
        let mut addr = PIECE_FN.load(Ordering::Relaxed);
        if addr == 0 {
            addr = unsafe { win32::resolve_proc("vise_core.dll", "vitrainer_core_wardrobe_piece") }
                .map_or(1, |p| p as usize);
            PIECE_FN.store(addr, Ordering::Relaxed);
        }
        (addr > 1).then(|| unsafe { core::mem::transmute(addr) })
    }

    fn call(&mut self, ped: usize, pack: u32, operation: u32) -> i32 {
        unsafe { (self.stream)(ped, self.item, pack, operation, &mut self.lo, &mut self.hi) }
    }

    fn loaded(mut self) -> bool {
        self.call(0, 0, 1) == 1
    }

    fn equip(self, ped: ScriptHandle) -> bool {
        zrox::__private::rt::character_swap::mark_trainer_request(self.lo);
        let mut args = Args::new();
        args.handle(ped).u64(self.lo).u32(self.hi).bool(true);
        let ok = zrox::core_plugin::call_native_hash(0x33E8_0177_B03D_A5B6, &args).is_some_and(|r| r.bool());
        if ok {
            NATIVE_REVISION.fetch_add(1, Ordering::AcqRel);
        }
        ok
    }
}

pub fn take_off(ped: ScriptHandle, item: u32) -> bool {
    let mut args = Args::new();
    args.handle(ped).u32(item);
    let ok = zrox::core_plugin::call_native_hash(0xD91A_A37E_72B9_1618, &args).is_some();
    if ok {
        NATIVE_REVISION.fetch_add(1, Ordering::AcqRel);
    }
    ok
}

struct Preview {
    target: ScriptHandle,
    slot: u32,
    before: Vec<Component>,
    changed: Vec<u32>,
}

static PREVIEW: zrox::host::Mutex<Option<Preview>> = zrox::host::Mutex::new(None);
static RESTORING: zrox::host::Mutex<Option<ScriptHandle>> = zrox::host::Mutex::new(None);

pub fn restoring(target: ScriptHandle) -> bool {
    *RESTORING.lock() == Some(target)
}

pub fn revert_if_different(g: &Game<'_>, target: ScriptHandle, slot: Option<u32>) -> bool {
    let different = PREVIEW.lock().as_ref().is_some_and(|p| p.target == target && Some(p.slot) != slot);
    different && revert_preview(g, target)
}
static GRILL_SMILE: zrox::host::Mutex<Option<(ScriptHandle, u32, u32, u64)>> = zrox::host::Mutex::new(None);

pub fn grill_smile(g: &Game<'_>, target: Option<ScriptHandle>) {
    let mut pending = GRILL_SMILE.lock();
    if pending.as_ref().map(|pose| pose.0) != target {
        if let Some((previous, dictionary, clip, _)) = pending.take() {
            if dictionary != 0 && clip != 0 && g.ped_from_handle(previous).is_some() {
                let mut args = Args::new();
                args.handle(previous).u32(dictionary).u32(clip).f32(-4.0);
                let _ = zrox::core_plugin::call_native_hash(0x2BF1_5FF5_6800_C95E, &args);
            }
        }
        if let Some(target) = target {
            *pending = Some((target, 0, 0, g.now_ms()));
        }
    }
    let Some((target, dictionary, clip, next)) = pending.as_mut() else { return };
    if g.now_ms() < *next || *next == u64::MAX {
        return;
    }
    *next = g.now_ms() + 350;
    if *dictionary == 0 {
        let mut known = false;
        for (name, animation) in [
            ("facials@gen_female@base", "mood_happy_1"),
            ("facials@gen_male@base", "mood_happy_1"),
            ("facials@gen_female@variations@happy", "mood_happy_1"),
            ("facials@gen_male@variations@happy", "mood_happy_1"),
        ] {
            let dict = zrox::hash::joaat(name);
            let mut args = Args::new();
            args.u32(dict);
            if !zrox::core_plugin::call_native_hash(0xF280_EAF2_AC80_BB34, &args).is_some_and(|r| r.bool()) {
                continue;
            }
            known = true;
            if g.preload_anim(dict) {
                *dictionary = dict;
                *clip = zrox::hash::joaat(animation);
                break;
            }
        }
        if !known {
            *next = u64::MAX;
            crate::say(g, "The game has no available smile animation for this preview");
        }
    }
    if *dictionary != 0 {
        let mut check = Args::new();
        check.handle(*target).u32(*dictionary).u32(*clip).i32(3);
        if !zrox::core_plugin::call_native_hash(0x593B_6EB7_211B_62A3, &check).is_some_and(|r| r.bool()) {
            let mut args = Args::new();
            args.handle(*target).u32(*clip).u32(*dictionary);
            let _ = zrox::core_plugin::call_native_hash(0x5363_FF12_1E19_A357, &args);
        }
    }
}

pub fn keep_preview(target: ScriptHandle) {
    let mut preview = PREVIEW.lock();
    if preview.as_ref().is_some_and(|p| p.target == target) {
        *preview = None;
    }
}

/// Restore the exact recorded keys for all categories a native preview touched.
pub fn revert_preview(g: &Game<'_>, target: ScriptHandle) -> bool {
    let preview = {
        let mut active = PREVIEW.lock();
        if active.as_ref().is_none_or(|preview| preview.target != target) {
            return false;
        }
        active.take().unwrap()
    };
    let Some(ped) = g.ped_from_handle(target) else { return true };
    let Some(current) = components(ped.address()) else { return false };
    let Some(stream) = Piece::stream() else { return false };
    let mut to_restore = Vec::new();
    for old in preview.before.iter().filter(|part| part.lo != 0 && preview.changed.contains(&part.category)) {
        if current.iter().any(|part| part.item == old.item && part.category == old.category) {
            continue;
        }
        let mut piece = Piece { stream, item: old.item, lo: old.lo, hi: old.hi };
        if piece.loaded() || piece.call(0, 0, 2) == 1 {
            to_restore.push(piece);
        }
    }
    let additions: Vec<_> = current.iter()
        .filter(|part| part.item != 0 && preview.changed.contains(&part.category)
            && !preview.before.iter().any(|old| old.item == part.item))
        .map(|part| part.item).collect();
    *RESTORING.lock() = Some(target);
    g.when(5_000, {
        let to_restore = to_restore.clone();
        move |g| g.ped_from_handle(target).is_none() || to_restore.iter().all(|piece| piece.loaded())
    }, move |g, ready| {
        let exists = g.ped_from_handle(target).is_some();
        let mut fitted = ready && exists;
        if fitted {
            for item in additions {
                let _ = take_off(target, item);
            }
            for piece in to_restore {
                fitted &= piece.equip(target);
            }
        }
        let mut current = RESTORING.lock();
        if *current == Some(target) {
            *current = None;
        }
        if exists && !fitted {
            crate::say(g, "The game couldn't restore part of the previous outfit");
        }
        Ok(())
    });
    true
}

// The native mask operation can replace a hairstyle as a side effect. Reapply only the
// exact saved native keys, once, while the same actor still wears this mask.
fn restore_mask_hair(
    g: &Game<'_>,
    target: ScriptHandle,
    mask: u32,
    before: &[Component],
    current: &[Component],
    state: &looks::EditState,
    status: looks::EditStatus,
) {
    let Some(ped) = g.ped_from_handle(target) else { return };
    let Ok(model) = ped.model() else { return };
    let Some(stream) = Piece::stream() else { return };
    let mut missing = Vec::new();
    for old in before {
        if old.lo == 0 || old.item == 0 || current.contains(old) {
            continue;
        }
        let item = Item { hash: old.item, variant: openvi_assets::DEFAULT_VARIANT };
        if wardrobe::part(g, model, item).0 != wardrobe::HAIR_STYLE_SLOT {
            continue;
        }
        let mut piece = Piece { stream, item: old.item, lo: old.lo, hi: old.hi };
        if piece.loaded() || piece.call(0, 0, 2) == 1 {
            missing.push(piece);
        }
    }
    if missing.is_empty() {
        return;
    }
    let state = state.clone();
    g.when(2_000, {
        let missing = missing.clone();
        move |g| g.ped_from_handle(target).is_none() || missing.iter().all(|piece| piece.loaded())
    }, move |g, ready| {
        if ready && state.get().try_on == status.try_on && g.player().is_ok_and(|ped| {
            ped.handle().ok() == Some(target) && ped.model().ok() == Some(model)
                && components(ped.address()).is_some_and(|parts| parts.iter().any(|part| part.item == mask))
        }) {
            for piece in missing {
                let _ = piece.equip(target);
            }
        }
        Ok(())
    });
}

pub fn try_wear(g: &Game<'_>, target: ScriptHandle, entry: &wardrobe::Entry, state: &looks::EditState) -> bool {
    if !matches!(entry.item.variant, 0 | openvi_assets::DEFAULT_VARIANT) {
        return false;
    }
    let Some(record) = reference_data::appearance(entry.item.hash) else { return false };
    zrox::bbc_mods::allow_content_tag(entry.item.hash, openvi_assets::DEFAULT_VARIANT);
    let Some(me) = g.ped_from_handle(target) else { return false };
    let Some(before) = components(me.address()) else { return false };
    let Some(stream) = Piece::stream() else { return false };
    let mut piece = Piece { stream, item: entry.item.hash, lo: 0, hi: 0 };
    if piece.call(me.address(), record.pack, 0) != 1 || (!piece.loaded() && piece.call(0, 0, 2) != 1) {
        return false;
    }
    let label = entry.label.clone();
    let slot = entry.slot;
    let facial_hair = entry.is_facial_hair();
    let mask = entry.label.to_ascii_lowercase().contains("mask")
        || record.section.to_ascii_lowercase().contains("mask");
    let state = state.clone();
    let status = state.get();
    let wanted = move |g: &Game<'_>, state: &looks::EditState| {
        g.player().ok().and_then(|ped| ped.handle().ok()) == Some(target)
            && (!status.quiet || state.get().try_on == status.try_on)
    };
    let next_request = core::cell::Cell::new(g.now_ms().saturating_add(1000));
    g.when(6_000, {
        let state = state.clone();
        move |g| {
            if !wanted(g, &state) || piece.loaded() {
                return true;
            }
            if g.now_ms() >= next_request.get() {
                next_request.set(g.now_ms().saturating_add(1000));
                let mut request = piece;
                let _ = request.call(0, 0, 2);
            }
            false
        }
    }, move |g, ready| {
        if !ready || !wanted(g, &state) || !piece.loaded() {
            looks::finish(g, &state, &format!("Couldn't finish loading {label}"));
            return Ok(());
        }
        if status.quiet {
            PREVIEW.lock().get_or_insert_with(|| Preview { target, slot, before: before.clone(), changed: Vec::new() });
        }
        if facial_hair {
            let mut removed = Vec::new();
            for old in before.iter().filter(|part| matches!(part.category, 0x44D2_709F | 0x85DC_8364 | 0xB84D_B493)) {
                if old.item == 0 || old.item == piece.item || removed.contains(&old.item) {
                    continue;
                }
                if take_off(target, old.item) {
                    removed.push(old.item);
                    if let Some(preview) = PREVIEW.lock().as_mut().filter(|p| p.target == target) {
                        for part in before.iter().filter(|part| part.item == old.item) {
                            if !preview.changed.contains(&part.category) {
                                preview.changed.push(part.category);
                            }
                        }
                    }
                }
            }
            if !removed.is_empty() {
                let until = g.now_ms() + 45;
                let state = state.clone();
                g.when(125, move |g| g.now_ms() >= until, move |g, _| {
                    if wanted(g, &state) {
                        confirm_piece(g, piece, target, label, before, mask, status, state);
                    } else {
                        revert_preview(g, target);
                        looks::finish(g, &state, "");
                    }
                    Ok(())
                });
                return Ok(());
            }
        }
        confirm_piece(g, piece, target, label, before, mask, status, state);
        Ok(())
    });
    true
}

fn confirm_piece(
    g: &Game<'_>,
    piece: Piece,
    target: ScriptHandle,
    label: alloc::string::String,
    before: Vec<Component>,
    mask: bool,
    status: looks::EditStatus,
    state: looks::EditState,
) {
        let wanted = move |g: &Game<'_>, state: &looks::EditState| {
            g.player().ok().and_then(|ped| ped.handle().ok()) == Some(target)
                && (!status.quiet || state.get().try_on == status.try_on)
        };
        if !piece.equip(target) {
            let current = wanted(g, &state);
            if current {
                revert_preview(g, target);
            }
            looks::finish(g, &state, &if current { format!("Couldn't wear {label}") } else { alloc::string::String::new() });
            return;
        }
        let read = move |g: &Game<'_>| g.ped_from_handle(target).and_then(|ped| components(ped.address()));
        g.when(1_800, move |g| g.ped_from_handle(target).is_none()
            || read(g).is_some_and(|parts| parts.iter().any(|part| part.item == piece.item)), move |g, visible| {
            if let Some(parts) = visible.then(|| read(g)).flatten() {
                let categories: Vec<_> = parts.iter().filter(|p| p.item == piece.item).map(|p| p.category).collect();
                if !categories.is_empty() && status.quiet {
                    if let Some(preview) = PREVIEW.lock().as_mut().filter(|p| p.target == target) {
                        for &category in &categories {
                            if !preview.changed.contains(&category) {
                                preview.changed.push(category);
                            }
                        }
                    }
                }
                if !categories.is_empty() && wanted(g, &state) {
                    for old in &before {
                        if old.item != 0 && old.item != piece.item && categories.contains(&old.category)
                            && !wardrobe::core_slot(old.category, "") {
                            let _ = take_off(target, old.item);
                        }
                    }
                    if mask {
                        restore_mask_hair(g, target, piece.item, &before, &parts, &state, status);
                    }
                    looks::finish(g, &state, &format!("Equipped {label}"));
                    return Ok(());
                }
            }
            if !before.iter().any(|part| part.item == piece.item) && g.ped_from_handle(target).is_some() {
                let _ = take_off(target, piece.item);
            }
            revert_preview(g, target);
            looks::finish(g, &state, &format!("Couldn't wear {label}"));
            Ok(())
        });
}

/// Streams and equips native catalog pieces (e.g. unbought hairstyles or cosmetics) that
/// `OUTFIT_ADD_ITEM` could not add during a saved-outfit restore, then calls `done`.
pub fn equip_native_items(
    g: &Game<'_>,
    target: ScriptHandle,
    items: Vec<Item>,
    done: alloc::boxed::Box<dyn FnOnce(&Game<'_>)>,
) {
    let Some(me) = g.ped_from_handle(target) else {
        done(g);
        return;
    };
    let Some(stream) = Piece::stream() else {
        done(g);
        return;
    };
    let mut pieces = Vec::new();
    for item in items {
        let pack = reference_data::appearance(item.hash).map_or(0, |record| record.pack);
        zrox::bbc_mods::allow_content_tag(item.hash, item.variant);
        zrox::bbc_mods::allow_content_tag(item.hash, openvi_assets::DEFAULT_VARIANT);
        let mut piece = Piece { stream, item: item.hash, lo: 0, hi: 0 };
        if piece.call(me.address(), pack, 0) == 1 && (piece.loaded() || piece.call(0, 0, 2) == 1) {
            pieces.push(piece);
        }
    }
    if pieces.is_empty() {
        done(g);
        return;
    }
    let mut pending = Vec::new();
    for piece in pieces {
        if piece.loaded() {
            let _ = piece.equip(target);
        } else {
            pending.push((piece, false));
        }
    }
    if pending.is_empty() {
        done(g);
        return;
    }
    let pending = alloc::rc::Rc::new(core::cell::RefCell::new(pending));
    let check_pending = pending.clone();
    let next_request = core::cell::Cell::new(g.now_ms().saturating_add(350));
    g.when(
        1_500,
        move |g| {
            if g.ped_from_handle(target).is_none() {
                return true;
            }
            let mut list = check_pending.borrow_mut();
            let mut all_done = true;
            for (piece, equipped) in list.iter_mut() {
                if !*equipped {
                    if piece.loaded() {
                        let _ = piece.equip(target);
                        *equipped = true;
                    } else {
                        all_done = false;
                    }
                }
            }
            if all_done {
                return true;
            }
            if g.now_ms() >= next_request.get() {
                next_request.set(g.now_ms().saturating_add(350));
                for (piece, equipped) in list.iter_mut() {
                    if !*equipped && !piece.loaded() {
                        let _ = piece.call(0, 0, 2);
                    }
                }
            }
            false
        },
        move |g, _| {
            if g.ped_from_handle(target).is_some() {
                for (piece, equipped) in pending.borrow_mut().iter_mut() {
                    if !*equipped && piece.loaded() {
                        let _ = piece.equip(target);
                        *equipped = true;
                    }
                }
            }
            done(g);
            Ok(())
        },
    );
}
