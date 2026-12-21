use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use zrox::__private::rt::{command::Args, win32};
use zrox::{Error, Game, Model, Ped, Result, ScriptHandle};

struct Baseline {
    handle: ScriptHandle,
    model: Model,
    scale: f32,
    centimeters: f32,
    edited: bool,
}

static ORIGINAL: zrox::host::Mutex<Option<Baseline>> = zrox::host::Mutex::new(None);

fn scale(ped: &Ped<'_>, wanted: f32) -> Result<f32> {
    type Scale = unsafe extern "C" fn(usize, f32, *mut f32) -> i32;
    static EXPORT: AtomicUsize = AtomicUsize::new(0);
    let mut address = EXPORT.load(Relaxed);
    if address == 0 {
        address = unsafe { win32::resolve_proc("vise_core.dll", "vitrainer_core_ped_height_scale") }
            .ok_or(Error::Refused("height control is unavailable in this loader"))? as usize;
        EXPORT.store(address, Relaxed);
    }
    let apply: Scale = unsafe { core::mem::transmute(address) };
    let mut current = 0.0;
    if unsafe { apply(ped.address(), wanted, &mut current) } == 1 {
        Ok(current)
    } else {
        Err(Error::Refused("this character's height cannot be edited"))
    }
}

fn restore(g: &Game<'_>, baseline: Baseline) {
    if baseline.edited {
        if let Some(ped) = g.ped_from_handle(baseline.handle).filter(|ped| ped.model().ok() == Some(baseline.model)) {
            let _ = scale(&ped, baseline.scale);
        }
    }
}

pub fn apply(g: &Game<'_>, centimeters: f32) -> Result<()> {
    let mut original = ORIGINAL.lock();
    if centimeters == 0.0 {
        if let Some(baseline) = original.take() {
            restore(g, baseline);
        }
        return Ok(());
    }
    let player = g.player()?;
    let handle = player.handle()?;
    let model = player.model()?;
    if original.as_ref().is_some_and(|state| state.handle != handle || state.model != model) {
        if let Some(baseline) = original.take() {
            restore(g, baseline);
        }
    }
    if original.is_none() {
        *original = Some(measure(&player, handle, model)?);
    }
    let state = original.as_mut().unwrap();
    let desired = state.scale * centimeters / state.centimeters;
    if !(0.71..=1.29).contains(&desired) {
        return Err(Error::Refused("that height is outside this character's supported range"));
    }
    if !g.cutscene_active() {
        scale(&player, desired)?;
        state.edited = true;
    }
    Ok(())
}

fn measure(ped: &Ped<'_>, handle: ScriptHandle, model: Model) -> Result<Baseline> {
    let mut args = Args::new();
    args.handle(handle);
    let height = zrox::core_plugin::call_native_hash(0x8DEE_048B_E2B6_E330, &args)
        .map(|r| r.f32()).ok_or(Error::Refused("the game couldn't read this character's height"))?;
    let centimeters = if height < 5.0 { height * 100.0 } else { height };
    if !ped.is_human()? || !(100.0..=260.0).contains(&centimeters) {
        return Err(Error::Refused("height is unavailable for this character model"));
    }
    Ok(Baseline { handle, model, scale: scale(ped, 0.0)?, centimeters, edited: false })
}

/// Range supported by the visual-scale backend on the current model.
pub fn range(g: &Game<'_>) -> Result<(u32, u32, u32)> {
    let player = g.player()?;
    let handle = player.handle()?;
    let model = player.model()?;
    let original = ORIGINAL.lock();
    let measured;
    let baseline = if let Some(state) = original.as_ref().filter(|b| b.handle == handle && b.model == model) {
        state
    } else {
        measured = measure(&player, handle, model)?;
        &measured
    };
    let unit = baseline.centimeters / baseline.scale;
    Ok((libm::ceilf(0.71 * unit) as u32, libm::floorf(1.29 * unit) as u32, libm::roundf(baseline.centimeters) as u32))
}
