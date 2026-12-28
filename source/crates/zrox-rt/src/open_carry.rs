//! Legal Open Carry: nobody minds a gun that is only carried (`1.0.2.1`).
//!
//! What a gun does to the people around it is three events the game raises about whoever has it:
//! `EVENT_SHOCKING_VISIBLE_WEAPON` (in the hands, or on the back, shoulder or hip: `0x050ADEE0`,
//! run by every person for whom they look at), `EVENT_SHOCKING_WEAPON_DRAWN` and
//! `EVENT_SHOCKING_WEAPON_HOLSTERED`. Bystanders' fear, the crime a witness calls in and a patrol
//! stopping to have the gun put away (`CTaskPoliceConfront`) are all answers to those events, so an
//! event that is never raised has none of them.
//!
//! Two routines let every one of them through, and both have a "no" of their own to give back:
//! * `0x00DC0A70` `fn(flag, observer, event) -> bool`: does this person take notice of what they saw?
//! * `0x00F5E040` `fn(event, u32, bool) -> event`: tell everyone near; it files the crime as well.
//!
//! Aiming, shots, wounds, bodies and lit explosives are other events and stay as they are. So does
//! everything while the player is wanted.

use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};

use crate::engine::{plausible, rd};

const NOTICE_RVA: u32 = 0x00DC_0A70;
const RAISE_RVA: u32 = 0x00F5_E040;
/// `fn(event) -> CPed*`: the person an event is about.
const OWNER_RVA: u32 = 0x0524_5780;

/// `push rbx; sub rsp, 0x50; mov rax, r8`
const NOTICE_HEAD: [u8; 8] = [0x53, 0x48, 0x83, 0xec, 0x50, 0x4c, 0x89, 0xc0];
/// `push r15; push r14; push r12; push rsi; push rdi`
const RAISE_HEAD: [u8; 8] = [0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x56, 0x57];
/// `sub rsp, 0x28; mov rax, [rcx]; lea rdx, [rip + 0x82]; mov rax, [rax + 0x1c8]`
const OWNER_HEAD: [u8; 21] = [
    0x48, 0x83, 0xec, 0x28, 0x48, 0x8b, 0x01, 0x48, 0x8d, 0x15, 0x82, 0x00, 0x00, 0x00,
    0x48, 0x8b, 0x80, 0xc8, 0x01, 0x00, 0x00,
];

/// The event's number in the game's list of events.
const EVENT_TYPE: usize = 0x10;
const VISIBLE_WEAPON: u32 = 0xF5;
const WEAPON_DRAWN: u32 = 0xF7;
const WEAPON_HOLSTERED: u32 = 0x223;
/// `CEntity`'s archetype and the archetype's model key.
const ARCHETYPE: usize = 0x20;
const MODEL_KEY: usize = 0x60;

static ON: AtomicBool = AtomicBool::new(false);
static WANTED: AtomicBool = AtomicBool::new(false);
static OWNER: AtomicUsize = AtomicUsize::new(0);
/// Where the game keeps the player's `CPed*`.
static PLAYER: AtomicUsize = AtomicUsize::new(0);
static NOTICE_ORIGINAL: AtomicUsize = AtomicUsize::new(0);
static RAISE_ORIGINAL: AtomicUsize = AtomicUsize::new(0);
/// How many of each were kept quiet: seen, drawn, put away.
static QUIET: [AtomicU32; 3] = [const { AtomicU32::new(0) }; 3];
/// The other events about the player that people did take notice of, a bit per number.
static NOTICED: [AtomicU64; 16] = [const { AtomicU64::new(0) }; 16];

/// Which of the three carrying events a number is.
const fn carrying(event: u32) -> Option<usize> {
    match event {
        VISIBLE_WEAPON => Some(0),
        WEAPON_DRAWN => Some(1),
        WEAPON_HOLSTERED => Some(2),
        _ => None,
    }
}

/// Whether `event` is about the player, or about Jason or Lucia next to them.
unsafe fn about_us(event: usize) -> bool {
    let owner = OWNER.load(Ordering::Acquire);
    if owner == 0 {
        return false;
    }
    let owner: extern "C" fn(usize) -> usize = core::mem::transmute(owner);
    let ped = owner(event);
    if !plausible(ped) {
        return false;
    }
    if ped == rd::<usize>(PLAYER.load(Ordering::Relaxed)) {
        return true;
    }
    let archetype = rd::<usize>(ped + ARCHETYPE);
    plausible(archetype)
        && matches!(
            rd::<u64>(archetype + MODEL_KEY),
            crate::character_swap::LUCIA_KEY | crate::character_swap::JASON_KEY
        )
}

/// Whether nobody is to hear of `event`.
unsafe fn quiet(event: usize) -> bool {
    if !ON.load(Ordering::Relaxed) || WANTED.load(Ordering::Relaxed) || !plausible(event) {
        return false;
    }
    let Some(kind) = carrying(rd::<u32>(event + EVENT_TYPE)) else { return false };
    if !about_us(event) {
        return false;
    }
    QUIET[kind].fetch_add(1, Ordering::Relaxed);
    true
}

extern "C" fn notice(flag: u8, observer: usize, event: usize) -> u8 {
    if unsafe { quiet(event) } {
        return 0;
    }
    let original = NOTICE_ORIGINAL.load(Ordering::Acquire);
    if original == 0 {
        return 0;
    }
    let original: extern "C" fn(u8, usize, usize) -> u8 = unsafe { core::mem::transmute(original) };
    let taken = original(flag, observer, event);
    if taken != 0 && ON.load(Ordering::Relaxed) && plausible(event) {
        let number = unsafe { rd::<u32>(event + EVENT_TYPE) } as usize;
        if let Some(word) = NOTICED.get(number / 64) {
            let bit = 1u64 << (number % 64);
            if word.load(Ordering::Relaxed) & bit == 0 && unsafe { about_us(event) } {
                word.fetch_or(bit, Ordering::Relaxed);
            }
        }
    }
    taken
}

extern "C" fn raise(event: usize, how: u32, merge: u8) -> usize {
    if unsafe { quiet(event) } {
        return 0;
    }
    let original = RAISE_ORIGINAL.load(Ordering::Acquire);
    if original == 0 {
        return 0;
    }
    let original: extern "C" fn(usize, u32, u8) -> usize = unsafe { core::mem::transmute(original) };
    original(event, how, merge)
}

/// Turns it on or off. The routines are only changed the first time it is turned on.
pub fn set(on: bool) -> Result<(), alloc::string::String> {
    if on {
        // SAFETY: checked against this build's bytes before anything is written.
        unsafe { imp::install()? };
    }
    ON.store(on, Ordering::Release);
    Ok(())
}

pub fn enabled() -> bool {
    ON.load(Ordering::Acquire)
}

/// While the player is wanted people and police see the gun as the game has it.
pub fn set_wanted(wanted: bool) {
    WANTED.store(wanted, Ordering::Relaxed);
}

/// How many events were kept quiet since the last call: seen, drawn, put away.
pub fn take_quiet() -> [u32; 3] {
    core::array::from_fn(|i| QUIET[i].swap(0, Ordering::Relaxed))
}

/// The other events about the player that people took notice of, by number, a bit each.
pub fn noticed() -> [u64; 16] {
    core::array::from_fn(|i| NOTICED[i].load(Ordering::Relaxed))
}

#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
mod imp {
    use super::*;
    use crate::hooks::{self, AlignedDetour};
    use alloc::format;
    use alloc::string::String;
    use alloc::vec::Vec;
    use core::ffi::c_void;

    static HOOKS: crate::sys::Mutex<Vec<AlignedDetour>> = crate::sys::Mutex::new(Vec::new());

    unsafe fn has(base: usize, rva: u32, bytes: &[u8]) -> Result<(), String> {
        if core::slice::from_raw_parts((base + rva as usize) as *const u8, bytes.len()) == bytes {
            Ok(())
        } else {
            Err(format!("the code at {rva:#x} isn't what this build has (another mod?)"))
        }
    }

    pub unsafe fn install() -> Result<(), String> {
        let mut hooked = HOOKS.lock();
        if !hooked.is_empty() {
            return Ok(());
        }
        if crate::link::game_timestamp() != 0x6af7_83d4 {
            return Err(String::from("unsupported game build"));
        }
        let base = hooks::game_base();
        if base == 0 {
            return Err(String::from("not linked"));
        }
        // Everything is looked at before anything is written, so it is both or neither.
        has(base, OWNER_RVA, &OWNER_HEAD)?;
        has(base, NOTICE_RVA, &NOTICE_HEAD)?;
        has(base, RAISE_RVA, &RAISE_HEAD)?;
        PLAYER.store(base + zrox_layout::game::LOCAL_PLAYER_PED as usize, Ordering::Relaxed);
        OWNER.store(base + OWNER_RVA as usize, Ordering::Release);
        let first = hooks::detour_aligned_entry(NOTICE_RVA, NOTICE_HEAD, notice as *const c_void, &NOTICE_ORIGINAL)?;
        match hooks::detour_aligned_entry(RAISE_RVA, RAISE_HEAD, raise as *const c_void, &RAISE_ORIGINAL) {
            Ok(second) => hooked.extend([first, second]),
            Err(error) => {
                let _ = first.restore();
                return Err(error);
            }
        }
        crate::log::write("open carry: hooks installed");
        Ok(())
    }

    /// Puts the game's own code back.
    pub fn uninstall() {
        ON.store(false, Ordering::Release);
        for hook in HOOKS.lock().drain(..) {
            let _ = hook.restore();
        }
    }
}

#[cfg(not(all(target_os = "windows", target_arch = "x86_64")))]
mod imp {
    use alloc::string::String;

    pub unsafe fn install() -> Result<(), String> {
        let _ = (
            super::notice as extern "C" fn(u8, usize, usize) -> u8,
            super::raise as extern "C" fn(usize, u32, u8) -> usize,
            super::NOTICE_RVA, super::RAISE_RVA, super::OWNER_RVA,
            super::NOTICE_HEAD, super::RAISE_HEAD, super::OWNER_HEAD,
        );
        Err(String::from("no game on this platform"))
    }

    pub fn uninstall() {
        super::ON.store(false, core::sync::atomic::Ordering::Release);
    }
}

pub use imp::uninstall;

#[cfg(test)]
mod tests {
    use super::*;

    /// The person the made-up events are about.
    static ABOUT: AtomicUsize = AtomicUsize::new(0);
    static PASSED: AtomicU32 = AtomicU32::new(0);

    extern "C" fn owner(_: usize) -> usize {
        ABOUT.load(Ordering::SeqCst)
    }
    extern "C" fn game_notice(_: u8, _: usize, _: usize) -> u8 {
        PASSED.fetch_add(1, Ordering::SeqCst);
        1
    }
    extern "C" fn game_raise(event: usize, _: u32, _: u8) -> usize {
        PASSED.fetch_add(1, Ordering::SeqCst);
        event
    }

    fn event(number: u32) -> [u64; 8] {
        let mut e = [0u64; 8];
        e[EVENT_TYPE / 8] = number as u64;
        e
    }

    #[test]
    fn only_a_carried_gun_of_ours_is_kept_quiet() {
        static ME: AtomicUsize = AtomicUsize::new(0);
        PLAYER.store(&ME as *const _ as usize, Ordering::SeqCst);
        OWNER.store(owner as *const () as usize, Ordering::SeqCst);
        NOTICE_ORIGINAL.store(game_notice as *const () as usize, Ordering::SeqCst);
        RAISE_ORIGINAL.store(game_raise as *const () as usize, Ordering::SeqCst);
        let archetype = |key: u64| { let mut a = [0u64; 16]; a[MODEL_KEY / 8] = key; a };
        let lead = archetype(crate::character_swap::JASON_KEY);
        let stranger = archetype(1);
        let ped = |a: &[u64; 16]| { let mut p = [0usize; 16]; p[ARCHETYPE / 8] = a.as_ptr() as usize; p };
        let (lead, stranger) = (ped(&lead), ped(&stranger));

        // How many of the two routines let the event through to the game.
        let through = |number: u32, about: &[usize; 16]| {
            ABOUT.store(about.as_ptr() as usize, Ordering::SeqCst);
            PASSED.store(0, Ordering::SeqCst);
            let e = event(number);
            let at = e.as_ptr() as usize;
            let noticed = notice(0, 0, at);
            let raised = raise(at, 0, 0);
            let n = PASSED.load(Ordering::SeqCst);
            assert_eq!((noticed != 0) as u32 + (raised != 0) as u32, n);
            n
        };
        let carried = [VISIBLE_WEAPON, WEAPON_DRAWN, WEAPON_HOLSTERED];
        // Off: the game's own.
        for n in carried { assert_eq!(through(n, &lead), 2); }

        ON.store(true, Ordering::SeqCst);
        take_quiet();
        for n in carried { assert_eq!(through(n, &lead), 0, "event {n:#x}"); }
        assert_eq!(take_quiet(), [2, 2, 2]);
        // Someone else's gun.
        for n in carried { assert_eq!(through(n, &stranger), 2); }
        // The player, whoever they are playing as.
        ME.store(stranger.as_ptr() as usize, Ordering::SeqCst);
        for n in carried { assert_eq!(through(n, &stranger), 0); }
        ME.store(0, Ordering::SeqCst);
        // Aiming (0xe9), a lit explosive (0xf6), a shot person (0xc9), a killing (0xe2), a body (0x94).
        for n in [0xe9, 0xf6, 0xc9, 0xe2, 0x94, 0xf4, 0xf8, 0x222, 0x224] { assert_eq!(through(n, &lead), 2, "event {n:#x}"); }
        assert_ne!(noticed()[0xe9 / 64] & (1 << (0xe9 % 64)), 0);
        // Wanted: the game's own.
        set_wanted(true);
        for n in carried { assert_eq!(through(n, &lead), 2); }
        set_wanted(false);
        assert_eq!(through(VISIBLE_WEAPON, &lead), 0);
        ON.store(false, Ordering::SeqCst);
        assert_eq!(through(VISIBLE_WEAPON, &lead), 2);
    }
}
