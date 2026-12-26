//! Dynamic C-ABI bridge to `bbc_mods.dll` (Pause Menu > Mod Settings & host log),
//! standalone VODKA/LARP root folder resolution, and dedicated `logs/lucia-emotes.log` writer.

#![allow(dead_code)]

use std::ffi::{CString, OsString, c_char, c_void};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};

use windows_sys::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
    GetModuleFileNameW, GetModuleHandleA, GetModuleHandleExW, GetProcAddress,
};

pub type CValuesPush = extern "C" fn(ctx: *mut c_void, ptr: *const u8, len: usize);
pub type CValuesFn = extern "C" fn(ctx: *mut c_void, push: CValuesPush);

static ROOT_DIR: OnceLock<PathBuf> = OnceLock::new();
static LOG_FILE: OnceLock<Mutex<Option<std::fs::File>>> = OnceLock::new();
static TITLE_TLS_INDEX: AtomicU32 = AtomicU32::new(u32::MAX);

pub fn init(tls_index: u32) -> bool {
    TITLE_TLS_INDEX.store(tls_index, Ordering::Release);
    let _ = LOG_FILE.get_or_init(|| {
        let log_dir = root_dir().join("logs");
        let _ = fs::create_dir_all(&log_dir);
        let path = log_dir.join("lucia-emotes.log");
        let file = OpenOptions::new().create(true).write(true).truncate(true).open(path).ok();
        Mutex::new(file)
    });

    true
}

/// The title's TLS slot, live from the embedded host (which confirms it on the script thread;
/// the index read at startup can be the wrong slot under VODKA), else the startup one.
pub fn title_tls_index() -> Option<u32> {
    bbc_mods::host::title_tls_index().or_else(|| {
        let idx = TITLE_TLS_INDEX.load(Ordering::Acquire);
        (idx != u32::MAX).then_some(idx)
    })
}

pub fn has_mod_settings_sdk() -> bool { true }

/// Resolves the VODKA/LARP root folder containing `mods\lucia_emotes.dll` (or `bin\mods\lucia_emotes.dll`).
pub fn root_dir() -> &'static PathBuf {
    ROOT_DIR.get_or_init(|| {
        let mut hmod = std::ptr::null_mut();
        let ok = unsafe {
            GetModuleHandleExW(
                GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                root_dir as *const () as *const u16,
                &mut hmod,
            )
        };
        if ok != 0 && !hmod.is_null() {
            let mut buf = [0u16; 1024];
            let len = unsafe { GetModuleFileNameW(hmod, buf.as_mut_ptr(), buf.len() as u32) } as usize;
            if len > 0 && len < buf.len() {
                let dll_path = PathBuf::from(OsString::from_wide(&buf[..len]));
                if let Some(dir) = dll_path.parent() {
                    let plugins = if dir.file_name().is_some_and(|n| n.eq_ignore_ascii_case(".vise-hot")) {
                        dir.parent().unwrap_or(dir)
                    } else { dir };
                    if plugins.file_name().is_some_and(|n| n.eq_ignore_ascii_case("plugins")) {
                        return plugins.parent().unwrap_or(plugins).to_path_buf();
                    }
                }
            }
        }
        std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
    })
}

/// Returns `<root>\mods\lucia_emotes` (or `<root>\bin\mods\lucia_emotes` if present).
pub fn data_dir() -> PathBuf { root_dir().join("plugins").join("lucia_emotes") }

pub fn log(msg: &str) {
    let ts = crate::now_ms();
    if let Some(m) = LOG_FILE.get() {
        if let Ok(mut guard) = m.lock() {
            if let Some(f) = guard.as_mut() {
                let _ = writeln!(f, "[{ts:08}ms] {msg}");
                let _ = f.flush();
            }
        }
    }

}

pub fn register_switch(
    group: &'static str, key: &'static str, label: &'static str, help: &'static str,
    get: extern "C" fn() -> bool, set: extern "C" fn(bool),
) {
    bbc_mods::switches::register_c_switch(group,key,label,help,get,set);
}

pub fn register_choice(
    group: &'static str, key: &'static str, label: &'static str, help: &'static str,
    values: CValuesFn, get: extern "C" fn() -> usize, set: extern "C" fn(usize),
) {
    bbc_mods::switches::register_c_choice(group,key,label,help,values,get,set);
}

#[allow(clippy::too_many_arguments)]
pub fn register_slider(
    group: &'static str, key: &'static str, label: &'static str, help: &'static str,
    min: i32, max: i32, step: i32, suffix: &'static str, legacy_on: Option<i32>,
    get: extern "C" fn() -> i32, set: extern "C" fn(i32),
) {
    bbc_mods::switches::register_c_slider(group, key, label, help, min, max, step, suffix, legacy_on, get, set);
}

pub(crate) mod language {
    use std::borrow::Cow;
    #[allow(dead_code)]
    pub fn mode() -> u8 { 0 }
    #[allow(dead_code)]
    pub fn tr(text: &str) -> Cow<'_, str> { Cow::Borrowed(text) }
}
