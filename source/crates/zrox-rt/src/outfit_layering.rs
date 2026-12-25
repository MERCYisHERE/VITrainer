//! Unrestricted clothing & accessory layering for VITrainer outfits.
//!
//! GTA VI's `OUTFIT_ADD_ITEM` accepts arbitrary combinations of clothing and accessories, and the
//! MetaPed drawable builder (`0x0279_1FA0`) and ped component table (`[ped_appearance + 0x160]`)
//! both handle dynamic lists with zero per-slot caps. The sole routine that evicts conflicting or
//! same-slot items (such as Bodysuit ↔ Jacket, or multiple items in the same clothing/jewelry
//! category) is `COutfitBuilder::ResolveConflicts` (`g::OUTFIT_RESOLVE_CONFLICTS`, `0x0279_1BB0`).
//!
//! This prologue detour intercepts `ResolveConflicts`: when the outfit being compiled belongs to a
//! VITrainer request (matched by `*(u64*)(builder + 0x100)` against `character_swap`'s trainer
//! request table, marked synchronously before `OUTFIT_SUBMIT` enqueues the worker job), we return
//! immediately so every item in the user's outfit stays intact. All non-trainer outfits (NPCs,
//! missions, cutscenes, native wardrobe) run through the original trampoline unchanged.

use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

#[allow(unused_imports)]
use zrox_layout::game as g;

/// Original `COutfitBuilder::ResolveConflicts` trampoline (moved 17-byte prologue + jump back).
static TRAMPOLINE: AtomicUsize = AtomicUsize::new(0);
/// Whether the bypass is active (enabled automatically on first `ensure_installed()`).
static ACTIVE: AtomicBool = AtomicBool::new(false);
/// Offset inside `COutfitBuilder` (`rsi` in `0x0279_1FA0`, populated by `0x0277_6400`) holding the
/// 64-bit `id_lo` (`id | filed << 32`) of the outfit request being compiled.
const BUILDER_REQUEST_ID_LO: usize = 0x100;
/// Offset inside `COutfitBuilder` holding the low-nibble outfit kind (`3` = composed outfit).
const BUILDER_KIND_FLAGS: usize = 0x108;
/// Offset inside `COutfitBuilder` holding the composed item count (`u32`) and item array pointer
/// (`*const u8`, stride `0x18`, item hash at `+0`). Verified at `0x0279_1CC5..0x0279_1CEF`.
const BUILDER_ITEM_COUNT: usize = 0x114;
const BUILDER_ITEM_PTR: usize = 0x118;
const BUILDER_ITEM_STRIDE: usize = 0x18;

/// 17-byte non-relative prologue:
/// `push rbp; push r15; push r14; push r13; push r12; push rsi; push rdi; push rbx; mov eax, 0x6088`
#[allow(dead_code)]
const PROLOGUE: usize = 17;

/// Installs the conflict-resolver bypass once (idempotent, safe to call before every trainer
/// outfit request).
pub fn ensure_installed() {
    if ACTIVE.load(Ordering::Acquire) && TRAMPOLINE.load(Ordering::Acquire) != 0 {
        return;
    }
    // SAFETY: called from the runtime inside a linked game.
    match unsafe { imp::install() } {
        Ok(()) => {
            ACTIVE.store(true, Ordering::Release);
            crate::log::write("outfit layering: unrestricted layering hook installed");
        }
        Err(error) => {
            crate::log::write(&alloc::format!("outfit layering: couldn't install hook ({error})"));
        }
    }
}

unsafe fn is_player_composed_builder(builder: usize) -> bool {
    let kind = core::ptr::read_unaligned((builder + BUILDER_KIND_FLAGS) as *const u8) & 0x0F;
    if kind != 3 {
        return false;
    }
    let count = core::ptr::read_unaligned((builder + BUILDER_ITEM_COUNT) as *const u32) as usize;
    let items_ptr = core::ptr::read_unaligned((builder + BUILDER_ITEM_PTR) as *const usize);
    if count == 0 || count > 256 || items_ptr < 0x1_0000 {
        return false;
    }
    let mut hashes = [0u32; 256];
    for (i, slot) in hashes.iter_mut().enumerate().take(count) {
        *slot = core::ptr::read_unaligned((items_ptr + i * BUILDER_ITEM_STRIDE) as *const u32);
    }
    crate::character_swap::is_player_composed_hashes(&hashes[..count])
}

extern "C" fn hooked(builder: usize) {
    if ACTIVE.load(Ordering::Acquire) && builder >= 0x1_0000 {
        // SAFETY: `COutfitBuilder` is a live game object passed in `rcx` by `0x0279_1FCA`,
        // initialized with `request_id` at `+0x100` by `0x0277_6400` and item list at `+0x114/+0x118`.
        let id_lo = unsafe { core::ptr::read_unaligned((builder + BUILDER_REQUEST_ID_LO) as *const u64) };
        if crate::character_swap::is_trainer_request_lo(id_lo)
            || unsafe { is_player_composed_builder(builder) }
        {
            return;
        }
    }
    let t = TRAMPOLINE.load(Ordering::Acquire);
    if t != 0 {
        // SAFETY: trampoline executes the moved 17-byte prologue and jumps back to `entry + 17`.
        let original: extern "C" fn(usize) = unsafe { core::mem::transmute(t) };
        original(builder);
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

    fn prologue() -> &'static [u8] {
        &g::OUTFIT_RESOLVE_CONFLICTS.bytes[..PROLOGUE]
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

    unsafe fn is_trampoline(t: usize, entry: usize) -> bool {
        let need = PROLOGUE + RELAY.len() + 8;
        if t == 0 || !crate::sys::query(t).is_some_and(|r| r.readable() && r.base.saturating_add(r.size) >= t + need) {
            return false;
        }
        let moved = core::slice::from_raw_parts(t as *const u8, PROLOGUE);
        let jmp = core::slice::from_raw_parts((t + PROLOGUE) as *const u8, RELAY.len());
        let back = core::ptr::read_unaligned((t + PROLOGUE + TARGET_AT) as *const u64) as usize;
        moved == prologue() && jmp == RELAY && back == entry + PROLOGUE
    }

    pub unsafe fn install() -> Result<(), String> {
        let base = crate::hooks::game_base();
        if base == 0 {
            return Err(String::from("not linked"));
        }
        let entry = base + g::OUTFIT_RESOLVE_CONFLICTS.rva as usize;
        let head = core::slice::from_raw_parts(entry as *const u8, PROLOGUE);
        if head == prologue() {
            let t = crate::hooks::detour_prologue(
                base,
                crate::hooks::game_size(),
                g::OUTFIT_RESOLVE_CONFLICTS.rva,
                prologue(),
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

    /// Points `OUTFIT_RESOLVE_CONFLICTS` back at the game's own code through the trampoline.
    pub fn uninstall() {
        ACTIVE.store(false, Ordering::Release);
        let t = TRAMPOLINE.load(Ordering::Acquire);
        let base = crate::hooks::game_base();
        if t != 0 && base != 0 {
            let entry = base + g::OUTFIT_RESOLVE_CONFLICTS.rva as usize;
            // SAFETY: our own detour's entry; the trampoline stays mapped for worker threads.
            let _ = unsafe { set_entry_target(entry, t) };
        }
    }
}

#[cfg(not(all(target_os = "windows", target_arch = "x86_64")))]
mod imp {
    use alloc::string::String;

    pub unsafe fn install() -> Result<(), String> {
        let _ = super::hooked as extern "C" fn(usize);
        Err(String::from("no game on this platform"))
    }

    pub fn uninstall() {
        super::ACTIVE.store(false, core::sync::atomic::Ordering::Release);
    }
}

pub use imp::uninstall;
