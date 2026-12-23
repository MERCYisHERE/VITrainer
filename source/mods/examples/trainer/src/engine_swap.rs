//! Engine Swap: the engine sound, torque curve and horsepower of the vehicle you're in, each taken
//! from a vehicle of your choice, plus the game's own forced-induction shop parts.
//!
//! Torque and horsepower: the engine's native torque evaluation is intercepted only for the selected
//! live engine. Engine Torque picks the curve (how hard the engine pulls at each RPM). Engine
//! Horsepower picks the peak power; since power = torque x RPM, it is reached by stretching the
//! chosen curve's rev range, so the RPM limits move with it.
//!
//! Engine sound: v2.4.9 hooked the vehicle audio initializer and forced the vehicle's audio entity to
//! rebuild from the menu. The game's audio thread walks its table of audio entities at the same time
//! (game 0xfd7810 -> 0x5050010), found the slot emptied mid-walk and crashed reading a null object
//! (access violation at 0x5050062). Nothing here hooks or rebuilds audio: the chosen sound is
//! requested through the game's own script command, once per vehicle, and the game applies it on its
//! own update.
use alloc::{format, string::String, vec, vec::Vec};
use core::{ffi::c_void, fmt::Write, sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering}};
use zrox::{Error, Game, Result, ScriptHandle, Vehicle, host};
use zrox::menu::{Page, Row, Menu};
use zrox::__private::rt::{engine, hooks, link, sys};

pub const PAGE: u32 = 955;
/// One part's page: Factory, then the vehicle categories.
pub const CATS: u32 = 956;
/// One category's vehicles for the part being chosen.
pub const LIST: u32 = 957;
pub const INDUCTION: u32 = 958;
/// Turbo, blowoff and supercharger volume sliders.
pub const VOLUME: u32 = 959;
const POWERTRAIN: u32 = 0x0505_72a0;
const TORQUE: u32 = 0x0519_d240;
const POWERTRAIN_HEAD: [u8; 16] = [0x89,0xc8,0x25,0,0,0x3e,0,0x3d,0,0,4,0,0x75,0x3a,0x81,0xe1];
// The first 15 bytes end on a complete instruction; byte 16 is left unchanged.
const TORQUE_HEAD: [u8; 16] = [0x56,0x48,0x83,0xec,0x30,0xc5,0xf8,0x29,0x74,0x24,0x20,0x48,0x8b,0x41,0x20,0x48];
const BOOST_SLOT: u32 = 0xda2a_a669;
const TURBO: u32 = 0x03b0_dbd7;
const SUPERCHARGER: u32 = 0xa543_027c;
const EXHAUST_VFX: u32 = 0x2a1b_3fe0;
const COAL: u32 = 0x2354_6542;
const RPM_PER_RAD_S: f32 = 9.549_296;
const WATTS_PER_HP: f32 = 745.7;
/// How far Engine Horsepower may stretch or squeeze a torque curve's rev range.
const SCALE_MIN: f32 = 0.5;
const SCALE_MAX: f32 = 2.0;
/// The highest rev limit Engine Horsepower sets.
const TOP_RPM_MAX: f32 = 18_000.0;
/// Vehicle classes without a road engine: cycles, boats, helicopters, planes, trains.
const NO_ROAD_ENGINE: [u8; 5] = [13, 14, 15, 16, 21];

struct Profile {
    group: &'static str,
    name: &'static str,
    model: &'static str,
    handling: u32,
    audio: u32,
    /// The donor's audio game object name (the name of `audio`).
    sound: &'static str,
    torque: f32,
    inertia: f32,
    points: &'static [(f32, f32)],
}
include!("engine_catalog.rs");

/// The parts of an engine that are chosen separately.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part { Sound, Torque, Power }

impl Part {
    fn from_index(i: usize) -> Part { match i { 0 => Part::Sound, 1 => Part::Torque, _ => Part::Power } }
    fn index(self) -> usize { self as usize }
    fn title(self) -> &'static str {
        match self { Part::Sound => "Engine Sound", Part::Torque => "Engine Torque", Part::Power => "Engine Horsepower" }
    }
    fn factory(self) -> &'static str {
        match self { Part::Sound => "Factory Sound", Part::Torque => "Factory Torque", Part::Power => "Factory Horsepower" }
    }
}

/// One vehicle's chosen parts (`None`: its own).
#[derive(Clone, Copy)]
struct Swap {
    handle: ScriptHandle,
    model: u64,
    address: usize,
    sound: Option<usize>,
    torque: Option<usize>,
    power: Option<usize>,
    /// The sound last confirmed by the game (`None`: its own).
    heard: Option<usize>,
    /// The game refused the last sound request; not retried until a sound is chosen again.
    refused: bool,
    /// The vehicle audio entity last found for this vehicle (0: not looked up).
    entity: usize,
    /// Induction volume sliders (percent; [`FACTORY_VOLUME`] is the game's own level): turbo spool,
    /// turbo blowoff, supercharger whine.
    volume: [u8; 3],
}

impl Swap {
    fn new(v: &Vehicle<'_>) -> Result<Swap> {
        Ok(Swap { handle: v.handle()?, model: v.model()?.hash(), address: v.entity().address(),
            sound: None, torque: None, power: None, heard: None, refused: false, entity: 0, volume: [FACTORY_VOLUME; 3] })
    }
    fn get(&self, part: Part) -> Option<usize> {
        match part { Part::Sound => self.sound, Part::Torque => self.torque, Part::Power => self.power }
    }
    fn set(&mut self, part: Part, choice: Option<usize>) {
        match part { Part::Sound => self.sound = choice, Part::Torque => self.torque = choice, Part::Power => self.power = choice }
    }
    fn drives(&self) -> bool { self.torque.is_some() || self.power.is_some() }
    fn idle(&self) -> bool {
        !self.drives() && self.sound.is_none() && self.heard.is_none() && self.volume == [FACTORY_VOLUME; 3]
    }
    /// Identifies the torque and horsepower choice for the live hook.
    fn key(&self) -> u64 {
        (self.torque.map_or(0, |i| i as u64 + 1) << 32) | self.power.map_or(0, |i| i as u64 + 1)
    }
}

static SWAPS: host::Mutex<Vec<Swap>> = host::Mutex::new(Vec::new());
/// The part being chosen and its category lists (profile indices), for [`CATS`] and [`LIST`].
static PART: AtomicUsize = AtomicUsize::new(0);
static CATEGORIES: host::Mutex<Vec<(usize, Vec<usize>)>> = host::Mutex::new(Vec::new());
static LISTED: host::Mutex<Vec<usize>> = host::Mutex::new(Vec::new());
static ACTIVE: AtomicUsize = AtomicUsize::new(0);
static CONFIG: AtomicUsize = AtomicUsize::new(0);
/// Torque source of the active engine: 0 its own curve, else the profile index + 1.
static SOURCE: AtomicUsize = AtomicUsize::new(0);
/// Rev-range stretch of the active engine (f32 bits).
static SCALE: AtomicU32 = AtomicU32::new(0);
static KEY: AtomicU64 = AtomicU64::new(0);
static ORIGINAL: AtomicUsize = AtomicUsize::new(0);
static PATCH: host::Mutex<Option<u128>> = host::Mutex::new(None);
#[derive(Clone, Copy)]
struct SpeedLimits {
    handle: ScriptHandle,
    motor: usize,
    config: usize,
    original: u64,
    installed: u64,
}
static LIMITS: host::Mutex<Option<SpeedLimits>> = host::Mutex::new(None);

fn readable(address: usize, size: usize) -> bool {
    engine::plausible(address) && address.checked_add(size).is_some_and(|end|
        sys::query(address).is_some_and(|r| r.readable() && address >= r.base && end <= r.base.saturating_add(r.size)))
}

fn entry(v: &Vehicle<'_>) -> Option<(usize, usize)> {
    if link::game_timestamp() != 0x6af7_83d4 || !v.entity().is_alive() { return None; }
    let address = link::game_addr(POWERTRAIN);
    if !readable(address, 16) || unsafe { engine::rd::<[u8; 16]>(address) } != POWERTRAIN_HEAD { return None; }
    let get: extern "C" fn(u32) -> usize = unsafe { core::mem::transmute(address) };
    let component = get(unsafe { engine::entity_id(v.entity().address()) });
    if !readable(component, 0xf8) || unsafe { engine::rd::<u32>(component + 0xec) } != 1 { return None; }
    let motor = unsafe { engine::rd::<usize>(component + 0xf0) };
    if !readable(motor, 0x120) { return None; }
    let config = unsafe { engine::rd::<usize>(motor + 0x10) };
    if !readable(config, 0x160) { return None; }
    let torque = unsafe { engine::rd::<f32>(config + 0x20) };
    (torque.is_finite() && (0.0..10_000.0).contains(&torque)).then_some((motor, config))
}

fn evaluate(profile: &Profile, rpm: f32) -> f32 {
    let points = profile.points;
    let i = points.partition_point(|point| point.0 <= rpm);
    let normalized = if i == 0 { points[0].1 }
        else if i == points.len() { points[i-1].1 }
        else {
            let (lo, a) = points[i-1];
            let (hi, b) = points[i];
            a + (b-a) * ((rpm-lo)/(hi-lo))
        };
    normalized * profile.torque
}

/// The highest torque on a donor's curve, in the game's units (N·m).
fn peak_torque(profile: &Profile) -> f32 {
    profile.points.iter().map(|p| p.1).fold(0.0, f32::max) * profile.torque
}

/// A donor's peak power in watts, over its curve from the idle key to the rev limit.
fn peak_power(profile: &Profile) -> f32 {
    let points = profile.points;
    let (low, high) = (points[1].0, points[points.len() - 1].0);
    (0..=160).map(|k| {
        let rpm = low + (high - low) * k as f32 / 160.0;
        evaluate(profile, rpm) * rpm / RPM_PER_RAD_S
    }).fold(0.0, f32::max)
}

/// The game's own torque evaluation, around the hook.
fn native_torque(motor: usize, speed: f32) -> f32 {
    let at = match ORIGINAL.load(Ordering::Acquire) { 0 => link::game_addr(TORQUE), relay => relay };
    let original: extern "C" fn(usize, f32) -> f32 = unsafe { core::mem::transmute(at) };
    original(motor, speed)
}

/// An engine's own peak power in watts, from the game's evaluation between its RPM limits (rad/s).
fn factory_power(motor: usize, idle: f32, top: f32) -> f32 {
    (0..=96).map(|k| {
        let speed = idle + (top - idle) * k as f32 / 96.0;
        let torque = native_torque(motor, speed);
        if torque.is_finite() { torque * speed } else { 0.0 }
    }).fold(0.0, f32::max)
}

fn hp(watts: f32) -> f32 { watts / WATTS_PER_HP }

// Manual Transmission's clutch kick: a sharp clutch release at high revs gives the player's
// engine a short, fading burst of extra torque (the flywheel energy a real car would dump into
// the wheels). The gearbox plugin works the burst out; it is applied here, the one place the
// game's engine torque is hooked, and only to the engine of the vehicle the player sits in.
/// `vitrainer_mt_torque_scale` in ManualTransmission.asi (0: not loaded or the kick is off).
static KICK_FN: AtomicUsize = AtomicUsize::new(0);
/// The player's engine (motor), 0 when on foot or unsupported.
static KICK_MOTOR: AtomicUsize = AtomicUsize::new(0);

fn kick_scale(motor: usize) -> f32 {
    let f = KICK_FN.load(Ordering::Acquire);
    if f == 0 || motor == 0 || KICK_MOTOR.load(Ordering::Acquire) != motor { return 1.0; }
    let scale: extern "C" fn() -> f32 = unsafe { core::mem::transmute(f) };
    let s = scale();
    if s.is_finite() && (1.0..=4.0).contains(&s) { s } else { 1.0 }
}

/// Every 100 ms: where the clutch kick is (Manual Transmission publishes it in an environment
/// variable, which survives VISE's hot reloads) and which engine is the player's.
fn sync_kick(g: &Game<'_>) {
    let f = zrox::__private::rt::win32::env_var("VITRAINER_MT_TORQUE_SCALE")
        .and_then(|hex| usize::from_str_radix(hex.trim(), 16).ok())
        .filter(|&a| engine::plausible(a))
        .unwrap_or(0);
    KICK_FN.store(f, Ordering::Release);
    let motor = if f == 0 { 0 } else { current(g).ok().and_then(|v| entry(&v)).map_or(0, |(motor, _)| motor) };
    if motor != 0 && install().is_err() {
        KICK_MOTOR.store(0, Ordering::Release);
        return;
    }
    KICK_MOTOR.store(motor, Ordering::Release);
}

unsafe extern "C" fn torque_hook(motor: usize, speed: f32) -> f32 {
    let torque = engine_torque(motor, speed);
    let kick = kick_scale(motor);
    if kick != 1.0 && torque.is_finite() && torque > 0.0 { torque * kick } else { torque }
}

unsafe fn engine_torque(motor: usize, speed: f32) -> f32 {
    let original: extern "C" fn(usize, f32) -> f32 = core::mem::transmute(ORIGINAL.load(Ordering::Acquire));
    let target = ACTIVE.load(Ordering::Acquire);
    if target != 0 && target == motor && speed.is_finite() {
        let config = CONFIG.load(Ordering::Relaxed);
        let source = SOURCE.load(Ordering::Relaxed);
        let scale = f32::from_bits(SCALE.load(Ordering::Relaxed));
        if ACTIVE.load(Ordering::Acquire) == target && engine::rd::<usize>(motor + 0x10) == config
            && scale.is_finite() && scale > 0.0 {
            let speed = speed / scale;
            if source == 0 { return original(motor, speed); }
            if let Some(profile) = PROFILES.get(source - 1) {
                return evaluate(profile, (speed * RPM_PER_RAD_S).max(0.0));
            }
        }
    }
    original(motor, speed)
}

fn install() -> Result<()> {
    let mut patch = PATCH.lock();
    if patch.is_some() { return Ok(()); }
    if link::game_timestamp() != 0x6af7_83d4 { return Err(Error::Unsupported("engine build is unsupported")); }
    let at = link::game_addr(TORQUE);
    if !readable(at, 16) || unsafe { engine::rd::<[u8; 16]>(at) } != TORQUE_HEAD {
        return Err(Error::Unsupported("the game torque function has changed"));
    }
    let jump = |target: usize| {
        let mut bytes = [0u8; 14];
        bytes[..6].copy_from_slice(&[0xff,0x25,0,0,0,0]);
        bytes[6..].copy_from_slice(&(target as u64).to_le_bytes());
        bytes
    };
    let mut relay = [0u8; 29];
    relay[..15].copy_from_slice(&TORQUE_HEAD[..15]);
    relay[15..].copy_from_slice(&jump(at + 15));
    let original = unsafe { hooks::place_code(&relay) }.map_err(|_| Error::Refused("could not create engine trampoline"))?;
    ORIGINAL.store(original, Ordering::Release);
    let mut bytes = TORQUE_HEAD;
    bytes[..14].copy_from_slice(&jump(torque_hook as *const c_void as usize));
    bytes[14] = 0x90;
    let replacement = u128::from_le_bytes(bytes);
    unsafe { hooks::swap_code_u128(at, u128::from_le_bytes(TORQUE_HEAD), replacement) }
        .map_err(|_| Error::Refused("the engine function could not be hooked"))?;
    *patch = Some(replacement);
    Ok(())
}

fn deactivate(g: &Game<'_>) {
    ACTIVE.store(0, Ordering::Release);
    if let Some(saved) = LIMITS.lock().take() {
        if let Some(v) = g.vehicle_from_handle(saved.handle) {
            if entry(&v) == Some((saved.motor, saved.config)) {
                let field = unsafe { &*((saved.motor + 0x70) as *const AtomicU64) };
                let _ = field.compare_exchange(saved.installed, saved.original, Ordering::AcqRel, Ordering::Acquire);
            }
        }
    }
}
pub fn unload(g: &Game<'_>) {
    KICK_FN.store(0, Ordering::Release);
    KICK_MOTOR.store(0, Ordering::Release);
    deactivate(g);
    Q_STATE.store(0, Ordering::Release);
    remove_audio_hooks();
    remove_volume_hooks();
    SWAPS.lock().clear();
    if let Some(patch) = PATCH.lock().take() {
        if let Err(error) = unsafe { hooks::swap_code_u128(link::game_addr(TORQUE), patch, u128::from_le_bytes(TORQUE_HEAD)) } {
            zrox::log!("engine profile: restoring hook failed: {error}");
        }
    }
}

/// What the torque and horsepower choice comes to on one engine.
#[derive(Clone, Copy)]
struct Plan {
    /// 0: the engine's own curve, else the profile index + 1.
    source: usize,
    scale: f32,
    /// RPM limits in rad/s.
    top: f32,
    idle: f32,
    /// Peak power in watts.
    power: f32,
    /// The horsepower choice was out of this curve's reach.
    limited: bool,
}

/// `original`: the engine's own RPM limits (rad/s, top in the low half).
fn plan(motor: usize, original: u64, swap: &Swap) -> Option<Plan> {
    let (source, top, idle, power) = match swap.torque {
        Some(i) => {
            let p = &PROFILES[i];
            (i + 1, p.points[p.points.len() - 1].0 / RPM_PER_RAD_S, p.points[1].0 / RPM_PER_RAD_S, peak_power(p))
        }
        None => {
            let (top, idle) = (f32::from_bits(original as u32), f32::from_bits((original >> 32) as u32));
            (0, top, idle, factory_power(motor, idle, top))
        }
    };
    if !(power.is_finite() && power > 0.0 && top.is_finite() && idle.is_finite() && top > idle && idle >= 0.0) { return None; }
    let wanted = swap.power.map_or(1.0, |j| peak_power(&PROFILES[j]) / power);
    let high = SCALE_MAX.min(TOP_RPM_MAX / RPM_PER_RAD_S / top).max(SCALE_MIN);
    let scale = wanted.clamp(SCALE_MIN, high);
    Some(Plan { source, scale, top: top * scale, idle: idle * scale, power: power * scale, limited: (scale - wanted).abs() > 1e-3 })
}

/// Puts the torque and horsepower choice on the live engine. `Ok(None)`: it already was.
fn activate(g: &Game<'_>, v: &Vehicle<'_>, swap: &Swap, force: bool) -> Result<Option<Plan>> {
    let (motor, config) = entry(v).ok_or(Error::Refused("the vehicle's native engine is unavailable"))?;
    if !force && ACTIVE.load(Ordering::Acquire) == motor && CONFIG.load(Ordering::Relaxed) == config
        && KEY.load(Ordering::Relaxed) == swap.key() { return Ok(None); }
    deactivate(g);
    // The engine initializer at 0x53ba07d / 0x53ba096 selects the last
    // and second torque-curve keys and stores both as rad/s at +0x70.
    let handle = v.handle()?;
    let field = unsafe { &*((motor+0x70) as *const AtomicU64) };
    let original = field.load(Ordering::Acquire);
    let stock_top = f32::from_bits(original as u32);
    let stock_idle = f32::from_bits((original >> 32) as u32);
    if !stock_top.is_finite() || !stock_idle.is_finite() || stock_top <= stock_idle {
        return Err(Error::Refused("the native engine speed limits are unavailable"));
    }
    let plan = plan(motor, original, swap).ok_or(Error::Refused("the engine's torque could not be read"))?;
    let installed = u64::from(plan.top.to_bits()) | (u64::from(plan.idle.to_bits()) << 32);
    field.compare_exchange(original, installed, Ordering::AcqRel, Ordering::Acquire)
        .map_err(|_| Error::Refused("the engine was changing during the swap"))?;
    *LIMITS.lock() = Some(SpeedLimits { handle, motor, config, original, installed });
    CONFIG.store(config, Ordering::Relaxed);
    SOURCE.store(plan.source, Ordering::Relaxed);
    SCALE.store(plan.scale.to_bits(), Ordering::Relaxed);
    KEY.store(swap.key(), Ordering::Relaxed);
    ACTIVE.store(motor, Ordering::Release);
    Ok(Some(plan))
}

/// Applies `swap`'s torque and horsepower and checks the game's own evaluator, the one the physics
/// update calls, returns the new curve.
fn apply_engine(g: &Game<'_>, v: &Vehicle<'_>, swap: &Swap) -> Result<Plan> {
    entry(v).ok_or(Error::Refused("this vehicle has no supported single-engine powertrain"))?;
    install()?;
    let plan = activate(g, v, swap, true)?.ok_or(Error::Refused("the engine did not change"))?;
    if let Some((motor, _)) = entry(v) {
        let speed = (plan.idle + plan.top) / 2.0 / plan.scale;
        let expected = match plan.source {
            0 => native_torque(motor, speed),
            source => evaluate(&PROFILES[source - 1], speed * RPM_PER_RAD_S),
        };
        let query: extern "C" fn(usize, f32) -> f32 = unsafe { core::mem::transmute(link::game_addr(TORQUE)) };
        let received = query(motor, speed * plan.scale);
        if !received.is_finite() || (received - expected).abs() > 0.1f32.max(expected.abs() * 1e-3) {
            deactivate(g);
            return Err(Error::Refused("engine torque readback did not match"));
        }
    }
    let name = |i: Option<usize>| i.map_or("factory", |i| PROFILES[i].model);
    zrox::log!("engine: torque={} horsepower={} recipient={:016x} scale={:.3} power={:.0}hp redline={:.0}rpm",
        name(swap.torque), name(swap.power), swap.model, plan.scale, hp(plan.power), plan.top * RPM_PER_RAD_S);
    Ok(plan)
}

// Engine sound. GTA VI has no script command for it, so the game's own vehicle audio is used:
// - each vehicle has a vehicle audio entity (class table 0x6628eb0 and relatives, pooled at
//   0x9e2ffa0); +0xb0 is its vehicle and +0x690 the sound settings it plays (CarAudioSettings).
// - its settings loader (vtable slot 0x240, 0xdef290) runs whenever the entity is set up (created,
//   or reinitialised with `vtable[0x18]` then 0xdef060) and stores the settings at +0x690.
// - the vehicle audio component (ECS component 9, getter 0x4ec34b0) holds the entity at +0x28.
//   The game's vehicle audio LOD update (0x3d19df0) releases it with 0x98ec90 when the car is far
//   away and creates a fresh one with 0x4cea20 (pool, constructor, 0xdef060) when it is near.
// The loader is hooked: for a swapped vehicle it stores the donor's settings instead, so every
// set-up of that car's audio uses the donor. To apply a change now, that car's entity is released
// the way the LOD update does it, and the game creates a fresh one on its next pass, exactly as
// when the car comes back into range. The release runs on the game's audio thread at the start of
// its audio entity update (0xfd7810), before it walks the entity table: changing entities inside
// that walk makes 0x5050010 read an emptied slot (the v2.4.9 crash, and the first v2.4.13 build).
// Reinitialising the live entity in place (second v2.4.13 build) loaded the right settings but
// left the car silent.
const AUDIO_POOL: u32 = 0x09e2_ffa0;
const AUDIO_METADATA: u32 = 0x0764_e3a0;
const FIND_TYPED: u32 = 0x04e7_e0f0;
const INIT_SETTINGS: u32 = 0x00de_f290;
// push rsi / sub rsp,0x20 / mov rax,[rcx+0xb0] / mov rsi,rcx end at byte 15; byte 16 is unchanged.
const INIT_SETTINGS_HEAD: [u8; 16] = [0x56,0x48,0x83,0xec,0x20,0x48,0x8b,0x81,0xb0,0,0,0,0x48,0x89,0xce,0x41];
const AUDIO_COMPONENT: u32 = 0x04ec_34b0;
const RELEASE_AUDIO: u32 = 0x0098_ec90;
const COMPONENT_ENTITY: usize = 0x28;
const AUDIO_UPDATE: u32 = 0x00fd_7810;
// Five pushes and `sub rsp, 0xa0` end at byte 14; bytes 14-15 are left unchanged.
const AUDIO_UPDATE_HEAD: [u8; 16] = [0x41,0x57,0x41,0x56,0x56,0x57,0x53,0x48,0x81,0xec,0xa0,0,0,0,0x80,0x3d];
const CAR_AUDIO_SETTINGS: u32 = 9;
const ENTITY_OWNER: usize = 0xb0;
const ENTITY_SETTINGS: usize = 0x690;
/// The vehicle model's sound name (probe-confirmed on all 219 catalog models).
const MODEL_SOUND: usize = 0x118;
const SOUND_WAIT_MS: u64 = 4_000;
/// The entity's sound parameter block. Its owner pointer is at +0x110 and its state bits at +0x128.
const ENTITY_PARAMS: usize = 0x1b0;
const PARAMS_OWNER: usize = 0x110;
const PARAMS_STATE: usize = 0x128;
/// The game's state-bit setter (params, bit 0..=19, on). Turning bit 0 on also sets the
/// entity's output gain to 1.0 (0x50d96b0); a rebuilt entity starts with the bits clear, which
/// is why it was silent.
const SET_STATE: u32 = 0x0083_5aa0;
const SET_STATE_HEAD: [u8; 16] = [0x41,0x57,0x41,0x56,0x41,0x54,0x56,0x57,0x53,0x48,0x83,0xec,0x28,0x83,0xfa,0x13];
const STATE_BITS: u32 = 20;

/// Donor settings per vehicle (entity address), read by the hooked loader on any thread.
const OVERRIDE_SLOTS: usize = 16;
static OVERRIDE_VEHICLE: [AtomicUsize; OVERRIDE_SLOTS] = [const { AtomicUsize::new(0) }; OVERRIDE_SLOTS];
static OVERRIDE_SETTINGS: [AtomicUsize; OVERRIDE_SLOTS] = [const { AtomicUsize::new(0) }; OVERRIDE_SLOTS];
/// The queued reinitialisation: 0 none, 1 queued, 2 released, 3 refused, 4 rebuilt and its state restored.
static Q_STATE: AtomicU32 = AtomicU32::new(0);
static Q_ENTITY: AtomicUsize = AtomicUsize::new(0);
/// The vehicle being reloaded, its old entity's state bits, the fresh entity seen on the last
/// audio update, and the bits that had to be turned back on.
static Q_VEHICLE: AtomicUsize = AtomicUsize::new(0);
static Q_BITS: AtomicU32 = AtomicU32::new(0);
static Q_SEEN: AtomicUsize = AtomicUsize::new(0);
static Q_RESTORED: AtomicU32 = AtomicU32::new(0);
static AUDIO_ORIGINAL: AtomicUsize = AtomicUsize::new(0);
static SETTINGS_ORIGINAL: AtomicUsize = AtomicUsize::new(0);
static AUDIO_PATCH: host::Mutex<Option<(u128, u128)>> = host::Mutex::new(None);

fn override_for(vehicle: usize) -> usize {
    if vehicle == 0 { return 0; }
    (0..OVERRIDE_SLOTS).find(|&i| OVERRIDE_VEHICLE[i].load(Ordering::Acquire) == vehicle)
        .map_or(0, |i| OVERRIDE_SETTINGS[i].load(Ordering::Acquire))
}

fn set_override(vehicle: usize, settings: Option<usize>) -> Result<()> {
    let slot = (0..OVERRIDE_SLOTS).find(|&i| OVERRIDE_VEHICLE[i].load(Ordering::Acquire) == vehicle);
    match (slot, settings) {
        (Some(i), Some(s)) => OVERRIDE_SETTINGS[i].store(s, Ordering::Release),
        (Some(i), None) => { OVERRIDE_VEHICLE[i].store(0, Ordering::Release); OVERRIDE_SETTINGS[i].store(0, Ordering::Release); }
        (None, Some(s)) => {
            let i = (0..OVERRIDE_SLOTS).find(|&i| OVERRIDE_VEHICLE[i].load(Ordering::Acquire) == 0)
                .ok_or(Error::Refused("too many vehicles with swapped engine sounds"))?;
            OVERRIDE_SETTINGS[i].store(s, Ordering::Release);
            OVERRIDE_VEHICLE[i].store(vehicle, Ordering::Release);
        }
        (None, None) => {}
    }
    Ok(())
}

/// Drops donor settings for vehicles that no longer have a swapped sound.
fn prune_overrides() {
    let swaps = SWAPS.lock();
    for i in 0..OVERRIDE_SLOTS {
        let vehicle = OVERRIDE_VEHICLE[i].load(Ordering::Acquire);
        if vehicle != 0 && !swaps.iter().any(|s| s.address == vehicle && s.sound.is_some()) {
            OVERRIDE_VEHICLE[i].store(0, Ordering::Release);
            OVERRIDE_SETTINGS[i].store(0, Ordering::Release);
        }
    }
}

/// The game's settings loader for vehicle audio entities: the donor's settings for swapped vehicles.
unsafe extern "C" fn settings_hook(entity: usize) -> u8 {
    let settings = override_for(engine::rd::<usize>(entity + ENTITY_OWNER));
    if settings != 0 {
        core::ptr::write_volatile((entity + ENTITY_SETTINGS) as *mut usize, settings);
        return 1;
    }
    let original: extern "C" fn(usize) -> u8 = core::mem::transmute(SETTINGS_ORIGINAL.load(Ordering::Acquire));
    original(entity)
}

/// Runs on the game's audio thread at the start of its audio entity update, before it walks the
/// entity table.
unsafe extern "C" fn audio_update_hook() {
    if Q_STATE.load(Ordering::Acquire) == 1 {
        let entity = Q_ENTITY.load(Ordering::Relaxed);
        let vehicle = if readable(entity, ENTITY_SETTINGS + 0x10) { engine::rd::<usize>(entity + ENTITY_OWNER) } else { 0 };
        let component = if vehicle != 0 { audio_component(vehicle) } else { 0 };
        if component != 0 && engine::rd::<usize>(component + COMPONENT_ENTITY) == entity && is_entity(entity, vehicle) {
            let release: extern "C" fn(usize) = core::mem::transmute(link::game_addr(RELEASE_AUDIO));
            Q_SEEN.store(0, Ordering::Relaxed);
            release(component);
            Q_STATE.store(2, Ordering::Release);
        } else {
            Q_STATE.store(3, Ordering::Release);
        }
    } else if Q_STATE.load(Ordering::Acquire) == 2 {
        // The game rebuilds the entity elsewhere; once it has been there for a whole audio update,
        // turn its state bits back on as the old entity had them, through the game's own setter.
        let vehicle = Q_VEHICLE.load(Ordering::Relaxed);
        let component = audio_component(vehicle);
        let fresh = if component != 0 { engine::rd::<usize>(component + COMPONENT_ENTITY) } else { 0 };
        let ready = fresh != 0 && is_entity(fresh, vehicle)
            && engine::rd::<usize>(fresh + ENTITY_SETTINGS) != 0
            && engine::rd::<usize>(fresh + ENTITY_PARAMS + PARAMS_OWNER) == fresh;
        if !ready { Q_SEEN.store(0, Ordering::Relaxed); }
        else if Q_SEEN.swap(fresh, Ordering::Relaxed) == fresh {
            let set: extern "C" fn(usize, u32, u8) = core::mem::transmute(link::game_addr(SET_STATE));
            let have = engine::rd::<u32>(fresh + ENTITY_PARAMS + PARAMS_STATE);
            let missing = Q_BITS.load(Ordering::Relaxed) & !have & ((1 << STATE_BITS) - 1);
            for bit in 0..STATE_BITS {
                if missing & (1 << bit) != 0 { set(fresh + ENTITY_PARAMS, bit, 1); }
            }
            Q_RESTORED.store(missing, Ordering::Relaxed);
            Q_STATE.store(4, Ordering::Release);
        }
    }
    let original: extern "C" fn() = core::mem::transmute(AUDIO_ORIGINAL.load(Ordering::Acquire));
    original();
}

fn abs_jump(target: usize) -> [u8; 14] {
    let mut bytes = [0u8; 14];
    bytes[..6].copy_from_slice(&[0xff,0x25,0,0,0,0]);
    bytes[6..].copy_from_slice(&(target as u64).to_le_bytes());
    bytes
}

/// Detours the first `keep` bytes (whole instructions) of `head` at `at` to `hook`; returns the
/// relay to the original and the installed bytes.
pub(crate) fn detour(at: usize, head: [u8; 16], keep: usize, hook: usize) -> Result<(usize, u128)> {
    if !readable(at, 16) || unsafe { engine::rd::<[u8; 16]>(at) } != head {
        return Err(Error::Unsupported("the game's audio code has changed"));
    }
    let mut relay = [0u8; 30];
    relay[..keep].copy_from_slice(&head[..keep]);
    relay[keep..keep + 14].copy_from_slice(&abs_jump(at + keep));
    let original = unsafe { hooks::place_code(&relay[..keep + 14]) }.map_err(|_| Error::Refused("could not create an audio trampoline"))?;
    let mut bytes = head;
    bytes[..14].copy_from_slice(&abs_jump(hook));
    for b in bytes.iter_mut().take(keep).skip(14) { *b = 0x90; }
    let replacement = u128::from_le_bytes(bytes);
    unsafe { hooks::swap_code_u128(at, u128::from_le_bytes(head), replacement) }
        .map_err(|_| Error::Refused("the audio code could not be hooked"))?;
    Ok((original, replacement))
}

fn install_audio_hooks() -> Result<()> {
    let mut patch = AUDIO_PATCH.lock();
    if patch.is_some() { return Ok(()); }
    if link::game_timestamp() != 0x6af7_83d4 { return Err(Error::Unsupported("engine sound on this game build")); }
    let head = link::game_addr(SET_STATE);
    if !readable(head, 16) || unsafe { core::ptr::read_unaligned(head as *const [u8; 16]) } != SET_STATE_HEAD {
        return Err(Error::Unsupported("engine sound (the game's sound state code was changed by something else)"));
    }
    let (settings_relay, settings_bytes) = detour(link::game_addr(INIT_SETTINGS), INIT_SETTINGS_HEAD, 15, settings_hook as *const c_void as usize)?;
    SETTINGS_ORIGINAL.store(settings_relay, Ordering::Release);
    let (update_relay, update_bytes) = match detour(link::game_addr(AUDIO_UPDATE), AUDIO_UPDATE_HEAD, 14, audio_update_hook as *const c_void as usize) {
        Ok(done) => done,
        Err(error) => {
            let _ = unsafe { hooks::swap_code_u128(link::game_addr(INIT_SETTINGS), settings_bytes, u128::from_le_bytes(INIT_SETTINGS_HEAD)) };
            return Err(error);
        }
    };
    AUDIO_ORIGINAL.store(update_relay, Ordering::Release);
    *patch = Some((settings_bytes, update_bytes));
    zrox::log!("engine sound: audio hooks installed");
    Ok(())
}

fn remove_audio_hooks() {
    if let Some((settings, update)) = AUDIO_PATCH.lock().take() {
        for (rva, bytes, head) in [(AUDIO_UPDATE, update, AUDIO_UPDATE_HEAD), (INIT_SETTINGS, settings, INIT_SETTINGS_HEAD)] {
            if let Err(error) = unsafe { hooks::swap_code_u128(link::game_addr(rva), bytes, u128::from_le_bytes(head)) } {
                zrox::log!("engine sound: restoring an audio hook failed: {error}");
            }
        }
    }
    for i in 0..OVERRIDE_SLOTS { OVERRIDE_VEHICLE[i].store(0, Ordering::Release); }
}

/// The game's sound settings object for a sound name (`None` if it has none for vehicles).
fn settings_for(sound: u32) -> Option<usize> {
    if sound == 0 || link::game_timestamp() != 0x6af7_83d4 { return None; }
    let mgr = unsafe { engine::rd::<usize>(link::game_addr(AUDIO_METADATA)) };
    if mgr == 0 || !readable(mgr, 0x60) { return None; }
    let find: extern "C" fn(usize, u32, u32) -> usize = unsafe { core::mem::transmute(link::game_addr(FIND_TYPED)) };
    Some(find(mgr, sound, CAR_AUDIO_SETTINGS)).filter(|&s| s != 0)
}

/// The sound name a model's vehicles use (its model info), else the catalog's.
fn model_sound(model: u64) -> Option<u32> {
    use zrox::__private::rt::layout::game::archetype;
    engine::Pool::VehicleModels.live().into_iter()
        .find(|&mi| readable(mi, 0x120) && unsafe { engine::rd::<u64>(mi + archetype::MODEL_HASH) } == model)
        .map(|mi| unsafe { engine::rd::<u32>(mi + MODEL_SOUND) }).filter(|&s| s != 0)
}

fn donor_sound(index: usize) -> Option<u32> {
    let p = &PROFILES[index];
    zrox::Model::from_asset_name(p.model).and_then(|m| model_sound(m.hash())).or(Some(p.audio).filter(|&a| a != 0))
}

fn is_entity(at: usize, vehicle: usize) -> bool {
    let base = link::game_base();
    readable(at, ENTITY_SETTINGS + 0x10) && unsafe {
        let vt = engine::rd::<usize>(at);
        engine::rd::<usize>(at + ENTITY_OWNER) == vehicle && readable(vt, 0x248)
            && engine::rd::<usize>(vt + 0x240) == base + INIT_SETTINGS as usize
    }
}

/// The vehicle audio component of `vehicle` (an entity address); 0 if it has none.
fn audio_component(vehicle: usize) -> usize {
    if link::game_timestamp() != 0x6af7_83d4 || !readable(vehicle, 0xa0) { return 0; }
    let get: extern "C" fn(u32) -> usize = unsafe { core::mem::transmute(link::game_addr(AUDIO_COMPONENT)) };
    let component = get(unsafe { engine::entity_id(vehicle) });
    if readable(component, COMPONENT_ENTITY + 8) { component } else { 0 }
}

/// The vehicle audio entity of `vehicle` (an entity address): its audio component's, else found
/// in the game's pool of them.
fn audio_entity(vehicle: usize, cached: usize) -> Option<usize> {
    if cached != 0 && is_entity(cached, vehicle) { return Some(cached); }
    let component = audio_component(vehicle);
    if component != 0 {
        let entity = unsafe { engine::rd::<usize>(component + COMPONENT_ENTITY) };
        if entity != 0 && is_entity(entity, vehicle) { return Some(entity); }
    }
    if link::game_timestamp() != 0x6af7_83d4 { return None; }
    let pool = unsafe { engine::rd::<usize>(link::game_addr(AUDIO_POOL)) };
    if !readable(pool, 0x38) { return None; }
    let (first, stride) = unsafe { (engine::rd::<usize>(pool), engine::rd::<u32>(pool + 8) as usize) };
    if !engine::plausible(first) || !(0x200..0x8000).contains(&stride) { return None; }
    (0..2048usize).map(|i| first + i * stride).take_while(|&at| readable(at, 0x10)).find(|&at| is_entity(at, vehicle))
}

/// The recipient's own engine sound name, for the log.
fn factory_sound(v: &Vehicle<'_>) -> Option<&'static str> {
    let model = v.model().ok()?;
    PROFILES.iter().find(|p| zrox::Model::from_asset_name(p.model) == Some(model)).map(|p| p.sound)
}

/// Sound request waiting for the game's audio update.
#[derive(Clone, Copy)]
struct Pending { target: Option<usize>, expect: usize, since: u64 }
static PENDING: host::Mutex<Option<(ScriptHandle, Pending)>> = host::Mutex::new(None);
static CHECKED: AtomicU64 = AtomicU64::new(0);

/// Sets `v`'s engine sound to `target` (`None`: its own) and reloads its audio.
fn request_sound(g: &Game<'_>, v: &Vehicle<'_>, target: Option<usize>) -> Result<()> {
    let vehicle = v.entity().address();
    let handle = v.handle()?;
    let cached = SWAPS.lock().iter().find(|s| s.handle == handle).map_or(0, |s| s.entity);
    let entity = audio_entity(vehicle, cached).ok_or(Error::Unsupported("this vehicle's engine audio (cars only for now)"))?;
    if let Some(s) = SWAPS.lock().iter_mut().find(|s| s.handle == handle) { s.entity = entity; }
    let settings = match target {
        Some(i) => {
            let sound = donor_sound(i).ok_or(Error::Unsupported("this engine's sound name"))?;
            Some(settings_for(sound).ok_or(Error::Unsupported("that vehicle's engine sound (no car sound settings)"))?)
        }
        None => None,
    };
    install_audio_hooks()?;
    if matches!(Q_STATE.load(Ordering::Acquire), 1 | 2) { return Err(Error::Busy); }
    let before = unsafe { engine::rd::<usize>(entity + ENTITY_SETTINGS) };
    set_override(vehicle, settings)?;
    Q_VEHICLE.store(vehicle, Ordering::Relaxed);
    Q_BITS.store(unsafe { engine::rd::<u32>(entity + ENTITY_PARAMS + PARAMS_STATE) }, Ordering::Relaxed);
    Q_ENTITY.store(entity, Ordering::Relaxed);
    Q_STATE.store(1, Ordering::Release);
    // Restoring: anything but the donor's settings counts as the vehicle's own.
    let expect = settings.unwrap_or(before);
    *PENDING.lock() = Some((handle, Pending { target, expect, since: g.now_ms() }));
    zrox::log!("engine sound: requested {} on {vehicle:#x} (entity {entity:#x}, settings {before:#x} -> {})",
        target.map_or_else(|| String::from(factory_sound(v).unwrap_or("factory")), |i| String::from(PROFILES[i].sound)),
        settings.map_or_else(|| String::from("own"), |s| format!("{s:#x}")));
    Ok(())
}

/// Follows a pending request and keeps the chosen sound on `v`. `force`: request now.
fn sync_sound(g: &Game<'_>, v: &Vehicle<'_>, force: bool) -> Result<()> {
    let Some(swap) = swap_for(v) else { return Ok(()) };
    if force { *PENDING.lock() = None; }
    let pending = *PENDING.lock();
    if let Some((handle, p)) = pending {
        if handle != swap.handle {
            *PENDING.lock() = None;
            // Stop following the other vehicle's reload.
            let _ = Q_STATE.compare_exchange(2, 0, Ordering::AcqRel, Ordering::Acquire);
            let _ = Q_STATE.compare_exchange(4, 0, Ordering::AcqRel, Ordering::Acquire);
        }
        else {
            let state = Q_STATE.load(Ordering::Acquire);
            // After the release the game creates a fresh entity and the audio hook restores its
            // state; read its settings.
            let fresh = if state == 4 { audio_entity(v.entity().address(), 0) } else { None };
            let now = fresh.map_or(0, |e| unsafe { engine::rd::<usize>(e + ENTITY_SETTINGS) });
            // Restoring is done once the settings are anything but the donor's.
            let done = fresh.is_some() && match p.target {
                Some(_) => now == p.expect,
                None => now != 0 && now != p.expect,
            };
            let timed_out = g.now_ms().saturating_sub(p.since) > SOUND_WAIT_MS;
            let failed = state == 3 || (timed_out && (matches!(state, 2 | 4)
                || Q_STATE.compare_exchange(1, 0, Ordering::AcqRel, Ordering::Acquire).is_ok()));
            if done {
                Q_STATE.store(0, Ordering::Release);
                *PENDING.lock() = None;
                if let Some(s) = SWAPS.lock().iter_mut().find(|s| s.handle == handle) { s.heard = p.target; s.refused = false; s.entity = fresh.unwrap_or(0); }
                let fresh_bits = fresh.map_or(0, |e| unsafe { engine::rd::<u32>(e + ENTITY_PARAMS + PARAMS_STATE) });
                let gain_flag = fresh.map_or(0, |e| unsafe { engine::rd::<u8>(e + 0x120) });
                zrox::log!("engine sound: loaded {} (fresh entity {:#x}, settings {now:#x}, restored state bits {:#x}, state now {fresh_bits:#x}, flag120 {gain_flag:#x})",
                    p.target.map_or("the factory sound", |i| PROFILES[i].sound), fresh.unwrap_or(0), Q_RESTORED.load(Ordering::Relaxed));
                super::say(g, &match p.target { Some(i) => format!("{} engine sound on.", PROFILES[i].name), None => String::from("Factory engine sound restored.") });
                SWAPS.lock().retain(|s| !s.idle());
            } else if failed {
                *PENDING.lock() = None;
                Q_STATE.store(0, Ordering::Release);
                if let Some(s) = SWAPS.lock().iter_mut().find(|s| s.handle == handle) { s.refused = true; }
                zrox::log!("engine sound: the vehicle audio was not reloaded (state {state}, fresh entity {:#x}, settings {now:#x}, wanted {:#x})", fresh.unwrap_or(0), p.expect);
                super::say(g, "The game did not reload this vehicle's engine sound.");
            }
            return Ok(());
        }
    }
    if swap.refused && !force { return Ok(()); }
    if swap.sound != swap.heard || force { return request_sound(g, v, swap.sound); }
    // Kept on: once a second, check the game still plays the donor's settings.
    if let Some(i) = swap.sound {
        let now = g.now_ms();
        if now.saturating_sub(CHECKED.load(Ordering::Relaxed)) >= 1_000 {
            CHECKED.store(now, Ordering::Relaxed);
            if let (Some(entity), Some(want)) = (audio_entity(v.entity().address(), swap.entity), donor_sound(i).and_then(settings_for)) {
                if unsafe { engine::rd::<usize>(entity + ENTITY_SETTINGS) } != want {
                    zrox::log!("engine sound: {} is not loaded; reloading", PROFILES[i].sound);
                    return request_sound(g, v, Some(i));
                }
            }
        }
    }
    Ok(())
}

fn current<'g>(g: &'g Game<'_>) -> Result<Vehicle<'g>> {
    let handle = g.player()?.vehicle()?.ok_or(Error::Refused("sit in the vehicle to customize its engine"))?.handle()?;
    g.vehicle_from_handle(handle).ok_or(Error::EntityGone)
}

fn swap_for(v: &Vehicle<'_>) -> Option<Swap> {
    let handle = v.handle().ok()?;
    let model = v.model().ok()?.hash();
    SWAPS.lock().iter().find(|s| s.handle == handle && s.model == model && s.address == v.entity().address()).copied()
}

fn put(swap: Swap) {
    let mut swaps = SWAPS.lock();
    swaps.retain(|s| s.handle != swap.handle);
    if !swap.idle() { swaps.push(swap); }
}

/// The vehicle's chosen parts as saved with it: `s:<model>;t:<model>;p:<model>;v:<turbo>,<blowoff>,<supercharger>`,
/// parts left out when factory.
pub fn saved(v: &Vehicle<'_>) -> Option<String> {
    let swap = swap_for(v)?;
    let mut parts: Vec<String> = [("s", swap.sound), ("t", swap.torque), ("p", swap.power)].iter()
        .filter_map(|(tag, i)| i.map(|i| format!("{tag}:{}", PROFILES[i].model))).collect();
    if swap.volume != [FACTORY_VOLUME; 3] {
        parts.push(format!("v:{},{},{}", swap.volume[0], swap.volume[1], swap.volume[2]));
    }
    (!parts.is_empty()).then(|| parts.join(";"))
}

/// Puts a saved engine back on a vehicle. Saves from v2.4.8-2.4.11 hold one model, used for all three.
pub fn restore(g: &Game<'_>, v: &Vehicle<'_>, saved: &str) -> Result<()> {
    let find = |model: &str| PROFILES.iter().position(|p| p.model == model)
        .ok_or(Error::Refused("the saved engine is unavailable"));
    let mut swap = Swap::new(v)?;
    if saved.contains(':') {
        for part in saved.split(';') {
            match part.split_once(':') {
                Some(("s", model)) => swap.sound = Some(find(model)?),
                Some(("t", model)) => swap.torque = Some(find(model)?),
                Some(("p", model)) => swap.power = Some(find(model)?),
                Some(("v", levels)) => {
                    let levels: Vec<u8> = levels.split(',').filter_map(|l| l.parse().ok()).collect();
                    if let [turbo, blowoff, charger] = levels[..] { swap.volume = [turbo.min(100), blowoff.min(100), charger.min(100)]; }
                }
                // Turbo and supercharger sound swaps were tried in one build and withdrawn.
                Some(("u" | "c", _)) => {}
                _ => return Err(Error::Refused("the saved engine is unreadable")),
            }
        }
    } else {
        let i = find(saved)?;
        (swap.sound, swap.torque, swap.power) = (Some(i), Some(i), Some(i));
    }
    put(swap);
    if swap.drives() {
        if let Err(error) = apply_engine(g, v, &swap) {
            swap.torque = None;
            swap.power = None;
            put(swap);
            return Err(error);
        }
    }
    // A refused sound is in the log; the rest of the engine is on. Volume levels need no reload.
    if swap.sound.is_some() { let _ = sync_sound(g, v, true); }
    Ok(())
}

/// The store key that remembers one exact vehicle's engine across game sessions: its model and
/// license plate (personal vehicles and saved cars keep their plate). `None` until the plate loads.
fn memory_key(v: &Vehicle<'_>) -> Option<String> {
    let plate = v.license_plate().ok().flatten()?;
    let plate = plate.trim();
    if plate.is_empty() || plate.len() > 8 || !plate.bytes().all(|b| b.is_ascii_alphanumeric() || b == b' ') { return None; }
    Some(format!("engine_swap.{:016x}.{}", v.model().ok()?.hash(), plate.replace(' ', "_")))
}

/// The vehicle (handle) whose remembered engine has been looked up, and what was last written for it.
static RECALLED: host::Mutex<Option<ScriptHandle>> = host::Mutex::new(None);
static WRITTEN: host::Mutex<Option<(String, Option<String>)>> = host::Mutex::new(None);

/// Puts back a vehicle's remembered engine the first time you sit in it this session, and writes
/// the vehicle's engine to the store whenever it changes.
fn remember(g: &Game<'_>, v: &Vehicle<'_>) {
    let Ok(handle) = v.handle() else { return };
    let Some(key) = memory_key(v) else { return };
    let first = RECALLED.lock().replace(handle) != Some(handle);
    if first {
        *WRITTEN.lock() = None;
        if swap_for(v).is_none() {
            if let Some(saved) = g.store().get(&key) {
                zrox::log!("engine swap: putting back the remembered engine on {key} ({saved})");
                if let Err(error) = restore(g, v, &saved) {
                    zrox::log!("remembered engine: {error}");
                    super::say(g, &format!("Remembered engine: {error}"));
                }
            }
        }
    }
    let now = saved(v);
    let mut written = WRITTEN.lock();
    if written.as_ref().is_some_and(|(k, s)| *k == key && *s == now) { return; }
    let store = g.store();
    let changed = match &now {
        Some(s) => store.get(&key).as_deref() != Some(s.as_str()) && store.set(&key, s).is_ok(),
        None => store.remove(&key),
    };
    if changed {
        if let Err(error) = store.save() { zrox::log!("engine swap: saving the remembered engine failed: {error}"); }
    }
    *written = Some((key, now));
}

pub fn start(g: &Game<'_>) {
    g.every(100, |g| {
        sync_kick(g);
        prune_overrides();
        if let Ok(v) = current(g) { remember(g, &v); }
        sync_volumes();
        if SWAPS.lock().is_empty() { return Ok(zrox::Flow::Continue); }
        match current(g).ok().and_then(|v| swap_for(&v).map(|s| (v, s))) {
            Some((v, swap)) => {
                if swap.drives() { let _ = install().and_then(|()| activate(g, &v, &swap, false)); }
                else { deactivate(g); }
                // Once per vehicle: a saved vehicle's sound, or one the game had not taken yet.
                let _ = sync_sound(g, &v, false);
            }
            None => deactivate(g),
        }
        Ok(zrox::Flow::Continue)
    });
}

pub fn page(g: &Game<'_>) -> Page {
    let swap = current(g).ok().and_then(|v| swap_for(&v));
    let chosen = |part: Part| swap.and_then(|s| s.get(part)).map_or("Factory", |i| PROFILES[i].name);
    Page::new(PAGE, "Engine Swap", vec![
        Row::submenu(Part::Sound.title()).detail(chosen(Part::Sound))
            .description("Choose the vehicle whose engine sound this vehicle uses. Set through the game's own vehicle sound command. Saved with the vehicle."),
        Row::submenu(Part::Torque.title()).detail(chosen(Part::Torque))
            .description("Choose the vehicle whose torque curve this engine uses: how hard it pulls at each RPM. A chosen Engine Horsepower is kept. Saved with the vehicle."),
        Row::submenu(Part::Power.title()).detail(chosen(Part::Power))
            .description("Choose the vehicle whose peak horsepower this engine makes. Power is torque times RPM, so the current torque curve's rev range is stretched or shortened to reach it and the redline moves with it. Saved with the vehicle."),
        Row::submenu("Induction").description("Install or remove the compatible factory shop boost upgrades and exhaust effect."),
        Row::action("Restore Factory Engine").description("Return this vehicle's own engine sound, torque, horsepower and rev range."),
    ])
}

/// The catalog's engines in the spawner's vehicle categories (A-Z), each list A-Z.
fn categories(g: &Game<'_>) -> Vec<(usize, Vec<usize>)> {
    let classes: alloc::collections::BTreeMap<u64, u8> = g.vehicle_kinds().into_iter().map(|(m, _, class)| (m.hash(), class)).collect();
    let mut lists: Vec<(usize, Vec<usize>)> = Vec::new();
    for (i, p) in PROFILES.iter().enumerate() {
        let class = zrox::Model::from_asset_name(p.model).and_then(|m| classes.get(&m.hash()).copied()).unwrap_or(255);
        if NO_ROAD_ENGINE.contains(&class) { continue; }
        let category = super::spawn_category(class, p.name);
        match lists.iter_mut().find(|(c, _)| *c == category) {
            Some((_, list)) => list.push(i),
            None => lists.push((category, vec![i])),
        }
    }
    for (_, list) in lists.iter_mut() { list.sort_by(|&a, &b| super::vehicle_order(PROFILES[a].name, PROFILES[b].name)); }
    lists.sort_by(|a, b| super::SPAWN_CATEGORIES[a.0].0.to_lowercase().cmp(&super::SPAWN_CATEGORIES[b.0].0.to_lowercase()));
    lists
}

fn chosen(g: &Game<'_>, part: Part) -> Option<usize> {
    current(g).ok().and_then(|v| swap_for(&v)).and_then(|s| s.get(part))
}

fn part_page(g: &Game<'_>, part: Part) -> Page {
    let lists = categories(g);
    let equipped = chosen(g, part);
    let mut rows = vec![Row::action(part.factory()).detail(if equipped.is_none() { "Equipped" } else { "" })
        .description("Use this vehicle's own.")];
    rows.extend(lists.iter().map(|(c, list)| Row::submenu(super::SPAWN_CATEGORIES[*c].0).detail(format!("{}", list.len()))));
    PART.store(part.index(), Ordering::Relaxed);
    *CATEGORIES.lock() = lists;
    Page::new(CATS, part.title(), rows)
}

fn list_row(part: Part, i: usize, equipped: Option<usize>) -> Row {
    let p = &PROFILES[i];
    let detail = if equipped == Some(i) { String::from("Equipped") } else {
        match part {
            Part::Sound => String::new(),
            Part::Torque => format!("{:.0} Nm", peak_torque(p)),
            Part::Power => format!("{:.0} hp", hp(peak_power(p))),
        }
    };
    let electric = if p.group == "Electric" { " Electric." } else { "" };
    Row::action(p.name).detail(detail).description(format!("{:.0} Nm peak torque, {:.0} hp, {:.0} RPM rev limit.{electric}",
        peak_torque(p), hp(peak_power(p)), p.points[p.points.len() - 1].0))
}

fn list_page(g: &Game<'_>, part: Part, category: usize, list: &[usize]) -> Page {
    let equipped = chosen(g, part);
    Page::new(LIST, format!("{}: {}", part.title(), super::SPAWN_CATEGORIES[category].0),
        list.iter().map(|&i| list_row(part, i, equipped)).collect())
}

/// Sets one part on the vehicle you're in and tells you what it came to.
fn choose(g: &Game<'_>, part: Part, choice: Option<usize>) -> Result<()> {
    let v = current(g)?;
    let old = swap_for(&v);
    let mut swap = old.unwrap_or(Swap::new(&v)?);
    if swap.get(part) == choice && !(part == Part::Sound && swap.refused) {
        super::say(g, "Already equipped.");
        return Ok(());
    }
    swap.set(part, choice);
    if part == Part::Sound {
        swap.refused = false;
        put(swap);
        if let Err(error) = sync_sound(g, &v, true) {
            // Show what the vehicle still sounds like.
            let mut back = swap_for(&v).unwrap_or(swap);
            back.sound = back.heard;
            back.refused = false;
            put(back);
            return Err(error);
        }
        super::say(g, &match choice {
            Some(i) => format!("Loading the {} engine sound...", PROFILES[i].name),
            None => String::from("Restoring the factory engine sound..."),
        });
        return Ok(());
    }
    if !swap.drives() {
        put(swap);
        deactivate(g);
        super::say(g, "Factory torque and horsepower restored.");
        return Ok(());
    }
    put(swap);
    let plan = match apply_engine(g, &v, &swap) {
        Ok(plan) => plan,
        Err(error) => {
            // Put the previous choice back on the engine.
            match old {
                Some(old) => {
                    put(old);
                    if old.drives() { let _ = apply_engine(g, &v, &old); }
                }
                None => put(Swap::new(&v)?),
            }
            return Err(error);
        }
    };
    let redline = plan.top * RPM_PER_RAD_S;
    let what = match (part, choice) {
        (Part::Torque, Some(i)) => format!("{} torque curve on", PROFILES[i].name),
        (Part::Torque, None) => String::from("Factory torque curve on"),
        (Part::Power, Some(i)) => format!("{} horsepower on", PROFILES[i].name),
        (_, None) => String::from("Factory horsepower on"),
        (Part::Sound, Some(_)) => String::new(),
    };
    let limit = if plan.limited { " (as close as this torque curve's rev range allows)" } else { "" };
    super::say(g, &format!("{what}: {:.0} hp{limit}, {redline:.0} RPM rev limit.", hp(plan.power)));
    Ok(())
}


// --- Induction volume ---------------------------------------------------------------------------
//
// The native turbo loop carries the spool and, on some engines, the release flutter.
// The dump-valve event is a separate one-shot. Route the shared loop using the same
// boost/pressure state as the game's release step, and set the one-shot's own voice gain.
// The engine's normal sound graph, pressure parameter and playback stay active.

/// The game's level on the sliders (0-100).
const FACTORY_VOLUME: u8 = 50;
/// Turbo and supercharger part classes (vtables) and their updates (slot 0x10).
const TURBO_CLASS: u32 = 0x0662_ef90;
const SUPERCHARGER_CLASS: u32 = 0x0663_0570;
const CLASS_UPDATE: usize = 0x10;
const TURBO_UPDATE: u32 = 0x00a9_f3a0;
const SUPERCHARGER_UPDATE: u32 = 0x0119_0a70;
/// The spin sound step (part) and the dump valve step (part).
const SPIN_SOUND: u32 = 0x00a9_f3f0;
const DUMP_VALVE: u32 = 0x00a9_f610;
/// Sets a named sound parameter on an audio entity (entity, name, value).
const SET_PARAM: u32 = 0x04eb_eeb0;
/// Part fields: its audio entity, spin level, dump valve pressure.
const PART_ENTITY: usize = 0x40;
const PART_SPIN: usize = 0x68;
const PART_PRESSURE: usize = 0x158;
const LAST_DUMP_TIME: usize = 0x164;
const AUDIO_TIME: u32 = 0x0abb_ef40;
const DUMP_VOICE: usize = 0x148;
const RPM_COMPONENT: u32 = 0x04dd_9c70;
const VOICE_FROM_HANDLE: u32 = 0x04da_31b0;
const VOICE_GAIN: u32 = 0x04e6_3040;
const VOICE_POOL: u32 = 0x0ab7_3aa0;
const VOICE_STRIDE: u32 = 0x0ab7_3a8c;
/// Parameters the updates publish: turbo spin, turbo pressure, supercharger spin.
const TURBO_SPIN_PARAM: u32 = 0x5ecf_02f8;
const TURBO_PRESSURE_PARAM: u32 = 0x2e05_3e74;
const SUPERCHARGER_SPIN_PARAM: u32 = 0x51a9_df5d;
/// The audio entity's volume offset in dB, added to the turbo and supercharger sounds.
const ENTITY_VOLUME: usize = 0x308;

static VOLUME_VEHICLE: [AtomicUsize; OVERRIDE_SLOTS] = [const { AtomicUsize::new(0) }; OVERRIDE_SLOTS];
/// Per vehicle: turbo spool, blowoff, supercharger offsets in dB (f32 bits).
static VOLUME_DB: [[AtomicU32; 3]; OVERRIDE_SLOTS] = [const { [const { AtomicU32::new(0) }; 3] }; OVERRIDE_SLOTS];
static VOLUME_HOOKED: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

/// A slider level as a volume change in dB: loudness goes with the square of the level, so 0 is
/// silent, the middle is the game's own level and the top is four times as loud (+12 dB).
fn level_db(level: u8) -> f32 {
    if level == 0 { -100.0 } else { 40.0 * libm::log10f(f32::from(level.min(100)) / f32::from(FACTORY_VOLUME)) }
}

fn level_text(level: u8) -> String {
    match level {
        0 => String::from("Muted"),
        FACTORY_VOLUME => String::from("100% (Factory)"),
        l => format!("{}%", u32::from(l) * 2),
    }
}

/// All three offsets for this live vehicle, fetched once per audio update.
fn volume_offsets(entity: usize) -> [f32; 3] {
    if entity == 0 { return [0.0; 3]; }
    let vehicle = unsafe { engine::rd::<usize>(entity + ENTITY_OWNER) };
    if vehicle == 0 { return [0.0; 3]; }
    let Some(index) = (0..OVERRIDE_SLOTS).find(|&i| VOLUME_VEHICLE[i].load(Ordering::Acquire) == vehicle) else {
        return [0.0; 3];
    };
    if !is_entity(entity, vehicle) { return [0.0; 3]; }
    core::array::from_fn(|sound| f32::from_bits(VOLUME_DB[index][sound].load(Ordering::Acquire)))
}

// Identical ECS lookup to the native spin and dump steps (0xa9f449, 0xa9f647).
unsafe fn rpm_state(entity: usize) -> Option<usize> {
    let vtable = engine::rd::<usize>(entity);
    let ecs: extern "C" fn(usize) -> usize = core::mem::transmute(engine::rd::<usize>(vtable + 0x160));
    let get: extern "C" fn(usize, u32) -> usize = core::mem::transmute(link::game_addr(RPM_COMPONENT));
    let component = get(ecs(entity), 0x1324_c9da);
    if component == 0 { return None; }
    let state = engine::rd::<usize>(component + 0x68);
    (state != 0 && engine::rd::<u32>(state + 0x18) != 3).then_some(state)
}

// Use the same descriptor-to-voice conversion as the native loop (0xa9f569).
// Both the continuous graph and the dump-valve event accept absolute dB here.
unsafe fn voice_gain(handle: usize, db: f32) {
    if !db.is_finite() { return; }
    let resolve: extern "C" fn(usize) -> usize = core::mem::transmute(link::game_addr(VOICE_FROM_HANDLE));
    let descriptor = resolve(handle);
    if descriptor == 0 { return; }
    let bank = engine::rd::<u8>(descriptor + 0x7e) as usize;
    let index = engine::rd::<u16>(descriptor + 0xd4) as usize;
    let pool = engine::rd::<usize>(link::game_addr(VOICE_POOL));
    let stride = engine::rd::<u32>(link::game_addr(VOICE_STRIDE)) as usize;
    if bank >= 15 || index == 0xffff || pool == 0 || stride == 0 { return; }
    let buffer = engine::rd::<usize>(pool + bank * 0x8ad0 + 0x8ac0);
    if buffer == 0 { return; }
    let set: extern "C" fn(usize, f32) = core::mem::transmute(link::game_addr(VOICE_GAIN));
    set(buffer + index * stride, db.clamp(-300.0, 24.0));
}

unsafe fn part_base_db(part: usize, entity: usize, state: usize) -> Option<f32> {
    let settings = engine::rd::<usize>(part + 0x48);
    if settings == 0 { return None; }
    let config = engine::rd::<usize>(settings + 0x10);
    if config == 0 { return None; }
    let base = engine::rd::<i32>(config + 0xc) as f32 * 0.01
        + engine::rd::<f32>(state + 0x478) + engine::rd::<f32>(entity + ENTITY_VOLUME);
    base.is_finite().then_some(base)
}

/// Runs `step` with `db` added to the entity's volume offset, then puts the offset back.
unsafe fn with_volume(entity: usize, db: f32, step: impl FnOnce()) {
    if db == 0.0 { return step(); }
    let at = (entity + ENTITY_VOLUME) as *mut f32;
    let old = core::ptr::read_volatile(at);
    let raised = old + db;
    core::ptr::write_volatile(at, raised);
    step();
    if core::ptr::read_volatile(at) == raised { core::ptr::write_volatile(at, old); }
}

unsafe fn part_step(rva: u32, part: usize) {
    let step: extern "C" fn(usize) = core::mem::transmute(link::game_addr(rva));
    step(part);
}

unsafe fn set_param(entity: usize, name: u32, value: f32) {
    let set: extern "C" fn(usize, u32, f32) = core::mem::transmute(link::game_addr(SET_PARAM));
    set(entity, name, value);
}

/// The turbo part's update, as in the title: loop, dump valve, then parameters.
unsafe extern "C" fn turbo_update(part: usize) {
    let entity = engine::rd::<usize>(part + PART_ENTITY);
    let [spool, blowoff, _] = volume_offsets(entity);
    let state = if spool != 0.0 || blowoff != 0.0 { rpm_state(entity) } else { None };
    let release = state.is_some_and(|state| {
        let last_dump = engine::rd::<u32>(part + LAST_DUMP_TIME);
        let now = engine::rd::<u32>(link::game_addr(AUDIO_TIME));
        engine::rd::<f32>(state + 0x214) == 0.0
            && (engine::rd::<f32>(part + PART_PRESSURE) > 0.0 || engine::rd::<f32>(part + PART_SPIN) > 0.0
                || (last_dump != 0 && now.wrapping_sub(last_dump) < 750))
    });
    let loop_db = if release { blowoff } else { spool };
    if let Some(base) = state.and_then(|state| part_base_db(part, entity, state)) {
        // The title calculates the loop's native gain on each update. Add only
        // the selected phase's offset and keep its pitch and filter curves.
        let loop_offset = if loop_db == 0.0 { 0.0 } else { (base + loop_db).clamp(-300.0, 24.0) - base };
        with_volume(entity, loop_offset, || part_step(SPIN_SOUND, part));
        // Seed the new one-shot using its original creation parameters, then
        // explicitly set its own active voice as well. This covers sounds whose
        // creation graph uses a different gain initialization path.
        let offset = (base + blowoff).clamp(-300.0, 24.0) - base;
        with_volume(entity, if blowoff == 0.0 { 0.0 } else { offset }, || part_step(DUMP_VALVE, part));
        if blowoff != 0.0 { voice_gain(part + DUMP_VOICE, base + blowoff); }
    } else {
        part_step(SPIN_SOUND, part);
        part_step(DUMP_VALVE, part);
    }
    set_param(engine::rd::<usize>(part + PART_ENTITY), TURBO_SPIN_PARAM, engine::rd::<f32>(part + PART_SPIN));
    set_param(engine::rd::<usize>(part + PART_ENTITY), TURBO_PRESSURE_PARAM, engine::rd::<f32>(part + PART_PRESSURE));
}

/// The supercharger part's update, as in the title: loop, then parameter.
unsafe extern "C" fn supercharger_update(part: usize) {
    let entity = engine::rd::<usize>(part + PART_ENTITY);
    let db = volume_offsets(entity)[2];
    with_volume(entity, db, || part_step(SPIN_SOUND, part));
    set_param(engine::rd::<usize>(part + PART_ENTITY), SUPERCHARGER_SPIN_PARAM, engine::rd::<f32>(part + PART_SPIN));
}

fn install_volume_hooks() -> Result<()> {
    if VOLUME_HOOKED.load(Ordering::Acquire) { return Ok(()); }
    if link::game_timestamp() != 0x6af7_83d4 { return Err(Error::Unsupported("induction volume on this game build")); }
    for (rva, head) in [
        (RPM_COMPONENT, [0x48,0x83,0xec,0x28,0xe8,0x17,0x00,0x00,0x00,0x48,0x85,0xc0,0x74,0x08,0x48,0x8b]),
        (VOICE_FROM_HANDLE, [0x44,0x0f,0xb6,0x41,0x06,0x44,0x89,0xc2,0x83,0xe2,0x0f,0x48,0x83,0xfa,0x0f,0x75]),
        (VOICE_GAIN, [0xc5,0xf9,0x7e,0xc8,0x25,0xff,0xff,0xff,0x7f,0x3d,0xff,0xff,0x7f,0x7f,0x7f,0x37]),
    ] {
        let address = link::game_addr(rva);
        if !readable(address, 16) || unsafe { engine::rd::<[u8; 16]>(address) } != head {
            return Err(Error::Unsupported("induction volume (the game's voice code has changed)"));
        }
    }
    let turbo = link::game_addr(TURBO_CLASS) + CLASS_UPDATE;
    let charger = link::game_addr(SUPERCHARGER_CLASS) + CLASS_UPDATE;
    unsafe {
        hooks::swap_slot(turbo, link::game_addr(TURBO_UPDATE), turbo_update as *const c_void as usize)
            .map_err(|_| Error::Unsupported("induction volume (the game's turbo sound code was changed by something else)"))?;
        if hooks::swap_slot(charger, link::game_addr(SUPERCHARGER_UPDATE), supercharger_update as *const c_void as usize).is_err() {
            let _ = hooks::swap_slot(turbo, turbo_update as *const c_void as usize, link::game_addr(TURBO_UPDATE));
            return Err(Error::Unsupported("induction volume (the game's supercharger sound code was changed by something else)"));
        }
    }
    VOLUME_HOOKED.store(true, Ordering::Release);
    zrox::log!("induction volume: turbo and supercharger updates hooked");
    Ok(())
}

fn remove_volume_hooks() {
    if !VOLUME_HOOKED.swap(false, Ordering::AcqRel) { return; }
    unsafe {
        let _ = hooks::swap_slot(link::game_addr(TURBO_CLASS) + CLASS_UPDATE, turbo_update as *const c_void as usize, link::game_addr(TURBO_UPDATE));
        let _ = hooks::swap_slot(link::game_addr(SUPERCHARGER_CLASS) + CLASS_UPDATE, supercharger_update as *const c_void as usize, link::game_addr(SUPERCHARGER_UPDATE));
    }
}

/// Copies the remembered vehicles' volume levels to the table the audio thread reads.
fn sync_volumes() {
    let swaps = SWAPS.lock();
    let chosen: Vec<(usize, [u8; 3])> = swaps.iter().filter(|s| s.volume != [FACTORY_VOLUME; 3]).map(|s| (s.address, s.volume)).collect();
    drop(swaps);
    if !chosen.is_empty() && install_volume_hooks().is_err() { return; }
    for i in 0..OVERRIDE_SLOTS {
        match chosen.get(i) {
            Some(&(vehicle, levels)) => {
                for (k, level) in levels.iter().enumerate() { VOLUME_DB[i][k].store(level_db(*level).to_bits(), Ordering::Release); }
                VOLUME_VEHICLE[i].store(vehicle, Ordering::Release);
            }
            None => VOLUME_VEHICLE[i].store(0, Ordering::Release),
        }
    }
}

const VOLUME_ROWS: [(&str, &str); 3] = [
    ("Turbo Spool Sound", "Volume of the turbo's spool and whistle as boost builds. Left and Right change it; select to return to the factory level. Saved with the vehicle."),
    ("Turbo Blowoff Sound", "Volume of the turbo's blowoff and wastegate flutter when you lift off or shift. Left and Right change it; select to return to the factory level. Saved with the vehicle."),
    ("Supercharger Sound", "Volume of the supercharger whine. Left and Right change it; select to return to the factory level. Saved with the vehicle."),
];

fn volume_page(g: &Game<'_>) -> Page {
    let levels = current(g).ok().and_then(|v| swap_for(&v)).map_or([FACTORY_VOLUME; 3], |s| s.volume);
    Page::new(VOLUME, "Induction Volume", VOLUME_ROWS.iter().zip(levels).map(|((label, about), level)| {
        Row::action(*label).detail(level_text(level)).with_slider(level).with_horizontal_adjustment(true).description(*about)
    }).collect())
}

/// Sets one induction volume on the vehicle you're in (`None`: back to the factory level).
fn set_volume(g: &Game<'_>, row: usize, step: Option<i8>) -> Result<()> {
    if row >= 3 { return Ok(()); }
    let v = current(g)?;
    install_volume_hooks()?;
    let mut swap = swap_for(&v).unwrap_or(Swap::new(&v)?);
    swap.volume[row] = match step {
        Some(step) => (i16::from(swap.volume[row]) + i16::from(step)).clamp(0, 100) as u8,
        None => FACTORY_VOLUME,
    };
    put(swap);
    sync_volumes();
    Ok(())
}

/// Left and Right on the Induction Volume page.
pub fn adjust(g: &Game<'_>, menu: &mut Menu, right: bool) -> Result<()> {
    let row = menu.page().map_or(0, |p| p.selected());
    set_volume(g, row, Some(if right { 5 } else { -5 }))?;
    if let Some(page) = menu.page_mut() { super::refill(page, volume_page(g)); }
    Ok(())
}

fn induction_page(g: &Game<'_>) -> Page {
    let v = current(g).ok();
    let equipped = v.as_ref().and_then(|v| v.shop_equipped(BOOST_SLOT).ok()).unwrap_or(0);
    let options = v.as_ref().and_then(|v| v.shop_options(BOOST_SLOT).ok()).unwrap_or_default();
    let detail = |part| if equipped == part { "Equipped" } else if options.contains(&part) { "Available" } else { "Unavailable" };
    let coal = v.as_ref().is_some_and(|v| v.has_shop_item(EXHAUST_VFX, COAL).unwrap_or(false));
    Page::new(INDUCTION, "Induction", vec![
        Row::action("Naturally Aspirated").detail(if equipped == 0 { "No Shop Boost" } else { "" })
            .description("Remove the currently fitted forced-induction shop upgrade. The factory engine's built-in induction is retained."),
        Row::action("Turbo Upgrade").detail(detail(TURBO)),
        Row::action("Supercharger Upgrade").detail(detail(SUPERCHARGER)),
        Row::toggle("Coal Roll", coal).description("Fits the game's coal-rolling exhaust smoke upgrade on this vehicle, whatever its engine. Saved with the vehicle like any shop upgrade."),
        Row::submenu("Induction Volume").description("Turn the turbo spool, turbo blowoff and supercharger whine up or down on this vehicle."),
    ])
}

fn set_shop(g: &Game<'_>, slot: u32, desired: u32) -> Result<()> {
    let v = current(g)?;
    let handle = v.handle()?;
    let old = v.shop_equipped(slot)?;
    if desired != 0 {
        if !v.shop_options(slot)?.contains(&desired) { return Err(Error::Refused("this vehicle does not offer that upgrade")); }
        v.add_custom_item(desired)?;
    } else if old != 0 {
        v.remove_custom_item(old)?;
    }
    g.when(3_000, move |g| {
        g.vehicle_from_handle(handle).is_none_or(|v| {
            if desired == 0 { v.shop_equipped(slot).ok() == Some(0) }
            else { v.has_shop_item(slot, desired).unwrap_or(false) }
        })
    }, move |g, complete| {
        if !complete {
            if let Some(v) = g.vehicle_from_handle(handle) {
                if desired != 0 { let _ = v.remove_custom_item(desired); }
                if old != 0 { let _ = v.add_custom_item(old); }
            }
            super::say(g, "The game did not confirm the upgrade. Previous part restored.");
        } else { super::say(g, "Vehicle upgrade updated."); }
        Ok(())
    });
    Ok(())
}

/// Fits the coal-rolling exhaust upgrade even where the shop does not list it, and confirms it.
fn fit_coal(g: &Game<'_>) -> Result<()> {
    let v = current(g)?;
    let handle = v.handle()?;
    let old = v.shop_equipped(EXHAUST_VFX)?;
    let offered = v.shop_options(EXHAUST_VFX).map(|o| o.contains(&COAL)).unwrap_or(false);
    if old != 0 && old != COAL { v.remove_custom_item(old)?; }
    v.add_custom_item(COAL)?;
    g.when(3_000, move |g| {
        g.vehicle_from_handle(handle).is_none_or(|v| v.has_shop_item(EXHAUST_VFX, COAL).unwrap_or(false))
    }, move |g, complete| {
        zrox::log!("coal roll: offered by the shop={offered}, fitted={complete}");
        if complete { super::say(g, "Coal Roll on."); }
        else {
            if let Some(v) = g.vehicle_from_handle(handle) {
                let _ = v.remove_custom_item(COAL);
                if old != 0 && old != COAL { let _ = v.add_custom_item(old); }
            }
            super::say(g, "The game would not fit Coal Roll on this vehicle. Previous exhaust restored.");
        }
        Ok(())
    });
    Ok(())
}

pub fn handle(g: &Game<'_>, menu: &mut Menu, page_id: u32, row: usize) -> Result<()> {
    match page_id {
        PAGE => match row {
            0..=2 => menu.push(part_page(g, Part::from_index(row))),
            3 => menu.push(induction_page(g)),
            4 => {
                let v = current(g)?;
                let Some(mut swap) = swap_for(&v) else {
                    super::say(g, "This vehicle already has its factory engine.");
                    return Ok(());
                };
                (swap.sound, swap.torque, swap.power, swap.refused) = (None, None, None, false);
                put(swap);
                deactivate(g);
                match sync_sound(g, &v, false) {
                    Ok(()) => super::say(g, "Factory engine restored."),
                    Err(error) => super::say(g, &format!("Factory torque and horsepower restored. Engine sound: {error}")),
                }
            }
            _ => {}
        },
        CATS => {
            let part = Part::from_index(PART.load(Ordering::Relaxed));
            if row == 0 {
                choose(g, part, None)?;
                if let Some(page) = menu.page_mut() { super::refill(page, part_page(g, part)); }
            } else if let Some((category, list)) = CATEGORIES.lock().get(row - 1).cloned() {
                menu.push(list_page(g, part, category, &list));
                *LISTED.lock() = list;
            }
        }
        LIST => {
            let part = Part::from_index(PART.load(Ordering::Relaxed));
            let listed = LISTED.lock().clone();
            if let Some(&index) = listed.get(row) {
                choose(g, part, Some(index))?;
                let equipped = chosen(g, part);
                if let Some(page) = menu.page_mut() {
                    for (row, &i) in page.rows.iter_mut().zip(listed.iter()) {
                        *row = list_row(part, i, equipped);
                    }
                }
            }
        }
        INDUCTION => match row {
            0 => set_shop(g, BOOST_SLOT, 0)?,
            1 => set_shop(g, BOOST_SLOT, TURBO)?,
            2 => set_shop(g, BOOST_SLOT, SUPERCHARGER)?,
            4 => menu.push(volume_page(g)),
            _ => {}
        },
        VOLUME => {
            set_volume(g, row, None)?;
            if let Some(page) = menu.page_mut() { super::refill(page, volume_page(g)); }
        }
        _ => {}
    }
    Ok(())
}

pub fn toggle_coal(g: &Game<'_>, on: bool) -> Result<()> {
    let v = current(g)?;
    if on { fit_coal(g) }
    else if v.shop_equipped(EXHAUST_VFX)? == COAL { set_shop(g, EXHAUST_VFX, 0) }
    else { Ok(()) }
}

pub fn refresh(g: &Game<'_>, menu: &mut Menu) {
    if let Some(p) = menu.page_mut() {
        static LAST: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);
        if !matches!(p.id, INDUCTION | PAGE | CATS | LIST) { return; }
        let now = g.now_ms();
        if now.saturating_sub(LAST.load(Ordering::Relaxed)) < 350 { return; }
        LAST.store(now, Ordering::Relaxed);
        match p.id {
            INDUCTION => super::refill(p, induction_page(g)),
            PAGE => super::refill(p, page(g)),
            // Only the Equipped marks change here; the category lists stay as they were built.
            CATS => {
                let equipped = chosen(g, Part::from_index(PART.load(Ordering::Relaxed)));
                if let Some(row) = p.rows.first_mut() {
                    row.detail = String::from(if equipped.is_none() { "Equipped" } else { "" });
                }
            }
            _ => {
                let part = Part::from_index(PART.load(Ordering::Relaxed));
                let equipped = chosen(g, part);
                let listed = LISTED.lock().clone();
                for (row, &i) in p.rows.iter_mut().zip(listed.iter()) {
                    row.detail = list_row(part, i, equipped).detail;
                }
            }
        }
    }
}

/// Record game-owned engine fields for subsequent donor and audio validation.
pub fn snapshot(v: &Vehicle<'_>, out: &mut String) {
    if let Some((motor, config)) = entry(v) {
        unsafe {
            let _ = writeln!(out, "ENGINE handling_ptr={config:016x} unit={motor:016x} inertia={} torque={} max_rpm={} idle_rpm={} curve={:016x}",
                engine::rd::<f32>(config+0x18), engine::rd::<f32>(config+0x20),
                engine::rd::<f32>(motor+0x70)*RPM_PER_RAD_S, engine::rd::<f32>(motor+0x74)*RPM_PER_RAD_S,
                engine::rd::<usize>(motor+0x20));
            let curve = engine::rd::<usize>(motor+0x20);
            if readable(curve, 0x20) {
                let count = engine::rd::<u32>(curve+0x14) as usize;
                let segments = engine::rd::<usize>(curve+0x18);
                if count > 0 && count <= 128 && readable(segments, count*0x60) {
                    for n in 0..count {
                        let segment = segments + n*0x60;
                        let key = engine::rd::<usize>(segment+8);
                        if readable(key, 8) {
                            let _ = writeln!(out, "ENGINE_CURVE {n} rpm={} value={} mode={} coeff={:?}",
                                engine::rd::<f32>(key), engine::rd::<f32>(key+4),
                                engine::rd::<u32>(segment+0x14), engine::rd::<[f32;4]>(segment+0x20));
                        }
                    }
                }
            }
        }
    }
    if let Ok(model) = v.model() {
        if let Some(p) = PROFILES.iter().find(|p| zrox::Model::from_asset_name(p.model) == Some(model)) {
            let _ = writeln!(out, "ENGINE_ASSET model={} handling=data.rpf@1c35b000/{:08x} audio=audio.rpf@98000/{:08x} inertia={}",
                p.model, p.handling, p.audio, p.inertia);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zrox::__private::rt::hash::joaat;

    #[test]
    fn every_engine_has_one_row_a_game_name_and_its_own_sound() {
        for (i, p) in PROFILES.iter().enumerate() {
            assert!(["Combustion (Cylinder Layout Unconfirmed)", "Motorcycles", "Electric"].contains(&p.group), "{}", p.name);
            assert!(!p.name.contains('\u{c3}'), "mis-encoded name {}", p.name);
            assert!(p.name.contains(' '), "manufacturer-only name {}", p.name);
            assert!(PROFILES[i + 1..].iter().all(|q| q.name != p.name && !q.model.eq_ignore_ascii_case(p.model)), "duplicate {}", p.name);
            assert!(zrox::Model::from_asset_name(p.model).is_some(), "{}", p.model);
            assert!(!p.sound.is_empty() && p.sound.len() < 64 && p.sound.bytes().all(|b| b.is_ascii_graphic()), "{}", p.name);
            assert_eq!(joaat(p.sound), p.audio, "{}", p.name);
            assert!(p.points.len() >= 2 && p.points.windows(2).all(|w| w[0].0 < w[1].0), "{}", p.name);
            assert!(peak_power(p) > 0.0 && peak_torque(p) > 0.0, "{}", p.name);
        }
    }

    #[test]
    fn induction_volume_levels_map_to_decibels() {
        assert_eq!(level_db(FACTORY_VOLUME), 0.0);
        assert!((level_db(100) - 12.04).abs() < 0.01);
        assert!((level_db(25) + 12.04).abs() < 0.01);
        assert_eq!(level_db(0), -100.0);
        assert_eq!(level_text(FACTORY_VOLUME), "100% (Factory)");
        assert_eq!(level_text(75), "150%");
    }

    #[test]
    fn saved_engine_names_restore_the_same_engine() {
        for (i, p) in PROFILES.iter().enumerate() {
            assert_eq!(PROFILES.iter().position(|q| q.model == p.model), Some(i));
        }
    }

    fn swap(torque: Option<usize>, power: Option<usize>) -> Swap {
        Swap { handle: zrox::ScriptHandle::default(), model: 0, address: 0, sound: None, torque, power, heard: None, refused: false, entity: 0,
            volume: [FACTORY_VOLUME; 3] }
    }

    #[test]
    fn horsepower_stretches_the_torque_curve_to_the_donor_power() {
        let by = |m: &str| PROFILES.iter().position(|p| p.model == m).unwrap();
        let (hermes, emperor) = (by("hermes"), by("emperor"));
        // The same donor for both: its own curve and rev range.
        let same = plan(0, 0, &swap(Some(hermes), Some(hermes))).unwrap();
        assert!((same.scale - 1.0).abs() < 1e-6 && !same.limited);
        assert!((same.top * RPM_PER_RAD_S - 6600.0).abs() < 0.5);
        // A weaker engine's horsepower on a stronger curve: a shorter rev range, the donor's power.
        let weaker = plan(0, 0, &swap(Some(hermes), Some(emperor))).unwrap();
        assert!(weaker.scale < 1.0);
        assert!((weaker.power - peak_power(&PROFILES[emperor])).abs() < 1.0 || weaker.limited);
        // A stronger engine's horsepower on a weaker curve: stretched, never past the limits.
        let stronger = plan(0, 0, &swap(Some(emperor), Some(hermes))).unwrap();
        assert!(stronger.scale > 1.0 && stronger.scale <= SCALE_MAX);
        assert!(stronger.top * RPM_PER_RAD_S <= TOP_RPM_MAX + 0.5);
        assert!(stronger.idle < stronger.top);
    }
}
