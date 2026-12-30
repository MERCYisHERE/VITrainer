//! Mods > Legal Open Carry: people and police don't mind a gun that is only carried.
//! What it does to the game is in `zrox_rt::open_carry`.

use core::sync::atomic::{AtomicU32, Ordering::Relaxed};
use zrox::__private::rt::open_carry as hooks;
use zrox::{Error, Flow, Game, Result};

const KEY: &str = "mods.legal_open_carry";
const EVERY_MS: u64 = 100;
const REPORT_TICKS: u32 = 300;

static GENERATION: AtomicU32 = AtomicU32::new(0);

pub fn enabled() -> bool { hooks::enabled() }

fn update(g: &Game<'_>) {
    // Wanted: people and police see the gun as they always do.
    hooks::set_wanted(g.player().and_then(|me| me.wanted_level()).is_ok_and(|level| level > 0));
}

fn apply(g: &Game<'_>, on: bool) -> Result<()> {
    if enabled() == on { return Ok(()); }
    if on { update(g); }
    hooks::set(on).map_err(|error| {
        zrox::log!("Legal open carry: {error}");
        Error::Unsupported("open carry on this game build")
    })?;
    let generation = GENERATION.fetch_add(1, Relaxed).wrapping_add(1);
    zrox::log!("Legal open carry: {}", if on { "on" } else { "off" });
    if !on { return Ok(()); }
    let (mut ticks, mut known) = (0, hooks::noticed());
    hooks::take_quiet();
    g.every(EVERY_MS, move |g| {
        if !enabled() || GENERATION.load(Relaxed) != generation { return Ok(Flow::Stop); }
        update(g);
        ticks += 1;
        if ticks % REPORT_TICKS == 0 {
            let [seen, drawn, holstered] = hooks::take_quiet();
            if seen + drawn + holstered > 0 {
                zrox::log!("Legal open carry: nobody minded the gun (seen {seen}, drawn {drawn}, put away {holstered} times in 30 s)");
            }
            let now = hooks::noticed();
            for (i, (now, known)) in now.iter().zip(&known).enumerate() {
                for bit in (0..64).filter(|bit| (now & !known) >> bit & 1 == 1) {
                    zrox::log!("Legal open carry: people took notice of something else, event {}", i * 64 + bit);
                }
            }
            known = now;
        }
        Ok(Flow::Continue)
    });
    Ok(())
}

pub fn set(g: &Game<'_>, on: bool) -> Result<()> {
    apply(g, on)?;
    g.store().set(KEY, on)?;
    Ok(())
}

pub fn load(g: &Game<'_>) {
    if !crate::integrated_mods::chosen(crate::integrated_mods::LEGAL_OPEN_CARRY) { return; }
    if let Err(error) = apply(g, g.store().get_bool(KEY).unwrap_or(false)) { zrox::log!("Legal open carry: {error}"); }
}

pub fn unload() {
    GENERATION.fetch_add(1, Relaxed);
    hooks::uninstall();
}
