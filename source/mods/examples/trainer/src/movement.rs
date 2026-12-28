//! Player > Fast Run and No Ragdoll. What they do to the game is in `zrox_rt::fast_run` and
//! `zrox_rt::no_ragdoll`.

use core::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use zrox::__private::rt::{command::Args, fast_run, no_ragdoll};
use zrox::{Error, Flow, Game, Result};

/// How many times as fast running and sprinting are. Walking is the game's own.
const RUN: f32 = 2.0;
/// How long the change takes, so nobody is jerked into it or out of it.
const RAMP_UP_MS: f32 = 250.0;
const RAMP_DOWN_MS: f32 = 120.0;
/// Going up or down faster than this (m/s) is a jump or a fall.
const AIRBORNE: f32 = 2.2;
/// Faster than this over the ground (m/s) is running, where the game can't be asked.
const RUNNING: f32 = 2.8;
const REPORT_MS: u64 = 30_000;

static RUN_ON: AtomicBool = AtomicBool::new(false);
static RUN_TASK: AtomicU32 = AtomicU32::new(0);
static RAGDOLL_TASK: AtomicU32 = AtomicU32::new(0);

/// Asks the game something about the player, whichever of its two groups the question is in.
fn ask(g: &Game<'_>, names: &[&'static str]) -> Option<bool> {
    let name = names.iter().find(|name| zrox::core_plugin::native_hash(name).is_some())?;
    let mut args = Args::new();
    args.handle(g.player().ok()?.handle().ok()?);
    zrox::core_plugin::call_native(name, &args).map(|r| r.bool())
}

/// The factor `ms` after it was `now`, on its way to `RUN` or back to 1.
fn ramp(now: f32, running: bool, ms: f32) -> f32 {
    if running {
        (now + (RUN - 1.0) * ms / RAMP_UP_MS).min(RUN)
    } else {
        (now - (RUN - 1.0) * ms / RAMP_DOWN_MS).max(1.0)
    }
}

/// Whether the player is on foot and on the ground.
fn on_ground(g: &Game<'_>) -> bool {
    let Ok(me) = g.player() else { return false };
    me.is_alive()
        && matches!(me.vehicle(), Ok(None))
        && me.velocity().is_ok_and(|v| v.z.abs() < AIRBORNE)
        && ask(g, &["PED::IS_PED_FALLING", "TASK::IS_PED_FALLING"]) != Some(true)
        && ask(g, &["PED::IS_PED_SWIMMING", "TASK::IS_PED_SWIMMING"]) != Some(true)
}

fn running(g: &Game<'_>) -> bool {
    let run = ask(g, &["TASK::IS_PED_RUNNING", "PED::IS_PED_RUNNING"]);
    let sprint = ask(g, &["TASK::IS_PED_SPRINTING", "PED::IS_PED_SPRINTING"]);
    if run.is_none() && sprint.is_none() {
        // The body's own speed, which stays the game's while its steps are longer.
        return g.player().and_then(|me| me.velocity()).is_ok_and(|v| v.x * v.x + v.y * v.y > RUNNING * RUNNING);
    }
    run == Some(true) || sprint == Some(true)
}

pub fn fast_run() -> bool { RUN_ON.load(Relaxed) }

pub fn set_fast_run(g: &Game<'_>, on: bool) -> Result<()> {
    if on {
        fast_run::install().map_err(|error| {
            zrox::log!("Fast run: {error}");
            Error::Unsupported("fast run on this game build")
        })?;
    }
    if RUN_ON.swap(on, Relaxed) == on { return Ok(()); }
    let task = RUN_TASK.fetch_add(1, Relaxed).wrapping_add(1);
    zrox::log!("Fast run: {}", if on { "on" } else { "off" });
    if !on {
        fast_run::clear();
        return Ok(());
    }
    let (mut factor, mut last, mut told) = (1.0f32, g.now_ms(), false);
    g.every(0, move |g| {
        if !fast_run() || RUN_TASK.load(Relaxed) != task { return Ok(Flow::Stop); }
        let now = g.now_ms();
        let ms = now.saturating_sub(last).min(100) as f32;
        last = now;
        if on_ground(g) {
            factor = ramp(factor, running(g), ms);
        } else {
            factor = 1.0;
        }
        if factor > 1.01 {
            let works = fast_run::set(factor);
            if factor >= RUN && !told {
                told = true;
                zrox::log!("Fast run: running at {RUN} times the speed (body found: {works})");
            }
        } else {
            fast_run::clear();
        }
        Ok(Flow::Continue)
    });
    Ok(())
}

pub fn no_ragdoll() -> bool { no_ragdoll::enabled() }

pub fn set_no_ragdoll(g: &Game<'_>, on: bool) -> Result<()> {
    if no_ragdoll() == on { return Ok(()); }
    no_ragdoll::set(on).map_err(|error| {
        zrox::log!("No ragdoll: {error}");
        Error::Unsupported("no ragdoll on this game build")
    })?;
    let task = RAGDOLL_TASK.fetch_add(1, Relaxed).wrapping_add(1);
    zrox::log!("No ragdoll: {}", if on { "on" } else { "off" });
    if on {
        no_ragdoll::take_refused();
        g.every(REPORT_MS, move |_| {
            if !no_ragdoll() || RAGDOLL_TASK.load(Relaxed) != task { return Ok(Flow::Stop); }
            let refused = no_ragdoll::take_refused();
            if refused > 0 { zrox::log!("No ragdoll: kept you up ({refused} times asked in 30 s)"); }
            Ok(Flow::Continue)
        });
    }
    Ok(())
}

pub fn unload() {
    RUN_ON.store(false, Relaxed);
    RUN_TASK.fetch_add(1, Relaxed);
    RAGDOLL_TASK.fetch_add(1, Relaxed);
    zrox::__private::rt::weather_hold::uninstall();
    fast_run::uninstall();
    no_ragdoll::uninstall();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walking_stays_and_running_doubles() {
        assert_eq!(ramp(1.0, false, 16.0), 1.0);
        let mut factor = 1.0;
        for _ in 0..16 { factor = ramp(factor, true, 16.0); }
        assert_eq!(factor, RUN);
        for _ in 0..8 { factor = ramp(factor, false, 16.0); }
        assert_eq!(factor, 1.0);
    }
}
