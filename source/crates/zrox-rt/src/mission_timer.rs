//! Freezing mission timers.
//!
//! A story mission's countdowns are worked out from GET_GAME_TIMER, the script command that gives
//! milliseconds of game time: a mission stores the time it started and compares that with the
//! time now. While the freeze is on, this detour of that command ([`g::GET_GAME_TIMER`]) keeps
//! handing the scripts it covers the time they saw when the freeze began, so every countdown and
//! deadline in them stands still. When the freeze ends, those scripts go on from that same value:
//! the time spent frozen never reaches them, so no timer jumps.
//!
//! Two clocks keep scripts consistent with each other:
//!
//! * the **mission** clock, read by every script that is (or links) the story mission-flow
//!   controller ([`crate::script::MISSION_CONTROLLER`]), found again every
//!   [`REFRESH_MS`] by [`refresh`];
//! * the **other** clock, read by every other script. It is held only with [`set_all_scripts`]
//!   on, for a timer that is kept outside the mission's own scripts.
//!
//! A script always reads the same clock, so its time never runs backwards. The game's own code
//! (outside scripts), the runtime's own calls and the game's clock of day are never touched.
//! Once no mission script runs and the freeze is off, the mission clock goes back to the game's
//! own time, so the next mission starts on it.
//!
//! The detour goes in front of any hook already on the command (the runtime's own script tick
//! rides on it when x3GPS has PLAYER_PED_ID; x3GPS may hook it too) and calls on to it.
//! [`uninstall`] points the command back where it jumped before, if it still jumps here.

use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};

#[allow(unused_imports)]
use zrox_layout::game as g;

/// How often [`refresh`] looks for the mission's scripts again.
pub const REFRESH_MS: u64 = 500;
/// The most mission scripts followed at once.
pub const MAX_SCRIPTS: usize = 16;
/// The bytes the detour moves: `push rsi; sub rsp, 0x20; cmp dword [rcx+0x10], 0; mov rsi, rcx;
/// js +0x14` (the short jump is rewritten in the trampoline).
const PROLOGUE: usize = 14;

/// A script clock: game time as one group of scripts sees it.
///
/// `offset` is the frozen time taken out so far; `held` is the value handed out while frozen.
/// All arithmetic wraps, like the game's own 32-bit millisecond counter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Clock {
    offset: u32,
    held: Option<u32>,
}

impl Clock {
    /// The game's own time: nothing held, nothing taken out.
    pub const NEUTRAL: Clock = Clock { offset: 0, held: None };

    /// The time to hand a script for the game's time `real`, frozen or not. The first read after
    /// the freeze begins fixes the held value; the first after it ends takes the frozen span out.
    pub fn read(&mut self, real: u32, frozen: bool) -> u32 {
        match (frozen, self.held) {
            (true, Some(v)) => v,
            (true, None) => {
                let v = real.wrapping_sub(self.offset);
                self.held = Some(v);
                v
            }
            (false, Some(v)) => {
                self.offset = real.wrapping_sub(v);
                self.held = None;
                v
            }
            (false, None) => real.wrapping_sub(self.offset),
        }
    }

    /// How much game time these scripts have been kept from seeing, as of the game's time `real`.
    pub fn taken_out(&self, real: u32) -> u32 {
        match self.held {
            Some(v) => real.wrapping_sub(v),
            None => self.offset,
        }
    }

    /// Whether it shows the game's own time (nothing held, nothing taken out).
    pub fn is_neutral(&self) -> bool {
        *self == Self::default()
    }
}

/// A value behind a spin lock (held for a few instructions; no allocation, no waiting inside).
struct Spin<T> {
    busy: AtomicBool,
    value: UnsafeCell<T>,
}

// SAFETY: every access goes through `with`, which holds `busy` for its whole duration.
unsafe impl<T: Send> Sync for Spin<T> {}

impl<T> Spin<T> {
    const fn new(value: T) -> Self {
        Self { busy: AtomicBool::new(false), value: UnsafeCell::new(value) }
    }

    fn with<R>(&self, f: impl FnOnce(&mut T) -> R) -> R {
        while self.busy.compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed).is_err() {
            core::hint::spin_loop();
        }
        // SAFETY: `busy` is ours until the store below.
        let r = f(unsafe { &mut *self.value.get() });
        self.busy.store(false, Ordering::Release);
        r
    }
}

/// The game's own command code (the moved prologue, then a jump back; 0: not installed).
static TRAMPOLINE: AtomicUsize = AtomicUsize::new(0);
/// Whether timers are frozen.
static FROZEN: AtomicBool = AtomicBool::new(false);
/// Whether the freeze also holds every other script's clock.
static ALL_SCRIPTS: AtomicBool = AtomicBool::new(false);
/// Whether the detour has anything to do (a freeze on, or a clock not back to the game's time).
static ENGAGED: AtomicBool = AtomicBool::new(false);
/// The mission's script ids (0: free slot). An id keeps its slot while it runs.
static MISSION: [AtomicU32; MAX_SCRIPTS] = [const { AtomicU32::new(0) }; MAX_SCRIPTS];
/// When [`refresh`] last looked.
static LAST_REFRESH: AtomicU64 = AtomicU64::new(0);
/// Whether the other scripts' clock was ever held (until then they get the game's time unlocked).
static OTHER_TOUCHED: AtomicBool = AtomicBool::new(false);
/// The last game time a script was handed out from, for [`status`] outside a script.
static LAST_REAL: AtomicU32 = AtomicU32::new(0);

static MISSION_CLOCK: Spin<Clock> = Spin::new(Clock::NEUTRAL);
static OTHER_CLOCK: Spin<Clock> = Spin::new(Clock::NEUTRAL);

/// The command context's first fields: `{args*, ret*, argc}`. A negative `argc` is the game asking
/// the command for its hash (no script is running it).
#[repr(C)]
struct Ctx {
    args: usize,
    ret: usize,
    argc: i32,
}

/// What the freeze is doing, for a menu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Status {
    /// The detour is in place.
    pub installed: bool,
    pub frozen: bool,
    pub all_scripts: bool,
    /// Mission scripts running now.
    pub mission_scripts: usize,
    /// Game time the mission's scripts have been kept from seeing so far, in milliseconds.
    pub mission_ms_taken_out: u32,
}

fn is_mission(id: u32) -> bool {
    id != 0 && MISSION.iter().any(|s| s.load(Ordering::Acquire) == id)
}

extern "C" fn hooked(ctx: *mut Ctx) {
    let t = TRAMPOLINE.load(Ordering::Acquire);
    // SAFETY: the trampoline runs the game's own command code; it is set before the entry points here.
    let original: extern "C" fn(*mut Ctx) = unsafe { core::mem::transmute(t) };
    original(ctx);
    if !ENGAGED.load(Ordering::Acquire) || ctx.is_null() {
        return;
    }
    // SAFETY: the game passes its command context.
    let (argc, ret) = unsafe { ((*ctx).argc, (*ctx).ret) };
    if argc < 0 || ret == 0 || crate::script_tick::in_tick() {
        return; // the hash query, or the runtime's own call: the game's time
    }
    // SAFETY: inside a script command, in a verified game.
    let Some(id) = (unsafe { crate::script::current() }) else { return };
    let slot = ret as *mut u32;
    // SAFETY: the result slot the command just wrote its `i32` into.
    let real = unsafe { core::ptr::read_volatile(slot) };
    LAST_REAL.store(real, Ordering::Relaxed);
    let frozen = FROZEN.load(Ordering::Acquire);
    let shown = if is_mission(id) {
        MISSION_CLOCK.with(|c| c.read(real, frozen))
    } else {
        let hold = frozen && ALL_SCRIPTS.load(Ordering::Acquire);
        if hold {
            OTHER_TOUCHED.store(true, Ordering::Release);
        } else if !OTHER_TOUCHED.load(Ordering::Acquire) {
            return; // the other scripts' clock was never held: the game's time, without the lock
        }
        OTHER_CLOCK.with(|c| c.read(real, hold))
    };
    if shown != real {
        // SAFETY: as above.
        unsafe { core::ptr::write_volatile(slot, shown) };
    }
}

/// Puts `found` into the mission slots: ids still running keep their slot, ids gone free theirs,
/// new ids take free slots (in order, as many as fit). Pure, for the slot rule's tests.
pub fn merge_slots(slots: &mut [u32], found: &[u32]) {
    for s in slots.iter_mut() {
        if *s != 0 && !found.contains(s) {
            *s = 0;
        }
    }
    for &id in found {
        if id == 0 || slots.contains(&id) {
            continue;
        }
        match slots.iter_mut().find(|s| **s == 0) {
            Some(free) => *free = id,
            None => break,
        }
    }
}

fn store_mission(found: &[u32]) -> usize {
    let mut slots = [0u32; MAX_SCRIPTS];
    for (s, a) in slots.iter_mut().zip(&MISSION) {
        *s = a.load(Ordering::Acquire);
    }
    merge_slots(&mut slots, found);
    for (s, a) in slots.iter().zip(&MISSION) {
        a.store(*s, Ordering::Release);
    }
    slots.iter().filter(|&&s| s != 0).count()
}

/// Looks for the mission's scripts again (at most every [`REFRESH_MS`] unless `force`), and lets
/// the mission clock go back to the game's own time once no mission script runs and the freeze
/// is off. Call it from the runtime's tick; it does nothing before the detour is in place.
pub fn refresh(now_ms: u64, force: bool) {
    if TRAMPOLINE.load(Ordering::Acquire) == 0 {
        return;
    }
    if !force && now_ms.saturating_sub(LAST_REFRESH.load(Ordering::Acquire)) < REFRESH_MS {
        return;
    }
    LAST_REFRESH.store(now_ms, Ordering::Release);
    let found = crate::script::threads_linking(crate::script::MISSION_CONTROLLER);
    let running = store_mission(&found);
    if !FROZEN.load(Ordering::Acquire) {
        if running == 0 {
            MISSION_CLOCK.with(|c| *c = Clock::NEUTRAL);
        }
        let neutral = MISSION_CLOCK.with(|c| c.is_neutral()) && OTHER_CLOCK.with(|c| c.is_neutral());
        // Only a clock nobody reads differently from the game can stop being looked after.
        if neutral {
            ENGAGED.store(false, Ordering::Release);
        }
    }
}

/// Freezes (or lets go of) the mission's timers, installing the detour the first time.
pub fn set_frozen(on: bool, now_ms: u64) -> Result<(), alloc::string::String> {
    if on && TRAMPOLINE.load(Ordering::Acquire) == 0 {
        // SAFETY: called from the runtime's hook in a verified game.
        unsafe { imp::install()? };
    }
    if on {
        ENGAGED.store(true, Ordering::Release);
    }
    FROZEN.store(on, Ordering::Release);
    refresh(now_ms, true);
    Ok(())
}

/// Whether the freeze also holds every other script's timers (only while frozen).
pub fn set_all_scripts(on: bool) {
    ALL_SCRIPTS.store(on, Ordering::Release);
}

/// What the freeze is doing. `real` is the game's time now, if the caller has it.
pub fn status(real: Option<u32>) -> Status {
    let real = real.unwrap_or_else(|| LAST_REAL.load(Ordering::Relaxed));
    Status {
        installed: TRAMPOLINE.load(Ordering::Acquire) != 0,
        frozen: FROZEN.load(Ordering::Acquire),
        all_scripts: ALL_SCRIPTS.load(Ordering::Acquire),
        mission_scripts: MISSION.iter().filter(|s| s.load(Ordering::Acquire) != 0).count(),
        mission_ms_taken_out: MISSION_CLOCK.with(|c| c.taken_out(real)),
    }
}

#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
mod imp {
    use super::*;
    use crate::win32::{self, PAGE_EXECUTE_READWRITE};
    use alloc::format;
    use alloc::string::String;
    use core::ffi::c_void;

    /// `jmp qword ptr [rip + 0]` and where its target sits.
    const RELAY: [u8; 6] = [0xFF, 0x25, 0, 0, 0, 0];
    const TARGET_AT: usize = 6;

    fn prologue() -> &'static [u8] {
        &g::GET_GAME_TIMER.handler.bytes[..PROLOGUE]
    }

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

    fn ours() -> usize {
        hooked as *const () as usize
    }

    /// Detours GET_GAME_TIMER. When the command already jumps somewhere (the runtime's own script
    /// tick rides on it when another mod has PLAYER_PED_ID, x3GPS may hook it, or a copy of this
    /// runtime loaded before left its trampoline there), the detour goes in front of that: the
    /// entry jumps here, and this calls on to where it jumped before, so every hook keeps running.
    ///
    /// # Safety
    /// Inside the hook, in a verified game.
    pub unsafe fn install() -> Result<(), String> {
        let base = crate::hooks::game_base();
        if base == 0 {
            return Err(String::from("not linked"));
        }
        let rva = g::GET_GAME_TIMER.handler.rva;
        let entry = base + rva as usize;
        let head = core::slice::from_raw_parts(entry as *const u8, PROLOGUE);
        if head == prologue() {
            let t = crate::hooks::detour_prologue_short_jcc(
                base,
                crate::hooks::game_size(),
                rva,
                prologue(),
                hooked as *const c_void,
                Some(&TRAMPOLINE),
            )?;
            if t.is_none() {
                return Err(String::from("the game timer command was changed by someone else"));
            }
            crate::log!("freeze mission timers: GET_GAME_TIMER detoured");
            return Ok(());
        }
        if head[..RELAY.len()] == RELAY {
            let current = core::ptr::read_unaligned((entry + TARGET_AT) as *const u64) as usize;
            if current == ours() {
                return Ok(()); // already in front
            }
            if !crate::sys::query(current).is_some_and(|r| r.executable()) {
                return Err(format!("the game timer command jumps to {current:#x}, which isn't code"));
            }
            // Calls on to the previous hook (or trampoline) from now on; set before the entry moves.
            TRAMPOLINE.store(current, Ordering::Release);
            set_entry_target(entry, ours())?;
            crate::log!("freeze mission timers: GET_GAME_TIMER detoured in front of the hook at {current:#x}");
            return Ok(());
        }
        Err(String::from("the game timer command's code isn't what this build has (another mod changed it)"))
    }

    /// Stops freezing and, if the entry still jumps here, points it back where it jumped before
    /// (the game's own code through the trampoline, or the hook this one went in front of). If a
    /// later hook went in front of this one, the entry is left alone: this code stays mapped and,
    /// with the freeze off, only calls on.
    pub fn uninstall() {
        FROZEN.store(false, Ordering::Release);
        ENGAGED.store(false, Ordering::Release);
        let t = TRAMPOLINE.load(Ordering::Acquire);
        let base = crate::hooks::game_base();
        if t != 0 && base != 0 {
            let entry = base + g::GET_GAME_TIMER.handler.rva as usize;
            // SAFETY: the command's entry in the mapped image; read only to check it is ours.
            let points_here = unsafe {
                let head = core::slice::from_raw_parts(entry as *const u8, RELAY.len());
                head == RELAY && core::ptr::read_unaligned((entry + TARGET_AT) as *const u64) as usize == ours()
            };
            if points_here {
                // SAFETY: our own detour's entry; what it jumped to before stays mapped.
                let _ = unsafe { set_entry_target(entry, t) };
            }
        }
    }
}

#[cfg(not(all(target_os = "windows", target_arch = "x86_64")))]
mod imp {
    use alloc::string::String;

    /// # Safety
    /// Never unsafe here: there is no game.
    pub unsafe fn install() -> Result<(), String> {
        let _ = super::hooked as extern "C" fn(*mut super::Ctx);
        Err(String::from("no game on this platform"))
    }

    pub fn uninstall() {
        super::FROZEN.store(false, core::sync::atomic::Ordering::Release);
        super::ENGAGED.store(false, core::sync::atomic::Ordering::Release);
    }
}

pub use imp::uninstall;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frozen_clock_holds_then_goes_on_from_where_it_stopped() {
        let mut c = Clock::default();
        assert_eq!(c.read(1_000, false), 1_000, "untouched before any freeze");
        assert_eq!(c.read(1_200, true), 1_200, "the first frozen read fixes the value");
        assert_eq!(c.read(5_000, true), 1_200);
        assert_eq!(c.read(61_200, true), 1_200, "a minute later, still held");
        assert_eq!(c.taken_out(61_200), 60_000);
        assert_eq!(c.read(61_300, false), 1_200, "the first read after the freeze carries on from it");
        assert_eq!(c.read(61_400, false), 1_300, "then time runs again at its own pace");
        assert_eq!(c.taken_out(70_000), 60_100);
        assert!(!c.is_neutral());
    }

    #[test]
    fn freezes_add_up_and_time_never_runs_backwards() {
        let mut c = Clock::default();
        let mut last = 0u32;
        let mut real = 10u32;
        for round in 0..5 {
            for step in 0..20 {
                real += 16;
                let frozen = (step / 10) % 2 == round % 2;
                let v = c.read(real, frozen);
                assert!(v >= last, "went back from {last} to {v}");
                last = v;
            }
        }
        assert_eq!(last.wrapping_add(c.taken_out(real)), real, "what was shown plus what was taken out is the game's time");
    }

    #[test]
    fn wraps_like_the_game_counter() {
        let mut c = Clock::default();
        assert_eq!(c.read(u32::MAX - 10, true), u32::MAX - 10);
        assert_eq!(c.read(20, false), u32::MAX - 10, "the game counter wrapped while frozen");
        assert_eq!(c.read(30, false), u32::MAX);
        assert_eq!(c.read(31, false), 0, "and the shown time wraps the same way");
    }

    #[test]
    fn mission_scripts_keep_their_slots() {
        let mut slots = [0u32; 4];
        merge_slots(&mut slots, &[7, 9]);
        assert_eq!(slots, [7, 9, 0, 0]);
        merge_slots(&mut slots, &[9, 11]);
        assert_eq!(slots, [11, 9, 0, 0], "9 stays where it was; 11 takes the slot 7 left");
        merge_slots(&mut slots, &[9, 11, 12, 13, 14]);
        assert_eq!(slots, [11, 9, 12, 13], "new ids take free slots, extras wait");
        merge_slots(&mut slots, &[13, 14, 9, 11]);
        assert_eq!(slots, [11, 9, 14, 13], "the order found in never moves a running id");
        merge_slots(&mut slots, &[]);
        assert_eq!(slots, [0; 4]);
        merge_slots(&mut slots, &[0, 5]);
        assert_eq!(slots, [5, 0, 0, 0], "id 0 is never a script");
    }

    #[test]
    fn spin_cell_hands_out_the_value() {
        let s = Spin::new(Clock::default());
        assert_eq!(s.with(|c| c.read(5, true)), 5);
        assert_eq!(s.with(|c| c.read(9, true)), 5);
    }
}
