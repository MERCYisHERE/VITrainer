//! Undoing this plugin's game patches when it shuts down, so a hot reload (VITrainer's
//! Reload plug-ins, VISE's plugin watch) can install the new copy: VISE keeps the old copy
//! loaded and calls its shutdown, but without this the game's calls still went through the
//! old copy's thunks, the new copy's install found those calls already changed and
//! (rightly) refused, and first person stayed off until the game restarted.

use larp_loader::callhook::{self, Before};
use std::sync::Mutex;

struct Patch {
    site: usize,
    before: [u8; 5],
    after: [u8; 5],
}

static PATCHES: Mutex<Vec<Patch>> = Mutex::new(Vec::new());

fn read5(at: usize) -> [u8; 5] {
    let mut out = [0u8; 5];
    // SAFETY: the callers' mapped title code.
    unsafe { std::ptr::copy_nonoverlapping(at as *const u8, out.as_mut_ptr(), 5) };
    out
}

/// `callhook::redirect_call`, remembering the call it replaced.
///
/// # Safety
/// As `callhook::redirect_call`.
pub unsafe fn redirect_call(site: usize, target: usize, before: Before) -> Result<(), String> {
    let old = read5(site);
    unsafe { callhook::redirect_call(site, target, before) }.map_err(|e| e.to_string())?;
    PATCHES.lock().unwrap_or_else(|e| e.into_inner()).push(Patch { site, before: old, after: read5(site) });
    Ok(())
}

/// Puts back every call this copy redirected, newest first, with the other threads paused.
/// A site another mod has changed since is left alone (its patch stays intact). Returns
/// (put back, left alone).
pub fn restore_all() -> (usize, usize) {
    let patches: Vec<Patch> = std::mem::take(&mut *PATCHES.lock().unwrap_or_else(|e| e.into_inner()));
    if patches.is_empty() {
        return (0, 0);
    }
    crate::thread_pause::with_other_threads_paused(|| {
        let (mut back, mut left) = (0, 0);
        for p in patches.iter().rev() {
            if read5(p.site) == p.after && unsafe { callhook::patch_bytes(p.site, &p.after, &p.before) }.is_ok() {
                back += 1;
            } else {
                left += 1;
            }
        }
        (back, left)
    })
}
