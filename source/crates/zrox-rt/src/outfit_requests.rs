//! Who changes the player's clothes (`1.0.2.1`): counts the outfit requests that companion plugins
//! build themselves (the CLOTHES wheel, scenes), so that a piece they take off is told apart from
//! one the game's own copy of an outfit lost.
//!
//! Every such request starts from what the person wears, copied by `0x01AD8A60` `fn(ped, request)`.
//! The game calls that from its own code, a plugin from outside it: the return address tells.

use alloc::vec::Vec;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering};

const COPY_WORN_RVA: usize = 0x01AD_8A60;
/// `mov r8b, 2; jmp 0x01ad8e10`
const COPY_WORN: [u8; 8] = [0x41, 0xB0, 0x02, 0xE9, 0xA8, 0x03, 0x00, 0x00];
const COPY_RVA: usize = 0x01AD_8E10;

static COUNT: AtomicU32 = AtomicU32::new(0);
/// The person the last one was for.
static LAST_PED: AtomicU64 = AtomicU64::new(0);

/// How many requests companion plugins have built. Any change means one just did.
pub fn from_companions() -> u32 {
    COUNT.load(Ordering::Relaxed)
}

/// The person (address) the last such request was for.
pub fn last_ped() -> u64 {
    LAST_PED.load(Ordering::Relaxed)
}

/// Counts a call that comes from outside `game..game + size` and notes whom it is for, then goes on at
/// `copy`.
fn stub(game: usize, size: usize, count: usize, ped: usize, copy: usize) -> Vec<u8> {
    let mut c: Vec<u8> = alloc::vec![0x50, 0x51]; // push rax; push rcx
    c.extend([0x48, 0x8B, 0x44, 0x24, 0x10]); // mov rax, [rsp + 0x10]
    c.extend([0x48, 0xB9]); // mov rcx, game
    c.extend((game as u64).to_le_bytes());
    c.extend([0x48, 0x29, 0xC8]); // sub rax, rcx
    c.extend([0x48, 0x3D]); // cmp rax, size
    c.extend((size as u32).to_le_bytes());
    c.extend([0x72, 30]); // jb over the note and the count
    c.extend([0x48, 0xB8]); // mov rax, &LAST_PED
    c.extend((ped as u64).to_le_bytes());
    c.extend([0x48, 0x8B, 0x0C, 0x24]); // mov rcx, [rsp]
    c.extend([0x48, 0x89, 0x08]); // mov [rax], rcx
    c.extend([0x48, 0xB8]); // mov rax, &COUNT
    c.extend((count as u64).to_le_bytes());
    c.extend([0xF0, 0xFF, 0x00]); // lock inc dword [rax]
    c.extend([0x59, 0x58]); // pop rcx; pop rax
    c.extend(&COPY_WORN[..3]);
    c.extend(crate::code_patch::jump_abs(copy));
    c
}

#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
mod imp {
    use super::*;
    use crate::code_patch::CodePatch;
    use alloc::string::String;

    static PATCH: crate::sys::Mutex<Option<CodePatch>> = crate::sys::Mutex::new(None);

    /// Starts counting (once).
    pub fn install() -> Result<(), String> {
        let mut patch = PATCH.lock();
        if patch.is_some() {
            return Ok(());
        }
        if crate::link::game_timestamp() != 0x6af7_83d4 {
            return Err(String::from("unsupported game build"));
        }
        let (game, size) = (crate::hooks::game_base(), crate::hooks::game_size());
        if game == 0 {
            return Err(String::from("not linked"));
        }
        let code = stub(game, size, &COUNT as *const _ as usize, &LAST_PED as *const _ as usize, game + COPY_RVA);
        // SAFETY: complete code; the place is compared with this build's bytes before it changes.
        unsafe {
            let page = crate::hooks::place_code(&code)?;
            *patch = Some(CodePatch::jump(game + COPY_WORN_RVA, &COPY_WORN, page)?);
        }
        Ok(())
    }

    /// Puts the game's own code back.
    pub fn uninstall() {
        if let Some(patch) = PATCH.lock().take() {
            patch.restore();
        }
    }
}

#[cfg(not(all(target_os = "windows", target_arch = "x86_64")))]
mod imp {
    pub fn install() -> Result<(), alloc::string::String> {
        let _ = (super::stub as fn(usize, usize, usize, usize, usize) -> _, super::COPY_WORN_RVA, super::COPY_RVA);
        Err(alloc::string::String::from("no game on this platform"))
    }

    pub fn uninstall() {}
}

pub use imp::{install, uninstall};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_jump_goes_to_the_copy_routine() {
        let rel = i32::from_le_bytes([COPY_WORN[4], COPY_WORN[5], COPY_WORN[6], COPY_WORN[7]]) as usize;
        assert_eq!(COPY_WORN_RVA + 8 + rel, COPY_RVA);
        let code = stub(0x1_4000_0000, 0x0B06_D000, 0x1122_3344, 0x5566_7788, 0x1_41AD_8E10);
        // The short jump lands on the pops.
        let jb = code.iter().position(|&b| b == 0x72).unwrap();
        assert_eq!(&code[jb + 2 + 30..jb + 2 + 32], &[0x59, 0x58]);
    }

    /// The real code, called from "inside the game" and from outside it.
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    #[test]
    fn only_calls_from_outside_count() {
        extern "system" {
            fn VirtualAlloc(at: usize, size: usize, kind: u32, protect: u32) -> *mut u8;
        }
        static CALLS: AtomicU32 = AtomicU32::new(0);
        static WHOM: AtomicU64 = AtomicU64::new(0);
        // copy: lea rax, [rcx + rdx]; add al, r8b; ret
        let copy = [0x48u8, 0x8D, 0x04, 0x11, 0x44, 0x00, 0xC0, 0xC3];
        // In the "game": sub rsp, 0x28; mov rax, stub; call rax; add rsp, 0x28; ret
        unsafe {
            let game = VirtualAlloc(0, 0x2000, 0x3000, 0x40) as usize;
            let out = VirtualAlloc(0, 0x1000, 0x3000, 0x40) as usize;
            core::ptr::copy_nonoverlapping(copy.as_ptr(), game as *mut u8, copy.len());
            let code = stub(game, 0x2000, &CALLS as *const _ as usize, &WHOM as *const _ as usize, game);
            core::ptr::copy_nonoverlapping(code.as_ptr(), out as *mut u8, code.len());
            let mut inside: Vec<u8> = alloc::vec![0x48, 0x83, 0xEC, 0x28, 0x48, 0xB8];
            inside.extend((out as u64).to_le_bytes());
            inside.extend([0xFF, 0xD0, 0x48, 0x83, 0xC4, 0x28, 0xC3]);
            core::ptr::copy_nonoverlapping(inside.as_ptr(), (game + 0x1000) as *mut u8, inside.len());
            let from_game: extern "win64" fn(usize, usize) -> usize = core::mem::transmute(game + 0x1000);
            let from_outside: extern "win64" fn(usize, usize) -> usize = core::mem::transmute(out);
            assert_eq!(from_game(0x100, 0x20), 0x122);
            assert_eq!((CALLS.load(Ordering::SeqCst), WHOM.load(Ordering::SeqCst)), (0, 0));
            assert_eq!(from_outside(0x100, 0x20), 0x122);
            assert_eq!((CALLS.load(Ordering::SeqCst), WHOM.load(Ordering::SeqCst)), (1, 0x100));
        }
    }
}
