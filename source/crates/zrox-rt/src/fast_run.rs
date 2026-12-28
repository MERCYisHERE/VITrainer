//! Fast Run: the player covers more ground per step while running (`1.0.2.1`).
//!
//! The game moves people on foot by their animation and writes their speed anew at every physics
//! step, so setting a speed or a move-rate changes nothing. Here only the player's body gets a
//! longer physics step: it still runs into walls, up stairs and over kerbs like any other body.
//!
//! The technique and the places in the code were found by ApolloVulpez / QuicksilverVI
//! (<https://github.com/ApolloVulpez/QuicksilverVI>, MIT License) and are used here as in VISE's
//! `fast_run_hooks.hpp`, from which this is rewritten.
//!
//! | place | what is done for the player's body |
//! |---|---|
//! | `0x0023777B` | the step's length is multiplied before the body is moved |
//! | `0x04447440` | turning is divided again, so the camera and heading keep their speed |
//! | `0x00399287` | the speed the collision solver sees is multiplied (divided again before moving) |
//! | `0x051EE9B0` | the top speed collisions allow is multiplied |
//! | `0x04EDEBB3` | the legs move a little faster |

use core::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};

use crate::engine::{plausible, rd};

const STEP_RVA: usize = 0x0023_777B;
const TURN_RVA: usize = 0x0444_7440;
const CONTACT_RVA: usize = 0x0039_9287;
const TOP_SPEED_RVA: usize = 0x051E_E9B0;
const ANIM_RVA: usize = 0x04ED_EBB3;

/// `vmovdqa xmm0, [rbp]; lea rdx, [rsp + 0xc0]`
const STEP_CODE: [u8; 13] = [0xC5, 0xF9, 0x6F, 0x45, 0x00, 0x48, 0x8D, 0x94, 0x24, 0xC0, 0x00, 0x00, 0x00];
/// `vmulps xmm3, xmm15, xmm2; vxorps xmm2, xmm2, xmm2`
const TURN_CODE: [u8; 8] = [0xC5, 0x80, 0x59, 0xDA, 0xC5, 0xE8, 0x57, 0xD2];
/// `vmovaps xmm6, [rsp + 0x40]`
const CONTACT_CODE: [u8; 6] = [0xC5, 0xF8, 0x28, 0x74, 0x24, 0x40];
/// `push rsi; sub rsp, 0x20`
const TOP_SPEED_CODE: [u8; 5] = [0x56, 0x48, 0x83, 0xEC, 0x20];
/// `vmovss xmm6, [rcx + 0x190]`
const ANIM_CODE: [u8; 8] = [0xC5, 0xFA, 0x10, 0xB1, 0x90, 0x01, 0x00, 0x00];

/// The game's frame time (`f32`), the physics level, and the entity component tables.
const FRAME_TIME: usize = 0x0ABB_EF4C;
const PHYSICS_LEVEL: usize = 0x0ABB_F348;
const COMPONENT_STRIDE: usize = 0x0ABB_EECC;
const COMPONENT_MAP: usize = 0x0ABB_EED8;
const COMPONENT_POOLS: usize = 0x0ABB_EEE8;
/// The component that holds a person's animation context, and where in it.
const ANIM_COMPONENT: usize = 0x1C;
const ANIM_CONTEXT: usize = 0x60;
/// The longest step the solver takes in one go (`f32` constant at `0x06159EC0`).
const LONGEST_STEP: f32 = 1.0 / 15.0;

/// A body's speed, and the solver's copy of it.
const BODY_SPEED: usize = 0xD0;
const BODY_SPEED_2: usize = 0x150;

/// What no pointer in the game is.
const NOBODY: u64 = 1;
const ONE: u32 = 0x3F80_0000;

/// What the code below reads; the offsets are in that code.
#[repr(C, align(16))]
struct Shared {
    /// 0x00: the solver's multiplier for x, y, z (and 1).
    solver: [AtomicU32; 4],
    /// 0x10: the speed the solver was given.
    given: [AtomicU32; 4],
    /// 0x20: 1 while the body has the multiplied speed.
    multiplied: AtomicU32,
    /// 0x24: how many times as far a step goes.
    factor: AtomicU32,
    /// 0x28: 1 / `factor`.
    inverse: AtomicU32,
    /// 0x2C: steps longer than this are left alone (a hitch, a cutscene).
    step_limit: AtomicU32,
    /// 0x30: how many times as fast the legs move.
    legs: AtomicU32,
    _pad: AtomicU32,
    /// 0x38: the player's physics instance.
    body: AtomicU64,
    /// 0x40: its bound.
    bound: AtomicU64,
    /// 0x48: the player's animation node.
    anim: AtomicU64,
    /// 0x50: `inverse`, four times.
    turn: [AtomicU32; 4],
}

static SHARED: Shared = Shared {
    solver: [const { AtomicU32::new(ONE) }; 4],
    given: [const { AtomicU32::new(0) }; 4],
    multiplied: AtomicU32::new(0),
    factor: AtomicU32::new(ONE),
    inverse: AtomicU32::new(ONE),
    step_limit: AtomicU32::new(0x7F7F_FFFF),
    legs: AtomicU32::new(ONE),
    _pad: AtomicU32::new(0),
    body: AtomicU64::new(NOBODY),
    bound: AtomicU64::new(NOBODY),
    anim: AtomicU64::new(NOBODY),
    turn: [const { AtomicU32::new(ONE) }; 4],
};

fn get(a: &AtomicU32) -> f32 {
    f32::from_bits(a.load(Ordering::Relaxed))
}

fn put(a: &AtomicU32, v: f32) {
    a.store(v.to_bits(), Ordering::Relaxed);
}

/// The length of a flat vector.
fn length(x: f32, y: f32) -> f32 {
    #[cfg(target_arch = "x86_64")]
    // SAFETY: SSE is part of x86-64.
    unsafe {
        use core::arch::x86_64::{_mm_cvtss_f32, _mm_set_ss, _mm_sqrt_ss};
        _mm_cvtss_f32(_mm_sqrt_ss(_mm_set_ss(x * x + y * y)))
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        let (x, y) = (if x < 0.0 { -x } else { x }, if y < 0.0 { -y } else { y });
        if x > y { x } else { y }
    }
}

/// Runs just before the player's body is moved by `step` (four times the same seconds).
unsafe extern "C" fn before_step(body: usize, step: *mut f32) {
    let step = core::slice::from_raw_parts_mut(step, 4);
    let factor = get(&SHARED.factor);
    let limit = get(&SHARED.step_limit);
    if SHARED.multiplied.swap(0, Ordering::Relaxed) != 0 {
        let speed = core::slice::from_raw_parts_mut((body + BODY_SPEED) as *mut f32, 3);
        let speed_2 = core::slice::from_raw_parts_mut((body + BODY_SPEED_2) as *mut f32, 3);
        let length_now = step[0] * factor;
        if factor > 1.01 && step[0] <= limit && length_now > LONGEST_STEP {
            // The solver took one long step for several: don't let it throw the body.
            let given = [get(&SHARED.given[0]), get(&SHARED.given[1]), get(&SHARED.given[2])];
            let (was, is) = (length(given[0], given[1]), length(speed[0], speed[1]));
            if is > was && is > 1e-4 {
                speed[0] *= was / is;
                speed[1] *= was / is;
            }
            let rising = if given[2] > 0.0 { given[2] } else { 0.0 };
            if speed[2] > rising {
                speed[2] = rising + (speed[2] - rising) * (LONGEST_STEP / length_now);
            }
        }
        let inverse = get(&SHARED.inverse);
        for v in speed.iter_mut().chain(speed_2) {
            *v *= inverse;
        }
    }
    if factor > 1.01 && step[0] <= limit {
        for v in step {
            *v *= factor;
        }
    }
}

/// Machine code being put together.
struct Code {
    bytes: [u8; 512],
    len: usize,
}

impl Code {
    fn new() -> Self {
        Self { bytes: [0xCC; 512], len: 0 }
    }
    fn put(&mut self, code: &[u8]) -> &mut Self {
        self.bytes[self.len..self.len + code.len()].copy_from_slice(code);
        self.len += code.len();
        self
    }
    /// `mov rax, value`
    fn rax(&mut self, value: usize) -> &mut Self {
        self.put(&[0x48, 0xB8]).put(&(value as u64).to_le_bytes())
    }
    /// `mov rax, [&SHARED + field]`
    fn shared(&mut self, base: usize, field: u8) -> &mut Self {
        self.rax(base).put(&[0x48, 0x8B, 0x40, field])
    }
    /// A short conditional jump whose end is set later by [`Code::here`].
    fn skip(&mut self, opcode: u8) -> usize {
        self.put(&[opcode, 0]);
        self.len
    }
    fn here(&mut self, from: usize) -> &mut Self {
        self.bytes[from - 1] = (self.len - from) as u8;
        self
    }
    fn jump(&mut self, to: usize) -> &mut Self {
        self.put(&crate::code_patch::jump_abs(to))
    }
    /// Starts the next piece on its own sixteen bytes.
    fn next(&mut self) -> usize {
        self.len = (self.len + 15) & !15;
        self.len
    }
}

const JNE: u8 = 0x75;
const JA: u8 = 0x77;
const PUSH_RAX: &[u8] = &[0x50];
const POP_RAX: &[u8] = &[0x58];
/// `cmp rax, [rsi + 8]`: is this the player's body?
const IS_BODY: &[u8] = &[0x48, 0x3B, 0x46, 0x08];

/// Where each piece starts: step, turn, contact, top speed, legs.
type Pieces = [usize; 5];

/// The five pieces of code for a game at `game`, with `shared` at that address.
fn assemble(game: usize, shared: usize, before_step: usize) -> (Code, Pieces) {
    let mut c = Code::new();
    let mut at = [0; 5];

    c.put(&STEP_CODE).put(PUSH_RAX).shared(shared, 0x38).put(IS_BODY).put(POP_RAX);
    let other = c.skip(JNE);
    c.put(&[0xC5, 0xF9, 0x7F, 0x02]) // vmovdqa [rdx], xmm0
        .put(&[0x52, 0x41, 0x50, 0x41, 0x51, 0x41, 0x52, 0x41, 0x53, 0x50, 0x51]) // push rdx, r8-r11, rax, rcx
        .put(&[0x48, 0x83, 0xEC, 0x28, 0x48, 0x89, 0xF1]) // sub rsp, 0x28; mov rcx, rsi
        .rax(before_step)
        .put(&[0xFF, 0xD0, 0x48, 0x83, 0xC4, 0x28]) // call rax; add rsp, 0x28
        .put(&[0x59, 0x58, 0x41, 0x5B, 0x41, 0x5A, 0x41, 0x59, 0x41, 0x58, 0x5A])
        .put(&[0xC5, 0xF9, 0x6F, 0x02]); // vmovdqa xmm0, [rdx]
    c.here(other).jump(game + STEP_RVA + STEP_CODE.len());

    at[1] = c.next();
    c.put(&TURN_CODE[..4]).put(PUSH_RAX).shared(shared, 0x38).put(IS_BODY);
    let other = c.skip(JNE);
    c.rax(shared).put(&[0xC5, 0xE0, 0x59, 0x58, 0x50]); // vmulps xmm3, xmm3, [rax + 0x50]
    c.here(other).put(POP_RAX).put(&TURN_CODE[4..]).jump(game + TURN_RVA + TURN_CODE.len());

    at[2] = c.next();
    c.put(PUSH_RAX).shared(shared, 0x38).put(IS_BODY);
    let other = c.skip(JNE);
    c.rax(shared)
        .put(&[0xC5, 0xF8, 0x10, 0xB6, 0xD0, 0, 0, 0]) // vmovups xmm6, [rsi + 0xd0]
        .put(&[0xC5, 0xC8, 0x59, 0x30]) // vmulps xmm6, xmm6, [rax]
        .put(&[0xC5, 0xF8, 0x11, 0xB6, 0xD0, 0, 0, 0])
        .put(&[0xC5, 0xF8, 0x11, 0x70, 0x10]) // vmovups [rax + 0x10], xmm6
        .put(&[0xC5, 0xF8, 0x10, 0xB6, 0x50, 0x01, 0, 0]) // the same for [rsi + 0x150]
        .put(&[0xC5, 0xC8, 0x59, 0x30])
        .put(&[0xC5, 0xF8, 0x11, 0xB6, 0x50, 0x01, 0, 0])
        .put(&[0xC7, 0x40, 0x20, 1, 0, 0, 0]); // mov dword [rax + 0x20], 1
    c.here(other).put(POP_RAX).put(&CONTACT_CODE).jump(game + CONTACT_RVA + CONTACT_CODE.len());

    at[3] = c.next();
    c.shared(shared, 0x40).put(&[0x48, 0x39, 0xC1]); // cmp rcx, rax
    let other = c.skip(JNE);
    c.put(&[0x53, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x89, 0xD3]); // push rbx; sub rsp, 0x20; mov rbx, rdx
    c.put(&[0xE8, 0, 0, 0, 0]);
    let call = c.len;
    c.rax(shared)
        .put(&[0xC4, 0xE2, 0x79, 0x18, 0x48, 0x24]) // vbroadcastss xmm1, [rax + 0x24]
        .put(&[0xC5, 0xF0, 0x59, 0x03, 0xC5, 0xF8, 0x11, 0x03]) // vmulps xmm0, xmm1, [rbx]; vmovups [rbx], xmm0
        .put(&[0x48, 0x83, 0xC4, 0x20, 0x5B, 0xC3]); // add rsp, 0x20; pop rbx; ret
    let game_own = (c.len - call) as u32;
    c.bytes[call - 4..call].copy_from_slice(&game_own.to_le_bytes());
    c.here(other).put(&TOP_SPEED_CODE).jump(game + TOP_SPEED_RVA + TOP_SPEED_CODE.len());

    at[4] = c.next();
    c.put(PUSH_RAX).put(&[0x9C]).shared(shared, 0x48).put(&[0x48, 0x3B, 0x41, 0x08]); // pushfq; cmp rax, [rcx + 8]
    let other = c.skip(JNE);
    c.put(&ANIM_CODE).rax(shared).put(&[0xC5, 0xF8, 0x2E, 0x70, 0x2C]); // vucomiss xmm6, [rax + 0x2c]
    let long = c.skip(JA);
    c.put(&[0xC5, 0xCA, 0x59, 0x70, 0x30]); // vmulss xmm6, xmm6, [rax + 0x30]
    c.here(long).put(&[0x9D]).put(POP_RAX).jump(game + ANIM_RVA + ANIM_CODE.len());
    c.here(other).put(&[0x9D]).put(POP_RAX).put(&ANIM_CODE).jump(game + ANIM_RVA + ANIM_CODE.len());
    (c, at)
}

/// The player's physics instance, if the physics level still has it.
unsafe fn body_of(game: usize, ped: usize) -> Option<usize> {
    let instance = rd::<usize>(ped + 0x38);
    let level = rd::<usize>(game + PHYSICS_LEVEL);
    if !plausible(instance) || !plausible(level) {
        return None;
    }
    let id = rd::<u32>(instance + 0x10).max(1);
    let table = rd::<usize>(level + 0x28);
    if !plausible(table) {
        return None;
    }
    let entry = table + 16 * (id & 0xFFFF) as usize;
    let body = rd::<usize>(entry);
    (rd::<u16>(entry + 8) as u32 == id >> 16 && plausible(body)).then_some(body)
}

/// The player's animation node, which their animation context points at.
unsafe fn anim_of(game: usize, ped: usize) -> Option<usize> {
    let id = rd::<u32>(ped + 0x9C);
    let stride = rd::<u32>(game + COMPONENT_STRIDE) as usize;
    let (map, pools) = (rd::<usize>(game + COMPONENT_MAP), rd::<usize>(game + COMPONENT_POOLS));
    if id & 0x3E_0000 != 0x6_0000 || !(ANIM_COMPONENT + 1..=4096).contains(&stride)
        || map < 0x1_0000 || !plausible(pools)
    {
        return None;
    }
    let slot = rd::<u16>(map + 2 * ((id & 0x1_FFFF) as usize * stride + ANIM_COMPONENT));
    let (pool, size) = (rd::<usize>(pools + ANIM_COMPONENT * 16), rd::<usize>(pools + ANIM_COMPONENT * 16 + 8));
    if slot == u16::MAX || !plausible(pool) || size > 0x10_0000 {
        return None;
    }
    let context = rd::<usize>(pool + slot as usize * size + ANIM_CONTEXT);
    if !plausible(context) {
        return None;
    }
    let node = rd::<usize>(context + 8);
    (plausible(node) && rd::<usize>(node) & !15 == ped).then_some(node)
}

static GAME: AtomicUsize = AtomicUsize::new(0);

/// Makes the player go `factor` times as far as they run, from now on; `1.0` is the game's own.
/// `false` if the player has no body to speed up right now.
pub fn set(factor: f32) -> bool {
    let game = GAME.load(Ordering::Acquire);
    if game == 0 || !(1.01..=5.0).contains(&factor) {
        clear();
        return false;
    }
    let ped = crate::engine::local_ped();
    // SAFETY: the player's live ped, on the game's thread; every step is checked.
    let found = unsafe {
        if plausible(ped) { body_of(game, ped).map(|body| (body, anim_of(game, ped))) } else { None }
    };
    let Some((body, anim)) = found else {
        clear();
        return false;
    };
    // SAFETY: `body_of` found it in the physics level.
    let bound = unsafe { rd::<u64>(body + 8) };
    // SAFETY: the game's own data.
    let frame = unsafe { rd::<f32>(game + FRAME_TIME) };
    let frame = if frame > 0.0 && frame <= 0.25 { frame } else { 1.0 / 60.0 };
    put(&SHARED.step_limit, frame * 2.5);
    put(&SHARED.legs, 1.0 + 0.35 * (factor - 1.0));
    put(&SHARED.inverse, 1.0 / factor);
    SHARED.turn.iter().for_each(|t| put(t, 1.0 / factor));
    SHARED.solver[..3].iter().for_each(|s| put(s, factor));
    put(&SHARED.factor, factor);
    SHARED.anim.store(anim.map_or(NOBODY, |a| a as u64), Ordering::Release);
    SHARED.bound.store(if plausible(bound as usize) { bound } else { NOBODY }, Ordering::Release);
    SHARED.body.store(body as u64, Ordering::Release);
    true
}

/// The game's own speed again.
pub fn clear() {
    for who in [&SHARED.body, &SHARED.bound, &SHARED.anim] {
        who.store(NOBODY, Ordering::Release);
    }
    for one in [&SHARED.factor, &SHARED.inverse, &SHARED.legs].into_iter().chain(&SHARED.turn).chain(&SHARED.solver) {
        one.store(ONE, Ordering::Release);
    }
    SHARED.multiplied.store(0, Ordering::Release);
}

#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
mod imp {
    use super::*;
    use crate::code_patch::CodePatch;
    use alloc::string::String;
    use alloc::vec::Vec;

    static PATCHES: crate::sys::Mutex<Vec<CodePatch>> = crate::sys::Mutex::new(Vec::new());

    /// Changes the game's code, the first time.
    pub fn install() -> Result<(), String> {
        let mut patches = PATCHES.lock();
        if !patches.is_empty() {
            return Ok(());
        }
        if crate::link::game_timestamp() != 0x6af7_83d4 {
            return Err(String::from("unsupported game build"));
        }
        let game = crate::hooks::game_base();
        if game == 0 {
            return Err(String::from("not linked"));
        }
        let (code, at) = assemble(game, &SHARED as *const _ as usize, before_step as *const () as usize);
        // SAFETY: complete code; every place is compared with this build's bytes before it changes.
        unsafe {
            let page = crate::hooks::place_code(&code.bytes[..code.len])?;
            let mut done = Vec::new();
            for (rva, expected, piece) in [
                (STEP_RVA, &STEP_CODE[..], at[0]),
                (TURN_RVA, &TURN_CODE[..], at[1]),
                (CONTACT_RVA, &CONTACT_CODE[..], at[2]),
                (TOP_SPEED_RVA, &TOP_SPEED_CODE[..], at[3]),
                (ANIM_RVA, &ANIM_CODE[..], at[4]),
            ] {
                match CodePatch::jump(game + rva, expected, page + piece) {
                    Ok(patch) => done.push(patch),
                    Err(error) => {
                        // All five or none.
                        done.iter().for_each(CodePatch::restore);
                        return Err(error);
                    }
                }
            }
            *patches = done;
        }
        GAME.store(game, Ordering::Release);
        crate::log::write("fast run: hooks installed");
        Ok(())
    }

    /// Puts the game's own code back.
    pub fn uninstall() {
        clear();
        GAME.store(0, Ordering::Release);
        PATCHES.lock().drain(..).for_each(|patch| patch.restore());
    }
}

#[cfg(not(all(target_os = "windows", target_arch = "x86_64")))]
mod imp {
    use alloc::string::String;

    pub fn install() -> Result<(), String> {
        let _ = (super::assemble as fn(usize, usize, usize) -> _, super::before_step as unsafe extern "C" fn(usize, *mut f32));
        Err(String::from("no game on this platform"))
    }

    pub fn uninstall() {
        super::clear();
    }
}

pub use imp::{install, uninstall};

#[cfg(test)]
mod tests {
    use super::*;

    #[repr(align(16))]
    struct Body([f32; 128]);

    /// `SHARED` belongs to one test at a time.
    static BUSY: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
    struct Alone;
    impl Alone {
        fn wait() -> Self {
            while BUSY.swap(true, Ordering::SeqCst) {
                core::hint::spin_loop();
            }
            Self
        }
    }
    impl Drop for Alone {
        fn drop(&mut self) {
            BUSY.store(false, Ordering::SeqCst);
        }
    }

    fn run_at(factor: f32) {
        put(&SHARED.factor, factor);
        put(&SHARED.inverse, 1.0 / factor);
        put(&SHARED.step_limit, 0.05);
        SHARED.solver[..3].iter().for_each(|s| put(s, factor));
        SHARED.turn.iter().for_each(|t| put(t, 1.0 / factor));
        put(&SHARED.legs, 1.0 + 0.35 * (factor - 1.0));
    }

    #[test]
    fn the_layout_is_what_the_code_reads() {
        let base = &SHARED as *const _ as usize;
        let at = |p: *const u8| p as usize - base;
        assert_eq!(at(SHARED.given.as_ptr().cast()), 0x10);
        assert_eq!(at((&raw const SHARED.multiplied).cast()), 0x20);
        assert_eq!(at((&raw const SHARED.factor).cast()), 0x24);
        assert_eq!(at((&raw const SHARED.step_limit).cast()), 0x2C);
        assert_eq!(at((&raw const SHARED.legs).cast()), 0x30);
        assert_eq!(at((&raw const SHARED.body).cast()), 0x38);
        assert_eq!(at((&raw const SHARED.bound).cast()), 0x40);
        assert_eq!(at((&raw const SHARED.anim).cast()), 0x48);
        assert_eq!(at(SHARED.turn.as_ptr().cast()), 0x50);
    }

    #[test]
    fn a_step_goes_twice_as_far_and_the_speed_stays() {
        let _alone = Alone::wait();
        run_at(2.0);
        let mut body = Body([0.0; 128]);
        let at = body.0.as_mut_ptr() as usize;
        // As the solver leaves it: running at 6 m/s, given to it as 12.
        body.0[BODY_SPEED / 4] = 12.0;
        body.0[BODY_SPEED_2 / 4] = 12.0;
        SHARED.multiplied.store(1, Ordering::SeqCst);
        let mut step = [1.0 / 60.0; 4];
        unsafe { before_step(at, step.as_mut_ptr()) };
        assert_eq!((body.0[BODY_SPEED / 4], body.0[BODY_SPEED_2 / 4]), (6.0, 6.0));
        assert!((step[0] - 2.0 / 60.0).abs() < 1e-6 && step[0] == step[3]);
        // The speed is only divided once.
        let mut step = [1.0 / 60.0; 4];
        unsafe { before_step(at, step.as_mut_ptr()) };
        assert_eq!(body.0[BODY_SPEED / 4], 6.0);
        // A hitch is left alone.
        let mut step = [0.2; 4];
        unsafe { before_step(at, step.as_mut_ptr()) };
        assert_eq!(step, [0.2; 4]);
        clear();
        let mut step = [1.0 / 60.0; 4];
        unsafe { before_step(at, step.as_mut_ptr()) };
        assert_eq!(step, [1.0 / 60.0; 4]);
    }

    /// Runs the real pieces of code against made-up bodies: a small "game" jumps to each and gets
    /// control back where the game would.
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    #[test]
    fn the_code_does_what_it_says() {
        use core::arch::asm;
        let _alone = Alone::wait();
        extern "C" {
            fn VirtualAlloc(at: usize, size: usize, kind: u32, protect: u32) -> *mut u8;
        }
        // Reserve the size of the game; commit what is used.
        let game = unsafe { VirtualAlloc(0, 0x0600_0000, 0x2000, 0x40) } as usize;
        assert_ne!(game, 0);
        // `ret` where each piece comes back to. (`pop`s undo what the game's own code would.)
        for (rva, code) in [
            (STEP_RVA + STEP_CODE.len(), &[0xC3u8][..]),
            (TURN_RVA + TURN_CODE.len(), &[0xC3]),
            (CONTACT_RVA + CONTACT_CODE.len(), &[0xC3]),
            // mov dword [rdx], 10.0 x4 through xmm0; add rsp, 0x20; pop rsi; ret
            (TOP_SPEED_RVA + TOP_SPEED_CODE.len(), &[0xB8, 0, 0, 0x20, 0x41, 0xC5, 0xF9, 0x6E, 0xC0, 0xC4, 0xE2, 0x79, 0x18, 0xC0, 0xC5, 0xF8, 0x29, 0x02, 0x48, 0x83, 0xC4, 0x20, 0x5E, 0xC3]),
            (ANIM_RVA + ANIM_CODE.len(), &[0xC3]),
        ] {
            unsafe {
                let page = VirtualAlloc((game + rva) & !0xFFF, 0x2000, 0x1000, 0x40);
                assert!(!page.is_null());
                core::ptr::copy_nonoverlapping(code.as_ptr(), (game + rva) as *mut u8, code.len());
            }
        }
        let (code, at) = assemble(game, &SHARED as *const _ as usize, before_step as *const () as usize);
        let page = unsafe {
            let page = VirtualAlloc(0, 0x1000, 0x3000, 0x40);
            core::ptr::copy_nonoverlapping(code.bytes.as_ptr(), page, code.len);
            page as usize
        };
        run_at(2.0);
        let mut body = Body([0.0; 128]);
        let body_at = body.0.as_mut_ptr() as usize;
        let instance = 0x1234_5670u64;
        unsafe { *((body_at + 8) as *mut u64) = instance };

        #[repr(align(16))]
        struct Four([f32; 4]);
        for ours in [true, false] {
            SHARED.body.store(if ours { instance } else { NOBODY }, Ordering::SeqCst);
            SHARED.bound.store(if ours { body_at as u64 } else { NOBODY }, Ordering::SeqCst);
            SHARED.anim.store(if ours { instance } else { NOBODY }, Ordering::SeqCst);
            let times = if ours { 2.0f32 } else { 1.0 };

            // Contact: the solver's speed.
            for i in 0..4 {
                body.0[BODY_SPEED / 4 + i] = 3.0;
                body.0[BODY_SPEED_2 / 4 + i] = 5.0;
            }
            unsafe {
                asm!(
                    "push rsi", "push rbp", "mov rbp, rsp", "mov rsi, rcx", "sub rsp, 0x80", "and rsp, -16", "sub rsp, 8",
                    "call r10", "mov rsp, rbp", "pop rbp", "pop rsi",
                    inout("rcx") body_at => _, inout("r10") page + at[2] => _, out("xmm6") _, clobber_abi("C"),
                );
            }
            core::hint::black_box(&mut body);
            let read = |i: usize| unsafe { core::ptr::read_volatile((body_at as *const f32).add(i)) };
            assert_eq!((read(BODY_SPEED / 4), read(BODY_SPEED / 4 + 2), read(BODY_SPEED / 4 + 3)), (3.0 * times, 3.0 * times, 3.0));
            assert_eq!(read(BODY_SPEED_2 / 4 + 1), 5.0 * times);
            assert_eq!(SHARED.multiplied.load(Ordering::SeqCst), ours as u32);

            // Step: comes back to the speed it had, with the longer step in xmm0 and at rdx.
            let step = Four([1.0 / 64.0; 4]);
            let mut moved = Four([0.0; 4]);
            let kept: u64;
            unsafe {
                asm!(
                    "push rsi", "push rbp", "push rbx", "mov rbx, rsp", "mov rsi, rcx", "mov rbp, r11",
                    "sub rsp, 0x200", "and rsp, -16", "mov r8, 0x777", "sub rsp, 8", "call r10", "add rsp, 8",
                    "mov rsp, rbx", "pop rbx", "pop rbp", "pop rsi", "vmovups [r9], xmm0",
                    inout("rcx") body_at => _, in("r11") step.0.as_ptr(), in("r10") page + at[0] ,
                    in("r9") moved.0.as_mut_ptr(), lateout("r8") kept, out("rax") _, out("rdx") _,
                    out("xmm0") _, out("xmm1") _, out("xmm2") _, out("xmm3") _, out("xmm4") _, out("xmm5") _,
                );
            }
            assert_eq!(moved.0, [times / 64.0; 4]);
            assert_eq!(kept, 0x777);
            assert_eq!((read(BODY_SPEED / 4), read(BODY_SPEED_2 / 4)), (3.0, 5.0));

            // Turn: xmm3 = xmm15 * xmm2, divided again.
            let (a, b) = (Four([4.0; 4]), Four([0.5; 4]));
            let mut turned = Four([0.0; 4]);
            unsafe {
                asm!(
                    "push rsi", "push rbp", "mov rbp, rsp", "mov rsi, rcx", "and rsp, -16",
                    "vmovups xmm15, [r11]", "vmovups xmm2, [r8]", "call r10", "vmovups [r9], xmm3",
                    "mov rsp, rbp", "pop rbp", "pop rsi",
                    in("rcx") body_at, in("r11") a.0.as_ptr(), in("r8") b.0.as_ptr(),
                    in("r10") page + at[1], in("r9") turned.0.as_mut_ptr(),
                    out("xmm2") _, out("xmm3") _, out("xmm15") _,
                );
            }
            assert_eq!(turned.0, [2.0 / times; 4]);

            // Top speed: the game's 10, multiplied.
            let mut top = Four([0.0; 4]);
            let top_speed: extern "C" fn(usize, *mut f32) = unsafe { core::mem::transmute(page + at[3]) };
            top_speed(body_at, top.0.as_mut_ptr());
            core::hint::black_box(&mut top);
            assert_eq!(top.0, [10.0 * times; 4]);

            // Legs: [context + 8] is the node, [context + 0x190] the time.
            for (time, legs) in [(1.0f32 / 64.0, if ours { 1.35f32 } else { 1.0 }), (0.1, 1.0)] {
                body.0[0x190 / 4] = time;
                core::hint::black_box(&mut body);
                let got: f32;
                unsafe {
                    asm!(
                        "push rbp", "mov rbp, rsp", "and rsp, -16", "call r10", "mov rsp, rbp", "pop rbp",
                        "vmovaps xmm0, xmm6", in("r10") page + at[4], in("rcx") body_at,
                        out("xmm6") _, out("xmm0") got,
                    );
                }
                assert!((got - time * legs).abs() < 1e-6, "{got} {time} {legs}");
            }
        }
        clear();
    }
}
