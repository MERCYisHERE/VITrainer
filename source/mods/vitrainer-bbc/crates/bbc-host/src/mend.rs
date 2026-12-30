//! Repairs a jump another mod gets wrong. PerfectAim 1.1.0's "movement penalty fix" replaces twelve bytes
//! of the game's bullet spread (`game+0x252AC0F`) with a jump to its own code, but works out the distance
//! from a buffer on its stack instead of from the place in the game: the game jumps to nowhere the next
//! time somebody's spread grows by moving. That is a crash, minutes or an hour into a session, in the
//! middle of a fight.
//!
//! What it meant to run is written here again, and the jump pointed at it: when it is seen to go nowhere
//! ([`check`]), and at the latest when it is taken ([`caught`]).

use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

use windows_sys::Win32::System::Diagnostics::Debug::{CONTEXT, FlushInstructionCache};
use windows_sys::Win32::System::Memory::{PAGE_EXECUTE_READ, PAGE_EXECUTE_READWRITE, VirtualProtect};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

/// `mov byte ptr [rdi + 0x1b4], 1; jmp AFTER`: the penalty for moving is set.
const PLACE: usize = 0x0252_AC0F;
const ORIGINAL: [u8; 12] = [0xC6, 0x87, 0xB4, 0x01, 0x00, 0x00, 0x01, 0xE9, 0x9E, 0xE2, 0xFF, 0xFF];
const AFTER: usize = 0x0252_8EB9;
const PLAYER_PED: usize = 0x0AB5_6E38;

static AT: AtomicUsize = AtomicUsize::new(0);
static STUB: AtomicUsize = AtomicUsize::new(0);
static MENDED: AtomicU32 = AtomicU32::new(0);

/// The penalty for everyone but the player, as PerfectAim has it: `mov rax, [player]; cmp rax, r15;
/// je +7; mov byte ptr [rdi + 0x1b4], 1; jmp after`.
fn stub(at: usize, player: usize, after: usize) -> [u8; 27] {
    let mut c = [0u8; 27];
    c[..2].copy_from_slice(&[0x48, 0xA1]);
    c[2..10].copy_from_slice(&(player as u64).to_le_bytes());
    c[10..15].copy_from_slice(&[0x4C, 0x39, 0xF8, 0x74, 0x07]);
    c[15..22].copy_from_slice(&ORIGINAL[..7]);
    c[22] = 0xE9;
    c[23..].copy_from_slice(&((after as i64 - (at as i64 + 27)) as i32).to_le_bytes());
    c
}

/// Makes the stub, where the place in the game is as this build has it.
pub(crate) fn install(game: usize) {
    // SAFETY: the mapped title's own code.
    let now = unsafe { std::slice::from_raw_parts((game + PLACE) as *const u8, ORIGINAL.len()) };
    // (PerfectAim may have been here first: a jump, and no-ops over the rest.)
    if now != ORIGINAL && !(now[0] == 0xE9 && now[5..].iter().all(|&b| b == 0x90)) {
        return;
    }
    prepare(game + PLACE, game + PLAYER_PED, game + AFTER);
}

fn prepare(place: usize, player: usize, after: usize) {
    let Ok(at) = crate::detour::alloc_near(place) else { return };
    let code = stub(at, player, after);
    // SAFETY: a page of our own, written before it is made code.
    unsafe {
        let mut before = 0;
        std::ptr::copy_nonoverlapping(code.as_ptr(), at as *mut u8, code.len());
        if VirtualProtect(at as _, code.len(), PAGE_EXECUTE_READ, &mut before) == 0 {
            return;
        }
        FlushInstructionCache(GetCurrentProcess(), at as _, code.len());
    }
    AT.store(place, Ordering::Relaxed);
    STUB.store(at, Ordering::Release);
}

/// Where the jump at the place goes, if there is one and it leads nowhere.
fn nowhere() -> Option<usize> {
    let place = match STUB.load(Ordering::Acquire) {
        0 => return None,
        _ => AT.load(Ordering::Relaxed),
    };
    let code = crate::crash::read::<[u8; 5]>(place).filter(|c| c[0] == 0xE9)?;
    let to = (place as i64 + 5 + i64::from(i32::from_le_bytes([code[1], code[2], code[3], code[4]]))) as usize;
    (!crate::crash::is_code(to)).then_some(to)
}

fn point_at_stub() -> bool {
    let (place, stub) = (AT.load(Ordering::Relaxed), STUB.load(Ordering::Relaxed));
    let mut before = 0;
    // SAFETY: the four bytes of the other mod's own jump, written at once (they are aligned in the game).
    unsafe {
        if VirtualProtect(place as _, 5, PAGE_EXECUTE_READWRITE, &mut before) == 0 {
            return false;
        }
        ((place + 1) as *mut i32).write_unaligned((stub as i64 - (place as i64 + 5)) as i32);
        VirtualProtect(place as _, 5, before, &mut before);
        FlushInstructionCache(GetCurrentProcess(), place as _, 5);
    }
    MENDED.fetch_add(1, Ordering::Relaxed);
    true
}

/// Looks at the jump now and then. `true`: it was just repaired.
pub fn check() -> bool {
    nowhere().is_some() && point_at_stub()
}

/// How often it was repaired.
pub fn mended() -> u32 {
    MENDED.load(Ordering::Relaxed)
}

/// The jump was taken: `true` when the thread goes on where it should have.
pub(crate) fn caught(context: &mut CONTEXT) -> bool {
    if nowhere() != Some(context.Rip as usize) || !point_at_stub() {
        return false;
    }
    context.Rip = STUB.load(Ordering::Relaxed) as u64;
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_jump_to_nowhere_goes_on_where_it_was_meant_to() {
        use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, VirtualAlloc};
        // The original's own jump: from the place to what follows.
        assert_eq!(PLACE as i64 + 12 + i64::from(i32::from_le_bytes(ORIGINAL[8..].try_into().unwrap())), AFTER as i64);
        // The two crashes: PerfectAim's distance, from its page to its buffer, was a multiple of 16 off.
        for (game, crash) in [(0x7ff6_18b9_0000u64, 0x7ff6_2f98_105fu64), (0x7ff6_b08a_0000, 0x7ff6_cf1a_0fcf)] {
            assert_eq!((crash - game - PLACE as u64) & 0xF, 0);
        }
        unsafe {
            let page = VirtualAlloc(std::ptr::null(), 0x1000, MEM_RESERVE | MEM_COMMIT, PAGE_EXECUTE_READWRITE) as usize;
            // run(rcx: gun, rdx: ped): push rdi; push r15; mov rdi, rcx; mov r15, rdx; then the place.
            let start = page + 0x100 - 10;
            std::ptr::copy_nonoverlapping([0x57u8, 0x41, 0x57, 0x48, 0x89, 0xCF, 0x49, 0x89, 0xD7, 0x90].as_ptr(), start as *mut u8, 10);
            let place = page + 0x100;
            // What follows: pop r15; pop rdi; ret.
            let after = page + 0x200;
            std::ptr::copy_nonoverlapping([0x41u8, 0x5F, 0x5F, 0xC3].as_ptr(), after as *mut u8, 4);
            let player = page + 0x300;
            (player as *mut u64).write(0x1234);
            prepare(place, player, after);
            assert!(!check(), "nothing there yet");
            crate::crash::handle_for_test();
            let run: extern "win64" fn(*mut u8, u64) = std::mem::transmute(start);
            let break_it = || {
                (place as *mut u8).write(0xE9);
                ((place + 1) as *mut i32).write_unaligned(-0x1C3D_63C0);
            };
            for (ped, penalty) in [(0x1234u64, 0u8), (0x9999, 1)] {
                let mut gun = [0u8; 0x200];
                break_it();
                run(gun.as_mut_ptr(), ped); // caught
                assert_eq!(gun[0x1b4], penalty);
                gun[0x1b4] = 0;
                run(gun.as_mut_ptr(), ped); // repaired
                assert_eq!(gun[0x1b4], penalty);
                assert!(!check(), "the repaired jump leads somewhere");
            }
            break_it();
            assert!(check() && !check());
            assert_eq!(mended(), 3);
        }
    }
}
