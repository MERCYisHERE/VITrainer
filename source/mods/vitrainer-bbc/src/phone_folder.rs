//! Native home-screen tile adapter. It captures the actual app IDs from
//! UIDataModel bindings, while ordinary VISE apps use core's normal registry.
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    ffi::{CString, c_char},
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
};
use windows_sys::Win32::System::{
    Diagnostics::Debug::ReadProcessMemory,
    LibraryLoader::{GetModuleHandleA, GetProcAddress},
    Threading::GetCurrentProcess,
};

const HOME: u32 = 0x5AF9E133;
const LIST: u32 = 0x5BB4C195;
const CHANNEL: u32 = 0xC44A10D7;
const FOCUS: u32 = 0x984750E7;
const SELECT: u32 = 0xB841988C;
const PUSH: usize = 0x01B96760;
const CREATE: usize = 0x01998390;
const REFRESH: usize = 0x0100C570;
const PROP: usize = 0x0100AE30;
const BUILD_PATH: usize = 0x003877D0;
const CONT_IFACE: usize = 0x0066A3D0;
const PATH_VTABLE: usize = 0x06318D70;
const PROP_VTABLE: usize = 0x061AB1B0;
const PUSH_ENTRY: &[u8] = &[
    0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x81, 0xEC, 0x78, 0x01, 0, 0,
];
const CREATE_ENTRY: &[u8] = &[0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x30, 0x41, 0x8A, 0x58, 0x28];
const REFRESH_ENTRY: &[u8] = &[
    0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x30, 0x4C, 0x8D, 0x74, 0x24, 0x28,
];
const PROP_ENTRY: &[u8] = &[0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x60, 0xC5, 0xF8, 0x29, 0x74, 0x24, 0x50];
static BASE: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL_PUSH: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL_CREATE: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL_REFRESH: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL_PROP: AtomicUsize = AtomicUsize::new(0);
static MANAGER: AtomicUsize = AtomicUsize::new(0);
static CREATOR: AtomicUsize = AtomicUsize::new(0);
static CONTAINER: AtomicUsize = AtomicUsize::new(0);
static READY: AtomicBool = AtomicBool::new(false);
type Begin = unsafe extern "C" fn(extern "C" fn(u32) -> i32);
type Register = unsafe extern "C" fn(u32, *const c_char, u64, i32) -> i32;
static API: OnceLock<(Begin, Register)> = OnceLock::new();

#[derive(Clone)]
struct App {
    id: u32,
    icon: u64,
    locked: bool,
    label: String,
}
type Key = (u32, u32);
static CACHE: OnceLock<Mutex<HashMap<Vec<u32>, App>>> = OnceLock::new();
struct Capture {
    id_key: [u32; 2],
    icon_key: [u32; 2],
    enabled_key: [u32; 2],
    id: u32,
    icon: u64,
    locked: bool,
}
thread_local! {
    static CAPTURE: RefCell<Option<Capture>> = const { RefCell::new(None) };
    static LAUNCHING: Cell<bool> = const { Cell::new(false) };
    static NEEDS_REBUILD: Cell<bool> = const { Cell::new(false) };
    static REBUILDING: Cell<bool> = const { Cell::new(false) };
}

fn read<T: Copy>(addr: usize) -> Option<T> {
    if addr < 0x10000 {
        return None;
    }
    let mut value = std::mem::MaybeUninit::<T>::uninit();
    let mut count = 0;
    let ok = unsafe {
        ReadProcessMemory(
            GetCurrentProcess(),
            addr as *const _,
            value.as_mut_ptr().cast(),
            std::mem::size_of::<T>(),
            &mut count,
        )
    };
    (ok != 0 && count == std::mem::size_of::<T>()).then(|| unsafe { value.assume_init() })
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Event {
    kind: u32,
    int_param: i32,
    id: u32,
    pad: u32,
    data_context: u32,
    pad2: u32,
}
type Push = unsafe extern "win64" fn(usize, u32, *const Event);
unsafe extern "win64" fn push_hook(manager: usize, channel: u32, event: *const Event) {
    if channel == CHANNEL && manager != 0 {
        MANAGER.store(manager, Ordering::Release)
    }
    let orig = ORIGINAL_PUSH.load(Ordering::Acquire);
    if orig != 0 {
        let f: Push = unsafe { std::mem::transmute(orig) };
        unsafe { f(manager, channel, event) }
    }
}
extern "C" fn launch(id: u32) -> i32 {
    let base = BASE.load(Ordering::Acquire);
    let manager = MANAGER.load(Ordering::Acquire);
    if !READY.load(Ordering::Acquire) || base == 0 || read::<usize>(manager).is_none() || id == 0 {
        return 0;
    }
    if LAUNCHING.with(|c| c.replace(true)) {
        return 0;
    }
    let f: Push = unsafe { std::mem::transmute(base + PUSH) };
    unsafe {
        f(
            manager,
            CHANNEL,
            &Event {
                kind: FOCUS,
                int_param: 0,
                id,
                pad: 0,
                data_context: 0,
                pad2: 0,
            },
        );
        f(
            manager,
            CHANNEL,
            &Event {
                kind: SELECT,
                int_param: 0,
                id,
                pad: 0,
                data_context: 0,
                pad2: 0,
            },
        );
    }
    LAUNCHING.with(|c| c.set(false));
    1
}

fn register(app: &App) -> bool {
    if !READY.load(Ordering::Acquire) {
        return false;
    }
    let Some((_, register)) = API.get() else { return false };
    let Ok(label) = CString::new(app.label.as_str()) else {
        return false;
    };
    unsafe { register(app.id, label.as_ptr(), app.icon, app.locked as i32) != 0 }
}

#[repr(C)]
struct Path {
    span: usize,
    len: usize,
    hashes: [u32; 48],
    count: i32,
    pad: i32,
}
impl Default for Path {
    fn default() -> Self {
        Self {
            span: 0,
            len: 0,
            hashes: [0; 48],
            count: 0,
            pad: 0,
        }
    }
}
unsafe fn home_path(node: usize) -> bool {
    let Some(vt) = read::<usize>(node) else { return false };
    let Some(get) = read::<usize>(vt + 0x80) else { return false };
    if get < 0x10000 {
        return false;
    }
    let f: unsafe extern "win64" fn(usize, *mut Path) = unsafe { std::mem::transmute(get) };
    let mut p = Path::default();
    unsafe { f(node, &mut p) };
    p.count >= 2 && p.hashes[0] == HOME && p.hashes[1] == LIST
}
unsafe fn target_container(base: usize, target: usize) -> Option<usize> {
    let mut id = 0;
    let get: unsafe extern "win64" fn(*mut u32) = unsafe { std::mem::transmute(base + CONT_IFACE) };
    unsafe { get(&mut id) };
    let vt = read::<usize>(target)?;
    let qi: unsafe extern "win64" fn(usize, *const u32) -> usize = unsafe { std::mem::transmute(read::<usize>(vt + 8)?) };
    let result = unsafe { qi(target, &id) };
    (result >= 0x10000).then_some(result)
}
unsafe extern "win64" fn refresh_hook(creator: usize, node: usize, target: usize) -> u32 {
    let orig = ORIGINAL_REFRESH.load(Ordering::Acquire);
    if orig == 0 {
        return 1;
    }
    let is_home = READY.load(Ordering::Acquire) && unsafe { home_path(node) };
    if is_home {
        if let Some(container) = unsafe { target_container(BASE.load(Ordering::Acquire), target) } {
            CREATOR.store(creator, Ordering::Release);
            CONTAINER.store(container, Ordering::Release);
            if let Some((begin, _)) = API.get() {
                unsafe { begin(launch) };
            }
        }
    }
    let f: unsafe extern "win64" fn(usize, usize, usize) -> u32 = unsafe { std::mem::transmute(orig) };
    let ret = unsafe { f(creator, node, target) };
    // If a brand-new foreign modded native tile was discovered and registered into the Mods folder
    // during this home refresh, immediately run one clean rebuild pass so the newly cached tile is
    // intercepted and never lingers on the phone home screen even on first encounter.
    if is_home && NEEDS_REBUILD.with(|c| c.replace(false)) && !REBUILDING.with(|c| c.get()) {
        REBUILDING.with(|c| c.set(true));
        if let Some((begin, _)) = API.get() {
            unsafe { begin(launch) };
        }
        let ret2 = unsafe { f(creator, node, target) };
        NEEDS_REBUILD.with(|c| c.set(false));
        REBUILDING.with(|c| c.set(false));
        return ret2;
    }
    ret
}
fn descriptor_path(base: usize, desc: usize) -> Option<Vec<u32>> {
    let ctx = read::<usize>(desc + 0x18)?;
    if read::<usize>(ctx)? != base + PATH_VTABLE {
        return None;
    }
    let span = read::<usize>(ctx + 0x10)?;
    let len = read::<usize>(ctx + 0x18)?;
    if !(2..=48).contains(&len) {
        return None;
    }
    (0..len).map(|i| read::<u32>(span + i * 4)).collect()
}
fn known(key: Key) -> Option<App> {
    let (id, icon, label) = match key {
        (0x14B8E63B, 0xE677E183) => (0x8E8B4A97, 0x13F9A5AAF10167D0, "Fappages"),
        (0x37EEDA44, 0xB9ED868A) => (0xD6DF6B4A, 0x59F80CD85776D231, "Pester"),
        (0x37EEDA44, 0xF69BA673) => (0xC36F58B5, 0x7F76BAFA77B67264, "Strangers"),
        (0xBBC81000, 0xBBC81001) => (0x5349524E, 0xA846CC4AAF2D03F0, "Siren"),
        _ => return None,
    };
    Some(App {
        id,
        icon,
        locked: false,
        label: label.into(),
    })
}
unsafe fn path_key(base: usize, path: &[u32], property: u32) -> [u32; 2] {
    let build: unsafe extern "win64" fn(*mut [u32; 2], *const u32, usize) = unsafe { std::mem::transmute(base + BUILD_PATH) };
    let mut p = path.to_vec();
    p.push(property);
    let mut result = [0; 2];
    unsafe { build(&mut result, p.as_ptr(), p.len()) };
    result
}
unsafe extern "win64" fn create_hook(creator: usize, container: usize, desc: usize, index: u32) {
    let orig = ORIGINAL_CREATE.load(Ordering::Acquire);
    if orig == 0 {
        return;
    }
    let f: unsafe extern "win64" fn(usize, usize, usize, u32) = unsafe { std::mem::transmute(orig) };
    let base = BASE.load(Ordering::Acquire);
    let home = creator == CREATOR.load(Ordering::Acquire) && container == CONTAINER.load(Ordering::Acquire);
    if !READY.load(Ordering::Acquire) || !home {
        unsafe { f(creator, container, desc, index) };
        return;
    }
    let Some(path) = descriptor_path(base, desc) else {
        unsafe { f(creator, container, desc, index) };
        return;
    };
    if path[0] == HOME {
        unsafe { f(creator, container, desc, index) };
        return;
    }
    let key = (path[0], path[1]);
    if let Some(app) = known(key) {
        if register(&app) {
            return;
        }
    } else if let Some(app) = CACHE.get_or_init(Default::default).lock().ok().and_then(|m| m.get(&path).cloned()) {
        if register(&app) {
            return;
        }
    }
    // First encounter of a foreign native tile: observe the real source fields
    // during the game's normal binding, then include it in future home refreshes.
    if ORIGINAL_PROP.load(Ordering::Acquire) == 0 || CAPTURE.with(|c| c.borrow().is_some()) {
        unsafe { f(creator, container, desc, index) };
        return;
    }
    let capture = unsafe {
        Capture {
            id_key: path_key(base, &path, 0x6F050917),
            icon_key: path_key(base, &path, 0xB650AEA9),
            enabled_key: path_key(base, &path, 0xEA3508CA),
            id: 0,
            icon: 0,
            locked: false,
        }
    };
    CAPTURE.with(|c| *c.borrow_mut() = Some(capture));
    unsafe { f(creator, container, desc, index) };
    if let Some(capture) = CAPTURE.with(|c| c.borrow_mut().take()) {
        if capture.id != 0 && capture.icon != 0 {
            let app = App {
                id: capture.id,
                icon: capture.icon,
                locked: capture.locked,
                label: format!("App {:08X}", capture.id),
            };
            let hidden = register(&app);
            if let Ok(mut map) = CACHE.get_or_init(Default::default).lock() {
                map.insert(path, app.clone());
            }
            if hidden {
                tracing::info!(
                    "phone_folder: captured & routed foreign native app {} (id={:#010x}) into Mods folder",
                    app.label,
                    app.id
                );
                NEEDS_REBUILD.with(|c| c.set(true));
            }
        }
    }
}
unsafe extern "win64" fn property_hook(group_count: u32, groups: usize, prop: usize, pair: *const [u32; 2], p0: u32, p1: u32) {
    CAPTURE.with(|cell| {
        let mut lock = cell.borrow_mut();
        let Some(c) = lock.as_mut() else { return };
        let Some(pair) = read::<[u32; 2]>(pair as usize) else { return };
        if pair != c.id_key && pair != c.icon_key && pair != c.enabled_key {
            return;
        }
        if read::<usize>(prop) != Some(BASE.load(Ordering::Acquire) + PROP_VTABLE) {
            return;
        }
        let Some(data) = read::<usize>(prop + 0x100) else { return };
        if pair == c.id_key {
            c.id = read::<u32>(data).unwrap_or(0)
        } else if pair == c.icon_key {
            c.icon = read::<u64>(data).unwrap_or(0)
        } else {
            c.locked = read::<i32>(data) == Some(0)
        }
    });
    let orig = ORIGINAL_PROP.load(Ordering::Acquire);
    if orig != 0 {
        let f: unsafe extern "win64" fn(u32, usize, usize, *const [u32; 2], u32, u32) = unsafe { std::mem::transmute(orig) };
        unsafe { f(group_count, groups, prop, pair, p0, p1) };
    }
}

pub fn install(base: usize) {
    if READY.load(Ordering::Acquire) {
        return;
    }
    let module = unsafe { GetModuleHandleA(b"vise_core.dll\0".as_ptr()) };
    if module.is_null() {
        return;
    }
    let begin = unsafe { GetProcAddress(module, b"vitrainer_core_native_phone_begin\0".as_ptr()) };
    let register = unsafe { GetProcAddress(module, b"vitrainer_core_native_phone_register\0".as_ptr()) };
    let (Some(begin), Some(register)) = (begin, register) else { return };
    let _ = API.set(unsafe { (std::mem::transmute(begin), std::mem::transmute(register)) });
    // Validate these two unhooked helpers before making virtual calls.
    if read::<[u8; 12]>(base + BUILD_PATH) != Some([0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0x48, 0x89, 0xD7, 0x48, 0x89, 0xCE])
        || read::<[u8; 9]>(base + CONT_IFACE) != Some([0x8B, 0x05, 0x12, 0xA7, 0x30, 0x06, 0x89, 0x01, 0xC3])
    {
        return;
    }
    BASE.store(base, Ordering::Release);
    let hook = |rva, entry: &[u8], callback, original: &AtomicUsize| bbc_mods::host::detour(base + rva, entry, callback, original);
    if let Err(e) = hook(PUSH, PUSH_ENTRY, push_hook as *const () as usize, &ORIGINAL_PUSH) {
        tracing::warn!("phone folder event bridge: {e}");
        return;
    }
    if let Err(e) = hook(REFRESH, REFRESH_ENTRY, refresh_hook as *const () as usize, &ORIGINAL_REFRESH) {
        tracing::warn!("phone folder refresh bridge: {e}");
        return;
    }
    if let Err(e) = hook(CREATE, CREATE_ENTRY, create_hook as *const () as usize, &ORIGINAL_CREATE) {
        tracing::warn!("phone folder tile bridge: {e}");
        return;
    }
    if let Err(e) = hook(PROP, PROP_ENTRY, property_hook as *const () as usize, &ORIGINAL_PROP) {
        tracing::warn!("phone folder foreign property bridge: {e}");
    }
    READY.store(true, Ordering::Release);
    tracing::info!("Phone folder native app bridge ready");
}

/// The external loader may still be validating its own native entry points when
/// VITrainer is loaded. Wait until the existing refresh/event hooks are placed.
pub fn install_external(base: usize) {
    std::thread::spawn(move || {
        for _ in 0..120 {
            let hooked = |address| read::<[u8; 2]>(address).is_some_and(|entry| entry[0] == 0xe9 || entry == [0xff, 0x25]);
            if hooked(base + PUSH) && hooked(base + REFRESH) {
                install(base);
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
        tracing::info!("Phone folder: external native phone hooks were not active; regular registered apps remain available");
    });
}
