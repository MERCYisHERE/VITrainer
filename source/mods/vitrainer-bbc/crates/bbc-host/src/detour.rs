//! Thread-safe x86-64 live inline detour and call-site redirect pool with
//! cross-DLL `0xE9` / `FF 25` chaining.
//!
//! Because `vitrainer-bbc.asi` initializes as a VITrainer plugin while the game
//! process already has live worker threads running, every code patch suspends
//! all other threads in the current process, checks that no thread's `Rip` lies
//! inside the modified instruction window, writes the patch + flushes the
//! instruction cache, and immediately resumes all threads.

use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::Debug::{
    CONTEXT, FlushInstructionCache, GetThreadContext,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
};
use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READ, PAGE_EXECUTE_READWRITE, PAGE_READWRITE,
    VirtualAlloc, VirtualProtect,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentProcessId, GetCurrentThreadId, OpenThread, ResumeThread, Sleep,
    SuspendThread, THREAD_GET_CONTEXT, THREAD_QUERY_LIMITED_INFORMATION, THREAD_SUSPEND_RESUME,
    WaitForSingleObject,
};

const JUMP: [u8; 6] = [0xFF, 0x25, 0, 0, 0, 0];
const JUMP_LEN: usize = JUMP.len() + 8;
const MAX_DISPLACED: usize = 20;
const SLOT: usize = (JUMP_LEN + MAX_DISPLACED + JUMP_LEN).next_multiple_of(16);
const PAGE: usize = 0x1000;
const REACH: usize = 0x6000_0000;
const CONTEXT_CONTROL_AMD64: u32 = 0x0010_0001;

static PAGES: Mutex<Vec<(usize, usize)>> = Mutex::new(Vec::new());
static PATCH_MUTEX: Mutex<()> = Mutex::new(());

/// Nothing here patches code while this is held. Whoever patches stops all other threads for it; two that
/// do so at once stop each other for good, so another mod's hooks are placed under this.
pub fn hold_patches() -> std::sync::MutexGuard<'static, ()> {
    PATCH_MUTEX.lock().unwrap_or_else(|e| e.into_inner())
}

#[repr(align(16))]
struct AlignedContext(CONTEXT);

struct SuspendedThreads {
    handles: Vec<HANDLE>,
}

impl SuspendedThreads {
    unsafe fn suspend_all() -> Option<Self> {
        let pid = unsafe { GetCurrentProcessId() };
        let self_tid = unsafe { GetCurrentThreadId() };
        let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) };
        if snap == INVALID_HANDLE_VALUE || snap.is_null() {
            return None;
        }
        let mut entry: THREADENTRY32 = unsafe { std::mem::zeroed() };
        entry.dwSize = std::mem::size_of::<THREADENTRY32>() as u32;
        let mut handles = Vec::with_capacity(64);
        if unsafe { Thread32First(snap, &mut entry) } != 0 {
            loop {
                if entry.th32OwnerProcessID == pid && entry.th32ThreadID != self_tid {
                    let h = unsafe {
                        OpenThread(
                            THREAD_SUSPEND_RESUME
                                | THREAD_GET_CONTEXT
                                | THREAD_QUERY_LIMITED_INFORMATION
                                | 0x0010_0000, // SYNCHRONIZE
                            0,
                            entry.th32ThreadID,
                        )
                    };
                    if !h.is_null() {
                        if unsafe { SuspendThread(h) } != u32::MAX {
                            handles.push(h);
                        } else {
                            unsafe { CloseHandle(h) };
                        }
                    }
                }
                entry.dwSize = std::mem::size_of::<THREADENTRY32>() as u32;
                if unsafe { Thread32Next(snap, &mut entry) } == 0 {
                    break;
                }
            }
        }
        unsafe { CloseHandle(snap) };
        Some(Self { handles })
    }

    unsafe fn any_rip_inside(&self, lo: usize, hi: usize) -> bool {
        for &h in &self.handles {
            let mut ctx = AlignedContext(unsafe { std::mem::zeroed() });
            ctx.0.ContextFlags = CONTEXT_CONTROL_AMD64;
            if unsafe { GetThreadContext(h, &mut ctx.0) } == 0 {
                // If the thread already exited, skip it.
                if unsafe { WaitForSingleObject(h, 0) } == 0 {
                    continue;
                }
                return true;
            }
            let rip = ctx.0.Rip as usize;
            if rip >= lo && rip < hi {
                return true;
            }
        }
        false
    }
}

impl Drop for SuspendedThreads {
    fn drop(&mut self) {
        for &h in &self.handles {
            unsafe {
                ResumeThread(h);
                CloseHandle(h);
            }
        }
    }
}

/// Runs `write_fn` while all other threads are suspended and none has `Rip` in `[lo, hi)`.
unsafe fn with_threads_quiesced<F, R>(lo: usize, hi: usize, write_fn: F) -> Result<R, String>
where
    F: FnOnce() -> Result<R, String>,
{
    // The game waits at its start: nothing runs its code.
    if crate::start::at_gate() {
        return write_fn();
    }
    for _ in 0..24 {
        let Some(guard) = (unsafe { SuspendedThreads::suspend_all() }) else {
            return Err("CreateToolhelp32Snapshot failed while patching".into());
        };
        if !unsafe { guard.any_rip_inside(lo, hi) } {
            let res = write_fn();
            drop(guard);
            return res;
        }
        drop(guard);
        unsafe { Sleep(1) };
    }
    Err(format!("thread remained inside patch range {lo:#x}..{hi:#x}"))
}

pub(crate) fn alloc_near(target: usize) -> Result<usize, String> {
    const GRANULE: usize = 0x1_0000;
    let above = target.next_multiple_of(GRANULE);
    for k in 0..(1usize << 14) {
        for hint in [
            target.checked_sub(GRANULE + k * GRANULE),
            Some(above + k * GRANULE),
        ] {
            let Some(hint) = hint else { continue };
            let p = unsafe {
                VirtualAlloc(
                    hint as *const c_void,
                    PAGE,
                    MEM_COMMIT | MEM_RESERVE,
                    PAGE_READWRITE,
                )
            };
            if !p.is_null() {
                return Ok(p as usize);
            }
        }
    }
    Err(format!("no free executable page near {target:#x}"))
}

fn alloc_slot(target: usize) -> Result<(usize, usize), String> {
    let mut pages = PAGES.lock().unwrap_or_else(|e| e.into_inner());
    let serves = |&(page, used): &(usize, usize)| page.abs_diff(target) <= REACH && used + SLOT <= PAGE;
    let index = match pages.iter().position(serves) {
        Some(i) => i,
        None => {
            let page = alloc_near(target)?;
            pages.push((page, 0));
            pages.len() - 1
        }
    };
    let (page, used) = pages[index];
    pages[index].1 = used + SLOT;
    Ok((page, page + used))
}

/// Places a 5-byte `E9 rel32` detour at `target`, OR safely chains onto an existing
/// `E9 rel32` or `FF 25 00 00 00 00 <abs64>` detour. Thread-safe on live processes.
pub unsafe fn detour_or_chain(
    target: usize,
    displaced: &[u8],
    rip_relative: &[usize],
    hook: usize,
    original: &AtomicUsize,
) -> Result<&'static str, String> {
    let _lock = PATCH_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
    let len = displaced.len();
    if !(5..=MAX_DISPLACED).contains(&len) {
        return Err(format!("invalid detour length {len}"));
    }
    if let Some(&at) = rip_relative.iter().find(|&&at| at + 4 > len) {
        return Err(format!("rip_relative offset {at} out of bounds"));
    }

    let cur = unsafe { std::slice::from_raw_parts(target as *const u8, len) };

    // Case 1: Already hooked with `E9 rel32`.
    if cur[0] == 0xE9 {
        let old_rel = i32::from_le_bytes([cur[1], cur[2], cur[3], cur[4]]);
        let prev_dest = (target + 5).wrapping_add_signed(old_rel as isize);
        let (page, relay) = alloc_slot(target)?;
        let mut stub = [0u8; JUMP_LEN];
        stub[0..6].copy_from_slice(&JUMP);
        stub[6..14].copy_from_slice(&(hook as u64).to_le_bytes());
        let new_rel = i32::try_from(relay as i64 - (target + 5) as i64)
            .map_err(|_| format!("relay {relay:#x} out of rel32 reach"))?;
        unsafe {
            let mut old = 0u32;
            if VirtualProtect(page as *const _, PAGE, PAGE_EXECUTE_READWRITE, &mut old) == 0 {
                return Err(format!("VirtualProtect(relay {page:#x}) failed"));
            }
            std::ptr::copy_nonoverlapping(stub.as_ptr(), relay as *mut u8, stub.len());
            VirtualProtect(page as *const _, PAGE, PAGE_EXECUTE_READ, &mut old);
            FlushInstructionCache(GetCurrentProcess(), relay as *const _, stub.len());

            original.store(prev_dest, Ordering::Release);

            with_threads_quiesced(target, target + 5, || {
                let mut prev_prot = 0u32;
                if VirtualProtect(target as *const _, 5, PAGE_EXECUTE_READWRITE, &mut prev_prot) == 0 {
                    return Err(format!("VirtualProtect(chain E9 {target:#x}) failed"));
                }
                std::ptr::copy_nonoverlapping(
                    new_rel.to_le_bytes().as_ptr(),
                    (target + 1) as *mut u8,
                    4,
                );
                let mut ign = 0u32;
                VirtualProtect(target as *const _, 5, prev_prot, &mut ign);
                FlushInstructionCache(GetCurrentProcess(), target as *const _, 5);
                Ok(())
            })?;
        }
        return Ok("chained-e9");
    }

    // Case 2: Already hooked with `FF 25 00 00 00 00 <abs64>`.
    if len >= 14 && cur[0..6] == JUMP {
        let prev_dest = u64::from_le_bytes(cur[6..14].try_into().unwrap()) as usize;
        original.store(prev_dest, Ordering::Release);
        unsafe {
            with_threads_quiesced(target, target + 14, || {
                let mut prev_prot = 0u32;
                if VirtualProtect((target + 6) as *const _, 8, PAGE_EXECUTE_READWRITE, &mut prev_prot) == 0 {
                    return Err(format!("VirtualProtect(chain FF25 {target:#x}) failed"));
                }
                std::ptr::copy_nonoverlapping(
                    (hook as u64).to_le_bytes().as_ptr(),
                    (target + 6) as *mut u8,
                    8,
                );
                let mut ign = 0u32;
                VirtualProtect((target + 6) as *const _, 8, prev_prot, &mut ign);
                FlushInstructionCache(GetCurrentProcess(), target as *const _, 14);
                Ok(())
            })?;
        }
        return Ok("chained-ff25");
    }

    // Case 3: Pristine game prologue.
    if cur != displaced {
        return Err(format!(
            "entry bytes differ at {target:#x} (got {:02x?})",
            &cur[..cur.len().min(8)]
        ));
    }

    let (page, relay) = alloc_slot(target)?;
    let copy = relay + JUMP_LEN;

    let mut code = Vec::with_capacity(SLOT);
    code.extend_from_slice(&JUMP);
    code.extend_from_slice(&(hook as u64).to_le_bytes());
    code.extend_from_slice(displaced);
    for &at in rip_relative {
        let field = JUMP_LEN + at;
        let old = i32::from_le_bytes(code[field..field + 4].try_into().unwrap());
        let aimed = (target + at + 4).wrapping_add_signed(old as isize);
        let new = i32::try_from(aimed as i64 - (copy + at + 4) as i64)
            .map_err(|_| format!("RIP target {aimed:#x} out of rel32 reach"))?;
        code[field..field + 4].copy_from_slice(&new.to_le_bytes());
    }
    code.extend_from_slice(&JUMP);
    code.extend_from_slice(&((target + len) as u64).to_le_bytes());
    let jump = i32::try_from(relay as i64 - (target + 5) as i64)
        .map_err(|_| format!("relay {relay:#x} out of rel32 reach"))?;

    unsafe {
        let mut old = 0u32;
        if VirtualProtect(page as *const _, PAGE, PAGE_EXECUTE_READWRITE, &mut old) == 0 {
            return Err(format!("VirtualProtect(relay {page:#x}) failed"));
        }
        std::ptr::copy_nonoverlapping(code.as_ptr(), relay as *mut u8, code.len());
        VirtualProtect(page as *const _, PAGE, PAGE_EXECUTE_READ, &mut old);
        FlushInstructionCache(GetCurrentProcess(), relay as *const _, code.len());

        original.store(copy, Ordering::Release);

        let mut patch = vec![0xCCu8; len];
        patch[0] = 0xE9;
        patch[1..5].copy_from_slice(&jump.to_le_bytes());

        with_threads_quiesced(target, target + len, || {
            let mut prev_prot = 0u32;
            if VirtualProtect(target as *const _, len, PAGE_EXECUTE_READWRITE, &mut prev_prot) == 0 {
                return Err(format!("VirtualProtect(target {target:#x}) failed"));
            }
            std::ptr::copy_nonoverlapping(patch.as_ptr(), target as *mut u8, len);
            let mut ign = 0u32;
            VirtualProtect(target as *const _, len, prev_prot, &mut ign);
            FlushInstructionCache(GetCurrentProcess(), target as *const _, len);
            Ok(())
        })?;
    }
    Ok("fresh")
}

/// Redirects a single 5-byte `E8 rel32` call site at `target` to `hook` via a near relay.
pub unsafe fn call_site(target: usize, old_bytes: &[u8; 5], hook: usize) -> Result<(), String> {
    let _lock = PATCH_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
    let cur = unsafe { std::slice::from_raw_parts(target as *const u8, 5) };
    if cur != old_bytes {
        return Err(format!(
            "call_site bytes differ at {target:#x} (got {:02x?})",
            cur
        ));
    }
    let (page, relay) = alloc_slot(target)?;
    let mut stub = [0u8; JUMP_LEN];
    stub[0..6].copy_from_slice(&JUMP);
    stub[6..14].copy_from_slice(&(hook as u64).to_le_bytes());
    let rel = i32::try_from(relay as i64 - (target + 5) as i64)
        .map_err(|_| format!("call_site relay {relay:#x} out of rel32 reach"))?;

    unsafe {
        let mut old = 0u32;
        if VirtualProtect(page as *const _, PAGE, PAGE_EXECUTE_READWRITE, &mut old) == 0 {
            return Err(format!("VirtualProtect(call_site relay {page:#x}) failed"));
        }
        std::ptr::copy_nonoverlapping(stub.as_ptr(), relay as *mut u8, stub.len());
        VirtualProtect(page as *const _, PAGE, PAGE_EXECUTE_READ, &mut old);
        FlushInstructionCache(GetCurrentProcess(), relay as *const _, stub.len());

        let mut patch = [0u8; 5];
        patch[0] = 0xE8;
        patch[1..5].copy_from_slice(&rel.to_le_bytes());

        with_threads_quiesced(target, target + 5, || {
            let mut prev_prot = 0u32;
            if VirtualProtect(target as *const _, 5, PAGE_EXECUTE_READWRITE, &mut prev_prot) == 0 {
                return Err(format!("VirtualProtect(call_site {target:#x}) failed"));
            }
            std::ptr::copy_nonoverlapping(patch.as_ptr(), target as *mut u8, 5);
            let mut ign = 0u32;
            VirtualProtect(target as *const _, 5, prev_prot, &mut ign);
            FlushInstructionCache(GetCurrentProcess(), target as *const _, 5);
            Ok(())
        })?;
    }
    Ok(())
}
