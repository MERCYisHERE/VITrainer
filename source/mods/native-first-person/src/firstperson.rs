//! Port of larpcity larp first-person (`55d0a172`): `crates/larp-hle/src/firstperson.rs`
//! `install_view_state` + native 1P/3P camera prompt (`0x5596_A781`). Wired from
//! `apps/larp/src/hooks.rs` `first_person` → `larp_hle::firstperson::install_view_state`.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

use crate::hooks::{call_targets, is_taken, ptr_ok, NativeFirstPersonHooks};
use larp_loader::callhook::{self, Regs};

const THIRD_PERSON: u32 = 0;
const FIRST_PERSON: u32 = 2;
const DEFAULT_TP_DIST: u32 = 2;
const NATIVE_FP_PROMPT_HASH: u32 = 0x5596_A781;
const FP_BLINK_LAYER: u32 = 0x11;
const PROMPT_FIRED_COUNT_AT: usize = 0xE94;
const PROMPT_FIRED_LIST_AT: usize = 0xE98;
const GP_META_AT: usize = 0x270;
const GP_META_FP_BLINK_AT: usize = 0x190;
const GP_FP_ACTIVE_AT: usize = 0xBEC;
const GP_SWITCHED_TO_TP_AT: usize = 0xBF1;
const GP_SWITCHED_TO_FP_AT: usize = 0xBF2;

const PATCH_AT: &[u8] = &[0xB8, 0x98, 0x01, 0x00, 0x00];
const PATCH_TO: &[u8] = &[0xB8, 0x01, 0x00, 0x00, 0x00];

/// The runner switches the view itself, on the same prompt: this plugin then adds the prompt and
/// the field of view, and keeps no view state of its own that could fight the runner's.
static RUNNER_VIEW: AtomicBool = AtomicBool::new(false);
/// The runner has the prompt's place too and has unlocked it. It may show it or, as an option of its own,
/// not (SUSPECT's is off by default), so it is asked for here as well: the title finds the one it has.
static RUNNER_PROMPT: AtomicBool = AtomicBool::new(false);
/// The prompt goes away once the view is back in third person.
static PROMPT_LEAVING: AtomicBool = AtomicBool::new(false);

struct ViewStateRuntime {
    base: usize,
    layout: crate::hooks::ViewStateLayout,
    after_stub: usize,
    set_view_mode: usize,
    get_pref_dist: usize,
    apply_dist_mode: usize,
    update_presets: usize,
    register_prompt: usize,
    prompt_fired: usize,
    prompt_mgr: usize,
    dominant_director: usize,
    gameplay_director: usize,
    prompt_patch: usize,
}

static ON: AtomicBool = AtomicBool::new(false);
static APPLIED: AtomicBool = AtomicBool::new(false);
static VS_RT: OnceLock<ViewStateRuntime> = OnceLock::new();

thread_local! {
    static VS_CALLS: RefCell<Vec<(u64, u64)>> = const { RefCell::new(Vec::new()) };
}

struct ViewStateOps {
    set_view_mode: unsafe fn(*mut u8, u32),
    get_pref_dist: unsafe fn(*mut u8) -> u32,
    apply_dist_mode: unsafe fn(*mut u8, u32, u32),
    update_presets: unsafe fn(*mut u8),
    is_gameplay_dominant: fn() -> bool,
    native_fp_pressed: fn() -> bool,
}

fn title_native_fp_pressed() -> bool {
    let Some(rt) = VS_RT.get() else {
        return false;
    };
    unsafe {
        let mgr = (rt.prompt_mgr as *const u64).read_unaligned();
        if !ptr_ok(mgr) {
            return false;
        }
        let count = (mgr as *const u8)
            .add(PROMPT_FIRED_COUNT_AT)
            .cast::<u32>()
            .read_unaligned();
        let list = (mgr as *const u8)
            .add(PROMPT_FIRED_LIST_AT)
            .cast::<u64>()
            .read_unaligned();
        if count == 0 || !ptr_ok(list) {
            return false;
        }
        let f = std::mem::transmute::<usize, extern "C" fn(u32, u64, u32) -> u8>(rt.prompt_fired);
        f(count, list, NATIVE_FP_PROMPT_HASH) != 0
    }
}

fn title_is_gameplay_dominant() -> bool {
    let Some(rt) = VS_RT.get() else {
        return false;
    };
    unsafe {
        let dom = (rt.dominant_director as *const u64).read_unaligned();
        let gp = (rt.gameplay_director as *const u64).read_unaligned();
        gp != 0 && dom == gp
    }
}

fn should_suppress_cam_blink(
    layer: u32,
    fx_hash: u32,
    fp_blink_hash: u32,
    gameplay_dominant: bool,
    gp_fp_active: bool,
    gp_switched_to_tp: bool,
    gp_switched_to_fp: bool,
) -> bool {
    layer == FP_BLINK_LAYER
        && fp_blink_hash != 0
        && fx_hash == fp_blink_hash
        && gameplay_dominant
        && gp_fp_active
        && !gp_switched_to_tp
        && !gp_switched_to_fp
}

unsafe extern "C" fn cam_postfx_start_entered(regs: *mut Regs) {
    if !crate::ENABLED.load(Ordering::Acquire) { return; }
    let regs = unsafe { &mut *regs };
    let layer = regs.rdx as u32;
    if layer != FP_BLINK_LAYER {
        return;
    }
    let Some(rt) = VS_RT.get() else {
        return;
    };
    let suppress = unsafe {
        let gp = (rt.gameplay_director as *const u64).read_unaligned();
        if !ptr_ok(gp) {
            return;
        }
        let p = gp as *const u8;
        let meta = p.add(GP_META_AT).cast::<u64>().read_unaligned();
        if !ptr_ok(meta) {
            return;
        }
        let fp_blink_hash = (meta as *const u8)
            .add(GP_META_FP_BLINK_AT)
            .cast::<u32>()
            .read_unaligned();
        should_suppress_cam_blink(
            layer,
            regs.rcx as u32,
            fp_blink_hash,
            title_is_gameplay_dominant(),
            p.add(GP_FP_ACTIVE_AT).read() != 0,
            p.add(GP_SWITCHED_TO_TP_AT).read() != 0,
            p.add(GP_SWITCHED_TO_FP_AT).read() != 0,
        )
    };
    if suppress {
        regs.rcx = 0;
    }
}

unsafe fn title_set_view_mode(vs: *mut u8, mode: u32) {
    if let Some(rt) = VS_RT.get() {
        unsafe {
            std::mem::transmute::<usize, extern "C" fn(*mut u8, u32)>(rt.set_view_mode)(vs, mode)
        };
    }
}

unsafe fn title_get_pref_dist(vs: *mut u8) -> u32 {
    if let Some(rt) = VS_RT.get() {
        unsafe { std::mem::transmute::<usize, extern "C" fn(*mut u8) -> u32>(rt.get_pref_dist)(vs) }
    } else {
        DEFAULT_TP_DIST
    }
}

unsafe fn title_apply_dist_mode(vs: *mut u8, dist: u32, fallback_ac: u32) {
    if let Some(rt) = VS_RT.get() {
        unsafe {
            std::mem::transmute::<usize, extern "C" fn(*mut u8, u32, u32)>(rt.apply_dist_mode)(
                vs,
                dist,
                fallback_ac,
            )
        };
    }
}

unsafe fn title_update_presets(vs: *mut u8) {
    if let Some(rt) = VS_RT.get() {
        unsafe { std::mem::transmute::<usize, extern "C" fn(*mut u8)>(rt.update_presets)(vs) };
    }
}

unsafe fn step_view_state(
    vs: *mut u8,
    layout: &crate::hooks::ViewStateLayout,
    ops: &ViewStateOps,
    on_flag: &AtomicBool,
    applied_flag: &AtomicBool,
) {
    unsafe {
        let mode_ptr = vs.add(layout.mode_at).cast::<u32>();
        let override_target = vs
            .add(layout.override_target_at)
            .cast::<i32>()
            .read_unaligned();
        let suppress_frame = vs.add(layout.suppress_frame_at).read();
        let suspended_fp_ptr = vs.add(layout.suspended_fp_at);
        let override_active = vs.add(layout.override_active_at).read();
        let pref_tp_ptr = vs.add(layout.pref_tp_at);
        let ped_forbids_fp = vs.add(layout.ped_forbids_fp_at).read();
        let user_toggled_ptr = vs.add(layout.user_toggled_at);
        let use_pref_dist = vs.add(layout.use_pref_dist_at).read();
        let director_override = vs.add(layout.director_override_at).read();

        let ext_suppress = {
            let owner = vs
                .add(layout.suppress_owner_at)
                .cast::<u64>()
                .read_unaligned();
            let flag_ptr = vs
                .add(layout.suppress_flag_ptr_at)
                .cast::<u64>()
                .read_unaligned();
            owner != 0 && ptr_ok(flag_ptr) && (flag_ptr as *const u8).read_unaligned() != 0
        };

        let mode = mode_ptr.read_unaligned();
        let suspended_fp = suspended_fp_ptr.read();
        let gameplay_dominant = (ops.is_gameplay_dominant)();

        let blocked_for_entry = suppress_frame != 0
            || ped_forbids_fp != 0
            || (override_active != 0 && override_target == THIRD_PERSON as i32);
        let suppressed =
            blocked_for_entry || suspended_fp != 0 || director_override != 0 || ext_suppress;

        // Mirror `view_state::Update`'s native prompt guards before syncing option state,
        // then let the title's own prompt handler apply the toggle right below.
        if (ops.native_fp_pressed)() {
            if director_override == 0 {
                if mode == THIRD_PERSON {
                    if !blocked_for_entry {
                        on_flag.store(true, Ordering::Release);
                        applied_flag.store(true, Ordering::Relaxed);
                    }
                } else {
                    on_flag.store(false, Ordering::Release);
                    applied_flag.store(false, Ordering::Relaxed);
                }
            }
            return;
        }

        if on_flag.load(Ordering::Acquire) {
            let applied = applied_flag.load(Ordering::Relaxed);
            if gameplay_dominant && !suppressed && (!applied || mode == THIRD_PERSON) {
                (ops.set_view_mode)(vs, FIRST_PERSON);
                user_toggled_ptr.write(1);
                pref_tp_ptr.write(0);
                (ops.update_presets)(vs);
                applied_flag.store(true, Ordering::Relaxed);
            }
            return;
        }

        if !applied_flag.load(Ordering::Relaxed) {
            return;
        }

        suspended_fp_ptr.write(0);
        if !gameplay_dominant || director_override != 0 {
            return;
        }

        applied_flag.store(false, Ordering::Relaxed);
        (ops.set_view_mode)(vs, THIRD_PERSON);
        if use_pref_dist != 0 {
            let dist = (ops.get_pref_dist)(vs);
            (ops.apply_dist_mode)(vs, if dist == 0 { DEFAULT_TP_DIST } else { dist }, 1);
        }
        user_toggled_ptr.write(1);
        pref_tp_ptr.write(1);
        (ops.update_presets)(vs);
    }
}

unsafe extern "C" fn view_state_pre_toggle_entered(regs: *mut Regs) {
    if !crate::ENABLED.load(Ordering::Acquire) && !APPLIED.load(Ordering::Acquire) { return; }
    let regs = unsafe { &mut *regs };
    let Some(rt) = VS_RT.get() else {
        return;
    };
    if !ptr_ok(regs.rcx) {
        return;
    }
    VS_CALLS.with(|c| c.borrow_mut().push((regs.ret, regs.rcx)));
    regs.ret = rt.after_stub as u64;
}

unsafe extern "C" fn view_state_pre_toggle_returned(_rax: u64, slot: *mut u64) {
    let Some((ret, vs)) = VS_CALLS.with(|c| c.borrow_mut().pop()) else {
        std::process::abort();
    };
    unsafe { *slot = ret };
    let Some(rt) = VS_RT.get() else {
        return;
    };
    const OPS: ViewStateOps = ViewStateOps {
        set_view_mode: title_set_view_mode,
        get_pref_dist: title_get_pref_dist,
        apply_dist_mode: title_apply_dist_mode,
        update_presets: title_update_presets,
        is_gameplay_dominant: title_is_gameplay_dominant,
        native_fp_pressed: title_native_fp_pressed,
    };
    if crate::ENABLED.load(Ordering::Acquire) {
        unsafe { step_view_state(vs as *mut u8, &rt.layout, &OPS, &ON, &APPLIED) };
    } else if APPLIED.load(Ordering::Acquire) {
        ON.store(false, Ordering::Release);
        let ops = ViewStateOps { native_fp_pressed: || false, ..OPS };
        unsafe { step_view_state(vs as *mut u8, &rt.layout, &ops, &ON, &APPLIED) };
    }
}

fn should_inject_native_fp_prompt(mgr: u64, existing_hash: u32, ctx: u64) -> bool {
    ptr_ok(mgr) && ptr_ok(ctx) && existing_hash != NATIVE_FP_PROMPT_HASH
}

unsafe extern "C" fn register_prompt_entered(regs: *mut Regs) {
    if !crate::ENABLED.load(Ordering::Acquire) && !PROMPT_LEAVING.load(Ordering::Acquire) { return; }
    let Some(rt) = VS_RT.get() else {
        return;
    };
    let r = unsafe { &*regs };
    if !should_inject_native_fp_prompt(r.rcx, r.rdx as u32, r.r8) {
        return;
    }
    unsafe {
        std::mem::transmute::<usize, extern "C" fn(u64, u32, u64) -> u64>(rt.register_prompt)(
            r.rcx,
            NATIVE_FP_PROMPT_HASH,
            r.r8,
        );
    }
}

/// Validates every hook/patch site before any title bytes are modified.
///
/// # Safety
/// Mapped title image at `base`.
pub unsafe fn precheck_view_state(base: usize, p: &NativeFirstPersonHooks) -> Result<(), String> {
    let ours = |site: usize, target: usize| call_targets(base + site, base + target);
    if !ours(p.view_state_pre_toggle_call, p.view_state_pre_toggle_target)
        && !is_taken(base, base + p.view_state_pre_toggle_call)
    {
        return Err(format!(
            "view_state_pre_toggle_call mismatch at title+{:#x}",
            p.view_state_pre_toggle_call
        ));
    }
    let patch_site = base + p.native_prompt_allow_patch;
    let found = unsafe { std::slice::from_raw_parts(patch_site as *const u8, PATCH_AT.len()) };
    if found != PATCH_AT && found != PATCH_TO {
        return Err(format!(
            "native_prompt_allow_patch mismatch at title+{:#x}: {found:02x?}",
            p.native_prompt_allow_patch
        ));
    }
    if !ours(p.register_prompt_call, p.register_prompt_target)
        && !is_taken(base, base + p.register_prompt_call)
    {
        return Err(format!(
            "register_prompt_call mismatch at title+{:#x}",
            p.register_prompt_call
        ));
    }
    if !ours(p.cam_postfx_start_call, p.cam_postfx_start_target)
        && !is_taken(base, base + p.cam_postfx_start_call)
    {
        return Err(format!(
            "cam_postfx_start_call mismatch at title+{:#x}",
            p.cam_postfx_start_call
        ));
    }
    Ok(())
}

/// Allocates the return stub and initializes runtime addresses before pausing threads.
pub fn prepare_view_state(base: usize, p: &NativeFirstPersonHooks) -> Result<(), String> {
    let after_stub = callhook::after_stub(view_state_pre_toggle_returned)
        .map_err(|e| format!("after_stub failed: {e}"))?;
    let _ = VS_RT.set(ViewStateRuntime {
        base,
        layout: p.view_state_layout,
        after_stub,
        set_view_mode: base + p.set_view_mode,
        get_pref_dist: base + p.get_pref_dist,
        apply_dist_mode: base + p.apply_dist_mode,
        update_presets: base + p.update_presets,
        register_prompt: base + p.register_prompt_target,
        prompt_fired: base + p.prompt_fired,
        prompt_mgr: base + p.prompt_mgr,
        dominant_director: base + p.dominant_director,
        gameplay_director: base + p.gameplay_director,
        prompt_patch: base + p.native_prompt_allow_patch,
    });
    Ok(())
}

pub(crate) fn set_enabled(enabled: bool) {
    if !enabled { ON.store(false, Ordering::Release); }
    // A runner's first person can only be left with the prompt: it stays until then.
    let stays = !enabled && RUNNER_VIEW.load(Ordering::Acquire)
        && VS_RT.get().is_some_and(|rt| unsafe { crate::fov::view_is_first_person(rt.base) });
    PROMPT_LEAVING.store(stays, Ordering::Release);
    if !stays { set_prompt_allowed(enabled); }
}

/// Takes the prompt away once the runner's first person was left.
pub(crate) fn finish_leaving() {
    if PROMPT_LEAVING.load(Ordering::Acquire) { set_enabled(false); }
}

/// Takes everything back at once.
pub(crate) fn shut_down() {
    ON.store(false, Ordering::Release);
    PROMPT_LEAVING.store(false, Ordering::Release);
    set_prompt_allowed(false);
}

fn set_prompt_allowed(enabled: bool) {
    if RUNNER_PROMPT.load(Ordering::Acquire) { return; }
    let Some(rt) = VS_RT.get() else { return; };
    let (expected, desired) = if enabled { (PATCH_AT, PATCH_TO) } else { (PATCH_TO, PATCH_AT) };
    let found = unsafe { std::slice::from_raw_parts(rt.prompt_patch as *const u8, expected.len()) };
    if found == expected {
        let result = crate::thread_pause::with_other_threads_paused(|| unsafe {
            callhook::patch_bytes(rt.prompt_patch, expected, desired)
        });
        if result.is_err() { crate::log::line("NativeFirstPerson: prompt gate patch failed"); }
    }
}

/// Applies all pre-validated view-state hooks and byte patches.
///
/// # Safety
/// Mapped title at `base`; caller must have run [`precheck_view_state`] and
/// [`prepare_view_state`] and paused other threads.
pub unsafe fn install_view_state_hooks(base: usize, p: &NativeFirstPersonHooks) -> bool {
    let site = base + p.view_state_pre_toggle_call;
    let target = base + p.view_state_pre_toggle_target;
    let runner_view = is_taken(base, site);
    RUNNER_VIEW.store(runner_view, Ordering::Release);
    if !runner_view
        && unsafe { crate::restore::redirect_call(site, target, view_state_pre_toggle_entered) }.is_err()
    {
        return false;
    }
    let runner_prompt = is_taken(base, base + p.register_prompt_call);
    RUNNER_PROMPT.store(runner_prompt, Ordering::Release);
    if !unsafe { install_prompt(base, p) } {
        return false;
    }
    is_taken(base, base + p.cam_postfx_start_call)
        || unsafe {
            crate::restore::redirect_call(
                base + p.cam_postfx_start_call,
                base + p.cam_postfx_start_target,
                cam_postfx_start_entered,
            )
        }
        .is_ok()
}

/// What the runner does itself, for the log.
pub(crate) fn runner_parts() -> Option<&'static str> {
    match (RUNNER_VIEW.load(Ordering::Acquire), RUNNER_PROMPT.load(Ordering::Acquire)) {
        (true, true) => Some("the runner switches the view and has a prompt of its own; the prompt is asked for here too, and the field of view is this plugin's"),
        (true, false) => Some("the runner switches the view; the prompt and the field of view are this plugin's"),
        (false, true) => Some("the runner has a prompt of its own; it is asked for here too"),
        (false, false) => None,
    }
}

/// The camera menu's first-person prompt.
///
/// # Safety
/// As [`install_view_state_hooks`].
unsafe fn install_prompt(base: usize, p: &NativeFirstPersonHooks) -> bool {
    let patch_site = base + p.native_prompt_allow_patch;
    let found = unsafe { std::slice::from_raw_parts(patch_site as *const u8, PATCH_AT.len()) };
    if found != PATCH_TO
        && unsafe { callhook::patch_bytes(patch_site, PATCH_AT, PATCH_TO) }.is_err()
    {
        return false;
    }

    // A runner's hook there stays: it runs after ours.
    let site = base + p.register_prompt_call;
    let code = unsafe { std::slice::from_raw_parts(site as *const u8, 5) };
    let Some(target) = crate::hooks::rel32_call_target(code, site) else { return false; };
    unsafe { crate::restore::redirect_call(site, target, register_prompt_entered) }.is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hooks::HOOKS;
    use std::cell::Cell;

    thread_local! {
        static MOCK_DOMINANT: Cell<bool> = const { Cell::new(true) };
        static MOCK_PRESSED: Cell<bool> = const { Cell::new(false) };
        static MOCK_PREF_DIST: Cell<u32> = const { Cell::new(2) };
        static MOCK_SET_CALLS: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
        static MOCK_DIST_CALLS: RefCell<Vec<(u32, u32)>> = const { RefCell::new(Vec::new()) };
        static MOCK_PRESET_CALLS: Cell<u32> = const { Cell::new(0) };
    }

    unsafe fn mock_set_view_mode(vs: *mut u8, mode: u32) {
        MOCK_SET_CALLS.with(|c| c.borrow_mut().push(mode));
        unsafe {
            vs.add(HOOKS.view_state_layout.mode_at)
                .cast::<u32>()
                .write(mode)
        };
    }

    unsafe fn mock_get_pref_dist(_vs: *mut u8) -> u32 {
        MOCK_PREF_DIST.with(Cell::get)
    }

    unsafe fn mock_apply_dist_mode(_vs: *mut u8, dist: u32, fallback_ac: u32) {
        MOCK_DIST_CALLS.with(|c| c.borrow_mut().push((dist, fallback_ac)));
    }

    unsafe fn mock_update_presets(_vs: *mut u8) {
        MOCK_PRESET_CALLS.with(|c| c.set(c.get() + 1));
    }

    fn mock_is_dominant() -> bool {
        MOCK_DOMINANT.with(Cell::get)
    }

    fn mock_native_pressed() -> bool {
        MOCK_PRESSED.with(Cell::get)
    }

    const MOCK_OPS: ViewStateOps = ViewStateOps {
        set_view_mode: mock_set_view_mode,
        get_pref_dist: mock_get_pref_dist,
        apply_dist_mode: mock_apply_dist_mode,
        update_presets: mock_update_presets,
        is_gameplay_dominant: mock_is_dominant,
        native_fp_pressed: mock_native_pressed,
    };

    fn reset_mocks() {
        MOCK_DOMINANT.with(|c| c.set(true));
        MOCK_PRESSED.with(|c| c.set(false));
        MOCK_PREF_DIST.with(|c| c.set(2));
        MOCK_SET_CALLS.with(|c| c.borrow_mut().clear());
        MOCK_DIST_CALLS.with(|c| c.borrow_mut().clear());
        MOCK_PRESET_CALLS.with(|c| c.set(0));
    }

    #[test]
    fn native_prompt_toggle_and_restore_cycle() {
        reset_mocks();
        let mut vs = [0u8; 0x100];
        let on_flag = AtomicBool::new(false);
        let applied_flag = AtomicBool::new(false);

        // User presses native FP prompt in third-person -> marks ON & APPLIED.
        MOCK_PRESSED.with(|c| c.set(true));
        unsafe {
            step_view_state(
                vs.as_mut_ptr(),
                &HOOKS.view_state_layout,
                &MOCK_OPS,
                &on_flag,
                &applied_flag,
            )
        };
        assert!(on_flag.load(Ordering::Acquire));
        assert!(applied_flag.load(Ordering::Acquire));
        assert!(MOCK_SET_CALLS.with(|c| c.borrow().is_empty()));

        // Next tick with prompt no longer pressed and game still in 3P -> forces 1P.
        MOCK_PRESSED.with(|c| c.set(false));
        unsafe {
            step_view_state(
                vs.as_mut_ptr(),
                &HOOKS.view_state_layout,
                &MOCK_OPS,
                &on_flag,
                &applied_flag,
            )
        };
        assert_eq!(
            MOCK_SET_CALLS.with(|c| c.borrow().clone()),
            vec![FIRST_PERSON]
        );
        assert_eq!(vs[HOOKS.view_state_layout.user_toggled_at], 1);
        assert_eq!(vs[HOOKS.view_state_layout.pref_tp_at], 0);
        assert_eq!(MOCK_PRESET_CALLS.with(Cell::get), 1);

        // Turn OFF via flag -> restores 3P and applies preferred distance when enabled.
        on_flag.store(false, Ordering::Release);
        vs[HOOKS.view_state_layout.use_pref_dist_at] = 1;
        MOCK_PREF_DIST.with(|c| c.set(0));
        unsafe {
            step_view_state(
                vs.as_mut_ptr(),
                &HOOKS.view_state_layout,
                &MOCK_OPS,
                &on_flag,
                &applied_flag,
            )
        };
        assert!(!applied_flag.load(Ordering::Acquire));
        assert_eq!(
            MOCK_SET_CALLS.with(|c| c.borrow().clone()),
            vec![FIRST_PERSON, THIRD_PERSON]
        );
        assert_eq!(
            MOCK_DIST_CALLS.with(|c| c.borrow().clone()),
            vec![(DEFAULT_TP_DIST, 1)]
        );
        assert_eq!(vs[HOOKS.view_state_layout.pref_tp_at], 1);
    }

    #[test]
    fn suppress_cam_blink_only_when_active_in_gameplay() {
        assert!(should_suppress_cam_blink(
            FP_BLINK_LAYER,
            42,
            42,
            true,
            true,
            false,
            false
        ));
        assert!(!should_suppress_cam_blink(
            FP_BLINK_LAYER,
            42,
            42,
            false,
            true,
            false,
            false
        ));
        assert!(!should_suppress_cam_blink(
            FP_BLINK_LAYER,
            42,
            42,
            true,
            true,
            true,
            false
        ));
        assert!(!should_suppress_cam_blink(
            FP_BLINK_LAYER,
            42,
            42,
            true,
            true,
            false,
            true
        ));
        assert!(!should_suppress_cam_blink(
            0x10, 42, 42, true, true, false, false
        ));
    }

    #[test]
    fn inject_prompt_checks_ptrs_and_skips_duplicate() {
        assert!(should_inject_native_fp_prompt(0x20000, 0x1234, 0x30000));
        assert!(!should_inject_native_fp_prompt(
            0x20000,
            NATIVE_FP_PROMPT_HASH,
            0x30000
        ));
        assert!(!should_inject_native_fp_prompt(0, 0x1234, 0x30000));
    }
}
