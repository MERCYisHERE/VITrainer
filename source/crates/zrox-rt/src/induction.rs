//! How loud a vehicle's turbo and supercharger are (`1.0.2.1`).
//!
//! Every sound part of a car (engine, exhaust, gearbox, turbo, supercharger...) works out its own
//! level from the part's settings, the engine's state and the car's shared level at
//! `entity + 0x308`. That shared level is never touched here: whatever is added to it is heard on
//! the whole car. What is changed is the one number a turbo or supercharger part hands on for its
//! own voice:
//! * `0x00A9F5A1`, in the update both parts share: `voice_gain(voice, dB)`, for the running sound;
//! * `0x00A9F762`, in the turbo's dump valve: the level (`xmm6`) the blow-off is started with.
//!
//! In both places `rsi` is the part, whose class says which of the two it is.

use alloc::vec::Vec;
use core::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

use crate::engine::{plausible, rd};

const LOOP_RVA: usize = 0x00A9_F5A1;
/// `call 0x04e63040`
const LOOP_CODE: [u8; 5] = [0xE8, 0x9A, 0x3A, 0x3C, 0x04];
const VOICE_GAIN_RVA: usize = 0x04E6_3040;
const BLOWOFF_RVA: usize = 0x00A9_F762;
/// `vmovss [r14 + 0x14c], xmm6`
const BLOWOFF_CODE: [u8; 9] = [0xC4, 0xC1, 0x7A, 0x11, 0xB6, 0x4C, 0x01, 0x00, 0x00];

/// The classes (vtables) of the two parts, and their updates (slot 0x10).
const TURBO_CLASS: usize = 0x0662_EF90;
const TURBO_UPDATE: usize = 0x00A9_F3A0;
const SUPERCHARGER_CLASS: usize = 0x0663_0570;
const SUPERCHARGER_UPDATE: usize = 0x0119_0A70;
/// A part's audio entity, and the entity's vehicle.
const PART_ENTITY: usize = 0x40;
const ENTITY_VEHICLE: usize = 0xB0;
/// What the game's own setter accepts (dB).
const QUIETEST: f32 = -100.0;
const LOUDEST: f32 = 24.0;

/// How many vehicles can have levels of their own at once.
pub const SLOTS: usize = 16;
static VEHICLE: [AtomicUsize; SLOTS] = [const { AtomicUsize::new(0) }; SLOTS];
/// Per vehicle: what is added to the turbo and to the supercharger (dB, `f32` bits).
static ADDED: [[AtomicU32; 2]; SLOTS] = [const { [const { AtomicU32::new(0) }; 2] }; SLOTS];
static CLASSES: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];

/// Sets slot `i` to a vehicle's levels (dB added to the turbo and the supercharger), or empties it.
pub fn set(i: usize, levels: Option<(usize, [f32; 2])>) {
    let Some(vehicle) = VEHICLE.get(i) else { return };
    match levels {
        Some((address, db)) => {
            if vehicle.load(Ordering::Relaxed) != address {
                vehicle.store(0, Ordering::Release);
            }
            for (slot, db) in ADDED[i].iter().zip(db) {
                slot.store(if db.is_finite() { db } else { 0.0 }.to_bits(), Ordering::Release);
            }
            vehicle.store(address, Ordering::Release);
        }
        None => vehicle.store(0, Ordering::Release),
    }
}

/// The level `part`'s voice gets where the game wants it at `level`.
unsafe extern "C" fn level_of(part: usize, level: f32) -> f32 {
    if !plausible(part) {
        return level;
    }
    let class = rd::<usize>(part);
    let Some(kind) = CLASSES.iter().position(|c| c.load(Ordering::Relaxed) == class) else { return level };
    let entity = rd::<usize>(part + PART_ENTITY);
    if !plausible(entity) {
        return level;
    }
    let vehicle = rd::<usize>(entity + ENTITY_VEHICLE);
    if vehicle == 0 {
        return level;
    }
    let Some(i) = VEHICLE.iter().position(|v| v.load(Ordering::Acquire) == vehicle) else { return level };
    let added = f32::from_bits(ADDED[i][kind].load(Ordering::Relaxed));
    if added == 0.0 { level } else { (level + added).clamp(QUIETEST, LOUDEST) }
}

/// The code the two places go through, and where the second one starts.
fn assemble(level_of: usize, voice_gain: usize, blowoff_next: usize) -> (Vec<u8>, usize) {
    let rax = |c: &mut Vec<u8>, to: usize| {
        c.extend([0x48, 0xB8]); // mov rax, to
        c.extend((to as u64).to_le_bytes());
        c.extend([0xFF, 0xD0]); // call rax
    };
    // Called in place of voice_gain(rcx voice, xmm1 dB), with rsi the part.
    let mut c = Vec::new();
    c.extend([0x48, 0x83, 0xEC, 0x38]); // sub rsp, 0x38
    c.extend([0x48, 0x89, 0x4C, 0x24, 0x20]); // mov [rsp + 0x20], rcx
    c.extend([0x48, 0x89, 0xF1]); // mov rcx, rsi
    rax(&mut c, level_of);
    c.extend([0xC5, 0xF8, 0x28, 0xC8]); // vmovaps xmm1, xmm0
    c.extend([0x48, 0x8B, 0x4C, 0x24, 0x20]); // mov rcx, [rsp + 0x20]
    c.extend([0x48, 0x83, 0xC4, 0x38]); // add rsp, 0x38
    c.extend(crate::code_patch::jump_abs(voice_gain));
    c.resize((c.len() + 15) & !15, 0xCC);
    // Jumped to in place of the store, with rsi the part, xmm6 the level and r14 the request. The
    // routine keeps room for callees at the bottom of its frame, and nothing volatile is in use.
    let blowoff = c.len();
    c.extend([0x48, 0x89, 0xF1]); // mov rcx, rsi
    c.extend([0xC5, 0xF8, 0x28, 0xCE]); // vmovaps xmm1, xmm6
    rax(&mut c, level_of);
    c.extend([0xC4, 0xC1, 0x7A, 0x11, 0x86, 0x4C, 0x01, 0x00, 0x00]); // vmovss [r14 + 0x14c], xmm0
    c.extend(crate::code_patch::jump_abs(blowoff_next));
    (c, blowoff)
}

#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
mod imp {
    use super::*;
    use crate::code_patch::CodePatch;
    use alloc::string::String;

    static PATCHES: crate::sys::Mutex<Vec<CodePatch>> = crate::sys::Mutex::new(Vec::new());

    /// Changes the game's code, the first time.
    pub fn install() -> Result<(), String> {
        let mut patches = PATCHES.lock();
        if !patches.is_empty() {
            return Ok(());
        }
        if crate::link::game_timestamp() != 0x6af7_83d4 {
            return Err(String::from("unsupported game build"));
        }
        let game = crate::hooks::game_base();
        if game == 0 {
            return Err(String::from("not linked"));
        }
        for (i, (class, update)) in
            [(TURBO_CLASS, TURBO_UPDATE), (SUPERCHARGER_CLASS, SUPERCHARGER_UPDATE)].into_iter().enumerate()
        {
            // SAFETY: the game's own class tables.
            if unsafe { rd::<usize>(game + class + 0x10) } != game + update {
                return Err(String::from("the turbo or supercharger sound was changed by something else"));
            }
            CLASSES[i].store(game + class, Ordering::Relaxed);
        }
        let (code, blowoff) = assemble(
            level_of as *const () as usize,
            game + VOICE_GAIN_RVA,
            game + BLOWOFF_RVA + BLOWOFF_CODE.len(),
        );
        // SAFETY: complete code; both places are compared with this build's bytes first.
        unsafe {
            let page = crate::hooks::place_code(&code)?;
            let at = game + LOOP_RVA;
            let rel = i32::try_from(page as i64 - (at as i64 + 5)).map_err(|_| String::from("no room near the game"))?;
            let mut call = [0xE8u8, 0, 0, 0, 0];
            call[1..].copy_from_slice(&rel.to_le_bytes());
            let first = CodePatch::write(at, &LOOP_CODE, &call)?;
            match CodePatch::jump(game + BLOWOFF_RVA, &BLOWOFF_CODE, page + blowoff) {
                Ok(second) => patches.extend([first, second]),
                Err(error) => {
                    first.restore();
                    return Err(error);
                }
            }
        }
        crate::log::write("induction volume: turbo and supercharger voices hooked");
        Ok(())
    }

    /// Puts the game's own code back.
    pub fn uninstall() {
        (0..SLOTS).for_each(|i| set(i, None));
        PATCHES.lock().drain(..).for_each(|patch| patch.restore());
    }
}

#[cfg(not(all(target_os = "windows", target_arch = "x86_64")))]
mod imp {
    use super::*;

    pub fn install() -> Result<(), alloc::string::String> {
        let _ = (assemble as fn(usize, usize, usize) -> _, level_of as unsafe extern "C" fn(usize, f32) -> f32);
        let _ = (LOOP_RVA, LOOP_CODE, VOICE_GAIN_RVA, BLOWOFF_RVA, BLOWOFF_CODE);
        let _ = (TURBO_CLASS, TURBO_UPDATE, SUPERCHARGER_CLASS, SUPERCHARGER_UPDATE);
        Err(alloc::string::String::from("no game on this platform"))
    }

    pub fn uninstall() {
        (0..SLOTS).for_each(|i| set(i, None));
    }
}

pub use imp::{install, uninstall};

#[cfg(test)]
mod tests {
    use super::*;

    #[repr(align(16))]
    struct Thing([u64; 128]);
    const TURBO: u64 = 0x1000_0000;
    const CHARGER: u64 = 0x2000_0000;
    const ENGINE: u64 = 0x3000_0000;
    /// The car's shared level, which everything else on the car uses too.
    const SHARED: usize = 0x308 / 8;

    fn entity(vehicle: u64) -> Thing {
        let mut e = Thing([0; 128]);
        e.0[ENTITY_VEHICLE / 8] = vehicle;
        e.0[SHARED] = 0x1234_5678_4048_F5C3;
        e
    }
    fn part(class: u64, entity: &Thing) -> Thing {
        let mut p = Thing([0; 128]);
        p.0[0] = class;
        p.0[PART_ENTITY / 8] = entity.0.as_ptr() as u64;
        p
    }

    #[test]
    fn each_level_reaches_its_own_sound_only() {
        CLASSES[0].store(TURBO as usize, Ordering::SeqCst);
        CLASSES[1].store(CHARGER as usize, Ordering::SeqCst);
        let (mine, other) = (entity(0x5000), entity(0x6000));
        let level = |class, entity: &Thing| {
            let p = part(class, entity);
            unsafe { level_of(p.0.as_ptr() as usize, -10.0) }
        };
        for class in [TURBO, CHARGER, ENGINE] {
            assert_eq!(level(class, &mine), -10.0, "nothing set");
        }
        set(3, Some((0x5000, [12.0, -100.0])));
        // However often it runs, the level stays the same: nothing adds up.
        for _ in 0..1000 {
            assert_eq!(level(TURBO, &mine), 2.0);
            assert_eq!(level(CHARGER, &mine), -100.0);
            assert_eq!(level(ENGINE, &mine), -10.0);
            assert_eq!(level(TURBO, &other), -10.0);
        }
        assert_eq!(mine.0[SHARED], 0x1234_5678_4048_F5C3, "the car's own level is left alone");
        set(3, Some((0x5000, [60.0, 0.0])));
        assert_eq!(level(TURBO, &mine), LOUDEST);
        assert_eq!(level(CHARGER, &mine), -10.0);
        set(3, None);
        assert_eq!(level(TURBO, &mine), -10.0);
    }

    /// The real code, with stand-ins for the game's side of it.
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    #[test]
    fn the_code_hands_on_the_new_level() {
        use core::arch::asm;
        extern "system" {
            fn VirtualAlloc(at: usize, size: usize, kind: u32, protect: u32) -> *mut u8;
        }
        static GOT: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];
        extern "C" fn game_gain(voice: usize, db: f32) {
            GOT[0].store(voice, Ordering::SeqCst);
            GOT[1].store(db.to_bits() as usize, Ordering::SeqCst);
        }
        // Minus the part's low word, to see that the part arrives.
        unsafe extern "C" fn level(part: usize, db: f32) -> f32 {
            db + part as f32
        }
        unsafe {
            let back = VirtualAlloc(0, 4096, 0x3000, 0x40);
            back.write(0xC3); // ret
            let (code, blowoff) = assemble(level as *const () as usize, game_gain as *const () as usize, back as usize);
            let page = VirtualAlloc(0, 4096, 0x3000, 0x40);
            core::ptr::copy_nonoverlapping(code.as_ptr(), page, code.len());
            // The running sound: a call with the stack as the game has it there.
            asm!(
                "push rsi", "push rbp", "mov rbp, rsp", "and rsp, -16", "sub rsp, 0x40", "mov rsi, 7",
                "call r10", "mov rsp, rbp", "pop rbp", "pop rsi",
                in("rcx") 0x77usize, inout("r10") page as usize => _, inout("xmm1") -20.0f32 => _,
                out("rax") _, out("rdx") _, out("r8") _, out("r9") _, out("r11") _,
                out("xmm0") _, out("xmm2") _, out("xmm3") _, out("xmm4") _, out("xmm5") _, lateout("rcx") _,
            );
            assert_eq!(GOT[0].load(Ordering::SeqCst), 0x77);
            assert_eq!(f32::from_bits(GOT[1].load(Ordering::SeqCst) as u32), -13.0);
            // The blow-off: a jump, back to a `ret` here.
            let mut request = Thing([0; 128]);
            let kept: f32;
            asm!(
                "push rsi", "push rbp", "push r14", "mov rbp, rsp", "and rsp, -16", "sub rsp, 0x48", "mov rsi, 5", "mov r14, r9",
                "call r10", "mov rsp, rbp", "pop r14", "pop rbp", "pop rsi", "vmovaps xmm0, xmm6",
                in("r9") request.0.as_mut_ptr(), inout("r10") page as usize + blowoff => _, in("xmm6") -30.0f32,
                out("rax") _, out("rcx") _, out("rdx") _, out("r8") _, out("r11") _,
                out("xmm0") kept, out("xmm1") _, out("xmm2") _, out("xmm3") _, out("xmm4") _, out("xmm5") _,
            );
            core::hint::black_box(&mut request);
            assert_eq!(rd::<f32>(request.0.as_ptr() as usize + 0x14C), -25.0);
            assert_eq!(kept, -30.0);
        }
    }
}
