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

/// The bodies of the control commands, called without the lock the commands take.
///
/// Every script command holds one lock shared by all of the game's roughly 6,700 of them, and a
/// caller that finds it taken spins for 1.6 to 2 ms before it sleeps (measured in the game, on
/// three out of four of the runtime's updates), holding up the game's own scripts with it. The
/// control commands need none of that: their bodies only use the control table, which has its own
/// lock taken inside, and the game's own code calls the disabling part from some 70 other places.
/// If a body isn't the one expected (another build or a mod's hook), the command is called instead.
mod body {
    use core::sync::atomic::{AtomicU8, Ordering};

    pub struct Body {
        rva: u32,
        code: [u8; 32],
        /// 0: not checked yet, 1: as expected, 2: not.
        state: AtomicU8,
    }

    impl Body {
        const fn new(rva: u32, code: [u8; 32]) -> Self {
            Self { rva, code, state: AtomicU8::new(0) }
        }

        /// The body's address, when it is the code this was written for.
        pub fn address(&self) -> Option<usize> {
            let mut state = self.state.load(Ordering::Relaxed);
            if state == 0 {
                let ok = zrox_rt::link::game_timestamp() == 0x6af7_83d4
                    && zrox_rt::sys::read_readable(zrox_rt::link::game_addr(self.rva), self.code.len()) == self.code;
                state = if ok { 1 } else { 2 };
                self.state.store(state, Ordering::Relaxed);
            }
            (state == 1).then(|| zrox_rt::link::game_addr(self.rva))
        }
    }

    /// `(i32 pad, u32 control) -> bool`
    pub static PRESSED: Body = Body::new(0x00B1_AFB0, [
        0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x40, 0x89, 0xd6, 0xe8, 0x72, 0x00, 0x00, 0x00, 0x48, 0x8d,
        0x5c, 0x24, 0x34, 0x48, 0x8d, 0x88, 0xc0, 0x02, 0x00, 0x00, 0x41, 0x89, 0xf0, 0x48, 0x89, 0xc7]);
    pub static RELEASED: Body = Body::new(0x04BE_8180, [
        0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x40, 0x89, 0xd6, 0xe8, 0xa2, 0x2e, 0xf3, 0xfb, 0x48, 0x8d,
        0x5c, 0x24, 0x34, 0x48, 0x8d, 0x88, 0xc0, 0x02, 0x00, 0x00, 0x41, 0x89, 0xf0, 0x48, 0x89, 0xc7]);
    pub static JUST_PRESSED: Body = Body::new(0x04BE_8280, [
        0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x40, 0x89, 0xd6, 0xe8, 0xa2, 0x2d, 0xf3, 0xfb, 0x48, 0x8d,
        0x5c, 0x24, 0x34, 0x48, 0x8d, 0x88, 0xc0, 0x02, 0x00, 0x00, 0x41, 0x89, 0xf0, 0x48, 0x89, 0xc7]);
    pub static JUST_RELEASED: Body = Body::new(0x04BE_8200, [
        0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x40, 0x89, 0xd6, 0xe8, 0xc2, 0xb3, 0xe4, 0xfb, 0x48, 0x8d,
        0x5c, 0x24, 0x34, 0x48, 0x8d, 0x88, 0xc0, 0x02, 0x00, 0x00, 0x41, 0x89, 0xf0, 0x48, 0x89, 0xc7]);
    /// `(i32 pad, u32 control) -> f32`
    pub static NORMAL: Body = Body::new(0x00A3_3560, [
        0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x40, 0x89, 0xd6, 0xe8, 0x62, 0x00, 0x00, 0x00, 0x48, 0x8d,
        0x5c, 0x24, 0x34, 0x48, 0x8d, 0x88, 0xc0, 0x02, 0x00, 0x00, 0x41, 0x89, 0xf0, 0x48, 0x89, 0xc7]);
    pub static UNBOUND_NORMAL: Body = Body::new(0x04BE_B8A0, [
        0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x40, 0x89, 0xd6, 0xe8, 0x22, 0x7d, 0xe4, 0xfb, 0x48, 0x8d,
        0x5c, 0x24, 0x34, 0x48, 0x8d, 0x88, 0xc0, 0x02, 0x00, 0x00, 0x41, 0x89, 0xf0, 0x48, 0x89, 0xc7]);
    /// `(i32 pad, u32 control, bool related)`
    pub static DISABLE: Body = Body::new(0x04BE_D290, [
        0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xec, 0x30, 0x44, 0x89,
        0xc3, 0x89, 0xd7, 0x89, 0xcd, 0xe8, 0x26, 0x63, 0xe4, 0xfb, 0x4c, 0x8d, 0xb0, 0xc0, 0x02, 0x00]);
}

fn state(b: &body::Body, c: &Command, control: Control) -> bool {
    match b.address() {
        Some(at) => {
            // SAFETY: checked above: the body of a control command, (i32 pad, u32 control) -> bool.
            let read: extern "C" fn(i32, u32) -> u8 = unsafe { core::mem::transmute(at) };
            read(PAD, control.0) != 0
        }
        None => query(c, control).bool(),
    }
}

fn axis(b: &body::Body, c: &Command, control: Control) -> f32 {
    match b.address() {
        Some(at) => {
            // SAFETY: checked above: the body of a control command, (i32 pad, u32 control) -> f32.
            let read: extern "C" fn(i32, u32) -> f32 = unsafe { core::mem::transmute(at) };
            read(PAD, control.0)
        }
        None => query(c, control).f32(),
    }
}

fn block(control: Control, related: bool) {
    match body::DISABLE.address() {
        Some(at) => {
            // SAFETY: checked above: DISABLE_CONTROL_ACTION's body, (i32 pad, u32 control, bool).
            let disable: extern "C" fn(i32, u32, u32) = unsafe { core::mem::transmute(at) };
            disable(PAD, control.0, u32::from(related));
        }
        None => {
            let mut a = Args::new();
            a.i32(PAD).u32(control.0).bool(related);
            // SAFETY: (i32 pad, u32 control, bool).
            unsafe { raw::call(&cmd::DISABLE_CONTROL_ACTION, &a, 0) };
        }
    }
}

fn query(c: &Command, control: Control) -> raw::Results {
    let mut a = Args::new();
    a.i32(PAD).u32(control.0);
    // SAFETY: every control query takes (i32 pad, u32 control) and writes one slot.
    unsafe { raw::call(c, &a, 1) }
}

/// Whether the control is held, for the runtime (no [`Game`] at hand).
pub(crate) fn held_raw(control: Control) -> bool {
    state(&body::PRESSED, &cmd::IS_CONTROL_PRESSED, control)
}

/// Whether the control is held.
pub fn pressed(_: &Game<'_>, control: Control) -> bool {
    state(&body::PRESSED, &cmd::IS_CONTROL_PRESSED, control)
}

/// Whether the control is up.
pub fn released(_: &Game<'_>, control: Control) -> bool {
    state(&body::RELEASED, &cmd::IS_CONTROL_RELEASED, control)
}

/// Whether the control went down in the game's last input update.
pub fn just_pressed(_: &Game<'_>, control: Control) -> bool {
    state(&body::JUST_PRESSED, &cmd::IS_CONTROL_JUST_PRESSED, control)
}

/// Whether the control went up in the game's last input update.
pub fn just_released(_: &Game<'_>, control: Control) -> bool {
    state(&body::JUST_RELEASED, &cmd::IS_CONTROL_JUST_RELEASED, control)
}

/// The control's value: -1.0 to 1.0 for sticks, 0.0 to 1.0 for buttons and triggers.
pub fn value(_: &Game<'_>, control: Control) -> f32 {
    axis(&body::NORMAL, &cmd::GET_CONTROL_NORMAL, control)
}

/// The control's raw value, not clamped (mouse movement can exceed 1.0).
pub fn raw_value(_: &Game<'_>, control: Control) -> f32 {
    axis(&body::UNBOUND_NORMAL, &cmd::GET_CONTROL_UNBOUND_NORMAL, control)
}

/// Disables the control action for the game's current input update: it reads as up and does
/// nothing. The game clears the disable at its next update (measured: within 150 ms), which is how
/// its own scripts use it, every frame. Z-ROX's code runs a few times a second, not every frame, so
/// it can't hold a control disabled; this is for blocking one press at the moment you check it.
pub fn disable(_: &Game<'_>, control: Control) {
    block(control, false);
}

/// Like [`disable`], but also disables related actions bound to the same input (`disableRelatedActions = true`).
pub fn disable_with_related(_: &Game<'_>, control: Control) {
    disable_with_related_raw(control);
}

/// Thread-safe internal helper: the control table has its own lock (taken in `0x14198C8A0`), so the runtime can call it on every hook tick (~30 Hz) across worker threads
/// to keep menu-conflicting controls (Up/phone, Esc/map) continuously blocked without gaps.
pub(crate) fn disable_with_related_raw(control: Control) {
    block(control, true);
}

/// Thread-safe internal helper: like [`disable`], for the runtime (no [`Game`] at hand). Only the
/// action itself: the menu uses this, because the related-actions form also blocks whatever shares
/// an input with the action, and the frontend directions share the left stick with walking and
/// steering.
pub(crate) fn disable_raw(control: Control) {
    block(control, false);
}

/// Enables a disabled control action again.
pub fn enable(_: &Game<'_>, control: Control) {
    let mut a = Args::new();
    a.i32(PAD).u32(control.0);
    // SAFETY: (i32 pad, u32 control).
    unsafe { raw::call(&cmd::ENABLE_CONTROL_ACTION, &a, 0) };
}

/// Raw analog axes and digital buttons read directly from the controller,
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

/// Which XInput slots to ask. Windows looks for a new device every time an empty slot is asked,
/// which can take longer than everything else in an update, so an empty slot is asked again only
/// every [`PadSlots::EMPTY_MS`]; one with a controller in it is always asked.
pub(crate) struct PadSlots([core::sync::atomic::AtomicU64; 4]);

impl PadSlots {
    const EMPTY_MS: u64 = 1500;

    pub(crate) const fn new() -> Self {
        Self([const { core::sync::atomic::AtomicU64::new(0) }; 4])
    }

    pub(crate) fn due(&self, slot: u32, now: u64) -> bool {
        self.0[slot as usize & 3].load(core::sync::atomic::Ordering::Relaxed) <= now
    }

    pub(crate) fn answered(&self, slot: u32, found: bool, now: u64) {
        // The slots take turns, so no update pays for all of the empty ones.
        let next = if found { 0 } else { now + Self::EMPTY_MS + u64::from(slot) * 130 };
        self.0[slot as usize & 3].store(next, core::sync::atomic::Ordering::Relaxed);
    }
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

impl PadAxes {
    fn idle(&self) -> bool {
        self.buttons == 0 && [self.lx, self.ly, self.rx, self.ry, self.lt, self.rt].iter().all(|v| *v == 0.0)
    }

    /// The controller the game reads itself.
    fn of_game(pad: zrox_rt::pad_filter::Pad) -> Self {
        let (buttons, [lt, rt], [lx, ly, rx, ry]) = pad.xinput();
        Self {
            lx: deadzone_stick(lx, 0.16),
            ly: deadzone_stick(ly, 0.16),
            rx: deadzone_stick(rx, 0.16),
            ry: deadzone_stick(ry, 0.16),
            lt: deadzone_trigger(lt, 0.08),
            rt: deadzone_trigger(rt, 0.08),
            buttons,
        }
    }

    /// XInput's controller while it is used, else the game's own: a PlayStation controller, or one a runner
    /// hands to the game alone, is not in XInput at all, or only as one that never moves.
    fn pick(xinput: Option<Self>, game: Option<Self>) -> Option<Self> {
        match xinput {
            Some(pad) if !pad.idle() => Some(pad),
            _ => game.or(xinput),
        }
    }
}

/// The game's own controller as an `XINPUT_GAMEPAD` (buttons, triggers, sticks), without what the menu keeps
/// from the game: for plug-ins that only know XInput. `None` when there is none.
pub fn game_pad() -> Option<(u16, [u8; 2], [i16; 4])> {
    // A plug-in may ask before the menu is linked in, when there is no clock yet either.
    if !zrox_rt::link::is_linked() {
        return None;
    }
    zrox_rt::pad_filter::pad(zrox_rt::sys::now_ms(), true).map(|pad| pad.xinput())
}

/// Reads the controller: XInput's, or the one the game reads itself where XInput has none in use, so
/// features like Fly and Free Camera stay responsive on it even when game movement controls are disabled
/// or the menu is open.
pub fn host_pad_axes() -> Option<PadAxes> {
    let game = zrox_rt::pad_filter::pad(zrox_rt::sys::now_ms(), false).map(PadAxes::of_game);
    PadAxes::pick(xinput_pad_axes(), game)
}

/// Reads the first active XInput controller's raw sticks, triggers and buttons directly from Windows
/// (via `vise_xinput_get_raw_state` / `XInputGetState`).
fn xinput_pad_axes() -> Option<PadAxes> {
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
    static SLOTS: PadSlots = PadSlots::new();
    let now = zrox_rt::sys::now_ms();
    for user in 0..4u32 {
        if !SLOTS.due(user, now) {
            continue;
        }
        let mut s = XInputState::default();
        let found = unsafe { get(user, &mut s) } == 0;
        SLOTS.answered(user, found, now);
        if found {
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

#[cfg(test)]
mod pad_tests {
    use super::*;

    #[test]
    fn the_games_own_controller_counts_where_xinput_has_none_in_use() {
        let radio = PadAxes { buttons: 0x0004, ..PadAxes::default() };
        let other = PadAxes { lx: 0.5, ..PadAxes::default() };
        let picked = |x, g| PadAxes::pick(x, g).map(|p| (p.buttons, p.lx));
        assert_eq!(picked(None, Some(radio)), Some((4, 0.0)));
        assert_eq!(picked(Some(PadAxes::default()), Some(radio)), Some((4, 0.0)));
        assert_eq!(picked(Some(other), Some(radio)), Some((0, 0.5)));
        assert_eq!(picked(Some(PadAxes::default()), None), Some((0, 0.0)));
        assert_eq!(picked(None, None), None);
    }
}
