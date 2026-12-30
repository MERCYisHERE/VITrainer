//! Standalone VISE plugin: native first-person camera toggle (gamepad camera menu Y prompt) and horizontal FOV INI.

#![allow(unsafe_op_in_unsafe_fn)]
// `[lib] name = "NativeFirstPerson"` intentionally produces `NativeFirstPerson.dll`.
#![allow(non_snake_case)]

mod firstperson;
mod fov;
mod fov_sync;
mod hooks;
mod log;
mod pause_menu;
mod restore;
mod thread_pause;
mod update_check;
mod vise;

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Once;

pub(crate) static INSTALLED: AtomicBool = AtomicBool::new(false);
static MODULE: AtomicUsize = AtomicUsize::new(0);
pub(crate) static ENABLED: AtomicBool = AtomicBool::new(false);

pub(crate) fn poll_enabled() -> bool {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if last.is_some_and(|at| at.elapsed() < Duration::from_millis(250)) {
        return ENABLED.load(Ordering::Acquire);
    }
    *last = Some(Instant::now());
    let desired = module_dir().and_then(|dir| std::fs::read_to_string(dir.join("VITrainer-NativeFirstPerson.ini")).ok())
        .and_then(|text| text.lines().find_map(|line| {
            let (key, value) = line.split_once('=')?;
            key.trim().eq_ignore_ascii_case("live_enabled").then(|| matches!(value.trim(), "1" | "true" | "on"))
        })).unwrap_or(true);
    let old = ENABLED.swap(desired, Ordering::AcqRel);
    if old != desired && INSTALLED.load(Ordering::Acquire) {
        firstperson::set_enabled(desired);
    } else if !desired {
        firstperson::finish_leaving();
    }
    desired
}

fn module_dir() -> Option<std::path::PathBuf> {
    let h = MODULE.load(Ordering::Relaxed);
    if h == 0 {
        return None;
    }
    let mut buf = [0u16; 1024];
    let len = unsafe {
        windows_sys::Win32::System::LibraryLoader::GetModuleFileNameW(
            h as _,
            buf.as_mut_ptr(),
            buf.len() as u32,
        )
    };
    if len == 0 {
        return None;
    }
    let path = std::path::PathBuf::from(String::from_utf16_lossy(&buf[..len as usize]));
    let dir = path.parent()?;
    if dir.file_name().is_some_and(|name| name == ".vise-hot") {
        dir.parent().map(std::path::Path::to_path_buf)
    } else {
        Some(dir.to_path_buf())
    }
}

/// Initializes sidecar logging and FOV configuration once outside the DLL loader lock.
pub(crate) fn ensure_runtime_init() {
    static INIT: Once = Once::new();
    INIT.call_once(|| {
        let h = MODULE.load(Ordering::Acquire);
        if h != 0 {
            log::init_beside_module(h);
        }
        log::line("NativeFirstPerson: runtime initialized");
        let native = module_dir()
            .map(|dir| fov_sync::native_ini_path_for_dir(&dir))
            .unwrap_or_else(|| std::path::PathBuf::from("plugins/NativeFirstPerson.ini"));
        fov_sync::init(native);
        if poll_enabled() { update_check::start_async_if_enabled(); }
    });
}

/// Windows DLL entry point invoked by the OS loader.
///
/// # Safety
/// Must only be called by the Windows loader with a valid module handle and attach/detach reason.
#[no_mangle]
pub unsafe extern "system" fn DllMain(
    module: *mut std::ffi::c_void,
    reason: u32,
    _reserved: *mut std::ffi::c_void,
) -> i32 {
    const DLL_PROCESS_ATTACH: u32 = 1;
    if reason == DLL_PROCESS_ATTACH {
        MODULE.store(module as usize, Ordering::Release);
        unsafe {
            windows_sys::Win32::System::LibraryLoader::DisableThreadLibraryCalls(module);
        }
    }
    1
}
