//! Finds out where the game's time goes, while a diagnostics capture is on.
//!
//! For ten seconds, a hundred times a second, every busy thread of the game is stopped for a few
//! microseconds and the code addresses on its stack are noted: whatever holds a frame up is there
//! most of the time. The addresses are written as module + offset to `VITrainer-Profile.dat`, which
//! is worked out elsewhere. Nothing here runs unless a capture was started.
//!
//! The file: `VITPROF1`, then records of a tag byte, a `u32` length and that many bytes.
//! `M`: a module (`u64` base, `u32` size, name). `T`: a thread (`u32` id, `u32` processor use in
//! thousandths, `u64` start address, `u32` flags: 1 runs the game's camera, 2 the trainer's update).
//! `S`: a sample (`u32` ms, `u32` thread id, then `u64` addresses, the one being run first).

use alloc::vec::Vec;
use core::sync::atomic::{AtomicU32, Ordering};

/// The threads that ran the game's camera and the trainer's update last.
pub static CAMERA_THREAD: AtomicU32 = AtomicU32::new(0);
pub static UPDATE_THREAD: AtomicU32 = AtomicU32::new(0);

#[cfg(not(all(target_os = "windows", target_arch = "x86_64")))]
pub fn run(_: u32) -> Vec<u8> {
    Vec::new()
}

#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
pub use imp::run;

#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
mod imp {
    use super::*;
    use crate::win32;
    use core::ffi::c_void;

    /// Threads sampled at once, stack bytes looked at, and addresses kept per sample.
    const THREADS: usize = 20;
    const STACK: usize = 32 * 1024;
    const KEPT: usize = 64;
    const MAX_FILE: usize = 24 << 20;

    #[repr(C, align(16))]
    struct Context([u8; 1232]);
    const FLAGS_AT: usize = 0x30;
    const RSP_AT: usize = 0x98;
    const RIP_AT: usize = 0xf8;
    const CONTROL_AND_INTEGER: u32 = 0x10_0003;

    struct Calls {
        snapshot: unsafe extern "system" fn(u32, u32) -> usize,
        first: unsafe extern "system" fn(usize, *mut [u32; 7]) -> i32,
        next: unsafe extern "system" fn(usize, *mut [u32; 7]) -> i32,
        open: unsafe extern "system" fn(u32, i32, u32) -> usize,
        close: unsafe extern "system" fn(usize) -> i32,
        suspend: unsafe extern "system" fn(usize) -> u32,
        resume: unsafe extern "system" fn(usize) -> u32,
        context: unsafe extern "system" fn(usize, *mut Context) -> i32,
        times: unsafe extern "system" fn(usize, *mut u64, *mut u64, *mut u64, *mut u64) -> i32,
        read: unsafe extern "system" fn(usize, usize, *mut u8, usize, *mut usize) -> i32,
        process: unsafe extern "system" fn() -> u32,
        me: unsafe extern "system" fn() -> u32,
        sleep: unsafe extern "system" fn(u32),
        clock: unsafe extern "system" fn() -> u64,
        query: Option<unsafe extern "system" fn(usize, u32, *mut u64, u32, *mut u32) -> i32>,
    }

    impl Calls {
        unsafe fn get() -> Option<Calls> {
            unsafe fn f<T: Copy>(name: &str) -> Option<T> {
                let p: *const c_void = win32::resolve_proc("kernel32.dll", name).or_else(|| win32::resolve_proc("kernelbase.dll", name))?;
                Some(core::mem::transmute_copy(&p))
            }
            Some(Calls {
                snapshot: f("CreateToolhelp32Snapshot")?,
                first: f("Thread32First")?,
                next: f("Thread32Next")?,
                open: f("OpenThread")?,
                close: f("CloseHandle")?,
                suspend: f("SuspendThread")?,
                resume: f("ResumeThread")?,
                context: f("GetThreadContext")?,
                times: f("GetThreadTimes")?,
                read: f("ReadProcessMemory")?,
                process: f("GetCurrentProcessId")?,
                me: f("GetCurrentThreadId")?,
                sleep: f("Sleep")?,
                clock: f("GetTickCount64")?,
                query: win32::resolve_proc("ntdll.dll", "NtQueryInformationThread").map(|p| core::mem::transmute(p)),
            })
        }
    }

    const ME: usize = usize::MAX;

    struct Thread {
        id: u32,
        handle: usize,
        used: u64,
        load: u64,
    }

    fn record(out: &mut Vec<u8>, tag: u8, parts: &[&[u8]]) {
        out.push(tag);
        out.extend((parts.iter().map(|p| p.len()).sum::<usize>() as u32).to_le_bytes());
        for p in parts {
            out.extend_from_slice(p);
        }
    }

    unsafe fn used(c: &Calls, handle: usize) -> u64 {
        let (mut a, mut b, mut inside, mut outside) = (0, 0, 0, 0);
        (c.times)(handle, &mut a, &mut b, &mut inside, &mut outside);
        inside + outside
    }

    /// Whether the code before `at` is a call, so `at` is where one returns to.
    unsafe fn after_call(c: &Calls, at: usize) -> bool {
        let mut b = [0u8; 8];
        let mut done = 0;
        if (c.read)(ME, at - 8, b.as_mut_ptr(), 8, &mut done) == 0 {
            return false;
        }
        b[3] == 0xe8 || (1..=6).any(|k| b[k] == 0xff && b[k + 1] >> 3 & 7 == 2)
    }

    /// Samples for `ms` milliseconds and returns the file's contents.
    pub fn run(ms: u32) -> Vec<u8> {
        // SAFETY: documented system calls with their documented arguments. Between stopping a thread
        // and letting it go on nothing is allocated and no lock is taken (the stopped thread may
        // hold any of them): only system calls into buffers made before.
        unsafe { sample(ms) }.unwrap_or_default()
    }

    unsafe fn sample(ms: u32) -> Option<Vec<u8>> {
        let c = Calls::get()?;
        let mut out: Vec<u8> = Vec::from(&b"VITPROF1"[..]);
        let modules = win32::modules();
        for (base, size, name) in &modules {
            record(&mut out, b'M', &[&(*base as u64).to_le_bytes(), &(*size as u32).to_le_bytes(), name.as_bytes()]);
        }
        let inside = |v: usize| modules.iter().any(|(base, size, _)| v > base + 0x1000 && v < base + size);

        let (process, me) = ((c.process)(), (c.me)());
        let mut threads: Vec<Thread> = Vec::new();
        let list = (c.snapshot)(4, 0);
        if list == usize::MAX {
            return None;
        }
        // THREADENTRY32: size, use count, thread id, owner process id, ...
        let mut entry = [0u32; 7];
        entry[0] = 28;
        let mut more = (c.first)(list, &mut entry) != 0;
        while more {
            if entry[3] == process && entry[2] != me {
                const SUSPEND_CONTEXT_QUERY: u32 = 0x2 | 0x8 | 0x40;
                let handle = (c.open)(SUSPEND_CONTEXT_QUERY, 0, entry[2]);
                if handle != 0 {
                    threads.push(Thread { id: entry[2], handle, used: used(&c, handle), load: 0 });
                }
            }
            entry[0] = 28;
            more = (c.next)(list, &mut entry) != 0;
        }
        (c.close)(list);

        // One second to see which threads work, then those (and the two we know) are followed.
        let from = (c.clock)();
        (c.sleep)(1000);
        let wall = (c.clock)().saturating_sub(from).max(1);
        for t in &mut threads {
            t.load = used(&c, t.handle).saturating_sub(t.used) / 10 / wall;
        }
        let special = |id: u32| {
            u32::from(id == CAMERA_THREAD.load(Ordering::Relaxed)) | u32::from(id == UPDATE_THREAD.load(Ordering::Relaxed)) << 1
        };
        threads.sort_by_key(|t| (special(t.id) == 0, core::cmp::Reverse(t.load)));
        for (i, t) in threads.iter().enumerate() {
            if i < 64 {
                let mut start = 0u64;
                if let Some(query) = c.query {
                    query(t.handle, 9, &mut start, 8, core::ptr::null_mut());
                }
                record(&mut out, b'T', &[&t.id.to_le_bytes(), &(t.load as u32).to_le_bytes(), &start.to_le_bytes(), &special(t.id).to_le_bytes()]);
            }
        }

        let mut context = alloc::boxed::Box::new(Context([0; 1232]));
        let mut stack: Vec<u8> = alloc::vec![0; STACK];
        out.reserve(4 << 20);
        let began = (c.clock)();
        loop {
            let at = (c.clock)().saturating_sub(began);
            if at >= u64::from(ms) || out.len() > MAX_FILE {
                break;
            }
            for t in threads.iter().take(THREADS) {
                context.0[FLAGS_AT..FLAGS_AT + 4].copy_from_slice(&CONTROL_AND_INTEGER.to_le_bytes());
                if (c.suspend)(t.handle) == u32::MAX {
                    continue;
                }
                let got = (c.context)(t.handle, &mut *context) != 0;
                let word = |o: usize| usize::from_le_bytes(context.0[o..o + 8].try_into().unwrap_or([0; 8]));
                let (rip, rsp) = (word(RIP_AT), word(RSP_AT));
                let mut held = 0usize;
                if got {
                    // The stack may end sooner than STACK: page by page.
                    while held < STACK {
                        let n = (4096 - ((rsp + held) & 4095)).min(STACK - held);
                        let mut done = 0;
                        if (c.read)(ME, rsp + held, stack.as_mut_ptr().add(held), n, &mut done) == 0 {
                            break;
                        }
                        held += n;
                    }
                }
                (c.resume)(t.handle);
                if !got {
                    continue;
                }
                let mut found: [u64; KEPT] = [0; KEPT];
                found[0] = rip as u64;
                let mut n = 1;
                for w in stack[..held & !7].chunks_exact(8) {
                    let v = usize::from_le_bytes(w.try_into().unwrap_or([0; 8]));
                    if n < KEPT && inside(v) && after_call(&c, v) {
                        found[n] = v as u64;
                        n += 1;
                    }
                }
                let bytes: Vec<u8> = found[..n].iter().flat_map(|v| v.to_le_bytes()).collect();
                record(&mut out, b'S', &[&(at as u32).to_le_bytes(), &t.id.to_le_bytes(), &bytes]);
            }
            (c.sleep)(10);
        }
        for t in &threads {
            (c.close)(t.handle);
        }
        Some(out)
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::sync::atomic::{AtomicBool, AtomicU64};

        static STOP: AtomicBool = AtomicBool::new(false);
        static SUM: AtomicU64 = AtomicU64::new(0);

        #[inline(never)]
        fn busy_work() {
            while !STOP.load(Ordering::Relaxed) {
                for i in 0..1000u64 {
                    SUM.fetch_add(i, Ordering::Relaxed);
                }
            }
        }

        #[test]
        fn a_busy_thread_is_found_where_it_works() {
            let worker = std::thread::spawn(busy_work);
            let out = run(300);
            STOP.store(true, Ordering::Relaxed);
            worker.join().unwrap();
            assert_eq!(&out[..8], b"VITPROF1");
            let (mut at, mut samples, mut hits, mut modules) = (8, 0, 0, 0);
            let code = busy_work as *const () as usize as u64;
            while at < out.len() {
                let len = u32::from_le_bytes(out[at + 1..at + 5].try_into().unwrap()) as usize;
                let body = &out[at + 5..at + 5 + len];
                match out[at] {
                    b'M' => modules += 1,
                    b'S' => {
                        samples += 1;
                        let near = body[8..].chunks_exact(8).any(|c| {
                            let v = u64::from_le_bytes(c.try_into().unwrap());
                            v >= code && v < code + 0x400
                        });
                        hits += usize::from(near);
                    }
                    _ => {}
                }
                at += 5 + len;
            }
            assert_eq!(at, out.len());
            assert!(modules > 2 && samples > 10 && hits >= 5, "{modules} modules, {samples} samples, {hits} hits");
        }
    }
}
