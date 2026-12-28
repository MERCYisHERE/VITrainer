//! Host Win32 API resolution from the Windows x64 PEB.
//!
//! Z-ROX mods are freestanding images with no import table of their own. Most OS
//! calls go through the game's IAT (`crate::sys`), which only exposes what the
//! Xbox title itself imports. When a mod needs host Win32 APIs that the title
//! does not import (such as `VirtualProtect`, `FlushInstructionCache`,
//! `GetAsyncKeyState`, or window subclassing), this module resolves them
//! directly from the host process's loaded DLLs via `gs:[0x60]` (`PEB.Ldr`).
//!
//! On non-Windows or non-x86_64 targets (such as host unit tests on macOS/Linux),
//! all helpers compile as safe stubs that return `None` / `false` / `0`.

use alloc::string::String;
use core::ffi::c_void;

/// The folder (with a trailing `\\`) where the mod keeps its files on the host, written with the
/// host's own file functions; empty: through the game's (see [`set_data_dir`]).
static DATA_DIR: crate::sys::Mutex<String> = crate::sys::Mutex::new(String::new());

/// Makes mod files (settings, store) go to `dir` on the host, through the host's own file
/// functions: a compatibility layer such as VIctory may redirect or refuse the game's.
pub fn set_data_dir(dir: &str) {
    let mut d = DATA_DIR.lock();
    d.clear();
    d.push_str(dir);
    if !d.is_empty() && !d.ends_with('\\') {
        d.push('\\');
    }
}

/// The folder set with [`set_data_dir`], if any.
pub fn data_dir() -> Option<String> {
    let d = DATA_DIR.lock();
    (!d.is_empty()).then(|| d.clone())
}

/// Older data folders (each with a trailing `\\`) whose saved files are moved into
/// [`data_dir`] the first time it lacks them.
static LEGACY_DATA_DIRS: crate::sys::Mutex<alloc::vec::Vec<String>> = crate::sys::Mutex::new(alloc::vec::Vec::new());

/// Sets the older data folders [`legacy_data_dirs`] reports.
pub fn set_legacy_data_dirs(dirs: alloc::vec::Vec<String>) {
    *LEGACY_DATA_DIRS.lock() = dirs;
}

/// The older data folders to migrate saved files from.
pub fn legacy_data_dirs() -> alloc::vec::Vec<String> {
    LEGACY_DATA_DIRS.lock().clone()
}

/// Creates `path` and every missing folder above it. `true` if it exists now.
pub fn create_host_dir_all(path: &str) -> bool {
    let path = path.trim_end_matches('\\');
    if path.is_empty() {
        return false;
    }
    // Skip the drive (`C:`) or the UNC share (`\\\\server\\share`): those can't be created.
    let skip = if path.starts_with("\\\\") { 4 } else { 1 };
    let mut done = String::new();
    for (i, part) in path.split('\\').enumerate() {
        if i > 0 {
            done.push('\\');
        }
        done.push_str(part);
        if i >= skip && !part.is_empty() && !create_host_dir(&done) {
            return false;
        }
    }
    create_host_dir(path)
}

/// A host API failure and its Win32 error code, when the API reported one.
#[derive(Clone, Copy, Debug)]
pub struct HostError {
    pub operation: &'static str,
    pub code: Option<u32>,
}

impl core::fmt::Display for HostError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self.code {
            Some(code) => write!(f, "{} failed (Win32 error {code})", self.operation),
            None => write!(f, "{} is unavailable", self.operation),
        }
    }
}

pub type Hwnd = *mut c_void;
pub type Handle = *mut c_void;

pub const GWLP_WNDPROC: i32 = -4;
pub const WM_MOUSEWHEEL: u32 = 0x020A;

pub const MEM_COMMIT: u32 = 0x1000;
pub const MEM_RESERVE: u32 = 0x2000;
pub const MEM_RELEASE: u32 = 0x8000;
pub const PAGE_READWRITE: u32 = 0x04;
pub const PAGE_EXECUTE_READ: u32 = 0x20;
pub const PAGE_EXECUTE_READWRITE: u32 = 0x40;

/// Resolved host Win32 function pointers.
#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
pub struct Win32Api {
    pub virtual_alloc: unsafe extern "system" fn(*const c_void, usize, u32, u32) -> *mut c_void,
    pub virtual_free: unsafe extern "system" fn(*mut c_void, usize, u32) -> i32,
    pub virtual_protect: unsafe extern "system" fn(*const c_void, usize, u32, *mut u32) -> i32,
    pub flush_instruction_cache: unsafe extern "system" fn(Handle, *const c_void, usize) -> i32,
    pub get_current_process: unsafe extern "system" fn() -> Handle,
    pub get_current_process_id: unsafe extern "system" fn() -> u32,
    pub get_environment_variable_w: unsafe extern "system" fn(*const u16, *mut u16, u32) -> u32,
    pub get_async_key_state: unsafe extern "system" fn(i32) -> i16,
    pub get_foreground_window: unsafe extern "system" fn() -> Hwnd,
    pub get_window_thread_process_id: unsafe extern "system" fn(Hwnd, *mut u32) -> u32,
    pub get_window_long_ptr_w: unsafe extern "system" fn(Hwnd, i32) -> isize,
    pub set_window_long_ptr_w: unsafe extern "system" fn(Hwnd, i32, isize) -> isize,
    pub call_window_proc_w: unsafe extern "system" fn(isize, Hwnd, u32, usize, isize) -> isize,
}

#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
mod imp {
    use super::*;
    use alloc::vec::Vec;
    use core::cell::UnsafeCell;
    use core::mem::MaybeUninit;
    use core::sync::atomic::{AtomicU8, Ordering};

    struct ApiCell(UnsafeCell<MaybeUninit<Win32Api>>);
    unsafe impl Sync for ApiCell {}

    // 0 = uninit, 1 = initializing, 2 = ready, 3 = failed
    static API_STATE: AtomicU8 = AtomicU8::new(0);
    static API_CELL: ApiCell = ApiCell(UnsafeCell::new(MaybeUninit::uninit()));

    /// Returns the cached host Win32 API table, resolving it once from the PEB.
    /// Returns `None` if any required module or export cannot be resolved.
    pub fn api() -> Option<&'static Win32Api> {
        loop {
            match API_STATE.load(Ordering::Acquire) {
                2 => {
                    // SAFETY: initialized before state transitioned to 2.
                    return Some(unsafe { (*API_CELL.0.get()).assume_init_ref() });
                }
                3 => return None,
                0 => {
                    if API_STATE
                        .compare_exchange(0, 1, Ordering::AcqRel, Ordering::Acquire)
                        .is_ok()
                    {
                        match unsafe { resolve_all() } {
                            Some(resolved) => {
                                // SAFETY: we own state 1 exclusively.
                                unsafe { (*API_CELL.0.get()).write(resolved) };
                                API_STATE.store(2, Ordering::Release);
                                return Some(unsafe { (*API_CELL.0.get()).assume_init_ref() });
                            }
                            None => {
                                API_STATE.store(3, Ordering::Release);
                                return None;
                            }
                        }
                    }
                }
                _ => core::hint::spin_loop(),
            }
        }
    }

    /// Reads the current process's PEB pointer from `gs:[0x60]`.
    #[inline]
    unsafe fn peb_ptr() -> *const u8 {
        let peb: *const u8;
        core::arch::asm!(
            "mov {}, gs:[0x60]",
            out(reg) peb,
            options(nostack, pure, readonly)
        );
        peb
    }

    fn utf16_eq_ascii_ignore_case(wide: &[u16], ascii: &str) -> bool {
        let bytes = ascii.as_bytes();
        if wide.len() != bytes.len() {
            return false;
        }
        for (&w, &b) in wide.iter().zip(bytes.iter()) {
            if w > 0x7F || (w as u8).to_ascii_lowercase() != b.to_ascii_lowercase() {
                return false;
            }
        }
        true
    }

    /// Case-insensitive ASCII prefix match against a UTF-16 module name.
    fn utf16_starts_with_ascii_ignore_case(wide: &[u16], prefix: &str) -> bool {
        let bytes = prefix.as_bytes();
        if wide.len() < bytes.len() {
            return false;
        }
        for (&w, &b) in wide.iter().zip(bytes.iter()) {
            if w > 0x7F || (w as u8).to_ascii_lowercase() != b.to_ascii_lowercase() {
                return false;
            }
        }
        true
    }

    /// Finds a loaded module's base address whose `BaseDllName` starts with `prefix`
    /// (case-insensitive) via `PEB.Ldr`. Matches both `vitrainer-bbc.asi` and shadow copies
    /// like `vitrainer-bbc.1.12345.asi`.
    ///
    /// # Safety
    /// Must only be called in a Windows x64 process.
    pub unsafe fn find_module_prefix(prefix: &str) -> Option<*const u8> {
        let peb = peb_ptr();
        if peb.is_null() {
            return None;
        }
        let ldr = *(peb.add(0x18) as *const *const u8);
        if ldr.is_null() {
            return None;
        }
        let head = ldr.add(0x20);
        let mut cur = *(head as *const *const u8);
        for _ in 0..4096 {
            if cur.is_null() || cur == head {
                break;
            }
            let dll_base = *(cur.add(0x20) as *const *const u8);
            let name_len_bytes = *(cur.add(0x48) as *const u16) as usize;
            let name_buf = *(cur.add(0x50) as *const *const u16);
            if !dll_base.is_null() && !name_buf.is_null() && name_len_bytes >= 2 {
                let wide = core::slice::from_raw_parts(name_buf, name_len_bytes / 2);
                if utf16_starts_with_ascii_ignore_case(wide, prefix) {
                    return Some(dll_base);
                }
            }
            cur = *(cur as *const *const u8);
        }
        None
    }

    /// Finds a loaded module's base address by `BaseDllName` (case-insensitive) via `PEB.Ldr`.
    ///
    /// # Safety
    /// Must only be called in a Windows x64 process.
    pub unsafe fn find_module(name: &str) -> Option<*const u8> {
        let peb = peb_ptr();
        if peb.is_null() {
            return None;
        }
        // PEB.Ldr at +0x18
        let ldr = *(peb.add(0x18) as *const *const u8);
        if ldr.is_null() {
            return None;
        }
        // PEB_LDR_DATA.InMemoryOrderModuleList at +0x20
        let head = ldr.add(0x20);
        let mut cur = *(head as *const *const u8);
        for _ in 0..4096 {
            if cur.is_null() || cur == head {
                break;
            }
            // Relative to LDR_DATA_TABLE_ENTRY.InMemoryOrderLinks (+0x10):
            //   DllBase      at +0x30 - 0x10 = +0x20
            //   BaseDllName  at +0x58 - 0x10 = +0x48 (UNICODE_STRING: u16 Length, u16 MaxLength, u32 pad, *const u16 Buffer)
            let dll_base = *(cur.add(0x20) as *const *const u8);
            let name_len_bytes = *(cur.add(0x48) as *const u16) as usize;
            let name_buf = *(cur.add(0x50) as *const *const u16);
            if !dll_base.is_null() && !name_buf.is_null() && name_len_bytes >= 2 {
                let wide = core::slice::from_raw_parts(name_buf, name_len_bytes / 2);
                if utf16_eq_ascii_ignore_case(wide, name) {
                    return Some(dll_base);
                }
            }
            cur = *(cur as *const *const u8);
        }
        None
    }

    /// Every module in the process: base, size of its image, and file name.
    ///
    /// # Safety
    /// Must only be called in a Windows x64 process.
    pub unsafe fn modules() -> Vec<(usize, usize, String)> {
        let mut out = Vec::new();
        let peb = peb_ptr();
        if peb.is_null() {
            return out;
        }
        let ldr = *(peb.add(0x18) as *const *const u8);
        if ldr.is_null() {
            return out;
        }
        // As in `find_module`; SizeOfImage is at +0x40 of the entry.
        let head = ldr.add(0x20);
        let mut cur = *(head as *const *const u8);
        while out.len() < 1024 && !cur.is_null() && cur != head {
            let base = *(cur.add(0x20) as *const usize);
            let size = *(cur.add(0x30) as *const u32) as usize;
            let len = *(cur.add(0x48) as *const u16) as usize / 2;
            let name = *(cur.add(0x50) as *const *const u16);
            if base != 0 && !name.is_null() {
                out.push((base, size, String::from_utf16_lossy(core::slice::from_raw_parts(name, len))));
            }
            cur = *(cur as *const *const u8);
        }
        out
    }

    /// The full host path of the loaded module whose image starts at `base`
    /// (`LDR_DATA_TABLE_ENTRY.FullDllName`), via `PEB.Ldr`.
    ///
    /// # Safety
    /// Must only be called in a Windows x64 process.
    pub unsafe fn module_path(base: usize) -> Option<String> {
        let peb = peb_ptr();
        if peb.is_null() || base == 0 {
            return None;
        }
        let ldr = *(peb.add(0x18) as *const *const u8);
        if ldr.is_null() {
            return None;
        }
        let head = ldr.add(0x20);
        let mut cur = *(head as *const *const u8);
        for _ in 0..4096 {
            if cur.is_null() || cur == head {
                break;
            }
            // Relative to InMemoryOrderLinks (+0x10): DllBase at +0x20, FullDllName at +0x38
            // (UNICODE_STRING: u16 Length, u16 MaxLength, u32 pad, *const u16 Buffer).
            let dll_base = *(cur.add(0x20) as *const usize);
            if dll_base == base {
                let len = *(cur.add(0x38) as *const u16) as usize;
                let buf = *(cur.add(0x40) as *const *const u16);
                if buf.is_null() || len < 2 {
                    return None;
                }
                return Some(String::from_utf16_lossy(core::slice::from_raw_parts(buf, len / 2)));
            }
            cur = *(cur as *const *const u8);
        }
        None
    }

    unsafe fn cstr_eq(ptr: *const u8, target: &[u8]) -> bool {
        for (i, &b) in target.iter().enumerate() {
            if *ptr.add(i) != b {
                return false;
            }
        }
        *ptr.add(target.len()) == 0
    }

    unsafe fn find_export_depth(
        module_base: *const u8,
        name: &str,
        forwarders_left: u8,
    ) -> Option<*const c_void> {
        if module_base.is_null() {
            return None;
        }
        // DOS header magic "MZ"
        if *(module_base as *const u16) != 0x5A4D {
            return None;
        }
        let e_lfanew = *(module_base.add(0x3C) as *const u32) as usize;
        let nt = module_base.add(e_lfanew);
        // PE signature "PE\0\0"
        if *(nt as *const u32) != 0x0000_4550 {
            return None;
        }
        // Optional header magic PE32+ (0x020B) at nt + 0x18
        if *(nt.add(0x18) as *const u16) != 0x020B {
            return None;
        }
        // NumberOfRvaAndSizes at nt + 0x84
        let num_dirs = *(nt.add(0x84) as *const u32);
        if num_dirs == 0 {
            return None;
        }
        // Export Directory DataDirectory[0] at nt + 0x88
        let export_rva = *(nt.add(0x88) as *const u32) as usize;
        let export_size = *(nt.add(0x8C) as *const u32) as usize;
        if export_rva == 0 || export_size == 0 {
            return None;
        }

        let exp = module_base.add(export_rva);
        let num_funcs = *(exp.add(0x14) as *const u32) as usize;
        let num_names = *(exp.add(0x18) as *const u32) as usize;
        let funcs_rva = *(exp.add(0x1C) as *const u32) as usize;
        let names_rva = *(exp.add(0x20) as *const u32) as usize;
        let ords_rva = *(exp.add(0x24) as *const u32) as usize;
        if num_funcs == 0 || num_names == 0 || funcs_rva == 0 || names_rva == 0 || ords_rva == 0 {
            return None;
        }

        let funcs = module_base.add(funcs_rva) as *const u32;
        let names = module_base.add(names_rva) as *const u32;
        let ords = module_base.add(ords_rva) as *const u16;
        let target = name.as_bytes();

        for i in 0..num_names {
            let name_rva = *names.add(i) as usize;
            if name_rva == 0 {
                continue;
            }
            let sym_ptr = module_base.add(name_rva);
            if cstr_eq(sym_ptr, target) {
                let ord = *ords.add(i) as usize;
                if ord >= num_funcs {
                    return None;
                }
                let func_rva = *funcs.add(ord) as usize;
                if func_rva == 0 {
                    return None;
                }
                // Forwarded export: RVA falls inside the export directory table.
                if func_rva >= export_rva && func_rva < export_rva + export_size {
                    return resolve_forwarder(module_base.add(func_rva), forwarders_left.checked_sub(1)?);
                }
                return Some(module_base.add(func_rva) as *const c_void);
            }
        }
        None
    }

    unsafe fn resolve_forwarder(fwd_ptr: *const u8, forwarders_left: u8) -> Option<*const c_void> {
        let mut len = 0usize;
        while len < 256 && *fwd_ptr.add(len) != 0 {
            len += 1;
        }
        let fwd = core::str::from_utf8(core::slice::from_raw_parts(fwd_ptr, len)).ok()?;
        let dot = fwd.rfind('.')?;
        let dll_stem = &fwd[..dot];
        let sym = &fwd[dot + 1..];
        if dll_stem.is_empty() || sym.is_empty() || sym.starts_with('#') {
            return None;
        }
        let mut dll_name = String::with_capacity(dll_stem.len() + 4);
        dll_name.push_str(dll_stem);
        if !dll_stem.ends_with(".dll") && !dll_stem.ends_with(".DLL") {
            dll_name.push_str(".dll");
        }
        let target_base = find_module(&dll_name)?;
        find_export_depth(target_base, sym, forwarders_left)
    }

    /// Resolves a named export from a loaded PE32+ module (following forwarded exports).
    ///
    /// # Safety
    /// `module_base` must point to a mapped PE32+ image.
    pub unsafe fn find_export(module_base: *const u8, name: &str) -> Option<*const c_void> {
        find_export_depth(module_base, name, 4)
    }

    /// Resolves a named export from a loaded module by DLL name (case-insensitive).
    ///
    /// # Safety
    /// Must only be called in a Windows x64 process.
    pub unsafe fn resolve_proc(module: &str, name: &str) -> Option<*const c_void> {
        let base = find_module(module)?;
        find_export(base, name)
    }

    /// Resolves a direct export without allocating, before the game allocator is linked.
    ///
    /// # Safety
    /// Must only be called in a Windows x64 process.
    pub unsafe fn resolve_direct_proc(module: &str, name: &str) -> Option<*const c_void> {
        find_export_depth(find_module(module)?, name, 0)
    }

    unsafe fn resolve_kernel(
        kernelbase: Option<*const u8>,
        kernel32: Option<*const u8>,
        name: &str,
    ) -> Option<*const c_void> {
        if let Some(kb) = kernelbase {
            if let Some(p) = find_export(kb, name) {
                return Some(p);
            }
        }
        if let Some(k32) = kernel32 {
            if let Some(p) = find_export(k32, name) {
                return Some(p);
            }
        }
        None
    }

    unsafe fn resolve_all() -> Option<Win32Api> {
        let kernelbase = find_module("kernelbase.dll");
        let kernel32 = find_module("kernel32.dll");
        let user32 = find_module("user32.dll")?;

        let virtual_alloc = resolve_kernel(kernelbase, kernel32, "VirtualAlloc")?;
        let virtual_free = resolve_kernel(kernelbase, kernel32, "VirtualFree")?;
        let virtual_protect = resolve_kernel(kernelbase, kernel32, "VirtualProtect")?;
        let flush_instruction_cache =
            resolve_kernel(kernelbase, kernel32, "FlushInstructionCache")?;
        let get_current_process = resolve_kernel(kernelbase, kernel32, "GetCurrentProcess")?;
        let get_current_process_id = resolve_kernel(kernelbase, kernel32, "GetCurrentProcessId")?;
        let get_environment_variable_w =
            resolve_kernel(kernelbase, kernel32, "GetEnvironmentVariableW")?;

        let get_async_key_state = find_export(user32, "GetAsyncKeyState")?;
        let get_foreground_window = find_export(user32, "GetForegroundWindow")?;
        let get_window_thread_process_id = find_export(user32, "GetWindowThreadProcessId")?;
        let get_window_long_ptr_w = find_export(user32, "GetWindowLongPtrW")?;
        let set_window_long_ptr_w = find_export(user32, "SetWindowLongPtrW")?;
        let call_window_proc_w = find_export(user32, "CallWindowProcW")?;

        Some(Win32Api {
            virtual_alloc: core::mem::transmute(virtual_alloc),
            virtual_free: core::mem::transmute(virtual_free),
            virtual_protect: core::mem::transmute(virtual_protect),
            flush_instruction_cache: core::mem::transmute(flush_instruction_cache),
            get_current_process: core::mem::transmute(get_current_process),
            get_current_process_id: core::mem::transmute(get_current_process_id),
            get_environment_variable_w: core::mem::transmute(get_environment_variable_w),
            get_async_key_state: core::mem::transmute(get_async_key_state),
            get_foreground_window: core::mem::transmute(get_foreground_window),
            get_window_thread_process_id: core::mem::transmute(get_window_thread_process_id),
            get_window_long_ptr_w: core::mem::transmute(get_window_long_ptr_w),
            set_window_long_ptr_w: core::mem::transmute(set_window_long_ptr_w),
            call_window_proc_w: core::mem::transmute(call_window_proc_w),
        })
    }

    /// Reads a Windows environment variable via `GetEnvironmentVariableW`.
    pub fn env_var(name: &str) -> Option<String> {
        let api = api()?;
        let mut wide_name: Vec<u16> = name.encode_utf16().collect();
        wide_name.push(0);
        let mut buf = [0u16; 256];
        // SAFETY: valid NUL-terminated UTF-16 name and writable output buffer.
        let n = unsafe {
            (api.get_environment_variable_w)(wide_name.as_ptr(), buf.as_mut_ptr(), buf.len() as u32)
        } as usize;
        if n == 0 || n >= buf.len() {
            return None;
        }
        Some(String::from_utf16_lossy(&buf[..n]))
    }

    /// Returns whether virtual key `vk` is currently held down (`GetAsyncKeyState(vk) < 0`).
    #[inline]
    pub fn async_key_down(vk: i32) -> bool {
        let Some(api) = api() else {
            return false;
        };
        // SAFETY: plain Win32 key-state query.
        unsafe { (api.get_async_key_state)(vk) < 0 }
    }

    /// Returns the foreground window handle if it belongs to the current process.
    pub fn focused_window() -> Option<Hwnd> {
        let api = api()?;
        let mut pid = 0u32;
        // SAFETY: plain Win32 foreground query.
        unsafe {
            let hwnd = (api.get_foreground_window)();
            if hwnd.is_null() {
                return None;
            }
            (api.get_window_thread_process_id)(hwnd, &mut pid);
            (pid == (api.get_current_process_id)()).then_some(hwnd)
        }
    }

    /// Reads `GetWindowLongPtrW(hwnd, index)`.
    ///
    /// # Safety
    /// `hwnd` must be a valid window handle.
    pub unsafe fn get_window_long_ptr(hwnd: Hwnd, index: i32) -> isize {
        let Some(api) = api() else {
            return 0;
        };
        (api.get_window_long_ptr_w)(hwnd, index)
    }

    /// Writes `SetWindowLongPtrW(hwnd, index, new_val)`.
    ///
    /// # Safety
    /// `hwnd` must be a valid window handle and `new_val` must be valid for `index`.
    pub unsafe fn set_window_long_ptr(hwnd: Hwnd, index: i32, new_val: isize) -> isize {
        let Some(api) = api() else {
            return 0;
        };
        (api.set_window_long_ptr_w)(hwnd, index, new_val)
    }

    /// Forwards a window message to `CallWindowProcW`.
    ///
    /// # Safety
    /// `prev` must be a valid previous `WNDPROC` for `hwnd`.
    pub unsafe fn call_window_proc(
        prev: isize,
        hwnd: Hwnd,
        msg: u32,
        wparam: usize,
        lparam: isize,
    ) -> isize {
        let Some(api) = api() else {
            return 0;
        };
        (api.call_window_proc_w)(prev, hwnd, msg, wparam, lparam)
    }

    /// Returns `GetCurrentProcessId()`.
    pub fn current_process_id() -> u32 {
        let Some(api) = api() else {
            return 0;
        };
        unsafe { (api.get_current_process_id)() }
    }

    type CreateFileW = unsafe extern "system" fn(*const u16, u32, u32, *mut c_void, u32, u32, *mut c_void) -> Handle;
    type WriteFile = unsafe extern "system" fn(Handle, *const u8, u32, *mut u32, *mut c_void) -> i32;

    /// Opens (or creates) a file on the host for appending, with the host's own `CreateFileW`:
    /// not the game's file functions, which a compatibility layer may redirect. The handle as
    /// `usize`, or `None`.
    pub fn open_append(path: &str) -> Option<usize> {
        const FILE_APPEND_DATA: u32 = 0x0004;
        const SHARE_READ_WRITE: u32 = 0x0001 | 0x0002;
        const OPEN_ALWAYS: u32 = 4;
        const FILE_ATTRIBUTE_NORMAL: u32 = 0x80;
        // SAFETY: modules already loaded in this process; the export has this signature.
        let create: CreateFileW = unsafe {
            let f = resolve_kernel(find_module("kernelbase.dll"), find_module("kernel32.dll"), "CreateFileW")?;
            core::mem::transmute(f)
        };
        let mut wide: Vec<u16> = path.encode_utf16().collect();
        wide.push(0);
        // SAFETY: a NUL-terminated path; no security attributes or template.
        let h = unsafe {
            create(
                wide.as_ptr(),
                FILE_APPEND_DATA,
                SHARE_READ_WRITE,
                core::ptr::null_mut(),
                OPEN_ALWAYS,
                FILE_ATTRIBUTE_NORMAL,
                core::ptr::null_mut(),
            )
        };
        let h = h as usize;
        (h != 0 && h != usize::MAX).then_some(h)
    }

    /// Writes `data` to a new file on the host (replacing one that is there), with the host's own
    /// file functions. `false` if it couldn't be written.
    pub fn write_new_file(path: &str, data: &[u8]) -> bool {
        const GENERIC_WRITE: u32 = 0x4000_0000;
        const CREATE_ALWAYS: u32 = 2;
        const FILE_ATTRIBUTE_NORMAL: u32 = 0x80;
        // SAFETY: modules already loaded in this process; the exports have these signatures.
        let (create, close): (CreateFileW, unsafe extern "system" fn(Handle) -> i32) = unsafe {
            let kb = find_module("kernelbase.dll");
            let k32 = find_module("kernel32.dll");
            let Some(c) = resolve_kernel(kb, k32, "CreateFileW") else { return false };
            let Some(x) = resolve_kernel(kb, k32, "CloseHandle") else { return false };
            (core::mem::transmute(c), core::mem::transmute(x))
        };
        let mut wide: Vec<u16> = path.encode_utf16().collect();
        wide.push(0);
        // SAFETY: a NUL-terminated path; no security attributes or template.
        let h = unsafe {
            create(wide.as_ptr(), GENERIC_WRITE, 0, core::ptr::null_mut(), CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, core::ptr::null_mut())
        };
        if h.is_null() || h as usize == usize::MAX {
            return false;
        }
        let mut ok = true;
        for chunk in data.chunks(1 << 20) {
            ok &= write_handle(h as usize, chunk);
        }
        // SAFETY: the handle we opened.
        unsafe { close(h) };
        ok
    }

    fn wide(path: &str) -> Vec<u16> {
        let mut w: Vec<u16> = path.encode_utf16().collect();
        w.push(0);
        w
    }

    /// A kernel export by name (kernelbase first), from modules already loaded.
    fn kfn(name: &str) -> Option<*const c_void> {
        // SAFETY: only loaded modules are looked at.
        unsafe { resolve_kernel(find_module("kernelbase.dll"), find_module("kernel32.dll"), name) }
    }

    fn host_error(operation: &'static str) -> super::HostError {
        let code = kfn("GetLastError").map(|p| {
            // SAFETY: Windows' GetLastError takes no arguments and returns a DWORD.
            unsafe { core::mem::transmute::<_, unsafe extern "system" fn() -> u32>(p)() }
        });
        super::HostError { operation, code }
    }

    fn missing(operation: &'static str) -> super::HostError {
        super::HostError { operation, code: None }
    }

    type CloseHandle = unsafe extern "system" fn(Handle) -> i32;

    /// An append-only file owned by the host. Only the writer thread uses its handle.
    pub struct HostAppend {
        handle: Handle,
        close: CloseHandle,
        write: WriteFile,
        flush: unsafe extern "system" fn(Handle) -> i32,
    }

    // The Windows handle can be transferred to the worker and is closed exactly once.
    unsafe impl Send for HostAppend {}

    impl HostAppend {
        pub fn open(path: &str) -> Result<(Self, u64), super::HostError> {
            type SetFilePointerEx = unsafe extern "system" fn(Handle, i64, *mut i64, u32) -> i32;
            let create: CreateFileW = unsafe { core::mem::transmute(kfn("CreateFileW").ok_or_else(|| missing("CreateFileW"))?) };
            let close: CloseHandle = unsafe { core::mem::transmute(kfn("CloseHandle").ok_or_else(|| missing("CloseHandle"))?) };
            let write: WriteFile = unsafe { core::mem::transmute(kfn("WriteFile").ok_or_else(|| missing("WriteFile"))?) };
            let flush = unsafe { core::mem::transmute(kfn("FlushFileBuffers").ok_or_else(|| missing("FlushFileBuffers"))?) };
            let seek: SetFilePointerEx = unsafe { core::mem::transmute(kfn("SetFilePointerEx").ok_or_else(|| missing("SetFilePointerEx"))?) };
            let path = wide(path);
            // GENERIC_WRITE with read and delete sharing. OPEN_ALWAYS keeps prior captures.
            let handle = unsafe { create(path.as_ptr(), 0x4000_0000, 5, core::ptr::null_mut(), 4, 0x80, core::ptr::null_mut()) };
            if handle.is_null() || handle as usize == usize::MAX {
                return Err(host_error("CreateFileW"));
            }
            let file = Self { handle, close, write, flush };
            let mut len = 0i64;
            if unsafe { seek(handle, 0, &mut len, 2) } == 0 {
                return Err(host_error("SetFilePointerEx"));
            }
            Ok((file, len as u64))
        }

        pub fn write_all(&self, mut bytes: &[u8]) -> Result<(), super::HostError> {
            while !bytes.is_empty() {
                let mut written = 0;
                let count = bytes.len().min(u32::MAX as usize) as u32;
                if unsafe { (self.write)(self.handle, bytes.as_ptr(), count, &mut written, core::ptr::null_mut()) } == 0 {
                    return Err(host_error("WriteFile"));
                }
                if written == 0 || written > count {
                    return Err(super::HostError { operation: "WriteFile returned an invalid byte count", code: Some(written) });
                }
                bytes = &bytes[written as usize..];
            }
            Ok(())
        }

        pub fn flush(&self) -> Result<(), super::HostError> {
            if unsafe { (self.flush)(self.handle) } != 0 { Ok(()) } else { Err(host_error("FlushFileBuffers")) }
        }
    }

    impl Drop for HostAppend {
        fn drop(&mut self) {
            unsafe { (self.close)(self.handle) };
        }
    }

    /// Replaces the rolling backup with the current host file without going through the title.
    pub fn rotate_host_log(path: &str, previous: &str) -> Result<(), super::HostError> {
        type MoveFileExW = unsafe extern "system" fn(*const u16, *const u16, u32) -> i32;
        let mv: MoveFileExW = unsafe { core::mem::transmute(kfn("MoveFileExW").ok_or_else(|| missing("MoveFileExW"))?) };
        // MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH.
        if unsafe { mv(wide(path).as_ptr(), wide(previous).as_ptr(), 9) } != 0 {
            Ok(())
        } else {
            Err(host_error("MoveFileExW"))
        }
    }

    /// Starts a thread through the host kernel rather than a translated title import.
    ///
    /// # Safety
    /// The entry point must be safe on a host thread and remain valid until it returns.
    pub unsafe fn spawn_host_thread(entry: unsafe extern "system" fn(*mut c_void) -> u32) -> Result<(), super::HostError> {
        type CreateThread = unsafe extern "system" fn(*mut c_void, usize, unsafe extern "system" fn(*mut c_void) -> u32, *mut c_void, u32, *mut u32) -> Handle;
        let create: CreateThread = unsafe { core::mem::transmute(kfn("CreateThread").ok_or_else(|| missing("CreateThread"))?) };
        let close: CloseHandle = unsafe { core::mem::transmute(kfn("CloseHandle").ok_or_else(|| missing("CloseHandle"))?) };
        let handle = unsafe { create(core::ptr::null_mut(), 0, entry, core::ptr::null_mut(), 0, core::ptr::null_mut()) };
        if handle.is_null() {
            return Err(host_error("CreateThread"));
        }
        unsafe { close(handle) };
        Ok(())
    }

    /// Reads a whole file on the host (up to `max` bytes) with the host's own file functions.
    pub fn read_host_file(path: &str, max: usize) -> Option<Vec<u8>> {
        const GENERIC_READ: u32 = 0x8000_0000;
        const SHARE_READ_WRITE: u32 = 0x0001 | 0x0002;
        const OPEN_EXISTING: u32 = 3;
        type ReadFile = unsafe extern "system" fn(Handle, *mut u8, u32, *mut u32, *mut c_void) -> i32;
        // SAFETY: the exports have these signatures.
        let (create, read, close): (CreateFileW, ReadFile, unsafe extern "system" fn(Handle) -> i32) = unsafe {
            (core::mem::transmute(kfn("CreateFileW")?), core::mem::transmute(kfn("ReadFile")?), core::mem::transmute(kfn("CloseHandle")?))
        };
        let w = wide(path);
        // SAFETY: a NUL-terminated path.
        let h = unsafe { create(w.as_ptr(), GENERIC_READ, SHARE_READ_WRITE, core::ptr::null_mut(), OPEN_EXISTING, 0x80, core::ptr::null_mut()) };
        if h.is_null() || h as usize == usize::MAX {
            return None;
        }
        let mut out = Vec::new();
        let mut buf = [0u8; 16384];
        loop {
            let mut got = 0u32;
            // SAFETY: `buf` holds its length.
            let ok = unsafe { read(h, buf.as_mut_ptr(), buf.len() as u32, &mut got, core::ptr::null_mut()) } != 0;
            if !ok || got == 0 || out.len() + got as usize > max {
                break;
            }
            out.extend_from_slice(&buf[..got as usize]);
        }
        // SAFETY: the handle we opened.
        unsafe { close(h) };
        Some(out)
    }

    /// Creates a folder on the host (fine if it is there already). `true` if it exists now.
    pub fn create_host_dir(path: &str) -> bool {
        type CreateDirectoryW = unsafe extern "system" fn(*const u16, *mut c_void) -> i32;
        type GetFileAttributesW = unsafe extern "system" fn(*const u16) -> u32;
        let (Some(c), Some(a)) = (kfn("CreateDirectoryW"), kfn("GetFileAttributesW")) else { return false };
        // SAFETY: the exports have these signatures.
        let (create, attrs): (CreateDirectoryW, GetFileAttributesW) = unsafe { (core::mem::transmute(c), core::mem::transmute(a)) };
        let w = wide(path);
        // SAFETY: a NUL-terminated path.
        unsafe {
            create(w.as_ptr(), core::ptr::null_mut());
            let at = attrs(w.as_ptr());
            at != u32::MAX && at & 0x10 != 0
        }
    }

    /// Writes a file on the host safely: to `<path>.tmp` first, then swapped in.
    pub fn write_host_file_atomic(path: &str, data: &[u8]) -> bool {
        type MoveFileExW = unsafe extern "system" fn(*const u16, *const u16, u32) -> i32;
        let tmp = alloc::format!("{path}.tmp");
        if !write_new_file(&tmp, data) {
            return false;
        }
        let Some(m) = kfn("MoveFileExW") else { return false };
        // SAFETY: the export has this signature; NUL-terminated paths. 1 | 8: replace, write through.
        let mv: MoveFileExW = unsafe { core::mem::transmute(m) };
        unsafe { mv(wide(&tmp).as_ptr(), wide(path).as_ptr(), 1 | 8) != 0 }
    }

    /// Deletes a file on the host. `true` if it was deleted.
    pub fn delete_host_file(path: &str) -> bool {
        type DeleteFileW = unsafe extern "system" fn(*const u16) -> i32;
        let Some(d) = kfn("DeleteFileW") else { return false };
        // SAFETY: the export has this signature; a NUL-terminated path.
        let del: DeleteFileW = unsafe { core::mem::transmute(d) };
        unsafe { del(wide(path).as_ptr()) != 0 }
    }

    /// The entries of a folder on the host (not `.` and `..`), at most `max`.
    pub fn list_host_dir(dir: &str, max: usize) -> Option<Vec<super::DirEntry>> {
        type FindFirstFileW = unsafe extern "system" fn(*const u16, *mut u8) -> Handle;
        type FindNextFileW = unsafe extern "system" fn(Handle, *mut u8) -> i32;
        type FindClose = unsafe extern "system" fn(Handle) -> i32;
        // SAFETY: the exports have these signatures.
        let (first, next, close): (FindFirstFileW, FindNextFileW, FindClose) = unsafe {
            (core::mem::transmute(kfn("FindFirstFileW")?), core::mem::transmute(kfn("FindNextFileW")?), core::mem::transmute(kfn("FindClose")?))
        };
        let pattern = wide(&alloc::format!("{}\\*", dir.trim_end_matches('\\')));
        // WIN32_FIND_DATAW: attributes at 0, size high/low at 28/32, name (260 UTF-16) at 44.
        let mut data = [0u8; 600];
        // SAFETY: a NUL-terminated pattern and a buffer the size of WIN32_FIND_DATAW.
        let h = unsafe { first(pattern.as_ptr(), data.as_mut_ptr()) };
        if h.is_null() || h as usize == usize::MAX {
            return None;
        }
        let mut out = Vec::new();
        loop {
            let rd = |o: usize| u32::from_le_bytes([data[o], data[o + 1], data[o + 2], data[o + 3]]);
            let attributes = rd(0);
            let size = (rd(28) as u64) << 32 | rd(32) as u64;
            let units: Vec<u16> = data[44..44 + 520].chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&u| u != 0).collect();
            let name = String::from_utf16_lossy(&units);
            if name != "." && name != ".." {
                out.push(super::DirEntry { name, size, attributes });
            }
            // SAFETY: the search handle and the same buffer.
            if out.len() >= max || unsafe { next(h, data.as_mut_ptr()) } == 0 {
                break;
            }
        }
        // SAFETY: the handle we opened.
        unsafe { close(h) };
        Some(out)
    }

    /// Moves (renames) a file on the host; fails if `to` exists. `true` if it moved.
    pub fn move_host_file(from: &str, to: &str) -> bool {
        type MoveFileExW = unsafe extern "system" fn(*const u16, *const u16, u32) -> i32;
        let Some(m) = kfn("MoveFileExW") else { return false };
        // SAFETY: the export has this signature; NUL-terminated paths. 8: write through.
        let mv: MoveFileExW = unsafe { core::mem::transmute(m) };
        unsafe { mv(wide(from).as_ptr(), wide(to).as_ptr(), 8) != 0 }
    }

    /// Copies a file on the host; with `replace` false it fails if `to` exists.
    pub fn copy_host_file(from: &str, to: &str, replace: bool) -> bool {
        type CopyFileW = unsafe extern "system" fn(*const u16, *const u16, i32) -> i32;
        let Some(c) = kfn("CopyFileW") else { return false };
        // SAFETY: the export has this signature; NUL-terminated paths.
        let copy: CopyFileW = unsafe { core::mem::transmute(c) };
        unsafe { copy(wide(from).as_ptr(), wide(to).as_ptr(), (!replace) as i32) != 0 }
    }

    /// Sets a file's last-write time to now (later than before), so a folder watcher sees it
    /// changed. `true` if it was set.
    pub fn touch_host_file(path: &str) -> bool {
        const FILE_WRITE_ATTRIBUTES: u32 = 0x100;
        const SHARE_ALL: u32 = 1 | 2 | 4;
        const OPEN_EXISTING: u32 = 3;
        type GetSystemTimeAsFileTime = unsafe extern "system" fn(*mut u64);
        type GetFileTime = unsafe extern "system" fn(Handle, *mut u64, *mut u64, *mut u64) -> i32;
        type SetFileTime = unsafe extern "system" fn(Handle, *const u64, *const u64, *const u64) -> i32;
        let (Some(c0), Some(n0), Some(g0), Some(s0), Some(x0)) =
            (kfn("CreateFileW"), kfn("GetSystemTimeAsFileTime"), kfn("GetFileTime"), kfn("SetFileTime"), kfn("CloseHandle"))
        else {
            return false;
        };
        // SAFETY: the exports have these signatures.
        let (create, now, get, set, close): (CreateFileW, GetSystemTimeAsFileTime, GetFileTime, SetFileTime, unsafe extern "system" fn(Handle) -> i32) = unsafe {
            (core::mem::transmute(c0), core::mem::transmute(n0), core::mem::transmute(g0), core::mem::transmute(s0), core::mem::transmute(x0))
        };
        let w = wide(path);
        // SAFETY: a NUL-terminated path.
        let h = unsafe { create(w.as_ptr(), FILE_WRITE_ATTRIBUTES, SHARE_ALL, core::ptr::null_mut(), OPEN_EXISTING, 0x80, core::ptr::null_mut()) };
        if h.is_null() || h as usize == usize::MAX {
            return false;
        }
        let (mut t, mut c, mut a, mut wt) = (0u64, 0u64, 0u64, 0u64);
        // SAFETY: plain out values and the handle we opened.
        let ok = unsafe {
            now(&mut t);
            get(h, &mut c, &mut a, &mut wt);
            let when = if t > wt { t } else { wt + 10_000_000 };
            set(h, core::ptr::null(), core::ptr::null(), &when) != 0
        };
        // SAFETY: the handle we opened.
        unsafe { close(h) };
        ok
    }

    /// Writes `data` to a handle from [`open_append`]. `false` if the write failed.
    pub fn write_handle(handle: usize, data: &[u8]) -> bool {
        static WRITE: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);
        let mut f = WRITE.load(Ordering::Acquire);
        if f == 0 {
            // SAFETY: modules already loaded in this process.
            let Some(p) = (unsafe { resolve_kernel(find_module("kernelbase.dll"), find_module("kernel32.dll"), "WriteFile") }) else {
                return false;
            };
            f = p as usize;
            WRITE.store(f, Ordering::Release);
        }
        // SAFETY: `WriteFile`'s address; a handle we opened; `data` holds `len` bytes.
        let write: WriteFile = unsafe { core::mem::transmute(f) };
        let mut done = 0u32;
        unsafe { write(handle as Handle, data.as_ptr(), data.len() as u32, &mut done, core::ptr::null_mut()) != 0 }
    }
}

#[cfg(not(all(target_os = "windows", target_arch = "x86_64")))]
mod imp {
    use super::*;

    pub unsafe fn find_module(_name: &str) -> Option<*const u8> {
        None
    }

    pub unsafe fn find_module_prefix(_prefix: &str) -> Option<*const u8> {
        None
    }

    pub unsafe fn module_path(_base: usize) -> Option<String> {
        None
    }

    pub unsafe fn find_export(_module_base: *const u8, _name: &str) -> Option<*const c_void> {
        None
    }

    pub unsafe fn resolve_proc(_module: &str, _name: &str) -> Option<*const c_void> {
        None
    }

    pub fn list_host_dir(_dir: &str, _max: usize) -> Option<alloc::vec::Vec<super::DirEntry>> {
        None
    }

    pub fn move_host_file(_from: &str, _to: &str) -> bool {
        false
    }

    pub fn copy_host_file(_from: &str, _to: &str, _replace: bool) -> bool {
        false
    }

    pub fn touch_host_file(_path: &str) -> bool {
        false
    }

    pub fn env_var(_name: &str) -> Option<String> {
        None
    }

    pub fn async_key_down(_vk: i32) -> bool {
        false
    }

    pub fn focused_window() -> Option<Hwnd> {
        None
    }

    pub unsafe fn get_window_long_ptr(_hwnd: Hwnd, _index: i32) -> isize {
        0
    }

    pub unsafe fn set_window_long_ptr(_hwnd: Hwnd, _index: i32, _new_val: isize) -> isize {
        0
    }

    pub unsafe fn call_window_proc(
        _prev: isize,
        _hwnd: Hwnd,
        _msg: u32,
        _wparam: usize,
        _lparam: isize,
    ) -> isize {
        0
    }

    pub fn current_process_id() -> u32 {
        0
    }

    pub struct HostAppend;
    impl HostAppend {
        pub fn open(_path: &str) -> Result<(Self, u64), super::HostError> {
            Err(super::HostError { operation: "CreateFileW", code: None })
        }
        pub fn write_all(&self, _: &[u8]) -> Result<(), super::HostError> {
            Err(super::HostError { operation: "WriteFile", code: None })
        }
        pub fn flush(&self) -> Result<(), super::HostError> {
            Err(super::HostError { operation: "FlushFileBuffers", code: None })
        }
    }

    pub fn rotate_host_log(_: &str, _: &str) -> Result<(), super::HostError> {
        Err(super::HostError { operation: "MoveFileExW", code: None })
    }

    pub unsafe fn spawn_host_thread(_: unsafe extern "system" fn(*mut c_void) -> u32) -> Result<(), super::HostError> {
        Err(super::HostError { operation: "CreateThread", code: None })
    }

    pub fn open_append(_path: &str) -> Option<usize> {
        None
    }

    pub fn write_handle(_handle: usize, _data: &[u8]) -> bool {
        false
    }

    pub fn write_new_file(_path: &str, _data: &[u8]) -> bool {
        false
    }

    pub fn read_host_file(_path: &str, _max: usize) -> Option<alloc::vec::Vec<u8>> {
        None
    }

    pub fn create_host_dir(_path: &str) -> bool {
        false
    }

    pub fn write_host_file_atomic(_path: &str, _data: &[u8]) -> bool {
        false
    }

    pub fn delete_host_file(_path: &str) -> bool {
        false
    }
}

#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
pub use imp::api;
#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
pub(crate) use imp::modules;
#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
pub(crate) use imp::resolve_direct_proc;
pub use imp::{
    async_key_down, call_window_proc, current_process_id, env_var, find_export, find_module,
    find_module_prefix, focused_window, get_window_long_ptr, open_append, resolve_proc,
    set_window_long_ptr, write_handle, write_new_file, read_host_file, create_host_dir,
    write_host_file_atomic, delete_host_file, module_path, list_host_dir, move_host_file,
    copy_host_file, touch_host_file, HostAppend, rotate_host_log, spawn_host_thread,
};

/// One entry of a folder ([`list_host_dir`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirEntry {
    pub name: String,
    pub size: u64,
    /// `FILE_ATTRIBUTE_*` bits.
    pub attributes: u32,
}

impl DirEntry {
    pub fn is_dir(&self) -> bool {
        self.attributes & 0x10 != 0
    }

    /// A link or junction: never followed.
    pub fn is_link(&self) -> bool {
        self.attributes & 0x400 != 0
    }
}
