//! Unlocked Photomode (`photo_mode.unlocked`, `photo_mode.live`) for GTA 6 (1.0.2.1).
//!
//! Boundless Free Camera math & input handling ported directly from `GTA-VI-Free-Camera-Photo-Studio` (1.0.0):
//! - Hooks `camPhotoModeFreeCamera::Update` (`0x0322_2D50`): lets native update run untouched, then
//!   drives a world-space `PackedPosition` + orthonormal `Basis` + `FOV` FreeCamera from Photo Mode's
//!   own Frontend control group (`group = 2`), with zero sphere/radius/collision limits, automatic
//!   added-light movement lock (`[director + 0x430]`), native Speed slider (`[director + 0x3AC]`),
//!   RT/LT elevation, Y hide-UI + D-pad Zoom/Roll, and Left-Stick-Click camera reset.
//! - Stock Orbit Camera runs completely untouched so Orbit LT/RT zoom works natively.
//! - **Nudity / "Currently Unavailable" unlock**:
//!   - `0x0321_1BF0` (`camPhotoModeDirector::SetDisableFreeCam`)
//!   - `0x0322_3910` (`camPhotoModeDirector::Update` — preserves `[director + 0x430]` light lock and
//!     `[director + 0x436]` vehicle follow flag)
//!   - `0x00FA_2820` (`CPed::DoesMatchOutfitCondition` — returns `0` for local player ped in Photo Mode).
//! - **Live mode (`photo_mode.live`) & cloth/hair/jiggle physics stability**:
//!   - Waits until Photo Mode's camera is actually active (`(flags_434 & 2) != 0 && director + 0x2D0 != 0`)
//!     plus `LIVE_SETTLE_FRAMES` so entering Photo Mode from the Pause Menu in a vehicle finishes cleanly.
//!   - Hooks `CPhotoModeFreeze::FreezeWorld` (`0x0236_1930`), `SimFreezeFlag` (`0x0337_77C0`), and
//!     `EntityPhysicsFreeze` (`0x0236_19A0`) so cloth/hair/breast/soft-body simulators (`0x148615FA0` /
//!     `0x148615FC0`) and entity physics stay unfrozen while `Live` is enabled, keeping
//!     `CPhotoModeFreeze`'s exit bookkeeping intact without locking any controller/player inputs.

use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU16, AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use bbc_mods::switches::{Switch, register};

// --- Verified 1.0.2.1 Data Globals & Function RVAs ---
const RVA_PHOTO_DIRECTOR_PTR: usize = 0x098C_14C8;
const RVA_DIRECTOR_VTABLE: usize = 0x063D_97E0;
const RVA_GAME_FRAME_COUNT: usize = 0x0ABB_EF40;
const RVA_PM_ACTIVE_FRAME: usize = 0x0692_CF48;
const RVA_PLAYER_PED: usize = 0x0AB5_6E38;

const RVA_PAUSE_POOL_ACTIVE: usize = 0x0744_6278;
const RVA_ENGINE_PAUSE_REQ: usize = 0x0744_6279;
const RVA_SCRIPT_PAUSE_REQ: usize = 0x0744_627A;
const RVA_SCRIPT_UNPAUSE_REQ: usize = 0x0744_627B;
const RVA_SCRIPT_PAUSED: usize = 0x0ABB_E2E0;
const RVA_ENGINE_PAUSED: usize = 0x0ABB_E2E1;

const RVA_ENTITY_FREEZE_FLAG: usize = 0x09FD_6618;
const RVA_PM_FREEZE_INSTANCE: usize = 0x0A02_D000;
const RVA_PM_CLOTH_FREEZE: usize = 0x0236_1A20;
const RVA_PM_CLOTH_UNFREEZE: usize = 0x0236_2110;
const RVA_PM_TIME_SAVE: usize = 0x025F_39B0;
const RVA_PM_TIME_RESTORE: usize = 0x025F_39C0;
const RVA_SIM_FREEZE_BYTE_GET: usize = 0x0022_B760;
const RVA_UNPAUSE_ALL_THREADS: usize = 0x029D_5EB0;
const RVA_FX_FREEZE: usize = 0x0336_E6C0;
const RVA_FX_UNFREEZE: usize = 0x0336_E750;
const RVA_PED_COMP_FREEZE: usize = 0x02DA_1620;
const RVA_PED_COMP_UNFREEZE: usize = 0x02DA_1660;

// Photo Mode Free Camera input & control helpers (exact RVAs from GTA-VI-Free-Camera-Photo-Studio 1.0.0)
const RVA_READ_AXIS: usize = 0x00A3_3560;
const RVA_READ_BUTTON: usize = 0x00B1_AFB0;
const RVA_DISABLE_CONTROL_IMPL: usize = 0x04BE_D290;
const RVA_NATIVES_LOCK: usize = 0x0AAD_44E0;
const RVA_LOCK: usize = 0x0000_4B40;
const RVA_UNLOCK: usize = 0x04D9_DAB0;

// Director & Camera struct offsets
const DIRECTOR_CAMERA: usize = 0x2D0;
const DIRECTOR_PHOTO_SPEED: usize = 0x3AC;
const DIRECTOR_MOVE_LOCK: usize = 0x430;
const DIRECTOR_FLAGS: usize = 0x434;
const DIRECTOR_CAMERA_FLAGS: usize = 0x435;
const DIRECTOR_RESTORE_FLAGS: usize = 0x436;

const CAMERA_RIGHT: usize = 0x20;
const CAMERA_FORWARD: usize = 0x30;
const CAMERA_UP: usize = 0x40;
const CAMERA_LENS: usize = 0x50;
const CAMERA_FOV: usize = 0x70;
const CAMERA_FLAGS: usize = 0xC4;

// Photo Mode Frontend (Group 2) Control Hashes (exact hashes from GTA-VI-Free-Camera-Photo-Studio)
const CTRL_MOVE_LR: u32 = 0x4D8F_B4C1;
const CTRL_MOVE_UD: u32 = 0xFDA8_3190;
const CTRL_LOOK_LR: u32 = 0xA987_235F;
const CTRL_LOOK_UD: u32 = 0xD204_7988;
const CTRL_LEFT_TRIGGER: u32 = 0x26E9_DC00;
const CTRL_RIGHT_TRIGGER: u32 = 0x8CC9_CD42;
const CTRL_DPAD_UP: u32 = 0x911C_B09E;
const CTRL_DPAD_DOWN: u32 = 0x4403_F97F;
const CTRL_DPAD_LEFT: u32 = 0xAD7F_CC5B;
const CTRL_DPAD_RIGHT: u32 = 0x65F9_EC5B;
const CTRL_HIDE_UI: u32 = 0xD596_CFB0;
const CTRL_RESET_CAM: u32 = 0xA8F6_DE66;

// --- Verified 1.0.2.1 Code Hook RVAs & Exact Prologues ---
const RVA_FREECAM_UPDATE: usize = 0x0322_2D50;
const ENTRY_FREECAM_UPDATE: &[u8] = &[0x41, 0x57, 0x41, 0x56, 0x41, 0x54];

const RVA_DIRECTOR_UPDATE: usize = 0x0322_3910;
const ENTRY_DIRECTOR_UPDATE: &[u8] = &[0x41, 0x57, 0x41, 0x56, 0x41, 0x55];

const RVA_SET_DISABLE_FREECAM: usize = 0x0321_1BF0;
const ENTRY_SET_DISABLE_FREECAM: &[u8] = &[0x8B, 0x81, 0x2C, 0x04, 0x00, 0x00];

const RVA_MATCH_OUTFIT_COND: usize = 0x00FA_2820;
const ENTRY_MATCH_OUTFIT_COND: &[u8] = &[0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x20];

const RVA_PM_FREEZE_WORLD: usize = 0x0236_1930;
const ENTRY_PM_FREEZE_WORLD: &[u8] = &[0x56, 0x48, 0x83, 0xEC, 0x20];

const RVA_PM_SIM_FREEZE_FLAG: usize = 0x0337_77C0;
const ENTRY_PM_SIM_FREEZE_FLAG: &[u8] = &[0x53, 0x48, 0x83, 0xEC, 0x20];

const RVA_ENTITY_PHYSICS_FREEZE: usize = 0x0236_19A0;
const ENTRY_ENTITY_PHYSICS_FREEZE: &[u8] = &[0x56, 0x57, 0x48, 0x83, 0xEC, 0x28];

const RVA_TIMER_UPDATE: usize = 0x0222_64D0;
const ENTRY_TIMER_UPDATE: &[u8] = &[0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x70];

const RVA_IS_PAUSE_POOL_ACTIVE: usize = 0x04F7_B6A0;
const ENTRY_IS_PAUSE_POOL_ACTIVE: &[u8] = &[0x80, 0x3D, 0xD1, 0xAB, 0x4C, 0x02, 0x00];
const RIP_REL_IS_PAUSE_POOL_ACTIVE: &[usize] = &[2];

const RVA_SET_GAME_PAUSED: usize = 0x03E9_6360;
const ENTRY_SET_GAME_PAUSED: &[u8] = &[0x56, 0x48, 0x83, 0xEC, 0x30];

const LIVE_SETTLE_FRAMES: u8 = 45;

// --- Win32 / XInput / SDL3 helpers ---
const XINPUT_GAMEPAD_DPAD_UP: u16 = 0x0001;
const XINPUT_GAMEPAD_DPAD_DOWN: u16 = 0x0002;
const XINPUT_GAMEPAD_DPAD_LEFT: u16 = 0x0004;
const XINPUT_GAMEPAD_DPAD_RIGHT: u16 = 0x0008;
const XINPUT_GAMEPAD_Y: u16 = 0x8000;
const XUSER_MAX_COUNT: u32 = 4;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct XInputGamepad {
    buttons: u16,
    left_trigger: u8,
    right_trigger: u8,
    thumb_lx: i16,
    thumb_ly: i16,
    thumb_rx: i16,
    thumb_ry: i16,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct XInputState {
    packet_number: u32,
    gamepad: XInputGamepad,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct MemoryBasicInformation {
    base_address: *mut c_void,
    allocation_base: *mut c_void,
    allocation_protect: u32,
    partition_id: u16,
    _pad0: u16,
    region_size: usize,
    state: u32,
    protect: u32,
    type_: u32,
    _pad1: u32,
}

const MEM_COMMIT: u32 = 0x1000;
const PAGE_READWRITE: u32 = 0x04;
const PAGE_EXEC_MASK: u32 = 0x10 | 0x20 | 0x40 | 0x80;

type XInputGetStateFn = unsafe extern "system" fn(u32, *mut XInputState) -> u32;
type SdlGamepadButtonFn = unsafe extern "C" fn(*mut c_void, i32) -> bool;

unsafe extern "system" {
    fn GetTickCount64() -> u64;
    fn GetModuleHandleA(name: *const u8) -> *mut c_void;
    fn LoadLibraryA(name: *const u8) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
    fn VirtualQuery(addr: *const c_void, buf: *mut MemoryBasicInformation, len: usize) -> usize;
    fn VirtualProtect(addr: *mut c_void, size: usize, new_prot: u32, old_prot: *mut u32) -> i32;
}

static XINPUT_GET_STATE: AtomicUsize = AtomicUsize::new(0);
static XINPUT_TRIED: AtomicBool = AtomicBool::new(false);

fn load_xinput_get_state() -> Option<XInputGetStateFn> {
    let p = XINPUT_GET_STATE.load(Ordering::Acquire);
    if p != 0 {
        return Some(unsafe { std::mem::transmute(p) });
    }
    if XINPUT_TRIED.swap(true, Ordering::AcqRel) {
        return Some(unsafe { std::mem::transmute(bbc_mods::pad::with_game_pad(0)) });
    }
    unsafe {
        for dll in [b"xinput1_4.dll\0".as_slice(), b"xinput1_3.dll\0", b"xinput9_1_0.dll\0"] {
            let mut h = GetModuleHandleA(dll.as_ptr());
            if h.is_null() {
                h = LoadLibraryA(dll.as_ptr());
            }
            if !h.is_null() {
                let proc = GetProcAddress(h, b"XInputGetState\0".as_ptr());
                if !proc.is_null() {
                    let addr = bbc_mods::pad::with_game_pad(proc as usize);
                    XINPUT_GET_STATE.store(addr, Ordering::Release);
                    return Some(std::mem::transmute(addr));
                }
            }
        }
    }
    None
}

struct XInputCache {
    slot: u32,
    retry_after: Option<Instant>,
}

static XINPUT_CACHE: Mutex<XInputCache> = Mutex::new(XInputCache {
    slot: XUSER_MAX_COUNT,
    retry_after: None,
});

fn xbox_buttons() -> Option<u16> {
    let get_state = load_xinput_get_state()?;
    let mut cache = XINPUT_CACHE.lock().ok()?;
    let mut state = XInputState::default();
    if cache.slot == XUSER_MAX_COUNT || unsafe { get_state(cache.slot, &mut state) } != 0 {
        cache.slot = XUSER_MAX_COUNT;
        let now = Instant::now();
        if let Some(until) = cache.retry_after {
            if now < until {
                return None;
            }
        }
        cache.retry_after = Some(now + Duration::from_secs(1));
        for candidate in 0..XUSER_MAX_COUNT {
            if unsafe { get_state(candidate, &mut state) } == 0 {
                cache.slot = candidate;
                break;
            }
        }
        if cache.slot == XUSER_MAX_COUNT {
            return None;
        }
    }
    Some(state.gamepad.buttons)
}

// SDL3 D-pad filter (exact mechanism from GTA-VI-Free-Camera-Photo-Studio)
static ORIG_SDL_BUTTON: AtomicUsize = AtomicUsize::new(0);
static SDL_FILTER_TRIED: AtomicBool = AtomicBool::new(false);
static SDL_FILTER_INSTALLED: AtomicBool = AtomicBool::new(false);
static SUPPRESS_DPAD_UNTIL: AtomicU64 = AtomicU64::new(0);
static SDL_BUTTONS_SAMPLED_AT: AtomicU64 = AtomicU64::new(0);
static SDL_BUTTONS: AtomicU16 = AtomicU16::new(0);
static SDL_CAMERA_PAD: AtomicUsize = AtomicUsize::new(0);

unsafe extern "C" fn sdl_camera_button(pad: *mut c_void, button: i32) -> bool {
    const NORTH: i32 = 3;
    const UP: i32 = 11;
    const RIGHT: i32 = 14;
    let orig_addr = ORIG_SDL_BUTTON.load(Ordering::Acquire);
    if orig_addr == 0 {
        return false;
    }
    let orig: SdlGamepadButtonFn = unsafe { std::mem::transmute(orig_addr) };
    let down = unsafe { orig(pad, button) };
    let dpad = button >= UP && button <= RIGHT;
    if button != NORTH && !dpad {
        return down;
    }
    if down && button == NORTH {
        SDL_CAMERA_PAD.store(pad as usize, Ordering::Release);
    }
    let active_pad = SDL_CAMERA_PAD.load(Ordering::Acquire);
    if active_pad == 0 || pad as usize == active_pad {
        let mask = if dpad {
            XINPUT_GAMEPAD_DPAD_UP << (button - UP)
        } else {
            XINPUT_GAMEPAD_Y
        };
        if down {
            SDL_BUTTONS.fetch_or(mask, Ordering::Relaxed);
        } else {
            SDL_BUTTONS.fetch_and(!mask, Ordering::Relaxed);
        }
        SDL_BUTTONS_SAMPLED_AT.store(unsafe { GetTickCount64() }, Ordering::Release);
    }
    down && (!dpad || unsafe { GetTickCount64() } >= SUPPRESS_DPAD_UNTIL.load(Ordering::Acquire))
}

fn ensure_sdl_dpad_filter() -> bool {
    if SDL_FILTER_TRIED.swap(true, Ordering::AcqRel) {
        return SDL_FILTER_INSTALLED.load(Ordering::Acquire);
    }
    let installed = unsafe {
        let module = GetModuleHandleA(b"SDL3.dll\0".as_ptr());
        if module.is_null() {
            false
        } else {
            let entry = GetProcAddress(module, b"SDL_GetGamepadButton\0".as_ptr()) as *const u8;
            if entry.is_null() || std::slice::from_raw_parts(entry, 3) != [0x48, 0xFF, 0x25] {
                false
            } else {
                let disp = (entry.add(3) as *const i32).read_unaligned();
                let slot_addr = (entry as usize).wrapping_add(7).wrapping_add_signed(disp as isize);
                let mut mbi = MemoryBasicInformation::default();
                let slot_ok = slot_addr % std::mem::align_of::<usize>() == 0
                    && VirtualQuery(slot_addr as *const c_void, &mut mbi, std::mem::size_of::<MemoryBasicInformation>()) != 0
                    && mbi.allocation_base == module
                    && mbi.state == MEM_COMMIT;
                if !slot_ok {
                    false
                } else {
                    let slot = slot_addr as *mut AtomicUsize;
                    let target = (*slot).load(Ordering::Acquire);
                    let target_ok = VirtualQuery(target as *const c_void, &mut mbi, std::mem::size_of::<MemoryBasicInformation>()) != 0
                        && mbi.allocation_base == module
                        && (mbi.protect & PAGE_EXEC_MASK) != 0;
                    if !target_ok {
                        false
                    } else {
                        let mut old_prot = 0u32;
                        if VirtualProtect(slot_addr as *mut c_void, std::mem::size_of::<usize>(), PAGE_READWRITE, &mut old_prot) == 0 {
                            false
                        } else {
                            ORIG_SDL_BUTTON.store(target, Ordering::Release);
                            let ok = (*slot)
                                .compare_exchange(
                                    target,
                                    sdl_camera_button as *const () as usize,
                                    Ordering::AcqRel,
                                    Ordering::Acquire,
                                )
                                .is_ok();
                            let mut unused = 0u32;
                            VirtualProtect(slot_addr as *mut c_void, std::mem::size_of::<usize>(), old_prot, &mut unused);
                            ok
                        }
                    }
                }
            }
        }
    };
    SDL_FILTER_INSTALLED.store(installed, Ordering::Release);
    tracing::info!(
        "photo_mode: {}",
        if installed {
            "Photo Studio SDL3 D-pad filter installed"
        } else {
            "Photo Studio using native D-pad filter"
        }
    );
    installed
}

// ============================================================================
// Exact FreeCamera Geometry (1:1 port of GTA-VI-Free-Camera-Photo-Studio 1.0.0)
// ============================================================================

#[derive(Clone, Copy, Default)]
struct Vec3d {
    x: f64,
    y: f64,
    z: f64,
}

impl Vec3d {
    #[inline]
    fn add(self, o: Self) -> Self {
        Self { x: self.x + o.x, y: self.y + o.y, z: self.z + o.z }
    }
    #[inline]
    fn scale(self, f: f64) -> Self {
        Self { x: self.x * f, y: self.y * f, z: self.z * f }
    }
    #[inline]
    fn dot(self, o: Self) -> f64 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
}

#[inline]
fn axis_response(value: f64, dead_zone: f64) -> f64 {
    let mag = ((value.abs() - dead_zone) / (1.0 - dead_zone)).clamp(0.0, 1.0);
    (mag * (0.35 + 0.65 * mag)).copysign(value)
}

#[inline]
fn remainder_f64(x: f64, y: f64) -> f64 {
    x - (x / y).round_ties_even() * y
}

#[derive(Clone, Copy)]
struct Basis {
    right: Vec3d,
    forward: Vec3d,
    up: Vec3d,
}

impl Basis {
    fn is_rotation(&self) -> bool {
        const TOL: f64 = 0.005;
        (self.right.dot(self.right) - 1.0).abs() < TOL
            && (self.forward.dot(self.forward) - 1.0).abs() < TOL
            && (self.up.dot(self.up) - 1.0).abs() < TOL
            && self.right.dot(self.forward).abs() < TOL
            && self.right.dot(self.up).abs() < TOL
            && self.forward.dot(self.up).abs() < TOL
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
struct PackedPosition {
    x: f32,
    y: f32,
    z: f32,
    cells: u32,
}

impl PackedPosition {
    fn world(self) -> Vec3d {
        let cell_x = (self.cells as u16) as i16;
        let cell_y = ((self.cells >> 16) as u16) as i16;
        Vec3d {
            x: self.x as f64 + (cell_x as f64) * 32.0,
            y: self.y as f64 + (cell_y as f64) * 32.0,
            z: self.z as f64,
        }
    }

    fn pack(pos: Vec3d) -> Option<Self> {
        let cell_x = (pos.x / 32.0).trunc();
        let cell_y = (pos.y / 32.0).trunc();
        if !(cell_x >= -32768.0 && cell_x <= 32767.0 && cell_y >= -32768.0 && cell_y <= 32767.0)
            || !pos.z.is_finite()
        {
            return None;
        }
        let low = (cell_x as i16) as u16;
        let high = (cell_y as i16) as u16;
        Some(Self {
            x: (pos.x - cell_x * 32.0) as f32,
            y: (pos.y - cell_y * 32.0) as f32,
            z: pos.z as f32,
            cells: (low as u32) | ((high as u32) << 16),
        })
    }
}

#[derive(Clone, Copy, Default)]
struct CameraInput {
    movement: Vec3d,
    yaw: f64,
    pitch: f64,
    zoom: f64,
    roll: f64,
}

#[derive(Clone, Copy, Default)]
struct FrameInput {
    controls: CameraInput,
    reset: bool,
}

#[derive(Clone, Copy)]
struct FreeCamera {
    lens: Vec3d,
    yaw: f64,
    pitch: f64,
    zoom: f64,
    roll: f64,
}

impl FreeCamera {
    fn new(lens: Vec3d, native_basis: &Basis) -> Self {
        Self {
            lens,
            yaw: native_basis.forward.x.atan2(native_basis.forward.y),
            pitch: native_basis.forward.z.clamp(-1.0, 1.0).asin(),
            zoom: 0.0,
            roll: 0.0,
        }
    }

    fn level_basis(yaw: f64, pitch: f64) -> Basis {
        let (sy, cy) = yaw.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        Basis {
            right: Vec3d { x: cy, y: -sy, z: 0.0 },
            forward: Vec3d { x: sy * cp, y: cy * cp, z: sp },
            up: Vec3d { x: -sy * sp, y: -cy * sp, z: cp },
        }
    }

    fn advance(&mut self, native_basis: &Basis, input: &CameraInput, dt: f64, speed: f64) -> Basis {
        let turn = std::f64::consts::TAU;
        let deg = std::f64::consts::PI / 180.0;
        let seconds = dt.clamp(0.0, 0.1);
        self.yaw = remainder_f64(self.yaw + input.yaw * (90.0 * deg * seconds), turn);
        self.pitch = remainder_f64(self.pitch + input.pitch * (70.0 * deg * seconds), turn);
        self.roll = remainder_f64(self.roll + input.roll * (34.0 * deg * seconds), turn);

        let upright = Self::level_basis(self.yaw, self.pitch);
        let native_level = Self::level_basis(
            native_basis.forward.x.atan2(native_basis.forward.y),
            native_basis.forward.z.clamp(-1.0, 1.0).asin(),
        );
        let roll = self.roll
            + native_basis
                .right
                .dot(native_level.up)
                .atan2(native_basis.right.dot(native_level.right));
        let (sin_roll, cos_roll) = roll.sin_cos();
        let basis = Basis {
            right: upright.right.scale(cos_roll).add(upright.up.scale(sin_roll)),
            forward: upright.forward,
            up: upright.up.scale(cos_roll).add(upright.right.scale(-sin_roll)),
        };

        let motion_len = input.movement.dot(input.movement).sqrt().max(1.0);
        let motion = input.movement.scale(1.0 / motion_len);
        let velocity = basis
            .right
            .scale(motion.x * 4.0)
            .add(basis.forward.scale(motion.y * 6.0))
            .add(Vec3d { x: 0.0, y: 0.0, z: motion.z * 2.6 });
        self.lens = self.lens.add(velocity.scale(seconds * speed));
        self.zoom = (self.zoom + input.zoom * seconds * speed * 0.58).clamp(-1.2, 3.0);
        basis
    }

    fn fov(&self, stock: f32) -> f32 {
        if self.zoom == 0.0 || !stock.is_finite() || stock <= 0.0 {
            return stock;
        }
        ((stock as f64) * (-self.zoom).exp()).clamp(2.25, 110.0) as f32
    }
}

struct FreeCamState {
    tracked_camera: usize,
    free_camera: Option<FreeCamera>,
    previous_frame: Option<Instant>,
    hide_button_was_down: bool,
    ui_hidden: bool,
}

impl FreeCamState {
    const fn new() -> Self {
        Self {
            tracked_camera: 0,
            free_camera: None,
            previous_frame: None,
            hide_button_was_down: false,
            ui_hidden: false,
        }
    }

    fn reset(&mut self, cam: usize) {
        self.free_camera = None;
        SUPPRESS_DPAD_UNTIL.store(0, Ordering::Release);
        self.ui_hidden = false;
        self.hide_button_was_down = false;
        self.tracked_camera = cam;
    }
}

// --- Runtime State ---
static BASE: AtomicUsize = AtomicUsize::new(0);
static UNLOCKED: AtomicBool = AtomicBool::new(false);
static LIVE: AtomicBool = AtomicBool::new(false);

static FREECAM_STATE: Mutex<FreeCamState> = Mutex::new(FreeCamState::new());

// Live pause suppression state (only touched from game main/script loop).
static LIVE_SUPPRESSING: AtomicBool = AtomicBool::new(false);
static PM_SETTLE_FRAMES: AtomicU8 = AtomicU8::new(0);
static PM_CALLED_PAUSE: AtomicBool = AtomicBool::new(false);
static SAVED_SCRIPT_PAUSED: AtomicBool = AtomicBool::new(false);
static SAVED_ENGINE_PAUSED: AtomicBool = AtomicBool::new(false);
static OUTFIT_LOG_BUDGET: AtomicU8 = AtomicU8::new(6);

// --- Original Trampolines ---
static ORIG_FREECAM_UPDATE: AtomicUsize = AtomicUsize::new(0);
static ORIG_DIRECTOR_UPDATE: AtomicUsize = AtomicUsize::new(0);
static ORIG_SET_DISABLE_FREECAM: AtomicUsize = AtomicUsize::new(0);
static ORIG_MATCH_OUTFIT_COND: AtomicUsize = AtomicUsize::new(0);
static ORIG_PM_FREEZE_WORLD: AtomicUsize = AtomicUsize::new(0);
static ORIG_PM_SIM_FREEZE_FLAG: AtomicUsize = AtomicUsize::new(0);
static ORIG_ENTITY_PHYSICS_FREEZE: AtomicUsize = AtomicUsize::new(0);
static ORIG_TIMER_UPDATE: AtomicUsize = AtomicUsize::new(0);
static ORIG_IS_PAUSE_POOL_ACTIVE: AtomicUsize = AtomicUsize::new(0);
static ORIG_SET_GAME_PAUSED: AtomicUsize = AtomicUsize::new(0);

#[inline]
fn is_valid_ptr(p: usize) -> bool {
    p >= 0x10000 && p < 0x0000_7FFF_FFFF_0000
}

#[inline]
pub fn is_unlocked() -> bool {
    UNLOCKED.load(Ordering::Acquire)
}

#[inline]
pub fn is_live() -> bool {
    LIVE.load(Ordering::Acquire)
}

fn reset_freecam_state() {
    if let Ok(mut st) = FREECAM_STATE.lock() {
        st.reset(0);
        st.previous_frame = None;
    }
}

fn get_unlocked() -> bool {
    is_unlocked()
}

fn set_unlocked(on: bool) {
    UNLOCKED.store(on, Ordering::Release);
    if !on {
        reset_freecam_state();
    }
    tracing::info!("photo_mode: Unlocked Photomode -> {}", if on { "ON" } else { "OFF" });
}

fn get_live() -> bool {
    is_live()
}

fn set_live(on: bool) {
    LIVE.store(on, Ordering::Release);
    tracing::info!("photo_mode: Live -> {}", if on { "ON" } else { "OFF" });
}

/// True whenever Photo Mode is open or transitioning in.
fn is_photo_mode_active() -> bool {
    let b = BASE.load(Ordering::Acquire);
    if b == 0 {
        return false;
    }
    unsafe {
        let dir = ((b + RVA_PHOTO_DIRECTOR_PTR) as *const usize).read_volatile();
        if is_valid_ptr(dir) {
            let flags_434 = ((dir + DIRECTOR_FLAGS) as *const u8).read_volatile();
            if (flags_434 & 3) != 0 {
                return true;
            }
            let active_cam = ((dir + DIRECTOR_CAMERA) as *const usize).read_volatile();
            if is_valid_ptr(active_cam) {
                return true;
            }
        }
        let pm_frame = ((b + RVA_PM_ACTIVE_FRAME) as *const u32).read_volatile();
        if pm_frame != 0 {
            let cur_frame = ((b + RVA_GAME_FRAME_COUNT) as *const u32).read_volatile();
            if cur_frame.wrapping_sub(pm_frame) <= 3 {
                return true;
            }
        }
    }
    false
}

/// True only once Photo Mode's camera is actually active and rendering (NOT mid-transition out of
/// the Pause Menu — prevents hanging when entering Photo Studio from the Pause Menu in a vehicle).
fn is_photo_mode_camera_live() -> bool {
    let b = BASE.load(Ordering::Acquire);
    if b == 0 {
        return false;
    }
    unsafe {
        let dir = ((b + RVA_PHOTO_DIRECTOR_PTR) as *const usize).read_volatile();
        if is_valid_ptr(dir) && (dir as *const usize).read_volatile() == b + RVA_DIRECTOR_VTABLE {
            let flags_434 = ((dir + DIRECTOR_FLAGS) as *const u8).read_volatile();
            let active_cam = ((dir + DIRECTOR_CAMERA) as *const usize).read_volatile();
            if (flags_434 & 2) != 0 && is_valid_ptr(active_cam) {
                return true;
            }
        }
    }
    false
}

#[inline]
fn local_player_ped() -> usize {
    let b = BASE.load(Ordering::Acquire);
    if b == 0 {
        return 0;
    }
    let p = unsafe { ((b + RVA_PLAYER_PED) as *const usize).read_volatile() };
    if is_valid_ptr(p) { p } else { 0 }
}

unsafe fn read_vec3d(obj: usize, offset: usize) -> Vec3d {
    let ptr = (obj + offset) as *const [f32; 3];
    let v = unsafe { ptr.read_unaligned() };
    Vec3d { x: v[0] as f64, y: v[1] as f64, z: v[2] as f64 }
}

unsafe fn write_vec3d(obj: usize, offset: usize, v: Vec3d) {
    let out = [v.x as f32, v.y as f32, v.z as f32];
    unsafe { ((obj + offset) as *mut [f32; 3]).write_unaligned(out) };
}

unsafe fn read_axis(b: usize, control: u32) -> f32 {
    let f: unsafe extern "win64" fn(i32, u32) -> f32 = unsafe { std::mem::transmute(b + RVA_READ_AXIS) };
    let v = unsafe { f(2, control) };
    if v.is_finite() { v.clamp(-1.0, 1.0) } else { 0.0 }
}

unsafe fn is_ctrl_held(b: usize, control: u32) -> bool {
    let f: unsafe extern "win64" fn(i32, u32) -> u8 = unsafe { std::mem::transmute(b + RVA_READ_BUTTON) };
    unsafe { f(2, control) != 0 || read_axis(b, control) > 0.5 }
}

unsafe fn read_freecam_input(b: usize, movement_locked: bool, state: &mut FreeCamState) -> FrameInput {
    let sdl_filter = ensure_sdl_dpad_filter();
    let now = unsafe { GetTickCount64() };
    let physical_buttons = xbox_buttons().unwrap_or_else(|| {
        if now.saturating_sub(SDL_BUTTONS_SAMPLED_AT.load(Ordering::Acquire)) < 150 {
            SDL_BUTTONS.load(Ordering::Relaxed)
        } else {
            0
        }
    });

    let lock_fn: unsafe extern "win64" fn(usize) = unsafe { std::mem::transmute(b + RVA_LOCK) };
    let unlock_fn: unsafe extern "win64" fn(usize) = unsafe { std::mem::transmute(b + RVA_UNLOCK) };
    let mtx = b + RVA_NATIVES_LOCK;
    unsafe { lock_fn(mtx) };

    let hide_down = (physical_buttons & XINPUT_GAMEPAD_Y) != 0 || unsafe { is_ctrl_held(b, CTRL_HIDE_UI) };
    if hide_down && !state.hide_button_was_down && !movement_locked {
        state.ui_hidden = !state.ui_hidden;
    }
    state.hide_button_was_down = hide_down;
    let capture_dpad = state.ui_hidden && !movement_locked;
    SUPPRESS_DPAD_UNTIL.store(if capture_dpad { now.saturating_add(150) } else { 0 }, Ordering::Release);

    let mut result = FrameInput::default();
    if !movement_locked {
        result.reset = unsafe { is_ctrl_held(b, CTRL_RESET_CAM) };
        result.controls.movement.x = axis_response(unsafe { read_axis(b, CTRL_MOVE_LR) } as f64, 0.12);
        result.controls.movement.y = -axis_response(unsafe { read_axis(b, CTRL_MOVE_UD) } as f64, 0.12);
        let rt = unsafe { read_axis(b, CTRL_RIGHT_TRIGGER) } as f64;
        let lt = unsafe { read_axis(b, CTRL_LEFT_TRIGGER) } as f64;
        result.controls.movement.z = axis_response(rt - lt, 0.04);
        result.controls.yaw = axis_response(unsafe { read_axis(b, CTRL_LOOK_LR) } as f64, 0.12);
        result.controls.pitch = -axis_response(unsafe { read_axis(b, CTRL_LOOK_UD) } as f64, 0.12);
        if capture_dpad {
            let up = unsafe { is_ctrl_held(b, CTRL_DPAD_UP) } as i32;
            let down = unsafe { is_ctrl_held(b, CTRL_DPAD_DOWN) } as i32;
            let left = unsafe { is_ctrl_held(b, CTRL_DPAD_LEFT) } as i32;
            let right = unsafe { is_ctrl_held(b, CTRL_DPAD_RIGHT) } as i32;
            result.controls.zoom = (up - down) as f64;
            result.controls.roll = (left - right) as f64;
            if !sdl_filter {
                let disable: unsafe extern "win64" fn(i32, u32, u8) =
                    unsafe { std::mem::transmute(b + RVA_DISABLE_CONTROL_IMPL) };
                for ctrl in [CTRL_DPAD_UP, CTRL_DPAD_DOWN, CTRL_DPAD_LEFT, CTRL_DPAD_RIGHT] {
                    unsafe { disable(2, ctrl, 1) };
                }
            }
        }
    }

    unsafe { unlock_fn(mtx) };

    if capture_dpad {
        if (physical_buttons & (XINPUT_GAMEPAD_DPAD_UP | XINPUT_GAMEPAD_DPAD_DOWN)) != 0 {
            let up = ((physical_buttons & XINPUT_GAMEPAD_DPAD_UP) != 0) as i32;
            let down = ((physical_buttons & XINPUT_GAMEPAD_DPAD_DOWN) != 0) as i32;
            result.controls.zoom = (up - down) as f64;
        }
        if (physical_buttons & (XINPUT_GAMEPAD_DPAD_LEFT | XINPUT_GAMEPAD_DPAD_RIGHT)) != 0 {
            let left = ((physical_buttons & XINPUT_GAMEPAD_DPAD_LEFT) != 0) as i32;
            let right = ((physical_buttons & XINPUT_GAMEPAD_DPAD_RIGHT) != 0) as i32;
            result.controls.roll = (left - right) as f64;
        }
    }

    result
}

unsafe fn call_orig_entity_physics_freeze(freeze: u8) {
    let orig_addr = ORIG_ENTITY_PHYSICS_FREEZE.load(Ordering::Acquire);
    if orig_addr != 0 {
        let orig: unsafe extern "win64" fn(u8) = unsafe { std::mem::transmute(orig_addr) };
        unsafe { orig(freeze) };
    }
}

unsafe fn call_orig_sim_freeze_flag(freeze: u8) {
    let orig_addr = ORIG_PM_SIM_FREEZE_FLAG.load(Ordering::Acquire);
    if orig_addr != 0 {
        let orig: unsafe extern "win64" fn(u8) = unsafe { std::mem::transmute(orig_addr) };
        unsafe { orig(freeze) };
    }
}

unsafe fn is_sim_freeze_set(b: usize) -> bool {
    let get_ptr: unsafe extern "win64" fn() -> *const u8 =
        unsafe { std::mem::transmute(b + RVA_SIM_FREEZE_BYTE_GET) };
    let ptr = unsafe { get_ptr() };
    is_valid_ptr(ptr as usize) && unsafe { ptr.read_volatile() != 0 }
}

unsafe fn unfreeze_world_physics(b: usize) {
    unsafe {
        call_orig_entity_physics_freeze(0);
        call_orig_sim_freeze_flag(0);
        let freeze_obj = ((b + RVA_PM_FREEZE_INSTANCE) as *const usize).read_volatile();
        if is_valid_ptr(freeze_obj) {
            let clear_vec: unsafe extern "win64" fn(usize) =
                std::mem::transmute(b + RVA_PM_CLOTH_UNFREEZE);
            clear_vec(freeze_obj);
        }
        let time_restore: unsafe extern "win64" fn() = std::mem::transmute(b + RVA_PM_TIME_RESTORE);
        time_restore();
        let fx_unfreeze: unsafe extern "win64" fn() = std::mem::transmute(b + RVA_FX_UNFREEZE);
        fx_unfreeze();
        let ped_unfreeze: unsafe extern "win64" fn() = std::mem::transmute(b + RVA_PED_COMP_UNFREEZE);
        ped_unfreeze();
        let unpause_threads: unsafe extern "win64" fn() = std::mem::transmute(b + RVA_UNPAUSE_ALL_THREADS);
        unpause_threads();
    }
}

unsafe fn refreeze_world_physics(b: usize) {
    unsafe {
        let time_save: unsafe extern "win64" fn() = std::mem::transmute(b + RVA_PM_TIME_SAVE);
        time_save();
        call_orig_sim_freeze_flag(1);
        let fx_freeze: unsafe extern "win64" fn() = std::mem::transmute(b + RVA_FX_FREEZE);
        fx_freeze();
        let ped_freeze: unsafe extern "win64" fn() = std::mem::transmute(b + RVA_PED_COMP_FREEZE);
        ped_freeze();
        call_orig_entity_physics_freeze(1);
        let freeze_obj = ((b + RVA_PM_FREEZE_INSTANCE) as *const usize).read_volatile();
        if is_valid_ptr(freeze_obj) {
            let snap_entities: unsafe extern "win64" fn(usize) =
                std::mem::transmute(b + RVA_PM_CLOTH_FREEZE);
            snap_entities(freeze_obj);
        }
    }
}

// ============================================================================
// Hooks: Boundless Photo Studio Free Camera + Nudity Unlock
// ============================================================================

/// `0x0322_2D50`: `camPhotoModeFreeCamera::Update(cam) -> u8`.
/// 1:1 port of `GTA-VI-Free-Camera-Photo-Studio` (1.0.0) boundless free camera when `Unlocked
/// Photomode` is ON.
unsafe extern "win64" fn hook_freecam_update(cam: usize) -> u8 {
    let b = BASE.load(Ordering::Acquire);
    let mut belongs_to_photo_mode = false;
    let mut reset_cam = false;
    let mut director = 0usize;

    if b != 0 && is_valid_ptr(cam) && is_unlocked() {
        unsafe {
            director = ((b + RVA_PHOTO_DIRECTOR_PTR) as *const usize).read_volatile();
            belongs_to_photo_mode = is_valid_ptr(director)
                && (director as *const usize).read_volatile() == b + RVA_DIRECTOR_VTABLE
                && ((director + DIRECTOR_CAMERA) as *const usize).read_volatile() == cam
                && (((director + DIRECTOR_FLAGS) as *const u8).read_volatile() & 2) != 0
                && (((director + DIRECTOR_CAMERA_FLAGS) as *const u8).read_volatile() & 4) != 0;
            reset_cam = belongs_to_photo_mode
                && ((((director + DIRECTOR_RESTORE_FLAGS) as *const u8).read_volatile() & 8) != 0
                    || (((cam + CAMERA_FLAGS) as *const u8).read_volatile() & 8) != 0);
        }
    }

    let orig: unsafe extern "win64" fn(usize) -> u8 =
        unsafe { std::mem::transmute(ORIG_FREECAM_UPDATE.load(Ordering::Acquire)) };
    let ret = unsafe { orig(cam) };

    if b != 0 && is_valid_ptr(cam) && is_unlocked() {
        if let Ok(mut st) = FREECAM_STATE.lock() {
            if !belongs_to_photo_mode || st.tracked_camera != cam {
                st.reset(if belongs_to_photo_mode { cam } else { 0 });
            }
            if belongs_to_photo_mode {
                let now = Instant::now();
                let locked = unsafe { ((director + DIRECTOR_MOVE_LOCK) as *const u32).read_volatile() } != 0;
                let input = unsafe { read_freecam_input(b, locked, &mut st) };
                let native_basis = unsafe {
                    Basis {
                        right: read_vec3d(cam, CAMERA_RIGHT),
                        forward: read_vec3d(cam, CAMERA_FORWARD),
                        up: read_vec3d(cam, CAMERA_UP),
                    }
                };
                if reset_cam || input.reset {
                    st.free_camera = None;
                } else if st.free_camera.is_none() && native_basis.is_rotation() {
                    let packed = unsafe { ((cam + CAMERA_LENS) as *const PackedPosition).read_unaligned() };
                    let lens = packed.world();
                    if PackedPosition::pack(lens).is_some() {
                        st.free_camera = Some(FreeCamera::new(lens, &native_basis));
                    }
                }
                let dt = st
                    .previous_frame
                    .map_or(0.0, |prev| now.saturating_duration_since(prev).as_secs_f64());
                if let Some(fc) = st.free_camera.as_mut() {
                    if native_basis.is_rotation() {
                        let raw_speed = unsafe { ((director + DIRECTOR_PHOTO_SPEED) as *const f32).read_volatile() };
                        let speed = if raw_speed.is_finite() && (0.0..=1.0).contains(&raw_speed) {
                            raw_speed as f64
                        } else {
                            1.0
                        };
                        let basis = fc.advance(&native_basis, &input.controls, dt, speed);
                        unsafe {
                            write_vec3d(cam, CAMERA_RIGHT, basis.right);
                            write_vec3d(cam, CAMERA_FORWARD, basis.forward);
                            write_vec3d(cam, CAMERA_UP, basis.up);
                        }
                    }
                    if let Some(packed) = PackedPosition::pack(fc.lens) {
                        unsafe {
                            ((cam + CAMERA_LENS) as *mut PackedPosition).write_unaligned(packed);
                        }
                    }
                    let stock_fov = unsafe { ((cam + CAMERA_FOV) as *const f32).read_unaligned() };
                    let new_fov = fc.fov(stock_fov);
                    unsafe {
                        ((cam + CAMERA_FOV) as *mut f32).write_unaligned(new_fov);
                    }
                }
                st.previous_frame = Some(now);
            } else {
                st.previous_frame = None;
            }
        }
    }

    ret
}

/// `0x0321_1BF0`: `camPhotoModeDirector::SetDisableFreeCam(director, disable)`.
unsafe extern "win64" fn hook_set_disable_freecam(director: usize, disable: u8) {
    if is_unlocked() {
        if is_valid_ptr(director) {
            unsafe { ((director + 0x42C) as *mut i32).write_volatile(0) };
        }
        return;
    }
    let orig: unsafe extern "win64" fn(usize, u8) =
        unsafe { std::mem::transmute(ORIG_SET_DISABLE_FREECAM.load(Ordering::Acquire)) };
    unsafe { orig(director, disable) }
}

/// `0x0322_3910`: `camPhotoModeDirector::Update(director)`.
/// Clears FreeCam lock refcount (`[+0x42C]`) and `FreeCamDisabled` (`[+0x435]` bit 7) so nudity or
/// tight spaces never show "Currently Unavailable", while preserving `[director + 0x430]` (added
/// light movement lock) and `[director + 0x436]` (in-vehicle follow flag).
unsafe extern "win64" fn hook_director_update(director: usize) -> u8 {
    let unlocked = is_unlocked();
    if unlocked && is_valid_ptr(director) {
        unsafe {
            ((director + 0x42C) as *mut i32).write_volatile(0);
        }
    }

    let orig: unsafe extern "win64" fn(usize) -> u8 =
        unsafe { std::mem::transmute(ORIG_DIRECTOR_UPDATE.load(Ordering::Acquire)) };
    let ret = unsafe { orig(director) };

    if unlocked && is_valid_ptr(director) {
        unsafe {
            let f434 = ((director + DIRECTOR_FLAGS) as *const u8).read_volatile();
            if (f434 & 1) != 0 {
                let f435 = (director + DIRECTOR_CAMERA_FLAGS) as *mut u8;
                *f435 &= !0x80u8;
                let cam_move_lock = ((director + DIRECTOR_MOVE_LOCK) as *const i32).read_volatile();
                if cam_move_lock <= 0 {
                    *f435 |= 0x40u8;
                }
            }
        }
    }

    ret
}

/// `0x00FA_2820`: `CPed::DoesMatchOutfitCondition(ped_ptr, condition_hash) -> u8`.
/// Suppresses nudity outfit-condition checks on the local player ped while Photo Mode is active.
unsafe extern "win64" fn hook_match_outfit_cond(ped_ptr: usize, cond_hash: u32) -> u8 {
    if is_unlocked() && is_photo_mode_active() && ped_ptr != 0 && ped_ptr == local_player_ped() {
        if OUTFIT_LOG_BUDGET
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_sub(1))
            .is_ok()
        {
            tracing::info!(
                "photo_mode: bypassed outfit condition check {cond_hash:#010x} on player ped while Photo Mode active"
            );
        }
        return 0;
    }
    let orig: unsafe extern "win64" fn(usize, u32) -> u8 =
        unsafe { std::mem::transmute(ORIG_MATCH_OUTFIT_COND.load(Ordering::Acquire)) };
    unsafe { orig(ped_ptr, cond_hash) }
}

// ============================================================================
// Hooks: Live Mode & Cloth/Hair/Soft-Body Physics Stability
// ============================================================================

/// `0x0236_1930`: `CPhotoModeFreeze::FreezeWorld(this)`.
/// Always allows normal Photo Mode entry freeze so the Pause Menu -> Photo Studio handoff
/// completes cleanly (never hanging in or out of vehicles). Once settled (`LIVE_SETTLE_FRAMES`),
/// `hook_timer_update` executes the balanced `unfreeze_world_physics` transition into Live mode.
unsafe extern "win64" fn hook_pm_freeze_world(this: usize) {
    let orig: unsafe extern "win64" fn(usize) =
        unsafe { std::mem::transmute(ORIG_PM_FREEZE_WORLD.load(Ordering::Acquire)) };
    unsafe { orig(this) };
}

/// `0x0337_77C0`: `SimFreezeFlag(freeze: u8)`.
/// Blocks re-freezing cloth/hair/breast/soft-body simulators once Live suppression is active.
unsafe extern "win64" fn hook_pm_sim_freeze_flag(freeze: u8) {
    if freeze != 0 && LIVE_SUPPRESSING.load(Ordering::Acquire) {
        return;
    }
    unsafe { call_orig_sim_freeze_flag(freeze) };
}

/// `0x0236_19A0`: `EntityPhysicsFreeze(freeze: u8)`.
/// Blocks re-stamping entity freeze bit `0x400000` once Live suppression is active.
unsafe extern "win64" fn hook_entity_physics_freeze(freeze: u8) {
    if freeze != 0 && LIVE_SUPPRESSING.load(Ordering::Acquire) {
        return;
    }
    unsafe { call_orig_entity_physics_freeze(freeze) };
}

/// `0x03E9_6360`: `MISC::SET_GAME_PAUSED(paused)`.
unsafe extern "win64" fn hook_set_game_paused(paused: u8) {
    if paused != 0 {
        if is_photo_mode_active() {
            PM_CALLED_PAUSE.store(true, Ordering::Release);
            if LIVE_SUPPRESSING.load(Ordering::Acquire) {
                return;
            }
        }
    } else {
        PM_CALLED_PAUSE.store(false, Ordering::Release);
        SAVED_SCRIPT_PAUSED.store(false, Ordering::Release);
        SAVED_ENGINE_PAUSED.store(false, Ordering::Release);
    }
    let orig: unsafe extern "win64" fn(u8) =
        unsafe { std::mem::transmute(ORIG_SET_GAME_PAUSED.load(Ordering::Acquire)) };
    unsafe { orig(paused) }
}

/// `0x04F7_B6A0`: `fwTimer::IsPausePoolActive() -> u8`.
unsafe extern "win64" fn hook_is_pause_pool_active() -> u8 {
    if LIVE_SUPPRESSING.load(Ordering::Acquire) {
        return 0;
    }
    let orig: unsafe extern "win64" fn() -> u8 =
        unsafe { std::mem::transmute(ORIG_IS_PAUSE_POOL_ACTIVE.load(Ordering::Acquire)) };
    unsafe { orig() }
}

/// `0x0222_64D0`: `fwTimer::Update()`.
/// Unpauses world simulation cleanly once Photo Mode's camera is live and settled and keeps
/// cloth/hair/soft-body simulators unfrozen without locking any controller or player inputs.
unsafe extern "win64" fn hook_timer_update() {
    let b = BASE.load(Ordering::Acquire);
    if b != 0 {
        let pm_active = is_photo_mode_active();
        let pm_cam_live = is_photo_mode_camera_live();
        if !pm_active {
            PM_SETTLE_FRAMES.store(0, Ordering::Release);
            reset_freecam_state();
        } else if pm_cam_live {
            let cur = PM_SETTLE_FRAMES.load(Ordering::Acquire);
            if cur < LIVE_SETTLE_FRAMES {
                PM_SETTLE_FRAMES.store(cur + 1, Ordering::Release);
            }
        } else {
            PM_SETTLE_FRAMES.store(0, Ordering::Release);
        }

        let settled = pm_cam_live && PM_SETTLE_FRAMES.load(Ordering::Acquire) >= LIVE_SETTLE_FRAMES;
        let want_live = settled && is_live();
        let was_suppressing = LIVE_SUPPRESSING.load(Ordering::Acquire);

        if want_live {
            unsafe {
                let script_p = (b + RVA_SCRIPT_PAUSED) as *mut u8;
                let script_req = (b + RVA_SCRIPT_PAUSE_REQ) as *mut u8;
                let eng_p = (b + RVA_ENGINE_PAUSED) as *mut u8;
                let eng_req = (b + RVA_ENGINE_PAUSE_REQ) as *mut u8;
                let pool_p = (b + RVA_PAUSE_POOL_ACTIVE) as *mut u8;

                if !was_suppressing {
                    let sp = script_p.read_volatile() != 0 || script_req.read_volatile() != 0;
                    let ep = eng_p.read_volatile() != 0 || eng_req.read_volatile() != 0;
                    if sp || PM_CALLED_PAUSE.load(Ordering::Acquire) {
                        SAVED_SCRIPT_PAUSED.store(true, Ordering::Release);
                    }
                    if ep {
                        SAVED_ENGINE_PAUSED.store(true, Ordering::Release);
                    }
                    LIVE_SUPPRESSING.store(true, Ordering::Release);
                    unfreeze_world_physics(b);
                } else {
                    if ((b + RVA_ENTITY_FREEZE_FLAG) as *const u8).read_volatile() != 0 {
                        call_orig_entity_physics_freeze(0);
                    }
                    if is_sim_freeze_set(b) {
                        call_orig_sim_freeze_flag(0);
                    }
                }

                script_p.write_volatile(0);
                script_req.write_volatile(0);
                eng_p.write_volatile(0);
                eng_req.write_volatile(0);
                pool_p.write_volatile(0);
            }
        } else if was_suppressing {
            LIVE_SUPPRESSING.store(false, Ordering::Release);
            if pm_active {
                // User turned Live OFF while still inside Photo Mode: restore frozen world & physics.
                unsafe {
                    let script_p = (b + RVA_SCRIPT_PAUSED) as *mut u8;
                    let script_req = (b + RVA_SCRIPT_PAUSE_REQ) as *mut u8;
                    let script_unreq = (b + RVA_SCRIPT_UNPAUSE_REQ) as *mut u8;
                    let eng_req = (b + RVA_ENGINE_PAUSE_REQ) as *mut u8;

                    if SAVED_SCRIPT_PAUSED.load(Ordering::Acquire)
                        || PM_CALLED_PAUSE.load(Ordering::Acquire)
                        || !SAVED_ENGINE_PAUSED.load(Ordering::Acquire)
                    {
                        script_unreq.write_volatile(0);
                        script_req.write_volatile(1);
                        script_p.write_volatile(1);
                    }
                    if SAVED_ENGINE_PAUSED.load(Ordering::Acquire) {
                        eng_req.write_volatile(1);
                    }
                    refreeze_world_physics(b);
                }
            } else {
                // Exited Photo Mode while Live was ON: clear saved pause state & guarantee unfrozen physics.
                PM_CALLED_PAUSE.store(false, Ordering::Release);
                SAVED_SCRIPT_PAUSED.store(false, Ordering::Release);
                SAVED_ENGINE_PAUSED.store(false, Ordering::Release);
                unsafe {
                    if ((b + RVA_ENTITY_FREEZE_FLAG) as *const u8).read_volatile() != 0 {
                        call_orig_entity_physics_freeze(0);
                    }
                    if is_sim_freeze_set(b) {
                        call_orig_sim_freeze_flag(0);
                    }
                }
            }
        }
    }

    let orig: unsafe extern "win64" fn() =
        unsafe { std::mem::transmute(ORIG_TIMER_UPDATE.load(Ordering::Acquire)) };
    unsafe { orig() };

    if b != 0 && LIVE_SUPPRESSING.load(Ordering::Acquire) {
        unsafe {
            ((b + RVA_PAUSE_POOL_ACTIVE) as *mut u8).write_volatile(0);
            ((b + RVA_SCRIPT_PAUSED) as *mut u8).write_volatile(0);
            ((b + RVA_ENGINE_PAUSED) as *mut u8).write_volatile(0);
        }
    }
}

fn place_hook(
    name: &str,
    base: usize,
    rva: usize,
    entry: &[u8],
    rip_rel: &[usize],
    hook: usize,
    original: &AtomicUsize,
) {
    match unsafe { bbc_mods::detour::detour_or_chain(base + rva, entry, rip_rel, hook, original) } {
        Ok(mode) => tracing::info!("photo_mode: hooked {name} at +{rva:#x} ({mode})"),
        Err(e) => tracing::warn!("photo_mode: failed to hook {name} at +{rva:#x}: {e}"),
    }
}

pub fn install(base: usize) {
    BASE.store(base, Ordering::Release);
    // VISF (and any other mod that drives the camera or locks the controls) asks this before it
    // does, so Photo Mode's free camera always keeps its view and inputs.
    bbc_mods::set_photo_mode_probe(is_photo_mode_active);

    register(Switch {
        group: "Unlocked Photomode",
        key: "photo_mode.unlocked",
        label: "Unlocked Photomode",
        help: "Boundless Photo Studio free camera (fly anywhere through walls, cars, and floors; Left Stick moves, Right Stick looks, RT/LT raise/lower, Y hides UI + D-pad Up/Down zooms & Left/Right rolls, Click Left Stick resets) and unlocks camera movement while naked.",
        get: get_unlocked,
        set: set_unlocked,
    });
    register(Switch {
        group: "Unlocked Photomode",
        key: "photo_mode.live",
        label: "Live",
        help: "Keeps the game world and physics running live while Photo Mode is open instead of freezing time.",
        get: get_live,
        set: set_live,
    });

    place_hook(
        "camPhotoModeFreeCamera::Update",
        base,
        RVA_FREECAM_UPDATE,
        ENTRY_FREECAM_UPDATE,
        &[],
        hook_freecam_update as *const () as usize,
        &ORIG_FREECAM_UPDATE,
    );
    place_hook(
        "camPhotoModeDirector::SetDisableFreeCam",
        base,
        RVA_SET_DISABLE_FREECAM,
        ENTRY_SET_DISABLE_FREECAM,
        &[],
        hook_set_disable_freecam as *const () as usize,
        &ORIG_SET_DISABLE_FREECAM,
    );
    place_hook(
        "camPhotoModeDirector::Update",
        base,
        RVA_DIRECTOR_UPDATE,
        ENTRY_DIRECTOR_UPDATE,
        &[],
        hook_director_update as *const () as usize,
        &ORIG_DIRECTOR_UPDATE,
    );
    place_hook(
        "CPed::DoesMatchOutfitCondition",
        base,
        RVA_MATCH_OUTFIT_COND,
        ENTRY_MATCH_OUTFIT_COND,
        &[],
        hook_match_outfit_cond as *const () as usize,
        &ORIG_MATCH_OUTFIT_COND,
    );
    place_hook(
        "CPhotoModeFreeze::FreezeWorld",
        base,
        RVA_PM_FREEZE_WORLD,
        ENTRY_PM_FREEZE_WORLD,
        &[],
        hook_pm_freeze_world as *const () as usize,
        &ORIG_PM_FREEZE_WORLD,
    );
    place_hook(
        "SimFreezeFlag",
        base,
        RVA_PM_SIM_FREEZE_FLAG,
        ENTRY_PM_SIM_FREEZE_FLAG,
        &[],
        hook_pm_sim_freeze_flag as *const () as usize,
        &ORIG_PM_SIM_FREEZE_FLAG,
    );
    place_hook(
        "EntityPhysicsFreeze",
        base,
        RVA_ENTITY_PHYSICS_FREEZE,
        ENTRY_ENTITY_PHYSICS_FREEZE,
        &[],
        hook_entity_physics_freeze as *const () as usize,
        &ORIG_ENTITY_PHYSICS_FREEZE,
    );
    place_hook(
        "MISC::SET_GAME_PAUSED",
        base,
        RVA_SET_GAME_PAUSED,
        ENTRY_SET_GAME_PAUSED,
        &[],
        hook_set_game_paused as *const () as usize,
        &ORIG_SET_GAME_PAUSED,
    );
    place_hook(
        "fwTimer::IsPausePoolActive",
        base,
        RVA_IS_PAUSE_POOL_ACTIVE,
        ENTRY_IS_PAUSE_POOL_ACTIVE,
        RIP_REL_IS_PAUSE_POOL_ACTIVE,
        hook_is_pause_pool_active as *const () as usize,
        &ORIG_IS_PAUSE_POOL_ACTIVE,
    );
    place_hook(
        "fwTimer::Update",
        base,
        RVA_TIMER_UPDATE,
        ENTRY_TIMER_UPDATE,
        &[],
        hook_timer_update as *const () as usize,
        &ORIG_TIMER_UPDATE,
    );

    tracing::info!("photo_mode: Boundless Photo Studio + Live hooks installed");
}
