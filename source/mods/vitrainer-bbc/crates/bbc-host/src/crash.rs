//! What led to a crash, for `logs\vitrainer-crash.log`: the registers and the calls on the crashed
//! thread's stack, each with the module and offset (or the hook memory) it is in. The runners' own logs
//! give the address of a crash only, which says nothing when the game jumped to a place with no code.
//!
//! Nothing is changed: the crash goes on to the runner's and the system's own handling. Runs in a broken
//! process, so it takes no locks and allocates nothing.

use std::fmt::Write;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

use windows_sys::Win32::Foundation::{EXCEPTION_ACCESS_VIOLATION, HANDLE, INVALID_HANDLE_VALUE, CloseHandle, SYSTEMTIME};
use windows_sys::Win32::Storage::FileSystem::{CreateFileW, FILE_APPEND_DATA, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, OPEN_ALWAYS, WriteFile};
use windows_sys::Win32::System::Diagnostics::Debug::{
    AddVectoredExceptionHandler, CONTEXT, EXCEPTION_POINTERS, ReadProcessMemory, SetUnhandledExceptionFilter,
};
use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_IMAGE, MEMORY_BASIC_INFORMATION, VirtualQuery};
use windows_sys::Win32::System::ProcessStatus::K32GetMappedFileNameW;
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetCurrentThreadId};

/// Where the game is, for `game+offset`.
static GAME: AtomicUsize = AtomicUsize::new(0);
static GAME_SIZE: AtomicUsize = AtomicUsize::new(0);
static FILE: OnceLock<Vec<u16>> = OnceLock::new();
static BEFORE: AtomicUsize = AtomicUsize::new(0);
static WRITTEN: AtomicU32 = AtomicU32::new(0);
/// A process crashes once; a few more for faults something recovers from.
const MOST: u32 = 4;
/// How much of the stack is looked through, and how many calls are listed.
const STACK_WORDS: usize = 1024;
const MOST_CALLS: usize = 60;

/// A line buffer that goes to the file when full.
struct Out {
    file: HANDLE,
    buffer: [u8; 1024],
    used: usize,
}

impl Out {
    fn open() -> Option<Self> {
        let path = FILE.get()?;
        // SAFETY: a terminated path; the handle is closed on drop.
        let file = unsafe {
            CreateFileW(path.as_ptr(), FILE_APPEND_DATA, FILE_SHARE_READ, std::ptr::null(), OPEN_ALWAYS, FILE_ATTRIBUTE_NORMAL, std::ptr::null_mut())
        };
        (file != INVALID_HANDLE_VALUE).then_some(Out { file, buffer: [0; 1024], used: 0 })
    }

    fn flush(&mut self) {
        let mut done = 0;
        // SAFETY: our own buffer and handle.
        unsafe { WriteFile(self.file, self.buffer.as_ptr(), self.used as u32, &mut done, std::ptr::null_mut()) };
        self.used = 0;
    }
}

impl Write for Out {
    fn write_str(&mut self, text: &str) -> std::fmt::Result {
        for &byte in text.as_bytes() {
            if self.used == self.buffer.len() {
                self.flush();
            }
            self.buffer[self.used] = byte;
            self.used += 1;
        }
        Ok(())
    }
}

impl Drop for Out {
    fn drop(&mut self) {
        self.flush();
        // SAFETY: our own handle.
        unsafe { CloseHandle(self.file) };
    }
}

pub(crate) fn read<T: Copy + Default>(at: usize) -> Option<T> {
    let mut value = T::default();
    let mut got = 0usize;
    // SAFETY: the kernel checks the source range and fails instead of faulting.
    let ok = unsafe { ReadProcessMemory(GetCurrentProcess(), at as _, (&mut value as *mut T).cast(), size_of::<T>(), &mut got) };
    (ok != 0 && got == size_of::<T>()).then_some(value)
}

fn region(at: usize) -> Option<MEMORY_BASIC_INFORMATION> {
    let mut info = MEMORY_BASIC_INFORMATION::default();
    // SAFETY: a query of this process's own map.
    let ok = unsafe { VirtualQuery(at as _, &mut info, size_of::<MEMORY_BASIC_INFORMATION>()) };
    (ok != 0 && info.State == MEM_COMMIT).then_some(info)
}

fn runs(info: &MEMORY_BASIC_INFORMATION) -> bool {
    info.Protect & 0xF0 != 0
}

/// Whether there is code at `at`.
pub(crate) fn is_code(at: usize) -> bool {
    region(at).is_some_and(|info| runs(&info))
}

/// Whether the code before `at` is a call, as before every return address.
fn after_call(at: usize) -> bool {
    let Some(b) = at.checked_sub(7).and_then(read::<[u8; 7]>) else { return false };
    // call rel32; call r/m64 with its possible lengths (2, 3, 4, 6 and 7 bytes)
    let indirect = |i: usize| b[i] == 0xFF && b[i + 1] & 0x38 == 0x10;
    b[2] == 0xE8 || indirect(5) || indirect(4) || indirect(3) || indirect(1) || indirect(0)
}

/// `game+offset`, `file.dll+offset` or `hook memory address`.
fn place(out: &mut Out, at: usize) {
    let (game, size) = (GAME.load(Ordering::Relaxed), GAME_SIZE.load(Ordering::Relaxed));
    if (game..game + size).contains(&at) {
        let _ = write!(out, "game+{:#x}", at - game);
        return;
    }
    let Some(info) = region(at) else {
        let _ = write!(out, "{at:#x} (nothing there)");
        return;
    };
    if info.Type != MEM_IMAGE {
        let near = if (at as i64 - game as i64).unsigned_abs() < 1 << 31 { ", near the game" } else { "" };
        let _ = write!(out, "{at:#x} ({} memory of a hook{near})", if runs(&info) { "code" } else { "data" });
        return;
    }
    let mut name = [0u16; 260];
    // SAFETY: our own buffer; the kernel looks the mapping up.
    let length = unsafe { K32GetMappedFileNameW(GetCurrentProcess(), at as _, name.as_mut_ptr(), name.len() as u32) } as usize;
    let name = &name[..length.min(name.len())];
    let start = name.iter().rposition(|&c| c == u16::from(b'\\')).map_or(0, |i| i + 1);
    for c in char::decode_utf16(name[start..].iter().copied()) {
        let _ = out.write_char(c.unwrap_or('?'));
    }
    let _ = write!(out, "+{:#x}", at - info.AllocationBase as usize);
}

fn record(code: u32, address: usize, access: Option<(usize, usize)>, c: &CONTEXT, early: bool) {
    static LAST: AtomicUsize = AtomicUsize::new(0);
    if LAST.swap(address, Ordering::AcqRel) == address {
        return; // the same one again, on its way through the handlers
    }
    if WRITTEN.fetch_add(1, Ordering::AcqRel) >= MOST {
        return;
    }
    let Some(mut out) = Out::open() else { return };
    let mut now = SYSTEMTIME::default();
    // SAFETY: a structure of our own.
    unsafe { GetLocalTime(&mut now) };
    let _ = write!(
        out,
        "\r\n=== {:04}-{:02}-{:02} {:02}:{:02}:{:02}  {}  exception {code:#010x} at ",
        now.wYear, now.wMonth, now.wDay, now.wHour, now.wMinute, now.wSecond,
        if crate::start::native_base().is_some() { "native renderer" } else { "classic renderer" },
    );
    place(&mut out, address);
    if let Some((kind, target)) = access {
        let _ = write!(out, " ({} {target:#x})", match kind { 0 => "read", 1 => "write", _ => "run" });
    }
    // SAFETY: no arguments.
    let _ = write!(out, "\r\nthread {}{}\r\n", unsafe { GetCurrentThreadId() }, if early { "; seen before anyone could handle it" } else { "" });
    for (i, (name, value)) in [
        ("rax", c.Rax), ("rbx", c.Rbx), ("rcx", c.Rcx), ("rdx", c.Rdx), ("rsi", c.Rsi), ("rdi", c.Rdi), ("rbp", c.Rbp), ("rsp", c.Rsp),
        ("r8", c.R8), ("r9", c.R9), ("r10", c.R10), ("r11", c.R11), ("r12", c.R12), ("r13", c.R13), ("r14", c.R14), ("r15", c.R15),
    ].into_iter().enumerate() {
        let _ = write!(out, "{name} {value:#x}{}", if i % 8 == 7 { "\r\n" } else { "  " });
    }
    let _ = write!(out, "calls on the stack, the last one first:\r\n");
    let mut listed = 0;
    for i in 0..STACK_WORDS {
        let at = c.Rsp as usize + i * 8;
        let Some(value) = read::<usize>(at) else { break };
        if value < 0x1_0000 || !region(value).is_some_and(|info| runs(&info)) {
            continue;
        }
        // The word at the top is where a call to nowhere came from, whatever is before it.
        if i != 0 && !after_call(value) {
            continue;
        }
        let _ = write!(out, "  +{:#05x}  ", i * 8);
        place(&mut out, value);
        let _ = write!(out, "\r\n");
        listed += 1;
        if listed == MOST_CALLS {
            break;
        }
    }
}

fn look(info: *mut EXCEPTION_POINTERS, only_run: bool) {
    // SAFETY: the system passes the exception being dispatched.
    let Some((what, context)) = (unsafe {
        info.as_ref().and_then(|info| Some((info.ExceptionRecord.as_ref()?, info.ContextRecord.as_ref()?)))
    }) else {
        return;
    };
    let access = (what.ExceptionCode == EXCEPTION_ACCESS_VIOLATION && what.NumberParameters >= 2)
        .then(|| (what.ExceptionInformation[0], what.ExceptionInformation[1]));
    if only_run && !access.is_some_and(|(kind, _)| kind == 8) {
        return;
    }
    record(what.ExceptionCode as u32, what.ExceptionAddress as usize, access, context, only_run);
}

/// Every exception, first: only a jump to where there is no code counts (nobody tries that on purpose;
/// reads that fail are tried and caught all the time).
unsafe extern "system" fn first_look(info: *mut EXCEPTION_POINTERS) -> i32 {
    // SAFETY: the exception being dispatched, whose context the system takes back.
    unsafe {
        if let Some(p) = info.as_ref()
            && p.ExceptionRecord.as_ref().is_some_and(|r| r.ExceptionCode == EXCEPTION_ACCESS_VIOLATION && r.NumberParameters >= 1 && r.ExceptionInformation[0] == 8)
            && p.ContextRecord.as_mut().is_some_and(crate::mend::caught)
        {
            return -1; // EXCEPTION_CONTINUE_EXECUTION
        }
    }
    look(info, true);
    0
}

/// An exception nobody handled.
unsafe extern "system" fn last_look(info: *const EXCEPTION_POINTERS) -> i32 {
    look(info.cast_mut(), false);
    type Filter = unsafe extern "system" fn(*const EXCEPTION_POINTERS) -> i32;
    match BEFORE.load(Ordering::Acquire) {
        0 => 0,
        // SAFETY: the filter that was in place before ours.
        filter => unsafe { std::mem::transmute::<usize, Filter>(filter)(info) },
    }
}

/// Starts recording crashes to `folder\vitrainer-crash.log`.
pub fn install(folder: &std::path::Path, game: usize) {
    use std::os::windows::ffi::OsStrExt;
    let path: Vec<u16> = folder.join("vitrainer-crash.log").as_os_str().encode_wide().chain(Some(0)).collect();
    if FILE.set(path).is_err() {
        return;
    }
    // SAFETY: the mapped title's own headers.
    let size = unsafe {
        let pe = ((game + 0x3C) as *const u32).read_unaligned() as usize;
        ((game + pe + 0x50) as *const u32).read_unaligned() as usize
    };
    GAME_SIZE.store(size, Ordering::Relaxed);
    GAME.store(game, Ordering::Release);
    crate::mend::install(game);
    // SAFETY: handlers that only read.
    unsafe {
        AddVectoredExceptionHandler(1, Some(first_look));
        let before = SetUnhandledExceptionFilter(Some(last_look));
        BEFORE.store(before.map_or(0, |f| f as usize), Ordering::Release);
    }
}

#[cfg(test)]
pub(crate) fn handle_for_test() {
    // SAFETY: a handler that lives as long as the process.
    unsafe { AddVectoredExceptionHandler(1, Some(first_look)) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_return_address_follows_a_call() {
        // nop nop call rel32 | nop; nop*5 call rax |
        let code: &[u8] = &[0x90, 0x90, 0xE8, 1, 2, 3, 4, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90, 0xFF, 0xD0, 0x90];
        let at = code.as_ptr() as usize;
        assert!(after_call(at + 7) && after_call(at + 15));
        assert!(!after_call(at + 13));
        assert!(!after_call(3));
    }
}
