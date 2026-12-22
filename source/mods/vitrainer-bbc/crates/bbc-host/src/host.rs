//! Host detour, call-site redirect, and TLS index helpers expected by BBC mods.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows_sys::Win32::System::Threading::GetCurrentProcess;

pub type DetourFn = fn(
    target: usize,
    entry: &[u8],
    rip_rel: &[usize],
    hook: usize,
    original: &AtomicUsize,
) -> Result<(), String>;

pub type CallSiteFn = fn(target: usize, old: &[u8; 5], hook: usize) -> Result<(), String>;

const RVA_GAME_TLS_INDEX: usize = 0x06E0_8B2C;
const RVA_NATIVES_LOCK: usize = 0x0AAD_44E0;

static DETOUR: OnceLock<DetourFn> = OnceLock::new();
static CALL_SITE: OnceLock<CallSiteFn> = OnceLock::new();
static TITLE_TLS_INDEX: AtomicU32 = AtomicU32::new(u32::MAX);
static TLS_VERIFIED: AtomicBool = AtomicBool::new(false);
static TITLE_BASE: AtomicUsize = AtomicUsize::new(0);

fn safe_read<T: Copy + Default>(addr: usize) -> Option<T> {
    if addr < 0x1_0000 || addr >= 0x0000_7FFF_FFFF_0000 {
        return None;
    }
    let mut val = T::default();
    let mut got = 0usize;
    let ok = unsafe {
        ReadProcessMemory(
            GetCurrentProcess(),
            addr as *const core::ffi::c_void,
            (&mut val as *mut T).cast(),
            std::mem::size_of::<T>(),
            &mut got,
        )
    };
    (ok != 0 && got == std::mem::size_of::<T>()).then_some(val)
}

/// Reconcile one synthetic child in the game's CatalogNode without truncating
/// other mods' visible children. Called under the title's catalog query lock.
/// Old pointer arrays remain alive because an open shop may retain a view.
pub unsafe fn catalog_child_visibility(
    parent: usize, child: usize, hash: u32, visible: bool, insert_before: Option<u32>,
) -> Option<Vec<u32>> {
    let kids = safe_read::<usize>(parent.checked_add(0x18)?)?;
    let count = safe_read::<u16>(parent + 0x20)? as usize;
    let capacity = safe_read::<u16>(parent + 0x22)? as usize;
    if count > capacity || capacity > 64 || (visible && safe_read::<u32>(child)? != hash) {
        return None;
    }
    let mut current = Vec::with_capacity(count);
    for index in 0..count {
        let ptr = safe_read::<usize>(kids + index * 8)?;
        current.push((ptr, safe_read::<u32>(ptr)?));
    }
    let mut next = current.clone();
    next.retain(|&(_, id)| id != hash);
    if visible {
        let index = insert_before.and_then(|before| next.iter().position(|&(_, id)| id == before))
            .unwrap_or(next.len());
        next.insert(index, (child, hash));
    }
    if next != current {
        if next.is_empty() || next.len() > 64 { return None; }
        let count = next.len() as u16;
        let pointers = next.iter().map(|&(ptr, _)| ptr).collect::<Vec<_>>();
        let pointers = Box::leak(pointers.into_boxed_slice());
        // The parent was resolved from the live game catalog by the caller.
        unsafe {
            std::ptr::write((parent + 0x18) as *mut usize, pointers.as_mut_ptr() as usize);
            std::ptr::write((parent + 0x22) as *mut u16, count);
            std::ptr::write((parent + 0x20) as *mut u16, count);
        }
    }
    Some(next.into_iter().map(|(_, id)| id).collect())
}

#[cfg(test)]
#[test]
fn catalog_tabs_can_be_enabled_in_either_order() {
    #[repr(C)]
    struct Node {
        hash: u32,
        padding: [u8; 20],
        kids: usize,
        count: u16,
        capacity: u16,
    }
    let native = Node { hash: 1, padding: [0; 20], kids: 0, count: 0, capacity: 0 };
    let mv = Node { hash: 0xBEBE_3000, padding: [0; 20], kids: 0, count: 0, capacity: 0 };
    let body = Node { hash: 0xBEBE_6000, padding: [0; 20], kids: 0, count: 0, capacity: 0 };
    let mut pointers = [&native as *const Node as usize];
    let mut root = Node { hash: 2, padding: [0; 20], kids: pointers.as_mut_ptr() as usize, count: 1, capacity: 1 };
    let parent = &mut root as *mut Node as usize;
    let mv_ptr = &mv as *const Node as usize;
    let body_ptr = &body as *const Node as usize;
    unsafe {
        assert_eq!(catalog_child_visibility(parent, mv_ptr, mv.hash, true, None), Some(vec![1, mv.hash]));
        assert_eq!(catalog_child_visibility(parent, body_ptr, body.hash, true, Some(mv.hash)), Some(vec![1, body.hash, mv.hash]));
        assert_eq!(catalog_child_visibility(parent, mv_ptr, mv.hash, false, None), Some(vec![1, body.hash]));
        assert_eq!(catalog_child_visibility(parent, mv_ptr, mv.hash, true, None), Some(vec![1, body.hash, mv.hash]));
        assert_eq!(catalog_child_visibility(parent, body_ptr, body.hash, false, None), Some(vec![1, mv.hash]));
        assert_eq!(catalog_child_visibility(parent, body_ptr, body.hash, true, Some(mv.hash)), Some(vec![1, body.hash, mv.hash]));
    }
    assert_eq!(root.count, 3);
}

pub fn set_detour(detour: DetourFn) {
    let _ = DETOUR.set(detour);
}

pub fn set_call_site(call_site: CallSiteFn) {
    let _ = CALL_SITE.set(call_site);
}

pub fn set_title_tls_index(index: u32) {
    TITLE_TLS_INDEX.store(index, Ordering::Release);
    TLS_VERIFIED.store(false, Ordering::Release);
}

/// The title image base, so the TLS slot can be checked live (see `title_tls_index`).
pub fn set_title_base(base: usize) {
    TITLE_BASE.store(base, Ordering::Release);
}

/// The title's TLS slot. Until it has been confirmed on a thread that holds the natives lock,
/// each call checks it live (`resolve_thread_block`), so every mod that reads the slot (Undress,
/// Lucia Emotes, Chainsaw, VI Body) gets the live one even when the host maps the title's TLS
/// somewhere other than the index read at startup.
pub fn title_tls_index() -> Option<u32> {
    if !TLS_VERIFIED.load(Ordering::Acquire) {
        let base = TITLE_BASE.load(Ordering::Acquire);
        if base != 0 {
            let _ = resolve_thread_block(base);
        }
        static TRIES: AtomicU32 = AtomicU32::new(0);
        if !TLS_VERIFIED.load(Ordering::Acquire) && TRIES.fetch_add(1, Ordering::Relaxed) == 20_000 {
            tracing::warn!(
                "bbc-host: title TLS slot still unconfirmed after 20000 checks (using {})",
                TITLE_TLS_INDEX.load(Ordering::Acquire)
            );
        }
    }
    let idx = TITLE_TLS_INDEX.load(Ordering::Acquire);
    (idx != u32::MAX).then_some(idx)
}

/// Resolves the current thread's GTA 6 TLS block (`gs:[0x58][slot]`).
///
/// DLL-mapped Scarlett hosts (VODKA, LARP, etc.) frequently place the title's TLS block
/// in a Windows TLS slot other than 0 (or populate `_tls_index` after plugin init).
/// Once any script thread enters while holding `RVA_NATIVES_LOCK`, this verifies or
/// auto-discovers the exact live slot in `0..128` by matching `[block + 0x1454]` against
/// the lock owner TID, caches it in `TITLE_TLS_INDEX`, and uses an O(1) fast path thereafter.
pub fn resolve_thread_block(base: usize) -> usize {
    let tls_arr: usize;
    // SAFETY: reads TEB->ThreadLocalStoragePointer of the current thread.
    unsafe {
        std::arch::asm!(
            "mov {}, qword ptr gs:[0x58]",
            out(reg) tls_arr,
            options(nostack, readonly, preserves_flags)
        );
    }
    if tls_arr < 0x1_0000 {
        return 0;
    }

    let cur_idx = TITLE_TLS_INDEX.load(Ordering::Acquire);
    if TLS_VERIFIED.load(Ordering::Acquire) {
        if cur_idx < 128 {
            return safe_read::<usize>(tls_arr + (cur_idx as usize) * 8).unwrap_or(0);
        }
        return 0;
    }

    if base != 0 {
        let pe_idx = safe_read::<u32>(base + RVA_GAME_TLS_INDEX).unwrap_or(u32::MAX);
        let owner = safe_read::<u64>(base + RVA_NATIVES_LOCK)
            .map(|w| (w >> 32) as u32)
            .unwrap_or(u32::MAX);

        if owner != 0 && owner != u32::MAX {
            // 1. Check current index and live PE _tls_index first.
            for &cand in &[cur_idx, pe_idx] {
                if cand < 128 {
                    if let Some(blk) = safe_read::<usize>(tls_arr + (cand as usize) * 8) {
                        if blk >= 0x1_0000 && safe_read::<u32>(blk + 0x1454) == Some(owner) {
                            if cand != cur_idx {
                                TITLE_TLS_INDEX.store(cand, Ordering::Release);
                            }
                            tracing::info!(
                                "bbc-host: confirmed live title TLS slot = {cand} (startup index {cur_idx}, owner={owner:#x})"
                            );
                            TLS_VERIFIED.store(true, Ordering::Release);
                            return blk;
                        }
                    }
                }
            }
            // 2. Scan Windows TLS slots 0..128 for the slot whose [block+0x1454] == lock owner TID.
            // Only if exactly one slot matches, so a stray match elsewhere can never be cached.
            let me = unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() };
            let mut found: Option<(u32, usize)> = None;
            let mut matches = 0u32;
            for slot in 0..128u32 {
                if slot == cur_idx || slot == pe_idx {
                    continue;
                }
                let Some(blk) = safe_read::<usize>(tls_arr + (slot as usize) * 8) else {
                    continue;
                };
                if blk >= 0x1_0000 && safe_read::<u32>(blk + 0x1454) == Some(owner) {
                    matches += 1;
                    found.get_or_insert((slot, blk));
                }
            }
            if let Some((slot, blk)) = found.filter(|_| matches == 1) {
                TITLE_TLS_INDEX.store(slot, Ordering::Release);
                TLS_VERIFIED.store(true, Ordering::Release);
                tracing::info!(
                    "bbc-host: auto-discovered live title TLS slot = {slot} (startup index {cur_idx}, pe={pe_idx}, owner={owner:#x}, on owner thread: {})",
                    owner == me
                );
                return blk;
            }
        } else if pe_idx < 128 && pe_idx != cur_idx {
            TITLE_TLS_INDEX.store(pe_idx, Ordering::Release);
            return safe_read::<usize>(tls_arr + (pe_idx as usize) * 8).unwrap_or(0);
        }
    }

    if cur_idx < 128 {
        safe_read::<usize>(tls_arr + (cur_idx as usize) * 8).unwrap_or(0)
    } else {
        0
    }
}

pub fn detour(
    target: usize,
    entry: &[u8],
    hook: usize,
    original: &AtomicUsize,
) -> Result<(), String> {
    detour_rip(target, entry, &[], hook, original)
}

pub fn detour_rip(
    target: usize,
    entry: &[u8],
    rip_rel: &[usize],
    hook: usize,
    original: &AtomicUsize,
) -> Result<(), String> {
    if let Some(d) = DETOUR.get() {
        d(target, entry, rip_rel, hook, original)
    } else {
        unsafe { crate::detour::detour_or_chain(target, entry, rip_rel, hook, original).map(|_| ()) }
    }
}

pub fn call_site(target: usize, old: &[u8; 5], hook: usize) -> Result<(), String> {
    if let Some(f) = CALL_SITE.get() {
        f(target, old, hook)
    } else {
        unsafe { crate::detour::call_site(target, old, hook) }
    }
}

pub unsafe fn write_slot(addr: usize, value: usize) -> Result<(), String> {
    use windows_sys::Win32::System::Memory::{PAGE_PROTECTION_FLAGS, PAGE_READWRITE, VirtualProtect};
    let mut old: PAGE_PROTECTION_FLAGS = 0;
    let size = std::mem::size_of::<usize>();
    if unsafe { VirtualProtect(addr as *const _, size, PAGE_READWRITE, &mut old) } == 0 {
        return Err(format!("VirtualProtect failed at {addr:#x}"));
    }
    unsafe { std::ptr::write_volatile(addr as *mut usize, value) };
    let mut ignored: PAGE_PROTECTION_FLAGS = 0;
    unsafe { VirtualProtect(addr as *const _, size, old, &mut ignored) };
    Ok(())
}
