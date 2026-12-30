//! Running as a plug-in of the VITrainer core (`vise_core.dll`, loaded by the `xinput1_4.dll`
//! next to the game's runner): the core loads the trainer from `plugins\vitrainer-menu.asi`, calls
//! its `vise_plugin_init`, and ticks it from the game's script thread. On the first tick the
//! trainer links itself into the running game ([`zrox_rt::self_link`]) and hooks the same game code
//! the VITrainer launcher used to hook from outside; from then on it runs exactly as before. Its log
//! lines go into the core's log (VITrainer.log), and the core learns when the menu is open, so
//! scripts and the mouse-and-keyboard plug-in can stay out of its way.
//!
//! The ABI mirrors `vitrainer.h` (C ABI 1.2). Nothing here allocates before the link block is filled:
//! the trainer's heap is the game's, reached through that block.

use core::ffi::c_void;
use core::fmt::Write;
use core::ptr::{addr_of, addr_of_mut, null_mut};
use core::sync::atomic::{AtomicBool, AtomicPtr, AtomicU8, AtomicUsize, Ordering};

use zrox_rt::layout::{game::SUPPORTED, Link, CONFIG_SIZE};
use zrox_rt::self_link::{self, Mapped};

/// `vitrainer_str_view_t`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct StrView {
    pub data: *const u8,
    pub len: usize,
}

impl StrView {
    pub const fn of(s: &'static str) -> Self {
        Self { data: s.as_ptr(), len: s.len() }
    }
}

/// `vitrainer_handle_t`.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Handle {
    pub id: u32,
    pub generation: u32,
}

/// `vitrainer_target_image_info_v1`.
#[repr(C)]
pub struct TargetImage {
    pub size: u32,
    pub coff_timestamp: u32,
    pub base_address: u64,
    pub image_size: u64,
    pub build: StrView,
}

type Status = i32;
pub const OK: Status = 0;
pub const ERR_INVALID_ARG: Status = 1;
pub const ERR_ABI_MISMATCH: Status = 2;
pub const ERR_UNAVAILABLE: Status = 7;

const LOG_INFO: i32 = 2;
const LOG_WARN: i32 = 3;
const LOG_ERROR: i32 = 4;

type TickFn = extern "C" fn(*mut c_void, f64);

/// `vitrainer_host_api_v1` (104 bytes on x64).
#[repr(C)]
pub struct HostApi {
    pub size: u32,
    pub abi_major: u16,
    pub abi_minor: u16,
    pub ctx: *mut c_void,
    pub log: extern "C" fn(*mut c_void, i32, StrView),
    pub register_tick: extern "C" fn(*mut c_void, TickFn, *mut c_void, *mut Handle) -> Status,
    pub unregister_tick: extern "C" fn(*mut c_void, Handle) -> Status,
    pub query_capability: *const c_void,
    pub register_ui: *const c_void,
    pub unregister_ui: *const c_void,
    pub invoke_native: Option<extern "C" fn(*mut c_void, u64, *mut NativeCtx) -> Status>,
    pub invoke_interface: *const c_void,
    pub resolve_native_name: Option<extern "C" fn(*mut c_void, StrView, *mut u64) -> Status>,
    pub is_menu_open: extern "C" fn(*mut c_void, *mut i32) -> Status,
    pub target_image: extern "C" fn(*mut c_void, *mut TargetImage) -> Status,
}

/// `vitrainer_native_ctx_v1`: up to 32 argument cells in, up to 4 result cells out.
#[repr(C)]
pub struct NativeCtx {
    pub size: u32,
    pub arg_count: u32,
    pub return_count: u32,
    pub flags: u32,
    pub args: [u64; 32],
    pub returns: [u64; 4],
}

const _: () = assert!(core::mem::size_of::<NativeCtx>() == 16 + 32 * 8 + 4 * 8);

/// The hashes of the script commands looked up so far by name (`0`: the core doesn't know it).
static NATIVES: zrox_rt::sys::Mutex<alloc::vec::Vec<(&'static str, u64)>> = zrox_rt::sys::Mutex::new(alloc::vec::Vec::new());

/// The hash of a game script command by its name (`"HUD::SET_HUD_ENABLED"`), from the core's map
/// of this build's commands. `None` outside the core, or when the core doesn't know the name.
pub fn native_hash(name: &'static str) -> Option<u64> {
    let host = host()?;
    let mut known = NATIVES.lock();
    if let Some(&(_, h)) = known.iter().find(|(n, _)| *n == name) {
        return (h != 0).then_some(h);
    }
    let mut h = 0u64;
    let ok = host.resolve_native_name.is_some_and(|f| f(host.ctx, StrView { data: name.as_ptr(), len: name.len() }, &mut h) == OK);
    let h = if ok { h } else { 0 };
    if h == 0 {
        crate::log!("core: the script command {name} isn't in this build's command map");
    }
    known.push((name, h));
    (h != 0).then_some(h)
}

/// Runs a game script command through the core, by name. On the game's script thread only (inside
/// the trainer's tick or a menu event). `None` when it couldn't be run.
pub fn call_native(name: &'static str, args: &zrox_rt::command::Args) -> Option<zrox_rt::command::Results> {
    call_native_hash(native_hash(name)?, args)
}

/// Runs a game script command through the core, by its hash (as the VISE menu called them). On the
/// game's script thread only. `None` when it couldn't be run.
pub fn call_native_hash(hash: u64, args: &zrox_rt::command::Args) -> Option<zrox_rt::command::Results> {
    let host = host()?;
    let invoke = host.invoke_native?;
    let slots = args.slots();
    if slots.len() > 32 {
        return None;
    }
    let mut ctx = NativeCtx {
        size: core::mem::size_of::<NativeCtx>() as u32,
        arg_count: slots.len() as u32,
        return_count: 0,
        flags: 0,
        args: [0; 32],
        returns: [0; 4],
    };
    ctx.args[..slots.len()].copy_from_slice(slots);
    let trace = zrox_rt::diagnostics::begin_native();
    let status = invoke(host.ctx, hash, &mut ctx);
    if let Some(trace) = trace {
        trace.finish("core", hash, slots, (status == OK).then_some(&ctx.returns[..]));
    }
    if status != OK {
        return None;
    }
    let mut r = [0u64; zrox_rt::command::MAX_RESULT];
    r[..4].copy_from_slice(&ctx.returns);
    Some(zrox_rt::command::Results(r))
}

/// `vitrainer_plugin_info_v1` (56 bytes on x64).
#[repr(C)]
pub struct PluginInfo {
    pub size: u32,
    pub abi_major: u16,
    pub abi_minor: u16,
    pub name: StrView,
    pub version: StrView,
    pub author: StrView,
}

const ABI_MAJOR: u16 = 1;
const ABI_MINOR: u16 = 2;
const _: () = assert!(core::mem::size_of::<HostApi>() == 104 || core::mem::size_of::<usize>() != 8);
const _: () = assert!(core::mem::size_of::<PluginInfo>() == 56 || core::mem::size_of::<usize>() != 8);
const _: () = assert!(core::mem::size_of::<TargetImage>() == 40 || core::mem::size_of::<usize>() != 8);

/// The core's host table (null until init).
static HOST: AtomicPtr<HostApi> = AtomicPtr::new(null_mut());
/// The trainer's link block and hook entry, from the trainer's `register!`.
static LINK: AtomicPtr<Link> = AtomicPtr::new(null_mut());
static ENTRY: AtomicUsize = AtomicUsize::new(0);
static CONFIG: AtomicPtr<u8> = AtomicPtr::new(null_mut());
static CONFIG_LEN: AtomicUsize = AtomicUsize::new(0);
/// 0 = waiting for the first tick, 1 = linking, 2 = linked and hooked, 3 = gave up.
static STATE: AtomicU8 = AtomicU8::new(0);
/// Whether the trainer runs as the core's plug-in (from the first tick on).
static ACTIVE: AtomicBool = AtomicBool::new(false);
static LAST_MENU_OPEN: AtomicU8 = AtomicU8::new(2);

/// Whether the trainer runs as a plug-in of the VITrainer core.
pub fn active() -> bool {
    ACTIVE.load(Ordering::Acquire)
}

/// A line for the core's log, built without allocating.
struct Line {
    buf: [u8; 480],
    n: usize,
}

impl Write for Line {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let room = self.buf.len() - self.n;
        let mut k = s.len().min(room);
        while k > 0 && !s.is_char_boundary(k) {
            k -= 1;
        }
        self.buf[self.n..self.n + k].copy_from_slice(&s.as_bytes()[..k]);
        self.n += k;
        Ok(())
    }
}

/// The core's table, once the trainer has linked itself in (the heap and the game are reachable).
fn host() -> Option<&'static HostApi> {
    let p = HOST.load(Ordering::Acquire);
    // SAFETY: the core's table, valid while the plug-in is loaded.
    (!p.is_null() && active()).then(|| unsafe { &*p })
}

fn host_log(level: i32, args: core::fmt::Arguments<'_>) {
    let host = HOST.load(Ordering::Acquire);
    if host.is_null() {
        return;
    }
    let mut line = Line { buf: [0; 480], n: 0 };
    let _ = line.write_str("VITrainer: ");
    let _ = line.write_fmt(args);
    // SAFETY: the core's table, valid while the plug-in is loaded.
    unsafe { ((*host).log)((*host).ctx, level, StrView { data: line.buf.as_ptr(), len: line.n }) };
}

/// The runtime's log lines, into the core's log.
pub fn log_line(text: &str) {
    let host = HOST.load(Ordering::Acquire);
    if host.is_null() {
        return;
    }
    // SAFETY: as above; the view lives for the call.
    unsafe { ((*host).log)((*host).ctx, LOG_INFO, StrView { data: text.as_ptr(), len: text.len() }) };
}

/// The folder the core runs from (where VITrainer.log is), with a trailing `\`.
pub fn core_dir() -> Option<alloc::string::String> {
    // SAFETY: a read of the process's loader list.
    let base = unsafe { zrox_rt::win32::find_module("vise_core.dll") }? as usize;
    let path = unsafe { zrox_rt::win32::module_path(base) }?;
    path.rfind('\\').map(|i| alloc::string::String::from(&path[..=i]))
}

/// Poll the game's unfiltered GameInput controller and refresh the title-side button mask.
pub(crate) fn controller_buttons(open: bool) -> Option<u32> {
    static ENTRY: AtomicUsize = AtomicUsize::new(0);
    let mut entry = ENTRY.load(Ordering::Acquire);
    if entry == 0 {
        entry = unsafe { zrox_rt::win32::resolve_proc("vise_core.dll", "vitrainer_core_controller_state") }
            .map_or(1, |proc| proc as usize);
        ENTRY.store(entry, Ordering::Release);
    }
    if entry == 1 {
        return None;
    }
    let query: unsafe extern "C" fn(i32, *mut u32) -> i32 = unsafe { core::mem::transmute(entry) };
    let mut buttons = 0;
    (unsafe { query(open as i32, &mut buttons) } == 1).then_some(buttons)
}

/// Buttons are lent to one of the game's own menus: plug-ins that take buttons (Manual Transmission's shift and clutch)
/// leave them alone, as they do while the trainer's menu is open.
pub fn lend_buttons(lent: bool) {
    LENT.store(lent, Ordering::Relaxed);
}
static LENT: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

/// Tells the core whether the trainer's menu is open (only when that changes).
pub fn menu_open_changed(open: bool) {
    let open = open || LENT.load(Ordering::Relaxed);
    if !active() || LAST_MENU_OPEN.swap(open as u8, Ordering::AcqRel) == open as u8 {
        return;
    }
    static SET: AtomicUsize = AtomicUsize::new(0);
    let mut f = SET.load(Ordering::Relaxed);
    if f == 0 {
        // SAFETY: looks the core's export up through the PEB.
        f = unsafe { zrox_rt::win32::resolve_proc("vise_core.dll", "vise_core_set_menu_open") }
            .map_or(1, |p| p as usize);
        SET.store(f, Ordering::Relaxed);
    }
    if f > 1 {
        // SAFETY: `void vise_core_set_menu_open(int32_t)`.
        let set: extern "C" fn(i32) = unsafe { core::mem::transmute(f) };
        set(open as i32);
    }
}

/// `vise_plugin_init` of the trainer.
///
/// # Safety
/// `link` and `entry` must be the trainer's link block and hook entry; `config` its settings text,
/// static. `host` and `info` as the C ABI gives them.
pub unsafe fn init(
    link: *mut Link,
    entry: usize,
    config: &'static str,
    host: *const HostApi,
    info: *mut PluginInfo,
    name: &'static str,
    version: &'static str,
) -> Status {
    if host.is_null() || info.is_null() || (*host).size < core::mem::size_of::<HostApi>() as u32 {
        return ERR_INVALID_ARG;
    }
    if (*host).abi_major != ABI_MAJOR || (*host).abi_minor < ABI_MINOR {
        return ERR_ABI_MISMATCH;
    }
    if !HOST.load(Ordering::Acquire).is_null() {
        return 4; // ALREADY_REGISTERED: one trainer per process.
    }
    LINK.store(link, Ordering::Release);
    ENTRY.store(entry, Ordering::Release);
    CONFIG.store(config.as_ptr() as *mut u8, Ordering::Release);
    CONFIG_LEN.store(config.len(), Ordering::Release);
    HOST.store(host as *mut HostApi, Ordering::Release);
    let mut handle = Handle::default();
    let status = ((*host).register_tick)((*host).ctx, tick, null_mut(), &mut handle);
    if status != OK {
        host_log(LOG_ERROR, format_args!("could not ask the core for ticks (status {status})"));
        HOST.store(null_mut(), Ordering::Release);
        return status;
    }
    // The loader zeroes this output before init and reads its size only after success.
    info.write(PluginInfo {
        size: core::mem::size_of::<PluginInfo>() as u32,
        abi_major: ABI_MAJOR,
        abi_minor: ABI_MINOR,
        name: StrView::of(name),
        version: StrView::of(version),
        author: StrView::of("VITrainer"),
    });
    host_log(LOG_INFO, format_args!("{name} {version} loaded; it joins the game on the first script tick"));
    OK
}

/// `vise_plugin_shutdown` of the trainer. The trainer's hooks stay in the game and lead into
/// its code, so it can't be unloaded: it pins itself and keeps running until the game closes.
pub fn shutdown() {
    if STATE.load(Ordering::Acquire) == 2 {
        host_log(LOG_INFO, format_args!("stays loaded until the game closes (its hooks lead into it)"));
    }
}

/// The core's tick: the first one links the trainer in.
extern "C" fn tick(_: *mut c_void, _: f64) {
    if STATE.load(Ordering::Acquire) == 2 {
        zrox_rt::script_tick::from_core(crate::runtime::script_tick);
        return;
    }
    if STATE.compare_exchange(0, 1, Ordering::AcqRel, Ordering::Acquire).is_err() {
        return;
    }
    // SAFETY: the core's table and the trainer's own statics, set by `init`.
    let ok = unsafe { link_in() };
    STATE.store(if ok { 2 } else { 3 }, Ordering::Release);
}

/// Links the trainer into the running game and hooks it. `false` (logged) when it can't.
unsafe fn link_in() -> bool {
    let host = HOST.load(Ordering::Acquire);
    let link = LINK.load(Ordering::Acquire);
    if host.is_null() || link.is_null() {
        return false;
    }
    let mut target = TargetImage { size: 40, coff_timestamp: 0, base_address: 0, image_size: 0, build: StrView { data: core::ptr::null(), len: 0 } };
    let status = ((*host).target_image)((*host).ctx, &mut target);
    if status != OK || target.base_address == 0 {
        host_log(LOG_ERROR, format_args!("the core has not found the game (status {status}); the trainer stays off"));
        return false;
    }
    let base = target.base_address as usize;
    let size = target.image_size as usize;
    let img = Mapped { base, size };
    match self_link::check_image(&SUPPORTED, &img, target.coff_timestamp) {
        Ok(0) => {}
        Ok(n) => host_log(
            LOG_WARN,
            format_args!("{n} of the game's functions the trainer uses were already changed in memory by something else; features that need them check again before using them"),
        ),
        Err(e) => {
            host_log(LOG_ERROR, format_args!("this game build is not the one VITrainer supports ({e:?}); the trainer stays off"));
            return false;
        }
    }
    let imports = match self_link::resolve_imports(base, size) {
        Ok(i) => i,
        Err(names_error) => match self_link::resolve_verified_slots(&img, target.coff_timestamp) {
            Ok(slots) => {
                host_log(LOG_INFO, format_args!("using verified game import slots ({names_error:?})"));
                slots
            }
            Err(slots_error) => {
                host_log(LOG_ERROR, format_args!("could not resolve game imports ({names_error:?}, {slots_error:?}); the trainer stays off"));
                return false;
            }
        },
    };
    let (site_rva, moved) = self_link::hook_site();
    let site = base + site_rva as usize;
    let original = self_link::read16(site);
    if original[..moved] != SUPPORTED.input_dispatch.site.bytes[..moved] || site & 15 != 0 {
        host_log(LOG_ERROR, format_args!("the game's input handler at {site_rva:#x} is already hooked by something else; the trainer stays off"));
        return false;
    }
    let config = core::slice::from_raw_parts(CONFIG.load(Ordering::Acquire), CONFIG_LEN.load(Ordering::Acquire).min(CONFIG_SIZE));
    // Fill the link block first: everything after (placing code, logging through the runtime)
    // allocates on the game's heap, which the block leads to. `hook_resume` comes once the
    // trampoline exists.
    let values = zrox_rt::hot::LinkValues {
        game_base: base as u64,
        game_timestamp: target.coff_timestamp,
        slot: (0, 1),
        imports,
        hook_resume: 0,
        config,
    };
    if let Err(why) = zrox_rt::hot::fill_link(link as *mut u8, &values) {
        host_log(LOG_ERROR, format_args!("could not link the trainer: {why}"));
        return false;
    }
    zrox_rt::link::install(link);
    ACTIVE.store(true, Ordering::Release);
    let entry = ENTRY.load(Ordering::Acquire) as u64;
    let page = self_link::hook_page(&original[..moved], site as u64, entry);
    let at = match zrox_rt::hooks::place_code(&page) {
        Ok(at) => at,
        Err(e) => {
            host_log(LOG_ERROR, format_args!("could not place the hook code near the game: {e}"));
            return false;
        }
    };
    core::ptr::write_volatile(addr_of_mut!((*link).hook_resume), at as u64);
    let Some(jump) = self_link::site_jump(original, site as u64, (at + self_link::RELAY_AT) as u64) else {
        host_log(LOG_ERROR, format_args!("the hook code is out of reach of the game"));
        return false;
    };
    if let Err(e) = zrox_rt::hooks::swap_code_u128(site, u128::from_le_bytes(original), u128::from_le_bytes(jump)) {
        host_log(LOG_ERROR, format_args!("could not hook the game's input handler: {e}"));
        return false;
    }
    pin_self(addr_of!(LINK) as usize);
    host_log(
        LOG_INFO,
        format_args!("linked into the game at {base:#x} (build timestamp {:#010x}); hooked its input handler at {site_rva:#x}", target.coff_timestamp),
    );
    true
}

/// Keeps this module mapped until the process ends, whatever the core does with it: the game's
/// code now jumps into it.
unsafe fn pin_self(inside: usize) {
    const FROM_ADDRESS: u32 = 0x4;
    const PIN: u32 = 0x1;
    if let Some(f) = zrox_rt::win32::resolve_proc("kernel32.dll", "GetModuleHandleExW") {
        let get: extern "system" fn(u32, *const c_void, *mut *mut c_void) -> i32 = core::mem::transmute(f);
        let mut module = null_mut();
        if get(FROM_ADDRESS | PIN, inside as *const c_void, &mut module) == 0 {
            host_log(LOG_WARN, format_args!("could not pin itself in memory"));
        }
    }
}

/// Declares the trainer a plug-in of the VITrainer core: emits `vise_plugin_init` and
/// `vise_plugin_shutdown`. Use it once, after [`crate::register!`], with the settings text the
/// trainer starts with (what `zrox-patch` embedded before).
#[macro_export]
macro_rules! core_plugin {
    ($name:expr, $config:expr $(,)?) => {
        #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
        unsafe extern "C" {
            fn zrox_input_hook();
        }

        /// Called by the VITrainer core when it loads this plug-in.
        ///
        /// # Safety
        /// As the core's C ABI promises: a valid host table and info struct.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn vise_plugin_init(
            host: *const $crate::core_plugin::HostApi,
            info: *mut $crate::core_plugin::PluginInfo,
        ) -> i32 {
            #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
            let entry = zrox_input_hook as usize;
            #[cfg(not(all(target_os = "windows", target_arch = "x86_64")))]
            let entry = 0usize;
            // SAFETY: this image's own link block and hook entry; the caller's promise for the rest.
            unsafe {
                $crate::core_plugin::init(
                    ::core::ptr::addr_of_mut!(ZROX_LINK),
                    entry,
                    $config,
                    host,
                    info,
                    $name,
                    env!("CARGO_PKG_VERSION"),
                )
            }
        }

        /// Called by the VITrainer core before it would unload this plug-in.
        #[unsafe(no_mangle)]
        pub extern "C" fn vise_plugin_shutdown(_host: *const $crate::core_plugin::HostApi) {
            $crate::core_plugin::shutdown();
        }
    };
}
