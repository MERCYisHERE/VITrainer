//! Character Swap: Lucia or Jason plays as another character. The lead keeps their own model
//! (moves, phone, money, weapons, missions and cutscenes stay theirs), and wherever the game
//! dresses or builds a ped of the lead's model, the appearance it is handed is the chosen
//! character's look: their face, body, hair and outfits.
//!
//! Ported from bbc-mods by fxceless (`mods/undress-wardrobe/src/swap`, GPL-3.0-or-later), which is
//! the Protagonist Swap mod alpha 1.4 by Sweet-Victory (github.com/Sweet-Victory/protagonist-swap-mod,
//! GPL-3.0-or-later), its hooks from Darner's `callhook` by TrustNo1 and Darner's contributors
//! (GPL-3.0-or-later). The hook sites and the game's routines are the ones that port uses, for
//! game_scarlett_master.exe 1.0.2.1 (`zrox_layout::game::CHARACTER_*`, `LOOK_*`).
//!
//! What changed for VITrainer:
//!
//! * Any model can be worn, not a fixed list: the menu hands over the model's key, its name and
//!   its own body pieces ([`set_character`]). The menu gives a lead only characters of their own
//!   build (women to Lucia, men to Jason).
//! * The hooks go in while the game runs: each is one atomic write (the first eight bytes of a
//!   routine, or the eight or sixteen aligned bytes around a `call`), checked against this
//!   build's bytes first, and taken out again by [`uninstall`].
//! * The settings come from VITrainer's own saved settings, not an ini file.
//! * A choice the menu makes while the game runs shows at once: the first frame after
//!   [`install`] counts as a change.
//! * The parts made for bbc-mods' Undress and Wardrobe mods are left out. The body guard's
//!   Mandy and Vicki piece lists are replaced by the worn character's own body pieces, and the
//!   way back by the pieces of every character the lead has worn.
//!
//! How it works (from the original): `CHARACTER_DRESS_PED` dresses a ped that exists (`rcx` the
//! ped, `rdx` the appearance) and `CHARACTER_BUILD_PED` builds one dressed (`ecx` the model
//! number). For a ped of a lead's model the appearance is swapped for the character's look, a
//! 16-byte look of ours that the character's model filled (`CHARACTER_DEFAULT_LOOK`), whose files
//! the game is asked to load for the lead's model (`CHARACTER_LOAD_LOOK`). A change of character,
//! look or on/off dresses the player at once through `CHARACTER_DRESS_WRAPPER`, on the game's own
//! thread in the every-frame hook (`CHARACTER_FRAME_CALL`). The game's wardrobe, barber and shops
//! keep working on a lead who wears a character; an outfit of the game's with no body in it is
//! never let through.

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::UnsafeCell;
use core::ops::{Deref, DerefMut};
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use zrox_layout::game as g;

use crate::companion_gear;
use crate::lead_look::{self, Kept, Turn, Wears};

/// The leads: Lucia and Jason.
pub const LEADS: usize = 2;
pub const LUCIA: usize = 0;
pub const JASON: usize = 1;
/// The leads' own models (archive keys).
pub const LUCIA_KEY: u64 = 0x6b13_b6b4_3f95_9856;
pub const JASON_KEY: u64 = 0xfbf1_dae4_1545_b75d;

const NO_MODEL: u32 = 0x3f_ffff;
/// A character has at most this many looks, as far as is looked.
const MOST_LOOKS: usize = 128;

/// Lucia's own body parts (bodypart components of her wardrobe that cs_vicki's has not), from the
/// original.
#[rustfmt::skip]
pub const LUCIA_BODY: [u32; 28] = [
    0x0156_dbab, 0x06be_d6f8, 0x07d2_7af3, 0x144e_6ee3, 0x1c2a_333b, 0x1da9_07af, 0x202c_c73f, 0x343c_3d48,
    0x4086_335a, 0x492e_ee75, 0x4940_0ca6, 0x5ba5_864b, 0x5ca5_6403, 0x5f68_91a8, 0x6675_a3a8, 0x998d_7603,
    0x9b09_8d4e, 0xa4ee_28a8, 0xabc6_37da, 0xb669_3d58, 0xc4a5_0ff5, 0xc692_bc3f, 0xcd0b_9b15, 0xdc18_0dce,
    0xdd50_0b66, 0xdde9_3772, 0xf058_5a87, 0xf4bb_0664,
];

/// Mandy's and Vicki's own head, body, hair, skin and morph pieces (the original's way back list).
#[rustfmt::skip]
pub const MANDY_VICKI_BODY: [u32; 24] = [
    0x806b_7d17, 0x2d33_8191, 0xda41_b1ae, 0x9342_c964, 0xe709_7c92, 0x14e0_819e, 0xbdee_046e, 0xa28d_f068,
    0xe50b_1137, 0xe2cf_81e3, 0x78db_dd55, 0x1959_e557,
    0x0e90_6361, 0x322b_75c7, 0xe76e_e9cc, 0xd8e9_5667, 0x614a_8cef, 0x4d15_6356, 0x49ac_91c5, 0xb233_fc57,
    0x85de_0416, 0x9349_b1d7, 0x56c8_472f, 0x1036_32d5,
];

// --- A small lock (the hooks run on the game's threads; held only for a few reads) -------------

struct Spin<T> {
    held: AtomicBool,
    value: UnsafeCell<T>,
}

unsafe impl<T: Send> Sync for Spin<T> {}

impl<T> Spin<T> {
    const fn new(value: T) -> Self {
        Spin { held: AtomicBool::new(false), value: UnsafeCell::new(value) }
    }
    fn lock(&self) -> SpinGuard<'_, T> {
        while self.held.compare_exchange_weak(false, true, core::sync::atomic::Ordering::Acquire, Relaxed).is_err() {
            core::hint::spin_loop();
        }
        SpinGuard { lock: self }
    }
}

struct SpinGuard<'a, T> {
    lock: &'a Spin<T>,
}

impl<T> Deref for SpinGuard<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        // SAFETY: held exclusively until the guard drops.
        unsafe { &*self.lock.value.get() }
    }
}

impl<T> DerefMut for SpinGuard<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        // SAFETY: as above.
        unsafe { &mut *self.lock.value.get() }
    }
}

impl<T> Drop for SpinGuard<'_, T> {
    fn drop(&mut self) {
        self.lock.held.store(false, core::sync::atomic::Ordering::Release);
    }
}

fn say(args: core::fmt::Arguments<'_>) {
    #[cfg(not(test))]
    crate::log::write_fmt(format_args!("character swap: {args}"));
    #[cfg(test)]
    let _ = args;
}

/// Lines written for the many requests the game makes (each kind capped, the log stays short).
static SAID: AtomicU64 = AtomicU64::new(0);
const MOST_SAID: u64 = 400;

fn say_often(args: core::fmt::Arguments<'_>) {
    if SAID.fetch_add(1, Relaxed) < MOST_SAID {
        say(args);
    }
}

// --- Settings (from the menu) ---------------------------------------------------------------------

/// The character each lead plays as (model key; 0: the lead themselves), its name for the log,
/// and its own body pieces (head, body, skin, morphs: the pieces in every one of its looks).
struct Character {
    key: u64,
    name: String,
    body: Vec<u32>,
}

static KEY: [AtomicU64; LEADS] = [AtomicU64::new(0), AtomicU64::new(0)];
static LOOK: [AtomicUsize; LEADS] = [AtomicUsize::new(0), AtomicUsize::new(0)];
static CHARACTER: [Spin<Character>; LEADS] = [
    Spin::new(Character { key: 0, name: String::new(), body: Vec::new() }),
    Spin::new(Character { key: 0, name: String::new(), body: Vec::new() }),
];
/// Off: nobody is dressed in another look, and a lead who played as someone gets their own look
/// back (the original's `mod = off`).
static ENABLED: AtomicBool = AtomicBool::new(false);
/// "Swap places": the character a lead plays as is shown as that lead wherever the game has them.
static PLACES: AtomicBool = AtomicBool::new(false);
/// Whether a lead has ever played as someone else (saved by the menu): only then is their own look
/// given back when they are themselves again.
static SWAPPED: [AtomicBool; LEADS] = [AtomicBool::new(false), AtomicBool::new(false)];
/// The own body pieces of every character a lead has worn, for the way back.
static WORN_BEFORE: [Spin<Vec<u32>>; LEADS] = [Spin::new(Vec::new()), Spin::new(Vec::new())];
/// What each lead wears as themselves, in the player's own choice of face, body and clothes.
static OWN_LOOK: [Spin<Vec<u32>>; LEADS] = [Spin::new(Vec::new()), Spin::new(Vec::new())];
/// Temporarily bypasses `lucia_way_back` / `jason_way_back` while VITrainer restores the lead's
/// own saved pre-swap outfit so the hook never rejects or overrides the restore.
static BYPASS_WAY_BACK: [AtomicBool; LEADS] = [AtomicBool::new(false), AtomicBool::new(false)];
/// When `true` for a lead, the next `tick()` transition on `CHARACTER_FRAME_CALL` updates `seen`
/// and loads files without calling `dress_player(default_look)`, because the caller is applying
/// an explicit saved outfit directly via `looks::restore`.
static SKIP_NEXT_DRESS: [AtomicBool; LEADS] = [AtomicBool::new(false), AtomicBool::new(false)];
/// Most recent genuine GTA VI game dress (`kind == 3` composed or `kind == 4` default, excluding
/// VITrainer's own `PED_APPLY_OUTFIT_REQUEST` calls) observed by `outfit_entered` for each lead.
/// Consumed by `BodyKeeper` to compute exact in-game deltas (radial ITEMS wheel, safehouse
/// wardrobe, clothing stores, mission outfits) against GTA VI's baseline outfit.
static WARDROBE_INTERCEPT: [Spin<Option<(u64, u64, Pieces)>>; LEADS] = [Spin::new(None), Spin::new(None)];
static WARDROBE_INTERCEPT_SEQ: [AtomicU64; LEADS] = [AtomicU64::new(0), AtomicU64::new(0)];
/// Starting game outfit captured at session boot (`build_entered` when `TICKS == 0`), before any
/// trainer edits or swaps run.
static INITIAL_GAME_OUTFIT: [Spin<Pieces>; LEADS] = [Spin::new(Vec::new()), Spin::new(Vec::new())];
/// Ring buffer of recent VITrainer outfit request IDs `(id, filed, expire_ms)` so `outfit_entered`
/// and `outfit_layering` distinguish VITrainer's own outfits from genuine GTA VI game dresses with
/// 100% certainty.
static TRAINER_REQUESTS: Spin<[(u32, u32, u64); 64]> = Spin::new([(0, 0, 0); 64]);
static TRAINER_REQ_NEXT: AtomicUsize = AtomicUsize::new(0);

/// Jason's core head/body component hashes so composed outfits built by companion mods (such as
/// `vi_body [composer]`) for default Jason are also recognized as player composed outfits.
const JASON_CORE_BODY: [u32; 4] = [0x6324_C736, 0x025F_155A, 0x5D08_BCE5, 0xC8C7_3DA0];

/// Marks the 12-byte outfit request ID whose first 8 bytes are `lo` (`id | filed << 32`) as a
/// VITrainer-originated outfit request for the next 60 seconds.
pub fn mark_trainer_request(lo: u64) {
    let id = lo as u32;
    let filed = (lo >> 32) as u32;
    if id == 0 && filed == 0 {
        return;
    }
    let exp = crate::sys::now_ms().saturating_add(60_000);
    let slot = TRAINER_REQ_NEXT.fetch_add(1, Relaxed) & 63;
    TRAINER_REQUESTS.lock()[slot] = (id, filed, exp);
}

/// Returns `true` when the raw 64-bit `id_lo` (`id | filed << 32`) belongs to a recent VITrainer
/// outfit request (safe to call from MetaPed worker threads).
pub fn is_trainer_request_lo(lo: u64) -> bool {
    let id = lo as u32;
    let filed = (lo >> 32) as u32;
    if id == 0 && filed == 0 {
        return false;
    }
    let reqs = TRAINER_REQUESTS.lock();
    // (The clock is only read for one of ours.)
    reqs.iter().any(|&(rid, rfiled, exp)| rid == id && rfiled == filed && crate::sys::now_ms() <= exp)
}

/// Returns `true` when `hashes` (from a `kind == 3` composed `COutfitBuilder`) contains any core
/// head/body hash belonging to Lucia, Jason, Mandy, Vicki, or an active Character-Swapped model.
/// Used by `outfit_layering` so companion composers (like `vi_body [composer]` CBBE skin updates)
/// never trigger `COutfitBuilder::ResolveConflicts` and strip the player's layered clothes, while
/// keeping ambient NPC outfits untouched.
pub fn is_player_composed_hashes(hashes: &[u32]) -> bool {
    if hashes.iter().any(|h| {
        LUCIA_BODY.contains(h) || MANDY_VICKI_BODY.contains(h) || JASON_CORE_BODY.contains(h)
    }) {
        return true;
    }
    for lead in 0..LEADS {
        if key_of(lead) != 0 {
            let body = CHARACTER[lead].lock();
            if !body.body.is_empty() && hashes.iter().any(|h| body.body.contains(h)) {
                return true;
            }
        }
    }
    false
}

fn is_trainer_request(appearance: u64) -> bool {
    if appearance < 0x1_0000 {
        return false;
    }
    let (Some(id), Some(filed)) = (mem::u32(appearance as usize), mem::u32(appearance as usize + 4)) else {
        return false;
    };
    is_trainer_request_lo(u64::from(id) | (u64::from(filed) << 32))
}

pub fn initial_game_outfit(lead: usize) -> Vec<(u32, u32)> {
    if lead >= LEADS {
        return Vec::new();
    }
    INITIAL_GAME_OUTFIT[lead].lock().clone()
}

fn record_wardrobe_intercept(lead: usize, pieces: &Pieces) {
    if lead >= LEADS || pieces.len() < 4 {
        return;
    }
    let now = crate::sys::now_ms();
    let mut last = WARDROBE_INTERCEPT[lead].lock();
    // The game asks again for the outfit it just asked for until it is on.
    if last.as_ref().is_some_and(|(_, when, before)| now.saturating_sub(*when) < 1000 && before == pieces) {
        return;
    }
    let seq = WARDROBE_INTERCEPT_SEQ[lead].fetch_add(1, Relaxed) + 1;
    *last = Some((seq, now, pieces.clone()));
}

pub fn clear_wardrobe_intercept(lead: usize) {
    if lead < LEADS {
        *WARDROBE_INTERCEPT[lead].lock() = None;
    }
}

/// Peeks `(seq, timestamp_ms)` of any pending intercepted wardrobe outfit for `lead` (lock-free fast check).
pub fn wardrobe_intercept_seq(lead: usize) -> u64 {
    if lead >= LEADS {
        return 0;
    }
    WARDROBE_INTERCEPT_SEQ[lead].load(Relaxed)
}

/// Returns `(seq, timestamp_ms, pieces)` of the latest intercepted wardrobe outfit for `lead` if
/// its sequence is newer than `after_seq`, without clearing until consumed.
pub fn peek_wardrobe_intercept(lead: usize, after_seq: u64) -> Option<(u64, u64, Vec<(u32, u32)>)> {
    if lead >= LEADS || WARDROBE_INTERCEPT_SEQ[lead].load(Relaxed) <= after_seq {
        return None;
    }
    let guard = WARDROBE_INTERCEPT[lead].lock();
    guard.as_ref().filter(|(s, _, _)| *s > after_seq).cloned()
}

/// Tells what `lead` wears as themselves: an outfit of the game's made from it is no other
/// character's, however little of the lead's default look is left in it.
pub fn set_own_look(lead: usize, pieces: Vec<u32>) {
    if lead < LEADS {
        *OWN_LOOK[lead].lock() = pieces;
    }
}

pub fn set_bypass_way_back(lead: usize, on: bool) {
    if lead < LEADS {
        BYPASS_WAY_BACK[lead].store(on, Relaxed);
    }
}

/// Resolution state when reading a Ready-Made Outfit's pieces on the main world-update thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadyMadePoll {
    Pending,
    NotFound,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct ReadyMadeHandle {
    outfit: u32,
    key: u32,
    flags: u32,
}

/// The outfit asked for, when that was, and whether its files were asked for.
static READY_MADE_REQ: Spin<Option<(u32, u64, bool)>> = Spin::new(None);
/// How long a ready-made outfit's files may take to come in.
const READY_MADE_WAIT_MS: u64 = 8_000;
static READY_MADE_CACHE: Spin<Vec<(u32, Option<Pieces>)>> = Spin::new(Vec::new());
static READY_MADE_LOOK: Spin<[u8; 16]> = Spin::new([0u8; 16]);

/// Requests the component `(hash, variant)` list of a game Ready-Made Outfit (`outfit_hash`) on
/// the main world-update thread so Character-Swapped characters can wear its clothes without
/// replacing their body, face, hair, or anatomy.
pub fn request_ready_made_outfit(outfit_hash: u32) {
    if outfit_hash == 0 || !INSTALLED.load(Relaxed) {
        return;
    }
    if READY_MADE_CACHE.lock().iter().any(|(h, _)| *h == outfit_hash) {
        return;
    }
    let mut req = READY_MADE_REQ.lock();
    if req.is_none_or(|(h, _, _)| h != outfit_hash) {
        *req = Some((outfit_hash, crate::sys::now_ms(), false));
    }
}

/// Polls the resolved `(component_hash, variant_hash)` list for a previously requested
/// Ready-Made Outfit.
pub fn poll_ready_made_outfit(outfit_hash: u32) -> core::result::Result<Vec<(u32, u32)>, ReadyMadePoll> {
    if outfit_hash == 0 || !INSTALLED.load(Relaxed) {
        return Err(ReadyMadePoll::NotFound);
    }
    if let Some((_, res)) = READY_MADE_CACHE.lock().iter().find(|(h, _)| *h == outfit_hash) {
        return match res {
            Some(pieces) => Ok(pieces.clone()),
            None => Err(ReadyMadePoll::NotFound),
        };
    }
    if READY_MADE_REQ.lock().is_some_and(|(h, _, _)| h == outfit_hash) {
        Err(ReadyMadePoll::Pending)
    } else {
        Err(ReadyMadePoll::NotFound)
    }
}

/// Runs inside `tick()` on the game's main world-update thread to resolve any pending
/// `READY_MADE_REQ` via `MY_LOOKUP_OUTFIT` + `look_pieces` (streaming files once if needed).
fn resolve_ready_made() {
    let Some((outfit_hash, since, asked)) = *READY_MADE_REQ.lock() else {
        return;
    };
    if READY_MADE_CACHE.lock().iter().any(|(h, _)| *h == outfit_hash) {
        *READY_MADE_REQ.lock() = None;
        return;
    }
    type LookupOutfit = unsafe extern "C" fn(*mut ReadyMadeHandle, u32, u32) -> usize;
    let lookup_fn: LookupOutfit = unsafe { core::mem::transmute::<usize, LookupOutfit>(at(g::MY_LOOKUP_OUTFIT.rva)) };

    let mut candidates = [NO_MODEL; 3];
    let mut count = 0usize;
    let mut push_cand = |model_num: u32| {
        if model_num != NO_MODEL && !candidates[..count].contains(&model_num) && count < 3 {
            candidates[count] = model_num;
            count += 1;
        }
    };
    let player = local_player();
    if player >= 0x1_0000 {
        if let Some(info) = mem::u64(player as usize + 0x20).filter(|&p| p >= 0x1_0000) {
            if let Some(num) = mem::u32(info as usize + 0x5C) {
                push_cand(num & NO_MODEL);
            }
        }
    }
    for key in [LUCIA_KEY, JASON_KEY] {
        if let Some(m) = lookup(key) {
            if let Some(num) = mem::u32(m.record + 0x5C) {
                push_cand(num & NO_MODEL);
            } else {
                push_cand(m.number);
            }
        }
    }

    let mut found: Option<(u32, ReadyMadeHandle)> = None;
    for &model_num in &candidates[..count] {
        let mut h = ReadyMadeHandle::default();
        // SAFETY: on the main world-update thread, with a valid model index and outfit hash.
        unsafe { lookup_fn(&mut h, model_num, outfit_hash) };
        if h.outfit != 0 {
            found = Some((model_num, h));
            break;
        }
    }

    let Some((model_num, h)) = found else {
        let mut cache = READY_MADE_CACHE.lock();
        if cache.len() < 512 {
            cache.push((outfit_hash, None));
        }
        *READY_MADE_REQ.lock() = None;
        return;
    };

    if let Some(pieces) = look_pieces(&h as *const ReadyMadeHandle as u64) {
        if !pieces.is_empty() {
            let mut cache = READY_MADE_CACHE.lock();
            if cache.len() < 512 {
                cache.push((outfit_hash, Some(pieces)));
            }
            *READY_MADE_REQ.lock() = None;
            return;
        }
    }

    if !asked {
        let mut buf = READY_MADE_LOOK.lock();
        buf.fill(0);
        buf[0..4].copy_from_slice(&h.outfit.to_le_bytes());
        buf[4..8].copy_from_slice(&h.key.to_le_bytes());
        buf[8..12].copy_from_slice(&h.flags.to_le_bytes());
        let ptr = buf.as_ptr() as usize;
        drop(buf);
        ask_files(model_num, ptr);
        *READY_MADE_REQ.lock() = Some((outfit_hash, since, true));
    } else if crate::sys::now_ms().saturating_sub(since) >= READY_MADE_WAIT_MS {
        let mut cache = READY_MADE_CACHE.lock();
        if cache.len() < 512 {
            cache.push((outfit_hash, None));
        }
        *READY_MADE_REQ.lock() = None;
    }
}

pub fn set_skip_next_dress(lead: usize, on: bool) {
    if lead < LEADS {
        SKIP_NEXT_DRESS[lead].store(on, Relaxed);
    }
}

fn restore() -> bool {
    !ENABLED.load(Relaxed)
}

fn key_of(lead: usize) -> u64 {
    KEY[lead].load(Relaxed)
}

fn look_of_lead(lead: usize) -> usize {
    LOOK[lead].load(Relaxed)
}

fn name_of(lead: usize) -> String {
    CHARACTER[lead].lock().name.clone()
}

/// Turns Character Swap on or off. Off, both leads are as the game has them.
pub fn set_enabled(on: bool) {
    ENABLED.store(on, Relaxed);
    clear_wardrobe_intercept(LUCIA);
    clear_wardrobe_intercept(JASON);
}

pub fn enabled() -> bool {
    ENABLED.load(Relaxed)
}

/// The character `lead` plays as: a model key (0: themselves), its name, and its own body pieces
/// (may be empty when not known). The look goes back to the first.
pub fn set_character(lead: usize, key: u64, name: &str, body: Vec<u32>) {
    if lead >= LEADS {
        return;
    }
    {
        let mut c = CHARACTER[lead].lock();
        c.key = key;
        c.name = String::from(name);
        c.body = body;
    }
    LOOK[lead].store(0, Relaxed);
    KEY[lead].store(key, Relaxed);
    clear_wardrobe_intercept(lead);
    if key != 0 {
        SWAPPED[lead].store(true, Relaxed);
    }
}

/// Updates the active character's body piece list for `lead` without altering the active model
/// or look (used to populate core body hashes for non-indexed ambient NPCs once their look loads).
pub fn update_body(lead: usize, body: Vec<u32>) {
    if lead >= LEADS || body.is_empty() {
        return;
    }
    let mut c = CHARACTER[lead].lock();
    if c.key != 0 {
        c.body = body;
    }
}

/// Component hashes of the look `lead` currently wears (as composed by the game), if known.
pub fn wearing_pieces(lead: usize) -> Vec<u32> {
    let Some(l) = LEADS_STATE.get(lead) else { return Vec::new() };
    l.wearing_pieces.lock().iter().map(|(c, _)| *c).collect()
}

/// Which of the character's looks `lead` wears (from 0; past the last, the last).
pub fn set_look(lead: usize, look: usize) {
    if lead < LEADS {
        LOOK[lead].store(look.min(MOST_LOOKS - 1), Relaxed);
        clear_wardrobe_intercept(lead);
    }
}

pub fn set_swap_places(on: bool) {
    PLACES.store(on, Relaxed);
}

/// Whether `lead` has played as someone else (kept by the menu between runs).
pub fn set_swapped(lead: usize, yes: bool) {
    if lead < LEADS {
        SWAPPED[lead].store(yes, Relaxed);
    }
}

pub fn swapped(lead: usize) -> bool {
    lead < LEADS && SWAPPED[lead].load(Relaxed)
}

/// The own body pieces of the characters `lead` has worn before (for the way back).
pub fn set_worn_before(lead: usize, pieces: Vec<u32>) {
    if lead < LEADS {
        *WORN_BEFORE[lead].lock() = pieces;
    }
}

// --- Memory: reads that fail instead of faulting ---------------------------------------------------

mod mem {
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    type ReadMemory = unsafe extern "system" fn(*mut core::ffi::c_void, usize, *mut u8, usize, *mut usize) -> i32;

    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    fn reader() -> Option<ReadMemory> {
        use core::sync::atomic::{AtomicUsize, Ordering};
        static AT: AtomicUsize = AtomicUsize::new(0);
        let mut f = AT.load(Ordering::Relaxed);
        if f == 0 {
            // SAFETY: export lookups in modules already loaded.
            f = unsafe {
                crate::win32::resolve_proc("kernelbase.dll", "ReadProcessMemory")
                    .or_else(|| crate::win32::resolve_proc("kernel32.dll", "ReadProcessMemory"))
            }
            .map_or(1, |p| p as usize);
            AT.store(f, Ordering::Relaxed);
        }
        // SAFETY: `ReadProcessMemory`'s documented signature.
        (f > 1).then(|| unsafe { core::mem::transmute::<usize, ReadMemory>(f) })
    }

    /// Copies `out.len()` bytes from `address` in this process; `false` if any can't be read.
    pub fn bytes(address: usize, out: &mut [u8]) -> bool {
        if address < 0x1_0000 {
            return false;
        }
        #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
        {
            let (Some(read), Some(api)) = (reader(), crate::win32::api()) else { return false };
            let mut done = 0usize;
            // SAFETY: our own process and a buffer of ours of that size; an unreadable address
            // makes the call fail.
            let ok = unsafe { read((api.get_current_process)(), address, out.as_mut_ptr(), out.len(), &mut done) };
            ok != 0 && done == out.len()
        }
        #[cfg(not(all(target_os = "windows", target_arch = "x86_64")))]
        {
            let _ = out;
            false
        }
    }

    pub fn u8(address: usize) -> Option<u8> {
        let mut b = [0; 1];
        bytes(address, &mut b).then_some(b[0])
    }

    pub fn u32(address: usize) -> Option<u32> {
        let mut b = [0; 4];
        bytes(address, &mut b).then(|| u32::from_le_bytes(b))
    }

    pub fn u64(address: usize) -> Option<u64> {
        let mut b = [0; 8];
        bytes(address, &mut b).then(|| u64::from_le_bytes(b))
    }
}

// --- The hooks: thunks and patches -----------------------------------------------------------------

/// The general registers as the thunk saved them, lowest address first; `ret` is the return
/// address on the stack.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct Regs {
    pub r11: u64,
    pub r10: u64,
    pub r9: u64,
    pub r8: u64,
    pub rdx: u64,
    pub rcx: u64,
    pub rax: u64,
    pub flags: u64,
    pub ret: u64,
}

/// Called before the hooked code, with the saved registers.
type Before = unsafe extern "C" fn(*mut Regs);

/// The thunk (from Darner's callhook): saves the flags and the volatile registers (and xmm0-5),
/// calls `before` with a pointer to the saved general registers, restores everything, runs
/// `replaced` and jumps to `resume`. With `skippable`, a non-zero `rax` left by `before` returns
/// at once with that value instead.
fn before_thunk(before: u64, replaced: &[u8], resume: u64, skippable: bool) -> Vec<u8> {
    let mut c = alloc::vec![0x9C, 0x50, 0x51, 0x52, 0x41, 0x50, 0x41, 0x51, 0x41, 0x52, 0x41, 0x53];
    c.extend([0x48, 0x81, 0xEC, 0x88, 0, 0, 0]); // sub rsp, 0x88
    for x in 0..6u8 {
        c.extend([0xF3, 0x0F, 0x7F, 0x44 | x << 3, 0x24, 0x20 + 0x10 * x]); // movdqu [rsp+0x20+16x], xmmX
    }
    c.extend([0x48, 0x8D, 0x8C, 0x24, 0x88, 0, 0, 0]); // lea rcx, [rsp+0x88]: the saved registers
    c.extend([0x48, 0xB8]);
    c.extend(before.to_le_bytes()); // mov rax, before
    c.extend([0xFF, 0xD0]); // call rax
    for x in 0..6u8 {
        c.extend([0xF3, 0x0F, 0x6F, 0x44 | x << 3, 0x24, 0x20 + 0x10 * x]); // movdqu xmmX, [rsp+0x20+16x]
    }
    c.extend([0x48, 0x81, 0xC4, 0x88, 0, 0, 0]); // add rsp, 0x88
    c.extend([0x41, 0x5B, 0x41, 0x5A, 0x41, 0x59, 0x41, 0x58, 0x5A, 0x59, 0x58, 0x9D]);
    if skippable {
        c.extend([0x48, 0x85, 0xC0, 0x74, 0x01, 0xC3]); // test rax, rax; jz +1; ret
    }
    c.extend(replaced);
    c.extend([0xFF, 0x25, 0, 0, 0, 0]); // jmp [rip]
    c.extend(resume.to_le_bytes());
    c
}

fn rel32(from_end: usize, to: usize) -> Option<[u8; 4]> {
    i32::try_from(to as i128 - from_end as i128).ok().map(i32::to_le_bytes)
}

/// One aligned word of the game's code: what it holds and what it is to hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Word {
    at: usize,
    wide: bool,
    old: u128,
    new: u128,
}

/// The word that turns the entry `entry` (eight-aligned; `head` its first eight bytes, whole
/// instructions) into a `jmp rel32` to `thunk`: the jump, then the head's last three bytes.
fn entry_word(entry: usize, head: [u8; 8], thunk: usize) -> Option<Word> {
    if entry & 7 != 0 {
        return None;
    }
    let mut new = head;
    new[0] = 0xE9;
    new[1..5].copy_from_slice(&rel32(entry + 5, thunk)?);
    Some(Word { at: entry, wide: false, old: u64::from_le_bytes(head) as u128, new: u64::from_le_bytes(new) as u128 })
}

/// The word around the `call rel32` at `site` (its five bytes inside one aligned eight or
/// sixteen), with the call pointed at `thunk`. `around` holds the aligned sixteen bytes from
/// `site & !15`.
fn call_word(site: usize, around: [u8; 16], thunk: usize) -> Option<Word> {
    let base16 = site & !15;
    let off = site - base16;
    if off > 11 || around[off] != 0xE8 {
        return None;
    }
    let mut new = around;
    new[off + 1..off + 5].copy_from_slice(&rel32(site + 5, thunk)?);
    if off % 8 <= 3 {
        let half = off / 8 * 8;
        let word = |b: &[u8; 16]| u64::from_le_bytes(b[half..half + 8].try_into().unwrap_or([0; 8])) as u128;
        return Some(Word { at: base16 + half, wide: false, old: word(&around), new: word(&new) });
    }
    if off <= 11 {
        return Some(Word { at: base16, wide: true, old: u128::from_le_bytes(around), new: u128::from_le_bytes(new) });
    }
    None
}

/// Where the `jmp rel32` another mod wrote over the entry `entry` (first eight bytes `head`) goes.
fn foreign_entry(entry: usize, head: [u8; 8]) -> Option<usize> {
    (head[0] == 0xE9).then(|| (entry as i64 + 5 + i64::from(i32::from_le_bytes([head[1], head[2], head[3], head[4]]))) as usize)
}

/// Where the `call rel32` at `site` (inside `around`, from `site & !15`) goes.
fn call_target(around: &[u8; 16], site: usize) -> Option<usize> {
    let off = site & 15;
    (off <= 11 && around[off] == 0xE8)
        .then(|| (site as i64 + 5 + i64::from(i32::from_le_bytes([around[off + 1], around[off + 2], around[off + 3], around[off + 4]]))) as usize)
}

/// Whether the five bytes at `site` (inside `around`, from `site & !15`) are `call target`.
fn is_call_to(around: &[u8; 16], site: usize, target: usize) -> bool {
    let off = site & 15;
    off <= 11
        && around[off] == 0xE8
        && (site as i64 + 5 + i64::from(i32::from_le_bytes([around[off + 1], around[off + 2], around[off + 3], around[off + 4]])))
            as usize
            == target
}

/// The hooks placed, to take out again.
static PLACED: Spin<Vec<Word>> = Spin::new(Vec::new());
static INSTALLED: AtomicBool = AtomicBool::new(false);
/// Calls of ours running on the game's threads (so that [`uninstall`] can wait for them).
static ACTIVE: AtomicUsize = AtomicUsize::new(0);
static BASE: AtomicUsize = AtomicUsize::new(0);

struct Active;

impl Active {
    fn enter() -> Active {
        ACTIVE.fetch_add(1, Relaxed);
        Active
    }
}

impl Drop for Active {
    fn drop(&mut self) {
        ACTIVE.fetch_sub(1, Relaxed);
    }
}

fn at(rva: u32) -> usize {
    BASE.load(Relaxed) + rva as usize
}

#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
unsafe fn write_word(w: Word, undo: bool) -> Result<(), String> {
    let (from, to) = if undo { (w.new, w.old) } else { (w.old, w.new) };
    if w.wide {
        crate::hooks::swap_code_u128(w.at, from, to)
    } else {
        crate::hooks::swap_code_u64(w.at, from as u64, to as u64)
    }
}

#[cfg(not(all(target_os = "windows", target_arch = "x86_64")))]
unsafe fn write_word(_w: Word, _undo: bool) -> Result<(), String> {
    Err(String::from("no game on this platform"))
}

fn read16(address: usize) -> Option<[u8; 16]> {
    let mut b = [0u8; 16];
    mem::bytes(address, &mut b).then_some(b)
}

fn read8(address: usize) -> Option<[u8; 8]> {
    let mut b = [0u8; 8];
    mem::bytes(address, &mut b).then_some(b)
}

/// Whether the hooks are in.
pub fn installed() -> bool {
    INSTALLED.load(Relaxed)
}

/// Puts the hooks in (once; again after [`uninstall`]). Every place is checked against this
/// build's bytes before anything is written; if one is not as expected (another mod, such as
/// bbc-mods' own Character Swap, hooked it already), nothing is changed.
pub fn install() -> Result<(), String> {
    if INSTALLED.load(Relaxed) {
        return Ok(());
    }
    let base = crate::hooks::game_base();
    if base == 0 {
        return Err(String::from("the game is not linked"));
    }
    BASE.store(base, Relaxed);
    // Every place as this build has it, or already hooked by another mod the same way (the bbc
    // mod's own Character Swap, from the same engine, hooks these five places when the game
    // starts): then ours runs first and hands on to the other mod's hook.
    let whole = |site: &zrox_layout::Site| {
        let mut b = alloc::vec![0u8; site.bytes.len()];
        mem::bytes(base + site.rva as usize, &mut b) && b == site.bytes
    };
    let mut shared = 0usize;
    for site in [&g::CHARACTER_DRESS_PED, &g::CHARACTER_BUILD_PED, &g::CHARACTER_CREATE_PLAYER] {
        if whole(site) {
            continue;
        }
        let a = base + site.rva as usize;
        let head = read8(a).ok_or_else(|| alloc::format!("{} can't be read", site.name))?;
        if foreign_entry(a, head).is_none() {
            return Err(alloc::format!("{} is changed by another mod in a way VITrainer can't share", site.name));
        }
        shared += 1;
    }
    let calls = [(&g::CHARACTER_DRESS_CALL, &g::CHARACTER_DRESS_PED), (&g::CHARACTER_FRAME_CALL, &g::CHARACTER_FRAME_TARGET)];
    for (site, target) in calls {
        let a = base + site.rva as usize;
        let around = read16(a & !15).ok_or_else(|| alloc::format!("{} can't be read", site.name))?;
        if is_call_to(&around, a, base + target.rva as usize) {
            continue;
        }
        if call_target(&around, a).is_none() {
            return Err(alloc::format!("{} is changed by another mod in a way VITrainer can't share", site.name));
        }
        shared += 1;
    }
    // The thunks, then the words; any failure takes back what was written.
    type Plan = (&'static zrox_layout::Site, usize, Before, bool);
    // (site, bytes replayed, routine, entry?)
    let plan: [Plan; 5] = [
        (&g::CHARACTER_DRESS_PED, 8, outfit_entered, true),
        (&g::CHARACTER_BUILD_PED, 8, build_entered, true),
        (&g::CHARACTER_CREATE_PLAYER, 10, create_entered, true),
        (&g::CHARACTER_DRESS_CALL, 0, dress_called, false),
        (&g::CHARACTER_FRAME_CALL, 0, tick, false),
    ];
    // Where our routine can answer for the game's ("done", and nothing changes).
    let skips = |site: &zrox_layout::Site| [g::CHARACTER_DRESS_CALL.name, g::CHARACTER_DRESS_PED.name].contains(&site.name);
    let mut words = Vec::new();
    for (site, replay, before, entry) in plan {
        let a = base + site.rva as usize;
        let word = if entry {
            let head = read8(a).ok_or_else(|| alloc::format!("{} can't be read", site.name))?;
            let code = match foreign_entry(a, head) {
                // Another mod's jump at the entry: ours runs, then theirs (which replays the
                // game's first instructions itself).
                Some(theirs) if !whole(site) => before_thunk(before as usize as u64, &[], theirs as u64, skips(site)),
                _ => before_thunk(before as usize as u64, &site.bytes[..replay], (a + replay) as u64, skips(site)),
            };
            // SAFETY: complete code: the thunk above.
            let thunk = unsafe { crate::hooks::place_code(&code) }?;
            entry_word(a, head, thunk)
        } else {
            let around = read16(a & !15).ok_or_else(|| alloc::format!("{} can't be read", site.name))?;
            // Where the call goes now: the game's function, or another mod's hook before it.
            let onward = call_target(&around, a).ok_or_else(|| alloc::format!("{} can't be read", site.name))?;
            let code = before_thunk(before as usize as u64, &[], onward as u64, skips(site));
            // SAFETY: as above.
            let thunk = unsafe { crate::hooks::place_code(&code) }?;
            call_word(a, around, thunk)
        };
        words.push(word.ok_or_else(|| alloc::format!("{}: the hook is out of reach", site.name))?);
    }
    let mut placed: Vec<Word> = Vec::new();
    for w in &words {
        // SAFETY: a checked word of the game's code; the new bytes jump to a complete thunk.
        if let Err(e) = unsafe { write_word(*w, false) } {
            for done in placed.iter().rev() {
                // SAFETY: our own word, put back.
                let _ = unsafe { write_word(*done, true) };
            }
            return Err(e);
        }
        placed.push(*w);
    }
    *PLACED.lock() = placed;
    // The first frame counts what is chosen as a change, so a choice shows at once.
    for lead in &LEADS_STATE {
        *lead.seen.lock() = Some((0, 0, true));
    }
    INSTALLED_AT.store(crate::sys::now_ms(), Relaxed);
    INSTALLED.store(true, Relaxed);
    crate::outfit_layering::ensure_installed();
    if shared > 0 {
        say(format_args!(
            "5 hooks placed (dress, build, repeat filter, session, every frame); {shared} of them shared with another mod's hooks (the bbc mod's Character Swap): keep both leads as themselves there"
        ));
    } else {
        say(format_args!("5 hooks placed (dress, build, repeat filter, session, every frame)"));
    }
    Ok(())
}

/// Takes the hooks out (each one that is still ours) and waits briefly for calls of ours that
/// are running. Both leads are back as the game dresses them from the next change of outfit.
pub fn uninstall() {
    if !INSTALLED.swap(false, Relaxed) {
        return;
    }
    let placed = core::mem::take(&mut *PLACED.lock());
    for w in placed.iter().rev() {
        // SAFETY: our own word, put back if it is still ours.
        if let Err(e) = unsafe { write_word(*w, true) } {
            say(format_args!("a hook at {:#x} could not be taken out: {e}", w.at));
        }
    }
    let until = crate::sys::now_ms() + 250;
    while ACTIVE.load(Relaxed) != 0 && crate::sys::now_ms() < until {
        crate::sys::sleep_ms(1);
    }
    say(format_args!("hooks taken out"));
}

// --- The game's models and looks -------------------------------------------------------------------

#[derive(Clone, Copy)]
struct Model {
    number: u32,
    record: usize,
}

fn record_of(number: u32) -> Option<usize> {
    if number == NO_MODEL {
        return None;
    }
    let in_use = mem::u64(at(g::MODEL_IN_USE))? as usize;
    if mem::u8(in_use + (number >> 3) as usize)? >> (number & 7) & 1 == 0 {
        return None;
    }
    let records = mem::u64(at(g::MODEL_RECORDS))? as usize;
    let stride = mem::u32(at(g::MODEL_RECORD_STRIDE))? as usize;
    if records == 0 {
        return None;
    }
    let record = mem::u64(records + number as usize * stride)? as usize;
    (record != 0).then_some(record)
}

/// The model of `key`, the way the game's own lookup goes through its map.
fn lookup(key: u64) -> Option<Model> {
    use g::archetype_map as am;
    let map = at(g::ARCHETYPE_MAP);
    let buckets = u64::from(mem::u32(map + am::BUCKETS)?);
    if key == 0 || buckets == 0 {
        return None;
    }
    let bucket = map + am::FIRST + (key % buckets) as usize * am::BUCKET_SIZE;
    let entries = (mem::u32(bucket + am::KEY_COUNT)? as usize).min(1 << 20);
    let (keys, numbers) = (mem::u64(bucket + am::KEYS)? as usize, mem::u64(bucket + g::ARCHETYPE_MAP_NUMBERS)? as usize);
    let i = (0..entries).find(|&i| mem::u64(keys + i * 8) == Some(key))?;
    let number = mem::u32(numbers + i * 4)? & NO_MODEL;
    Some(Model { number, record: record_of(number)? })
}

fn local_player() -> u64 {
    mem::u64(at(g::LOCAL_PLAYER_PED)).unwrap_or(0)
}

type DefaultLook = unsafe extern "C" fn(*mut u8, u32, u32);
type LoadLook = unsafe extern "C" fn(*mut u8, u32, *const u8, u8);
type OutfitRecordOf = unsafe extern "C" fn(*const u8) -> u64;
type Dress = unsafe extern "C" fn(u64, *const u8, u8, u64, *const u8, *const u8) -> u8;

/// A model's look of that number, as the game's routine fills it (12 bytes of the 16), and the
/// hash it is filed under.
fn look_of(number: u32, index: usize) -> ([u8; 16], u32) {
    let mut look = [0u8; 16];
    // SAFETY: the game's routine that fills a model's default appearance, 16 bytes of ours.
    unsafe { core::mem::transmute::<usize, DefaultLook>(at(g::CHARACTER_DEFAULT_LOOK.rva))(look.as_mut_ptr(), number, index as u32) };
    (look, u32::from_le_bytes([look[4], look[5], look[6], look[7]]))
}

/// When the hooks went in, and how long the game's own thread gets for its first turn after that.
static INSTALLED_AT: AtomicU64 = AtomicU64::new(0);
const FIRST_TICK_MS: u64 = 3_000;
/// Set while [`sync_from_script`] runs: files are then asked for without waiting for them.
static FROM_SCRIPT: AtomicBool = AtomicBool::new(false);
/// The looks asked for that way, kept loaded: the last few.
static HELD: Spin<Vec<u16>> = Spin::new(Vec::new());
const MOST_HELD: usize = 6;

/// Has the game load a look's files for a model. From the game's own thread as its make-the-player
/// routine does, which waits until they are in; from a script they are only asked for.
fn ask_files(number: u32, look: usize) {
    if look == 0 {
        return;
    }
    if FROM_SCRIPT.load(Relaxed) {
        // SAFETY: the 16 bytes of a look of ours.
        let Some(word) = (unsafe { crate::engine::request_look(number, look) }) else { return };
        let old = {
            let mut held = HELD.lock();
            held.push(word);
            (held.len() > MOST_HELD).then(|| held.remove(0))
        };
        if let Some(old) = old {
            crate::engine::release_model_request(old);
        }
        return;
    }
    let out: &'static mut [u8; 0x40] = Box::leak(Box::new([0u8; 0x40]));
    // SAFETY: the game's loader with the arguments its make-the-player routine gives it.
    unsafe { core::mem::transmute::<usize, LoadLook>(at(g::CHARACTER_LOAD_LOOK.rva))(out.as_mut_ptr(), number, look as *const u8, 1) };
}

/// A look's pieces: {component, wardrobe} pairs.
type Pieces = Vec<(u32, u32)>;

/// The pieces of the looks read this session, by look id and filed hash.
static PIECES_SEEN: Spin<Vec<((u32, u32), Pieces)>> = Spin::new(Vec::new());
/// The game's outfits the guard has replaced this session (id, filed), each said once.
static GUARDED: Spin<Vec<(u32, u32)>> = Spin::new(Vec::new());

fn first_time(id: u32, filed: u32) -> bool {
    let mut said = GUARDED.lock();
    if said.contains(&(id, filed)) || said.len() >= 4096 {
        return false;
    }
    said.push((id, filed));
    true
}

/// The pieces of the look at `asked`, opened with the game's own composer under its lock: a state
/// of our own, emptied, the look added, its entry read (the count at `+0x4c`, the pairs behind
/// `+0x50`), the state emptied and given back. A list with pieces in it is kept for the session
/// (read before the look's files are in, it comes back empty). `None`: it could not be read.
fn look_pieces(asked: u64) -> Option<Pieces> {
    let (Some(id), Some(filed)) = (mem::u32(asked as usize), mem::u32(asked as usize + 4)) else {
        return None;
    };
    let composed = mem::u8(asked as usize + 8).is_some_and(|b| b & 0xf == 3);
    if !composed {
        if let Some((_, pieces)) = PIECES_SEEN.lock().iter().find(|s| s.0 == (id, filed)) {
            return Some(pieces.clone());
        }
    }
    type Alloc = unsafe extern "C" fn(*mut u32, *mut u8, u8);
    type OnState = unsafe extern "C" fn(u32);
    type AddLook = unsafe extern "C" fn(u32, *const u8, u8, u32) -> u8;
    type Get = unsafe extern "C" fn(u32) -> u64;
    type Lock = unsafe extern "C" fn(usize);
    // SAFETY: the game's routines, with the arguments the original read for them.
    let (alloc, release, clear, add_look, get, lock, unlock): (Alloc, OnState, OnState, AddLook, Get, Lock, Lock) = unsafe {
        (
            core::mem::transmute::<usize, Alloc>(at(g::LOOK_STATE_ALLOC.rva)),
            core::mem::transmute::<usize, OnState>(at(g::LOOK_STATE_RELEASE.rva)),
            core::mem::transmute::<usize, OnState>(at(g::LOOK_STATE_CLEAR.rva)),
            core::mem::transmute::<usize, AddLook>(at(g::LOOK_STATE_ADD.rva)),
            core::mem::transmute::<usize, Get>(at(g::LOOK_STATE_GET.rva)),
            core::mem::transmute::<usize, Lock>(at(g::LOOK_LOCK.rva)),
            core::mem::transmute::<usize, Lock>(at(g::LOOK_UNLOCK.rva)),
        )
    };
    let the_lock = at(g::LOOK_LOCK_OBJECT);
    let (mut state, mut reused) = (0u32, 0u8);
    let mut pieces: Option<Pieces> = None;
    // SAFETY: on the game's own thread, at a request to dress a lead; the lock is taken and left
    // as the game's composing routine does, and the state is ours until given back.
    unsafe {
        lock(the_lock);
        alloc(&mut state, &mut reused, 1);
        if state != 0 && state != u32::MAX {
            clear(state);
            add_look(state, asked as *const u8, 0, 0);
            let entry = get(state) as usize;
            if entry >= 0x1_0000 {
                if let (Some(count), Some(pairs)) = (mem::u32(entry + 0x4c).filter(|n| *n <= 128), mem::u64(entry + 0x50)) {
                    pieces = (0..count as usize)
                        .map(|i| Some((mem::u32(pairs as usize + i * 8)?, mem::u32(pairs as usize + i * 8 + 4)?)))
                        .collect();
                }
            }
            clear(state);
            release(state);
        }
        unlock(the_lock);
    }
    if !composed {
        if let Some(p) = pieces.as_ref().filter(|p| !p.is_empty()) {
            let mut seen = PIECES_SEEN.lock();
            if seen.len() < 4096 {
                seen.push(((id, filed), p.clone()));
            }
        }
    }
    pieces
}

// --- The guard and the way back (plain decisions, tested below) ----------------------------------

/// Whether `pieces` hold one of Lucia's own body parts (other than ones the worn character's own
/// body has too).
fn lucias_body(pieces: &[(u32, u32)], besides: &[u32]) -> bool {
    pieces.iter().any(|(c, _)| LUCIA_BODY.contains(c) && !besides.contains(c))
}

/// Whether `pieces` hold the character's own body: at least two thirds of its own body pieces.
fn has_body(pieces: &[(u32, u32)], body: &[u32]) -> bool {
    !body.is_empty() && body.iter().filter(|b| pieces.iter().any(|(c, _)| c == *b)).count() * 3 >= body.len() * 2
}

/// The guard: an outfit of the game's that holds neither Lucia's own body (`hers`) nor the worn
/// character's own body has no body to show (drawn as floating clothes). Where the body isn't known,
/// at least two thirds of the worn look's pieces will do.
fn bodiless(pieces: &[(u32, u32)], worn: &[(u32, u32)], body: &[u32], hers: bool) -> bool {
    let held = worn.iter().filter(|p| pieces.contains(p)).count();
    !worn.is_empty() && !hers && !has_body(pieces, body) && (has_body(worn, body) || held * 3 < worn.len() * 2)
}

/// Lucia's way back: an outfit of the game's that holds none of her own body, is no part of an
/// outfit of hers seen this session, and either holds pieces of a character she wore before or is
/// a full composed outfit (`>= 10` pieces, covering non-indexed ambient NPCs like Cashcity /
/// Cellerica), was made while she was that character: her own default look goes on in its place.
fn lucia_way_back(pieces: &[(u32, u32)], seen_whole: &[Pieces], worn_before: &[u32]) -> bool {
    let part_of_hers =
        seen_whole.iter().any(|w| lucias_body(w, &[]) && pieces.iter().all(|p| w.contains(p)));
    !lucias_body(pieces, &[])
        && !part_of_hers
        && (pieces.len() >= 10
            || pieces.iter().any(|(c, _)| worn_before.contains(c) || MANDY_VICKI_BODY.contains(c)))
}

/// Whether `pieces` were made from what the lead wears as themselves (`own`): two thirds of them
/// are in it.
fn made_from(pieces: &[(u32, u32)], own: &[u32]) -> bool {
    let held = pieces.iter().filter(|p| own.contains(&p.0)).count();
    !own.is_empty() && held * 3 >= pieces.len() * 2
}

/// Jason's way back: an outfit of the game's that holds under two thirds of his own default
/// look's pieces has no body of his under it.
fn jason_way_back(pieces: &[(u32, u32)], own: &[(u32, u32)]) -> bool {
    let held = own.iter().filter(|p| pieces.contains(p)).count();
    !own.is_empty() && held * 3 < own.len() * 2
}

// --- The leads ------------------------------------------------------------------------------------

/// How it stands with the character a lead is to wear.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// Not taken yet (the game has not dressed the lead since, or the hooks are out).
    NotYet,
    /// Worn.
    Ready,
    /// The model has no looks of its own: it can't be worn.
    NoLooks,
    /// The model is not among the game's models now.
    NotFound,
}

const NOT_YET: usize = 0;
const READY: usize = 1;
const NO_LOOKS: usize = 2;
const NOT_FOUND: usize = 3;

struct Lead {
    index: usize,
    name: &'static str,
    key: u64,
    /// The lead's own model: its record and number, and its own default look (16 bytes of ours).
    record: AtomicUsize,
    number: AtomicUsize,
    own_look: AtomicUsize,
    /// The 16 bytes of ours that hold the other character's look, handed to the game.
    look: AtomicUsize,
    /// The character those bytes are of (its model key; 0: none taken yet), the hash its looks
    /// are filed under, how many looks it has, and how it stands.
    other: AtomicU64,
    other_number: AtomicUsize,
    other_record: AtomicUsize,
    stand_in_asked: AtomicBool,
    filed: AtomicUsize,
    looks: AtomicUsize,
    status: AtomicUsize,
    busy: AtomicBool,
    loaded: AtomicBool,
    /// The pieces of the look the lead wears now, for the guard. Empty: not known.
    wearing_pieces: Spin<Pieces>,
    /// What was last acted on: the character's key, the look, whether off.
    seen: Spin<Option<(u64, usize, bool)>>,
    /// The change under way (its files asked for, the ped not dressed yet), and since when.
    asked: Spin<Option<((u64, usize, bool), u64)>>,
}

impl Lead {
    const fn new(index: usize, name: &'static str, key: u64) -> Lead {
        Lead {
            index,
            name,
            key,
            record: AtomicUsize::new(0),
            number: AtomicUsize::new(NO_MODEL as usize),
            own_look: AtomicUsize::new(0),
            look: AtomicUsize::new(0),
            other: AtomicU64::new(0),
            other_number: AtomicUsize::new(NO_MODEL as usize),
            other_record: AtomicUsize::new(0),
            stand_in_asked: AtomicBool::new(false),
            filed: AtomicUsize::new(0),
            looks: AtomicUsize::new(0),
            status: AtomicUsize::new(NOT_YET),
            busy: AtomicBool::new(false),
            loaded: AtomicBool::new(true),
            wearing_pieces: Spin::new(Vec::new()),
            seen: Spin::new(None),
            asked: Spin::new(None),
        }
    }
}

static LEADS_STATE: [Lead; LEADS] = [Lead::new(LUCIA, "Lucia", LUCIA_KEY), Lead::new(JASON, "Jason", JASON_KEY)];

/// How it stands with the character `lead` is to wear, and how many looks it has (0: not known).
pub fn status(lead: usize) -> (State, usize) {
    let Some(l) = LEADS_STATE.get(lead) else { return (State::NotYet, 0) };
    if key_of(lead) == 0 || l.other.load(Relaxed) != key_of(lead) {
        return (State::NotYet, 0);
    }
    let state = match l.status.load(Relaxed) {
        READY => State::Ready,
        NO_LOOKS => State::NoLooks,
        NOT_FOUND => State::NotFound,
        _ => State::NotYet,
    };
    (state, if state == State::Ready { l.looks.load(Relaxed) } else { 0 })
}

impl Lead {
    /// The lead's own model, once the game's model map has it.
    fn known(&self) -> bool {
        if self.record.load(Relaxed) != 0 {
            return true;
        }
        let Some(own) = lookup(self.key) else {
            return false;
        };
        if self.busy.swap(true, Relaxed) {
            return false;
        }
        if self.record.load(Relaxed) == 0 {
            let look: &'static mut [u8; 16] = Box::leak(Box::new(look_of(own.number, 0).0));
            self.own_look.store(look.as_ptr() as usize, Relaxed);
            self.number.store(own.number as usize, Relaxed);
            self.record.store(own.record, Relaxed);
        }
        self.busy.store(false, Relaxed);
        true
    }

    /// Whether the lead is to wear another character now, and that character's look is taken.
    fn wearing(&self) -> bool {
        let key = key_of(self.index);
        if key == 0 || restore() || !self.known() {
            return false;
        }
        if self.other.load(Relaxed) == key {
            return self.status.load(Relaxed) == READY;
        }
        if self.busy.swap(true, Relaxed) {
            return false;
        }
        let taken = self.take(key);
        self.busy.store(false, Relaxed);
        taken
    }

    /// Takes the character of `key`: counts its looks, takes the one asked for into our 16 bytes,
    /// and has the game load that look's files for the lead's model.
    fn take(&self, key: u64) -> bool {
        let who = name_of(self.index);
        self.other_number.store(NO_MODEL as usize, Relaxed);
        self.other_record.store(0, Relaxed);
        let Some(other) = lookup(key) else {
            self.looks.store(0, Relaxed);
            self.status.store(NOT_FOUND, Relaxed);
            self.other.store(key, Relaxed);
            say(format_args!("{} wears: {who} (key {key:#018x}) is not among the game's models now", self.name));
            return false;
        };
        let filed = mem::u32(other.record + g::MODEL_RECORD_WARDROBE).unwrap_or(0);
        // The character's looks: numbers from 0 for as long as the look is filed under the
        // character's own hash and is not the first one again.
        let mut count = 0;
        let mut first = 0u32;
        while filed != 0 && count < MOST_LOOKS {
            let (look, under) = look_of(other.number, count);
            let id = u32::from_le_bytes([look[0], look[1], look[2], look[3]]);
            if under != filed || (count > 0 && id == first) {
                break;
            }
            if count == 0 {
                first = id;
            }
            count += 1;
        }
        if count == 0 {
            self.looks.store(0, Relaxed);
            self.status.store(NO_LOOKS, Relaxed);
            self.other.store(key, Relaxed);
            say(format_args!("{} wears: {who} (model {}) has no looks of its own: it can't be worn", self.name, other.number));
            return false;
        }
        let index = look_of_lead(self.index).min(count - 1);
        let (new, _) = look_of(other.number, index);
        let look = match self.look.load(Relaxed) {
            0 => {
                let fresh: &'static mut [u8; 16] = Box::leak(Box::new([0u8; 16]));
                self.look.store(fresh.as_ptr() as usize, Relaxed);
                fresh.as_ptr() as usize
            }
            there => there,
        };
        // SAFETY: the 16 bytes of ours for this lead's look.
        unsafe { core::ptr::copy_nonoverlapping(new.as_ptr(), look as *mut u8, 12) };
        ask_files(self.number.load(Relaxed) as u32, look);
        self.note_pieces(look);
        self.filed.store(filed as usize, Relaxed);
        self.looks.store(count, Relaxed);
        self.other_number.store(other.number as usize, Relaxed);
        self.other_record.store(other.record, Relaxed);
        self.stand_in_asked.store(false, Relaxed);
        self.status.store(READY, Relaxed);
        self.other.store(key, Relaxed);
        say(format_args!(
            "{} wears {who}: model {} look {index} of {count} ({:02x?}); its files were asked for",
            self.name, other.number, &new[..12]
        ));
        true
    }

    /// Asks the game to dress the player (if a ped of this lead's model) in `look` at once.
    /// Returns `true` when the player is not this lead (nothing to dress right now) or the game
    /// accepted the dress request.
    fn dress_player(&self, look: usize, what: &str, first: bool) -> bool {
        let player = local_player();
        if player == 0 || mem::u64(player as usize + 0x20) != Some(self.record.load(Relaxed) as u64) {
            say(format_args!("  the player is not {} now: it shows when the game next dresses them", self.name));
            return true;
        }
        // SAFETY: two of the game's routines with the arguments its own code gives them, on its
        // own thread.
        let record = unsafe { core::mem::transmute::<usize, OutfitRecordOf>(at(g::CHARACTER_OUTFIT_RECORD.rva))(look as *const u8) } as usize;
        let Some(token) = mem::u64(record + 0x3d8).filter(|_| record >= 0x1_0000) else {
            if first {
                say(format_args!("  {what}'s files are on their way"));
            }
            return false;
        };
        let blocks = [[0u8; 32]; 2];
        // SAFETY: as above; the blocks are ours and empty.
        let done = unsafe {
            core::mem::transmute::<usize, Dress>(at(g::CHARACTER_DRESS_WRAPPER.rva))(
                player,
                look as *const u8,
                2,
                token,
                blocks[0].as_ptr(),
                blocks[1].as_ptr(),
            )
        };
        if first || done != 0 {
            say(format_args!("  the game was asked to dress {} in {what}: {}", self.name, if done != 0 { "taken" } else { "not yet, its files are on their way" }));
        }
        done != 0
    }

    /// After a change of the character or of the look, or the mod turned on: the look asked for
    /// is taken into the same 16 bytes, its files asked for, and the player dressed in it.
    /// `first`: the files are asked for; after that, whether they are in is only tried.
    fn put_on(&self, first: bool) -> bool {
        if !self.wearing() {
            return false;
        }
        let Some(other) = lookup(self.other.load(Relaxed)) else {
            return false;
        };
        let count = self.looks.load(Relaxed).max(1);
        let index = look_of_lead(self.index).min(count - 1);
        let (new, under) = look_of(other.number, index);
        if under as usize != self.filed.load(Relaxed) {
            say(format_args!("{} wears: {} has no look {index}: the look stays as it is", self.name, name_of(self.index)));
            return true;
        }
        let look = self.look.load(Relaxed);
        // SAFETY: the 16 bytes of ours for this lead's look.
        unsafe { core::ptr::copy_nonoverlapping(new.as_ptr(), look as *mut u8, 12) };
        if first {
            ask_files(self.number.load(Relaxed) as u32, look);
            say(format_args!("{} wears {}, look {index}", self.name, name_of(self.index)));
        }
        let dressed = self.dress_player(look, "the chosen look", first);
        if first || dressed {
            // Its pieces can be read once its files are in.
            self.note_pieces(look);
        }
        dressed
    }

    /// The lead as the game has them again, at once: dressed in their own default look.
    fn take_off(&self, first: bool) -> bool {
        if !self.known() {
            return false;
        }
        let own = self.own_look.load(Relaxed);
        if own == 0 {
            return false;
        }
        if first {
            ask_files(self.number.load(Relaxed) as u32, own);
        }
        self.dress_player(own, "their own default look", first)
    }

    /// Loads the lead's own files without flashing their default outfit (used when `looks::restore`
    /// is restoring their exact pre-swap outfit directly).
    fn prepare_own_files(&self) -> bool {
        if !self.known() {
            return false;
        }
        let own = self.own_look.load(Relaxed);
        if own == 0 {
            return false;
        }
        ask_files(self.number.load(Relaxed) as u32, own);
        true
    }

    /// Has the game load the look's files for the lead's model if this session has not yet.
    fn files_this_session(&self, look: u64) {
        // (The trainer keeps the files of a look of its own loaded itself.)
        if ![self.look.load(Relaxed) as u64, self.own_look.load(Relaxed) as u64].contains(&look) {
            return;
        }
        if self.loaded.swap(true, Relaxed) || look == 0 {
            return;
        }
        ask_files(self.number.load(Relaxed) as u32, look as usize);
        say(format_args!("{} wears: a new session: the look's files were asked for again", self.name));
    }

    /// The look to put on in place of `appearance`, if any: the lead's own, as the trainer keeps it,
    /// where it can go on.
    fn worn(&self, appearance: u64, record_intercept: bool) -> Option<u64> {
        let instead = self.stand_in_for(appearance, record_intercept)?;
        Some(self.kept(0).map_or(instead, |k| k.at as u64))
    }

    /// The character the lead is now (0: themselves).
    fn who(&self) -> u64 {
        if restore() { 0 } else { key_of(self.index) }
    }

    /// The lead's own look, if it is known for who they are now and the game can put it on: `token` is
    /// what the call that dresses them passes for it.
    fn kept(&self, token: u64) -> Option<Kept> {
        let kept = kept_look(self.index, self.who())?;
        look_ready(kept.at, token).then_some(kept)
    }

    /// What goes on in place of an outfit that is not the lead's (as they wear it now).
    fn stand_in_for(&self, appearance: u64, record_intercept: bool) -> Option<u64> {
        if appearance < 0x1_0000 {
            return None;
        }
        let filed = mem::u32(appearance as usize + 4)?;
        let kind = mem::u8(appearance as usize + 8)? & 0xf;
        let composed = kind == 3;
        let id = mem::u32(appearance as usize).unwrap_or(0);
        if !self.wearing() {
            if BYPASS_WAY_BACK[self.index].load(Relaxed) {
                return None;
            }
            // The way back, only once the lead has played as someone else.
            let own = self.own_look.load(Relaxed) as u64;
            if !composed || own == 0 || !swapped(self.index) {
                return None;
            }
            let pieces = look_pieces(appearance)?;
            if made_from(&pieces, &OWN_LOOK[self.index].lock()) {
                return None;
            }
            let back = if self.index == LUCIA {
                let seen: Vec<Pieces> = PIECES_SEEN.lock().iter().map(|(_, p)| p.clone()).collect();
                lucia_way_back(&pieces, &seen, &WORN_BEFORE[LUCIA].lock())
            } else {
                look_pieces(own).is_some_and(|whole| jason_way_back(&pieces, &whole))
            };
            if back {
                if record_intercept {
                    record_wardrobe_intercept(self.index, &pieces);
                }
                if first_time(id, filed) {
                    say(format_args!(
                        "{}: the game's outfit {id:#010x} was made while {} played as someone else (pieces={}): their own default look goes on",
                        self.name,
                        self.name,
                        pieces.len()
                    ));
                }
            }
            return back.then_some(own);
        }
        if composed {
            // The game's own composed outfits go on (its wardrobe, barber, shops, a save's), but
            // never one with no body in it; for Lucia, never one made for her own body.
            let pieces = look_pieces(appearance);
            let body = CHARACTER[self.index].lock().body.clone();
            let hers = self.index == LUCIA && pieces.as_ref().is_some_and(|p| lucias_body(p, &body));
            let worn = self.wearing_pieces.lock().clone();
            let empty = pieces.as_ref().is_some_and(|p| bodiless(p, &worn, &body, hers));
            if !hers && !empty {
                return None;
            }
            if record_intercept {
                if let Some(ref p) = pieces {
                    record_wardrobe_intercept(self.index, p);
                }
            }
            if empty && first_time(id, filed) {
                let (p_len, b_hits, held) = pieces.as_ref().map_or((0, 0, 0), |p| {
                    (
                        p.len(),
                        body.iter().filter(|b| p.iter().any(|(c, _)| c == *b)).count(),
                        worn.iter().filter(|w| p.contains(w)).count(),
                    )
                });
                say(format_args!(
                    "{} wears: the game's outfit {id:#010x} holds no body (pieces={p_len}, body={b_hits}/{}, held={held}/{}): the worn look goes on in its place",
                    self.name,
                    body.len(),
                    worn.len()
                ));
            }
        }
        // A look of kind 1 is one piece the game adds on top (a bag's straps, armour): left to the
        // game.
        if kind == 1 {
            return None;
        }
        (filed as usize != self.filed.load(Relaxed)).then(|| self.look.load(Relaxed) as u64)
    }

    /// "Swap places": whether peds of the character this lead plays as are to be shown as the lead.
    fn played(&self) -> bool {
        let key = key_of(self.index);
        PLACES.load(Relaxed) && key != 0 && !restore() && self.other.load(Relaxed) == key && self.status.load(Relaxed) == READY
    }

    /// "Swap places": the lead's own default look in place of one of the character's ordinary
    /// looks (kind 4); a composed outfit (3) and an added piece (1) are left as they are.
    fn stand_in(&self, appearance: u64) -> Option<u64> {
        let own = self.own_look.load(Relaxed) as u64;
        if own == 0 || appearance < 0x1_0000 {
            return None;
        }
        if mem::u8(appearance as usize + 8)? & 0xf != 4 || mem::u32(appearance as usize + 4)? == mem::u32(own as usize + 4)? {
            return None;
        }
        Some(own)
    }

    /// "Swap places": the lead's own look's files for the character's model, once a session.
    fn stand_in_files(&self) {
        let (number, own) = (self.other_number.load(Relaxed), self.own_look.load(Relaxed));
        if number == NO_MODEL as usize || own == 0 || self.stand_in_asked.swap(true, Relaxed) {
            return;
        }
        ask_files(number as u32, own);
        say(format_args!("swap places: {}'s own look's files were asked for, for {}'s model", self.name, name_of(self.index)));
    }

    /// Reads the pieces of the look the lead now wears, for the guard.
    fn note_pieces(&self, look: usize) {
        let pieces = look_pieces(look as u64).unwrap_or_default();
        *self.wearing_pieces.lock() = pieces;
    }
}

/// The lead whose model record is `record`, if the game's map has that lead yet.
fn lead_of_record(record: u64) -> Option<&'static Lead> {
    LEADS_STATE.iter().find(|l| l.known() && l.record.load(Relaxed) as u64 == record)
}

/// "Swap places": the appearance of a ped of the character a lead plays as is replaced by the
/// lead's own default look where [`Lead::stand_in`] says so.
fn swap_in(lead: &Lead, regs: &mut Regs, what: &str) {
    if let Some(own) = lead.stand_in(regs.rdx) {
        lead.stand_in_files();
        say_often(format_args!("swap places: a ped of {}'s model is {what} as {}", name_of(lead.index), lead.name));
        regs.rdx = own;
    }
}

/// The characters the leads wear are taken, and their looks' files asked for, at the first
/// request to dress or build any ped (the save's outfit is put together from what is loaded by
/// then).
fn ready_early() {
    if restore() {
        return;
    }
    for lead in &LEADS_STATE {
        let key = key_of(lead.index);
        if key != 0 && lead.other.load(Relaxed) != key && lead.known() && lookup(key).is_some() {
            let _ = lead.wearing();
        }
    }
}

/// Entry of the routine that dresses a ped that exists: `rcx` the ped, `rdx` the appearance.
unsafe extern "C" fn outfit_entered(regs: *mut Regs) {
    let _active = Active::enter();
    let regs = unsafe { &mut *regs };
    regs.rax = 0;
    if regs.rcx < 0x1_0000 {
        return;
    }
    ready_early();
    let record = mem::u64(regs.rcx as usize + 0x20);
    let Some(lead) = record.and_then(lead_of_record) else {
        if let Some(lead) =
            record.and_then(|r| LEADS_STATE.iter().find(|l| l.played() && r != 0 && l.other_record.load(Relaxed) as u64 == r))
        {
            swap_in(lead, regs, "dressed");
        }
        return;
    };
    let wearing = lead.wearing();
    let is_player = regs.rcx == local_player();
    // The fifth argument: what the outfit's record has to hold for it to go on.
    let token = mem::u64(&regs.ret as *const u64 as usize + 0x28).unwrap_or(0);
    let trainers = is_trainer_request(regs.rdx);
    if !is_player && !trainers && dressed_copy(lead, regs.rcx) {
        return;
    }
    if !is_player && TICKS.load(Relaxed) > 30 && regs.rdx >= 0x1_0000 {
        match other_lead_turn(lead, regs.rcx, regs.rdx, trainers, token) {
            Some(Turn::Leave) => {
                regs.rax = 1;
                return;
            }
            Some(Turn::Kept) => {
                if let Some(kept) = lead.kept(token) {
                    say_often(format_args!("{}: the game had another outfit for them: their own look stays on ({} pieces)", lead.name, kept.pieces.len()));
                    now_wears(lead.index, regs.rcx, Wears::Kept);
                    regs.rdx = kept.at as u64;
                    return;
                }
            }
            Some(Turn::Game) => return,
            None => {}
        }
    }
    if trainers || is_player {
        let ours = trainers && kept_look(lead.index, lead.who()).is_some_and(|k| look_pieces(regs.rdx).is_some_and(|p| lead_look::same(&p, &k.pieces)));
        now_wears(lead.index, regs.rcx, if ours { Wears::Kept } else { Wears::Other });
    }
    if is_player && trainers {
        // VITrainer's own outfit apply: always allow straight through without intercepting or
        // treating it as a GTA VI game dress.
        return;
    }
    if is_player && TICKS.load(Relaxed) > 30 && regs.rdx >= 0x1_0000 {
        // Every whole outfit counts (a shower's is not a composed one), except the looks put on by
        // this module itself. Kind 1 is one piece on top.
        let kind = mem::u8(regs.rdx as usize + 8).map_or(0, |b| b & 0xf);
        let filed = mem::u32(regs.rdx as usize + 4).map_or(0, |f| f as usize);
        let own = kind != 3
            && (IN_TICK.load(Relaxed)
                || (filed != 0 && filed == lead.filed.load(Relaxed))
                || [lead.look.load(Relaxed), lead.own_look.load(Relaxed)].contains(&(regs.rdx as usize)));
        if kind != 1 && !own {
            if let Some(pieces) = look_pieces(regs.rdx) {
                if pieces.len() >= 4 {
                    record_wardrobe_intercept(lead.index, &pieces);
                }
            }
        }
    }
    if let Some(look) = lead.worn(regs.rdx, false) {
        lead.files_this_session(look);
        say_often(format_args!(
            "{} dressed in {}",
            lead.name,
            if kept_look(lead.index, lead.who()).is_some_and(|k| k.at as u64 == look) {
                "their own look"
            } else if wearing {
                "the worn look"
            } else {
                "their own default look"
            }
        ));
        regs.rdx = look;
    }
}

/// The last peds of each lead's model that aren't the player but were dressed while that lead was played.
static COPIES: [Spin<[u64; 4]>; LEADS] = [const { Spin::new([0; 4]) }; LEADS];

/// Whether `lead` is the one being played.
fn is_played(lead: &Lead) -> bool {
    let player = local_player();
    player >= 0x1_0000 && mem::u64(player as usize + 0x20) == Some(lead.record.load(Relaxed) as u64)
}

/// Whether the ped at `ped`, which isn't the player, is another of the lead being played and was dressed
/// before: the copy a wardrobe tries clothes on. (The first time it gets the lead's own look: a ped just
/// built can also be the next one the player plays as.)
fn dressed_copy(lead: &Lead, ped: u64) -> bool {
    if !is_played(lead) {
        return false;
    }
    {
        let mut copies = COPIES[lead.index].lock();
        if !copies.contains(&ped) {
            copies.rotate_right(1);
            copies[0] = ped;
            return false;
        }
    }
    static TOLD: AtomicU64 = AtomicU64::new(0);
    if TOLD.swap(ped, Relaxed) != ped {
        say_often(format_args!("{}: a copy of who you play is dressed by the game (a wardrobe)", lead.name));
    }
    true
}

// --- The leads' own looks (see `lead_look`) --------------------------------------------------------

/// The look the trainer keeps for each lead, as themselves and as the character they play as.
static KEPT: [Spin<[Option<Kept>; 2]>; LEADS] = [const { Spin::new([None, None]) }; LEADS];
/// The ped each lead was last dressed on, and in what.
static WEARS: [Spin<(u64, Wears)>; LEADS] = [const { Spin::new((0, Wears::Unknown)) }; LEADS];

/// An outfit a companion plugin asked for: whom for, when, and its id once it came.
struct PluginsAsk {
    ped: u64,
    at: u64,
    id: u64,
}
static PLUGINS_ASK: [Spin<PluginsAsk>; LEADS] = [const { Spin::new(PluginsAsk { ped: 0, at: 0, id: 0 }) }; LEADS];
static PLUGINS_SEEN: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
/// How long a plugin's outfit may take to load.
const PLUGINS_WAIT_MS: u64 = 10_000;

fn slot_of(who: u64) -> usize {
    usize::from(who != 0)
}

/// Keeps `pieces`, which the game knows as `id`, as the look of `lead` playing as `who` (0: as
/// themselves). The outfit behind the id has to stay loaded until another is kept or [`forget_look`].
pub fn keep_look(lead: usize, who: u64, id: [u32; 3], pieces: Vec<(u32, u32)>) {
    if lead >= LEADS || pieces.is_empty() {
        return;
    }
    // The game may be reading the bytes of the look before: each gets its own.
    let at: &'static mut [u32; 4] = Box::leak(Box::new([id[0], id[1], id[2], 0]));
    let at = at.as_ptr() as usize;
    let was = {
        let mut kept = KEPT[lead].lock();
        kept[slot_of(who)].replace(Kept { who, at, pieces })
    };
    if was.is_some() {
        let mut wears = WEARS[lead].lock();
        if wears.1 == Wears::Kept {
            wears.1 = Wears::Other;
        }
    }
}

pub fn forget_look(lead: usize, who: u64) {
    if lead < LEADS {
        KEPT[lead].lock()[slot_of(who)] = None;
    }
}

fn kept_look(lead: usize, who: u64) -> Option<Kept> {
    KEPT[lead].lock()[slot_of(who)].clone().filter(|k| k.who == who)
}

/// Whether the game can put on the look at `at` now: what its own dressing routine checks first.
fn look_ready(at: usize, token: u64) -> bool {
    if !INSTALLED.load(Relaxed) {
        return false;
    }
    // SAFETY: the game's lookup of a look by its 12 bytes, which are ours.
    let record = unsafe { core::mem::transmute::<usize, OutfitRecordOf>(self::at(g::CHARACTER_OUTFIT_RECORD.rva))(at as *const u8) } as usize;
    record >= 0x1_0000
        && mem::u64(record + 0x3d8) == Some(token)
        && mem::u8(record + 0x39).zip(mem::u8(at + 0xa)).is_some_and(|(state, flags)| lead_look::loaded(state, flags))
}

fn now_wears(lead: usize, ped: u64, what: Wears) {
    *WEARS[lead].lock() = (ped, what);
}

fn wears(lead: usize, ped: u64) -> Wears {
    let (whose, what) = *WEARS[lead].lock();
    if whose == ped { what } else { Wears::Unknown }
}

/// What the ped at `ped` was last dressed in, for the trainer.
pub fn lead_wears(lead: usize, ped: usize) -> Wears {
    if lead < LEADS { wears(lead, ped as u64) } else { Wears::Unknown }
}

/// The ped at `ped` was looked at and shows the lead's own look.
pub fn wears_own_look(lead: usize, ped: usize) {
    if lead < LEADS {
        now_wears(lead, ped as u64, Wears::Kept);
    }
}

/// Notes a companion plugin's request for a lead.
fn note_plugins() {
    let n = crate::outfit_requests::from_companions();
    if PLUGINS_SEEN.swap(n, Relaxed) == n {
        return;
    }
    let ped = crate::outfit_requests::last_ped();
    if let Some(lead) = mem::u64(ped as usize + 0x20).and_then(lead_of_record) {
        *PLUGINS_ASK[lead.index].lock() = PluginsAsk { ped, at: crate::sys::now_ms(), id: 0 };
    }
}

/// Whether the outfit `id` for `ped` is one a companion plugin asked for.
fn is_plugins(lead: usize, ped: u64, id: u64, pieces: &[(u32, u32)], kept: &[(u32, u32)]) -> bool {
    note_plugins();
    let mut ask = PLUGINS_ASK[lead].lock();
    if ask.ped != ped || id == 0 {
        return false;
    }
    if ask.id == 0 && crate::sys::now_ms().saturating_sub(ask.at) < PLUGINS_WAIT_MS && lead_look::made_from_worn(pieces, kept) {
        ask.id = id;
    }
    ask.id == id
}

/// What becomes of the outfit at `appearance`, asked for the lead who isn't played. `None`: nothing is
/// known of their own look.
fn other_lead_turn(lead: &Lead, ped: u64, appearance: u64, trainers: bool, token: u64) -> Option<Turn> {
    let kept = kept_look(lead.index, lead.who())?;
    let kind = mem::u8(appearance as usize + 8)? & 0xf;
    let pieces = look_pieces(appearance).unwrap_or_default();
    let plugins = !trainers && is_plugins(lead.index, ped, mem::u64(appearance as usize)?, &pieces, &kept.pieces);
    let clothed = pieces.iter().any(|p| crate::engine::item_exists(p.0) && lead_look::is_clothes_category(crate::engine::item_category(p.0)));
    let turn = lead_look::for_the_other_lead(lead_look::Request {
        ours: trainers || plugins,
        kept: true,
        ready: look_ready(kept.at, token),
        wears: wears(lead.index, ped),
        one_piece: kind == 1,
        composed: kind == 3,
        clothed,
        themselves: lead.who() == 0,
    });
    if turn != Turn::Game && kind != 1 && pieces.len() >= 4 && !lead_look::made_from_worn(&pieces, &kept.pieces) {
        *GAME_HAD[lead.index].lock() = pieces.clone();
    }
    if turn == Turn::Game && kind != 1 {
        let what = if plugins {
            Wears::Plugins
        } else if trainers && lead_look::same(&pieces, &kept.pieces) {
            Wears::Kept
        } else if !clothed && kind != 3 {
            Wears::Bare
        } else {
            Wears::Other
        };
        now_wears(lead.index, ped, what);
    }
    if turn == Turn::Leave {
        static LAST: Spin<(u64, u64)> = Spin::new((0, 0));
        let id = mem::u64(appearance as usize)?;
        let mut last = LAST.lock();
        if *last != (ped, id) {
            *last = (ped, id);
            say_often(format_args!("{}: left as they are (the game had {} pieces for them)", lead.name, pieces.len()));
        }
    }
    Some(turn)
}

// --- Gear only for who you play (see `companion_gear`) --------------------------------------------

static OWN_GEAR: AtomicBool = AtomicBool::new(false);
/// When the game last changed the player's own clothes, and when the loadout wheel was last up.
static PLAYER_CHANGED_AT: AtomicU64 = AtomicU64::new(0);
static WHEEL_AT: AtomicU64 = AtomicU64::new(0);
/// When the trainer last changed the player's clothes: the other lead never copies that.
static TRAINER_CHANGED_AT: AtomicU64 = AtomicU64::new(0);
static KNOWN_CLOTHES: [Spin<companion_gear::Known>; LEADS] = [const { Spin::new(companion_gear::Known::NEW) }; LEADS];
/// `*(state + 0xC)`: the quick select wheel is up.
const QUICK_SELECT_STATE: u32 = 0x09DC_62D0;

/// Whether the other lead leaves their hat, glasses, mask and vest as they are when the player
/// changes theirs.
pub fn set_own_gear(on: bool) {
    if OWN_GEAR.swap(on, Relaxed) != on {
        for known in &KNOWN_CLOTHES {
            known.lock().held.clear();
        }
    }
}

/// Whether the loadout wheel was up in the last few seconds.
pub fn wheel_lately() -> bool {
    let at = WHEEL_AT.load(Relaxed);
    at != 0 && crate::sys::now_ms().saturating_sub(at) < WHEEL_LATELY_MS
}
/// A piece changed on the wheel goes on or off within this.
const WHEEL_LATELY_MS: u64 = 5_000;

/// The outfit the game last had for each lead while the other was played, for [`game_outfit_of`].
static GAME_HAD: [Spin<Pieces>; LEADS] = [const { Spin::new(Vec::new()) }; LEADS];

/// The game's own outfit for `lead` as it asked for it while the other lead was played (empty: it
/// didn't).
pub fn game_outfit_of(lead: usize) -> Vec<(u32, u32)> {
    if lead < LEADS { GAME_HAD[lead].lock().clone() } else { Vec::new() }
}

pub fn own_gear() -> bool {
    OWN_GEAR.load(Relaxed)
}

fn is_gear(hash: u32) -> bool {
    crate::engine::item_exists(hash) && companion_gear::is_gear_category(crate::engine::item_category(hash))
}

/// Notes what a lead is dressed in, and tells whether it is the other lead copying the player's
/// change of gear, to be left out.
fn copies_gear(lead: &Lead, ped: u64, appearance: u64, trainers: bool) -> bool {
    if TICKS.load(Relaxed) <= 30 || appearance < 0x1_0000 {
        return false;
    }
    let player = ped == local_player();
    let kind = mem::u8(appearance as usize + 8).map_or(0, |b| b & 0xf);
    let Some(want) = look_pieces(appearance).filter(|p| !p.is_empty()) else { return false };
    let now = crate::sys::now_ms();
    let by_trainer = now.saturating_sub(TRAINER_CHANGED_AT.load(Relaxed)) < companion_gear::AFTER_MS;
    let around = companion_gear::Around {
        player_changed: by_trainer || now.saturating_sub(PLAYER_CHANGED_AT.load(Relaxed)) < companion_gear::AFTER_MS,
        wheel: now.saturating_sub(WHEEL_AT.load(Relaxed)) < companion_gear::AFTER_MS,
        one_piece: kind == 1,
    };
    let mut known = KNOWN_CLOTHES[lead.index].lock();
    if !player && !trainers && (by_trainer || OWN_GEAR.load(Relaxed)) && companion_gear::is_copy(&known, &want, around, is_gear) {
        if known.held != want {
            say_often(format_args!(
                "{} keeps their own gear: a change copied from yours was left out ({} pieces, {} worn)",
                lead.name,
                want.len(),
                known.worn.len()
            ));
            known.held = want;
        }
        return true;
    }
    if kind == 1 {
        return false;
    }
    if player && !trainers && known.game != want {
        PLAYER_CHANGED_AT.store(now, Relaxed);
    }
    if player && trainers && known.worn != want {
        TRAINER_CHANGED_AT.store(now, Relaxed);
    }
    known.held.clear();
    if !trainers {
        known.game = want.clone();
    }
    known.worn = want;
    false
}

/// The last replaced request in the game's dress wrapper: (ped, look bytes, r8, r9) and when.
static WEARS_LAST: Spin<Option<((u64, [u8; 12], u8, u32), u64)>> = Spin::new(None);
const WEARS_RUN_MS: u64 = 1000;

/// Before the dress call in the game's wrapper: a repeat of the last replaced request for the
/// same ped within a second is answered "done" (`rax` = 1) and left out; never one of the game's
/// composed outfits.
unsafe extern "C" fn dress_called(regs: *mut Regs) {
    let _active = Active::enter();
    let regs = unsafe { &mut *regs };
    regs.rax = 0;
    if regs.rcx < 0x1_0000 {
        return;
    }
    let Some(lead) = mem::u64(regs.rcx as usize + 0x20).and_then(lead_of_record) else {
        return;
    };
    let trainers = is_trainer_request(regs.rdx);
    // (A lead whose own look is known is looked after where every outfit goes through.)
    // (Nor is a wardrobe's copy of the player held back.)
    let known = regs.rcx != local_player() && (kept_look(lead.index, lead.who()).is_some() || is_played(lead));
    if known {
        return;
    }
    if copies_gear(lead, regs.rcx, regs.rdx, trainers) {
        regs.rax = 1;
        return;
    }
    if regs.rcx == local_player() && trainers {
        return;
    }
    if lead.worn(regs.rdx, false).is_none() {
        return;
    }
    let mut look = [0u8; 12];
    if !mem::bytes(regs.rdx as usize, &mut look) {
        return;
    }
    let asked = (regs.rcx, look, regs.r8 as u8, regs.r9 as u32);
    let now = crate::sys::now_ms();
    let composed = look[8] & 0xf == 3;
    let mut last = WEARS_LAST.lock();
    if let Some((before, when)) = last.as_ref() {
        if !composed && *before == asked && now.saturating_sub(*when) < WEARS_RUN_MS {
            regs.rax = 1;
        }
    }
    *last = Some((asked, now));
}

/// Entry of the routine that builds a ped dressed: `ecx` the model number, `rdx` the appearance.
unsafe extern "C" fn build_entered(regs: *mut Regs) {
    let _active = Active::enter();
    let regs = unsafe { &mut *regs };
    ready_early();
    let number = (regs.rcx as u32 & NO_MODEL) as usize;
    let Some(lead) = LEADS_STATE.iter().find(|l| l.known() && l.number.load(Relaxed) == number) else {
        if let Some(lead) =
            LEADS_STATE.iter().find(|l| l.played() && number != NO_MODEL as usize && l.other_number.load(Relaxed) == number)
        {
            swap_in(lead, regs, "built");
        }
        return;
    };
    // Let the very first player build during session boot (`TICKS == 0`) build Lucia/Jason with
    // their own real look so GTA VI's internal wardrobe/closet buffer initializes to the real
    // protagonist instead of the startup-swapped NPC. `sync_leads()` dresses the swapped character
    // ~80ms later on the first game frame (still behind the loading screen).
    if TICKS.load(Relaxed) == 0 {
        if regs.rdx >= 0x1_0000 {
            if let Some(pieces) = look_pieces(regs.rdx) {
                if pieces.len() >= 4 {
                    *INITIAL_GAME_OUTFIT[lead.index].lock() = pieces;
                }
            }
        }
        return;
    }
    if OUR_BUILD.load(Relaxed) {
        return;
    }
    let wearing = lead.wearing();
    *WEARS[lead.index].lock() = (0, Wears::Unknown);
    *COPIES[lead.index].lock() = [0; 4];
    if let Some(kept) = lead.kept(0) {
        say_often(format_args!("{} built in their own look ({} pieces)", lead.name, kept.pieces.len()));
        regs.rdx = kept.at as u64;
        return;
    }
    if let Some(look) = lead.worn(regs.rdx, false) {
        lead.files_this_session(look);
        say_often(format_args!("{} built in {}", lead.name, if wearing { "the worn look" } else { "their own default look" }));
        regs.rdx = look;
    }
}

/// Set while the trainer itself makes a person: they are dressed as asked.
static OUR_BUILD: AtomicBool = AtomicBool::new(false);

pub fn set_our_build(on: bool) {
    OUR_BUILD.store(on, Relaxed);
}

/// Set while our own code runs on the game's thread in the every-frame hook.
static IN_TICK: AtomicBool = AtomicBool::new(false);
static TICKS: AtomicU64 = AtomicU64::new(0);

/// Entry of the make-the-player routine (a session starts): the looks' files are asked for anew.
unsafe extern "C" fn create_entered(_regs: *mut Regs) {
    let _active = Active::enter();
    if IN_TICK.load(Relaxed) {
        return;
    }
    for lead in &LEADS_STATE {
        if lead.wearing() {
            ask_files(lead.number.load(Relaxed) as u32, lead.look.load(Relaxed));
            say(format_args!("{} wears {}: a session starts: the look's files are asked for", lead.name, name_of(lead.index)));
        } else if swapped(lead.index) && !restore() && lead.known() && lead.own_look.load(Relaxed) != 0 {
            ask_files(lead.number.load(Relaxed) as u32, lead.own_look.load(Relaxed));
        }
        lead.loaded.store(false, Relaxed);
        lead.stand_in_asked.store(false, Relaxed);
        if lead.played() {
            lead.stand_in_files();
        }
    }
    *WEARS_LAST.lock() = None;
    PIECES_SEEN.lock().clear();
    GUARDED.lock().clear();
}

/// The look loaded ahead of a choice: the lead, the character, the look, and what holds its files.
static AHEAD: Spin<Option<((usize, u64, usize), u16)>> = Spin::new(None);

/// Has the files of a look the player is about to choose loaded, `(lead, character, look)`, letting
/// go of the one before. `None` lets go of it. From the trainer's own update.
pub fn load_ahead(choice: Option<(usize, u64, usize)>) {
    let had = *AHEAD.lock();
    if had.map(|(what, _)| what) == choice {
        return;
    }
    crate::engine::script_locked(|| {
        let held = choice.and_then(|(lead, key, look)| {
            let own = lookup(LEADS_STATE.get(lead)?.key)?;
            let other = lookup(key)?;
            let (bytes, under) = look_of(other.number, look);
            if under == 0 || Some(under) != mem::u32(other.record + g::MODEL_RECORD_WARDROBE) {
                return None;
            }
            #[repr(C, align(16))]
            struct Look([u8; 16]);
            let bytes = Look(bytes);
            // SAFETY: a look the game just filled in.
            unsafe { crate::engine::request_look(own.number, bytes.0.as_ptr() as usize) }
        });
        // (A choice whose files can't be asked for is remembered too: it isn't tried again.)
        *AHEAD.lock() = choice.map(|what| (what, held.unwrap_or(0)));
        if let Some((_, word)) = had.filter(|(_, word)| *word != 0) {
            crate::engine::release_model_request(word);
        }
    });
}

/// How long a change is tried for before it is left to the game's next dressing.
const CHANGE_WAIT_MS: u64 = 20_000;

/// Acts on a change of a lead's character or look, or of the on/off: the look's files are asked for
/// once, then the player is dressed in it as soon as the game takes it. One call at a time (see
/// [`IN_TICK`]).
fn sync_leads() {
    for lead in &LEADS_STATE {
        let key = key_of(lead.index);
        let now = (key, look_of_lead(lead.index), restore() || key == 0);
        let before = *lead.seen.lock();
        let Some(before) = before else {
            *lead.seen.lock() = Some(now);
            continue;
        };
        if before == now {
            continue;
        }
        let (first, since) = {
            let mut asked = lead.asked.lock();
            match *asked {
                Some((change, since)) if change == now => (false, since),
                _ => {
                    let since = crate::sys::now_ms();
                    *asked = Some((now, since));
                    (true, since)
                }
            }
        };
        let skip = SKIP_NEXT_DRESS[lead.index].load(Relaxed);
        let done = if now.2 {
            if before.2 {
                true
            } else {
                if first {
                    say(format_args!("{} is as the game has them again", lead.name));
                }
                if skip { lead.prepare_own_files() } else { lead.take_off(first) }
            }
        } else {
            if first {
                say(format_args!("{} now plays as {}, look {}", lead.name, name_of(lead.index), now.1));
            }
            if lead.wearing() {
                skip || lead.put_on(first)
            } else if lead.other.load(Relaxed) == key {
                // It can't be worn: the lead as themselves.
                lead.take_off(first)
            } else {
                false
            }
        };
        let took = crate::sys::now_ms().saturating_sub(since);
        if done || took >= CHANGE_WAIT_MS {
            SKIP_NEXT_DRESS[lead.index].store(false, Relaxed);
            *lead.seen.lock() = Some(now);
            *lead.asked.lock() = None;
            say(format_args!("{}: {} after {took} ms", lead.name, if done { "dressed" } else { "the look's files didn't come in" }));
        }
    }
}

/// Acts on a change at once, from the trainer's own update (inside a game script). The game's
/// removal of peds, which [`tick`] waits for, can be seconds away. The dressing goes through the
/// same routine, under the same lock, as the script command that dresses a ped; files are asked
/// for the way the wardrobe asks for them, and never waited for.
pub fn sync_from_script() {
    // While a session starts, the first change is left to the game's own thread (see `build_entered`).
    if !INSTALLED.load(Relaxed)
        || local_player() == 0
        || (TICKS.load(Relaxed) == 0 && crate::sys::now_ms().saturating_sub(INSTALLED_AT.load(Relaxed)) < FIRST_TICK_MS)
    {
        return;
    }
    let changed = LEADS_STATE.iter().any(|lead| {
        let key = key_of(lead.index);
        let now = (key, look_of_lead(lead.index), restore() || key == 0);
        lead.seen.lock().is_some_and(|seen| seen != now)
    });
    if !changed && READY_MADE_REQ.lock().is_none() {
        return;
    }
    if IN_TICK.swap(true, Relaxed) {
        return;
    }
    FROM_SCRIPT.store(true, Relaxed);
    crate::engine::script_locked(|| {
        sync_leads();
        resolve_ready_made();
    });
    FROM_SCRIPT.store(false, Relaxed);
    IN_TICK.store(false, Relaxed);
}

/// True when hooks are installed and at least one lead has switched back to themselves (`key == 0`
/// or swap disabled) but `take_off()` has not yet completed for them on `CHARACTER_FRAME_CALL`.
pub fn pending_revert() -> bool {
    if !INSTALLED.load(Relaxed) {
        return false;
    }
    LEADS_STATE.iter().any(|lead| {
        let key = key_of(lead.index);
        let off = restore() || key == 0;
        off && matches!(*lead.seen.lock(), Some((_, _, false)))
    })
}

/// True when hooks are installed and `lead`'s newly chosen swapped character/look has not yet
/// completed its `CHARACTER_FRAME_CALL` transition (`put_on`).
pub fn pending_apply(lead: usize) -> bool {
    if !INSTALLED.load(Relaxed) {
        return false;
    }
    let Some(l) = LEADS_STATE.get(lead) else { return false };
    let key = key_of(lead);
    if key == 0 || restore() {
        return false;
    }
    let now = (key, look_of_lead(lead), false);
    *l.seen.lock() != Some(now)
}

/// Before the game's every-frame removal of peds, on its own thread: acts on a change of a lead's
/// character or look, or of the on/off.
unsafe extern "C" fn tick(_regs: *mut Regs) {
    let _active = Active::enter();
    let n = TICKS.fetch_add(1, Relaxed);
    if n == 0 {
        say(format_args!("the every-frame hook runs"));
    }
    note_plugins();
    if IN_TICK.swap(true, Relaxed) {
        return;
    }
    if n % 4 == 0
        && mem::u64(at(QUICK_SELECT_STATE)).filter(|&p| p >= 0x1_0000).and_then(|p| mem::u8(p as usize + 0xC)).is_some_and(|up| up != 0)
    {
        WHEEL_AT.store(crate::sys::now_ms(), Relaxed);
    }
    if n % 120 == 0 {
        for lead in &LEADS_STATE {
            let look = lead.look.load(Relaxed);
            if look != 0 && lead.status.load(Relaxed) == READY && key_of(lead.index) != 0 && lead.wearing_pieces.lock().is_empty() {
                lead.note_pieces(look);
            }
        }
    }
    sync_leads();
    resolve_ready_made();
    IN_TICK.store(false, Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_thunk_saves_calls_restores_and_jumps_on() {
        let code = before_thunk(0x1122_3344_5566_7788, &[0x56, 0x57], 0x99aa_bbcc_ddee_ff00, false);
        assert_eq!(&code[..12], &[0x9C, 0x50, 0x51, 0x52, 0x41, 0x50, 0x41, 0x51, 0x41, 0x52, 0x41, 0x53]);
        let call = code.windows(2).position(|w| w == [0x48, 0xB8]).unwrap();
        assert_eq!(&code[call + 2..call + 10], &0x1122_3344_5566_7788u64.to_le_bytes());
        assert_eq!(&code[call + 10..call + 12], &[0xFF, 0xD0]);
        let tail = &code[code.len() - 16..];
        assert_eq!(&tail[..2], &[0x56, 0x57], "the replaced bytes run after the registers are back");
        assert_eq!(&tail[2..8], &[0xFF, 0x25, 0, 0, 0, 0]);
        assert_eq!(&tail[8..], &0x99aa_bbcc_ddee_ff00u64.to_le_bytes());
        // Eight pushes (64 bytes) after the return address and 0x88 more keep the call aligned.
        assert_eq!((8 + 8 * 8 + 0x88) % 16, 0);
        let skippable = before_thunk(1, &[], 2, true);
        assert_eq!(&skippable[skippable.len() - 20..skippable.len() - 14], &[0x48, 0x85, 0xC0, 0x74, 0x01, 0xC3]);
    }

    /// The wardrobe's steps, through the real hooks: it builds a copy of the lead being played, dresses it,
    /// and then asks for one outfit after another on it.
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    #[test]
    fn a_wardrobe_dresses_its_copy_of_the_player() {
        fn ped(record: u64) -> &'static mut [u64; 512] {
            let ped = Box::leak(Box::new([0u64; 512]));
            ped[4] = record; // +0x20
            ped
        }
        let at = |p: &[u64; 512]| p.as_ptr() as u64;
        let (jason, lucia) = (&LEADS_STATE[1 - LUCIA], &LEADS_STATE[LUCIA]);
        let records: [&'static [u64; 512]; 2] = [ped(0), ped(0)];
        let was = (lucia.record.load(Relaxed), jason.record.load(Relaxed), BASE.load(Relaxed));
        lucia.record.store(at(records[0]) as usize, Relaxed);
        jason.record.store(at(records[1]) as usize, Relaxed);
        let (player, copy, second) = (ped(at(records[0])), ped(at(records[0])), ped(at(records[0])));
        let companion = ped(at(records[1]));
        let slot: &'static mut u64 = Box::leak(Box::new(at(player)));
        BASE.store((slot as *const u64 as usize).wrapping_sub(g::LOCAL_PLAYER_PED as usize), Relaxed);
        assert_eq!(local_player(), at(player));
        let kept = |lead: usize| keep_look(lead, 0, [1, 2, 3], vec![(0xb717_4333, 1); 8]);
        kept(LUCIA);
        kept(jason.index);
        // (A session that has been running for a while.)
        let ticks = TICKS.swap(1000, Relaxed);

        // The first time it gets her own look; from then on every outfit the game asks for goes on.
        assert!(!dressed_copy(lucia, at(copy)));
        let outfits: &'static [[u32; 4]; 3] = Box::leak(Box::new([[11, 12, 3, 0], [21, 22, 4, 0], [31, 32, 1, 0]]));
        for round in 0..3 {
            for outfit in outfits {
                for hook in [outfit_entered as unsafe extern "C" fn(*mut Regs), dress_called] {
                    let mut regs: Regs = unsafe { core::mem::zeroed() };
                    regs.rcx = at(copy);
                    regs.rdx = outfit.as_ptr() as u64;
                    unsafe { hook(&mut regs) };
                    assert_eq!((regs.rax, regs.rdx), (0, outfit.as_ptr() as u64), "round {round}: the game's outfit, not answered for");
                }
            }
            // A second copy beside it changes nothing for the first.
            assert_eq!(dressed_copy(lucia, at(second)), round > 0);
        }
        // The lead who isn't played is no copy, however often the game asks.
        for _ in 0..3 {
            assert!(!dressed_copy(jason, at(companion)));
        }
        // Once Jason is played, Lucia is the companion again.
        *slot = at(companion);
        assert!(!dressed_copy(lucia, at(copy)));

        TICKS.store(ticks, Relaxed);
        forget_look(LUCIA, 0);
        forget_look(jason.index, 0);
        for copies in &COPIES {
            *copies.lock() = [0; 4];
        }
        lucia.record.store(was.0, Relaxed);
        jason.record.store(was.1, Relaxed);
        BASE.store(was.2, Relaxed);
    }

    /// The dress hook's thunk, run: our routine can let the game's go on, change what it is given, or
    /// answer for it.
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    #[test]
    fn the_dress_thunk_passes_changes_and_answers() {
        extern "system" {
            fn VirtualAlloc(at: usize, size: usize, kind: u32, protect: u32) -> *mut u8;
        }
        unsafe extern "C" fn ours(regs: *mut Regs) {
            let regs = &mut *regs;
            // The fifth argument, where the dressing hook reads it.
            let fifth = *((&regs.ret as *const u64 as usize + 0x28) as *const u64);
            assert_eq!(fifth, 55);
            regs.rax = u64::from(regs.rcx == 2);
            if regs.rcx == 3 {
                regs.rdx = 1000;
            }
        }
        // The game's routine: push rsi; pop rsi (replayed), then: lea rax, [rdx + r8]; add rax, r9; ret
        unsafe {
            let page = VirtualAlloc(0, 0x1000, 0x3000, 0x40) as usize;
            let rest = [0x4Au8, 0x8D, 0x04, 0x02, 0x4C, 0x01, 0xC8, 0xC3];
            core::ptr::copy_nonoverlapping(rest.as_ptr(), page as *mut u8, rest.len());
            let code = before_thunk(ours as usize as u64, &[0x56, 0x5E], page as u64, true);
            core::ptr::copy_nonoverlapping(code.as_ptr(), (page + 0x100) as *mut u8, code.len());
            let run: extern "win64" fn(u64, u64, u64, u64, u64) -> u64 = core::mem::transmute(page + 0x100);
            assert_eq!(run(1, 10, 20, 30, 55), 60, "as the game had it");
            assert_eq!(run(3, 10, 20, 30, 55), 1050, "another outfit instead");
            assert_eq!(run(2, 10, 20, 30, 55), 1, "done, and nothing changes");
        }
    }

    #[test]
    fn another_mods_hooks_are_followed() {
        // The bbc mod's entry jump (E9 rel32, then nops over the rest of the prologue).
        let entry = 0x1_4277_8520usize;
        let theirs = 0x1_6000_0000usize;
        let rel = (theirs as i64 - (entry as i64 + 5)) as i32;
        let mut head = [0x90u8; 8];
        head[0] = 0xE9;
        head[1..5].copy_from_slice(&rel.to_le_bytes());
        assert_eq!(foreign_entry(entry, head), Some(theirs));
        assert_eq!(foreign_entry(entry, [0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54]), None);
        // Ours over theirs keeps the nops; taking ours out puts their jump back.
        let w = entry_word(entry, head, 0x1_5000_0000).unwrap();
        assert_eq!(&(w.new as u64).to_le_bytes()[5..], &[0x90, 0x90, 0x90]);
        assert_eq!(w.old as u64, u64::from_le_bytes(head));
        // A call another mod redirected: we follow it on to their thunk.
        let site = 0x1_419e_4ec8usize;
        let mut around = [0x90u8; 16];
        let rel = (theirs as i64 - (site as i64 + 5)) as i32;
        around[8] = 0xE8;
        around[9..13].copy_from_slice(&rel.to_le_bytes());
        assert_eq!(call_target(&around, site), Some(theirs));
        assert!(!is_call_to(&around, site, 0x1_4277_8520));
        around[8] = 0x90;
        assert_eq!(call_target(&around, site), None);
    }

    #[test]
    fn an_entry_becomes_a_jump_and_keeps_its_last_three_bytes() {
        let head = [0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54];
        let w = entry_word(0x1_4277_8520, head, 0x1_5000_0000).unwrap();
        let new = (w.new as u64).to_le_bytes();
        assert_eq!(new[0], 0xE9);
        assert_eq!(i32::from_le_bytes(new[1..5].try_into().unwrap()) as i64, 0x1_5000_0000i64 - 0x1_4277_8525);
        assert_eq!(&new[5..], &head[5..]);
        assert_eq!(w.old as u64, u64::from_le_bytes(head));
        assert!(!w.wide);
        assert!(entry_word(0x1_4277_8524, head, 0x1_5000_0000).is_none(), "only an aligned entry");
        assert!(entry_word(0x1_4000_0000, head, 0x2_4000_0000).is_none(), "out of reach");
    }

    #[test]
    fn a_call_is_rewritten_inside_one_aligned_word() {
        // The dress call: at an eight-aligned address, one u64.
        let mut around = [0x90u8; 16];
        let site = 0x1_419e_4ec8usize;
        around[8..13].copy_from_slice(&[0xe8, 0x53, 0x36, 0xd9, 0x00]);
        assert!(is_call_to(&around, site, 0x1_4277_8520));
        let w = call_word(site, around, 0x1_5000_0000).unwrap();
        assert_eq!((w.at, w.wide), (site, false));
        let new = (w.new as u64).to_le_bytes();
        assert_eq!(new[0], 0xE8);
        assert_eq!(i32::from_le_bytes(new[1..5].try_into().unwrap()) as i64, 0x1_5000_0000i64 - (site as i64 + 5));
        assert_eq!(&new[5..], &[0x90; 3]);
        // The every-frame call: four bytes into a line, across two u64s: one u128.
        let mut around = [0xccu8; 16];
        let site = 0x1_421f_1fe4usize;
        around[4..9].copy_from_slice(&[0xe8, 0x27, 0xae, 0xa5, 0xfe]);
        assert!(is_call_to(&around, site, 0x1_40c4_ce10));
        let w = call_word(site, around, 0x1_5000_0000).unwrap();
        assert_eq!((w.at, w.wide), (0x1_421f_1fe0, true));
        let new = w.new.to_le_bytes();
        assert_eq!(&new[..5], &[0xcc, 0xcc, 0xcc, 0xcc, 0xe8]);
        assert_eq!(&new[9..], &[0xcc; 7]);
        assert_eq!(w.old, u128::from_le_bytes(around));
        // Not a call, or one that would straddle the line: refused.
        assert!(call_word(site, [0x90; 16], 0x1_5000_0000).is_none());
        let mut late = [0u8; 16];
        late[12] = 0xe8;
        assert!(call_word(0x1_4000_000c, late, 0x1_4000_1000).is_none());
    }

    #[test]
    fn the_layout_matches_the_hook_plan() {
        // The bytes the thunks replay are whole instructions of each routine's start.
        assert_eq!(&g::CHARACTER_DRESS_PED.bytes[..8], &[0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54]);
        assert_eq!(&g::CHARACTER_BUILD_PED.bytes[..8], &[0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x56, 0x57]);
        assert_eq!(g::CHARACTER_CREATE_PLAYER.bytes.len(), 10, "push rsi; push rdi; push rbx; sub rsp, 0x1c0");
        for site in [&g::CHARACTER_DRESS_PED, &g::CHARACTER_BUILD_PED, &g::CHARACTER_CREATE_PLAYER] {
            assert_eq!(site.rva % 16, 0, "{} is entered on an aligned word", site.name);
        }
        let dress = g::CHARACTER_DRESS_CALL.rva as i64 + 5 + i32::from_le_bytes(g::CHARACTER_DRESS_CALL.bytes[1..5].try_into().unwrap()) as i64;
        assert_eq!(dress, g::CHARACTER_DRESS_PED.rva as i64);
        let frame = g::CHARACTER_FRAME_CALL.rva as i64 + 5 + i32::from_le_bytes(g::CHARACTER_FRAME_CALL.bytes[1..5].try_into().unwrap()) as i64;
        assert_eq!(frame, g::CHARACTER_FRAME_TARGET.rva as i64);
        assert!(g::CHARACTER_DRESS_CALL.rva % 8 <= 3 || g::CHARACTER_DRESS_CALL.rva % 16 <= 11);
        assert!(g::CHARACTER_FRAME_CALL.rva % 8 <= 3 || g::CHARACTER_FRAME_CALL.rva % 16 <= 11);
    }

    #[test]
    fn the_guard_keeps_bodies_and_stops_floating_clothes() {
        let body = [1, 2, 3];
        let worn: Vec<(u32, u32)> = (1..=9).map(|c| (c, 0)).collect();
        // The worn look itself, and one with clothes changed: through.
        assert!(!bodiless(&worn, &worn, &body, false));
        let restyled: Vec<(u32, u32)> = [1, 2, 3, 20, 21, 22, 23].iter().map(|&c| (c, 0)).collect();
        assert!(!bodiless(&restyled, &worn, &body, false), "the character's own body is there");
        // Clothes only (the game's outfit put together before the look's files were in): stopped.
        let clothes: Vec<(u32, u32)> = [7, 8, 20, 21].iter().map(|&c| (c, 0)).collect();
        assert!(bodiless(&clothes, &worn, &body, false));
        assert!(!bodiless(&clothes, &worn, &body, true), "Lucia's own body is a body");
        // With no body list (a model the menu knows nothing of), two thirds of the worn look.
        assert!(!bodiless(&worn[..6], &worn, &[], false));
        assert!(bodiless(&worn[..5], &worn, &[], false));
        // The game's copy of the worn look, everything but the body in it: stopped (it was let through).
        assert!(bodiless(&worn[3..], &worn, &body, false));
        // Nothing known of the worn look: nothing stopped.
        assert!(!bodiless(&clothes, &[], &body, false));
    }

    #[test]
    fn lucias_own_body_is_told_apart_from_the_worn_one() {
        let lucia_piece = LUCIA_BODY[3];
        assert!(lucias_body(&[(lucia_piece, 0)], &[]));
        assert!(!lucias_body(&[(lucia_piece, 0)], &[lucia_piece]), "a piece the worn body has too is not hers");
        assert!(!lucias_body(&[(5, 0)], &[]));
    }

    #[test]
    fn the_way_back_replaces_only_outfits_made_as_someone_else() {
        let other = 0x7777_0001;
        // Clothes and another character's body, no body of Lucia's: made as someone else.
        let made_as_other = [(other, 0), (0x55, 0)];
        assert!(lucia_way_back(&made_as_other, &[], &[other]));
        assert!(lucia_way_back(&[(MANDY_VICKI_BODY[0], 0)], &[], &[]), "the original's Mandy and Vicki pieces count");
        // Her own body in it, or a part of an outfit of hers seen this session: left alone.
        assert!(!lucia_way_back(&[(other, 0), (LUCIA_BODY[0], 0)], &[], &[other]));
        let hers: Pieces = alloc::vec![(LUCIA_BODY[0], 0), (other, 0), (0x55, 0)];
        assert!(!lucia_way_back(&made_as_other, &[hers], &[other]));
        // Her head alone (no other character's pieces): left alone.
        assert!(!lucia_way_back(&[(0x55, 0), (0x56, 0)], &[], &[other]));
        // Jason: under two thirds of his own default look.
        let own: Vec<(u32, u32)> = (1..=9).map(|c| (c, 0)).collect();
        assert!(!jason_way_back(&own[..6], &own));
        assert!(jason_way_back(&own[..5], &own));
        assert!(!jason_way_back(&own[..1], &[]));
        // Jason in the player's own choice of clothes and body, with a piece more or less.
        let look: Vec<u32> = (40..85).collect();
        let mut asked: Vec<(u32, u32)> = look.iter().map(|&c| (c, 0)).collect();
        assert!(jason_way_back(&asked, &own) && made_from(&asked, &look));
        asked.truncate(38);
        asked.push((99, 0));
        assert!(made_from(&asked, &look));
        assert!(!made_from(&made_as_other, &look) && !made_from(&asked, &[]));
    }

    #[test]
    fn settings_are_kept_per_lead() {
        set_character(JASON, 0x1234, "Cal", alloc::vec![1, 2]);
        set_look(JASON, 3);
        assert_eq!((key_of(JASON), look_of_lead(JASON), name_of(JASON).as_str()), (0x1234, 3, "Cal"));
        assert!(swapped(JASON));
        set_character(JASON, 0x5678, "Raul", Vec::new());
        assert_eq!(look_of_lead(JASON), 0, "another character starts at its first look");
        set_look(JASON, 10_000);
        assert_eq!(look_of_lead(JASON), MOST_LOOKS - 1);
        set_character(JASON, 0, "", Vec::new());
        assert_eq!(status(JASON), (State::NotYet, 0));
        set_character(9, 1, "nobody", Vec::new());
    }
}
