//! Per-vehicle front wheel steering angle multiplier for GTA VI (`1.0.2.1`).
//!
//! GTA VI computes vehicle steering in two coordinated stages:
//! 1. `0x04FE3520(entity_id, flag) -> f32` (`GetVehicleSteeringLock`): returns the vehicle's live
//!    post-wheel-kit `fSteeringLock` (radians) to 51 engine callers, including `0x05135900` which
//!    populates `steer_ctx + 0x40` before the drift/countersteer assist controller (`0x05138AF0` ->
//!    `0x05138FE0`).
//! 2. `0x05135CA0(wheels_comp, steer_in, rear_steer_in, steer_assist, mode, vel_arr) -> f32`:
//!    reads `stock_lock = [r12 + 0x08]`, computes `target = stock_lock * (steer_in + steer_assist)`,
//!    applies Ackermann geometry (`0x0513609F`, which has a `tan(theta)` singularity at `±90°`),
//!    rate-limits, clamps to `[-2.0 * stock_lock, +2.0 * stock_lock]`, writes `steer_assist` into
//!    `[wheels_comp + 0xF0]`, and updates each wheel (`0x05136380`).
//!
//! Hooking BOTH `0x04FE3520` and `0x05135CA0`:
//! * Tells the drift/countersteer controller (`0x05138FE0`) the vehicle's true wider/narrower lock
//!   so it does not panic and snap the wheel back to center at deeper drift angles.
//! * Solves for `new_steer_in` while leaving `steer_assist` completely unchanged (so
//!   `[wheels_comp + 0xF0]` and rear-wheel steering are never corrupted, and `steer_assist` is
//!   never amplified).
//! * Smoothly cancels opposing recentering assist when `mult > 1.0` and the driver is steering into
//!   a turn or holding countersteer mid-drift.
//! * Strictly clamps the resulting front wheel angle below `75°` (`1.31 rad`) and `1.95 * stock_lock`
//!   so Ackermann geometry (`tan(theta)`) never crosses `90°`, flips sign, or latches `NaN`/stuck.

use core::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

use crate::engine::{entity_id, plausible, rd};

/// RVA of `GetVehicleSteeringLock(entity_id: u32, flag: u8) -> f32`.
const GET_STEER_LOCK_RVA: u32 = 0x04FE_3520;
/// RVA of `GetVehicleHandlingComp(entity_id: u32) -> usize` called inside `0x04FE3520`.
const GET_HANDLING_COMP_RVA: u32 = 0x04FE_37F0;
/// Exact 21-byte stock prologue of `0x04FE3520`:
/// `push rsi; push rbx; sub rsp, 0x28; mov ebx, edx; call 0x144FE37F0; vmovss xmm0, [rip + 0xFE39A3]`
const LOCK_PROLOGUE_BYTES: [u8; 21] = [
    0x56, 0x53, 0x48, 0x83, 0xec, 0x28, 0x89, 0xd3,
    0xe8, 0xc3, 0x02, 0x00, 0x00,
    0xc5, 0xfa, 0x10, 0x05, 0xa3, 0x39, 0xfe, 0x00,
];
const LOCK_RESUME_OFFSET: usize = LOCK_PROLOGUE_BYTES.len();

/// RVA of the wheel steering applicator (`fn(wheels_comp, steer_in, rear_steer_in, steer_assist, mode, vel_arr) -> f32`).
const WHEEL_STEER_APPLY_RVA: u32 = 0x0513_5CA0;
/// 19-byte non-relative prologue of `0x05135CA0`:
/// `push r15; push r14; push r13; push r12; push rsi; push rdi; push rbp; push rbx; sub rsp, 0x128`
const STEER_PROLOGUE_BYTES: [u8; 19] = [
    0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54,
    0x56, 0x57, 0x55, 0x53,
    0x48, 0x81, 0xec, 0x28, 0x01, 0x00, 0x00,
];
const STEER_PROLOGUE: usize = STEER_PROLOGUE_BYTES.len();

/// Minimum and maximum front wheel angle multiplier (`0.40x`..`2.00x`).
pub const MIN_MULT: f32 = 0.40;
pub const MAX_MULT: f32 = 2.00;
/// Minimum safe steering lock angle in radians (~8.6°).
pub const MIN_LOCK_RAD: f32 = 0.15;
/// Maximum safe steering lock angle in radians (~75°, strictly below the 90° Ackermann singularity).
pub const MAX_LOCK_RAD: f32 = 1.31;

const SLOTS: usize = 16;
static STEER_TRAMPOLINE: AtomicUsize = AtomicUsize::new(0);
static LOCK_TRAMPOLINE: AtomicUsize = AtomicUsize::new(0);
static ACTIVE: AtomicBool = AtomicBool::new(false);
static NEXT_SLOT: AtomicUsize = AtomicUsize::new(0);
static VEH_ADDRS: [AtomicUsize; SLOTS] = [const { AtomicUsize::new(0) }; SLOTS];
static VEH_IDS: [AtomicU32; SLOTS] = [const { AtomicU32::new(0) }; SLOTS];
static VEH_MULTS: [AtomicU32; SLOTS] = [const { AtomicU32::new(0x3f80_0000) }; SLOTS];

/// Ensures both the steering lock getter hook and front wheel steering hook are installed.
pub fn ensure_installed() -> bool {
    if ACTIVE.load(Ordering::Acquire)
        && STEER_TRAMPOLINE.load(Ordering::Acquire) != 0
        && LOCK_TRAMPOLINE.load(Ordering::Acquire) != 0
    {
        return true;
    }
    match unsafe { imp::install() } {
        Ok(()) => {
            ACTIVE.store(true, Ordering::Release);
            crate::log::write("wheel angle: steering lock and front wheel angle hooks installed");
            true
        }
        Err(error) => {
            crate::log::write(&alloc::format!("wheel angle: couldn't install hooks ({error})"));
            false
        }
    }
}

fn find_or_alloc_slot(veh: usize, id: u32) -> usize {
    for i in 0..SLOTS {
        if VEH_ADDRS[i].load(Ordering::Acquire) == veh {
            if id != 0 {
                VEH_IDS[i].store(id, Ordering::Release);
            }
            return i;
        }
    }
    for i in 0..SLOTS {
        if VEH_ADDRS[i].compare_exchange(0, veh, Ordering::AcqRel, Ordering::Relaxed).is_ok() {
            VEH_MULTS[i].store(1.0f32.to_bits(), Ordering::Release);
            VEH_IDS[i].store(id, Ordering::Release);
            return i;
        }
    }
    let idx = NEXT_SLOT.fetch_add(1, Ordering::Relaxed) % SLOTS;
    VEH_MULTS[idx].store(1.0f32.to_bits(), Ordering::Release);
    VEH_IDS[idx].store(id, Ordering::Release);
    VEH_ADDRS[idx].store(veh, Ordering::Release);
    idx
}

/// Sets the front wheel steering angle multiplier for `veh` (`1.0` = stock/normal).
pub fn set(veh: usize, mult: f32) -> bool {
    if !plausible(veh) {
        return false;
    }
    let val = if mult.is_finite() { mult.clamp(MIN_MULT, MAX_MULT) } else { 1.0 };
    let non_stock = (val - 1.0).abs() > 1e-4;
    if non_stock && !ensure_installed() {
        return false;
    }
    let id = if cfg!(all(target_os = "windows", target_arch = "x86_64")) && crate::hooks::game_base() != 0 {
        unsafe { entity_id(veh) }
    } else {
        0
    };
    let existing = (0..SLOTS).find(|&i| VEH_ADDRS[i].load(Ordering::Acquire) == veh);
    let idx = match existing {
        Some(i) => {
            if id != 0 {
                VEH_IDS[i].store(id, Ordering::Release);
            }
            i
        }
        None if !non_stock => return true,
        None => find_or_alloc_slot(veh, id),
    };
    if non_stock {
        VEH_MULTS[idx].store(val.to_bits(), Ordering::Release);
    } else {
        VEH_MULTS[idx].store(1.0f32.to_bits(), Ordering::Release);
        VEH_IDS[idx].store(0, Ordering::Release);
        VEH_ADDRS[idx].store(0, Ordering::Release);
    }
    true
}

/// Drops what is kept for a vehicle that no longer exists. Only our own table is touched: the game
/// may have given the address to another vehicle by now.
pub fn forget(veh: usize) {
    for i in 0..SLOTS {
        if veh != 0 && VEH_ADDRS[i].load(Ordering::Acquire) == veh {
            VEH_MULTS[i].store(1.0f32.to_bits(), Ordering::Release);
            VEH_IDS[i].store(0, Ordering::Release);
            VEH_ADDRS[i].store(0, Ordering::Release);
        }
    }
}

/// Current front wheel steering angle multiplier for `veh` (`1.0` when unmodified).
pub fn get(veh: usize) -> f32 {
    if !plausible(veh) {
        return 1.0;
    }
    for i in 0..SLOTS {
        if VEH_ADDRS[i].load(Ordering::Acquire) == veh {
            let v = f32::from_bits(VEH_MULTS[i].load(Ordering::Acquire));
            return if v.is_finite() && v > 0.0 { v } else { 1.0 };
        }
    }
    1.0
}

#[inline]
fn lookup_veh(veh: usize) -> Option<f32> {
    for i in 0..SLOTS {
        if VEH_ADDRS[i].load(Ordering::Relaxed) == veh {
            let v = f32::from_bits(VEH_MULTS[i].load(Ordering::Relaxed));
            if v.is_finite() && (v - 1.0).abs() > 1e-4 {
                return Some(v);
            }
            return None;
        }
    }
    None
}

#[inline]
fn lookup_entity_id(id: u32) -> Option<f32> {
    if id == 0 {
        return None;
    }
    for i in 0..SLOTS {
        if VEH_IDS[i].load(Ordering::Relaxed) == id && VEH_ADDRS[i].load(Ordering::Relaxed) != 0 {
            let v = f32::from_bits(VEH_MULTS[i].load(Ordering::Relaxed));
            if v.is_finite() && (v - 1.0).abs() > 1e-4 {
                return Some(v);
            }
            return None;
        }
    }
    None
}

/// Computes the effective steering lock in radians for a vehicle with stock lock `stock_lock` and
/// multiplier `mult`, strictly clamped below both `75°` (Ackermann safety) and `1.95 * stock_lock`
/// (inside `0x05136053`'s `±2.0 * stock_lock` clamp).
pub fn effective_lock(stock_lock: f32, mult: f32) -> f32 {
    if !stock_lock.is_finite() || stock_lock <= 0.01 {
        return stock_lock;
    }
    let m = if mult.is_finite() { mult.clamp(MIN_MULT, MAX_MULT) } else { 1.0 };
    let hi = MAX_LOCK_RAD.min(stock_lock * 1.95);
    let lo = MIN_LOCK_RAD.min(hi);
    (stock_lock * m).clamp(lo, hi)
}

/// Solves for the adjusted `steer_in` to pass into `0x05135CA0` while keeping `steer_assist`
/// unchanged. Returns `None` if inputs are non-finite or stock lock is invalid.
pub fn compute_adjusted_steer(
    stock_lock: f32,
    mult: f32,
    steer_in: f32,
    steer_assist: f32,
) -> Option<f32> {
    if !stock_lock.is_finite()
        || stock_lock <= 0.01
        || !steer_in.is_finite()
        || !steer_assist.is_finite()
        || !mult.is_finite()
    {
        return None;
    }
    let eff_lock = effective_lock(stock_lock, mult);
    let eff_assist = if mult > 1.0 {
        if steer_in.abs() > 0.05 && steer_in * steer_assist < 0.0 {
            // Game's stability/recentering assist is fighting the driver's turn or countersteer
            // mid-drift: smoothly remove the opposing fight as Wheel Angle increases so the driver
            // can carry deeper drift angles without the wheel pulling back to center.
            let keep = (1.0 - (mult - 1.0) / 0.35).clamp(0.0, 1.0);
            steer_assist * keep * (stock_lock / eff_lock)
        } else {
            // Same-direction assist (or stick centered): keep natural stock-strength angular
            // contribution without amplifying it by `mult`.
            steer_assist * (stock_lock / eff_lock)
        }
    } else {
        steer_assist
    };
    let desired_rad = ((steer_in + eff_assist) * eff_lock).clamp(-eff_lock, eff_lock);
    let adjusted = (desired_rad / stock_lock) - steer_assist;
    adjusted.is_finite().then_some(adjusted)
}

#[inline]
fn call_original_get_lock(id: u32, flag: u8) -> f32 {
    let t = LOCK_TRAMPOLINE.load(Ordering::Acquire);
    if t != 0 {
        let original: extern "C" fn(u32, u8) -> f32 = unsafe { core::mem::transmute(t) };
        original(id, flag)
    } else {
        0.0
    }
}

extern "C" fn hooked_get_lock(id: u32, flag: u8) -> f32 {
    let stock = call_original_get_lock(id, flag);
    if ACTIVE.load(Ordering::Relaxed) && stock.is_finite() && stock > 0.01 {
        if let Some(mult) = lookup_entity_id(id) {
            return effective_lock(stock, mult);
        }
    }
    stock
}

extern "C" fn hooked_steer_apply(
    wheels_comp: usize,
    mut steer_in: f32,
    rear_steer_in: f32,
    steer_assist: f32,
    mode: u32,
    vel_arr: usize,
) -> f32 {
    if ACTIVE.load(Ordering::Relaxed) && mode != 0 && plausible(wheels_comp) {
        let veh = unsafe { rd::<usize>(wheels_comp + 0x08) } & !0xFusize;
        if veh >= 0x1_0000 {
            if let Some(mult) = lookup_veh(veh) {
                let id = unsafe { rd::<u32>(veh + 0x9c) };
                let flag = unsafe { rd::<u8>(veh + 0xfa) };
                let stock_lock = call_original_get_lock(id, flag);
                if let Some(adj) = compute_adjusted_steer(stock_lock, mult, steer_in, steer_assist) {
                    steer_in = adj;
                }
            }
        }
    }
    let t = STEER_TRAMPOLINE.load(Ordering::Acquire);
    if t != 0 {
        let original: extern "C" fn(usize, f32, f32, f32, u32, usize) -> f32 =
            unsafe { core::mem::transmute(t) };
        original(wheels_comp, steer_in, rear_steer_in, steer_assist, mode, vel_arr)
    } else {
        0.0
    }
}

#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
mod imp {
    use super::*;
    use crate::win32::{self, MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE};
    use alloc::format;
    use alloc::string::String;
    use core::ffi::c_void;
    use core::ptr::null_mut;

    const RELAY: [u8; 6] = [0xFF, 0x25, 0, 0, 0, 0];
    const TARGET_AT: usize = 6;

    unsafe fn set_entry_target(entry: usize, to: usize) -> Result<(), String> {
        let api = win32::api().ok_or_else(|| String::from("host Win32 APIs unavailable"))?;
        let at = entry + TARGET_AT;
        let mut old = 0u32;
        if (api.virtual_protect)(at as *const c_void, 8, PAGE_EXECUTE_READWRITE, &mut old) == 0 {
            return Err(format!("VirtualProtect at {at:#x} failed"));
        }
        core::ptr::write_volatile(at as *mut u64, to as u64);
        let mut unused = 0u32;
        (api.virtual_protect)(at as *const c_void, 8, old, &mut unused);
        (api.flush_instruction_cache)((api.get_current_process)(), entry as *const c_void, 16);
        Ok(())
    }

    unsafe fn is_steer_trampoline(t: usize, entry: usize) -> bool {
        let need = STEER_PROLOGUE + RELAY.len() + 8;
        if t == 0 || !crate::sys::query(t).is_some_and(|r| r.readable() && r.base.saturating_add(r.size) >= t + need) {
            return false;
        }
        let moved = core::slice::from_raw_parts(t as *const u8, STEER_PROLOGUE);
        let jmp = core::slice::from_raw_parts((t + STEER_PROLOGUE) as *const u8, RELAY.len());
        let back = core::ptr::read_unaligned((t + STEER_PROLOGUE + TARGET_AT) as *const u64) as usize;
        moved == STEER_PROLOGUE_BYTES && jmp == RELAY && back == entry + STEER_PROLOGUE
    }

    unsafe fn is_lock_trampoline(t: usize, base: usize) -> bool {
        let need = 43usize;
        if t == 0 || !crate::sys::query(t).is_some_and(|r| r.readable() && r.base.saturating_add(r.size) >= t + need) {
            return false;
        }
        let buf = core::slice::from_raw_parts(t as *const u8, need);
        let back = core::ptr::read_unaligned((t + 35) as *const u64) as usize;
        buf[0..8] == LOCK_PROLOGUE_BYTES[0..8]
            && buf[8..10] == [0x48, 0xB8]
            && buf[18..20] == [0xFF, 0xD0]
            && buf[29..35] == RELAY
            && back == base + GET_STEER_LOCK_RVA as usize + LOCK_RESUME_OFFSET
    }

    /// Installs the relocated trampoline for `0x04FE3520` (`GetVehicleSteeringLock`).
    unsafe fn install_lock_hook(base: usize) -> Result<(), String> {
        let entry = base + GET_STEER_LOCK_RVA as usize;
        let head = core::slice::from_raw_parts(entry as *const u8, LOCK_PROLOGUE_BYTES.len());
        if head[..RELAY.len()] == RELAY {
            let current = core::ptr::read_unaligned((entry + TARGET_AT) as *const u64) as usize;
            if is_lock_trampoline(current, base) {
                LOCK_TRAMPOLINE.store(current, Ordering::Release);
                return set_entry_target(entry, hooked_get_lock as *const () as usize);
            }
            return Err(format!("GetVehicleSteeringLock already jumps to {current:#x}"));
        }
        if head != LOCK_PROLOGUE_BYTES {
            return Err(String::from("GetVehicleSteeringLock bytes don't match this build"));
        }
        let api = win32::api().ok_or_else(|| String::from("host Win32 APIs unavailable"))?;
        let page = (api.virtual_alloc)(null_mut(), 4096, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE);
        if page.is_null() {
            return Err(String::from("VirtualAlloc for lock trampoline failed"));
        }
        let tramp = core::slice::from_raw_parts_mut(page as *mut u8, 43);
        // [0..8]: push rsi; push rbx; sub rsp, 0x28; mov ebx, edx
        tramp[0..8].copy_from_slice(&LOCK_PROLOGUE_BYTES[0..8]);
        // [8..20]: mov rax, <base + 0x04FE37F0>; call rax
        tramp[8] = 0x48;
        tramp[9] = 0xB8;
        tramp[10..18].copy_from_slice(&((base + GET_HANDLING_COMP_RVA as usize) as u64).to_le_bytes());
        tramp[18] = 0xFF;
        tramp[19] = 0xD0;
        // [20..29]: mov edx, 0x3F800000 (1.0f); vmovd xmm0, edx
        tramp[20..25].copy_from_slice(&[0xBA, 0x00, 0x00, 0x80, 0x3F]);
        tramp[25..29].copy_from_slice(&[0xC5, 0xF9, 0x6E, 0xC2]);
        // [29..43]: jmp qword ptr [rip + 0]; dq <base + 0x04FE3535>
        tramp[29..35].copy_from_slice(&RELAY);
        tramp[35..43].copy_from_slice(&((entry + LOCK_RESUME_OFFSET) as u64).to_le_bytes());
        (api.flush_instruction_cache)((api.get_current_process)(), page, 43);

        LOCK_TRAMPOLINE.store(page as usize, Ordering::Release);

        let mut old = 0u32;
        if (api.virtual_protect)(entry as *const c_void, LOCK_PROLOGUE_BYTES.len(), PAGE_EXECUTE_READWRITE, &mut old) == 0 {
            return Err(format!("VirtualProtect at {entry:#x} failed"));
        }
        let dst = core::slice::from_raw_parts_mut(entry as *mut u8, LOCK_PROLOGUE_BYTES.len());
        dst[0..6].copy_from_slice(&RELAY);
        dst[6..14].copy_from_slice(&(hooked_get_lock as *const () as u64).to_le_bytes());
        for b in &mut dst[14..] {
            *b = 0x90;
        }
        let mut unused = 0u32;
        (api.virtual_protect)(entry as *const c_void, LOCK_PROLOGUE_BYTES.len(), old, &mut unused);
        (api.flush_instruction_cache)((api.get_current_process)(), entry as *const c_void, LOCK_PROLOGUE_BYTES.len());
        Ok(())
    }

    unsafe fn install_steer_hook(base: usize) -> Result<(), String> {
        let entry = base + WHEEL_STEER_APPLY_RVA as usize;
        let head = core::slice::from_raw_parts(entry as *const u8, STEER_PROLOGUE);
        if head == STEER_PROLOGUE_BYTES {
            let t = crate::hooks::detour_prologue(
                base,
                crate::hooks::game_size(),
                WHEEL_STEER_APPLY_RVA,
                &STEER_PROLOGUE_BYTES,
                hooked_steer_apply as *const c_void,
                Some(&STEER_TRAMPOLINE),
            )?;
            return if t.is_some() {
                Ok(())
            } else {
                Err(String::from("steering applicator was changed by someone else"))
            };
        }
        if head[..RELAY.len()] == RELAY {
            let current = core::ptr::read_unaligned((entry + TARGET_AT) as *const u64) as usize;
            if is_steer_trampoline(current, entry) {
                STEER_TRAMPOLINE.store(current, Ordering::Release);
                return set_entry_target(entry, hooked_steer_apply as *const () as usize);
            }
            return Err(format!("steering applicator already jumps to {current:#x}"));
        }
        Err(String::from("steering applicator bytes don't match this build"))
    }

    pub unsafe fn install() -> Result<(), String> {
        if crate::link::game_timestamp() != 0x6af7_83d4 {
            return Err(String::from("unsupported game build"));
        }
        let base = crate::hooks::game_base();
        if base == 0 {
            return Err(String::from("not linked"));
        }
        install_lock_hook(base)?;
        install_steer_hook(base)?;
        Ok(())
    }

    pub fn uninstall() {
        ACTIVE.store(false, Ordering::Release);
        for i in 0..SLOTS {
            VEH_ADDRS[i].store(0, Ordering::Release);
            VEH_IDS[i].store(0, Ordering::Release);
            VEH_MULTS[i].store(1.0f32.to_bits(), Ordering::Release);
        }
        let base = crate::hooks::game_base();
        if base == 0 {
            return;
        }
        let st = STEER_TRAMPOLINE.load(Ordering::Acquire);
        if st != 0 {
            let _ = unsafe { set_entry_target(base + WHEEL_STEER_APPLY_RVA as usize, st) };
        }
        let lt = LOCK_TRAMPOLINE.load(Ordering::Acquire);
        if lt != 0 {
            let _ = unsafe { set_entry_target(base + GET_STEER_LOCK_RVA as usize, lt) };
        }
    }
}

#[cfg(not(all(target_os = "windows", target_arch = "x86_64")))]
mod imp {
    use alloc::string::String;

    pub unsafe fn install() -> Result<(), String> {
        let _ = super::hooked_get_lock as extern "C" fn(u32, u8) -> f32;
        let _ = super::hooked_steer_apply as extern "C" fn(usize, f32, f32, f32, u32, usize) -> f32;
        Err(String::from("no game on this platform"))
    }

    pub fn uninstall() {
        super::ACTIVE.store(false, core::sync::atomic::Ordering::Release);
    }
}

pub use imp::uninstall;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slot_storage_and_clear_work() {
        let veh = 0x1_2345_0000usize;
        let idx = find_or_alloc_slot(veh, 0x0004_0012);
        VEH_MULTS[idx].store(1.45f32.to_bits(), Ordering::Release);
        assert!((get(veh) - 1.45).abs() < 1e-4);
        assert!(lookup_veh(veh).is_some_and(|v| (v - 1.45).abs() < 1e-4));
        assert!(lookup_entity_id(0x0004_0012).is_some_and(|v| (v - 1.45).abs() < 1e-4));
        assert!(set(veh, 1.0));
        assert!((get(veh) - 1.0).abs() < 1e-4);
        assert!(lookup_veh(veh).is_none());
        assert!(lookup_entity_id(0x0004_0012).is_none());
    }

    #[test]
    fn wheel_angle_clamps_safely_and_cancels_drift_fight() {
        // Normal car (37° = 0.65 rad) at 1.6x -> ~60° (1.04 rad), well below 75° & 1.95*stock
        let lock = 0.65f32;
        let eff = effective_lock(lock, 1.60);
        assert!((eff - 1.04).abs() < 1e-4);

        // Full right countersteer mid-drift while stability assist tries to fight (-0.45):
        let adj = compute_adjusted_steer(lock, 1.60, 1.0, -0.45).unwrap();
        let resulting_rad = lock * (adj + (-0.45));
        assert!((resulting_rad - eff).abs() < 1e-4, "expected {eff}, got {resulting_rad}");

        // Drift kit car (55° = 0.96 rad) at 2.0x -> strictly capped at 75° (1.31 rad), never crosses 90°
        let drift_eff = effective_lock(0.96, 2.00);
        assert!((drift_eff - MAX_LOCK_RAD).abs() < 1e-4);
        let drift_adj = compute_adjusted_steer(0.96, 2.00, 1.0, 0.50).unwrap();
        let drift_rad = 0.96 * (drift_adj + 0.50);
        assert!(drift_rad <= MAX_LOCK_RAD + 1e-4);

        // Stick released (0.0) with zero assist -> returns exactly 0.0 (never stuck turned)
        assert_eq!(compute_adjusted_steer(0.65, 1.80, 0.0, 0.0), Some(0.0));

        // Non-finite inputs safely rejected
        assert_eq!(compute_adjusted_steer(0.65, 1.80, f32::NAN, 0.0), None);
    }
}
