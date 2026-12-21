//! Realistic Steering Wheel: cars' steering wheels turn 540 degrees lock to lock (270 each way, as
//! in Forza Horizon) instead of the game's 270.
//!
//! The game turns a vehicle part through one function (vehicle, part, axis, angle in radians,
//! reset, ...), 0x528a820. A car's steering wheel is part 0x80 ("steeringwheel"), turned about
//! axis 4 up to 135 degrees each way (measured in game); motorcycle handlebars are the same part
//! about axis 3 and are left alone. With the setting on, the car's wheel angle is doubled on its
//! way in. Only the wheel model turns further: steering, handling and the driver's arm animation
//! are the game's own.
use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use zrox::Game;
use zrox::__private::rt::{hooks, link};

static ON: AtomicBool = AtomicBool::new(true);
const KEY: &str = "cam_realistic_wheel";
const ROTATE_PART: u32 = 0x0528_a820;
const ROTATE_PART_HEAD: [u8; 16] = [0x48,0x8b,0x41,0x20,0x89,0xd2,0x48,0x8b,0x80,0xf8,0x00,0x00,0x00,0x48,0x8b,0x00];
/// The steering wheel part and the axis cars turn it about.
const STEERING_WHEEL: u32 = 0x80;
const CAR_WHEEL_AXIS: u32 = 4;
/// 540 degrees lock to lock against the game's 270.
const SCALE: f32 = 2.0;

static ORIGINAL: AtomicUsize = AtomicUsize::new(0);
static PATCH: zrox::host::Mutex<Option<u128>> = zrox::host::Mutex::new(None);

pub fn on() -> bool { ON.load(Ordering::Relaxed) }

pub fn set(g: &Game<'_>, on: bool) {
    ON.store(on, Ordering::Relaxed);
    let _ = g.store().set(KEY, on);
}

unsafe extern "C" fn rotate_part(vehicle: usize, part: u32, axis: u32, angle: f32, reset: u8, a: usize, b: u8) -> usize {
    let angle = if part == STEERING_WHEEL && axis == CAR_WHEEL_AXIS && on() { angle * SCALE } else { angle };
    let original: extern "C" fn(usize, u32, u32, f32, u8, usize, u8) -> usize = core::mem::transmute(ORIGINAL.load(Ordering::Acquire));
    original(vehicle, part, axis, angle, reset, a, b)
}

/// On by default.
pub fn start(g: &Game<'_>) {
    ON.store(g.store().get_bool(KEY).unwrap_or(true), Ordering::Relaxed);
    if link::game_timestamp() != 0x6af7_83d4 { return; }
    match crate::engine_swap::detour(link::game_addr(ROTATE_PART), ROTATE_PART_HEAD, 16, rotate_part as *const c_void as usize) {
        Ok((relay, bytes)) => { ORIGINAL.store(relay, Ordering::Release); *PATCH.lock() = Some(bytes); }
        Err(error) => zrox::log!("realistic steering wheel: the game's part rotation couldn't be hooked: {error}"),
    }
}

pub fn unload() {
    if let Some(bytes) = PATCH.lock().take() {
        let _ = unsafe { hooks::swap_code_u128(link::game_addr(ROTATE_PART), bytes, u128::from_le_bytes(ROTATE_PART_HEAD)) };
    }
}
