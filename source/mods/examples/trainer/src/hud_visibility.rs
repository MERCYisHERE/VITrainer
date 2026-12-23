//! Temporarily hide the title's HUD through its own per-user UI preferences.
//! The field values were captured before/after changing Settings > UI on 1.0.2.1.

use alloc::vec::Vec;
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};
use zrox::__private::rt::{engine, link, sys};
use zrox::{Error, Flow, Game, Result};

#[derive(Clone, Copy)]
struct Field { offset: usize, off: u32, max: u32 }

const fn toggle(offset: usize) -> Field { Field { offset, off: 0, max: 1 } }
const fn choice(offset: usize, off: u32, max: u32) -> Field { Field { offset, off, max } }

// Choices use the title's stored enum values, rather than assuming Off is 0.
// The progress-notifications master at 0x37c also gates its individual feeds.
const FIELDS: &[Field] = &[
    toggle(0x318), toggle(0x319), toggle(0x31a), toggle(0x31b), toggle(0x31c),
    choice(0x330, 2, 2), choice(0x334, 2, 2), choice(0x340, 2, 2),
    choice(0x348, 1, 2), choice(0x360, 0, 2), choice(0x368, 0, 3),
    toggle(0x36c), toggle(0x36d), toggle(0x36e), toggle(0x36f), toggle(0x370),
    toggle(0x371), toggle(0x372), toggle(0x373), toggle(0x374), toggle(0x375),
    toggle(0x376), toggle(0x377), toggle(0x378), toggle(0x379), toggle(0x37a),
    toggle(0x37b), toggle(0x37c), toggle(0x385), choice(0x388, 3, 3),
    toggle(0x398), toggle(0x399), choice(0x3a0, 3, 3),
    toggle(0x3d8), toggle(0x3d9), toggle(0x3da), toggle(0x3f0), toggle(0x3f1),
    toggle(0x3f2), choice(0x3f4, 2, 2), toggle(0x3fc), toggle(0x3fd),
];

const RECOVERY_KEY: &str = "hud.restore.v1";
struct Snapshot { address: usize, values: Vec<u32> }
static SNAPSHOT: zrox::host::Mutex<Option<Snapshot>> = zrox::host::Mutex::new(None);
static GENERATION: AtomicU32 = AtomicU32::new(0);

fn readable(address: usize, size: usize) -> bool {
    address != 0 && sys::query(address).is_some_and(|r| r.readable() && address.checked_add(size).is_some_and(|end| end <= r.base + r.size))
}

fn pointer(address: usize) -> Result<usize> {
    if !readable(address, 8) { return Err(Error::Refused("the game UI profile is unavailable")); }
    let value = unsafe { engine::rd::<usize>(address) };
    if value == 0 { return Err(Error::Refused("the game UI profile is unavailable")); }
    Ok(value)
}

fn profile() -> Result<usize> {
    let getter = link::game_addr(0x0507_3a10);
    const ENTRY: [u8; 8] = [0x48, 0x8d, 0x81, 0x48, 0x08, 0x00, 0x00, 0xc3];
    if link::game_timestamp() != 0x6af7_83d4 || !readable(getter, 8)
        || unsafe { engine::rd::<[u8; 8]>(getter) } != ENTRY {
        return Err(Error::Unsupported("HUD preferences on this game build"));
    }
    // The game's own HUD preference getters resolve this manager and call
    // vtable+0x48, whose verified implementation returns object+0x848.
    let manager = pointer(link::game_addr(0x0aad_3ce0))?;
    let owner = pointer(manager + 8)?;
    if pointer(pointer(owner)? + 0x48)? != getter {
        return Err(Error::Refused("the game's settings provider changed"));
    }
    let address = owner + 0x848;
    let first = address + 0x318;
    if !sys::query(first).is_some_and(|r| r.readable() && r.writable() && address + 0x3fe <= r.base + r.size) {
        return Err(Error::Refused("the HUD preference block is unavailable"));
    }
    Ok(address)
}

fn read_value(address: usize, field: Field) -> u32 {
    unsafe {
        if field.max == 1 { engine::rd::<u8>(address + field.offset) as u32 }
        else { engine::rd::<u32>(address + field.offset) }
    }
}

fn write_value(address: usize, field: Field, value: u32) {
    unsafe {
        if field.max == 1 { core::ptr::write_volatile((address + field.offset) as *mut u8, value as u8); }
        else { core::ptr::write_volatile((address + field.offset) as *mut u32, value); }
    }
}

fn values(address: usize) -> Result<Vec<u32>> {
    let current: Vec<_> = FIELDS.iter().map(|&field| read_value(address, field)).collect();
    if current.iter().zip(FIELDS).any(|(&value, field)| value > field.max) {
        return Err(Error::Refused("a UI preference has an unsupported value"));
    }
    Ok(current)
}

fn restore(address: usize, original: &[u32], recovery: bool) {
    for (&field, &value) in FIELDS.iter().zip(original) {
        if !recovery || read_value(address, field) == field.off {
            write_value(address, field, value);
        }
    }
}

pub fn hidden() -> bool { SNAPSHOT.lock().is_some() }

/// Restore a pending temporary HUD override after an unexpected game exit.
pub fn recover(g: &Game<'_>) -> Result<()> {
    let Some(saved) = g.store().get(RECOVERY_KEY) else { return Ok(()) };
    let original: Vec<u32> = saved.split(',').filter_map(|part| part.parse().ok()).collect();
    if original.len() != FIELDS.len() || original.iter().zip(FIELDS).any(|(&value, field)| value > field.max) {
        return Err(Error::Refused("the saved HUD restoration snapshot is invalid"));
    }
    let address = profile()?;
    let _ = values(address)?;
    restore(address, &original, true);
    g.store().remove(RECOVERY_KEY);
    g.store().save()?;
    Ok(())
}

pub fn set_hidden(g: &Game<'_>, on: bool) -> Result<()> {
    if on == hidden() { return Ok(()); }
    let address = profile()?;
    if !on {
        let mut state = SNAPSHOT.lock();
        let snapshot = state.as_ref().ok_or(Error::Refused("HUD restoration state is unavailable"))?;
        let _ = values(address)?;
        restore(address, &snapshot.values, snapshot.address != address);
        *state = None;
        GENERATION.fetch_add(1, Relaxed);
        g.store().remove(RECOVERY_KEY);
        return g.store().save();
    }
    let original = values(address)?;
    let recovery = original.iter().map(|v| alloc::format!("{v}")).collect::<Vec<_>>().join(",");
    g.store().set(RECOVERY_KEY, recovery)?;
    g.store().save()?;
    for &field in FIELDS { write_value(address, field, field.off); }
    *SNAPSHOT.lock() = Some(Snapshot { address, values: original });
    let generation = GENERATION.fetch_add(1, Relaxed).wrapping_add(1);
    g.every(500, move |g| {
        if GENERATION.load(Relaxed) != generation { return Ok(Flow::Stop); }
        let Ok(address) = profile() else { return Ok(Flow::Continue) };
        if !SNAPSHOT.lock().as_ref().is_some_and(|s| s.address == address) {
            let _ = set_hidden(g, false);
            return Ok(Flow::Stop);
        }
        if values(address).is_ok() {
            for &field in FIELDS {
                if read_value(address, field) != field.off { write_value(address, field, field.off); }
            }
        }
        Ok(Flow::Continue)
    });
    Ok(())
}
