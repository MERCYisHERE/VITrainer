//! Direct bridge to VITrainer's embedded `bbc-host` plus safe title-memory and clock helpers
//! for `chainsaw`.

#![allow(dead_code)]

use std::ffi::c_void;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::time::Instant;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> isize;
    fn ReadProcessMemory(
        process: isize,
        address: *const u8,
        buffer: *mut u8,
        size: usize,
        read: *mut usize,
    ) -> i32;
}

pub type CValuesPush = bbc_mods::switches::CValuesPush;
pub type CValuesFn = bbc_mods::switches::CValuesFn;

static TITLE_TLS_INDEX: AtomicU32 = AtomicU32::new(u32::MAX);
static START_TIME: OnceLock<Instant> = OnceLock::new();

pub fn init(tls_index: u32) -> bool {
    TITLE_TLS_INDEX.store(tls_index, Ordering::Release);
    let _ = START_TIME.get_or_init(Instant::now);
    true
}

pub fn now_ms() -> u64 {
    START_TIME.get_or_init(Instant::now).elapsed().as_millis() as u64
}

pub fn title_tls_index() -> u32 {
    bbc_mods::host::title_tls_index().unwrap_or_else(|| TITLE_TLS_INDEX.load(Ordering::Acquire))
}

pub fn detour(
    target: usize,
    entry: &[u8],
    rip_rel: &[usize],
    hook: usize,
    original: &AtomicUsize,
) -> Result<(), String> {
    unsafe { bbc_mods::detour::detour_or_chain(target, entry, rip_rel, hook, original).map(|_| ()) }
}

pub fn install_or_chain(
    target: usize,
    entry: &[u8],
    hook: usize,
    original: &AtomicUsize,
) -> Result<bool, String> {
    let mode = unsafe { bbc_mods::detour::detour_or_chain(target, entry, &[], hook, original)? };
    Ok(mode != "fresh")
}

pub fn set_dynamic_label(hash: u32, text: Option<&str>) {
    bbc_mods::pause_entries::set_dynamic_label(hash, text);
}

pub fn register_switch(
    group: &'static str,
    key: &'static str,
    label: &'static str,
    help: &'static str,
    get: extern "C" fn() -> bool,
    set: extern "C" fn(bool),
) {
    bbc_mods::switches::register_c_switch(group, key, label, help, get, set);
}

pub fn register_choice(
    group: &'static str,
    key: &'static str,
    label: &'static str,
    help: &'static str,
    values: CValuesFn,
    get: extern "C" fn() -> usize,
    set: extern "C" fn(usize),
) {
    bbc_mods::switches::register_c_choice(group, key, label, help, values, get, set);
}

pub fn log_host(msg: &str) {
    tracing::info!("{msg}");
}

#[inline]
pub fn is_valid_ptr(addr: usize) -> bool {
    addr >= 0x1_0000 && addr < 0x0000_7FFF_FFFF_0000
}

pub fn safe_read_bytes(addr: usize, buf: &mut [u8]) -> bool {
    if !is_valid_ptr(addr) || buf.is_empty() {
        return false;
    }
    let mut got = 0usize;
    let ok = unsafe {
        ReadProcessMemory(
            GetCurrentProcess(),
            addr as *const u8,
            buf.as_mut_ptr(),
            buf.len(),
            &mut got,
        )
    };
    ok != 0 && got == buf.len()
}

pub fn safe_read<T: Copy + Default>(addr: usize) -> Option<T> {
    let mut val = T::default();
    let slice = unsafe {
        std::slice::from_raw_parts_mut(&mut val as *mut T as *mut u8, std::mem::size_of::<T>())
    };
    safe_read_bytes(addr, slice).then_some(val)
}

#[inline]
pub fn is_valid_c_ptr(p: *const c_void) -> bool {
    is_valid_ptr(p as usize)
}
