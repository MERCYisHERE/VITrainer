//! Keeps the weather picked in the menu, whoever else has a say in it (`1.0.2.1`).
//!
//! The game works its weather out once a frame, in `0x00B0C990`: first the natural cycle
//! (`0x02370F50`), then everything that follows from the result (sky, rain, wind, wetness...).
//! Several runners replace the natural cycle's code with their own "Weather Fix", which also lets
//! go of any weather that has been held for a while in free roam. So a held weather is put back
//! right after that code and before anything looks at it: at `0x00B0C9C2`, the one instruction
//! between the two. Nothing of the other weather is ever seen, not for a single frame.
//!
//! Such a fix times how long nothing about the hold has changed: which weather it is, and whether
//! the natural cycle is frozen. While the menu holds a weather, the cycle is marked frozen for a
//! single frame every few seconds, and the fix never gets to step in. All that mark does is make
//! the game skip the natural cycle, which it does for a held weather anyway. The note of which
//! weather is held must never change: the runners' "Rain Fix" draws the rain from it.

use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering::Relaxed};

use crate::engine::{rd, wr};

/// `mov eax, [rip + 0xa0397d4]` (the type shown the frame before) and what follows it.
const AFTER_CYCLE_RVA: usize = 0x00B0_C9C2;
const AFTER_CYCLE: [u8; 14] = [0x8B, 0x05, 0xD4, 0x97, 0x03, 0x0A, 0x8B, 0x0D, 0xB2, 0x94, 0x03, 0x0A, 0x39, 0xC8];
const AFTER_CYCLE_LEN: usize = 6;
const SHOWN_BEFORE: usize = 0x0AB4_619C;

const TYPES: usize = 0x0AB4_5E80; // u32: how many
const FROM: usize = 0x0AB4_6190; // i32
const TO: usize = 0x0AB4_6194; // i32
/// A timed change to another weather: to which (-1: none), how long (ms), what is left of it, how
/// far it is, and its two flags (starts dry, stays afterwards).
const CHANGE_TO: usize = 0x0AB4_61B0;
const CHANGE_TIME: usize = 0x0AB4_61B4;
const CHANGE_LEFT: usize = 0x0AB4_61B8;
const CHANGE_DONE: usize = 0x0AB4_61BC;
const CHANGE_FLAG: usize = 0x0AB4_61C4;
const CHANGE_STAYS: usize = 0x0AB4_61C5;
/// Set while the natural cycle is about to take over again.
const RELEASE_PENDING: usize = 0x0AB4_61C6;
/// i32: which weather is held, -1 for none.
const HELD_TYPE: usize = 0x0AB4_61CC;
/// u8: the natural cycle stands still.
const FROZEN: usize = 0x0AB4_61D0;
/// A blend a script steers: from (i32), to (i32), how far, how long, how long it has been.
const BLEND: usize = 0x0AB4_61E8;
const FRAME_TIME: usize = 0x0ABB_EF4C; // f32, seconds

/// How often the cycle is marked frozen for a frame (seconds). The fixes wait at least fifteen.
const RENEW_EVERY: f32 = 4.0;

static WANTED: AtomicI32 = AtomicI32::new(-1);
static HELD_FOR: AtomicU32 = AtomicU32::new(0);
/// Set while the frozen mark is ours.
static MARKED: AtomicBool = AtomicBool::new(false);

/// Holds the weather with this index, or none.
pub fn hold(index: Option<u32>) {
    WANTED.store(index.and_then(|i| i32::try_from(i).ok()).unwrap_or(-1), Relaxed);
}

/// Puts the held weather back where anything changed it. `game` is where the game is loaded.
///
/// # Safety
/// `game` must be the running game (or something as big), on the thread that updates the weather.
unsafe fn put_back(game: usize) {
    take_mark_back(game);
    let wanted = WANTED.load(Relaxed);
    let types = rd::<u32>(game.wrapping_add(TYPES));
    if wanted < 0 || wanted as u32 >= types {
        return;
    }
    let set = |at: usize, value: i32| {
        let at = game.wrapping_add(at);
        if unsafe { rd::<i32>(at) } != value {
            unsafe { wr::<i32>(at, value) };
        }
    };
    set(FROM, wanted);
    set(TO, wanted);
    if rd::<i32>(game.wrapping_add(CHANGE_TO)) != -1 {
        // As the game's own routine leaves it (0x02370EB0 with -1).
        for at in [CHANGE_DONE, CHANGE_TIME, CHANGE_LEFT] {
            set(at, 0);
        }
        wr::<u8>(game.wrapping_add(CHANGE_FLAG), 0);
        wr::<u8>(game.wrapping_add(CHANGE_STAYS), 1);
        set(CHANGE_TO, -1);
    }
    if rd::<u8>(game.wrapping_add(RELEASE_PENDING)) != 0 {
        wr::<u8>(game.wrapping_add(RELEASE_PENDING), 0);
    }
    if rd::<[i32; 2]>(game.wrapping_add(BLEND)) != [-1, -1] {
        // As 0x02370940.
        wr::<[i32; 2]>(game.wrapping_add(BLEND), [-1, -1]);
        wr::<[i32; 3]>(game.wrapping_add(BLEND + 8), [0; 3]);
    }
    let frame = rd::<f32>(game.wrapping_add(FRAME_TIME));
    let mut held_for = f32::from_bits(HELD_FOR.load(Relaxed));
    held_for += if frame.is_finite() { frame.clamp(0.0, 0.25) } else { 0.0 };
    if held_for >= RENEW_EVERY {
        held_for = 0.0;
        // A script's own mark stays as it is.
        if rd::<u8>(game.wrapping_add(FROZEN)) == 0 {
            wr::<u8>(game.wrapping_add(FROZEN), 1);
            MARKED.store(true, Relaxed);
        }
    }
    HELD_FOR.store(held_for.to_bits(), Relaxed);
    set(HELD_TYPE, wanted);
}

/// Lets the natural cycle go on after our mark.
///
/// # Safety
/// As [`put_back`].
unsafe fn take_mark_back(game: usize) {
    if MARKED.swap(false, Relaxed) {
        wr::<u8>(game.wrapping_add(FROZEN), 0);
    }
}

/// Runs each frame between the natural cycle and everything that follows from the weather.
unsafe extern "C" fn after_cycle() {
    let game = crate::hooks::game_base();
    if game != 0 {
        put_back(game);
    }
}

/// The code the game goes through instead of its one instruction. Nothing volatile is in use there
/// (a call has just come back), and the routine keeps room for callees.
fn assemble(after_cycle: usize, shown_before: usize, next: usize) -> Vec<u8> {
    let mut c = Vec::new();
    c.extend([0x48, 0xB8]); // mov rax, after_cycle
    c.extend((after_cycle as u64).to_le_bytes());
    c.extend([0xFF, 0xD0]); // call rax
    c.extend([0x48, 0xB8]); // mov rax, shown_before
    c.extend((shown_before as u64).to_le_bytes());
    c.extend([0x8B, 0x00]); // mov eax, [rax]
    c.extend(crate::code_patch::jump_abs(next));
    c
}

#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
mod imp {
    use super::*;
    use crate::code_patch::CodePatch;
    use alloc::string::String;

    enum State {
        Untried,
        On(CodePatch),
        Off,
    }
    static STATE: crate::sys::Mutex<State> = crate::sys::Mutex::new(State::Untried);

    fn try_install() -> Result<CodePatch, String> {
        if crate::link::game_timestamp() != 0x6af7_83d4 {
            return Err(String::from("unsupported game build"));
        }
        let game = crate::hooks::game_base();
        if game == 0 {
            return Err(String::from("not linked"));
        }
        let at = game + AFTER_CYCLE_RVA;
        // SAFETY: complete code; the place is compared with this build's bytes first, and one
        // whole instruction is replaced, so a thread is either before or after it.
        unsafe {
            let page = crate::hooks::place_code(&assemble(
                after_cycle as *const () as usize,
                game + SHOWN_BEFORE,
                at + AFTER_CYCLE_LEN,
            ))?;
            CodePatch::jump(at, &AFTER_CYCLE, page)
        }
    }

    /// Whether the held weather is looked after every frame. Set up when first asked.
    pub fn ready() -> bool {
        let mut state = STATE.lock();
        if matches!(*state, State::Untried) {
            *state = match try_install() {
                Ok(patch) => {
                    crate::log::write("weather: the menu's weather is kept every frame");
                    State::On(patch)
                }
                Err(error) => {
                    crate::log::write(&alloc::format!("weather: only checked once a second ({error})"));
                    State::Off
                }
            };
        }
        matches!(*state, State::On(_))
    }

    /// Puts the game's own code back.
    pub fn uninstall() {
        hold(None);
        let mut state = STATE.lock();
        if let State::On(patch) = core::mem::replace(&mut *state, State::Untried) {
            patch.restore();
            let game = crate::hooks::game_base();
            if game != 0 {
                // SAFETY: the running game.
                unsafe { take_mark_back(game) };
            }
        }
    }
}

#[cfg(not(all(target_os = "windows", target_arch = "x86_64")))]
mod imp {
    use super::*;

    pub fn ready() -> bool {
        let _ = (assemble as fn(usize, usize, usize) -> _, after_cycle as unsafe extern "C" fn());
        let _ = (AFTER_CYCLE_RVA, AFTER_CYCLE, AFTER_CYCLE_LEN, SHOWN_BEFORE);
        false
    }

    pub fn uninstall() {
        hold(None);
    }
}

pub use imp::{ready, uninstall};

#[cfg(test)]
mod tests {
    use super::*;

    /// The part of the game's data the module uses, so that `game + rva` lands in it.
    const LOW: usize = TYPES & !0xFF;
    struct World {
        data: Vec<u64>,
    }
    impl World {
        fn new() -> Self {
            let mut world = Self { data: alloc::vec![0; (FRAME_TIME + 8 - LOW) / 8 + 1] };
            world.set(TYPES, 60u32);
            world.set(CHANGE_TO, -1i32);
            world.set(CHANGE_STAYS, 1u8);
            world.set(HELD_TYPE, -1i32);
            world.set(BLEND, [-1i32; 2]);
            world.set(FRAME_TIME, 1.0f32 / 30.0);
            world
        }
        fn game(&self) -> usize {
            (self.data.as_ptr() as usize).wrapping_sub(LOW)
        }
        fn get<T: Copy>(&self, at: usize) -> T {
            unsafe { rd(self.game().wrapping_add(at)) }
        }
        fn set<T: Copy>(&mut self, at: usize, value: T) {
            unsafe { wr(self.game().wrapping_add(at), value) }
        }
    }

    // One test: the module has one state, as there is one game.
    #[test]
    fn the_menu_wins() {
        let mut world = World::new();
        // Nothing held: nothing touched.
        hold(None);
        world.set(FROM, 20i32);
        world.set(TO, 21i32);
        let before = world.data.clone();
        unsafe { put_back(world.game()) };
        assert!(world.data == before);
        // No such weather.
        hold(Some(60));
        unsafe { put_back(world.game()) };
        assert!(world.data == before);

        // Held through a runner's fixes, in their order (VODKA's `hook_update_dynamic`): the natural
        // cycle, the Rain Fix, then the watchdog; and only then us.
        const FRAME: f32 = 1.0 / 30.0;
        struct Watchdog {
            lock: i32,
            frozen: u8,
            seconds: f32,
            released: u32,
        }
        fn runner(world: &mut World, dog: &mut Watchdog, wait: f32) -> i32 {
            let (lock, frozen) = (world.get::<i32>(HELD_TYPE), world.get::<u8>(FROZEN));
            if lock < 0 && frozen == 0 {
                world.set(FROM, 20i32);
                world.set(TO, 21i32);
            }
            // The Rain Fix goes by the held weather, then by what is shown.
            let rain_of = if lock >= 0 { lock } else { world.get::<i32>(FROM) };
            if lock >= 0 || frozen != 0 {
                if (lock, frozen) != (dog.lock, dog.frozen) {
                    (dog.lock, dog.frozen, dog.seconds) = (lock, frozen, 0.0);
                }
                dog.seconds += FRAME;
                if dog.seconds >= wait {
                    (dog.lock, dog.frozen, dog.seconds) = (-2, 0, 0.0);
                    dog.released += 1;
                    world.set(FROZEN, 0u8);
                    world.set(HELD_TYPE, -1i32);
                    world.set(CHANGE_TO, 30i32);
                    world.set(CHANGE_STAYS, 0u8);
                }
            } else {
                (dog.lock, dog.frozen, dog.seconds) = (-2, 0, 0.0);
            }
            rain_of
        }
        for index in [8, 0, 36, 59] {
            hold(Some(index as u32));
            world.set(HELD_TYPE, index);
            // Its shortest wait never runs out; one shorter than our mark does, and changes nothing.
            for (wait, releases) in [(15.0, false), (1.0, true)] {
                let mut dog = Watchdog { lock: -2, frozen: 0, seconds: 0.0, released: 0 };
                let mut marks = 0;
                for frame in 0..30 * 600 {
                    assert_eq!(runner(&mut world, &mut dog, wait), index, "the rain is this weather's, always");
                    if frame % 777 == 5 {
                        // A script starts a change and a blend of its own.
                        world.set(FROM, 20i32);
                        world.set(TO, 21i32);
                        world.set(CHANGE_TO, 30i32);
                        world.set(CHANGE_TIME, 5000.0f32);
                        world.set(CHANGE_LEFT, 5000.0f32);
                        world.set(CHANGE_DONE, 0.5f32);
                        world.set(CHANGE_STAYS, 0u8);
                        world.set(RELEASE_PENDING, 1u8);
                        world.set(BLEND, [20i32, 30]);
                        world.set(BLEND + 8, [0.5f32, 3.0, 1.5]);
                    }
                    unsafe { put_back(world.game()) };
                    assert_eq!([world.get::<i32>(FROM), world.get(TO), world.get(HELD_TYPE), world.get(CHANGE_TO)], [index, index, index, -1]);
                    assert_eq!([world.get::<i32>(CHANGE_TIME), world.get(CHANGE_LEFT), world.get(CHANGE_DONE)], [0; 3]);
                    assert_eq!([world.get::<u8>(CHANGE_FLAG), world.get(CHANGE_STAYS), world.get(RELEASE_PENDING)], [0, 1, 0]);
                    assert_eq!(world.get::<[i32; 5]>(BLEND), [-1, -1, 0, 0, 0]);
                    marks += world.get::<u8>(FROZEN) as u32;
                }
                assert_eq!(dog.released > 0, releases);
                assert!((100..=150).contains(&marks), "{marks} single frames in ten minutes");
            }
        }
        // A cycle frozen by a script stays frozen.
        hold(None);
        unsafe { put_back(world.game()) };
        assert_eq!(world.get::<u8>(FROZEN), 0);
        world.set(FROZEN, 1u8);
        hold(Some(8));
        for _ in 0..600 {
            unsafe { put_back(world.game()) };
            assert_eq!(world.get::<u8>(FROZEN), 1);
        }
        world.set(FROZEN, 0u8);
        // Natural right after our mark: the mark goes too.
        while world.get::<u8>(FROZEN) == 0 {
            unsafe { put_back(world.game()) };
        }
        hold(None);
        unsafe { put_back(world.game()) };
        assert_eq!(world.get::<u8>(FROZEN), 0);
        // Natural again: whatever comes stays.
        hold(None);
        world.set(FROM, 25i32);
        unsafe { put_back(world.game()) };
        assert_eq!(world.get::<i32>(FROM), 25);
    }

    #[test]
    fn the_code_calls_us_and_does_what_it_replaced() {
        let code = assemble(0x1122_3344_5566, 0x7788_99AA, 0xBBCC_DDEE);
        assert_eq!(&code[..2], &[0x48, 0xB8]);
        assert_eq!(&code[10..14], &[0xFF, 0xD0, 0x48, 0xB8]);
        assert_eq!(&code[22..26], &[0x8B, 0x00, 0xFF, 0x25]);
        assert_eq!(code.len(), 38);
        // One instruction, inside one block of sixteen.
        assert!(AFTER_CYCLE_RVA & 15 <= 16 - AFTER_CYCLE_LEN);
        let shown = i32::from_le_bytes(AFTER_CYCLE[2..6].try_into().unwrap()) as usize;
        assert_eq!(AFTER_CYCLE_RVA + AFTER_CYCLE_LEN + shown, SHOWN_BEFORE);
    }
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    #[test]
    fn the_code_runs() {
        extern "system" {
            fn VirtualAlloc(at: usize, size: usize, kind: u32, protect: u32) -> *mut u8;
        }
        static CALLS: AtomicI32 = AtomicI32::new(0);
        static SHOWN: AtomicI32 = AtomicI32::new(0);
        // What it calls may change what is read afterwards.
        unsafe extern "C" fn called() {
            SHOWN.store(CALLS.fetch_add(1, Relaxed) + 7, Relaxed);
        }
        unsafe {
            let page = VirtualAlloc(0, 4096, 0x3000, 0x40);
            // sub rsp, 0x28; jmp to the code; there: add rsp, 0x28; ret
            let code = assemble(called as *const () as usize, SHOWN.as_ptr() as usize, page as usize + 0x80);
            core::ptr::copy_nonoverlapping([0x48u8, 0x83, 0xEC, 0x28, 0xEB, 0x3A].as_ptr(), page, 6);
            core::ptr::copy_nonoverlapping(code.as_ptr(), page.add(0x40), code.len());
            core::ptr::copy_nonoverlapping([0x48u8, 0x83, 0xC4, 0x28, 0xC3].as_ptr(), page.add(0x80), 5);
            let run: extern "C" fn() -> i32 = core::mem::transmute(page);
            assert_eq!([run(), run(), run()], [7, 8, 9]);
        }
    }
}
