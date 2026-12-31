//! `vitrainer-bbc.asi` â€” Native VITrainer plugin embedding BBC Mods directly into VITrainer:
//! - Classic Mode (Free Combat, Steal Any Car, Kill Essential Characters, Kill Mission Allies,
//!   Free Karma, Reset Karma & Relationship to Positive Max)
//! - Undress Wheel (CLOTHES tab in loadout wheel)
//! - Mandy & Vicky Wardrobe Tab (safehouse wardrobe mix-and-match tab)
//! - Chainsaw Weapon (WIP) (playable gas chainsaw with native icon, audio, IK, gore VFX)
//! - VI CBBE â€” Body Studio & Naked Wardrobe (live morphs, hyper-bones, presets, Wardrobe Body Studio & Naked outfit)
//!
//! When BBC Mod Manager (`bbc_mods.dll`) is detected in the process, this plugin yields
//! completely (installs ZERO hooks) and reports `overridden = 1` so BBC Mod Manager stays
//! in sole control. When `bbc_mods.dll` is not loaded, all 5 mods run standalone inside
//! VITrainer and are controlled live from VITrainer's `BBC Mods` menu via C-ABI exports.

mod early_mods;
mod game_dir;
mod photo_mode;
mod phone_folder;
mod rpc;
mod optional_mods;

use std::ffi::{c_char, c_void};
use std::fs::OpenOptions;
use std::path::PathBuf;
use std::sync::Once;
use std::sync::atomic::{AtomicBool, Ordering};

use std::os::windows::ffi::OsStrExt;
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress, LoadLibraryW};

const VITRAINER_OK: i32 = 0;
const VITRAINER_ERR_INVALID_ARG: i32 = 1;
const VITRAINER_ERR_ABI_MISMATCH: i32 = 2;
const VITRAINER_ABI_MAJOR: u16 = 1;
const VITRAINER_ABI_MINOR: u16 = 2;
const VITRAINER_LOG_INFO: i32 = 2;
const VITRAINER_LOG_WARN: i32 = 3;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct VitrainerStrView {
    pub data: *const c_char,
    pub len: usize,
}

impl VitrainerStrView {
    const fn from_static(s: &'static str) -> Self {
        Self {
            data: s.as_ptr() as *const c_char,
            len: s.len(),
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct VitrainerTargetImageInfoV1 {
    pub size: u32,
    pub coff_timestamp: u32,
    pub base_address: u64,
    pub image_size: u64,
    pub build: VitrainerStrView,
}

#[repr(C)]
pub struct VitrainerPluginInfoV1 {
    pub size: u32,
    pub abi_major: u16,
    pub abi_minor: u16,
    pub name: VitrainerStrView,
    pub version: VitrainerStrView,
    pub author: VitrainerStrView,
}

#[repr(C)]
pub struct VitrainerHostApiV1 {
    pub size: u32,
    pub abi_major: u16,
    pub abi_minor: u16,
    pub ctx: *mut c_void,
    pub log: Option<unsafe extern "C" fn(*mut c_void, i32, VitrainerStrView)>,
    pub register_tick: *const c_void,
    pub unregister_tick: *const c_void,
    pub query_capability: *const c_void,
    pub register_ui: *const c_void,
    pub unregister_ui: *const c_void,
    pub invoke_native: *const c_void,
    pub invoke_interface: *const c_void,
    pub resolve_native_name: *const c_void,
    pub is_menu_open: *const c_void,
    pub target_image: Option<unsafe extern "C" fn(*mut c_void, *mut VitrainerTargetImageInfoV1) -> i32>,
}

static INIT_ONCE: Once = Once::new();
static OVERRIDDEN: AtomicBool = AtomicBool::new(false);
static READY: AtomicBool = AtomicBool::new(false);
static PHOTO_READY: AtomicBool = AtomicBool::new(false);
static GAME_BASE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static CT_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

// ModMee content-tag unlock (GTA VI 1.0.2.1): enables a piece's content tag in the
// game's active set (RVA_CT_SET) before adding it to an outfit so cross-body clothes,
// NPC pieces, and anatomy items are not rejected with "did not fit".
const RVA_CT_PIECE: usize = 0x03E4_9960;
const SIG_CT_PIECE: &[u8] = &[0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x20, 0x89, 0xD6, 0x89, 0xCA, 0x44, 0x89, 0xC3];
const RVA_CT_ENABLE: usize = 0x0277_6A40;
const SIG_CT_ENABLE: &[u8] = &[0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x8B, 0x05, 0x8E, 0x2A, 0x13, 0x05];
const RVA_CT_SET: usize = 0x078A_94D8;
const CT_WOMEN_LOWER: u64 = 0xE70F_1EC0_5867_9A99;

unsafe fn site_matches(base: usize, rva: usize, expected: &[u8]) -> bool {
    let ptr = (base + rva) as *const u8;
    unsafe { std::slice::from_raw_parts(ptr, expected.len()) == expected }
}

unsafe fn ct_in_set(base: usize, tag: u64) -> bool {
    let s = base + RVA_CT_SET;
    let n = unsafe { std::ptr::read_unaligned((s + 4) as *const u32) };
    if n > 4096 {
        return true;
    }
    if n == 0 {
        return false;
    }
    let data = unsafe { std::ptr::read_unaligned((s + 8) as *const usize) };
    if data < 0x10000 {
        return true;
    }
    for i in 0..n as usize {
        let t = unsafe { std::ptr::read_unaligned((data + i * 8) as *const u64) };
        if t == tag {
            return true;
        }
    }
    false
}

fn allow_content_tag_impl(hash: u32, variant: u32) {
    let base = GAME_BASE.load(Ordering::Acquire);
    if base == 0 || hash == 0 {
        return;
    }
    unsafe {
        if !site_matches(base, RVA_CT_PIECE, SIG_CT_PIECE)
            || !site_matches(base, RVA_CT_ENABLE, SIG_CT_ENABLE)
        {
            return;
        }
        let get_piece: extern "C" fn(u32, u32, u32) -> usize =
            std::mem::transmute(base + RVA_CT_PIECE);
        let entry = get_piece(hash, variant, 0);
        if entry < 0x10000 {
            return;
        }
        let tag = std::ptr::read_unaligned((entry + 8) as *const u64);
        if tag == 0 || tag == CT_WOMEN_LOWER {
            return;
        }
        let _guard = CT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        if ct_in_set(base, tag) {
            return;
        }
        let enable_tag: extern "C" fn(u64) = std::mem::transmute(base + RVA_CT_ENABLE);
        enable_tag(tag);
    }
}

fn host_log(host: &VitrainerHostApiV1, level: i32, msg: &str) {
    if let Some(f) = host.log {
        let view = VitrainerStrView {
            data: msg.as_ptr() as *const c_char,
            len: msg.len(),
        };
        unsafe { f(host.ctx, level, view) };
    }
}

fn log_folder() -> PathBuf {
    bbc_mods::start::current_exe()
        .ok()
        .and_then(|p| p.parent().map(PathBuf::from))
        .map(|d| {
            if d.file_name().is_some_and(|n| n.eq_ignore_ascii_case("bin")) {
                d.parent().map(PathBuf::from).unwrap_or(d)
            } else {
                d
            }
        })
        .unwrap_or_else(|| PathBuf::from("."))
        .join("logs")
}

fn init_logging() {
    let log_dir = log_folder();
    let _ = std::fs::create_dir_all(&log_dir);
    // A native runner that cannot start falls back to the classic one: keep its log.
    let native = bbc_mods::start::native_base().is_some();
    let log_path = log_dir.join(if native { "vitrainer-bbc-native.log" } else { "vitrainer-bbc.log" });
    if let Ok(file) = OpenOptions::new().create(true).write(true).truncate(true).open(&log_path) {
        let _ = tracing_subscriber::fmt()
            .with_ansi(false)
            .with_target(false)
            .with_writer(std::sync::Mutex::new(file))
            .try_init();
    }
}

/// Reads the mapped title image's PE TLS slot index (preferring GTA 6 1.0.2.1 `_tls_index` at `0x06E0_8B2C`,
/// with fallback to the PE TLS directory `AddressOfIndex`; live slot resolution also runs automatically in `bbc-host`).
unsafe fn read_title_tls_index(base: usize, image_size: usize) -> u32 {
    if base < 0x10000 || image_size < 0x1000 {
        return u32::MAX;
    }
    const RVA_GAME_TLS_INDEX: usize = 0x06E0_8B2C;
    if RVA_GAME_TLS_INDEX + 4 <= image_size {
        let idx = unsafe { ((base + RVA_GAME_TLS_INDEX) as *const u32).read_unaligned() };
        if idx < 128 {
            return idx;
        }
    }
    if unsafe { (base as *const u16).read_unaligned() } != 0x5A4D {
        return u32::MAX;
    }
    let pe_off = unsafe { ((base + 0x3C) as *const u32).read_unaligned() } as usize;
    if pe_off > 0x1000 || unsafe { ((base + pe_off) as *const u32).read_unaligned() } != 0x0000_4550 {
        return u32::MAX;
    }
    if unsafe { ((base + pe_off + 24) as *const u16).read_unaligned() } != 0x020B {
        return u32::MAX;
    }
    let tls_dir_rva =
        unsafe { ((base + pe_off + 24 + 112 + 9 * 8) as *const u32).read_unaligned() } as usize;
    if tls_dir_rva != 0 && tls_dir_rva + 24 <= image_size {
        let index_ptr = unsafe { ((base + tls_dir_rva + 16) as *const usize).read_unaligned() };
        if index_ptr >= base && index_ptr + 4 <= base + image_size {
            return unsafe { (index_ptr as *const u32).read_unaligned() };
        }
    }
    u32::MAX
}

fn is_bbc_dll_loaded() -> bool {
    !unsafe { GetModuleHandleA(b"bbc_mods.dll\0".as_ptr()) }.is_null()
}

fn detour_bridge(
    target: usize,
    entry: &[u8],
    rip_rel: &[usize],
    hook: usize,
    original: &std::sync::atomic::AtomicUsize,
) -> Result<(), String> {
    unsafe { bbc_mods::detour::detour_or_chain(target, entry, rip_rel, hook, original).map(|_| ()) }
}

fn call_site_bridge(target: usize, old: &[u8; 5], hook: usize) -> Result<(), String> {
    unsafe { bbc_mods::detour::call_site(target, old, hook) }
}

fn initialize_lucia_emotes(base:usize,tls_index:u32,external_bbc:bool) {
    if tls_index==u32::MAX {return;}
    let loaded=!unsafe{GetModuleHandleA(c"lucia_emotes.dll".as_ptr().cast())}.is_null();
    let installed=external_bbc && bbc_mods::start::current_exe().ok().and_then(|e|e.parent().map(|p|{
        [p.join("mods/lucia_emotes.dll"),p.join("bin/mods/lucia_emotes.dll"),
         p.parent().unwrap_or(p).join("mods/lucia_emotes.dll")].iter().any(|f|f.is_file())
    })).unwrap_or(false);
    if loaded||installed {tracing::info!("Lucia Emotes: external plugin owns the wheel");return;}
    lucia_emotes::init_embedded(base,tls_index);
}
#[unsafe(no_mangle)]
pub extern "C" fn vitrainer_lucia_emotes_ready()->u8 {u8::from(lucia_emotes::ready())}

// A bundled car plugin is idempotent even when the legacy proxy or BBC initialized it first.
fn initialize_car_wardrobe(base: usize, tls_index: u32) {
    if tls_index == u32::MAX {
        tracing::warn!("car wardrobe: title TLS index not available");
        return;
    }
    let mut module = unsafe { GetModuleHandleA(c"car_wardrobe.dll".as_ptr().cast()) };
    if module.is_null() {
        let Ok(exe) = bbc_mods::start::current_exe() else { return };
        let Some(dir) = exe.parent() else { return };
        for root in [Some(dir), dir.parent()].into_iter().flatten() {
            let dll = root.join("mods").join("car_wardrobe.dll");
            if !dll.is_file() { continue; }
            let path: Vec<u16> = dll.as_os_str().encode_wide().chain(Some(0)).collect();
            module = unsafe { LoadLibraryW(path.as_ptr()) };
            if !module.is_null() { break; }
        }
    }
    if module.is_null() {
        tracing::warn!("car wardrobe: installed DLL not found");
        return;
    }
    // Only call our idempotent ABI. An external release without it owns its own initialization.
    if unsafe { GetProcAddress(module, c"vi_car_wardrobe_status".as_ptr().cast()) }.is_none() {
        tracing::info!("car wardrobe: external BBC plugin detected");
        return;
    }
    let start = unsafe { GetProcAddress(module, c"vi_car_wardrobe_start".as_ptr().cast()) }
        .or_else(|| unsafe { GetProcAddress(module, c"bbc_mod_init".as_ptr().cast()) });
    if let Some(init) = start {
        let init: extern "C" fn(usize, u32) -> i32 = unsafe { std::mem::transmute(init) };
        let status = init(base, tls_index);
        tracing::info!("car wardrobe: runtime initialization returned {status}");
    }
}

/// Sets the selected mods up. The order matters: later ones chain onto the hooks of earlier ones.
fn set_up_mods(base: usize, image_size: usize, tls_index: u32, bbc_overridden: bool, log: &dyn Fn(&str)) {
    if optional_mods::enabled(7) { initialize_car_wardrobe(base, tls_index); }

    // Unlocked Photomode + Live runs both standalone and alongside external BBC Mod Manager
    // (bbc_mods.dll does not touch any Photo Mode or timer hooks).
    if optional_mods::enabled(5) {
        photo_mode::install(base);
        PHOTO_READY.store(true, Ordering::Release);
    }

    if bbc_overridden {
        if optional_mods::enabled(11) { initialize_lucia_emotes(base, tls_index, true); }
        phone_folder::install_external(base);
        return;
    }

    let start_msg = format!(
        "vitrainer-bbc v{} (BBC Mods 0.7.86) initializing standalone (base={base:#x}, size={image_size:#x}, tls_index={tls_index})", env!("CARGO_PKG_VERSION")
    );
    tracing::info!("{start_msg}");
    log(&start_msg);

    bbc_mods::host::set_detour(detour_bridge);
    bbc_mods::host::set_call_site(call_site_bridge);
    bbc_mods::host::set_title_tls_index(tls_index);
    bbc_mods::host::set_title_base(base);

    // 1. Shared text lookup hook (chained cleanly onto vitrainer_core.dll if present).
    bbc_mods::pause_entries::install_text_hook(base);
    // 2. Undress Wheel + Mandy & Vicki Wardrobe Tab (must install BEFORE Classic Mode patches 0x0012_AC20).
    let body_studio = optional_mods::enabled(4);
    let wardrobe_tab = optional_mods::enabled(2);
    let undress_wheel = optional_mods::enabled(1);
    if undress_wheel || wardrobe_tab || body_studio {
        undress_wardrobe::swap::install(base);
    }
    if undress_wheel { undress_wardrobe::undress::install(base); }
    if wardrobe_tab || body_studio {
        // Body Studio uses the shared wardrobe preview SDK, independently of the Mandy tab.
        undress_wardrobe::wardrobe::install(base);
        if !wardrobe_tab {
            if let Some(switch) = bbc_mods::switches::find_switch("wardrobe.mv_tab") { switch.set(false); }
        }
    }
    if optional_mods::enabled(0) { classic_mode::install(base); }
    if optional_mods::enabled(12) { intimacy::install(base); }
    if optional_mods::enabled(3) { chainsaw::init_embedded(base, tls_index); }
    if body_studio { vi_body::init_embedded(base, tls_index); }
    if optional_mods::enabled(11) { initialize_lucia_emotes(base, tls_index, false); }
    phone_folder::install(base);

    READY.store(true, Ordering::Release);
    let done_msg = "vitrainer-bbc: selected optional BBC modules initialized cleanly (standalone mode)";
    tracing::info!("{done_msg}");
    log(done_msg);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn vise_plugin_init(
    host: *const VitrainerHostApiV1,
    info: *mut VitrainerPluginInfoV1,
) -> i32 {
    unsafe { vitrainer_plugin_init(host, info) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn vitrainer_plugin_init(
    host: *const VitrainerHostApiV1,
    info: *mut VitrainerPluginInfoV1,
) -> i32 {
    if host.is_null() || info.is_null() {
        return VITRAINER_ERR_INVALID_ARG;
    }
    let host_ref = unsafe { &*host };
    if (host_ref.size as usize) < std::mem::size_of::<VitrainerHostApiV1>()
        || host_ref.abi_major != VITRAINER_ABI_MAJOR
        || host_ref.abi_minor < VITRAINER_ABI_MINOR
    {
        return VITRAINER_ERR_ABI_MISMATCH;
    }

    unsafe {
        (*info).size = std::mem::size_of::<VitrainerPluginInfoV1>() as u32;
        (*info).abi_major = VITRAINER_ABI_MAJOR;
        (*info).abi_minor = VITRAINER_ABI_MINOR;
        (*info).name = VitrainerStrView::from_static("VITrainer BBC Mods");
        (*info).version = VitrainerStrView::from_static(env!("CARGO_PKG_VERSION"));
        (*info).author = VitrainerStrView::from_static("VITrainer + BBC");
    }

    INIT_ONCE.call_once(|| {
        init_logging();
        game_dir::tell_vise();
        early_mods::start();
        if optional_mods::enabled(9) { rpc::start(); }

        let bbc_overridden = is_bbc_dll_loaded();
        if bbc_overridden {
            OVERRIDDEN.store(true, Ordering::Release);
            let msg = "vitrainer-bbc: bbc_mods.dll detected â€” yielding the 5 BBC mods to BBC Mod Manager (Unlocked Photomode remains active)";
            tracing::info!("{msg}");
            host_log(host_ref, VITRAINER_LOG_INFO, msg);
        }

        let Some(target_image_fn) = host_ref.target_image else {
            let msg = "vitrainer-bbc: host missing target_image API; BBC mods left inactive";
            tracing::warn!("{msg}");
            host_log(host_ref, VITRAINER_LOG_WARN, msg);
            return;
        };

        let mut img = VitrainerTargetImageInfoV1 {
            size: std::mem::size_of::<VitrainerTargetImageInfoV1>() as u32,
            coff_timestamp: 0,
            base_address: 0,
            image_size: 0,
            build: VitrainerStrView { data: std::ptr::null(), len: 0 },
        };
        let status = unsafe { target_image_fn(host_ref.ctx, &mut img) };
        if status != VITRAINER_OK || img.base_address == 0 {
            let msg = "vitrainer-bbc: target game image unavailable; BBC mods left inactive";
            tracing::warn!("{msg}");
            host_log(host_ref, VITRAINER_LOG_WARN, msg);
            return;
        }

        let base = img.base_address as usize;
        let image_size = img.image_size as usize;
        GAME_BASE.store(base, Ordering::Release);
        bbc_mods::crash::install(&log_folder(), base);
        let tls_index = unsafe { read_title_tls_index(base, image_size) };
        // Under a native runner this runs later, on a thread of ours: the loader's log is only used now.
        let host = bbc_mods::start::native_base().is_none().then_some(host as usize);
        bbc_mods::start::set_up(base, move || {
            let log = |msg: &str| if let Some(host) = host {
                host_log(unsafe { &*(host as *const VitrainerHostApiV1) }, VITRAINER_LOG_INFO, msg);
            };
            early_mods::game_starts();
            set_up_mods(base, image_size, tls_index, bbc_overridden, &log);
            early_mods::set_up();
        });
    });

    VITRAINER_OK
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn vise_plugin_shutdown(host: *const VitrainerHostApiV1) {
    unsafe { vitrainer_plugin_shutdown(host) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn vitrainer_plugin_shutdown(_host: *const VitrainerHostApiV1) { rpc::stop(); }

// ============================================================================
// C-ABI Control Surface called by `vitrainer-menu.asi` (no_std Rust trainer)
// ============================================================================

fn key_str<'a>(ptr: *const u8, len: usize) -> Option<&'a str> {
    if ptr.is_null() || len == 0 || len > 128 {
        return None;
    }
    let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
    std::str::from_utf8(bytes).ok()
}

#[unsafe(no_mangle)]
pub extern "C" fn vitrainer_bbc_api_version() -> u32 {
    2
}

/// One row of a settings group, in the order the mod registered it: `field` 0 = key, 1 = label,
/// 2 = help, 3 = kind (`switch` or `choice`). Returns the text's length, 0 if empty, or -1 past
/// the group's last row.
#[unsafe(no_mangle)]
pub extern "C" fn vitrainer_bbc_entry(
    group_ptr: *const u8,
    group_len: usize,
    index: u32,
    field: u32,
    out_buf: *mut u8,
    out_cap: u32,
) -> i32 {
    let Some(group) = key_str(group_ptr, group_len) else {
        return -1;
    };
    if vitrainer_bbc_is_ready() == 0 {
        return -1;
    }
    let entries = bbc_mods::switches::entries(group);
    let Some(e) = entries.get(index as usize) else {
        return -1;
    };
    let text = match field {
        0 => e.key,
        1 => e.label,
        2 => e.help,
        3 => if e.choice { "choice" } else { "switch" },
        _ => return -1,
    };
    if out_buf.is_null() || out_cap == 0 {
        return text.len() as i32;
    }
    let mut n = text.len().min(out_cap as usize);
    while n > 0 && !text.is_char_boundary(n) {
        n -= 1;
    }
    unsafe { std::ptr::copy_nonoverlapping(text.as_ptr(), out_buf, n) };
    n as i32
}

#[unsafe(no_mangle)]
pub extern "C" fn vitrainer_bbc_is_overridden() -> u8 {
    u8::from(OVERRIDDEN.load(Ordering::Acquire) || is_bbc_dll_loaded())
}

#[unsafe(no_mangle)]
pub extern "C" fn vitrainer_bbc_is_ready() -> u8 {
    u8::from(READY.load(Ordering::Acquire) && vitrainer_bbc_is_overridden() == 0)
}

#[unsafe(no_mangle)]
pub extern "C" fn vitrainer_bbc_optional_enabled(row: u32) -> u8 {
    u8::from(optional_mods::enabled(row as usize))
}

fn switch_ready_for_key(key: &str) -> bool {
    if key == "wardrobe.mv_tab" && !optional_mods::enabled(2) { return false; }
    if key.starts_with("lucia_emotes.") {
        lucia_emotes::ready()
    } else if key.starts_with("photo_mode.") {
        PHOTO_READY.load(Ordering::Acquire)
    } else {
        vitrainer_bbc_is_ready() != 0
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn vitrainer_bbc_get_switch(key_ptr: *const u8, key_len: usize) -> i32 {
    let Some(key) = key_str(key_ptr, key_len) else {
        return -1;
    };
    if !switch_ready_for_key(key) {
        return -1;
    }
    if key == "wardrobe.transition" || key == "wardrobe.custom_transition" {
        return i32::from(undress_wardrobe::wardrobe::transition_active(key == "wardrobe.custom_transition"));
    }
    bbc_mods::switches::find_switch(key)
        .map(|sw| i32::from(sw.get()))
        .unwrap_or(-1)
}

#[unsafe(no_mangle)]
pub extern "C" fn vitrainer_bbc_set_switch(key_ptr: *const u8, key_len: usize, value: u8) -> i32 {
    let Some(key) = key_str(key_ptr, key_len) else {
        return -1;
    };
    if !switch_ready_for_key(key) {
        return -1;
    }
    if let Some(hash) = key.strip_prefix("wardrobe.identity.") {
        let Ok(model) = u64::from_str_radix(hash, 16) else { return -1 };
        undress_wardrobe::wardrobe::set_swap_identity(model);
        return 0;
    }
    if key == "vi_body.startup_enabled" {
        return if vi_body::set_enabled_at_start(value != 0) { 0 } else { -1 };
    }
    let Some(sw) = bbc_mods::switches::find_switch(key) else {
        return -1;
    };
    sw.set(value != 0);
    0
}

#[unsafe(no_mangle)]
pub extern "C" fn vitrainer_bbc_get_choice(key_ptr: *const u8, key_len: usize) -> i32 {
    let Some(key) = key_str(key_ptr, key_len) else {
        return -1;
    };
    if !switch_ready_for_key(key) { return -1; }
    bbc_mods::switches::find_choice(key)
        .map(|c| c.get() as i32)
        .unwrap_or(-1)
}

#[unsafe(no_mangle)]
pub extern "C" fn vitrainer_bbc_set_choice(
    key_ptr: *const u8,
    key_len: usize,
    index: u32,
) -> i32 {
    let Some(key) = key_str(key_ptr, key_len) else {
        return -1;
    };
    if !switch_ready_for_key(key) { return -1; }
    let Some(c) = bbc_mods::switches::find_choice(key) else {
        return -1;
    };
    c.set(index as usize);
    0
}

#[unsafe(no_mangle)]
pub extern "C" fn vitrainer_bbc_choice_count(key_ptr: *const u8, key_len: usize) -> u32 {
    let Some(key) = key_str(key_ptr, key_len) else {
        return 0;
    };
    if !switch_ready_for_key(key) { return 0; }
    bbc_mods::switches::find_choice(key)
        .map(|c| c.values().len() as u32)
        .unwrap_or(0)
}

#[unsafe(no_mangle)]
pub extern "C" fn vitrainer_bbc_choice_label(
    key_ptr: *const u8,
    key_len: usize,
    index: u32,
    out_buf: *mut u8,
    out_cap: u32,
) -> u32 {
    if out_buf.is_null() || out_cap == 0 {
        return 0;
    }
    let Some(key) = key_str(key_ptr, key_len) else {
        return 0;
    };
    if !switch_ready_for_key(key) { return 0; }
    let Some(c) = bbc_mods::switches::find_choice(key) else {
        return 0;
    };
    let vals = c.values();
    let Some(s) = vals.get(index as usize) else {
        return 0;
    };
    let bytes = s.as_bytes();
    let mut n = bytes.len().min(out_cap as usize);
    while n > 0 && !s.is_char_boundary(n) {
        n -= 1;
    }
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), out_buf, n) };
    n as u32
}

#[unsafe(no_mangle)]
pub extern "C" fn vitrainer_bbc_reset_karma_now() -> i32 {
    if vitrainer_bbc_is_ready() == 0 {
        return -1;
    }
    match classic_mode::reset_relationship_and_reputation_to_max() {
        Some((_old_rel, count, _max_temp)) => count as i32,
        None => -1,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn vitrainer_bbc_clear_naked_guard() {
    if vitrainer_bbc_is_ready() != 0 {
        vi_body::clear_naked_guard();
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn vitrainer_bbc_allow_content_tag(hash: u32, variant: u32) {
    allow_content_tag_impl(hash, variant);
}

#[unsafe(no_mangle)]
pub extern "C" fn visf_contact_drawable_v1(handler:usize,category:u32,item:u32,drawable:usize) {
    intimacy::receive_drawable(handler,category,item,drawable);
}
