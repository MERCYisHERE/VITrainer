//! Motorcycle rider ejection protection using the game's own ped knock-off mode.

use core::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::{Acquire, Release, Relaxed}};
use zrox::__private::rt::{engine, hooks, link, sys};
use zrox::{Error, Flow, Game, Result, ScriptHandle};

const COMPONENT: u32 = 0x01b6_1240;
const SET_MODE: u32 = 0x04c0_3500;
const MODE: usize = 0xb08;
const EJECTION_CHECK: u32 = 0x0056_07d0;
const CHECK_HEAD: [u8; 8] = [0x41,0x56,0x56,0x57,0x53,0x48,0x83,0xec];
const NEVER: u32 = 1;
const KEY: &str = "veh_never_fall";
static ENABLED: AtomicBool = AtomicBool::new(false);
static GENERATION: AtomicU32 = AtomicU32::new(0);
static RIDER: AtomicUsize = AtomicUsize::new(0);
static RIDER_ID: AtomicU32 = AtomicU32::new(0);
static BIKE: AtomicUsize = AtomicUsize::new(0);
static CHECK_ORIGINAL: AtomicUsize = AtomicUsize::new(0);
static CHECK_PATCH: zrox::host::Mutex<Option<u64>> = zrox::host::Mutex::new(None);
static ORIGINAL: zrox::host::Mutex<Option<(ScriptHandle, u32)>> = zrox::host::Mutex::new(None);

fn readable(address: usize, size: usize) -> bool {
    address != 0 && sys::query(address).is_some_and(|r| r.readable() && address.checked_add(size).is_some_and(|end| end <= r.base + r.size))
}

fn supported() -> bool {
    let get = link::game_addr(COMPONENT);
    let set = link::game_addr(SET_MODE);
    link::game_timestamp() == 0x6af7_83d4 && readable(get, 16) && readable(set, 16)
        && unsafe { engine::rd::<[u8; 16]>(get) } == [0x56,0x57,0x48,0x83,0xec,0x48,0x8b,0xb9,0x9c,0x00,0x00,0x00,0x48,0x89,0xce,0x89]
        && unsafe { engine::rd::<[u8; 16]>(set) } == [0x56,0x57,0x53,0x48,0x83,0xec,0x20,0x48,0x85,0xc9,0x0f,0x84,0x9d,0x00,0x00,0x00]
}

fn component(ped: usize) -> usize {
    let get: extern "C" fn(usize) -> usize = unsafe { core::mem::transmute(link::game_addr(COMPONENT)) };
    get(ped)
}

// All identified collision and rider-fall paths call this predicate. Mode 1
// has a seat-dependent exception when the second argument is true. Protect
// only the local rider, in the motorcycle tracked by the game-thread watch.
unsafe extern "C" fn ejection_check(ped: usize, special: bool) -> bool {
    if ped != 0 && RIDER.load(Acquire) == ped && engine::rd::<u32>(ped + 0x9c) == RIDER_ID.load(Relaxed) {
        let c = component(ped);
        let bike = BIKE.load(Relaxed);
        if c != 0 && bike != 0 {
            let flags = engine::rd::<u32>(c + 0x10);
            if (flags & 0x20 != 0 && engine::rd::<usize>(c + 0x898) & !0xf == bike)
                || (flags & 0x800 != 0 && engine::rd::<usize>(c + 0x8e8) & !0xf == bike) {
                return true;
            }
        }
    }
    let original: extern "C" fn(usize, bool) -> bool = core::mem::transmute(CHECK_ORIGINAL.load(Acquire));
    original(ped, special)
}

fn install_check() -> Result<()> {
    let mut patch = CHECK_PATCH.lock();
    if patch.is_some() { return Ok(()); }
    let at = link::game_addr(EJECTION_CHECK);
    if !readable(at, 8) || unsafe { engine::rd::<[u8; 8]>(at) } != CHECK_HEAD {
        return Err(Error::Unsupported("motorcycle ejection check on this game build"));
    }
    let jump = |target: usize| {
        let mut bytes = [0u8; 14];
        bytes[..6].copy_from_slice(&[0xff,0x25,0,0,0,0]);
        bytes[6..].copy_from_slice(&(target as u64).to_le_bytes());
        bytes
    };
    // The first five bytes are four complete pushes. Preserve them in the
    // original relay before replacing them with a five-byte near jump.
    let mut original = [0u8; 19];
    original[..5].copy_from_slice(&CHECK_HEAD[..5]);
    original[5..].copy_from_slice(&jump(at + 5));
    let original = unsafe { hooks::place_code(&original) }.map_err(|_| Error::Refused("could not create rider ejection relay"))?;
    let relay = unsafe { hooks::place_code(&jump(ejection_check as *const () as usize)) }.map_err(|_| Error::Refused("could not create rider protection relay"))?;
    let delta = i32::try_from(relay as i64 - (at + 5) as i64).map_err(|_| Error::Refused("rider protection relay is out of range"))?;
    let mut replacement = CHECK_HEAD;
    replacement[0] = 0xe9;
    replacement[1..5].copy_from_slice(&delta.to_le_bytes());
    let replacement = u64::from_le_bytes(replacement);
    CHECK_ORIGINAL.store(original, Release);
    unsafe { hooks::swap_code_u64(at, u64::from_le_bytes(CHECK_HEAD), replacement) }.map_err(|_| Error::Refused("the rider ejection code has changed"))?;
    *patch = Some(replacement);
    Ok(())
}

fn mode(ped: usize) -> Option<u32> {
    let component = component(ped);
    if component == 0 || !readable(component + MODE, 4) { return None; }
    Some(unsafe { engine::rd::<u32>(component + MODE) } & 7)
}

fn set_mode(ped: usize, value: u32) {
    let setter: extern "C" fn(usize, u32) = unsafe { core::mem::transmute(link::game_addr(SET_MODE)) };
    setter(ped, value);
}

fn restore(g: &Game<'_>) {
    RIDER.store(0, Release);
    BIKE.store(0, Relaxed);
    if let Some((handle, value)) = ORIGINAL.lock().take() {
        if let Some(ped) = g.ped_from_handle(handle) {
            let address = ped.entity().address();
            if mode(address) == Some(NEVER) { set_mode(address, value); }
        }
    }
}

fn update(g: &Game<'_>) -> Result<()> {
    let Ok(me) = g.player() else { return Ok(()); };
    let ped = me.entity().address();
    let rider = me.vehicle()?.filter(|v| {
        let address = v.entity().address();
        let model = unsafe { engine::rd::<usize>(address + 0x20) };
        readable(model + engine::VEHICLE_MODEL_TYPE, 1)
            && unsafe { engine::rd::<u8>(model + engine::VEHICLE_MODEL_TYPE) } == 7
    });
    let Some(bike) = rider else { restore(g); return Ok(()); };
    let handle = me.entity().handle()?;
    if ORIGINAL.lock().as_ref().is_some_and(|(old, _)| *old != handle) { restore(g); }
    if let Some(value) = mode(ped).filter(|v| *v <= 4) {
        let mut original = ORIGINAL.lock();
        if original.is_none() { *original = Some((handle, value)); }
        if value != NEVER { set_mode(ped, NEVER); }
        RIDER_ID.store(unsafe { engine::rd::<u32>(ped + 0x9c) }, Relaxed);
        BIKE.store(bike.entity().address(), Relaxed);
        RIDER.store(ped, Release);
    }
    Ok(())
}

pub fn enabled() -> bool { ENABLED.load(Relaxed) }

fn apply(g: &Game<'_>, on: bool) -> Result<()> {
    if enabled() == on { return Ok(()); }
    if on {
        if !supported() { return Err(Error::Unsupported("motorcycle protection on this game build")); }
        install_check()?;
    }
    ENABLED.store(on, Relaxed);
    let generation = GENERATION.fetch_add(1, Relaxed).wrapping_add(1);
    if !on { restore(g); return Ok(()); }
    let _ = update(g);
    g.every(0, move |g| {
        if !enabled() || GENERATION.load(Relaxed) != generation { return Ok(Flow::Stop); }
        let _ = update(g);
        Ok(Flow::Continue)
    });
    zrox::log!("Never Fall: ped knock-off mode 1, motorcycle model type 7");
    Ok(())
}

pub fn set(g: &Game<'_>, on: bool) -> Result<()> {
    apply(g, on)?;
    g.store().set(KEY, on)?;
    Ok(())
}

pub fn load(g: &Game<'_>) {
    if let Err(error) = apply(g, g.store().get_bool(KEY).unwrap_or(false)) {
        zrox::log!("Never Fall: {error}");
    }
}

pub fn unload(g: &Game<'_>) {
    let _ = apply(g, false);
    if let Some(bytes) = CHECK_PATCH.lock().take() {
        if let Err(error) = unsafe { hooks::swap_code_u64(link::game_addr(EJECTION_CHECK), bytes, u64::from_le_bytes(CHECK_HEAD)) } {
            zrox::log!("Never Fall: restoring original ejection check failed: {error}");
        }
    }
}
