//! Optional scheduling changes for named threads owned by the selected Larp process.

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use windows_sys::Win32::Foundation::{HANDLE, INVALID_HANDLE_VALUE, LocalFree, WAIT_TIMEOUT};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
};
use windows_sys::Win32::System::Threading::{
    ABOVE_NORMAL_PRIORITY_CLASS, GetPriorityClass, GetProcessIdOfThread, GetThreadDescription, GetThreadId,
    GetThreadPriority, OpenThread, SetPriorityClass, SetThreadPriority, SYNCHRONIZATION_SYNCHRONIZE,
    THREAD_PRIORITY_ABOVE_NORMAL, THREAD_PRIORITY_BELOW_NORMAL,
    THREAD_QUERY_LIMITED_INFORMATION, THREAD_SET_INFORMATION, WaitForSingleObject,
};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Mode {
    #[default]
    Off,
    Balanced,
    Responsive,
}

impl Mode {
    pub fn parse(value: &str) -> Self {
        match value {
            "balanced" => Self::Balanced,
            "responsive" => Self::Responsive,
            _ => Self::Off,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Balanced => "Balanced",
            Self::Responsive => "Responsive",
        }
    }
}

fn target_priority(name: &str) -> Option<i32> {
    let name = name.to_ascii_lowercase();
    if name.starts_with("larp-pipeline") || name.starts_with("larp-preload") {
        Some(THREAD_PRIORITY_BELOW_NORMAL)
    } else if matches!(name.as_str(), "title-main" | "larp-frame-pacer" | "larp-late-wait")
        || name.starts_with("larp-xma")
    {
        Some(THREAD_PRIORITY_ABOVE_NORMAL)
    } else {
        None
    }
}

struct Change {
    thread: OwnedHandle,
    old: i32,
    applied: i32,
}

pub struct Governor {
    pid: u32,
    process: HANDLE,
    mode: Mode,
    original_class: Option<u32>,
    changed: Vec<Change>,
}

impl Governor {
    pub fn new(pid: u32, process: HANDLE, mode: Mode) -> Self {
        let original_class = if mode == Mode::Responsive {
            let class = unsafe { GetPriorityClass(process) };
            if class != 0 && class != ABOVE_NORMAL_PRIORITY_CLASS
                && unsafe { SetPriorityClass(process, ABOVE_NORMAL_PRIORITY_CLASS) } != 0
            {
                Some(class)
            } else {
                None
            }
        } else {
            None
        };
        Self { pid, process, mode, original_class, changed: Vec::new() }
    }

    pub fn sample(&mut self) -> usize {
        if self.mode == Mode::Off {
            return 0;
        }
        self.changed.retain(|change| unsafe { WaitForSingleObject(change.thread.as_raw_handle(), 0) } == WAIT_TIMEOUT);
        let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) };
        if snapshot == INVALID_HANDLE_VALUE {
            return self.changed.len();
        }
        let snapshot = unsafe { OwnedHandle::from_raw_handle(snapshot) };
        let mut entry = THREADENTRY32 { dwSize: size_of::<THREADENTRY32>() as u32, ..Default::default() };
        let mut found = unsafe { Thread32First(snapshot.as_raw_handle(), &mut entry) } != 0;
        while found {
            if entry.th32OwnerProcessID == self.pid
                && !self.changed.iter().any(|change| unsafe { GetThreadId(change.thread.as_raw_handle()) } == entry.th32ThreadID)
            {
                if let Some(change) = self.apply(entry.th32ThreadID) {
                    self.changed.push(change);
                }
            }
            found = unsafe { Thread32Next(snapshot.as_raw_handle(), &mut entry) } != 0;
        }
        self.changed.len()
    }

    fn apply(&self, id: u32) -> Option<Change> {
        let raw = unsafe { OpenThread(THREAD_QUERY_LIMITED_INFORMATION | THREAD_SET_INFORMATION | SYNCHRONIZATION_SYNCHRONIZE, 0, id) };
        if raw.is_null() {
            return None;
        }
        let thread = unsafe { OwnedHandle::from_raw_handle(raw) };
        if unsafe { GetProcessIdOfThread(raw) } != self.pid {
            return None;
        }
        let mut name = std::ptr::null_mut();
        if unsafe { GetThreadDescription(raw, &mut name) } < 0 || name.is_null() {
            return None;
        }
        let len = (0..512).take_while(|&i| unsafe { *name.add(i) } != 0).count();
        let text = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(name, len) });
        unsafe { LocalFree(name.cast()) };
        let applied = target_priority(&text)?;
        let old = unsafe { GetThreadPriority(raw) };
        // GetThreadPriority returns MAXLONG when the thread has already exited.
        if old == i32::MAX || old == applied || unsafe { SetThreadPriority(raw, applied) } == 0 {
            return None;
        }
        Some(Change { thread, old, applied })
    }
}

impl Drop for Governor {
    fn drop(&mut self) {
        for change in &self.changed {
            let thread = change.thread.as_raw_handle();
            if unsafe { GetThreadPriority(thread) } == change.applied {
                unsafe { SetThreadPriority(thread, change.old) };
            }
        }
        if let Some(class) = self.original_class {
            if unsafe { GetPriorityClass(self.process) } == ABOVE_NORMAL_PRIORITY_CLASS {
                unsafe { SetPriorityClass(self.process, class) };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_named_larp_threads_are_tuned() {
        assert_eq!(target_priority("Larp-frame-pacer"), Some(THREAD_PRIORITY_ABOVE_NORMAL));
        assert_eq!(target_priority("larp-pipelines-0"), Some(THREAD_PRIORITY_BELOW_NORMAL));
        assert_eq!(target_priority("Unknown Shader Compiler"), None);
    }
}
