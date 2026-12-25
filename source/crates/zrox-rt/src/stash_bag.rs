//! Duffel / Stash Bag customization runtime for GTA VI (Xbox 1.0.2.1 build 1794606036).
//!
//! GTA VI's stash / loot duffel bags (worn when picking up drugs, jewelry, marked bills, cash,
//! etc.) are carriable kit objects (`CObjectKitComponent`) rather than regular ped clothing items:
//!
//! * `PED::_SET_PRESET_OUTFIT_FOR_PED` (`0x047A20AA90AD25A6`, RVA `0x04BDB2C0`) writes the chosen
//!   kit item hash into `[CPedCarriableComponent + 0x314]` after verifying it in the live Kit
//!   Catalog (`LookupKitCatalog`, RVA `0x014739B0`). Passing `0` resets to the character's usual
//!   default bag.
//! * `OBJECT::_CREATE_KIT_OBJECT_ASYNC` (`0x38DF8677F06E106C`, RVA `0x03E838F0`) spawns a kit
//!   object asynchronously; its completion is tracked via the game's async-task TLS pool using
//!   `0x0381A110` (retain) and `0x0205D410` (release).
//! * `TASK::_REQUEST_CARRIABLE_CONFIG` / `_HAS_REQUESTED_CARRIABLE_CONFIG_LOADED` /
//!   `TASK::TASK_CARRIABLE` attach the spawned bag to the ped's shoulder/back attach point
//!   (`0xF381087C` / `0x831E3BE5`).
//!
//! This module drives both:
//! 1. **Temporary Live Preview** when browsing `Character Customization > Clothes > Bags` (only
//!    while the player isn't carrying a real loot bag; cleanly detached & deleted on exit).
//! 2. **Live Carried-Bag Swap** when the player selects a new duffel bag while already carrying
//!    one, transferring all inventory items and leftover loot cash before detaching the old bag.

use alloc::vec::Vec;
use core::mem::size_of;

use crate::command::{invoke, Args, Handle};
use crate::engine::{self, plausible};
use crate::link::game_addr;
use crate::math::Vec3;
use crate::sys::{self, Mutex};
use zrox_layout::game as g;

// --- Verified GTA VI 1.0.2.1 (build 1794606036) RVAs -------------------------------------------

const RVA_SET_PRESET_OUTFIT_FOR_PED: u32 = 0x04BD_B2C0; // 0x047A20AA90AD25A6
const RVA_GET_FIRST_ENTITY_CARRYING: u32 = 0x04BC_AD20; // 0xB0D3D66927F932D5
const RVA_DOES_ENTITY_EXIST: u32 = 0x03C0_7510; // 0xD1F0E9882BD42914
const RVA_IS_ENTITY_AN_OBJECT: u32 = 0x03C0_D940; // 0x5C8A0210F5D85AB9
const RVA_GET_ENTITY_MODEL: u32 = 0x03C0_A460; // 0x6DEF2C9A2589560C
const RVA_GET_OBJECT_ITEM_TYPE_HASH: u32 = 0x04C1_38E0; // 0x24F3F576C9731D15
const RVA_GET_ENTITY_COORDS: u32 = 0x03C0_9D00; // 0x6C660BB25792A0F9
const RVA_CREATE_KIT_OBJECT_ASYNC: u32 = 0x03E8_38F0; // 0x38DF8677F06E106C
const RVA_SET_ENTITY_VISIBLE: u32 = 0x03C1_4F80; // 0x37B27ED0E86B4B03
const RVA_SET_ENTITY_COLLISION: u32 = 0x03C1_34D0; // 0xF6BAC47309907DF6
const RVA_REQUEST_CARRIABLE_CONFIG: u32 = 0x044C_22E0; // 0xB91E61D3008BA4FC
const RVA_HAS_CARRIABLE_CONFIG_LOADED: u32 = 0x044B_F900; // 0x7B5833A6470AD5C0
const RVA_TASK_CARRIABLE: u32 = 0x044C_45B0; // 0x0CA3380A0F4B08A6
const RVA_DETACH_CARRIABLE_ENTITY: u32 = 0x04BC_9330; // 0x7E308D8712FF28D0
const RVA_DELETE_ENTITY: u32 = 0x03C0_6FF0; // 0x42E65B68B32C7387
const RVA_INV_GET_ID_FROM_OBJECT: u32 = 0x03E8_A270; // 0x406BB357E4B54984
const RVA_GET_LEFTOVER_LOOT_CASH: u32 = 0x03E8_66B0; // 0xFAEE8DE190FD4A1A
const RVA_SET_LOOT_CASH: u32 = 0x03E9_0AC0; // 0xBBBABB267446647A

const RVA_LOOKUP_KIT_CATALOG: u32 = 0x0147_39B0;
const RVA_SCRIPT_TYPE_TABLE_FN: u32 = 0x003D_D2E0;
const RVA_ASYNC_TASK_RETAIN: u32 = 0x0381_A110;
const RVA_ASYNC_TASK_RELEASE: u32 = 0x0205_D410;

/// Carriable config hash for stash/duffel bags.
const CARRIABLE_CONFIG_STASH_BAG: u32 = 0xF381_087C;
/// Shoulder/back carriable attach point hash.
const ATTACH_POINT_STASH_BAG: u32 = 0x831E_3BE5;
/// Async object-creation task type signature inside the script runtime TLS table.
const TASK_TYPE_SIGNATURE: u64 = 0x5A67_CA80_1EB4_3EC7;

/// Known 64-bit model hashes for carried stash/duffel bag objects.
pub const STASH_BAG_MODELS: [u64; 2] = [0xCC8B_2EC5_037E_818D, 0x419A_2B6C_5F4C_EA18];

/// One curated duffel/stash bag variation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CuratedBag {
    /// 1-based style index (1..=19).
    pub index: u8,
    /// Primary kit catalog hash.
    pub primary: u32,
    /// Optional fallback clothing item ID (used if `primary` fails on a character/context).
    pub fallback: u32,
}

/// All 19 verified GTA VI stash/duffel bag styles (matching `Too Much Baggage` / game catalog).
pub const CURATED_BAGS: [CuratedBag; 19] = [
    CuratedBag { index: 1, primary: 0x8BCE_06CA, fallback: 0 },
    CuratedBag { index: 2, primary: 0x8946_555A, fallback: 0 },
    CuratedBag { index: 3, primary: 0xF8B7_3437, fallback: 0 },
    CuratedBag { index: 4, primary: 0xDDDB_48F9, fallback: 0 },
    CuratedBag { index: 5, primary: 0x8C3D_09AD, fallback: 0 },
    CuratedBag { index: 6, primary: 0x5817_D454, fallback: 0 },
    CuratedBag { index: 7, primary: 0xF5E3_E4FC, fallback: 0 },
    CuratedBag { index: 8, primary: 0x4981_7119, fallback: 0 },
    CuratedBag { index: 9, primary: 0x294A_E535, fallback: 0 },
    CuratedBag { index: 10, primary: 0x5F21_9A86, fallback: 0 },
    CuratedBag { index: 11, primary: 0x294B_A8A9, fallback: 0 },
    CuratedBag { index: 12, primary: 0xA491_D273, fallback: 0 },
    CuratedBag { index: 13, primary: 0x2546_66F5, fallback: 0 },
    CuratedBag { index: 14, primary: 0xFAA7_9A62, fallback: 0 },
    CuratedBag { index: 15, primary: 0x6500_02FE, fallback: 0 },
    CuratedBag { index: 16, primary: 0xE53D_DF16, fallback: 0 },
    CuratedBag { index: 17, primary: 0x6477_26A8, fallback: 0x4EC9_9ED3 },
    CuratedBag { index: 18, primary: 0x91B8_F5D0, fallback: 0x16C7_1334 },
    CuratedBag { index: 19, primary: 0x8B03_C78E, fallback: 0 },
];

/// Returns the fallback clothing item ID for a curated bag hash, if any.
pub const fn fallback_for(hash: u32) -> u32 {
    match hash {
        0x6477_26A8 => 0x4EC9_9ED3,
        0x91B8_F5D0 => 0x16C7_1334,
        _ => 0,
    }
}

/// Checks whether `actual` matches either `primary` or its optional `fallback`.
pub const fn hash_matches(actual: u32, primary: u32, fallback: u32) -> bool {
    actual != 0 && (actual == primary || (fallback != 0 && actual == fallback))
}

/// Current status of a live carried-bag swap, for trainer notifications.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwapStatus {
    Idle,
    InProgress,
    Succeeded(u32),
    Failed,
}

// --- Safe memory & TLS helpers -----------------------------------------------------------------

#[inline]
fn game_linked() -> bool {
    game_addr(0) != 0
}

#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
#[inline]
unsafe fn safe_read<T: Copy>(addr: usize) -> Option<T> {
    if addr < 0x1_0000 {
        return None;
    }
    let end = addr.checked_add(size_of::<T>())?;
    let region = sys::query(addr)?;
    if !region.readable() || end > region.base.saturating_add(region.size) {
        return None;
    }
    Some(core::ptr::read_unaligned(addr as *const T))
}

#[cfg(not(all(target_os = "windows", target_arch = "x86_64")))]
#[inline]
unsafe fn safe_read<T: Copy>(_addr: usize) -> Option<T> {
    None
}

#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
#[inline]
unsafe fn read_tls_array() -> usize {
    let ptr: usize;
    core::arch::asm!(
        "mov {}, gs:[0x58]",
        out(reg) ptr,
        options(nostack, readonly, preserves_flags)
    );
    ptr
}

#[cfg(not(all(target_os = "windows", target_arch = "x86_64")))]
#[inline]
unsafe fn read_tls_array() -> usize {
    0
}

// --- Low-level native & engine calls -----------------------------------------------------------

/// Queries the live Kit Catalog (`LookupKitCatalog`, RVA `0x014739B0`).
/// Returns `true` if `hash` is a registered kit entry in this running game.
pub fn kit_catalog_contains(hash: u32) -> bool {
    if hash == 0 || !game_linked() {
        return false;
    }
    unsafe {
        let f: extern "C" fn(u32) -> usize = core::mem::transmute(game_addr(RVA_LOOKUP_KIT_CATALOG));
        f(hash) != 0
    }
}

/// Sets the ped's default stash/duffel bag appearance (`[CPedCarriableComponent + 0x314]`).
/// Passing `0` resets the ped to its usual default bag.
pub fn set_ped_style(ped: Handle, kit_hash: u32) -> bool {
    if ped.is_none() || !game_linked() {
        return false;
    }
    let mut args = Args::new();
    args.handle(ped).u32(kit_hash);
    unsafe { invoke(game_addr(RVA_SET_PRESET_OUTFIT_FOR_PED), &args, 1) }.bool()
}

/// Sets the ped's default stash/duffel bag appearance, trying `fallback_hash` if `primary_hash`
/// is rejected by the game's Kit Catalog.
pub fn set_ped_style_with_fallback(ped: Handle, primary_hash: u32, fallback_hash: u32) -> bool {
    if set_ped_style(ped, primary_hash) {
        return true;
    }
    fallback_hash != 0 && set_ped_style(ped, fallback_hash)
}

/// Returns the first entity the ped is carrying (`Handle::NONE` if none).
pub fn carried_entity(ped: Handle) -> Handle {
    if ped.is_none() || !game_linked() {
        return Handle::NONE;
    }
    let mut args = Args::new();
    args.handle(ped);
    unsafe { invoke(game_addr(RVA_GET_FIRST_ENTITY_CARRYING), &args, 2) }.handle()
}

/// Returns `true` if `entity` exists in the game world.
pub fn entity_exists(entity: Handle) -> bool {
    if entity.is_none() || !game_linked() {
        return false;
    }
    let mut args = Args::new();
    args.handle(entity);
    unsafe { invoke(game_addr(RVA_DOES_ENTITY_EXIST), &args, 1) }.bool()
}

/// Returns `true` if `entity` is an existing stash/duffel bag object.
pub fn is_stash_bag_object(entity: Handle) -> bool {
    if !entity_exists(entity) {
        return false;
    }
    let mut args = Args::new();
    args.handle(entity);
    if !unsafe { invoke(game_addr(RVA_IS_ENTITY_AN_OBJECT), &args, 1) }.bool() {
        return false;
    }
    let model = unsafe { invoke(game_addr(RVA_GET_ENTITY_MODEL), &args, 1) }.u64();
    STASH_BAG_MODELS.contains(&model)
}

/// Returns `[CObjectKitComponent + 0x10]` for a kit object (`0` if unavailable).
/// Note: this native takes a single pointer slot (`*const Handle`).
pub fn object_item_type_hash(entity: Handle) -> u32 {
    if entity.is_none() || !game_linked() {
        return 0;
    }
    let copy = entity;
    let mut args = Args::new();
    args.ptr(&copy.0);
    unsafe { invoke(game_addr(RVA_GET_OBJECT_ITEM_TYPE_HASH), &args, 1) }.u32()
}

/// If `ped` is currently carrying a stash/duffel bag object, returns `Some((bag_handle, item_hash))`.
/// Excludes any temporary preview bag currently managed by this module.
pub fn carried_real_bag(ped: Handle) -> Option<(Handle, u32)> {
    let preview_handle = STATE.lock().preview.bag;
    let carried = carried_entity(ped);
    if carried.is_none() || carried == preview_handle || !is_stash_bag_object(carried) {
        return None;
    }
    Some((carried, object_item_type_hash(carried)))
}

fn ped_can_carry_preview(ped: Handle) -> bool {
    let carried = carried_entity(ped);
    carried.is_none() || !entity_exists(carried)
}

fn entity_coords(entity: Handle) -> Vec3 {
    let mut args = Args::new();
    args.handle(entity).u32(1);
    unsafe { invoke(game_addr(RVA_GET_ENTITY_COORDS), &args, 2) }.vec3()
}

fn set_entity_visible(entity: Handle, visible: bool) {
    if entity.is_none() || !game_linked() {
        return;
    }
    let mut args = Args::new();
    args.handle(entity).bool(visible);
    unsafe { invoke(game_addr(RVA_SET_ENTITY_VISIBLE), &args, 0) };
}

fn set_entity_collision(entity: Handle, toggle: bool, keep_physics: bool) {
    if entity.is_none() || !game_linked() {
        return;
    }
    let mut args = Args::new();
    args.handle(entity).bool(toggle).bool(keep_physics).bool(false);
    unsafe { invoke(game_addr(RVA_SET_ENTITY_COLLISION), &args, 0) };
}

fn request_carriable_config(entity: Handle) {
    if entity.is_none() || !game_linked() {
        return;
    }
    let mut args = Args::new();
    args.u32(CARRIABLE_CONFIG_STASH_BAG).handle(entity);
    unsafe { invoke(game_addr(RVA_REQUEST_CARRIABLE_CONFIG), &args, 0) };
}

fn has_carriable_config_loaded(entity: Handle) -> bool {
    if entity.is_none() || !game_linked() {
        return false;
    }
    let mut args = Args::new();
    args.u32(CARRIABLE_CONFIG_STASH_BAG).handle(entity);
    unsafe { invoke(game_addr(RVA_HAS_CARRIABLE_CONFIG_LOADED), &args, 1) }.bool()
}

fn task_carriable(bag: Handle, ped: Handle) {
    if bag.is_none() || ped.is_none() || !game_linked() {
        return;
    }
    let mut args = Args::new();
    args.handle(bag)
        .u32(CARRIABLE_CONFIG_STASH_BAG)
        .handle(ped)
        .u32(ATTACH_POINT_STASH_BAG)
        .u32(0);
    unsafe { invoke(game_addr(RVA_TASK_CARRIABLE), &args, 0) };
}

fn detach_and_delete(entity: Handle, detach: bool) {
    if entity.is_none() || !entity_exists(entity) {
        return;
    }
    if detach {
        let mut args = Args::new();
        args.handle(entity).u32(0).u32(0);
        unsafe { invoke(game_addr(RVA_DETACH_CARRIABLE_ENTITY), &args, 0) };
    }
    if entity_exists(entity) {
        let mut copy = entity;
        let mut args = Args::new();
        args.ptr(&mut copy.0 as *mut [u64; 2]);
        unsafe { invoke(game_addr(RVA_DELETE_ENTITY), &args, 0) };
    }
}

fn get_inventory_id_from_object(entity: Handle) -> i32 {
    if entity.is_none() || !game_linked() {
        return -1;
    }
    let mut args = Args::new();
    args.handle(entity);
    unsafe { invoke(game_addr(RVA_INV_GET_ID_FROM_OBJECT), &args, 1) }.i32()
}

fn get_leftover_loot_cash(entity: Handle) -> i32 {
    if entity.is_none() || !game_linked() {
        return 0;
    }
    let mut args = Args::new();
    args.handle(entity);
    unsafe { invoke(game_addr(RVA_GET_LEFTOVER_LOOT_CASH), &args, 1) }.i32()
}

fn set_loot_cash(entity: Handle, amount: i32) -> bool {
    if entity.is_none() || !game_linked() {
        return false;
    }
    let mut args = Args::new();
    args.handle(entity).i32(amount);
    unsafe { invoke(game_addr(RVA_SET_LOOT_CASH), &args, 1) }.bool()
}

/// Transfers leftover loot cash and every stored item stack from `old_bag` into `new_bag`.
fn transfer_bag_contents(old_bag: Handle, new_bag: Handle) -> (usize, i32) {
    let mut moved_items = 0usize;
    let cash = get_leftover_loot_cash(old_bag);
    if cash > 0 {
        let _ = set_loot_cash(new_bag, cash);
    }
    let old_inv_id = get_inventory_id_from_object(old_bag);
    let new_inv_id = get_inventory_id_from_object(new_bag);
    if old_inv_id >= 0 && new_inv_id >= 0 {
        let old_inv = engine::inventory_by_id(old_inv_id as u32);
        let new_inv = engine::inventory_by_id(new_inv_id as u32);
        if plausible(old_inv) && plausible(new_inv) && old_inv != new_inv {
            unsafe {
                let old_rows = engine::inventory_rows(old_inv);
                let new_rows = engine::inventory_rows(new_inv);
                // Aggregate non-root leaf items from old_bag that aren't already default structural
                // container rows inside new_bag.
                let mut stacks: Vec<(u32, i64)> = Vec::new();
                for r in &old_rows {
                    if r.parent.is_none() || r.item == 0 || r.count <= 0 {
                        continue;
                    }
                    // Skip structural child containers that already exist in a fresh bag.
                    if new_rows.iter().any(|nr| nr.item == r.item && nr.slot == r.slot && nr.parent.is_some()) {
                        continue;
                    }
                    if let Some((_, total)) = stacks.iter_mut().find(|(h, _)| *h == r.item) {
                        *total = total.saturating_add(r.count);
                    } else {
                        stacks.push((r.item, r.count));
                    }
                }
                for (item_hash, count) in stacks {
                    let places = engine::place_items(new_inv, item_hash, count, 0);
                    if !places.is_empty() && engine::add_items_at(new_inv, item_hash, &places, g::ITEM_ADD_REASON) {
                        moved_items += 1;
                    }
                }
            }
        }
    }
    (moved_items, cash)
}

// --- Async kit-object creation & TLS polling ---------------------------------------------------

struct AsyncTaskCache {
    table_holder: usize,
    type_handle: u32,
}

/// Resolves and caches the script runtime's `(tls_slot, type_handle)` for `_CREATE_KIT_OBJECT_ASYNC`.
fn resolve_task_type(cache: &mut Option<AsyncTaskCache>) -> Option<(u32, u32)> {
    if !game_linked() {
        return None;
    }
    let expected_fn = game_addr(RVA_SCRIPT_TYPE_TABLE_FN);
    unsafe {
        let tls_array = read_tls_array();
        if tls_array < 0x1_0000 {
            return None;
        }
        for slot in 0u32..0x80 {
            let Some(tls_block) = safe_read::<usize>(tls_array + (slot as usize) * 8) else { continue };
            if tls_block < 0x1_0000 {
                continue;
            }
            let Some(obj) = safe_read::<usize>(tls_block + 0x1478) else { continue };
            if obj < 0x1_0000 {
                continue;
            }
            let Some(vtable) = safe_read::<usize>(obj) else { continue };
            if vtable < 0x1_0000 {
                continue;
            }
            let Some(vfn) = safe_read::<usize>(vtable + 0x20) else { continue };
            if vfn != expected_fn {
                continue;
            }
            let f: extern "C" fn(usize) -> usize = core::mem::transmute(expected_fn);
            let holder = f(obj);
            if holder < 0x1_0000 {
                continue;
            }
            if let Some(c) = cache.as_ref() {
                if c.table_holder == holder && c.type_handle != 0 {
                    return Some((slot, c.type_handle));
                }
            }
            let bucket_count = safe_read::<u32>(holder + 0x144).unwrap_or(0);
            let buckets_ptr = safe_read::<usize>(holder + 0x148).unwrap_or(0);
            if bucket_count == 0 || bucket_count > 0x80 || buckets_ptr < 0x1_0000 {
                continue;
            }
            for bi in 0..bucket_count as usize {
                let baddr = buckets_ptr + bi * 0x18;
                let Some(bucket_obj) = safe_read::<usize>(baddr) else { continue };
                let Some(start_id) = safe_read::<u32>(baddr + 0x10) else { continue };
                let Some(end_id) = safe_read::<u32>(baddr + 0x14) else { continue };
                let count = end_id.wrapping_sub(start_id);
                if count == 0 || count > 1_000_000 || bucket_obj < 0x1_0000 {
                    continue;
                }
                let Some(entries) = safe_read::<usize>(bucket_obj + 0x30) else { continue };
                if entries < 0x1_0000 {
                    continue;
                }
                for k in 0..count {
                    let entry_sig = safe_read::<u64>(entries + (k as usize) * 0x88 + 0x10);
                    if entry_sig == Some(TASK_TYPE_SIGNATURE) {
                        let type_handle = start_id.wrapping_add(k);
                        if type_handle != 0 {
                            *cache = Some(AsyncTaskCache {
                                table_holder: holder,
                                type_handle,
                            });
                            return Some((slot, type_handle));
                        }
                    }
                }
            }
        }
    }
    None
}

struct AsyncSpawnSlot {
    task_ref: [u64; 4],
    tls_slot: u32,
    abandoned: bool,
    started_ms: u64,
}

impl AsyncSpawnSlot {
    const fn empty() -> Self {
        Self {
            task_ref: [0; 4],
            tls_slot: 0,
            abandoned: false,
            started_ms: 0,
        }
    }

    fn active(&self) -> bool {
        (self.task_ref[0] as u32) != 0
    }

    fn start(&mut self, cache: &mut Option<AsyncTaskCache>, item_hash: u32, coords: Vec3, now: u64) -> bool {
        if self.active() || item_hash == 0 || !game_linked() {
            return false;
        }
        let Some((tls_slot, type_handle)) = resolve_task_type(cache) else {
            return false;
        };
        let mut args = Args::new();
        args.u32(item_hash)
            .vec3(coords)
            .u64(0)
            .u64(0)
            .u32(1)
            .u64(0)
            .u32(type_handle);
        let raw_ptr = unsafe { invoke(game_addr(RVA_CREATE_KIT_OBJECT_ASYNC), &args, 1) }.u64() as usize;
        if raw_ptr < 0x1_0000 {
            return false;
        }
        let first_qword = unsafe { safe_read::<u64>(raw_ptr) }.unwrap_or(0);
        if first_qword == 0 {
            return false;
        }
        self.task_ref = [0; 4];
        unsafe {
            let retain: extern "C" fn(*mut [u64; 4], usize) = core::mem::transmute(game_addr(RVA_ASYNC_TASK_RETAIN));
            retain(&mut self.task_ref, raw_ptr);
        }
        if (self.task_ref[0] as u32) == 0 {
            self.task_ref = [0; 4];
            return false;
        }
        self.tls_slot = tls_slot;
        self.abandoned = false;
        self.started_ms = now;
        true
    }

    /// Polls the in-flight async spawn. Returns `Some(handle)` once finished (`Handle::NONE` on error).
    fn poll(&mut self, now: u64) -> Option<Handle> {
        if !self.active() || !game_linked() {
            return None;
        }
        unsafe {
            let tls_array = read_tls_array();
            let tls_block = safe_read::<usize>(tls_array + (self.tls_slot as usize) * 8)?;
            let mgr = safe_read::<usize>(tls_block + 0x1470)?;
            let table_base = safe_read::<usize>(mgr + 0x1610)?;
            let stride = safe_read::<u32>(mgr + 0x161c)?;
            if table_base < 0x1_0000 || stride == 0 {
                return None;
            }
            let idx = ((self.task_ref[0] as u32) >> 4) & 0x00FF_FFFF;
            let raw_slot = safe_read::<u64>(table_base + (idx as usize) * (stride as usize))?;
            let task_ptr = (raw_slot & 0x00FF_FFFF_FFFF_FFFF) as usize;
            if task_ptr < 0x1_0000 {
                return None;
            }
            let state = safe_read::<u8>(task_ptr + 0x12)?;
            if state != 5 {
                if !self.abandoned && now.saturating_sub(self.started_ms) > 10_000 {
                    self.abandoned = true;
                }
                return None;
            }
            let err_qword = safe_read::<u64>(task_ptr + 0x20).unwrap_or(1);
            let handle = if err_qword == 0 {
                let lo = safe_read::<u64>(task_ptr + 0x28).unwrap_or(0);
                let hi = safe_read::<u64>(task_ptr + 0x30).unwrap_or(0);
                Handle([lo, hi])
            } else {
                Handle::NONE
            };
            let release: extern "C" fn(*mut [u64; 4], usize) = core::mem::transmute(game_addr(RVA_ASYNC_TASK_RELEASE));
            release(&mut self.task_ref, 0);
            self.task_ref = [0; 4];
            if self.abandoned {
                self.abandoned = false;
                if !handle.is_none() {
                    detach_and_delete(handle, false);
                }
                return None;
            }
            Some(handle)
        }
    }

    fn abandon(&mut self) {
        if self.active() {
            self.abandoned = true;
        }
    }
}

// --- Preview & Live Swap State Machines --------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum PreviewPhase {
    Idle,
    Debounce,
    Spawning,
    WaitingCarryConfig,
    WaitingAttach,
    Active,
    Failed,
}

struct PreviewMachine {
    phase: PreviewPhase,
    ped: Handle,
    primary_hash: u32,
    fallback_hash: u32,
    using_fallback: bool,
    bag: Handle,
    since_ms: u64,
}

impl PreviewMachine {
    const fn new() -> Self {
        Self {
            phase: PreviewPhase::Idle,
            ped: Handle::NONE,
            primary_hash: 0,
            fallback_hash: 0,
            using_fallback: false,
            bag: Handle::NONE,
            since_ms: 0,
        }
    }

    fn active_hash(&self) -> u32 {
        if self.using_fallback && self.fallback_hash != 0 {
            self.fallback_hash
        } else {
            self.primary_hash
        }
    }

    fn clear_bag(&mut self, spawn: &mut AsyncSpawnSlot) {
        if self.phase == PreviewPhase::Spawning {
            spawn.abandon();
        }
        if !self.bag.is_none() {
            let detach = matches!(self.phase, PreviewPhase::WaitingAttach | PreviewPhase::Active);
            detach_and_delete(self.bag, detach);
            self.bag = Handle::NONE;
        }
        self.phase = PreviewPhase::Idle;
        self.ped = Handle::NONE;
        self.primary_hash = 0;
        self.fallback_hash = 0;
        self.using_fallback = false;
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SwapPhase {
    Idle,
    Spawning,
    WaitingCarryConfig,
    WaitingSlotFree,
    WaitingAttach,
}

struct SwapMachine {
    phase: SwapPhase,
    ped: Handle,
    old_bag: Handle,
    new_bag: Handle,
    primary_hash: u32,
    fallback_hash: u32,
    using_fallback: bool,
    since_ms: u64,
    last_status: SwapStatus,
}

impl SwapMachine {
    const fn new() -> Self {
        Self {
            phase: SwapPhase::Idle,
            ped: Handle::NONE,
            old_bag: Handle::NONE,
            new_bag: Handle::NONE,
            primary_hash: 0,
            fallback_hash: 0,
            using_fallback: false,
            since_ms: 0,
            last_status: SwapStatus::Idle,
        }
    }

    fn active_hash(&self) -> u32 {
        if self.using_fallback && self.fallback_hash != 0 {
            self.fallback_hash
        } else {
            self.primary_hash
        }
    }

    fn abort(&mut self, spawn: &mut AsyncSpawnSlot, status: SwapStatus) {
        if self.phase == SwapPhase::Spawning {
            spawn.abandon();
        }
        if !self.new_bag.is_none() {
            let detach = self.phase == SwapPhase::WaitingAttach;
            detach_and_delete(self.new_bag, detach);
            self.new_bag = Handle::NONE;
        }
        self.phase = SwapPhase::Idle;
        self.old_bag = Handle::NONE;
        self.ped = Handle::NONE;
        self.primary_hash = 0;
        self.fallback_hash = 0;
        self.using_fallback = false;
        self.last_status = status;
    }
}

struct RuntimeState {
    cache: Option<AsyncTaskCache>,
    spawn: AsyncSpawnSlot,
    preview: PreviewMachine,
    swap: SwapMachine,
}

impl RuntimeState {
    const fn new() -> Self {
        Self {
            cache: None,
            spawn: AsyncSpawnSlot::empty(),
            preview: PreviewMachine::new(),
            swap: SwapMachine::new(),
        }
    }
}

static STATE: Mutex<RuntimeState> = Mutex::new(RuntimeState::new());

/// Begins a live swap of the player's currently carried stash bag to `primary_hash` (with optional
/// `fallback_hash`), preserving all inventory items and leftover loot cash.
pub fn request_live_swap(ped: Handle, old_bag: Handle, primary_hash: u32, fallback_hash: u32, now: u64) -> bool {
    if ped.is_none() || old_bag.is_none() || primary_hash == 0 || !game_linked() {
        return false;
    }
    let mut guard = STATE.lock();
    let s = &mut *guard;
    // Cancel any temporary preview cleanly first.
    s.preview.clear_bag(&mut s.spawn);
    if s.swap.phase != SwapPhase::Idle {
        s.swap.abort(&mut s.spawn, SwapStatus::Idle);
    }
    s.swap = SwapMachine {
        phase: SwapPhase::Spawning,
        ped,
        old_bag,
        new_bag: Handle::NONE,
        primary_hash,
        fallback_hash,
        using_fallback: false,
        since_ms: now,
        last_status: SwapStatus::InProgress,
    };
    if s.spawn.active() {
        // Let the abandoned task drain on the next tick; `tick_swap` will launch the spawn right after.
        return true;
    }
    let coords = entity_coords(ped);
    let started = s.spawn.start(&mut s.cache, primary_hash, coords, now);
    if !started {
        if fallback_hash != 0 {
            s.swap.using_fallback = true;
            if s.spawn.start(&mut s.cache, fallback_hash, coords, now) {
                return true;
            }
        }
        s.swap.phase = SwapPhase::Idle;
        s.swap.last_status = SwapStatus::Failed;
        return false;
    }
    true
}

/// Takes any completed live-swap notification (`Succeeded(hash)` or `Failed`).
pub fn take_swap_status() -> SwapStatus {
    let mut s = STATE.lock();
    let st = s.swap.last_status;
    if matches!(st, SwapStatus::Succeeded(_) | SwapStatus::Failed) {
        s.swap.last_status = SwapStatus::Idle;
    }
    st
}

/// Immediately clears any temporary preview bag (safe to call on leaving Bags, closing menu, or unload).
pub fn clear_preview() {
    let mut s = STATE.lock();
    let spawn_ptr = &mut s.spawn as *mut AsyncSpawnSlot;
    unsafe { s.preview.clear_bag(&mut *spawn_ptr) };
}

/// Drives both the live carried-bag swapper and the temporary `Bags` menu preview.
///
/// Pass `wanted_preview = Some((primary, fallback))` while the user is browsing `Bags` and
/// highlighting a duffel bag row; pass `None` everywhere else.
pub fn tick(ped: Handle, wanted_preview: Option<(u32, u32)>, now: u64) {
    if !game_linked() {
        return;
    }
    let mut s = STATE.lock();

    // If an abandoned async task is still draining, poll it until it releases & deletes its entity.
    if s.spawn.active() && s.spawn.abandoned {
        let _ = s.spawn.poll(now);
        return;
    }

    // 1. Live swap takes priority over temporary preview.
    if s.swap.phase != SwapPhase::Idle {
        tick_swap(&mut s, ped, now);
        return;
    }

    // 2. Temporary preview while browsing `Character Customization > Clothes > Bags`.
    tick_preview(&mut s, ped, wanted_preview, now);
}

fn tick_swap(s: &mut RuntimeState, ped: Handle, now: u64) {
    let spawn_ptr = &mut s.spawn as *mut AsyncSpawnSlot;
    if ped.is_none() || ped != s.swap.ped {
        unsafe { s.swap.abort(&mut *spawn_ptr, SwapStatus::Failed) };
        return;
    }
    match s.swap.phase {
        SwapPhase::Idle => {}
        SwapPhase::Spawning => {
            if !s.spawn.active() {
                // Retry with fallback if we just transitioned to fallback.
                let hash = s.swap.active_hash();
                let coords = entity_coords(ped);
                if !s.spawn.start(&mut s.cache, hash, coords, now) {
                    unsafe { s.swap.abort(&mut *spawn_ptr, SwapStatus::Failed) };
                }
                return;
            }
            if let Some(handle) = s.spawn.poll(now) {
                let actual = if !handle.is_none() && is_stash_bag_object(handle) {
                    object_item_type_hash(handle)
                } else {
                    0
                };
                if hash_matches(actual, s.swap.primary_hash, s.swap.fallback_hash) {
                    s.swap.new_bag = handle;
                    set_entity_visible(handle, false);
                    set_entity_collision(handle, false, false);
                    request_carriable_config(handle);
                    s.swap.phase = SwapPhase::WaitingCarryConfig;
                    s.swap.since_ms = now;
                } else {
                    if !handle.is_none() {
                        detach_and_delete(handle, false);
                    }
                    if !s.swap.using_fallback && s.swap.fallback_hash != 0 {
                        s.swap.using_fallback = true;
                        s.swap.since_ms = now;
                    } else {
                        unsafe { s.swap.abort(&mut *spawn_ptr, SwapStatus::Failed) };
                    }
                }
            }
        }
        SwapPhase::WaitingCarryConfig => {
            if now.saturating_sub(s.swap.since_ms) > 4_000 {
                unsafe { s.swap.abort(&mut *spawn_ptr, SwapStatus::Failed) };
                return;
            }
            if !has_carriable_config_loaded(s.swap.new_bag) {
                return;
            }
            // Verify old_bag is still carried right before atomic handoff.
            let currently_carried = carried_entity(ped);
            if currently_carried != s.swap.old_bag || !entity_exists(s.swap.old_bag) {
                unsafe { s.swap.abort(&mut *spawn_ptr, SwapStatus::Failed) };
                return;
            }
            let (moved_items, cash) = transfer_bag_contents(s.swap.old_bag, s.swap.new_bag);
            crate::log::write_fmt(format_args!(
                "stash-bag: live swap to {:08X} (transferred {} item stack(s), ${} loot cash)",
                s.swap.active_hash(),
                moved_items,
                cash
            ));
            // Detach & delete old bag, then wait for ped carry slot to clear.
            detach_and_delete(s.swap.old_bag, true);
            s.swap.old_bag = Handle::NONE;
            s.swap.phase = SwapPhase::WaitingSlotFree;
            s.swap.since_ms = now;
            if ped_can_carry_preview(ped) {
                task_carriable(s.swap.new_bag, ped);
                s.swap.phase = SwapPhase::WaitingAttach;
                s.swap.since_ms = now;
            }
        }
        SwapPhase::WaitingSlotFree => {
            if ped_can_carry_preview(ped) {
                task_carriable(s.swap.new_bag, ped);
                s.swap.phase = SwapPhase::WaitingAttach;
                s.swap.since_ms = now;
            } else if now.saturating_sub(s.swap.since_ms) > 1_500 {
                // Fallback: force attach attempt anyway so new_bag isn't lost.
                task_carriable(s.swap.new_bag, ped);
                s.swap.phase = SwapPhase::WaitingAttach;
                s.swap.since_ms = now;
            }
        }
        SwapPhase::WaitingAttach => {
            if carried_entity(ped) == s.swap.new_bag {
                set_entity_visible(s.swap.new_bag, true);
                set_entity_collision(s.swap.new_bag, true, true);
                let hash = s.swap.active_hash();
                s.swap.new_bag = Handle::NONE;
                s.swap.phase = SwapPhase::Idle;
                s.swap.last_status = SwapStatus::Succeeded(hash);
            } else if now.saturating_sub(s.swap.since_ms) > 2_500 {
                unsafe { s.swap.abort(&mut *spawn_ptr, SwapStatus::Failed) };
            }
        }
    }
}

fn tick_preview(s: &mut RuntimeState, ped: Handle, wanted: Option<(u32, u32)>, now: u64) {
    let spawn_ptr = &mut s.spawn as *mut AsyncSpawnSlot;
    let Some((want_primary, want_fallback)) = wanted.filter(|&(p, _)| p != 0 && !ped.is_none()) else {
        if s.preview.phase != PreviewPhase::Idle || !s.preview.bag.is_none() {
            unsafe { s.preview.clear_bag(&mut *spawn_ptr) };
        }
        return;
    };

    let target_changed = ped != s.preview.ped || want_primary != s.preview.primary_hash;
    if target_changed {
        unsafe { s.preview.clear_bag(&mut *spawn_ptr) };
        s.preview.ped = ped;
        s.preview.primary_hash = want_primary;
        s.preview.fallback_hash = want_fallback;
        s.preview.using_fallback = false;
        s.preview.since_ms = now;
        s.preview.phase = PreviewPhase::Debounce;
        return;
    }

    match s.preview.phase {
        PreviewPhase::Idle | PreviewPhase::Failed => {}
        PreviewPhase::Debounce => {
            if now.saturating_sub(s.preview.since_ms) < 160 {
                return;
            }
            if !ped_can_carry_preview(ped) {
                return;
            }
            let hash = s.preview.active_hash();
            let coords = entity_coords(ped);
            if s.spawn.start(&mut s.cache, hash, coords, now) {
                s.preview.phase = PreviewPhase::Spawning;
                s.preview.since_ms = now;
            } else if !s.preview.using_fallback && s.preview.fallback_hash != 0 {
                s.preview.using_fallback = true;
                s.preview.since_ms = now;
            } else {
                s.preview.phase = PreviewPhase::Failed;
            }
        }
        PreviewPhase::Spawning => {
            if let Some(handle) = s.spawn.poll(now) {
                let actual = if !handle.is_none() && is_stash_bag_object(handle) {
                    object_item_type_hash(handle)
                } else {
                    0
                };
                if hash_matches(actual, s.preview.primary_hash, s.preview.fallback_hash) && ped_can_carry_preview(ped) {
                    s.preview.bag = handle;
                    set_entity_visible(handle, false);
                    set_entity_collision(handle, false, false);
                    request_carriable_config(handle);
                    s.preview.phase = PreviewPhase::WaitingCarryConfig;
                    s.preview.since_ms = now;
                } else {
                    if !handle.is_none() {
                        detach_and_delete(handle, false);
                    }
                    if !s.preview.using_fallback && s.preview.fallback_hash != 0 {
                        s.preview.using_fallback = true;
                        s.preview.phase = PreviewPhase::Debounce;
                        s.preview.since_ms = now;
                    } else {
                        s.preview.phase = PreviewPhase::Failed;
                    }
                }
            }
        }
        PreviewPhase::WaitingCarryConfig => {
            if !ped_can_carry_preview(ped) || now.saturating_sub(s.preview.since_ms) > 4_000 {
                detach_and_delete(s.preview.bag, false);
                s.preview.bag = Handle::NONE;
                s.preview.phase = PreviewPhase::Failed;
                return;
            }
            if !has_carriable_config_loaded(s.preview.bag) {
                return;
            }
            let actual = object_item_type_hash(s.preview.bag);
            if !hash_matches(actual, s.preview.primary_hash, s.preview.fallback_hash) {
                detach_and_delete(s.preview.bag, false);
                s.preview.bag = Handle::NONE;
                s.preview.phase = PreviewPhase::Failed;
                return;
            }
            task_carriable(s.preview.bag, ped);
            s.preview.phase = PreviewPhase::WaitingAttach;
            s.preview.since_ms = now;
        }
        PreviewPhase::WaitingAttach => {
            if carried_entity(ped) == s.preview.bag {
                set_entity_visible(s.preview.bag, true);
                s.preview.phase = PreviewPhase::Active;
            } else if now.saturating_sub(s.preview.since_ms) > 2_000 || !ped_can_carry_preview(ped) {
                detach_and_delete(s.preview.bag, true);
                s.preview.bag = Handle::NONE;
                s.preview.phase = PreviewPhase::Failed;
            }
        }
        PreviewPhase::Active => {
            if carried_entity(ped) != s.preview.bag {
                detach_and_delete(s.preview.bag, true);
                s.preview.bag = Handle::NONE;
                s.preview.phase = PreviewPhase::Failed;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curated_bags_are_unique_and_non_zero() {
        assert_eq!(CURATED_BAGS.len(), 19);
        for (i, bag) in CURATED_BAGS.iter().enumerate() {
            assert_eq!(bag.index as usize, i + 1);
            assert_ne!(bag.primary, 0);
            assert!(!CURATED_BAGS[..i].iter().any(|prev| prev.primary == bag.primary));
        }
        assert_eq!(fallback_for(0x6477_26A8), 0x4EC9_9ED3);
        assert_eq!(fallback_for(0x91B8_F5D0), 0x16C7_1334);
        assert!(hash_matches(0x4EC9_9ED3, 0x6477_26A8, 0x4EC9_9ED3));
        assert!(hash_matches(0x8BCE_06CA, 0x8BCE_06CA, 0));
        assert!(!hash_matches(0, 0x8BCE_06CA, 0));
    }
}
