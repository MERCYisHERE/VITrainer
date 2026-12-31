//! Native and classic runners, and the moment the game starts.
//!
//! A classic runner is a program of its own that maps the game into itself. A native runner turns
//! the game into the program: before the game's first instruction it checks and patches the game's
//! code, and it gives up if someone else changed that code first. So under a native runner the mods
//! are set up at a gate on the game's own start function: after the runner's checks, before the game
//! runs. That is the order a classic runner gives by itself, where the mods are set up right away.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::Duration;

use windows_sys::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
    GetModuleFileNameW, GetModuleHandleExW, GetModuleHandleW,
};

/// The link time in the game's PE header (1.0.2.1). Native runners keep it.
const GAME_TIMESTAMP: u32 = 0x6AF7_83D4;
/// `__scrt_common_main_seh`: the game's entry point jumps here once, before anything of the game ran.
const RVA_GAME_MAIN: usize = 0x056A_1D54;
const ENTRY_GAME_MAIN: &[u8] = &[0x48, 0x89, 0x5C, 0x24, 0x08];
/// The C runtime's start-up state: 0 until the game's start function runs.
const RVA_STARTUP_STATE: usize = 0x06E0_4E38;
/// How long the game waits for the mods before it starts without the rest.
const SETUP_LIMIT: Duration = Duration::from_secs(60);

static AT_GATE: AtomicBool = AtomicBool::new(false);
/// Whether the game has come to its start, and whether the mods are set up.
static STATE: Mutex<(bool, bool)> = Mutex::new((false, false));
static WAKE: Condvar = Condvar::new();
static ORIG_GAME_MAIN: AtomicUsize = AtomicUsize::new(0);

/// The game's base when the game itself is the running program (a native runner).
pub fn native_base() -> Option<usize> {
    static BASE: OnceLock<Option<usize>> = OnceLock::new();
    *BASE.get_or_init(|| {
        let exe = unsafe { GetModuleHandleW(std::ptr::null()) } as usize;
        // SAFETY: the running program's own headers.
        let stamp = unsafe {
            let pe = ((exe + 0x3C) as *const u32).read_unaligned() as usize;
            ((exe + pe + 8) as *const u32).read_unaligned()
        };
        (stamp == GAME_TIMESTAMP).then_some(exe)
    })
}

fn game_runs(base: usize) -> bool {
    // SAFETY: a mapped word of the game's data.
    unsafe { ((base + RVA_STARTUP_STATE) as *const u32).read_volatile() != 0 }
}

/// Whether the game waits at its start, so that no thread runs its code.
pub(crate) fn at_gate() -> bool {
    AT_GATE.load(Ordering::Acquire)
}

unsafe extern "C" fn game_main() -> i32 {
    let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if !state.0 {
        state.0 = true;
        AT_GATE.store(true, Ordering::Release);
        WAKE.notify_all();
        let (state, _) = WAKE.wait_timeout_while(state, SETUP_LIMIT, |state| !state.1)
            .unwrap_or_else(|e| e.into_inner());
        AT_GATE.store(false, Ordering::Release);
        if state.1 {
            tracing::info!("start: the mods are set up; the game starts");
        } else {
            tracing::warn!("start: the mods are still being set up; the game starts without waiting longer");
        }
    } else {
        drop(state);
    }
    let original = ORIG_GAME_MAIN.load(Ordering::Acquire);
    // SAFETY: the trampoline of the function this stands in for.
    let original: unsafe extern "C" fn() -> i32 = unsafe { std::mem::transmute(original) };
    unsafe { original() }
}

/// Tells the gate that the mods are set up, however the setup ended.
struct Done;

impl Drop for Done {
    fn drop(&mut self) {
        STATE.lock().unwrap_or_else(|e| e.into_inner()).1 = true;
        WAKE.notify_all();
    }
}

/// Sets the mods up: right away, or when the game starts if a native runner still prepares it.
pub fn set_up(base: usize, mods: impl FnOnce() + Send + 'static) {
    if native_base() != Some(base) {
        tracing::info!("start: classic runner");
        return mods();
    }
    if game_runs(base) {
        tracing::info!("start: native runner; the game runs already");
        return mods();
    }
    // SAFETY: the game's start function; its entry bytes are checked first.
    let gate = unsafe {
        crate::detour::detour_or_chain(
            base + RVA_GAME_MAIN, ENTRY_GAME_MAIN, &[], game_main as *const () as usize, &ORIG_GAME_MAIN,
        )
    };
    match gate {
        Ok(_) => tracing::info!("start: native runner; the mods are set up when the game starts"),
        Err(reason) => tracing::warn!("start: native runner; no gate at the game's start: {reason}"),
    }
    let setup = std::thread::Builder::new().name("vitrainer-setup".into()).spawn(move || {
        let _done = Done;
        let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
        // The game's own state tells of a start that went past the gate before it was there.
        while !state.0 && !game_runs(base) {
            state = WAKE.wait_timeout(state, Duration::from_millis(5)).unwrap_or_else(|e| e.into_inner()).0;
        }
        drop(state);
        mods();
    });
    if let Err(reason) = setup {
        tracing::error!("start: the mods cannot be set up: {reason}");
        drop(Done);
    }
}

/// The parts of a native runner in the game's process: the modules from the folder of the game's program.
/// (The program's import table does not tell: a runner may put the game's own back at run time.)
pub fn native_modules() -> Vec<usize> {
    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_BAD_LENGTH, GetLastError, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, MODULEENTRY32W, Module32FirstW, Module32NextW, TH32CS_SNAPMODULE,
    };
    let Some(exe) = native_base() else { return Vec::new() };
    let Some(folder) = module_path(exe).and_then(|p| p.parent().map(Path::to_path_buf)) else { return Vec::new() };
    let mut found = Vec::new();
    // SAFETY: a snapshot of this process's modules, closed below.
    unsafe {
        let mut list = CreateToolhelp32Snapshot(TH32CS_SNAPMODULE, 0);
        for _ in 0..20 {
            // Documented: try again while modules load or unload.
            if list != INVALID_HANDLE_VALUE || GetLastError() != ERROR_BAD_LENGTH { break; }
            list = CreateToolhelp32Snapshot(TH32CS_SNAPMODULE, 0);
        }
        if list == INVALID_HANDLE_VALUE { return found; }
        let mut entry: MODULEENTRY32W = std::mem::zeroed();
        entry.dwSize = size_of::<MODULEENTRY32W>() as u32;
        let mut more = Module32FirstW(list, &mut entry);
        while more != 0 {
            let module = entry.modBaseAddr as usize;
            if module != exe && module_path(module).is_some_and(|p| {
                p.parent().is_some_and(|dir| dir.as_os_str().eq_ignore_ascii_case(&folder))
            }) {
                found.push(module);
            }
            more = Module32NextW(list, &mut entry);
        }
        CloseHandle(list);
    }
    found
}

/// The runner's folder from the path of a file in its `plugins` or `mods` folder.
fn folder_of(module: &Path) -> Option<PathBuf> {
    module.ancestors().skip(1)
        .find(|dir| dir.file_name().is_some_and(|n| n.eq_ignore_ascii_case("plugins") || n.eq_ignore_ascii_case("mods")))
        .and_then(Path::parent)
        .map(Path::to_path_buf)
}

fn this_module() -> Option<PathBuf> {
    let mut module = std::ptr::null_mut();
    // SAFETY: an address in this module.
    let found = unsafe {
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            this_module as *const () as *const u16, &mut module,
        )
    };
    if found == 0 { None } else { module_path(module as usize) }
}

fn module_path(module: usize) -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    let mut path = [0u16; 1024];
    // SAFETY: a loaded module and a buffer of the length given.
    let length = unsafe { GetModuleFileNameW(module as _, path.as_mut_ptr(), path.len() as u32) } as usize;
    (length > 0 && length < path.len()).then(|| std::ffi::OsString::from_wide(&path[..length]).into())
}

/// The folder VITrainer is in, when that is not the folder of the runner's program: SUSPECT keeps mods
/// in one folder for all its versions, and each version's program in one that goes with the next update.
pub fn mods_home() -> Option<PathBuf> {
    static HOME: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    HOME.get_or_init(|| {
        let folder = this_module().as_deref().and_then(folder_of)?;
        let exe = std::env::current_exe().ok()?;
        let core = |dir: &Path| dir.join("vise_core.dll").is_file();
        let away = folder.file_name().is_some_and(|n| n.eq_ignore_ascii_case("mods"))
            && core(&folder)
            && !exe.ancestors().skip(1).take(2).any(core);
        away.then_some(folder)
    }).clone()
}

/// Where the runner's program is, for finding files beside it. A native runner's program sits in a
/// folder of its own, so there this is the folder that holds `plugins`, as for the classic one.
pub fn current_exe() -> std::io::Result<PathBuf> {
    let exe = std::env::current_exe()?;
    if native_base().is_none() && mods_home().is_none() {
        return Ok(exe);
    }
    Ok(match (this_module().as_deref().and_then(folder_of), exe.file_name()) {
        (Some(folder), Some(name)) => folder.join(name),
        _ => exe,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_runner_folder() {
        for (module, folder) in [
            (r"G:\R\TEQUILA\plugins\vitrainer-bbc.asi", r"G:\R\TEQUILA"),
            (r"G:\R\LMB\bin\plugins\.vise-hot\vitrainer-bbc.1.2.asi", r"G:\R\LMB\bin"),
            (r"G:\R\VODKA\Mods\car_wardrobe.dll", r"G:\R\VODKA"),
            (r"C:\L\Suspect\mods\plugins\vitrainer-bbc.asi", r"C:\L\Suspect\mods"),
        ] {
            assert_eq!(folder_of(Path::new(module)), Some(PathBuf::from(folder)));
        }
        assert_eq!(folder_of(Path::new(r"G:\R\vitrainer-bbc.asi")), None);
    }
}
