//! The game's control actions: what the player's controller (or keyboard and mouse) is doing,
//! in the game's own terms (jump, attack, aim, move...), whatever the bindings are.
//!
//! A [`Control`] is the hash of the action's name, e.g. `control!("INPUT_JUMP")`. Reads reflect
//! the game's last input update; "just pressed" and "just released" compare it with the update
//! before, so a hook call can miss a short tap between two of Z-ROX's calls: prefer [`pressed`]
//! polled from an `every` timer, or Z-ROX's own key bindings, for reliable presses.
//!
//! ```ignore
//! use zrox::controls::{self, Control};
//! const JUMP: Control = zrox::control!("INPUT_JUMP");
//! if controls::pressed(g, JUMP) { zrox::log!("jump held, stick x {}", controls::value(g, controls::MOVE_LR)); }
//! ```

use zrox_rt::command::{self as raw, Args};
use zrox_rt::layout::game as cmd;
use zrox_rt::layout::Command;

use crate::Game;

/// A control action, by the hash of its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Control(u32);

impl Control {
    /// The control action with this name (case-insensitive), e.g. `"INPUT_JUMP"`.
    pub const fn named(name: &str) -> Control {
        Control(zrox_rt::hash::joaat(name))
    }
    pub const fn from_hash(hash: u32) -> Control {
        Control(hash)
    }
    pub const fn hash(self) -> u32 {
        self.0
    }
}

/// A [`Control`] by name, hashed at compile time: `control!("INPUT_JUMP")`.
#[macro_export]
macro_rules! control {
    ($name:literal) => {{
        const C: $crate::controls::Control = $crate::controls::Control::named($name);
        C
    }};
}

/// Common control actions (all in the game's tables).
pub const JUMP: Control = Control::named("INPUT_JUMP");
pub const SPRINT: Control = Control::named("INPUT_SPRINT");
pub const ATTACK: Control = Control::named("INPUT_ATTACK");
pub const AIM: Control = Control::named("INPUT_AIM");
pub const RELOAD: Control = Control::named("INPUT_RELOAD");
pub const DUCK: Control = Control::named("INPUT_DUCK");
pub const COVER: Control = Control::named("INPUT_COVER");
pub const ENTER: Control = Control::named("INPUT_ENTER");
pub const CONTEXT: Control = Control::named("INPUT_CONTEXT");
pub const PHONE: Control = Control::named("INPUT_PHONE");
/// Movement stick, left/right (-1.0 left to 1.0 right).
pub const MOVE_LR: Control = Control::named("INPUT_MOVE_LR");
/// Movement stick, up/down (-1.0 up/forward, 1.0 down/back).
pub const MOVE_UD: Control = Control::named("INPUT_MOVE_UD");
/// Camera stick, left/right.
pub const LOOK_LR: Control = Control::named("INPUT_LOOK_LR");
/// Camera stick, up/down.
pub const LOOK_UD: Control = Control::named("INPUT_LOOK_UD");
pub const VEH_ACCELERATE: Control = Control::named("INPUT_VEH_ACCELERATE");
pub const FRONTEND_ACCEPT: Control = Control::named("INPUT_FRONTEND_ACCEPT");
pub const FRONTEND_PAUSE: Control = Control::named("INPUT_FRONTEND_PAUSE");

/// The player's controls (pad 0).
const PAD: i32 = 0;

fn query(c: &Command, control: Control) -> raw::Results {
    let mut a = Args::new();
    a.i32(PAD).u32(control.0);
    // SAFETY: every control query takes (i32 pad, u32 control) and writes one slot.
    unsafe { raw::call(c, &a, 1) }
}

/// Whether the control is held, for the runtime (no [`Game`] at hand).
pub(crate) fn held_raw(control: Control) -> bool {
    query(&cmd::IS_CONTROL_PRESSED, control).bool()
}

/// Whether the control is held.
pub fn pressed(_: &Game<'_>, control: Control) -> bool {
    query(&cmd::IS_CONTROL_PRESSED, control).bool()
}

/// Whether the control is up.
pub fn released(_: &Game<'_>, control: Control) -> bool {
    query(&cmd::IS_CONTROL_RELEASED, control).bool()
}

/// Whether the control went down in the game's last input update.
pub fn just_pressed(_: &Game<'_>, control: Control) -> bool {
    query(&cmd::IS_CONTROL_JUST_PRESSED, control).bool()
}

/// Whether the control went up in the game's last input update.
pub fn just_released(_: &Game<'_>, control: Control) -> bool {
    query(&cmd::IS_CONTROL_JUST_RELEASED, control).bool()
}

/// The control's value: -1.0 to 1.0 for sticks, 0.0 to 1.0 for buttons and triggers.
pub fn value(_: &Game<'_>, control: Control) -> f32 {
    query(&cmd::GET_CONTROL_NORMAL, control).f32()
}

/// The control's raw value, not clamped (mouse movement can exceed 1.0).
pub fn raw_value(_: &Game<'_>, control: Control) -> f32 {
    query(&cmd::GET_CONTROL_UNBOUND_NORMAL, control).f32()
}

/// Disables the control action for the game's current input update: it reads as up and does
/// nothing. The game clears the disable at its next update (measured: within 150 ms), which is how
/// its own scripts use it, every frame. Z-ROX's code runs a few times a second, not every frame, so
/// it can't hold a control disabled; this is for blocking one press at the moment you check it.
pub fn disable(_: &Game<'_>, control: Control) {
    let mut a = Args::new();
    a.i32(PAD).u32(control.0).bool(false);
    // SAFETY: (i32 pad, u32 control, bool).
    unsafe { raw::call(&cmd::DISABLE_CONTROL_ACTION, &a, 0) };
}

/// Like [`disable`], but also disables related actions bound to the same input (`disableRelatedActions = true`).
pub fn disable_with_related(_: &Game<'_>, control: Control) {
    disable_with_related_raw(control);
}

/// Thread-safe internal helper: `DISABLE_CONTROL_ACTION` takes its own engine locks (`0x144BC94F0`
/// / `0x14198C8A0`), so the runtime can call it on every hook tick (~30 Hz) across worker threads
/// to keep menu-conflicting controls (Up/phone, Esc/map) continuously blocked without gaps.
pub(crate) fn disable_with_related_raw(control: Control) {
    let mut a = Args::new();
    a.i32(PAD).u32(control.0).bool(true);
    // SAFETY: (i32 pad, u32 control, bool); verified lock-protected in the game.
    unsafe { raw::call(&cmd::DISABLE_CONTROL_ACTION, &a, 0) };
}

/// Thread-safe internal helper: like [`disable`], for the runtime (no [`Game`] at hand). Only the
/// action itself: the menu uses this, because the related-actions form also blocks whatever shares
/// an input with the action, and the frontend directions share the left stick with walking and
/// steering.
pub(crate) fn disable_raw(control: Control) {
    let mut a = Args::new();
    a.i32(PAD).u32(control.0).bool(false);
    // SAFETY: (i32 pad, u32 control, bool); verified lock-protected in the game.
    unsafe { raw::call(&cmd::DISABLE_CONTROL_ACTION, &a, 0) };
}

/// Enables a disabled control action again.
pub fn enable(_: &Game<'_>, control: Control) {
    let mut a = Args::new();
    a.i32(PAD).u32(control.0);
    // SAFETY: (i32 pad, u32 control).
    unsafe { raw::call(&cmd::ENABLE_CONTROL_ACTION, &a, 0) };
}

/// Raw analog axes and digital buttons read directly from the host's XInput controller,
/// bypassing game control-disable flags and working even while the trainer menu is open.
#[derive(Clone, Copy, Debug, Default)]
pub struct PadAxes {
    /// Left stick X (-1.0 left .. +1.0 right).
    pub lx: f32,
    /// Left stick Y (-1.0 down/back .. +1.0 up/forward).
    pub ly: f32,
    /// Right stick X (-1.0 left .. +1.0 right).
    pub rx: f32,
    /// Right stick Y (-1.0 down .. +1.0 up).
    pub ry: f32,
    /// Left trigger (0.0 .. 1.0).
    pub lt: f32,
    /// Right trigger (0.0 .. 1.0).
    pub rt: f32,
    /// Raw XInput `wButtons` bitmask (`0x0040` = LS, `0x0080` = RS, `0x0100` = LB, `0x0200` = RB).
    pub buttons: u16,
}

fn deadzone_stick(raw: i16, dz: f32) -> f32 {
    let v = (f32::from(raw) / 32767.0).clamp(-1.0, 1.0);
    let a = v.abs();
    if a <= dz {
        0.0
    } else {
        v.signum() * ((a - dz) / (1.0 - dz))
    }
}

fn deadzone_trigger(raw: u8, dz: f32) -> f32 {
    let v = f32::from(raw) / 255.0;
    if v <= dz { 0.0 } else { (v - dz) / (1.0 - dz) }
}

/// Reads the first active XInput controller's raw sticks, triggers and buttons directly from Windows
/// (via `vise_xinput_get_raw_state` / `XInputGetState`), so features like Fly and Free Camera stay
/// responsive on a controller even when game movement controls are disabled or the menu is open.
pub fn host_pad_axes() -> Option<PadAxes> {
    use core::sync::atomic::{AtomicUsize, Ordering};
    type GetState = unsafe extern "system" fn(u32, *mut XInputState) -> u32;
    #[repr(C)]
    #[derive(Default)]
    struct XInputState {
        packet: u32,
        buttons: u16,
        left_trigger: u8,
        right_trigger: u8,
        thumbs: [i16; 4],
    }
    static FUNC: AtomicUsize = AtomicUsize::new(0);
    let mut addr = FUNC.load(Ordering::Acquire);
    if addr == 0 {
        let found = unsafe { zrox_rt::win32::resolve_proc("xinput1_4.dll", "vise_xinput_get_raw_state") }
            .or_else(|| unsafe { zrox_rt::win32::resolve_proc("vise_core.dll", "vise_xinput_get_raw_state") })
            .or_else(|| {
                ["xinput1_4.dll", "xinput1_3.dll", "xinput9_1_0.dll"]
                    .iter()
                    .find_map(|m| unsafe { zrox_rt::win32::resolve_proc(m, "XInputGetState") })
            });
        addr = found.map_or(1, |p| p as usize);
        FUNC.store(addr, Ordering::Release);
    }
    if addr <= 1 {
        return None;
    }
    let get: GetState = unsafe { core::mem::transmute(addr) };
    let mut connected = false;
    let mut out = PadAxes::default();
    for user in 0..4u32 {
        let mut s = XInputState::default();
        if unsafe { get(user, &mut s) } == 0 {
            connected = true;
            let lx = deadzone_stick(s.thumbs[0], 0.16);
            let ly = deadzone_stick(s.thumbs[1], 0.16);
            let rx = deadzone_stick(s.thumbs[2], 0.16);
            let ry = deadzone_stick(s.thumbs[3], 0.16);
            let lt = deadzone_trigger(s.left_trigger, 0.08);
            let rt = deadzone_trigger(s.right_trigger, 0.08);
            if lx.abs() > out.lx.abs() { out.lx = lx; }
            if ly.abs() > out.ly.abs() { out.ly = ly; }
            if rx.abs() > out.rx.abs() { out.rx = rx; }
            if ry.abs() > out.ry.abs() { out.ry = ry; }
            if lt > out.lt { out.lt = lt; }
            if rt > out.rt { out.rt = rt; }
            out.buttons |= s.buttons;
        }
    }
    connected.then_some(out)
}
