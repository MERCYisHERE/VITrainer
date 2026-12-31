//! The early step of ViceHook mods in the runner's `mods` folder.
//!
//! A ViceHook mod may export `ViceHookOnLoad`: whoever loads it calls that right after, so that what has
//! to be in place while the game loads (parts added to its catalogues, say) is. TEQUILA loads the `mods`
//! folder itself and leaves the call out; such a mod then starts with the first script, long after the
//! catalogues were read. This makes the call for it.
//!
//! SUSPECT leaves other mods to the plugin host it finds, and VISE has no part for that there: those are
//! loaded here too, from the `mods` folder in VITrainer's and from beside VITrainer itself, where
//! SUSPECT's launcher puts them.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// How long after the plugins the runner may load its mods.
const WATCH: Duration = Duration::from_secs(180);
const EVERY: Duration = Duration::from_millis(20);

/// Whether `file` is a mod in `<root>\mods`.
fn in_mods(root: &Path, file: &Path) -> bool {
    let same = |a: &Path, b: &Path| a.as_os_str().eq_ignore_ascii_case(b.as_os_str());
    file.extension().is_some_and(|e| e.eq_ignore_ascii_case("asi") || e.eq_ignore_ascii_case("dll"))
        && file.parent().is_some_and(|mods| {
            mods.file_name().is_some_and(|n| n.eq_ignore_ascii_case("mods")) && mods.parent().is_some_and(|r| same(r, root))
        })
}

/// Whether this runner loads the folder without making the call.
fn leaves_it_out(exe: &Path) -> bool {
    exe.file_stem().and_then(|s| s.to_str()).is_some_and(|s| s.to_ascii_lowercase().starts_with("tequila"))
}

/// Whether `name` is a mod of someone else's that nothing loads on SUSPECT; `beside`: it lies beside VITrainer,
/// where the runner loads each `.dll` itself.
fn left_out(name: &str, beside: bool) -> bool {
    let name = name.to_ascii_lowercase();
    match name.rsplit_once('.') {
        Some((_, "asi")) => true,
        Some((_, "dll")) => !beside && !matches!(name.as_str(), "vitrainer-bootstrap.dll" | "car_wardrobe.dll" | "vicehook.dll"),
        _ => false,
    }
}

#[cfg(windows)]
mod win {
    use std::ffi::{c_void, OsString};
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::path::{Path, PathBuf};

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> *mut c_void;
        fn K32EnumProcessModules(process: *mut c_void, list: *mut usize, size: u32, needed: *mut u32) -> i32;
        fn GetModuleFileNameW(module: usize, name: *mut u16, len: u32) -> u32;
        fn GetModuleHandleW(name: *const u16) -> usize;
        fn LoadLibraryW(name: *const u16) -> usize;
        fn GetProcAddress(module: usize, name: *const u8) -> usize;
    }

    fn wide(s: &std::ffi::OsStr) -> Vec<u16> {
        s.encode_wide().chain([0]).collect()
    }

    pub fn modules(into: &mut Vec<usize>) {
        into.resize(2048, 0);
        let mut needed = 0u32;
        // SAFETY: the list has the size given.
        let ok = unsafe { K32EnumProcessModules(GetCurrentProcess(), into.as_mut_ptr(), (into.len() * 8) as u32, &mut needed) };
        into.truncate(if ok == 0 { 0 } else { needed as usize / 8 });
    }

    pub fn file_of(module: usize) -> Option<PathBuf> {
        let mut name = [0u16; 1024];
        // SAFETY: as above.
        let n = unsafe { GetModuleFileNameW(module, name.as_mut_ptr(), name.len() as u32) } as usize;
        (n != 0 && n < name.len()).then(|| PathBuf::from(OsString::from_wide(&name[..n])))
    }

    pub fn loaded(name: &str) -> Option<PathBuf> {
        // SAFETY: a zero-ended name.
        let module = unsafe { GetModuleHandleW(wide(name.as_ref()).as_ptr()) };
        if module == 0 { None } else { file_of(module) }
    }

    /// Loads a mod as a runner would. The error is Windows' own number.
    pub fn load(file: &Path) -> Result<(), i32> {
        // SAFETY: a zero-ended path.
        if unsafe { LoadLibraryW(wide(file.as_os_str()).as_ptr()) } != 0 {
            return Ok(());
        }
        Err(std::io::Error::last_os_error().raw_os_error().unwrap_or(0))
    }

    /// Calls the mod's early step. `false`: it has none.
    pub fn call(file: &Path) -> bool {
        // It is loaded already, perhaps not yet done starting: this waits for that, and keeps it.
        // SAFETY: the module exports the function as ViceHook's mods do, `void ()`.
        unsafe {
            let module = LoadLibraryW(wide(file.as_os_str()).as_ptr());
            let step = if module == 0 { 0 } else { GetProcAddress(module, c"ViceHookOnLoad".as_ptr().cast()) };
            if step == 0 {
                return false;
            }
            std::mem::transmute::<usize, unsafe extern "C" fn()>(step)();
        }
        true
    }
}

/// The mods seen so far.
#[cfg(windows)]
struct Seen {
    root: PathBuf,
    known: Vec<usize>,
    done: Vec<PathBuf>,
}

#[cfg(windows)]
static SEEN: std::sync::Mutex<Option<Seen>> = std::sync::Mutex::new(None);
/// Whether they may change the game's code: a native runner checks that before the game starts and gives up
/// if it was changed, and hooks are not placed while ours are.
#[cfg(windows)]
static MAY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Call once, when the plugin starts.
#[cfg(windows)]
pub fn start() {
    if bbc_mods::start::mods_home().is_some() || !std::env::current_exe().is_ok_and(|exe| leaves_it_out(&exe)) {
        return;
    }
    let Some(root) = win::loaded("vise_core.dll").and_then(|core| core.parent().map(Path::to_path_buf)) else { return };
    *SEEN.lock().unwrap_or_else(|e| e.into_inner()) = Some(Seen { root, known: Vec::new(), done: Vec::new() });
    let _ = std::thread::Builder::new().name("early mods".into()).spawn(|| {
        let from = Instant::now();
        while from.elapsed() < WATCH {
            if MAY.load(std::sync::atomic::Ordering::Acquire) {
                look();
            }
            std::thread::sleep(EVERY);
        }
    });
}

/// Call right before our own mods are set up, on the same thread: a native runner has made its checks then,
/// and its game waits; a classic runner has the plugin loader call it, as VISE makes such calls itself.
#[cfg(windows)]
pub fn game_starts() {
    if let Some(home) = bbc_mods::start::mods_home() {
        load_others(&home);
    }
    look();
}

/// Call when our own mods are set up. Mods that the runner loads after this get their step as they come.
#[cfg(windows)]
pub fn set_up() {
    MAY.store(true, std::sync::atomic::Ordering::Release);
}

#[cfg(windows)]
fn load_others(home: &Path) {
    for (folder, beside) in [(home.join("mods"), false), (home.to_path_buf(), true)] {
        let Ok(list) = std::fs::read_dir(&folder) else { continue };
        let mut files: Vec<PathBuf> = list.flatten().map(|e| e.path())
            .filter(|p| p.is_file() && p.file_name().and_then(|n| n.to_str()).is_some_and(|n| left_out(n, beside)))
            .collect();
        files.sort();
        for file in files {
            let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
            if let Some(there) = win::loaded(&name) {
                tracing::info!("other mods: {name} is loaded already ({})", there.display());
                continue;
            }
            let _patches = bbc_mods::detour::hold_patches();
            match win::load(&file) {
                Ok(()) if win::call(&file) => tracing::info!("other mods: {name} loaded, with its early step"),
                Ok(()) => tracing::info!("other mods: {name} loaded"),
                Err(code) => tracing::warn!("other mods: Windows did not load {} (error {code})", file.display()),
            }
        }
    }
}

/// Gives the mods that the runner has loaded since the last look their early step.
#[cfg(windows)]
fn look() {
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    let Some(Seen { root, known, done }) = seen.as_mut() else { return };
    let mut now = Vec::new();
    win::modules(&mut now);
    for module in now {
        if known.contains(&module) {
            continue;
        }
        known.push(module);
        let Some(file) = win::file_of(module).filter(|f| in_mods(root, f) && !done.contains(f)) else { continue };
        // With a ViceHook of its own there, that one makes the call.
        let ours = win::loaded("ViceHook.dll").is_some_and(|f| f.parent().is_some_and(|p| p.as_os_str().eq_ignore_ascii_case(&*root)));
        let _patches = bbc_mods::detour::hold_patches();
        if ours && win::call(&file) {
            tracing::info!("early mods: {} was given its early step", file.file_name().unwrap_or_default().to_string_lossy());
        }
        done.push(file);
    }
}

#[cfg(not(windows))]
pub fn start() {}

#[cfg(not(windows))]
pub fn game_starts() {}

#[cfg(not(windows))]
pub fn set_up() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn only_mods_of_this_runner_count() {
        let root = Path::new(r"G:\Games\TEQUILA");
        assert!(in_mods(root, Path::new(r"G:\Games\TEQUILA\mods\MazeWheels.asi")));
        assert!(in_mods(root, Path::new(r"g:\games\tequila\Mods\a.DLL")));
        assert!(!in_mods(root, Path::new(r"G:\Games\TEQUILA\plugins\a.asi")));
        assert!(!in_mods(root, Path::new(r"G:\Games\TEQUILA\mods\sub\a.asi")));
        assert!(!in_mods(root, Path::new(r"G:\Games\VODKA\mods\a.asi")));
        assert!(!in_mods(root, Path::new(r"G:\Games\TEQUILA\mods\a.asi.old")));
    }

    #[test]
    fn what_suspect_leaves_out() {
        assert!(left_out("MazeWheels.asi", false) && left_out("MazeWheels.ASI", true) && left_out("helper.dll", false));
        for name in ["car_wardrobe.dll", "vitrainer-bootstrap.dll", "ViceHook.dll", "MazeWheels.asi.old", "readme"] {
            assert!(!left_out(name, false), "{name}");
        }
        assert!(!left_out("vise_core.dll", true));
    }

    #[test]
    fn only_tequila_leaves_it_out() {
        assert!(leaves_it_out(Path::new("tequila.exe")) && leaves_it_out(Path::new("TEQUILA-native.exe")));
        assert!(!leaves_it_out(Path::new("vodka-continued.exe")) && !leaves_it_out(Path::new("larp.exe")));
    }
}
