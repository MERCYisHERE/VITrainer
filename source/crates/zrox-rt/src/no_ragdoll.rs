//! No Ragdoll: the player's body is never handed to the physics (`1.0.2.1`).
//!
//! `SET_PED_CAN_RAGDOLL` only sets one bit among the reasons a ragdoll can be refused, and most
//! falls don't look at that one. What they all do look at, before anyone goes limp:
//! * `0x00332520` `fn(ped, request) -> bool`: may this person ragdoll? Asked by car, bullet and
//!   bump reactions, falls, trips, shoves, explosions, scripts, and by the ragdoll task itself
//!   (`0x01934740`) when it starts.
//! * `0x00332720` `fn(ped, request, *f32, *f32) -> bool`: the same for a hit on the body, where the
//!   strength of the hit counts.
//! * `0x01C54CA0` `fn(body, f32)`: go limp now, without asking (the end of an animated scene, and
//!   orders carried out later).
//!
//! A dead player still falls: the game has no other way to die.

use core::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

use crate::engine::{plausible, rd};

const MAY_RVA: usize = 0x0033_2520;
const HIT_RVA: usize = 0x0033_2720;
const LIMP_RVA: usize = 0x01C5_4CA0;

/// `push r15; push r14; push rsi; push rdi; push rbx; sub rsp, 0x30; mov rsi, rdx`
const MAY_HEAD: [u8; 14] = [0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x30, 0x48, 0x89, 0xd6];
/// `push r14; push rsi; push rdi; push rbx; sub rsp, 0x48; vmovaps [rsp + 0x30], xmm7`
const HIT_HEAD: [u8; 15] = [0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x48, 0xc5, 0xf8, 0x29, 0x7c, 0x24, 0x30];
/// `push rsi; push rdi; sub rsp, 0x78; vmovaps [rsp + 0x60], xmm6; mov rsi, rcx`
const LIMP_HEAD: [u8; 15] = [0x56, 0x57, 0x48, 0x83, 0xec, 0x78, 0xc5, 0xf8, 0x29, 0x74, 0x24, 0x60, 0x48, 0x89, 0xce];

/// The request's answer: bit 0 of this byte is "yes".
const REQUEST_ANSWER: usize = 0x38;
/// The body's `CPed*`, with flags in its low four bits.
const BODY_PED: usize = 0x08;

static ON: AtomicBool = AtomicBool::new(false);
/// Where the game keeps the player's `CPed*`.
static PLAYER: AtomicUsize = AtomicUsize::new(0);
/// `fn(ped) -> bool`: is this person alive?
static ALIVE: AtomicUsize = AtomicUsize::new(0);
static MAY: AtomicUsize = AtomicUsize::new(0);
static HIT: AtomicUsize = AtomicUsize::new(0);
static LIMP: AtomicUsize = AtomicUsize::new(0);
static REFUSED: AtomicU32 = AtomicU32::new(0);

extern "C" fn alive(ped: usize) -> bool {
    // SAFETY: only asked about the player's live ped.
    unsafe { crate::engine::health_and_max(ped).0 > 0.0 }
}

/// Whether `ped` is the player, and is to stay on their feet.
unsafe fn upright(ped: usize) -> bool {
    if !ON.load(Ordering::Relaxed) || !plausible(ped) || ped != rd::<usize>(PLAYER.load(Ordering::Relaxed)) {
        return false;
    }
    let alive: extern "C" fn(usize) -> bool = core::mem::transmute(ALIVE.load(Ordering::Relaxed));
    if !alive(ped) {
        return false;
    }
    REFUSED.fetch_add(1, Ordering::Relaxed);
    true
}

extern "C" fn may(ped: usize, request: usize) -> u8 {
    unsafe {
        if upright(ped) {
            if plausible(request) {
                *((request + REQUEST_ANSWER) as *mut u8) &= !1;
            }
            return 0;
        }
        let original: extern "C" fn(usize, usize) -> u8 = core::mem::transmute(MAY.load(Ordering::Acquire));
        original(ped, request)
    }
}

extern "C" fn hit(ped: usize, request: usize, score: *mut f32, strength: *mut f32) -> u8 {
    unsafe {
        if upright(ped) {
            return 0;
        }
        let original: extern "C" fn(usize, usize, *mut f32, *mut f32) -> u8 =
            core::mem::transmute(HIT.load(Ordering::Acquire));
        original(ped, request, score, strength)
    }
}

extern "C" fn limp(body: usize, blend: f32) {
    unsafe {
        if plausible(body) && upright(rd::<usize>(body + BODY_PED) & !15) {
            return;
        }
        let original: extern "C" fn(usize, f32) = core::mem::transmute(LIMP.load(Ordering::Acquire));
        original(body, blend)
    }
}

/// Turns it on or off. The game's code is only changed the first time it is turned on.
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

/// How often a ragdoll was refused since the last call.
pub fn take_refused() -> u32 {
    REFUSED.swap(0, Ordering::Relaxed)
}

#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
mod imp {
    use super::*;
    use crate::code_patch::{detour, CodePatch};
    use alloc::string::String;
    use alloc::vec::Vec;

    static PATCHES: crate::sys::Mutex<Vec<CodePatch>> = crate::sys::Mutex::new(Vec::new());

    pub unsafe fn install() -> Result<(), String> {
        let mut patches = PATCHES.lock();
        if !patches.is_empty() {
            return Ok(());
        }
        if crate::link::game_timestamp() != 0x6af7_83d4 {
            return Err(String::from("unsupported game build"));
        }
        let base = crate::hooks::game_base();
        if base == 0 {
            return Err(String::from("not linked"));
        }
        PLAYER.store(base + zrox_layout::game::LOCAL_PLAYER_PED as usize, Ordering::Relaxed);
        ALIVE.store(alive as *const () as usize, Ordering::Relaxed);
        let mut done = Vec::new();
        for (rva, head, hook, original) in [
            (MAY_RVA, &MAY_HEAD[..], may as *const () as usize, &MAY),
            (HIT_RVA, &HIT_HEAD[..], hit as *const () as usize, &HIT),
            (LIMP_RVA, &LIMP_HEAD[..], limp as *const () as usize, &LIMP),
        ] {
            match detour(base + rva, head, hook, original) {
                Ok(patch) => done.push(patch),
                Err(error) => {
                    // All three or none.
                    done.iter().for_each(CodePatch::restore);
                    return Err(error);
                }
            }
        }
        *patches = done;
        crate::log::write("no ragdoll: hooks installed");
        Ok(())
    }

    /// Puts the game's own code back.
    pub fn uninstall() {
        ON.store(false, Ordering::Release);
        PATCHES.lock().drain(..).for_each(|patch| patch.restore());
    }
}

#[cfg(not(all(target_os = "windows", target_arch = "x86_64")))]
mod imp {
    use alloc::string::String;

    pub unsafe fn install() -> Result<(), String> {
        let _ = (super::MAY_RVA, super::HIT_RVA, super::LIMP_RVA, super::MAY_HEAD, super::HIT_HEAD, super::LIMP_HEAD);
        let _ = (super::alive as extern "C" fn(usize) -> bool, super::may as extern "C" fn(usize, usize) -> u8);
        let _ = super::hit as extern "C" fn(usize, usize, *mut f32, *mut f32) -> u8;
        let _ = super::limp as extern "C" fn(usize, f32);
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

    static LIVING: AtomicBool = AtomicBool::new(true);
    static WENT_LIMP: AtomicU32 = AtomicU32::new(0);

    extern "C" fn living(_: usize) -> bool { LIVING.load(Ordering::SeqCst) }
    extern "C" fn game_may(_: usize, request: usize) -> u8 {
        unsafe { *((request + REQUEST_ANSWER) as *mut u8) |= 1 };
        1
    }
    extern "C" fn game_hit(_: usize, _: usize, _: *mut f32, _: *mut f32) -> u8 { 1 }
    extern "C" fn game_limp(_: usize, _: f32) { WENT_LIMP.fetch_add(1, Ordering::SeqCst); }

    #[test]
    fn only_the_living_player_stays_up() {
        static ME: AtomicUsize = AtomicUsize::new(0);
        PLAYER.store(&ME as *const _ as usize, Ordering::SeqCst);
        ALIVE.store(living as *const () as usize, Ordering::SeqCst);
        MAY.store(game_may as *const () as usize, Ordering::SeqCst);
        HIT.store(game_hit as *const () as usize, Ordering::SeqCst);
        LIMP.store(game_limp as *const () as usize, Ordering::SeqCst);
        #[repr(align(16))]
        struct Ped([u64; 4]);
        let (player, other) = (Ped([0; 4]), Ped([0; 4]));
        let at = |p: &Ped| p.0.as_ptr() as usize;
        ME.store(at(&player), Ordering::SeqCst);

        // How many of the three let this person go limp.
        let falls = |ped: &Ped| {
            // The answer from last time is still in the request.
            let mut request = [u64::MAX; 8];
            let request_at = request.as_mut_ptr() as usize;
            let body = [0u64, at(ped) as u64 | 0xB];
            WENT_LIMP.store(0, Ordering::SeqCst);
            let asked = may(at(ped), request_at);
            let answer = unsafe { rd::<u8>(request_at + REQUEST_ANSWER) };
            assert_eq!(answer & 1, asked, "the answer in the request agrees");
            assert_eq!(answer | 1, 0xFF, "its other bits are left alone");
            limp(body.as_ptr() as usize, 0.0);
            asked as u32 + hit(at(ped), request_at, core::ptr::null_mut(), core::ptr::null_mut()) as u32
                + WENT_LIMP.load(Ordering::SeqCst)
        };
        assert_eq!(falls(&player), 3, "off");
        ON.store(true, Ordering::SeqCst);
        take_refused();
        assert_eq!(falls(&player), 0, "on");
        assert_eq!(take_refused(), 3);
        assert_eq!(falls(&other), 3, "everyone else");
        LIVING.store(false, Ordering::SeqCst);
        assert_eq!(falls(&player), 3, "a dead player");
        LIVING.store(true, Ordering::SeqCst);
        // Playing as someone else now.
        ME.store(at(&other), Ordering::SeqCst);
        assert_eq!((falls(&other), falls(&player)), (0, 3));
        ME.store(0, Ordering::SeqCst);
        assert_eq!(falls(&player), 3, "no player yet");
        ON.store(false, Ordering::SeqCst);
    }
}
