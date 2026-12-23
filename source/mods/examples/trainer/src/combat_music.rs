//! Suppress combat and wanted music while leaving radio, SFX, and user audio settings intact.

use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use zrox::__private::rt::{engine, hooks, link, sys};
use zrox::{Error, Flow, Game, Result};

const KEY: &str = "gameplay.mute_combat_music";
const FLAG: u32 = 22; // WantedMusicDisabled, audio flag table at 0x6682a80.
const FLAG_NAME: u32 = 0x5d16_d1fa;
const FLAG_TABLE: u32 = 0x0668_2a80;
const FLAG_SET: u32 = 0x0485_9480;

// Per-frame interactive music / oneshot category linear gain setter (0x051fdac0)
// and audio settings dynamic mixer scene variable setter (0x05320c60).
// Radio uses its own controller (0x07594920) and slider 1 (0xc63ceff9), untouched here.
const CAT_SET_GAIN: u32 = 0x051f_dac0;
const MIX_SET_VAR: u32 = 0x0532_0c60;
const INTERACTIVE_MUSIC_BLOCK: u32 = 0x005d_c180; // call 0x051fdac0 at +8 (INTERACTIVE_MUSIC)
const INTERACTIVE_MUSIC_HEAD: [u8; 16] = [0xc5,0xf0,0x54,0xf0,0xc5,0xf8,0x28,0xce,0xe8,0x33,0x19,0xc2,0x04,0x44,0x8b,0x4e];
const MUSIC_ONESHOT_BLOCK: u32 = 0x005d_c1a0; // call 0x051fdac0 at +4 (MUSIC_ONESHOT)
const MUSIC_ONESHOT_HEAD: [u8; 16] = [0x20,0x48,0x89,0xf1,0xe8,0x17,0x19,0xc2,0x04,0xc5,0xf8,0x28,0x74,0x24,0x30,0xc5];
const MUSIC_MIX_VAR_BLOCK: u32 = 0x005d_b900; // call 0x05320c60 at +4 (Music Volume var 0x7db0f2dc)
const MUSIC_MIX_VAR_HEAD: [u8; 16] = [0xdc,0xf2,0xb0,0x7d,0xe8,0x57,0x53,0xd4,0x04,0xb9,0x04,0x00,0x00,0x00,0xe8,0xad];

const SHOOTING: u32 = 0x0214_4960;
const IN_COMBAT: u32 = 0x050a_0e20;
const COMBAT_TAIL_MS: u64 = 12_000;

struct PatchSite {
    block: u32,
    original: [u8; 16],
    patched: u128,
}

static ENABLED: AtomicBool = AtomicBool::new(false);
static MUTED: AtomicBool = AtomicBool::new(false);
static GENERATION: AtomicU32 = AtomicU32::new(0);
static CAT_WRITES: AtomicU32 = AtomicU32::new(0);
static MIX_WRITES: AtomicU32 = AtomicU32::new(0);
static PATCHES: zrox::host::Mutex<Vec<PatchSite>> = zrox::host::Mutex::new(Vec::new());

fn readable(address: usize, size: usize) -> bool {
    sys::query(address).is_some_and(|r| r.readable() && address.checked_add(size).is_some_and(|end| end <= r.base + r.size))
}

fn matches(rva: u32, bytes: &[u8; 16]) -> bool {
    let address = link::game_addr(rva);
    readable(address, 16) && unsafe { engine::rd::<[u8; 16]>(address) } == *bytes
}

unsafe extern "C" fn cat_gain(ctrl: usize, gain: f32, duration: f32, time: u32, flags: u32) {
    let set: extern "C" fn(usize, f32, f32, u32, u32) = core::mem::transmute(link::game_addr(CAT_SET_GAIN));
    if MUTED.load(Relaxed) {
        CAT_WRITES.fetch_add(1, Relaxed);
        set(ctrl, 0.0, duration, time, flags);
    } else {
        set(ctrl, gain, duration, time, flags);
    }
}

unsafe extern "C" fn mix_var(scene: usize, var_hash: u32, value: f32) {
    let set: extern "C" fn(usize, u32, f32) = core::mem::transmute(link::game_addr(MIX_SET_VAR));
    if MUTED.load(Relaxed) {
        MIX_WRITES.fetch_add(1, Relaxed);
        set(scene, var_hash, 1.0);
    } else {
        set(scene, var_hash, value);
    }
}

fn make_relay(target_fn: usize, label: &'static str) -> Result<usize> {
    let mut relay = [0u8; 14];
    relay[..6].copy_from_slice(&[0xff, 0x25, 0, 0, 0, 0]);
    relay[6..].copy_from_slice(&(target_fn as u64).to_le_bytes());
    unsafe { hooks::place_code(&relay) }.map_err(|_| Error::Refused(label))
}

fn patch_call(block: u32, head: [u8; 16], call_offset: usize, relay: usize) -> Result<PatchSite> {
    let at = link::game_addr(block);
    let call_end = at + call_offset + 5;
    let delta = i32::try_from(relay as i64 - call_end as i64)
        .map_err(|_| Error::Refused("combat music relay is out of range"))?;
    let mut replacement = head;
    replacement[call_offset + 1..call_offset + 5].copy_from_slice(&delta.to_le_bytes());
    let patched = u128::from_le_bytes(replacement);
    unsafe { hooks::swap_code_u128(at, u128::from_le_bytes(head), patched) }
        .map_err(|_| Error::Refused("combat music callsite has changed"))?;
    Ok(PatchSite { block, original: head, patched })
}

fn rollback(sites: &mut Vec<PatchSite>) {
    while let Some(site) = sites.pop() {
        if let Err(error) = unsafe {
            hooks::swap_code_u128(link::game_addr(site.block), site.patched, u128::from_le_bytes(site.original))
        } {
            zrox::log!("Combat music: restoring 0x{:x} failed: {error}", site.block);
        }
    }
}

fn install() -> Result<()> {
    let mut patches = PATCHES.lock();
    if !patches.is_empty() { return Ok(()); }
    let flag = link::game_addr(FLAG_TABLE) + FLAG as usize * 4;
    if link::game_timestamp() != 0x6af7_83d4 || !readable(flag, 4)
        || unsafe { engine::rd::<u32>(flag) } != FLAG_NAME
        || !matches(FLAG_SET, &[0x48,0x63,0xc1,0x4c,0x8d,0x05,0xd6,0x2c,0x29,0x06,0x45,0x8b,0x8c,0x80,0x3c,0x6e])
        || !matches(CAT_SET_GAIN, &[0xc5,0xfa,0x10,0x01,0xc5,0xfa,0x10,0x59,0x14,0xc5,0xd8,0x57,0xe4,0x8b,0x44,0x24])
        || !matches(MIX_SET_VAR, &[0x4c,0x63,0x81,0xd0,0x00,0x00,0x00,0x4d,0x85,0xc0,0x74,0x28,0x4e,0x8d,0x0c,0xc5])
        || !matches(INTERACTIVE_MUSIC_BLOCK, &INTERACTIVE_MUSIC_HEAD)
        || !matches(MUSIC_ONESHOT_BLOCK, &MUSIC_ONESHOT_HEAD)
        || !matches(MUSIC_MIX_VAR_BLOCK, &MUSIC_MIX_VAR_HEAD)
        || !matches(SHOOTING, &[0x48,0x83,0xec,0x28,0x48,0x85,0xc9,0x74,0x1f,0x8b,0x89,0x9c,0x00,0x00,0x00,0xe8])
        || !matches(IN_COMBAT, &[0x56,0x57,0x53,0x48,0x83,0xec,0x20,0x48,0x89,0xcf,0x8b,0x89,0x9c,0x00,0x00,0x00]) {
        return Err(Error::Unsupported("combat music on this game build"));
    }
    let cat_relay = make_relay(cat_gain as *const () as usize, "could not create music category relay")?;
    let mix_relay = make_relay(mix_var as *const () as usize, "could not create music mix relay")?;
    let mut installed = Vec::with_capacity(3);
    for (block, head, offset, relay) in [
        (INTERACTIVE_MUSIC_BLOCK, INTERACTIVE_MUSIC_HEAD, 8, cat_relay),
        (MUSIC_ONESHOT_BLOCK, MUSIC_ONESHOT_HEAD, 4, cat_relay),
        (MUSIC_MIX_VAR_BLOCK, MUSIC_MIX_VAR_HEAD, 4, mix_relay),
    ] {
        match patch_call(block, head, offset, relay) {
            Ok(site) => installed.push(site),
            Err(error) => {
                rollback(&mut installed);
                return Err(error);
            }
        }
    }
    *patches = installed;
    Ok(())
}

fn set_flag(on: bool) {
    // Reference-counted implementation used by SET_AUDIO_FLAG.
    let set: extern "C" fn(u32, bool) = unsafe { core::mem::transmute(link::game_addr(FLAG_SET)) };
    set(FLAG, on);
}

fn set_muted(muted: bool) {
    if MUTED.swap(muted, Relaxed) != muted {
        let cat = CAT_WRITES.swap(0, Relaxed);
        let mix = MIX_WRITES.swap(0, Relaxed);
        zrox::log!("Combat music: suppression={muted}, muted writes since last transition (category={cat}, mix={mix})");
    }
}

fn update(g: &Game<'_>, last_combat: &mut Option<u64>) {
    let Ok(me) = g.player() else { set_muted(false); *last_combat = None; return; };
    if engine::cutscene_camera_active() { set_muted(false); *last_combat = None; return; }
    let ped = me.entity().address();
    let shooting: extern "C" fn(usize) -> bool = unsafe { core::mem::transmute(link::game_addr(SHOOTING)) };
    let combat: extern "C" fn(usize, usize) -> bool = unsafe { core::mem::transmute(link::game_addr(IN_COMBAT)) };
    let now = g.now_ms();
    if shooting(ped) || combat(ped, 0) { *last_combat = Some(now); }
    let wanted = me.wanted_level().is_ok_and(|level| level > 0);
    set_muted(wanted || last_combat.is_some_and(|last| now.saturating_sub(last) < COMBAT_TAIL_MS));
}

pub fn enabled() -> bool { ENABLED.load(Relaxed) }

fn apply(g: &Game<'_>, on: bool) -> Result<()> {
    if enabled() == on { return Ok(()); }
    if on { install()?; }
    set_flag(on);
    ENABLED.store(on, Relaxed);
    let generation = GENERATION.fetch_add(1, Relaxed).wrapping_add(1);
    if !on { set_muted(false); return Ok(()); }
    let mut last_combat = None;
    update(g, &mut last_combat);
    g.every(50, move |g| {
        if !enabled() || GENERATION.load(Relaxed) != generation { return Ok(Flow::Stop); }
        update(g, &mut last_combat);
        Ok(Flow::Continue)
    });
    zrox::log!("Combat music: active (flag 22 + INTERACTIVE_MUSIC/MUSIC_ONESHOT @ 0x5dc188/0x5dc1a4 + mix var 0x7db0f2dc @ 0x5db904)");
    Ok(())
}

pub fn set(g: &Game<'_>, on: bool) -> Result<()> {
    apply(g, on)?;
    g.store().set(KEY, on)?;
    Ok(())
}

pub fn load(g: &Game<'_>) {
    if let Err(error) = apply(g, g.store().get_bool(KEY).unwrap_or(false)) { zrox::log!("Combat music: {error}"); }
}

pub fn unload(g: &Game<'_>) {
    let _ = apply(g, false);
    let mut patches = PATCHES.lock();
    rollback(&mut patches);
}
