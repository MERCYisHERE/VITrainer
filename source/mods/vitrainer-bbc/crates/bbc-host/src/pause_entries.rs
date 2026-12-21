//! Localized & dynamic game text label overrides served via GTA 6's `CTheText`
//! lookup hook (`RVA_TEXT_LOOKUP = 0x0375_D280`, chained cleanly onto `vitrainer_core.dll`).
//!
//! Deliberately omits BBC's Pause Menu sidebar button cloning because all mod toggles
//! live directly inside VITrainer's `BBC Mods` menu.

use std::ffi::{CStr, c_char, c_void};
use std::sync::{Mutex, OnceLock};
use std::sync::atomic::{AtomicUsize, Ordering};

const RVA_TEXT_LOOKUP: usize = 0x0375_D280;
const PROLOGUE_TEXT_LOOKUP: &[u8] = &[
    0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x40, 0x45, 0x31, 0xC9, 0x31, 0xF6,
];

const DYN_RING_SLOTS: usize = 256;
const DYN_BUF_LEN: usize = 256;

struct DynRing {
    ring: Box<[[u8; DYN_BUF_LEN]; DYN_RING_SLOTS]>,
    next: usize,
    entries: Vec<(u32, *const c_char)>,
}

// SAFETY: pointers in `entries` always point into our heap-pinned `ring` buffer,
// which is allocated once for the lifetime of the process.
unsafe impl Send for DynRing {}

static ORIG_TEXT_LOOKUP: AtomicUsize = AtomicUsize::new(0);
static LABELS: Mutex<Vec<(u32, &'static CStr)>> = Mutex::new(Vec::new());
static DYN_LABELS: OnceLock<Mutex<DynRing>> = OnceLock::new();

fn dyn_labels() -> &'static Mutex<DynRing> {
    DYN_LABELS.get_or_init(|| {
        Mutex::new(DynRing {
            ring: Box::new([[0u8; DYN_BUF_LEN]; DYN_RING_SLOTS]),
            next: 0,
            entries: Vec::new(),
        })
    })
}

/// Serves a dynamic runtime UTF-8 string for `hash` (`None` removes the override).
pub fn set_dynamic_label(hash: u32, text: Option<&str>) {
    let mut d = dyn_labels().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(s) = text {
        let cleaned: String = s.chars().filter(|&c| c != '\0').collect();
        let mut end = cleaned.len().min(DYN_BUF_LEN - 1);
        while end > 0 && !cleaned.is_char_boundary(end) {
            end -= 1;
        }
        let bytes = &cleaned.as_bytes()[..end];
        if let Some(&(_, ptr)) = d.entries.iter().find(|(h, _)| *h == hash) {
            let cur = unsafe { CStr::from_ptr(ptr) }.to_bytes();
            if cur == bytes {
                return;
            }
        }
        let slot = d.next;
        d.next = (d.next + 1) % DYN_RING_SLOTS;
        let buf = &mut d.ring[slot];
        buf[..bytes.len()].copy_from_slice(bytes);
        buf[bytes.len()] = 0;
        let ptr = buf.as_ptr() as *const c_char;
        d.entries.retain(|(h, _)| *h != hash);
        d.entries.push((hash, ptr));
    } else {
        d.entries.retain(|(h, _)| *h != hash);
    }
}

/// Serves a static `CStr` for `hash` (`None` restores the game's original text).
pub fn set_label(hash: u32, text: Option<&'static CStr>) {
    let mut l = LABELS.lock().unwrap_or_else(|e| e.into_inner());
    l.retain(|(h, _)| *h != hash);
    if let Some(t) = text {
        l.push((hash, t));
    }
}

unsafe extern "system" fn hook_text_lookup(ctx: *mut c_void, hash: u32, flag: u32) -> *const c_char {
    if let Some(m) = DYN_LABELS.get()
        && let Ok(d) = m.try_lock()
        && let Some(&(_, ptr)) = d.entries.iter().find(|(h, _)| *h == hash)
    {
        return ptr;
    }
    if let Ok(l) = LABELS.try_lock()
        && let Some((_, t)) = l.iter().find(|(h, _)| *h == hash)
    {
        return t.as_ptr();
    }
    type Orig = unsafe extern "system" fn(*mut c_void, u32, u32) -> *const c_char;
    let orig = ORIG_TEXT_LOOKUP.load(Ordering::Acquire);
    if orig == 0 {
        return std::ptr::null();
    }
    let f: Orig = unsafe { std::mem::transmute(orig) };
    unsafe { f(ctx, hash, flag) }
}

/// Installs the chained text-lookup hook at `RVA_TEXT_LOOKUP` (`0x0375_D280`).
pub fn install_text_hook(base: usize) {
    match unsafe {
        crate::detour::detour_or_chain(
            base + RVA_TEXT_LOOKUP,
            PROLOGUE_TEXT_LOOKUP,
            &[],
            hook_text_lookup as *const () as usize,
            &ORIG_TEXT_LOOKUP,
        )
    } {
        Ok(mode) => tracing::info!("bbc-host: text lookup hook placed ({mode})"),
        Err(e) => tracing::warn!("bbc-host: text lookup hook failed: {e}"),
    }
}
