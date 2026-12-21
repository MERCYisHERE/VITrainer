use alloc::{collections::VecDeque, format, string::String};
use core::fmt::Arguments;
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicU8, Ordering::*};

use crate::sys::{self, Mutex};
use crate::win32::{self, HostAppend, HostError};

static LEVEL: AtomicU8 = AtomicU8::new(0);
static CAPTURE: AtomicU8 = AtomicU8::new(Capture::Off as u8);
static WORKER: AtomicBool = AtomicBool::new(false);
static STOP: AtomicBool = AtomicBool::new(false);
static FAILED: AtomicBool = AtomicBool::new(false);
static NEXT_ID: AtomicU64 = AtomicU64::new(1);
static ACTION: AtomicU64 = AtomicU64::new(0);
static OWNER: AtomicU32 = AtomicU32::new(0);
static LAST_FRAME: AtomicU64 = AtomicU64::new(0);
static FRAME_AVERAGE: AtomicU64 = AtomicU64::new(0);
static NEXT_FRAME_LOG: AtomicU64 = AtomicU64::new(0);
static NATIVE_WINDOW: AtomicU64 = AtomicU64::new(0);
static DROPPED: AtomicU32 = AtomicU32::new(0);
struct Line {
    text: String,
    capture: Option<Capture>,
}

static LINES: Mutex<VecDeque<Line>> = Mutex::new(VecDeque::new());
static OUTPUT: Mutex<Option<LogFile>> = Mutex::new(None);
static LOG_PATH: Mutex<String> = Mutex::new(String::new());

const MAX_LINES: usize = 1024;
const MAX_BYTES: usize = 2 * 1024 * 1024;

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Capture {
    Off,
    Starting,
    Active,
    Stopping,
}

/// Shares the destination chosen for the regular VITrainer log.
pub fn set_log_destination(main_log: &str) {
    let folder = main_log.rfind(['\\', '/']).map_or("", |i| &main_log[..=i]);
    *LOG_PATH.lock() = format!("{folder}VITrainer-Diagnostics.log");
}

pub fn log_path() -> String {
    LOG_PATH.lock().clone()
}

fn level_name(level: u8) -> &'static str {
    match level {
        3 => "Trace",
        2 => "Debug",
        _ => "Basic",
    }
}

pub fn configure(level: u8, path: &str) -> bool {
    let level = level.clamp(1, 3);
    let previous = LEVEL.swap(level, Relaxed);
    if WORKER.compare_exchange(false, true, AcqRel, Relaxed).is_err() {
        if previous != level {
            record(1, format_args!("log level {}", level_name(level)));
        }
        return !FAILED.load(Relaxed);
    }

    STOP.store(false, Release);
    FAILED.store(false, Relaxed);
    let result = (|| {
        let mut log = LogFile::open(path)?;
        log.write(format!("\n=== VITrainer diagnostics session; level {}; pid {} ===\n",
            level_name(level), win32::current_process_id()).as_bytes(), false)?;
        *OUTPUT.lock() = Some(log);
        // SAFETY: the worker owns its file and unload waits for it to exit.
        unsafe { win32::spawn_host_thread(write_log) }
    })();

    if let Err(error) = result {
        OUTPUT.lock().take();
        fail(path, error);
        WORKER.store(false, Release);
        return false;
    }
    crate::log!("diagnostics: writing to {path} (level {})", level_name(level));
    true
}

pub fn set_capture(on: bool) -> bool {
    if !WORKER.load(Acquire) || FAILED.load(Relaxed) { return false; }
    let (before, pending, acknowledged, message) = if on {
        (Capture::Off, Capture::Starting, Capture::Active, "started")
    } else {
        (Capture::Active, Capture::Stopping, Capture::Off, "stopped")
    };
    if CAPTURE.compare_exchange(before as u8, pending as u8, AcqRel, Relaxed).is_err() {
        return false;
    }
    let level = level_name(LEVEL.load(Relaxed));
    enqueue(1, format_args!("capture {message}; level {level}"),
        Some(acknowledged));
    true
}

pub fn capture_state() -> Capture {
    match CAPTURE.load(Acquire) {
        1 => Capture::Starting,
        2 => Capture::Active,
        3 => Capture::Stopping,
        _ => Capture::Off,
    }
}

pub fn write_failed() -> bool { FAILED.load(Relaxed) }

fn allows(configured: u8, level: u8) -> bool {
    configured != 0 && configured >= level
}

pub fn enabled(level: u8) -> bool {
    !FAILED.load(Relaxed) && allows(LEVEL.load(Relaxed), level)
}

pub fn record(level: u8, detail: Arguments<'_>) {
    if enabled(level) { enqueue(level, detail, None); }
}

fn enqueue(level: u8, detail: Arguments<'_>, capture: Option<Capture>) {
    let mut line = format!("{} us {} id={} {detail}", sys::now_us(), level_name(level), current_action());
    if line.len() > 1024 {
        let mut end = 1024;
        while !line.is_char_boundary(end) { end -= 1; }
        line.truncate(end);
    }
    line.push('\n');
    let mut queue = LINES.lock();
    if queue.len() >= MAX_LINES {
        if queue.front().is_some_and(|line| line.capture.is_none()) {
            queue.pop_front();
        } else if let Some(index) = queue.iter().position(|line| line.capture.is_none()) {
            queue.remove(index);
        } else {
            DROPPED.fetch_add(1, Relaxed);
            return;
        }
        DROPPED.fetch_add(1, Relaxed);
    }
    queue.push_back(Line { text: line, capture });
}

pub fn current_action() -> u64 {
    let action = ACTION.load(Relaxed);
    if action != 0 && OWNER.load(Relaxed) == sys::thread_id() { action } else { 0 }
}

pub struct Action { previous: u64 }

pub fn enter(id: u64) -> Option<Action> {
    if id == 0 || !enabled(2) { return None; }
    let previous = current_action();
    OWNER.store(sys::thread_id(), Relaxed);
    ACTION.store(id, Relaxed);
    Some(Action { previous })
}

pub fn begin_action() -> Option<Action> {
    enabled(2).then(|| NEXT_ID.fetch_add(1, Relaxed)).and_then(enter)
}

impl Drop for Action {
    fn drop(&mut self) {
        ACTION.store(self.previous, Relaxed);
    }
}

pub struct NativeTrace { start: u64 }

pub fn begin_native() -> Option<NativeTrace> {
    if !enabled(2) || (!enabled(3) && current_action() == 0) { return None; }
    let now = sys::now_us();
    let second = now / 1_000_000;
    let window = NATIVE_WINDOW.load(Relaxed);
    let count = if window >> 16 == second { window & 0xffff } else { 0 };
    if count >= 120 { return None; }
    if NATIVE_WINDOW.compare_exchange(window, (second << 16) | (count + 1), Relaxed, Relaxed).is_err() {
        return None;
    }
    Some(NativeTrace { start: now })
}

impl NativeTrace {
    pub fn finish(self, name: &str, hash: u64, args: &[u64], result: Option<&[u64]>) {
        let elapsed = sys::now_us().saturating_sub(self.start);
        match result {
            Some(result) => record(2, format_args!("native {name} {hash:016x} args={args:x?} returned={result:x?} took={elapsed} us")),
            None => record(1, format_args!("native {name} {hash:016x} args={args:x?} dispatch failed after {elapsed} us")),
        }
    }
}

pub fn timing_start() -> Option<u64> {
    enabled(3).then(sys::now_us)
}

pub fn timing_end(label: &str, started: Option<u64>, sample: impl FnOnce(u64)) {
    if let Some(started) = started {
        let elapsed = sys::now_us().saturating_sub(started);
        if elapsed >= 2_000 {
            record(3, format_args!("timing {label} {elapsed} us"));
            sample(elapsed);
        }
    }
}

pub fn camera_frame(now: u64) {
    if !enabled(3) { return; }
    let before = LAST_FRAME.swap(now, Relaxed);
    if before == 0 { return; }
    let gap = now.saturating_sub(before);
    if gap == 0 || gap > 1_000_000 { return; }
    let avg = FRAME_AVERAGE.load(Relaxed);
    FRAME_AVERAGE.store(if avg == 0 { gap } else { (avg * 15 + gap) / 16 }, Relaxed);
    if avg != 0 && gap > (avg + 8_000).max(avg * 3 / 2) && now >= NEXT_FRAME_LOG.load(Relaxed) {
        NEXT_FRAME_LOG.store(now + 150_000, Relaxed);
        record(3, format_args!("camera-frame gap={gap} us typical={avg} us"));
    }
}

pub fn shutdown() {
    STOP.store(true, Release);
    while WORKER.load(Acquire) {
        sys::sleep_ms(5);
    }
    CAPTURE.store(Capture::Off as u8, Relaxed);
    LEVEL.store(0, Relaxed);
    LINES.lock().clear();
}

fn fail(path: &str, error: HostError) {
    FAILED.store(true, Relaxed);
    CAPTURE.store(Capture::Off as u8, Release);
    crate::log!("diagnostics: {path}: {error}");
}

struct LogFile {
    file: Option<HostAppend>,
    path: String,
    bytes: u64,
}

impl LogFile {
    fn open(path: &str) -> Result<Self, HostError> {
        let (file, bytes) = HostAppend::open(path)?;
        Ok(Self { file: Some(file), path: path.into(), bytes })
    }

    fn write(&mut self, bytes: &[u8], flush: bool) -> Result<(), HostError> {
        if self.bytes + bytes.len() as u64 > MAX_BYTES as u64 {
            self.file.take();
            win32::rotate_host_log(&self.path, &format!("{}.previous", self.path))?;
            let (file, bytes) = HostAppend::open(&self.path)?;
            self.file = Some(file);
            self.bytes = bytes;
        }
        let file = self.file.as_ref().ok_or(HostError { operation: "diagnostics file handle", code: None })?;
        file.write_all(bytes)?;
        if flush { file.flush()?; }
        self.bytes += bytes.len() as u64;
        Ok(())
    }
}

unsafe extern "system" fn write_log(_: *mut core::ffi::c_void) -> u32 {
    let log = OUTPUT.lock().take();
    if let Some(mut log) = log {
        if let Err(error) = write_batches(&mut log) {
            fail(&log.path, error);
        }
        drop(log);
    }
    WORKER.store(false, Release);
    0
}

fn write_batches(log: &mut LogFile) -> Result<(), HostError> {
    loop {
        let batch = core::mem::take(&mut *LINES.lock());
        let had_lines = !batch.is_empty();
        if had_lines {
            let mut joined = String::new();
            let dropped = DROPPED.swap(0, Relaxed);
            if dropped > 0 { joined.push_str(&format!("{dropped} diagnostics records skipped (buffer full)\n")); }
            let mut capture = None;
            for line in batch {
                joined.push_str(&line.text);
                capture = line.capture.or(capture);
            }
            log.write(joined.as_bytes(), capture.is_some())?;
            if let Some(state) = capture {
                if state == Capture::Active {
                    LAST_FRAME.store(0, Relaxed);
                    FRAME_AVERAGE.store(0, Relaxed);
                }
                CAPTURE.store(state as u8, Release);
                crate::log!("diagnostics: capture {} in {}", if state == Capture::Active { "started" } else { "stopped" }, log.path);
            }
        }
        if STOP.load(Acquire) {
            if LINES.lock().is_empty() { return Ok(()); }
        } else {
            sys::sleep_ms(if had_lines { 30 } else { 120 });
        }
    }
}

#[cfg(all(test, target_os = "windows", target_arch = "x86_64"))]
mod tests {
    use super::*;

    #[test]
    fn host_file_records_all_levels_and_rolls_an_existing_capture() {
        let root = std::env::temp_dir().join(format!("vitrainer-diagnostics-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("VITrainer-Diagnostics.log");
        std::fs::write(&path, alloc::vec![b'a'; MAX_BYTES]).unwrap();
        let mut log = LogFile::open(path.to_str().unwrap()).unwrap();
        for level in 1..=3 {
            for record in 1..=3 {
                if allows(level, record) {
                    let line = format!("{} records {}\n", level_name(level), level_name(record));
                    log.write(line.as_bytes(), true).unwrap();
                }
            }
        }
        assert!(!allows(1, 3));
        assert_eq!(std::fs::read_to_string(&path).unwrap(),
            "Basic records Basic\nDebug records Basic\nDebug records Debug\nTrace records Basic\nTrace records Debug\nTrace records Trace\n");
        assert_eq!(std::fs::metadata(root.join("VITrainer-Diagnostics.log.previous")).unwrap().len(), MAX_BYTES as u64);
        drop(log);
        std::fs::remove_file(path).unwrap();
        std::fs::remove_file(root.join("VITrainer-Diagnostics.log.previous")).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
}
