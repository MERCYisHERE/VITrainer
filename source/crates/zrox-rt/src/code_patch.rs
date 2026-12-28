//! Small changes to the game's code, each inside one aligned sixteen-byte block, so that every one
//! is a single atomic write (`lock cmpxchg16b`) and no thread can ever run half of it.

use alloc::format;
use alloc::string::String;
use core::sync::atomic::{AtomicUsize, Ordering};

use crate::hooks;

/// One changed place, and what it takes to put the game's own code back.
pub struct CodePatch {
    at: usize,
    len: usize,
    old: [u8; 16],
    new: [u8; 16],
}

unsafe fn block(at: usize) -> (usize, usize, [u8; 16]) {
    let start = at & !15;
    (start, at - start, core::ptr::read_unaligned(start as *const [u8; 16]))
}

/// `block` with `new` written over it from `offset`.
fn with(mut block: [u8; 16], offset: usize, new: &[u8]) -> [u8; 16] {
    block[offset..offset + new.len()].copy_from_slice(new);
    block
}

impl CodePatch {
    /// Writes `new` at `at` if the code there still reads `expected`.
    ///
    /// # Safety
    /// `at` must be mapped code, `new` valid for any thread that gets there, and `expected` at
    /// least as long as `new`.
    pub unsafe fn write(at: usize, expected: &[u8], new: &[u8]) -> Result<Self, String> {
        let (start, offset, now) = block(at);
        if new.is_empty() || offset + new.len() > 16 || expected.len() < new.len() {
            return Err(format!("the change at {at:#x} doesn't fit one block"));
        }
        if core::slice::from_raw_parts(at as *const u8, expected.len()) != expected {
            return Err(format!("the code at {at:#x} isn't what this build has (another mod?)"));
        }
        let (mut old, mut fresh) = ([0; 16], [0; 16]);
        old[..new.len()].copy_from_slice(&expected[..new.len()]);
        fresh[..new.len()].copy_from_slice(new);
        hooks::swap_code_u128(start, u128::from_le_bytes(now), u128::from_le_bytes(with(now, offset, new)))?;
        Ok(Self { at, len: new.len(), old, new: fresh })
    }

    /// A five-byte `jmp` at `at` to `target`.
    ///
    /// # Safety
    /// As [`CodePatch::write`].
    pub unsafe fn jump(at: usize, expected: &[u8], target: usize) -> Result<Self, String> {
        let rel = i32::try_from(target as i64 - (at as i64 + 5))
            .map_err(|_| format!("{target:#x} is too far from {at:#x}"))?;
        let mut code = [0xE9u8, 0, 0, 0, 0];
        code[1..].copy_from_slice(&rel.to_le_bytes());
        Self::write(at, expected, &code)
    }

    /// Puts the game's own bytes back, if nobody else changed them since.
    pub fn restore(&self) {
        // SAFETY: `write` proved the block is mapped game code, which stays mapped.
        unsafe {
            let (start, offset, now) = block(self.at);
            if now[offset..offset + self.len] == self.new[..self.len] {
                let back = with(now, offset, &self.old[..self.len]);
                let _ = hooks::swap_code_u128(start, u128::from_le_bytes(now), u128::from_le_bytes(back));
            }
        }
    }
}

/// `jmp qword ptr [rip]` and where to: changes no register.
pub fn jump_abs(to: usize) -> [u8; 14] {
    let mut code = [0xFF, 0x25, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    code[6..].copy_from_slice(&(to as u64).to_le_bytes());
    code
}

/// Sends the sixteen-aligned function at `at` to `replacement`. `head` is its first whole
/// instructions, fourteen to sixteen bytes that can run anywhere; `original` gets the address that
/// still runs the game's function.
///
/// # Safety
/// `replacement` must have the function's signature and live as long as the process.
pub unsafe fn detour(at: usize, head: &[u8], replacement: usize, original: &AtomicUsize) -> Result<CodePatch, String> {
    detour_with(at, head, replacement, original, hooks::place_code)
}

unsafe fn detour_with(
    at: usize, head: &[u8], replacement: usize, original: &AtomicUsize,
    place: unsafe fn(&[u8]) -> Result<usize, String>,
) -> Result<CodePatch, String> {
    if at & 15 != 0 || !(14..=16).contains(&head.len()) {
        return Err(format!("{at:#x} can't be changed in one write"));
    }
    if core::slice::from_raw_parts(at as *const u8, head.len()) != head {
        return Err(format!("the code at {at:#x} isn't what this build has (another mod?)"));
    }
    let mut relay = [0u8; 30];
    relay[..head.len()].copy_from_slice(head);
    relay[head.len()..head.len() + 14].copy_from_slice(&jump_abs(at + head.len()));
    // Known before the first call can come through.
    original.store(place(&relay[..head.len() + 14])?, Ordering::Release);
    let mut code = [0x90u8; 16];
    code[..14].copy_from_slice(&jump_abs(replacement));
    CodePatch::write(at, head, &code[..head.len()])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_keeps_the_rest_of_its_block() {
        let block: [u8; 16] = core::array::from_fn(|i| i as u8);
        let changed = with(block, 11, &[0xE9, 1, 2, 3, 4]);
        assert_eq!(&changed[..11], &block[..11]);
        assert_eq!(&changed[11..], &[0xE9, 1, 2, 3, 4]);
        assert_eq!(&jump_abs(0x1122_3344_5566)[..8], &[0xFF, 0x25, 0, 0, 0, 0, 0x66, 0x55]);
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    #[test]
    fn code_is_changed_and_put_back() {
        #[repr(align(16))]
        struct Code([u8; 32]);
        static CODE: Code = Code([0xCC; 32]);
        extern "system" {
            fn LoadLibraryA(name: *const u8) -> usize;
        }
        let at = CODE.0.as_ptr() as usize;
        unsafe {
            LoadLibraryA(c"user32.dll".as_ptr().cast());
            // Not what is there.
            assert!(CodePatch::jump(at + 3, &[0x90; 5], at).is_err());
            // Across two blocks.
            assert!(CodePatch::jump(at + 12, &[0xCC; 5], at).is_err());
            let patch = CodePatch::jump(at + 11, &[0xCC; 5], at + 32).unwrap();
            let read = |i: usize| core::ptr::read_volatile((at + i) as *const u8);
            assert_eq!([read(10), read(11), read(12), read(15), read(16)], [0xCC, 0xE9, 16, 0, 0xCC]);
            patch.restore();
            assert_eq!([read(11), read(12), read(15)], [0xCC; 3]);
        }
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    #[test]
    fn a_function_is_sent_elsewhere_and_still_there() {
        extern "system" {
            fn LoadLibraryA(name: *const u8) -> usize;
            fn VirtualAlloc(at: usize, size: usize, kind: u32, protect: u32) -> *mut u8;
        }
        static ORIGINAL: AtomicUsize = AtomicUsize::new(0);
        extern "C" fn mine(v: u32) -> u32 {
            let original: extern "C" fn(u32) -> u32 = unsafe { core::mem::transmute(ORIGINAL.load(Ordering::Acquire)) };
            if v == 0 { 99 } else { original(v) * 2 }
        }
        // push r15; push r14; push rsi; push rdi; push rbx; sub rsp, 0x30; mov rsi, rdx |
        // lea eax, [rcx + 1]; add rsp, 0x30; pops; ret
        let code = [
            0x41u8, 0x57, 0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x30, 0x48, 0x89, 0xd6,
            0x8D, 0x41, 0x01, 0x48, 0x83, 0xC4, 0x30, 0x5B, 0x5F, 0x5E, 0x41, 0x5E, 0x41, 0x5F, 0xC3,
        ];
        unsafe {
            LoadLibraryA(c"user32.dll".as_ptr().cast());
            let at = VirtualAlloc(0, 4096, 0x3000, 0x40);
            core::ptr::copy_nonoverlapping(code.as_ptr(), at, code.len());
            let call: extern "C" fn(u32) -> u32 = core::mem::transmute(at);
            assert_eq!(call(5), 6);
            unsafe fn place(code: &[u8]) -> Result<usize, String> {
                let page = VirtualAlloc(0, 4096, 0x3000, 0x40);
                core::ptr::copy_nonoverlapping(code.as_ptr(), page, code.len());
                Ok(page as usize)
            }
            let patch = detour_with(at as usize, &code[..14], mine as *const () as usize, &ORIGINAL, place).unwrap();
            assert_eq!((call(5), call(0)), (12, 99));
            patch.restore();
            assert_eq!((call(5), call(0)), (6, 1));
        }
    }
}
