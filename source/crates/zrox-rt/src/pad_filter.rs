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

/// A controller as the game's GameInput has it: buttons in GameInput's bits, triggers 0 to 1, sticks -1 to 1
/// (up is positive).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pad {
    pub buttons: u32,
    /// Left trigger, right trigger, left stick X and Y, right stick X and Y.
    pub axes: [f32; 6],
}

impl Pad {
    /// The buttons in XInput's bits (`wButtons`).
    pub fn xinput_buttons(&self) -> u16 {
        const BITS: [(u32, u16); 14] = [
            (0x0001, 0x0010), (0x0002, 0x0020), (0x0004, 0x1000), (0x0008, 0x2000), (0x0010, 0x4000),
            (0x0020, 0x8000), (0x0040, 0x0001), (0x0080, 0x0002), (0x0100, 0x0004), (0x0200, 0x0008),
            (0x0400, 0x0100), (0x0800, 0x0200), (0x1000, 0x0040), (0x2000, 0x0080),
        ];
        BITS.iter().filter(|(bit, _)| self.buttons & bit != 0).fold(0, |all, (_, x)| all | x)
    }

    /// The pad as an `XINPUT_GAMEPAD`: buttons, the triggers, the sticks.
    pub fn xinput(&self) -> (u16, [u8; 2], [i16; 4]) {
        let [lt, rt, lx, ly, rx, ry] = self.axes;
        let trigger = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u8;
        let stick = |v: f32| (v.clamp(-1.0, 1.0) * 32767.0) as i16;
        (self.xinput_buttons(), [trigger(lt), trigger(rt)], [stick(lx), stick(ly), stick(rx), stick(ry)])
    }
}

/// How old the last reading may be (ms).
const PAD_FRESH_MS: u64 = 250;
/// The last reading's words, as GameInput gives them: the buttons, then [`Pad::axes`].
static READING: [AtomicU32; 7] = [const { AtomicU32::new(0) }; 7];
/// When it was taken (0: there is none, or it may be the keyboard's).
static READING_AT: AtomicU64 = AtomicU64::new(0);

/// Keeps what an update read for [`pad`]: `buttons` as [`update`] or the loader gave them, `sticks` when
/// they are [`update`]'s. While a key or mouse button is down nothing is kept: some runners play the
/// keyboard and mouse to the game as a controller.
pub fn note(buttons: Option<u32>, sticks: bool, keyboard: bool, now_ms: u64) {
    let Some(buttons) = buttons.filter(|_| !keyboard) else {
        READING_AT.store(0, Ordering::Release);
        return;
    };
    READING[0].store(buttons, Ordering::Relaxed);
    if !sticks {
        for word in &READING[1..] {
            word.store(0, Ordering::Relaxed);
        }
    }
    READING_AT.store(now_ms.max(1), Ordering::Release);
}

/// The controller the game itself reads, which may be one XInput has nothing of (a PlayStation controller,
/// or whatever a runner hands over). `None`: there is none, or it was read too long ago. `filtered`: as the
/// game gets it, without what the menu keeps from it.
pub fn pad(now_ms: u64, filtered: bool) -> Option<Pad> {
    let at = READING_AT.load(Ordering::Acquire);
    if at == 0 || now_ms.saturating_sub(at) > PAD_FRESH_MS {
        return None;
    }
    let word = |i: usize| READING[i].load(Ordering::Relaxed);
    let raw = word(0);
    let axis = |i: usize| {
        let v = f32::from_bits(word(i));
        if v.is_finite() { v } else { 0.0 }
    };
    Some(Pad {
        buttons: if filtered { filter_buttons(raw, MODE.load(Ordering::Acquire)) } else { raw },
        axes: [axis(1), axis(2), axis(3), axis(4), axis(5), axis(6)],
    })
}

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
    READING_AT.store(0, Ordering::Release);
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
        sys::can_read(addr, len)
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
        if !ok {
            return None;
        }
        for (word, &now) in READING.iter().zip(&raw).skip(1) {
            word.store(now, Ordering::Relaxed);
        }
        Some(raw[0])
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

/// The tests that use the one reading there is take turns.
#[cfg(test)]
static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(all(test, target_os = "windows", target_arch = "x86_64"))]
mod reading_tests {
    use super::*;

    static NOW: crate::sys::Mutex<[u32; 7]> = crate::sys::Mutex::new([0; 7]);

    unsafe extern "system" fn state(_: *mut c_void, out: *mut u32) -> bool {
        core::ptr::copy_nonoverlapping(NOW.lock().as_ptr(), out, 7);
        true
    }
    unsafe extern "system" fn release(_: *mut c_void) -> u32 {
        1
    }
    static READING_TABLE: [AtomicUsize; 23] = [const { AtomicUsize::new(0) }; 23];
    static READING_OBJECT: AtomicUsize = AtomicUsize::new(0);
    unsafe extern "system" fn current(_: *mut c_void, kind: u32, _: *mut c_void, out: *mut *mut c_void) -> i32 {
        assert_eq!(kind, GAMEPAD_KIND);
        *out = &READING_OBJECT as *const _ as *mut c_void;
        0
    }
    static SERVICE_TABLE: [AtomicUsize; 5] = [const { AtomicUsize::new(0) }; 5];
    static SERVICE_OBJECT: AtomicUsize = AtomicUsize::new(0);

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LoadLibraryA(name: *const u8) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const u8) -> usize;
        fn VirtualAlloc(at: usize, size: usize, kind: u32, protect: u32) -> usize;
    }

    /// A game image that holds nothing but the imports the runtime uses.
    unsafe fn stand_in_game() {
        use zrox_layout::{Link, IMPORTS};
        let find = |name: &str| {
            let name = alloc::format!("{name}\0");
            [c"kernel32.dll", c"kernelbase.dll", c"ucrtbase.dll", c"vcruntime140.dll", c"user32.dll", c"psapi.dll"]
                .iter()
                .find_map(|dll| {
                    let module = LoadLibraryA(dll.as_ptr().cast());
                    Some(if module.is_null() { 0 } else { GetProcAddress(module, name.as_ptr()) }).filter(|&p| p != 0)
                })
                .unwrap_or(0)
        };
        LoadLibraryA(c"user32.dll".as_ptr().cast());
        LoadLibraryA(c"gdi32.dll".as_ptr().cast());
        LoadLibraryA(c"shell32.dll".as_ptr().cast());
        let base = VirtualAlloc(0, 0x0B06_D000, 0x3000, 4);
        assert_ne!(base, 0);
        for slot in zrox_layout::game::optional_imports(0x6af7_83d4).iter() {
            ((base + slot.rva as usize) as *mut usize).write_unaligned(find(slot.name));
        }
        let slots: &'static mut [usize] = alloc::vec![0usize; IMPORTS.len()].leak();
        let mut link = alloc::boxed::Box::new(Link::unlinked());
        for (i, (_, name)) in IMPORTS.iter().enumerate() {
            slots[i] = find(name);
            link.imports[i] = &slots[i] as *const usize as u64;
        }
        link.linked = 1;
        link.game_base = base as u64;
        link.game_timestamp = 0x6af7_83d4;
        crate::link::install(alloc::boxed::Box::leak(link));
    }

    /// The game's GameInput, played by a stand-in: what goes in comes out of `pad`, the game keeps getting it.
    #[test]
    fn a_pad_only_the_game_has_is_read() {
        let _turn = TURN.lock();
        unsafe { stand_in_game() };
        READING_TABLE[2].store(release as *const () as usize, Ordering::Relaxed);
        READING_TABLE[GAMEPAD_STATE_SLOT].store(state as *const () as usize, Ordering::Relaxed);
        READING_OBJECT.store(READING_TABLE.as_ptr() as usize, Ordering::Relaxed);
        SERVICE_TABLE[4].store(current as *const () as usize, Ordering::Relaxed);
        SERVICE_OBJECT.store(SERVICE_TABLE.as_ptr() as usize, Ordering::Relaxed);
        assert!(crate::win32::api().is_some());
        assert!(crate::sys::can_read(READING_TABLE.as_ptr() as usize, 23 * 8));
        assert!(crate::sys::query(state as *const () as usize).is_some_and(|r| r.executable()));
        SERVICE.store(&SERVICE_OBJECT as *const _ as usize, Ordering::Release);
        let f = |v: f32| v.to_bits();
        // RB + D-pad Left, triggers 0.25 / 1, left stick (-1, 0.5), right stick (0, -1).
        *NOW.lock() = [GI_RB | GI_DPAD_LEFT, f(0.25), f(1.0), f(-1.0), f(0.5), f(0.0), f(-1.0)];
        let now = crate::sys::now_ms();
        let buttons = update(false, false, now);
        assert_eq!(buttons, Some(GI_RB | GI_DPAD_LEFT));
        note(buttons, true, false, now);
        assert_eq!(pad(now, false).unwrap().xinput(), (0x0204, [63, 255], [-32767, 16383, 0, -32767]));
        // As the game gets it: D-pad Left is kept from it while RB is down.
        assert_eq!(pad(now, true).unwrap().xinput_buttons(), 0x0200);
        let get: unsafe extern "system" fn(*mut c_void, *mut u32) -> bool =
            unsafe { core::mem::transmute(READING_TABLE[GAMEPAD_STATE_SLOT].load(Ordering::Relaxed)) };
        let mut game = [0u32; 7];
        assert!(unsafe { get(&READING_OBJECT as *const _ as *mut c_void, game.as_mut_ptr()) });
        assert_eq!((game[0], game[2]), (GI_RB, f(1.0)));
        // The radio button alone.
        *NOW.lock() = [GI_DPAD_LEFT, 0, 0, 0, 0, 0, 0];
        let buttons = update(false, false, now + 16);
        note(buttons, true, false, now + 16);
        assert_eq!(pad(now + 16, false).unwrap().xinput_buttons(), 0x0004);
        uninstall();
        assert_eq!(pad(now + 16, false), None);
        assert_eq!(READING_TABLE[GAMEPAD_STATE_SLOT].load(Ordering::Relaxed), state as *const () as usize);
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

    #[test]
    fn keeps_the_pad_the_game_reads() {
        let _turn = TURN.lock();
        // D-pad Left + Y with the left stick up and the right trigger half in.
        for (word, value) in READING.iter().skip(1).zip([0.0f32, 0.5, 0.0, 1.0, 0.0, 0.0]) {
            word.store(value.to_bits(), Ordering::Relaxed);
        }
        note(Some(GI_DPAD_LEFT | GI_Y), true, false, 1000);
        let seen = pad(1100, false).unwrap();
        assert_eq!(seen.xinput(), (0x8004, [0, 127], [0, 32767, 0, 0]));
        assert_eq!(pad(1000 + PAD_FRESH_MS + 1, false), None);
        // Keys down: it may be the keyboard.
        note(Some(GI_DPAD_LEFT), true, true, 1200);
        assert_eq!(pad(1200, false), None);
        // Buttons alone, from the loader.
        note(Some(GI_RB), false, false, 1300);
        assert_eq!(pad(1300, false), Some(Pad { buttons: GI_RB, axes: [0.0; 6] }));
        note(None, false, false, 1400);
        assert_eq!(pad(1400, false), None);
    }

    const GI_A_TEST: u32 = 0x0004;
}
