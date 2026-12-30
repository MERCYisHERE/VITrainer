//! the Xbox title Native Car Trunk Wardrobe (`car_wardrobe.dll`, BBC Mods C-ABI SDK plugin).
//!
//! Stand behind your Personal Vehicle OR the last vehicle you drove to see a native 3D floating
//! `"Wardrobe"` button prompt (`INPUT_CONTEXT_X`, works on KB+M, Xbox, and DualSense). Pressing it
//! invokes the game's actual Safehouse Wardrobe controller (`08d17348:0x167c57` `IWardrobe::Open` on
//! `5b5eeffe`'s live `type=0x1bff` singleton) directly at the player's current position — opening
//! Rockstar's real Safehouse Wardrobe UI, camera, icons, color swatches, savegame persistence,
//! `Mandy and Vicki`, and `Body Studio` natively with zero custom UI reimplementation.

mod detour;
mod prompt;
mod rva;
mod sdk;
mod vehicle;
mod wardrobe;

use std::cell::Cell;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, AtomicUsize, Ordering};

use rva::{
    BASE, ENTRY_UNLOCK, RVA_NATIVES_LOCK, RVA_UNLOCK, base, init_log, log, now_ms, player_ped,
};

static ENABLED: AtomicBool = AtomicBool::new(false);
static INIT_STATE: AtomicU8 = AtomicU8::new(0);
static SETTINGS_WRITE: Mutex<()> = Mutex::new(());
const ENABLED_KEY: &str = "car_wardrobe.enabled";
static ORIG_UNLOCK: AtomicUsize = AtomicUsize::new(0);
static LAST_PUMP_MS: AtomicU64 = AtomicU64::new(0);
static COOLDOWN_UNTIL_MS: AtomicU64 = AtomicU64::new(0);
static WAS_WARDROBE_ACTIVE: AtomicBool = AtomicBool::new(false);

thread_local! {
    static IN_PUMP: Cell<bool> = const { Cell::new(false) };
    static IN_POST_UNLOCK: Cell<bool> = const { Cell::new(false) };
}

extern "C" fn get_enabled() -> bool {
    ENABLED.load(Ordering::Acquire)
}

extern "C" fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Release);
    log(&format!("setting: Car Trunk Wardrobe = {}", if on { "On" } else { "Off" }));
}

fn mods_ini() -> std::io::Result<PathBuf> {
    if let Some(path) = std::env::var_os("BBC_MODS_INI").filter(|p| !p.is_empty()) {
        return Ok(path.into());
    }
    let dir = rva::runner_dir().ok_or(std::io::ErrorKind::NotFound)?;
    let dir = dir.as_path();
    let root = if dir.file_name().is_some_and(|n| n.eq_ignore_ascii_case("bin")) {
        dir.parent().unwrap_or(dir)
    } else {
        dir
    };
    Ok(root.join("mods.ini"))
}

fn is_enabled_key(line: &str) -> bool {
    line.split_once('=').is_some_and(|(key, _)| key.trim_start_matches('\u{feff}').trim() == ENABLED_KEY)
}

fn update_enabled_setting(on: bool) -> std::io::Result<()> {
    let _lock = SETTINGS_WRITE.lock().map_err(|_| std::io::ErrorKind::Other)?;
    let path = mods_ini()?;
    let source = match std::fs::read_to_string(&path) {
        Ok(source) => source,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(err) => return Err(err),
    };
    let newline = if source.contains("\r\n") { "\r\n" } else { "\n" };
    let mut updated = String::new();
    if source.starts_with('\u{feff}') {
        updated.push('\u{feff}');
    }
    for line in source.trim_start_matches('\u{feff}').split_inclusive('\n') {
        if !is_enabled_key(line) {
            updated.push_str(line);
        }
    }
    if !updated.trim_start_matches('\u{feff}').is_empty() && !updated.ends_with('\n') {
        updated.push_str(newline);
    }
    updated.push_str(&format!("{ENABLED_KEY} = {}{newline}", u8::from(on)));
    let temporary = path.with_extension(format!("car-wardrobe-{}.tmp", std::process::id()));
    std::fs::write(&temporary, updated)?;
    if let Err(err) = std::fs::rename(&temporary, path) {
        let _ = std::fs::remove_file(temporary);
        return Err(err);
    }
    set_enabled(on);
    Ok(())
}

#[unsafe(no_mangle)]
pub extern "C" fn vi_car_wardrobe_status() -> i32 {
    if INIT_STATE.load(Ordering::Acquire) == 2 { i32::from(get_enabled()) } else { -1 }
}

#[unsafe(no_mangle)]
pub extern "C" fn vi_car_wardrobe_set_enabled(on: i32) -> i32 {
    if vi_car_wardrobe_status() < 0 {
        return 0;
    }
    match update_enabled_setting(on != 0) {
        Ok(()) => 1,
        Err(err) => {
            log(&format!("could not save Car Trunk Wardrobe: {err}"));
            0
        }
    }
}

/// Runs on the Xbox title's script thread while `RVA_NATIVES_LOCK` is held (before `orig_unlock`).
fn pump_script_thread_locked() {
    let now = now_ms();
    let prev = LAST_PUMP_MS.load(Ordering::Relaxed);
    if now.saturating_sub(prev) < 16 {
        return;
    }
    LAST_PUMP_MS.store(now, Ordering::Relaxed);

    let Some(ped) = player_ped() else {
        prompt::hide();
        return;
    };

    if !ENABLED.load(Ordering::Acquire) {
        prompt::hide();
        return;
    }

    wardrobe::cancel_if_player_left(ped);
    if wardrobe::is_session_active() {
        WAS_WARDROBE_ACTIVE.store(true, Ordering::Release);
        prompt::hide();
        return;
    }
    if WAS_WARDROBE_ACTIVE.swap(false, Ordering::AcqRel) {
        COOLDOWN_UNTIL_MS.store(now.saturating_add(800), Ordering::Release);
        prompt::hide();
        return;
    }

    if now < COOLDOWN_UNTIL_MS.load(Ordering::Acquire) {
        prompt::hide();
        return;
    }

    // Background pre-warm (`RequestAssets` + `type=0xd79` catalog loader) so opening at the car is instant.
    wardrobe::maybe_queue_prewarm_locked(ped);

    let nearby = vehicle::poll_nearby_car_trunk(ped);
    let pressed = prompt::update_and_poll(nearby.map(|t| t.prompt_pos));
    if let (Some(trunk), true) = (nearby, pressed) {
        prompt::hide();
        if wardrobe::queue_open_locked(ped) {
            log(&format!(
                "session: trunk prompt pressed behind vehicle {:#x} (personal={}, d_rear={:.2}m)",
                trunk.vehicle, trunk.is_personal, trunk.dist_rear
            ));
        } else {
            COOLDOWN_UNTIL_MS.store(now.saturating_add(1000), Ordering::Release);
        }
    }
}

/// Detour of `RVA_UNLOCK` (`0x04D9_DAB0`).
/// 1. Before releasing `RVA_NATIVES_LOCK`: updates the 3D trunk prompt and snapshots `OpenParams` on press.
/// 2. After releasing `RVA_NATIVES_LOCK`: when executing on `5b5eeffe`, invokes Rockstar's real
///    Safehouse Wardrobe controller (`08d17348:0x65ccb5` + `08d17348:0x167c57`) with the lock unlocked.
unsafe extern "win64" fn hook_unlock(lock_ptr: usize) {
    let b = base();
    let is_natives_lock = b != 0 && lock_ptr == b + RVA_NATIVES_LOCK;
    if is_natives_lock && !IN_PUMP.with(|c| c.get()) && !IN_POST_UNLOCK.with(|c| c.get()) {
        IN_PUMP.with(|c| c.set(true));
        pump_script_thread_locked();
        IN_PUMP.with(|c| c.set(false));
    }

    let orig = ORIG_UNLOCK.load(Ordering::Acquire);
    if orig != 0 {
        let f: unsafe extern "win64" fn(usize) = unsafe { core::mem::transmute(orig) };
        unsafe { f(lock_ptr) };
    }

    if is_natives_lock && !get_enabled() {
        wardrobe::cancel_pending_work();
    }
    if is_natives_lock && get_enabled() && wardrobe::has_pending_work() && !IN_POST_UNLOCK.with(|c| c.get()) {
        IN_POST_UNLOCK.with(|c| c.set(true));
        wardrobe::try_dispatch_post_unlock();
        IN_POST_UNLOCK.with(|c| c.set(false));
    }
}

/// BBC Mods universal plugin entry point (compatible with both VODKA and LARP).
#[unsafe(no_mangle)]
pub extern "C" fn bbc_mod_init(game_base: usize, tls_index: u32) -> i32 {
    // A native runner checks the game's code before it starts the game and gives up if it was
    // changed: there vitrainer-bbc.asi calls `vi_car_wardrobe_start` when the game starts.
    if rva::native_runner() {
        return 0;
    }
    vi_car_wardrobe_start(game_base, tls_index)
}

/// Starts the mod now.
#[unsafe(no_mangle)]
pub extern "C" fn vi_car_wardrobe_start(game_base: usize, tls_index: u32) -> i32 {
    if game_base == 0 {
        return -1;
    }
    if let Err(state) = INIT_STATE.compare_exchange(0, 1, Ordering::AcqRel, Ordering::Acquire) {
        return if state == 2 { 0 } else { -1 };
    }
    BASE.store(game_base, Ordering::Release);
    wardrobe::set_tls_index(tls_index);
    init_log();
    log(&format!(
        "car_wardrobe v1.0.0 initializing (base={game_base:#x}, tls={tls_index})"
    ));

    if let Some(saved) = mods_ini().ok().and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|text| text.lines().find(|line| is_enabled_key(line))
                  .and_then(|line| line.split_once('='))
                  .map(|(_, value)| matches!(value.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true")))
    {
        set_enabled(saved);
    }
    if sdk::init() {
        sdk::register_switch(
            "Car Trunk Wardrobe",
            ENABLED_KEY,
            "Car Trunk Wardrobe",
            "Show a native 3D Wardrobe prompt at the back of your Personal Vehicle or last-driven car to open the game's Safehouse Wardrobe.",
            get_enabled,
            set_enabled,
        );
        sdk::bbc_log("car_wardrobe: initialized native Car Trunk Wardrobe plugin");
        log("sdk: registered Pause Menu > Mod Settings switch");
    } else {
        log("sdk: bbc_mods.dll C-ABI not found (running standalone without Pause Menu switch)");
    }

    let target = game_base + RVA_UNLOCK;
    match unsafe { detour::detour_or_chain(target, ENTRY_UNLOCK, &[], hook_unlock as *const () as usize, &ORIG_UNLOCK) }
    {
        Ok(mode) => {
            INIT_STATE.store(2, Ordering::Release);
            log(&format!("hook OK: Unlock(RVA_NATIVES_LOCK) (+{RVA_UNLOCK:#x}) [{mode}]"));
            0
        }
        Err(e) => {
            INIT_STATE.store(3, Ordering::Release);
            log(&format!("hook FAILED: Unlock(RVA_NATIVES_LOCK) (+{RVA_UNLOCK:#x}): {e}"));
            -1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::rva::{Vec3, joaat32, unpack_world_pos};

    #[test]
    fn rage9_packed_world_pos_unpacks_sectors() {
        let sx: u16 = (-73i16) as u16;
        let sy: u16 = (-173i16) as u16;
        let packed_sector = (sx as u32) | ((sy as u32) << 16);
        let raw = [(-3.5f32).to_bits(), 3.25f32.to_bits(), 2.0f32.to_bits(), packed_sector];
        let pos = unpack_world_pos(raw);
        assert!((pos.x - (-73.0 * 32.0 - 3.5)).abs() < 1e-4);
        assert!((pos.y - (-173.0 * 32.0 + 3.25)).abs() < 1e-4);
        assert!((pos.z - 2.0).abs() < 1e-4);
        assert!(pos.is_finite());
    }

    #[test]
    fn joaat32_is_case_insensitive() {
        assert_eq!(joaat32("INPUT_CONTEXT_X"), joaat32("input_context_x"));
        assert_eq!(Vec3::new(3.0, 4.0, 0.0).dist_2d(Vec3::ZERO), 5.0);
    }
}
