//! Minimal embedded BBC Mods host crate for `vitrainer-bbc.asi`.
//!
//! Provides the exact `bbc_mods::{host, pause_entries, switches}` API expected by
//! `classic-mode`, `undress-wardrobe`, `chainsaw`, and `vi-body`, backed by a
//! thread-safe live detour/chaining engine (`detour`) and an in-memory switch/choice
//! registry driven directly by VITrainer's `BBC Mods` menu (no `mods.ini` I/O and
//! no pause-menu button cloning).

pub mod crash;
pub mod mend;
pub mod detour;
pub mod frame;
pub mod host;
pub mod lang;
pub mod pad;
pub mod pause_entries;
pub mod start;
pub mod switches;

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// Unlocked Photomode's "is Photo Mode open" check, registered by it at start-up. Mods that take
/// over the camera or the controls (VISF's scenes) stand aside while it says yes, so Photo Mode's
/// free camera keeps its inputs and its view.
static PHOTO_MODE_PROBE: AtomicUsize = AtomicUsize::new(0);

pub fn set_photo_mode_probe(probe: fn() -> bool) {
    PHOTO_MODE_PROBE.store(probe as usize, Ordering::Release);
}

pub fn photo_mode_active() -> bool {
    let probe = PHOTO_MODE_PROBE.load(Ordering::Acquire);
    probe != 0 && unsafe { core::mem::transmute::<usize, fn() -> bool>(probe) }()
}

static CLUB_STAGE_UNLOCK: AtomicBool = AtomicBool::new(false);

/// Set by VISF's strip club job while the player is clocked into a stage shift; Classic Mode then
/// keeps jump / climb / vault working so the player can get onto the stage.
pub fn set_club_stage_unlock(on: bool) {
    CLUB_STAGE_UNLOCK.store(on, Ordering::Release);
}

pub fn club_stage_unlock_active() -> bool {
    CLUB_STAGE_UNLOCK.load(Ordering::Acquire)
}

