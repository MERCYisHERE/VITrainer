//! GameInput `IGameInputReading::GetGamepadState` filter for VITrainer.
//!
//! Replaces `vise_core.dll`'s coarse `X|Y`-only menu mask with fine-grained button filtering:
//! - While typing (search/prompt): blocks all digital gamepad buttons.
//! - While the menu is open: passes through **Menu/Pause (`0x0001`)**, **X (`0x0010`)**,
//!   **Y (`0x0020`)**, and **L3/Horn (`0x1000`)**, plus all analog sticks and triggers, while
//!   blocking menu navigation buttons (D-pad, A, B, LB, RB, View, R3).
//! - While the menu is closed: whenever **RB (`0x0800`)** is held down, strips **D-pad Left
//!   (`0x0100`)** so pressing `RB + D-pad Left` to open/close VITrainer never toggles the
//!   vehicle's left turn signal. When RB is not held, D-pad Left passes through untouched.

use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};

const GAMEPAD_KIND: u32 = 0x4_0000;
const GAMEPAD_STATE_SLOT: usize = 22;

const GI_MENU: u32 = 0x0001;
const GI_X: u32 = 0x0010;
const GI_Y: u32 = 0x0020;
const GI_DPAD_LEFT: u32 = 0x0100;
const GI_RB: u32 = 0x0800;
const GI_L3: u32 = 0x1000;

/// Digital buttons allowed through to GTA VI while the mod menu is open.
pub const MENU_PASSTHROUGH: u32 = GI_MENU | GI_X | GI_Y | GI_L3;

const MODE_CLOSED: u32 = 0;
const MODE_OPEN: u32 = 1;
const MODE_TYPING: u32 = 2;

const MAX_HOOKS: usize = 8;
static HOOK_TABLES: [AtomicUsize; MAX_HOOKS] = [const { AtomicUsize::new(0) }; MAX_HOOKS];
static HOOK_ORIGINALS: [AtomicUsize; MAX_HOOKS] = [const { AtomicUsize::new(0) }; MAX_HOOKS];

static MODE: AtomicU32 = AtomicU32::new(MODE_CLOSED);
static ACTIVE_UNTIL: AtomicU64 = AtomicU64::new(0);
static SERVICE: AtomicUsize = AtomicUsize::new(0);
static NEXT_PROBE: AtomicU64 = AtomicU64::new(0);
static FAULTED: AtomicBool = AtomicBool::new(false);

/// Filters raw GameInput button bits according to the current menu mode.
#[inline]
pub fn filter_buttons(buttons: u32, mode: u32) -> u32 {
    match mode {
        MODE_TYPING => 0,
        MODE_OPEN => buttons & MENU_PASSTHROUGH,
        _ => {
            if buttons & GI_RB != 0 {
                buttons & !GI_DPAD_LEFT
            } else {
                buttons
            }
        }
    }
}

/// Refreshes the filter heartbeat and mode (`open`, `typing`), installing the GameInput vtable
/// filter once the game has created a gamepad reading. Returns the raw unfiltered button mask
/// when available directly from GameInput.
pub fn update(open: bool, typing: bool, now_ms: u64) -> Option<u32> {
    let mode = if typing {
        MODE_TYPING
    } else if open {
        MODE_OPEN
    } else {
        MODE_CLOSED
    };
    MODE.store(mode, Ordering::Release);
    ACTIVE_UNTIL.store(now_ms.saturating_add(300), Ordering::Release);
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        if FAULTED.load(Ordering::Relaxed) {
            return None;
        }
        unsafe { imp::poll_and_install(now_ms) }
    }
    #[cfg(not(all(target_os = "windows", target_arch = "x86_64")))]
    {
        let _ = (GAMEPAD_KIND, GAMEPAD_STATE_SLOT, c_void::from);
        None
    }
}

/// Disables filtering and restores every hooked `IGameInputReading` vtable slot if still ours.
pub fn uninstall() {
    ACTIVE_UNTIL.store(0, Ordering::Release);
    MODE.store(MODE_CLOSED, Ordering::Release);
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    unsafe {
        imp::uninstall();
    }
}

#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
mod imp {
    use super::*;
    use crate::sys;
    use crate::win32::{self, PAGE_READWRITE};

    type PadCreate = unsafe extern "system" fn(*mut *mut c_void) -> i32;
    type PadReading = unsafe extern "system" fn(*mut c_void, u32, *mut c_void, *mut *mut c_void) -> i32;
    type PadRelease = unsafe extern "system" fn(*mut c_void) -> u32;
    type PadState = unsafe extern "system" fn(*mut c_void, *mut u32) -> bool;

    fn readable(addr: usize, len: usize) -> bool {
        addr >= 0x1_0000
            && sys::query(addr).is_some_and(|r| r.readable() && addr.saturating_add(len) <= r.base.saturating_add(r.size))
    }

    fn executable(addr: usize) -> bool {
        addr >= 0x1_0000
            && sys::query(addr).is_some_and(|r| r.executable() && r.readable())
    }

    fn find_original(table: usize) -> Option<PadState> {
        for i in 0..MAX_HOOKS {
            if HOOK_TABLES[i].load(Ordering::Acquire) == table {
                let f = HOOK_ORIGINALS[i].load(Ordering::Relaxed);
                if f != 0 {
                    return Some(unsafe { core::mem::transmute::<usize, PadState>(f) });
                }
            }
        }
        None
    }

    unsafe extern "system" fn hooked_gamepad_state(self_ptr: *mut c_void, state: *mut u32) -> bool {
        if self_ptr.is_null() {
            return false;
        }
        let table = *(self_ptr as *const usize);
        let Some(orig) = find_original(table) else {
            return false;
        };
        if !orig(self_ptr, state) {
            return false;
        }
        if !state.is_null() && sys::now_ms() < ACTIVE_UNTIL.load(Ordering::Acquire) {
            let buttons = *state;
            *state = filter_buttons(buttons, MODE.load(Ordering::Acquire));
        }
        true
    }

    unsafe fn title_gamepad_create() -> Option<PadCreate> {
        let base = crate::hooks::game_base();
        if base == 0 || crate::link::game_timestamp() != 0x6af7_83d4 {
            return None;
        }
        // Same verified GameInput.dll IAT descriptor used by core_dll.cpp (`0x06791DD4`).
        let desc = base + 0x0679_1DD4;
        if !readable(desc, 20) {
            return None;
        }
        let orig_first_thunk = core::ptr::read_unaligned(desc as *const u32);
        let name_rva = core::ptr::read_unaligned((desc + 12) as *const u32);
        let first_thunk = core::ptr::read_unaligned((desc + 16) as *const u32);
        if name_rva != 0x0679_8B45 || first_thunk != 0x0679_3F10 || orig_first_thunk != 0x0679_2A98 {
            return None;
        }
        let name_addr = base + name_rva as usize;
        let expected = b"GameInput.dll\0";
        if !readable(name_addr, expected.len())
            || core::slice::from_raw_parts(name_addr as *const u8, expected.len()) != expected
        {
            return None;
        }
        let thunk_addr = base + first_thunk as usize;
        if !readable(thunk_addr, 8) {
            return None;
        }
        let target = core::ptr::read_unaligned(thunk_addr as *const usize);
        if !executable(target) || (target >= base && target < base + 0x0B06_D000) {
            return None;
        }
        Some(core::mem::transmute::<usize, PadCreate>(target))
    }

    unsafe fn install_on_vtable(table: usize, current: usize) -> bool {
        let Some(api) = win32::api() else {
            return false;
        };
        let hook_fn = hooked_gamepad_state as *const () as usize;
        if current == hook_fn {
            return true;
        }
        for i in 0..MAX_HOOKS {
            if HOOK_TABLES[i].load(Ordering::Relaxed) != 0 {
                continue;
            }
            let slot_ptr = (table + GAMEPAD_STATE_SLOT * core::mem::size_of::<usize>()) as *mut usize;
            let mut old_prot = 0u32;
            if (api.virtual_protect)(slot_ptr as *const c_void, 8, PAGE_READWRITE, &mut old_prot) == 0 {
                return false;
            }
            HOOK_ORIGINALS[i].store(current, Ordering::Relaxed);
            HOOK_TABLES[i].store(table, Ordering::Release);
            let slot_atomic = &*(slot_ptr as *const AtomicUsize);
            let ok = slot_atomic
                .compare_exchange(current, hook_fn, Ordering::AcqRel, Ordering::Acquire)
                .is_ok();
            let mut ignored = 0u32;
            (api.virtual_protect)(slot_ptr as *const c_void, 8, old_prot, &mut ignored);
            if ok {
                crate::log::write("pad filter: installed GameInput Pause/Horn/RB-turn-signal filter");
                return true;
            }
            HOOK_TABLES[i].store(0, Ordering::Release);
            HOOK_ORIGINALS[i].store(0, Ordering::Relaxed);
            return false;
        }
        false
    }

    pub unsafe fn poll_and_install(now_ms: u64) -> Option<u32> {
        let mut service = SERVICE.load(Ordering::Acquire);
        if service == 0 {
            if now_ms < NEXT_PROBE.load(Ordering::Relaxed) {
                return None;
            }
            NEXT_PROBE.store(now_ms.saturating_add(1500), Ordering::Relaxed);
            let create = title_gamepad_create()?;
            let mut ptr: *mut c_void = core::ptr::null_mut();
            if create(&mut ptr) < 0 || ptr.is_null() {
                return None;
            }
            service = ptr as usize;
            SERVICE.store(service, Ordering::Release);
        }
        if !readable(service, 8) {
            FAULTED.store(true, Ordering::Relaxed);
            return None;
        }
        let vtbl = *(service as *const usize);
        if !readable(vtbl, 5 * 8) {
            FAULTED.store(true, Ordering::Relaxed);
            return None;
        }
        let get_current: PadReading = core::mem::transmute(*((vtbl + 4 * 8) as *const usize));
        let mut reading: *mut c_void = core::ptr::null_mut();
        if get_current(service as *mut c_void, GAMEPAD_KIND, core::ptr::null_mut(), &mut reading) < 0
            || reading.is_null()
        {
            return None;
        }
        let r_addr = reading as usize;
        if !readable(r_addr, 8) {
            return None;
        }
        let r_vtbl = *(r_addr as *const usize);
        if !readable(r_vtbl, (GAMEPAD_STATE_SLOT + 1) * 8) {
            return None;
        }
        let release: PadRelease = core::mem::transmute(*((r_vtbl + 2 * 8) as *const usize));
        let orig = match find_original(r_vtbl) {
            Some(f) => f,
            None => {
                let current = *((r_vtbl + GAMEPAD_STATE_SLOT * 8) as *const usize);
                if !executable(current) || !install_on_vtable(r_vtbl, current) {
                    release(reading);
                    return None;
                }
                core::mem::transmute::<usize, PadState>(current)
            }
        };
        let mut raw = [0u32; 7];
        let ok = orig(reading, raw.as_mut_ptr());
        release(reading);
        ok.then_some(raw[0])
    }

    pub unsafe fn uninstall() {
        let Some(api) = win32::api() else {
            return;
        };
        let hook_fn = hooked_gamepad_state as *const () as usize;
        for i in 0..MAX_HOOKS {
            let table = HOOK_TABLES[i].load(Ordering::Acquire);
            let orig = HOOK_ORIGINALS[i].load(Ordering::Relaxed);
            if table == 0 || orig == 0 || !readable(table, (GAMEPAD_STATE_SLOT + 1) * 8) {
                continue;
            }
            let slot_ptr = (table + GAMEPAD_STATE_SLOT * core::mem::size_of::<usize>()) as *mut usize;
            let mut old_prot = 0u32;
            if (api.virtual_protect)(slot_ptr as *const c_void, 8, PAGE_READWRITE, &mut old_prot) != 0 {
                let slot_atomic = &*(slot_ptr as *const AtomicUsize);
                let _ = slot_atomic.compare_exchange(hook_fn, orig, Ordering::AcqRel, Ordering::Acquire);
                let mut ignored = 0u32;
                (api.virtual_protect)(slot_ptr as *const c_void, 8, old_prot, &mut ignored);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_rules_allow_pause_horn_and_block_rb_turn_signal() {
        // Menu open: Menu/Pause, X, Y, L3 pass through; D-pad/A/B/LB/RB/View/R3 are masked.
        assert_eq!(filter_buttons(0xFFFF, MODE_OPEN), GI_MENU | GI_X | GI_Y | GI_L3);
        // Typing: all buttons masked.
        assert_eq!(filter_buttons(0xFFFF, MODE_TYPING), 0);
        // Menu closed + RB held: D-pad Left stripped, RB and everything else kept.
        assert_eq!(filter_buttons(GI_RB | GI_DPAD_LEFT | GI_A_TEST, MODE_CLOSED), GI_RB | GI_A_TEST);
        // Menu closed + RB NOT held: D-pad Left passes through normally!
        assert_eq!(filter_buttons(GI_DPAD_LEFT, MODE_CLOSED), GI_DPAD_LEFT);
    }

    const GI_A_TEST: u32 = 0x0004;
}
