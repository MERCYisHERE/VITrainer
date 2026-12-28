//! Per-vehicle pure tire traction multiplier for GTA VI (`1.0.2.1`).
//!
//! `0x0518FE60` runs on every vehicle physics step right before downforce/aero (`0x002C47A0`) and
//! the tire force solver (`0x05191270` -> `0x002C1E10`). It initializes each wheel's traction
//! multiplier float `[CWheel + 0xBE0]` (`1.0f` normally, `0.1f` on oil slick, `3.0f` on super-grip).
//!
//! Hooking `0x0518FE60` and multiplying `[CWheel + 0xBE0] *= mult` for customized vehicles scales
//! pure tire grip cleanly on top of whatever wheel kit (`drift`, `race`, `street`, etc.) is fitted,
//! without touching wheel kit parts or mutating shared `CHandlingData`.

use core::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

use crate::engine::{plausible, rd, wr};

/// RVA of the wheel traction pre-step (`fn(phys: usize, veh: usize, wheels_comp: usize, dt: f32)`).
const WHEEL_TRACTION_STEP_RVA: u32 = 0x0518_FE60;
/// 19-byte non-relative prologue of `0x0518FE60`:
/// `push r15; push r14; push r13; push r12; push rsi; push rdi; push rbp; push rbx; sub rsp, 0x7b8`
const PROLOGUE_BYTES: [u8; 19] = [
    0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54,
    0x56, 0x57, 0x55, 0x53,
    0x48, 0x81, 0xec, 0xb8, 0x07, 0x00, 0x00,
];
const PROLOGUE: usize = PROLOGUE_BYTES.len();

/// `CVehicleWheelsComponent` (`C32`) wheel count (`i32`) and `CWheel**` pointer offsets.
const WHEELS_COUNT: usize = 0x94;
const WHEELS_PTR: usize = 0x98;
/// Per-wheel traction multiplier float on `CWheel` (read by `0x051913FE` and downforce `0x03CF44AA`).
const WHEEL_GRIP_MULT: usize = 0xBE0;
/// Wheel ID (`u32`, `0`/`1` = front left/right, `2`/`3` = mid, `4`/`5` = rear left/right) on `CWheel`
/// (same verified offset used by `vehicle_wheel_radii`).
const WHEEL_ID_OFF: usize = 0x11A4;

const SLOTS: usize = 16;
static TRAMPOLINE: AtomicUsize = AtomicUsize::new(0);
static ACTIVE: AtomicBool = AtomicBool::new(false);
static NEXT_SLOT: AtomicUsize = AtomicUsize::new(0);
static VEH_ADDRS: [AtomicUsize; SLOTS] = [const { AtomicUsize::new(0) }; SLOTS];
static VEH_FRONT_MULTS: [AtomicU32; SLOTS] = [const { AtomicU32::new(0x3f80_0000) }; SLOTS];
static VEH_REAR_MULTS: [AtomicU32; SLOTS] = [const { AtomicU32::new(0x3f80_0000) }; SLOTS];

/// Ensures the traction hook is installed (idempotent).
pub fn ensure_installed() -> bool {
    if ACTIVE.load(Ordering::Acquire) && TRAMPOLINE.load(Ordering::Acquire) != 0 {
        return true;
    }
    match unsafe { imp::install() } {
        Ok(()) => {
            ACTIVE.store(true, Ordering::Release);
            crate::log::write("tire grip: wheel traction multiplier hook installed");
            true
        }
        Err(error) => {
            crate::log::write(&alloc::format!("tire grip: couldn't install hook ({error})"));
            false
        }
    }
}

fn find_or_alloc_slot(veh: usize) -> usize {
    for i in 0..SLOTS {
        if VEH_ADDRS[i].load(Ordering::Acquire) == veh {
            return i;
        }
    }
    for i in 0..SLOTS {
        if VEH_ADDRS[i].compare_exchange(0, veh, Ordering::AcqRel, Ordering::Relaxed).is_ok() {
            VEH_FRONT_MULTS[i].store(1.0f32.to_bits(), Ordering::Release);
            VEH_REAR_MULTS[i].store(1.0f32.to_bits(), Ordering::Release);
            return i;
        }
    }
    let idx = NEXT_SLOT.fetch_add(1, Ordering::Relaxed) % SLOTS;
    VEH_FRONT_MULTS[idx].store(1.0f32.to_bits(), Ordering::Release);
    VEH_REAR_MULTS[idx].store(1.0f32.to_bits(), Ordering::Release);
    VEH_ADDRS[idx].store(veh, Ordering::Release);
    idx
}

fn maybe_clear_slot(i: usize) {
    let f = f32::from_bits(VEH_FRONT_MULTS[i].load(Ordering::Acquire));
    let r = f32::from_bits(VEH_REAR_MULTS[i].load(Ordering::Acquire));
    if (f - 1.0).abs() <= 1e-4 && (r - 1.0).abs() <= 1e-4 {
        VEH_FRONT_MULTS[i].store(1.0f32.to_bits(), Ordering::Release);
        VEH_REAR_MULTS[i].store(1.0f32.to_bits(), Ordering::Release);
        VEH_ADDRS[i].store(0, Ordering::Release);
    }
}

/// Sets the front and rear tire grip multipliers independently (`1.0` = stock/normal).
pub fn set_axles(veh: usize, front: Option<f32>, rear: Option<f32>) -> bool {
    if !plausible(veh) {
        return false;
    }
    let f_val = front.map(|v| if v.is_finite() { v.clamp(0.2, 3.0) } else { 1.0 });
    let r_val = rear.map(|v| if v.is_finite() { v.clamp(0.2, 3.0) } else { 1.0 });
    let want_non_stock = f_val.is_some_and(|v| (v - 1.0).abs() > 1e-4)
        || r_val.is_some_and(|v| (v - 1.0).abs() > 1e-4);
    if want_non_stock && !ensure_installed() {
        return false;
    }
    let existing = (0..SLOTS).find(|&i| VEH_ADDRS[i].load(Ordering::Acquire) == veh);
    let idx = match existing {
        Some(i) => i,
        None if !want_non_stock => return true,
        None => find_or_alloc_slot(veh),
    };
    if let Some(f) = f_val {
        VEH_FRONT_MULTS[idx].store(f.to_bits(), Ordering::Release);
    }
    if let Some(r) = r_val {
        VEH_REAR_MULTS[idx].store(r.to_bits(), Ordering::Release);
    }
    maybe_clear_slot(idx);
    true
}

/// Drops what is kept for a vehicle that no longer exists. Only our own table is touched: the game
/// may have given the address to another vehicle by now.
pub fn forget(veh: usize) {
    for i in 0..SLOTS {
        if veh != 0 && VEH_ADDRS[i].load(Ordering::Acquire) == veh {
            VEH_FRONT_MULTS[i].store(1.0f32.to_bits(), Ordering::Release);
            VEH_REAR_MULTS[i].store(1.0f32.to_bits(), Ordering::Release);
            VEH_ADDRS[i].store(0, Ordering::Release);
        }
    }
}

/// Sets both front and rear tire grip multipliers for `veh` (`1.0` = stock/normal).
pub fn set(veh: usize, mult: f32) -> bool {
    set_axles(veh, Some(mult), Some(mult))
}

/// Sets only the front tire grip multiplier for `veh` (`1.0` = stock/normal).
pub fn set_front(veh: usize, mult: f32) -> bool {
    set_axles(veh, Some(mult), None)
}

/// Sets only the rear tire grip multiplier for `veh` (`1.0` = stock/normal).
pub fn set_rear(veh: usize, mult: f32) -> bool {
    set_axles(veh, None, Some(mult))
}

/// Current `(front, rear)` tire grip multipliers for `veh` (`(1.0, 1.0)` when unmodified).
pub fn get_axles(veh: usize) -> (f32, f32) {
    if !plausible(veh) {
        return (1.0, 1.0);
    }
    for i in 0..SLOTS {
        if VEH_ADDRS[i].load(Ordering::Acquire) == veh {
            let f = f32::from_bits(VEH_FRONT_MULTS[i].load(Ordering::Acquire));
            let r = f32::from_bits(VEH_REAR_MULTS[i].load(Ordering::Acquire));
            return (
                if f.is_finite() && f > 0.0 { f } else { 1.0 },
                if r.is_finite() && r > 0.0 { r } else { 1.0 },
            );
        }
    }
    (1.0, 1.0)
}

/// Current front tire grip multiplier for `veh` (`1.0` when unmodified).
pub fn get_front(veh: usize) -> f32 {
    get_axles(veh).0
}

/// Current rear tire grip multiplier for `veh` (`1.0` when unmodified).
pub fn get_rear(veh: usize) -> f32 {
    get_axles(veh).1
}

/// Current tire grip multiplier for `veh` (`1.0` when unmodified).
pub fn get(veh: usize) -> f32 {
    get_axles(veh).0
}

#[inline]
fn lookup(veh: usize) -> Option<(f32, f32)> {
    for i in 0..SLOTS {
        if VEH_ADDRS[i].load(Ordering::Relaxed) == veh {
            let f = f32::from_bits(VEH_FRONT_MULTS[i].load(Ordering::Relaxed));
            let r = f32::from_bits(VEH_REAR_MULTS[i].load(Ordering::Relaxed));
            let f = if f.is_finite() && f > 0.0 { f } else { 1.0 };
            let r = if r.is_finite() && r > 0.0 { r } else { 1.0 };
            if (f - 1.0).abs() > 1e-4 || (r - 1.0).abs() > 1e-4 {
                return Some((f, r));
            }
            return None;
        }
    }
    None
}

#[inline]
fn wheel_is_front(index: usize, count: usize, wheel_id: u32) -> bool {
    if count == 2 {
        index == 0
    } else {
        wheel_id < 2
    }
}

extern "C" fn hooked(phys: usize, veh: usize, wheels_comp: usize, dt: f32) {
    let t = TRAMPOLINE.load(Ordering::Acquire);
    if t != 0 {
        let original: extern "C" fn(usize, usize, usize, f32) = unsafe { core::mem::transmute(t) };
        original(phys, veh, wheels_comp, dt);
    }
    if !ACTIVE.load(Ordering::Relaxed) || veh < 0x1_0000 || !plausible(wheels_comp) {
        return;
    }
    let Some((front_mult, rear_mult)) = lookup(veh) else { return };
    unsafe {
        let count = rd::<i32>(wheels_comp + WHEELS_COUNT);
        let ptr = rd::<usize>(wheels_comp + WHEELS_PTR);
        if (1..=16).contains(&count) && plausible(ptr) {
            let total = count as usize;
            for i in 0..total {
                let wheel = rd::<usize>(ptr + i * 8);
                if plausible(wheel) {
                    let wheel_id = rd::<u32>(wheel + WHEEL_ID_OFF);
                    let mult = if wheel_is_front(i, total, wheel_id) { front_mult } else { rear_mult };
                    if (mult - 1.0).abs() > 1e-4 {
                        let base = rd::<f32>(wheel + WHEEL_GRIP_MULT);
                        if base.is_finite() && base > 0.0 {
                            wr::<f32>(wheel + WHEEL_GRIP_MULT, (base * mult).clamp(0.05, 8.0));
                        }
                    }
                }
            }
        }
    }
}

#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
mod imp {
    use super::*;
    use crate::win32::{self, PAGE_EXECUTE_READWRITE};
    use alloc::format;
    use alloc::string::String;
    use core::ffi::c_void;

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

    unsafe fn is_trampoline(t: usize, entry: usize) -> bool {
        let need = PROLOGUE + RELAY.len() + 8;
        if t == 0 || !crate::sys::query(t).is_some_and(|r| r.readable() && r.base.saturating_add(r.size) >= t + need) {
            return false;
        }
        let moved = core::slice::from_raw_parts(t as *const u8, PROLOGUE);
        let jmp = core::slice::from_raw_parts((t + PROLOGUE) as *const u8, RELAY.len());
        let back = core::ptr::read_unaligned((t + PROLOGUE + TARGET_AT) as *const u64) as usize;
        moved == PROLOGUE_BYTES && jmp == RELAY && back == entry + PROLOGUE
    }

    pub unsafe fn install() -> Result<(), String> {
        if crate::link::game_timestamp() != 0x6af7_83d4 {
            return Err(String::from("unsupported game build"));
        }
        let base = crate::hooks::game_base();
        if base == 0 {
            return Err(String::from("not linked"));
        }
        let entry = base + WHEEL_TRACTION_STEP_RVA as usize;
        let head = core::slice::from_raw_parts(entry as *const u8, PROLOGUE);
        if head == PROLOGUE_BYTES {
            let t = crate::hooks::detour_prologue(
                base,
                crate::hooks::game_size(),
                WHEEL_TRACTION_STEP_RVA,
                &PROLOGUE_BYTES,
                hooked as *const c_void,
                Some(&TRAMPOLINE),
            )?;
            return if t.is_some() {
                Ok(())
            } else {
                Err(String::from("the function was changed by someone else"))
            };
        }
        if head[..RELAY.len()] == RELAY {
            let current = core::ptr::read_unaligned((entry + TARGET_AT) as *const u64) as usize;
            if is_trampoline(current, entry) {
                TRAMPOLINE.store(current, Ordering::Release);
                return set_entry_target(entry, hooked as *const () as usize);
            }
            return Err(format!("the function already jumps to {current:#x}, not a trampoline of ours"));
        }
        Err(String::from("the function's code isn't what this build has"))
    }

    pub fn uninstall() {
        ACTIVE.store(false, Ordering::Release);
        for i in 0..SLOTS {
            VEH_ADDRS[i].store(0, Ordering::Release);
            VEH_FRONT_MULTS[i].store(1.0f32.to_bits(), Ordering::Release);
            VEH_REAR_MULTS[i].store(1.0f32.to_bits(), Ordering::Release);
        }
        let t = TRAMPOLINE.load(Ordering::Acquire);
        let base = crate::hooks::game_base();
        if t != 0 && base != 0 {
            let entry = base + WHEEL_TRACTION_STEP_RVA as usize;
            let _ = unsafe { set_entry_target(entry, t) };
        }
    }
}

#[cfg(not(all(target_os = "windows", target_arch = "x86_64")))]
mod imp {
    use alloc::string::String;

    pub unsafe fn install() -> Result<(), String> {
        let _ = super::hooked as extern "C" fn(usize, usize, usize, f32);
        Err(String::from("no game on this platform"))
    }

    pub fn uninstall() {
        super::ACTIVE.store(false, core::sync::atomic::Ordering::Release);
    }
}

pub use imp::uninstall;
