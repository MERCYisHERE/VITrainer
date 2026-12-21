//! Adaptive First Person: in a vehicle's first-person view, the character looks toward where the
//! vehicle is travelling while it slides (drifting, sliding out), instead of straight ahead.
//!
//! Each frame the slide angle is the angle between the vehicle's direction of travel and the way
//! it points, from its velocity along its own forward and right axes. Past a small slide the
//! game's own first-person view is turned toward it, eased in and out, and handed back when the
//! slide ends. Turning the view yourself (look stick or mouse) takes over; 1.5 seconds after you
//! let go it takes the view back.
//!
//! First person is recognised by the game's active gameplay camera being its first-person camera,
//! or by the rendered camera being within a short distance of the player (a third-person camera
//! sits metres behind the vehicle); either is enough. The game's own first-person check only
//! counts its on-foot use. A frame where neither holds changes nothing; only a longer gap eases
//! the turn away.
//!
//! The view is turned where the game's first-person camera builds its frame (class slot 0xc8,
//! which writes the camera's right, forward and up rows from its look direction each update):
//! after the game's own build, the rows are turned about the camera's up axis by the wanted
//! angle. The game's look state is never changed, so nothing builds up, and the turn is eased on
//! every rendered frame, not just every script frame. Whether the turn reaches the screen is
//! checked once against the rendered camera; if it doesn't, the look input is used instead (as if
//! the look stick were pushed, steered until the view reaches the wanted angle).
use alloc::string::String;
use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use zrox::{Flow, Game, Vec3, controls};
use zrox::__private::rt::{command::Args, engine, hooks, link, sys};

static ON: AtomicBool = AtomicBool::new(true);
const KEY: &str = "cam_adaptive_fp";
/// Feeds a value into a control for the game's next input update (pad, control, value).
const SET_CONTROL: &str = "PAD::SET_CONTROL_VALUE_NEXT_FRAME";
/// The gameplay camera director; its active camera is at +0x910.
const DIRECTOR: u32 = 0x099f_ece8;
const DIRECTOR_CAMERA: usize = 0x910;
/// The rendered camera within this distance (m) of the player also means first person.
const FIRST_PERSON_RANGE: f32 = 1.6;
/// Out of first person (or the sample failing) for this long (ms) before the turn eases away,
/// and this long before it is dropped; shorter gaps leave it exactly as it is.
const HOLD_MS: u64 = 250;
const DROP_MS: u64 = 1000;
/// The slide fades in over this many degrees past the start angle, so small wiggles keep the
/// view straight.
const FADE_SPAN: f32 = 8.0;
/// Look input above this means you are turning the view yourself.
const LOOK_INPUT: f32 = 0.15;

/// A setting of the Adaptive First Person page: its saved key, its range and step, its
/// original value, and how it reads.
pub struct Setting {
    key: &'static str,
    pub label: &'static str,
    min: f32,
    max: f32,
    step: f32,
    default: f32,
    unit: Unit,
    pub help: &'static str,
}

#[derive(Clone, Copy)]
enum Unit { Degrees, Percent, Rate, KmhFromMs, Seconds }

/// The settings, in page order. Their values are read every frame through [`get`].
pub const SETTINGS: [Setting; 9] = [
    Setting { key: "cam_afp_max_look", label: "Look Range", min: 15.0, max: 90.0, step: 5.0, default: 75.0, unit: Unit::Degrees,
        help: "D-pad Left / Right: how far left and right your character can look." },
    Setting { key: "cam_afp_amount", label: "Look Amount", min: 25.0, max: 150.0, step: 5.0, default: 100.0, unit: Unit::Percent,
        help: "D-pad Left / Right: how much of the slide the view follows. 100% looks straight down the way the car is travelling; less looks part of the way, more looks past it." },
    Setting { key: "cam_afp_follow", label: "Turn Speed", min: 1.0, max: 20.0, step: 1.0, default: 6.0, unit: Unit::Rate,
        help: "D-pad Left / Right: how fast the view turns toward the slide as it grows." },
    Setting { key: "cam_afp_return", label: "Return Speed", min: 1.0, max: 20.0, step: 1.0, default: 4.0, unit: Unit::Rate,
        help: "D-pad Left / Right: how fast the view comes back ahead as the car straightens out." },
    Setting { key: "cam_afp_smoothing", label: "Response", min: 2.0, max: 30.0, step: 1.0, default: 12.0, unit: Unit::Rate,
        help: "D-pad Left / Right: how quickly it reacts to changes in the slide. Lower is smoother and calmer, higher is snappier." },
    Setting { key: "cam_afp_start", label: "Start Angle", min: 0.0, max: 30.0, step: 1.0, default: 4.0, unit: Unit::Degrees,
        help: "D-pad Left / Right: how far the car has to slide before the view starts to turn, so small wiggles keep it straight." },
    Setting { key: "cam_afp_min_speed", label: "Minimum Speed", min: 0.0, max: 20.0, step: 1.0, default: 4.0, unit: Unit::KmhFromMs,
        help: "D-pad Left / Right: below this speed the view stays straight ahead." },
    Setting { key: "cam_afp_give_up", label: "Spin Cut-Off", min: 60.0, max: 170.0, step: 10.0, default: 120.0, unit: Unit::Degrees,
        help: "D-pad Left / Right: past this slide angle the car is spinning or going backward, and the view looks ahead again." },
    Setting { key: "cam_afp_hand_back", label: "Hand Back Delay", min: 0.5, max: 5.0, step: 0.5, default: 1.5, unit: Unit::Seconds,
        help: "D-pad Left / Right: after you turn the view yourself, how long before it takes over again." },
];
pub const LOOK_RANGE: usize = 0;
const AMOUNT: usize = 1;
const FOLLOW: usize = 2;
const RETURN: usize = 3;
const SMOOTHING: usize = 4;
const START: usize = 5;
const MIN_SPEED: usize = 6;
const GIVE_UP: usize = 7;
const HAND_BACK: usize = 8;
/// How fast the view gets out of your way when you take it, and away when first person ends
/// (per second).
const YIELD: f32 = 12.0;

static VALUES: [AtomicU32; 9] = [const { AtomicU32::new(0) }; 9];

/// A setting's value (its original until loaded or changed).
pub fn get(i: usize) -> f32 {
    let bits = VALUES[i].load(Ordering::Relaxed);
    if bits == 0 { SETTINGS[i].default } else { f32::from_bits(bits) }
}

fn put(i: usize, value: f32) {
    // 0.0 is stored as -0.0 so a zero setting isn't read back as "not set".
    let value = value.clamp(SETTINGS[i].min, SETTINGS[i].max);
    VALUES[i].store(if value == 0.0 { (-0.0f32).to_bits() } else { value.to_bits() }, Ordering::Relaxed);
}

/// A setting one step left or right, saved.
pub fn adjust(g: &Game<'_>, i: usize, right: bool) {
    let s = &SETTINGS[i];
    let steps = libm::roundf((get(i) - s.min) / s.step) + if right { 1.0 } else { -1.0 };
    put(i, s.min + steps * s.step);
    let _ = g.store().set(s.key, get(i));
}

/// Every setting back to its original value.
pub fn reset(g: &Game<'_>) {
    for (i, s) in SETTINGS.iter().enumerate() {
        VALUES[i].store(0, Ordering::Relaxed);
        let _ = g.store().remove(s.key);
    }
}

/// Where a setting sits in its range (for the row's slider).
pub fn percent(i: usize) -> u8 {
    let s = &SETTINGS[i];
    (((get(i) - s.min) / (s.max - s.min)).clamp(0.0, 1.0) * 100.0) as u8
}

/// A setting as the page shows it.
pub fn detail(i: usize) -> String {
    let v = get(i);
    let text = match SETTINGS[i].unit {
        Unit::Degrees => alloc::format!("{v:.0}°"),
        Unit::Percent => alloc::format!("{v:.0}%"),
        Unit::Rate => alloc::format!("{v:.0}"),
        Unit::KmhFromMs => alloc::format!("{:.0} km/h", v * 3.6),
        Unit::Seconds => alloc::format!("{v:.1} s"),
    };
    if (v - SETTINGS[i].default).abs() < 1e-4 { alloc::format!("{text} (Default)") } else { text }
}
/// The turn has to show up on the rendered camera within this long (ms) of being at least
/// [`CHECK_ANGLE`] degrees, by at least half of it.
const CHECK_MS: u64 = 800;
const CHECK_ANGLE: f32 = 12.0;
/// Look input per degree still to turn, when steering by look input; the game ignores small
/// stick values, so any input fed is at least [`LOOK_MIN`], and none within [`ON_TARGET`] degrees.
const LOOK_GAIN: f32 = 1.0 / 12.0;
const LOOK_MIN: f32 = 0.22;
const ON_TARGET: f32 = 1.0;
/// A view turned this far (degrees) past the look range is never steered further out when using
/// look input.
const TOO_FAR_MARGIN: f32 = 20.0;
/// The game's first-person camera class (its vtable) and its frame build (slot 0xc8), which
/// writes the frame's right, forward and up rows at +0x20, +0x30 and +0x40.
const FIRST_PERSON_CLASS: u32 = 0x065b_5f10;
const FRAME_SLOT: usize = 0xc8;
const FRAME_BUILD: u32 = 0x0420_c260;
const FRAME_RIGHT: usize = 0x20;
const FRAME_FORWARD: usize = 0x30;
const FRAME_UP: usize = 0x40;

pub fn on() -> bool { ON.load(Ordering::Relaxed) }

/// On by default; the settings as saved.
pub fn load(g: &Game<'_>) {
    ON.store(g.store().get_bool(KEY).unwrap_or(true), Ordering::Relaxed);
    for (i, s) in SETTINGS.iter().enumerate() {
        if let Some(v) = g.store().get_f64(s.key).map(|v| v as f32).filter(|v| v.is_finite()) {
            put(i, v);
        }
    }
}

pub fn set(g: &Game<'_>, on: bool) {
    ON.store(on, Ordering::Relaxed);
    let _ = g.store().set(KEY, on);
}

fn wrap(mut degrees: f32) -> f32 {
    while degrees > 180.0 { degrees -= 360.0; }
    while degrees < -180.0 { degrees += 360.0; }
    degrees
}

fn distance(a: Vec3, b: Vec3) -> f32 {
    let (x, y, z) = (a.x - b.x, a.y - b.y, a.z - b.z);
    libm::sqrtf(x * x + y * y + z * z)
}

/// Whether the game's active gameplay camera is its first-person camera (the class seen in
/// first-person driving, with VODKA's or the Native First Person plugin's first person alike).
fn first_person_camera() -> bool {
    let director = unsafe { engine::rd::<usize>(link::game_addr(DIRECTOR)) };
    if director == 0 || !engine::plausible(director) { return false; }
    let camera = unsafe { engine::rd::<usize>(director + DIRECTOR_CAMERA) };
    camera != 0 && engine::plausible(camera)
        && unsafe { engine::rd::<usize>(camera) } == link::game_addr(FIRST_PERSON_CLASS)
}

/// What the frame needs: the slide angle (degrees, left positive, 0 when not sliding) and how far
/// the rendered view is turned from the vehicle's heading. `None` unless you're in a vehicle in
/// first person.
fn sample(g: &Game<'_>) -> Option<(f32, f32)> {
    let player = g.player().ok()?;
    let vehicle = player.vehicle().ok()??;
    let view = g.rendered_camera();
    if !first_person_camera() && distance(view.position, player.entity().position().ok()?) > FIRST_PERSON_RANGE { return None; }
    let entity = vehicle.entity();
    // Both headings are in radians.
    let turned = wrap((view.rotation.yaw - entity.rotation().ok()?.yaw).to_degrees());
    let velocity = entity.velocity().ok()?;
    let [right, forward, _] = entity.basis().ok()?;
    let along = velocity.x * forward.x + velocity.y * forward.y;
    let across = velocity.x * right.x + velocity.y * right.y;
    if libm::sqrtf(along * along + across * across) < get(MIN_SPEED) { return Some((0.0, turned)); }
    let angle = libm::atan2f(-across, along).to_degrees();
    if angle.abs() > get(GIVE_UP) { return Some((0.0, turned)); }
    let fade = ((angle.abs() - get(START)) / FADE_SPAN).clamp(0.0, 1.0);
    let max_look = get(LOOK_RANGE);
    Some(((angle * fade * get(AMOUNT) / 100.0).clamp(-max_look, max_look), turned))
}

// --- Turning the view in the camera's frame build ---------------------------------------------

/// The wanted turn and how fast to ease to it (f32 bits: radians, per second), set by the script
/// tick; the turn now on screen (radians) and when it was last eased (microseconds).
static WANTED: AtomicU32 = AtomicU32::new(0);
static EASE: AtomicU32 = AtomicU32::new(0);
static SHOWN: AtomicU32 = AtomicU32::new(0);
static EASED_AT: AtomicU64 = AtomicU64::new(0);
static FRAME_HOOKED: AtomicBool = AtomicBool::new(false);

fn shown() -> f32 { f32::from_bits(SHOWN.load(Ordering::Relaxed)) }

fn want(radians: f32, rate: f32) {
    WANTED.store(radians.to_bits(), Ordering::Relaxed);
    EASE.store(rate.to_bits(), Ordering::Relaxed);
}

unsafe fn row(at: usize) -> [f32; 3] { [engine::rd::<f32>(at), engine::rd::<f32>(at + 4), engine::rd::<f32>(at + 8)] }

unsafe fn put_row(at: usize, v: [f32; 3]) {
    for (k, x) in v.iter().enumerate() { core::ptr::write_volatile((at + 4 * k) as *mut f32, *x); }
}

/// `v` turned by `angle` (cos, sin) about the unit axis `k`, for `v` at right angles to `k`.
fn turn(v: [f32; 3], k: [f32; 3], cos: f32, sin: f32) -> [f32; 3] {
    let c = [k[1] * v[2] - k[2] * v[1], k[2] * v[0] - k[0] * v[2], k[0] * v[1] - k[1] * v[0]];
    [v[0] * cos + c[0] * sin, v[1] * cos + c[1] * sin, v[2] * cos + c[2] * sin]
}

/// The first-person camera's frame build, then the frame turned about its own up axis by the
/// eased turn (left positive).
unsafe extern "C" fn frame_build(camera: usize, a: usize, b: usize, c: usize) -> u8 {
    let original: extern "C" fn(usize, usize, usize, usize) -> u8 = core::mem::transmute(link::game_addr(FRAME_BUILD));
    let built = original(camera, a, b, c);
    let now = sys::now_us();
    let last = EASED_AT.swap(now, Ordering::Relaxed);
    let dt = if last == 0 { 0.0 } else { (now.saturating_sub(last) as f32 / 1.0e6).min(0.1) };
    let wanted = f32::from_bits(WANTED.load(Ordering::Relaxed));
    let rate = f32::from_bits(EASE.load(Ordering::Relaxed));
    let mut angle = shown();
    angle += (wanted - angle) * (1.0 - libm::expf(-rate * dt));
    if angle.abs() < 1.0e-4 && wanted == 0.0 { angle = 0.0; }
    SHOWN.store(angle.to_bits(), Ordering::Relaxed);
    if angle != 0.0 {
        let up = row(camera + FRAME_UP);
        let (sin, cos) = (libm::sinf(angle), libm::cosf(angle));
        put_row(camera + FRAME_RIGHT, turn(row(camera + FRAME_RIGHT), up, cos, sin));
        put_row(camera + FRAME_FORWARD, turn(row(camera + FRAME_FORWARD), up, cos, sin));
    }
    built
}

fn hook_frame() -> bool {
    if FRAME_HOOKED.load(Ordering::Acquire) { return true; }
    if link::game_timestamp() != 0x6af7_83d4 { return false; }
    let slot = link::game_addr(FIRST_PERSON_CLASS) + FRAME_SLOT;
    match unsafe { hooks::swap_slot(slot, link::game_addr(FRAME_BUILD), frame_build as *const c_void as usize) } {
        Ok(()) => { FRAME_HOOKED.store(true, Ordering::Release); true }
        Err(error) => { zrox::log!("adaptive first person: the first-person camera's frame build couldn't be hooked: {error}"); false }
    }
}

pub fn unload() {
    if !FRAME_HOOKED.swap(false, Ordering::AcqRel) { return; }
    let slot = link::game_addr(FIRST_PERSON_CLASS) + FRAME_SLOT;
    let _ = unsafe { hooks::swap_slot(slot, frame_build as *const c_void as usize, link::game_addr(FRAME_BUILD)) };
}

// --- Turning the view by look input (fallback) -------------------------------------------------

fn feed_look(value: f32) -> bool {
    let mut args = Args::new();
    args.i32(0).u32(controls::LOOK_LR.hash()).f32(value);
    zrox::core_plugin::call_native(SET_CONTROL, &args).is_some()
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Way { Frame, LookInput }

pub fn start(g: &Game<'_>) {
    let mut last_ms = 0u64;
    // The smoothed slide angle (degrees).
    let mut slide = 0.0f32;
    // The way in use, whether it is proven, and the check under way: since when, and the view's
    // turn when it started.
    let mut way = Some(Way::Frame);
    let mut proven = false;
    let mut check_since = 0u64;
    let mut check_from = 0.0f32;
    // Until when you have the view; the look input fed this frame and last (look-input way).
    let mut yours_until = 0u64;
    let mut fed = 0.0f32;
    let mut fed_before = 0.0f32;
    let mut look = 0.0f32;
    let mut direction = -1.0f32;
    let mut flipped = false;
    let mut logged = false;
    let mut missing_since = 0u64;
    g.every(0, move |g| {
        let now = g.now_ms();
        let dt = if last_ms == 0 { 0.0 } else { ((now - last_ms) as f32 / 1000.0).min(0.1) };
        last_ms = now;
        let Some(current) = way else { return Ok(Flow::Continue) };
        // Look input unlike what was fed (this frame and last: the game reads it a frame later) is yours.
        let input = controls::value(g, controls::LOOK_LR);
        if (input - fed).abs() > LOOK_INPUT && (input - fed_before).abs() > LOOK_INPUT { yours_until = now + (get(HAND_BACK) * 1000.0) as u64; }
        fed_before = fed;
        let seen = if on() { sample(g) } else { None };
        let Some((raw_slide, turned)) = seen else {
            // Off, not in first person, or on foot. A brief gap leaves the turn exactly as it
            // is; a longer one eases it away, then drops it.
            if missing_since == 0 { missing_since = now; }
            if !on() || now - missing_since >= HOLD_MS { want(0.0, YIELD); }
            if now - missing_since >= DROP_MS {
                slide = 0.0;
                SHOWN.store(0, Ordering::Relaxed);
            }
            fed = 0.0;
            look = 0.0;
            check_since = 0;
            return Ok(Flow::Continue);
        };
        missing_since = 0;
        if !logged {
            logged = true;
            zrox::log!("adaptive first person: first-person driving seen");
        }
        slide += (raw_slide - slide) * (1.0 - libm::expf(-get(SMOOTHING) * dt));
        let yours = now < yours_until;
        let target = if yours || raw_slide == 0.0 && slide.abs() < 0.5 { 0.0 } else { slide };
        match current {
            Way::Frame => {
                if !hook_frame() { way = Some(Way::LookInput); return Ok(Flow::Continue); }
                let rate = if yours { YIELD } else if target.abs() > shown().to_degrees().abs() { get(FOLLOW) } else { get(RETURN) };
                want(target.to_radians(), rate);
                let showing = shown().to_degrees();
                // While the turn is first being checked, a view far past it in the same direction
                // means the turn is building up instead of being applied once: stop for good. Any
                // other wide view (looking round in the menu, a scripted camera) isn't the turn's.
                if !proven && !yours && showing.abs() >= CHECK_ANGLE && turned * showing.signum() > get(LOOK_RANGE) + 40.0 {
                    zrox::log!("adaptive first person: the view went {turned:.0} degrees round with a {showing:.0} degree turn; stopping");
                    want(0.0, YIELD);
                    SHOWN.store(0, Ordering::Relaxed);
                    unload();
                    way = None;
                    return Ok(Flow::Continue);
                }
                // Check once that the turn reaches the screen.
                if !proven && !yours && showing.abs() >= CHECK_ANGLE {
                    if check_since == 0 { check_since = now; check_from = turned - showing; }
                    let moved = (turned - check_from) * showing.signum();
                    if moved >= showing.abs() * 0.5 {
                        proven = true;
                        zrox::log!("adaptive first person: turning the camera frame turns the view (turn {showing:.0}, view {turned:.0} degrees off the car)");
                    } else if now - check_since > CHECK_MS {
                        zrox::log!("adaptive first person: turning the camera frame didn't reach the screen (turn {showing:.0}, view {turned:.0}); using look input");
                        want(0.0, YIELD);
                        SHOWN.store(0, Ordering::Relaxed);
                        unload();
                        way = Some(Way::LookInput);
                        proven = false;
                        check_since = 0;
                    }
                } else if showing.abs() < CHECK_ANGLE { check_since = 0; }
            }
            Way::LookInput => {
                if yours || (target == 0.0 && look.abs() < 0.5 && turned.abs() < 3.0) {
                    look = 0.0;
                    fed = 0.0;
                    return Ok(Flow::Continue);
                }
                let rate = if target.abs() > look.abs() { get(FOLLOW) } else { get(RETURN) };
                look += (target - look) * (1.0 - libm::expf(-rate * dt));
                let wanted = if turned.abs() > get(LOOK_RANGE) + TOO_FAR_MARGIN { 0.0 } else { look };
                let error = wanted - turned;
                let push = if error.abs() < ON_TARGET { 0.0 } else { (error.abs() * LOOK_GAIN).clamp(LOOK_MIN, 1.0) };
                fed = direction * error.signum() * push;
                if !feed_look(fed) && zrox::core_plugin::native_hash(SET_CONTROL).is_none() {
                    zrox::log!("adaptive first person: no way to turn the view in this build; it stays off");
                    way = None;
                    return Ok(Flow::Continue);
                }
                if !proven && look.abs() >= CHECK_ANGLE {
                    if check_since == 0 { check_since = now; check_from = turned; }
                    let moved = (turned - check_from) * look.signum();
                    if moved >= 8.0 { proven = true; }
                    else if !flipped && moved <= -8.0 { flipped = true; direction = -direction; check_since = 0; }
                }
            }
        }
        Ok(Flow::Continue)
    });
}
