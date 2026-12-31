//! The controller, for mods that know it as XInput.
//!
//! Some controllers are not in XInput, or only as one that never moves: a PlayStation controller, or one the
//! runner hands to the game alone. VITrainer's menu reads the one the game reads and shares it
//! (`vitrainer_pad_state` of `vise-menu.asi`); [`get_state`] is `XInputGetState` with that one as the first
//! controller where XInput has none in use there.

use std::ffi::c_void;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleA(name: *const u8) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
    fn GetTickCount64() -> u64;
}

const NOT_CONNECTED: u32 = 1167;
/// Windows looks for new devices whenever an empty slot is asked, which takes long.
const EMPTY_MS: u64 = 1500;

/// `XINPUT_GAMEPAD`, and `XINPUT_STATE` around it.
#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
struct Gamepad {
    buttons: u16,
    triggers: [u8; 2],
    sticks: [i16; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct State {
    packet: u32,
    gamepad: Gamepad,
}

type GetState = unsafe extern "system" fn(u32, *mut c_void) -> u32;

static REAL: AtomicUsize = AtomicUsize::new(0);
static ASK_AGAIN: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

/// The `XInputGetState` to use: `real` is the address of the system's (0: there is none).
pub fn with_game_pad(real: usize) -> usize {
    if real != 0 {
        let _ = REAL.compare_exchange(0, real, Ordering::AcqRel, Ordering::Relaxed);
    }
    get_state as *const () as usize
}

impl Gamepad {
    fn idle(&self) -> bool {
        self.buttons == 0
            && self.triggers.iter().all(|&t| t <= 30)
            && self.sticks.iter().all(|&s| i32::from(s).abs() <= 7849)
    }

    /// A number that changes with the state, as XInput's packet number does.
    fn packet(&self) -> u32 {
        let words = [u32::from(self.buttons), u32::from(u16::from_le_bytes(self.triggers))]
            .into_iter()
            .chain(self.sticks.iter().map(|&s| u32::from(s as u16)));
        words.fold(0x811c_9dc5, |hash, word| (hash ^ word).wrapping_mul(0x0100_0193))
    }
}

/// The controller the game reads, when the menu has it.
fn game_pad() -> Option<Gamepad> {
    // SAFETY: the export of our own menu plug-in, `u32 (XINPUT_GAMEPAD*)`; it stays loaded while the game runs.
    unsafe {
        let menu = GetModuleHandleA(c"vise-menu.asi".as_ptr().cast());
        if menu.is_null() {
            return None;
        }
        let share = GetProcAddress(menu, c"vitrainer_pad_state".as_ptr().cast());
        if share.is_null() {
            return None;
        }
        let share: unsafe extern "C" fn(*mut Gamepad) -> u32 = std::mem::transmute(share);
        let mut pad = Gamepad::default();
        (share(&mut pad) == 1).then_some(pad)
    }
}

fn real_state(user: u32) -> Option<State> {
    let real = REAL.load(Ordering::Acquire);
    let again = ASK_AGAIN.get(user as usize)?;
    // SAFETY: a plain clock.
    let now = unsafe { GetTickCount64() };
    if real == 0 || now < again.load(Ordering::Relaxed) {
        return None;
    }
    let mut state = State::default();
    // SAFETY: the address of `XInputGetState`, as given to `with_game_pad`.
    let found = unsafe { std::mem::transmute::<usize, GetState>(real)(user, (&raw mut state).cast()) } == 0;
    again.store(if found { 0 } else { now + EMPTY_MS + u64::from(user) * 130 }, Ordering::Relaxed);
    found.then_some(state)
}

/// Whose state counts for the first slot.
fn pick(xinput: Option<State>, game: impl FnOnce() -> Option<Gamepad>) -> Option<State> {
    if xinput.is_some_and(|state| !state.gamepad.idle()) {
        return xinput;
    }
    game().map(|gamepad| State { packet: gamepad.packet(), gamepad }).or(xinput)
}

/// `XInputGetState`, see the module.
///
/// # Safety
/// As for `XInputGetState`: `state` is an `XINPUT_STATE`.
unsafe extern "system" fn get_state(user: u32, state: *mut c_void) -> u32 {
    if state.is_null() {
        return NOT_CONNECTED;
    }
    let real = real_state(user);
    let Some(found) = (if user == 0 { pick(real, game_pad) } else { real }) else { return NOT_CONNECTED };
    // SAFETY: the caller's promise.
    unsafe { state.cast::<State>().write_unaligned(found) };
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_games_pad_counts_where_xinput_has_none_in_use() {
        assert_eq!((size_of::<State>(), size_of::<Gamepad>()), (16, 12));
        let held = Gamepad { buttons: 4, ..Gamepad::default() };
        let state = |gamepad| Some(State { packet: 1, gamepad });
        assert_eq!(pick(None, || Some(held)).unwrap().gamepad, held);
        assert_eq!(pick(state(Gamepad::default()), || Some(held)).unwrap().gamepad, held);
        let other = Gamepad { buttons: 0x1000, ..held };
        assert_eq!(pick(state(other), || panic!("not asked")).unwrap().gamepad, other);
        assert!(pick(None, || None).is_none());
        assert_eq!(pick(state(Gamepad::default()), || None).unwrap().packet, 1);
        assert_ne!(held.packet(), other.packet());
    }
}
