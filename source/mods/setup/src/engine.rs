use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use std::ffi::c_void;
use std::ptr::{null, null_mut};
use windows_sys::core::GUID;
use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
use windows_sys::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED,
};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows_sys::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_Programs, SHGetKnownFolderPath};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const DRIVE_FIXED: u32 = 3;

pub const APP_VERSION: &str = "1.0.6";
pub const MANIFEST_NAME: &str = ".vitrainer-install-manifest.json";
pub const CLI_MANIFEST_NAME: &str = ".vise-manage-manifest.json";
pub const OPTIONAL_SELECTION_REL: &str = "plugins/VITrainer-OptionalMods.ini";
pub const OPTIONAL_ALL: u32 = (1 << OPTIONAL_MODS.len()) - 1;
/// The first 13 mods are the ones the BBC plugin knows: it reads them from `mask` and refuses any
/// larger number. Later mods go to `mask2`, which it ignores.
const OPTIONAL_FIRST: u32 = 13;
const OPTIONAL_FIRST_ALL: u32 = (1 << OPTIONAL_FIRST) - 1; // 8191

/// Every mod in the trainer's Mods menu is listed here, so everyone can choose it.
pub const OPTIONAL_MODS: [&str; 16] = [
    "Classic Mode",
    "Undress Wheel",
    "Mandy & Vicky Wardrobe Tab",
    "Chainsaw Weapon",
    "VI CBBE Body Studio & Naked Wardrobe",
    "Unlocked Photomode",
    "VI Emotes",
    "Car Trunk Wardrobe",
    "Native First Person",
    "Discord RPC",
    "Manual Transmission",
    "Lucia Emotes",
    "VISF",
    "Volumetric Tire Smoke",
    "Legal Open Carry",
    "Radio Volume",
];
/// How many mods could be chosen before the selection said so itself (`known`).
const OPTIONAL_UNSAID: u32 = 14;
/// Legal Open Carry and Radio Volume came with every VITrainer before they could be chosen.
const OPTIONAL_ONCE_BUILT_IN: u32 = 0b11 << 14;

/// Every build of the tire smoke plugin that was handed out on its own before it came with
/// VITrainer. Setup may replace these, and remove extra copies of them, without keeping a backup.
const TIRE_SMOKE_BUILDS: &[&str] = &[
    "b91609b8edd038d2ab899997f269d0c2f7fb303d7f4ed032d351c5a52f477c18",
    "7323888ec8388c77cc42fc648898e76bd27b4d5636bc8f720a02ef3b59a28ff5",
    "df19b311f35754685f658d0eb75817111dc89fd1680e2de78952551d2615b98f",
    "ac80ae944d494a4801c2dc20789eb67b6a033fec1a65dc33dc1f9e94df228281",
    "0862a8a73260efe0753ed7074d1a447c10d529d87f5aa9780fe5f89ec4eac562",
];

pub const PRIMARY_RUNNER_EXES: &[&str] = &[
    "larp.exe",
    "larp-znver5.exe",
    "larpcity.exe",
    "larp-city.exe",
    "larp-dilih.exe",
    "larpslop.exe",
    "dilih.exe",
    "vodka.exe",
    "vodka-continued.exe",
    "vodka-amd.exe",
    "vodka_amd.exe",
    "tequila.exe",
    "tequila-native.exe",
    "whiskey.exe",
    "minixs.exe",
    "jaxe.exe",
    "jaxe-cli.exe",
    "vesper.exe",
    "victory.exe",
    "revictory.exe",
    "foxhound.exe",
    "darner.exe",
    "oceandrive.exe",
    "gimzzy.exe",
    "ditto.exe",
    "xmem.exe",
    "xmem-win.exe",
    "vice.exe",
    "scarlett.exe",
];

const RUNNER_PROCS: &[&str] = &[
    "larp.exe",
    "larp-znver5.exe",
    "larpcity.exe",
    "larp-city.exe",
    "larp-dilih.exe",
    "larpslop.exe",
    "dilih.exe",
    "vodka.exe",
    "vodka-continued.exe",
    "vodka-amd.exe",
    "vodka_amd.exe",
    "tequila.exe",
    "tequila-native.exe",
    "tequila-launcher.exe",
    "whiskey.exe",
    "minixs.exe",
    "jaxe.exe",
    "jaxe-cli.exe",
    "vesper.exe",
    "victory.exe",
    "revictory.exe",
    "foxhound.exe",
    "darner.exe",
    "oceandrive.exe",
    "gimzzy.exe",
    "ditto.exe",
    "xmem.exe",
    "xmem-win.exe",
    "vice.exe",
    "scarlett.exe",
    "game_scarlett_master.exe",
];

const PRESERVED_PLUGIN_FILES: &[&str] = &[
    "plugins/vitrainer-menu-settings.json",
    "plugins/vise-menu-settings.json",
    "plugins/vise-mnk.ini",
    "plugins/vise-vfs.ini",
    "plugins/ManualTransmission.ini",
    "plugins/NativeFirstPerson.ini",
    "plugins/VITrainer-NativeFirstPerson.ini",
    "plugins/fumee_drift.ini",
    "plugins/lucia_emotes/config.json",
    "tools/discord-rpc/config.json",
];

const DEFAULT_VITRAINER_INI: &str = "[vise]\ntick_hz = 60\nlog_level = info\nenable_luau_watch = true\n";

const DEFAULT_MODS_README: &str = "Drop loose override files into subfolders matching RAGE mounts:\r\n  mods/common/data/handling.meta  ->  common:/data/handling.meta\r\n  mods/platform/data/...          ->  platform:/data/...\r\n  mods/g/common.rpf               ->  g:/common.rpf\r\n\r\nFor single-file streaming overrides and brand-new add-on assets (zero .rpf copying), drop files into mods/stream/ (see mods/stream/README.txt).\r\n";

const DEFAULT_STREAM_README: &str = "VITrainer Layer 2 Streaming Overrides & Add-Ons (mods/stream/)\r\n=========================================================\r\nDrop individual RAGE9 streaming files (.zft, .zdr, .ztd, .zcd, .zdd, .zbn, .zmap, .ztyp, .zmt, etc.) directly into this folder (or any subfolder) to override stock streaming assets or register brand-new add-on assets without copying .rpf archives.\r\n\r\nExamples:\r\n  mods/stream/adder.zdr              -> overrides existing streaming drawable\r\n  mods/stream/my_pack/custom.ztd     -> registers brand-new add-on texture dictionary\r\n\r\nNotes:\r\n- Subfolders are scanned recursively.\r\n- README.txt, .txt, .md, and .ini files are ignored.\r\n- Symlinks, '..' traversal, and paths longer than 250 bytes are rejected.\r\n";

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct RunnerCandidate {
    pub dir: PathBuf,
    pub exe_name: String,
    pub is_running: bool,
    pub vitrainer_installed: bool,
    pub installed_version: Option<String>,
    pub source: String,
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct RunningRunner {
    pub name: String,
    pub pid: u32,
    pub dir: Option<PathBuf>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogTone {
    Header,
    Ok,
    Warn,
    Error,
    Normal,
    Dim,
}

#[derive(Clone, Debug)]
pub struct LogEntry {
    pub tone: LogTone,
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct OrganizedLog {
    pub title: String,
    pub subtitle: String,
    pub entries: Vec<LogEntry>,
    pub raw_text: String,
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct OperationOutcome {
    pub exit_code: i32,
    pub title: String,
    pub subtitle: String,
    pub details: Vec<String>,
    pub target_dir: PathBuf,
    pub launch_target: Option<PathBuf>,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct InstallManifest {
    #[serde(default)]
    schema: String,
    #[serde(default)]
    installed_at_utc: String,
    #[serde(default)]
    bundle_name: String,
    #[serde(default)]
    optional_mod_mask: Option<u32>,
    #[serde(default)]
    auto_update: Option<bool>,
    #[serde(default)]
    create_shortcuts: Option<bool>,
    #[serde(default)]
    shortcut_paths: Vec<String>,
    #[serde(default)]
    launch_target: Option<String>,
    #[serde(default)]
    runner_exes: Vec<String>,
    #[serde(default)]
    backed_up_existing_xinput: bool,
    #[serde(default)]
    installed_files: Vec<String>,
    #[serde(default)]
    file_hashes: BTreeMap<String, String>,
}

#[derive(Default)]
struct InstallRecord {
    found: bool,
    files: Vec<String>,
    hashes: HashMap<String, String>,
    has_cli: bool,
}

struct JournalEntry {
    path: PathBuf,
    backup: Option<PathBuf>,
}

struct InstallJournal {
    entries: Vec<JournalEntry>,
    committed: bool,
}

impl InstallJournal {
    fn new() -> Self {
        Self {
            entries: Vec::new(),
            committed: false,
        }
    }

    fn write_file(&mut self, src: &Path, dst: &Path) -> io::Result<()> {
        let parent = dst.parent().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no parent"))?;
        fs::create_dir_all(parent)?;
        if dst.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("Destination is a directory: {}", dst.display()),
            ));
        }
        let temp = parent.join(format!(".vitrainer-new-{}", unique_suffix()));
        fs::copy(src, &temp)?;
        self.swap_temp_into(temp, dst)
    }

    fn write_text(&mut self, text: &str, dst: &Path) -> io::Result<()> {
        let parent = dst.parent().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no parent"))?;
        fs::create_dir_all(parent)?;
        if dst.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("Destination is a directory: {}", dst.display()),
            ));
        }
        let temp = parent.join(format!(".vitrainer-new-{}", unique_suffix()));
        fs::write(&temp, text.as_bytes())?;
        self.swap_temp_into(temp, dst)
    }

    fn swap_temp_into(&mut self, temp: PathBuf, dst: &Path) -> io::Result<()> {
        let parent = dst.parent().unwrap();
        let backup = if dst.exists() {
            let bak = parent.join(format!(".vitrainer-old-{}", unique_suffix()));
            if let Err(e) = fs::rename(dst, &bak) {
                let _ = fs::remove_file(&temp);
                return Err(e);
            }
            if let Err(e) = fs::rename(&temp, dst) {
                let _ = fs::rename(&bak, dst);
                let _ = fs::remove_file(&temp);
                return Err(e);
            }
            Some(bak)
        } else {
            if let Err(e) = fs::rename(&temp, dst) {
                let _ = fs::remove_file(&temp);
                return Err(e);
            }
            None
        };
        self.entries.push(JournalEntry {
            path: dst.to_path_buf(),
            backup,
        });
        Ok(())
    }

    fn retire_file(&mut self, path: &Path) -> io::Result<()> {
        let parent = path.parent().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no parent"))?;
        let bak = parent.join(format!(".vitrainer-old-{}", unique_suffix()));
        fs::rename(path, &bak)?;
        self.entries.push(JournalEntry {
            path: path.to_path_buf(),
            backup: Some(bak),
        });
        Ok(())
    }

    fn commit(&mut self) {
        self.committed = true;
        while let Some(e) = self.entries.pop() {
            if let Some(bak) = e.backup {
                let _ = fs::remove_file(bak);
            }
        }
    }

    fn rollback(&mut self) {
        while let Some(e) = self.entries.pop() {
            match e.backup {
                None => {
                    let _ = fs::remove_file(&e.path);
                }
                Some(bak) => {
                    if e.path.exists() {
                        let _ = fs::remove_file(&e.path);
                    }
                    let _ = fs::rename(&bak, &e.path);
                }
            }
        }
    }
}

impl Drop for InstallJournal {
    fn drop(&mut self) {
        if !self.committed && !self.entries.is_empty() {
            self.rollback();
        }
    }
}

pub fn unique_id() -> String {
    unique_suffix()
}

/// Whether `dir` is where SUSPECT keeps its versions, its native engine and its `mods` folder. That is in
/// the user's own folder whatever place was chosen for its launcher.
fn is_suspect_home(dir: &Path) -> bool {
    dir.join("native").join("suspect-native.exe").is_file() || !suspect_classic_exes(dir).is_empty()
}

fn suspect_classic_exes(home: &Path) -> Vec<PathBuf> {
    let Ok(versions) = fs::read_dir(home.join("versions")) else { return Vec::new() };
    let mut exes: Vec<PathBuf> = versions
        .flatten()
        .flat_map(|v| ["suspect-classic.exe", "suspect-classic-znver5.exe"].map(|exe| v.path().join(exe)))
        .filter(|exe| exe.is_file())
        .collect();
    exes.sort();
    exes
}

fn suspect_home() -> Option<PathBuf> {
    let home = std::env::var_os("SUSPECT_HOME").filter(|v| !v.is_empty()).map(PathBuf::from);
    let usual = std::env::var_os("LOCALAPPDATA").map(|l| PathBuf::from(l).join("Suspect"));
    [home, usual].into_iter().flatten().find(|dir| is_suspect_home(dir))
}

fn suspect_launcher_in(dir: &Path) -> Option<PathBuf> {
    Some(dir.join("Suspect-Launcher.exe")).filter(|p| p.is_file())
}

/// SUSPECT's `mods` folder, for any folder of SUSPECT: both of its engines load what is there, and it
/// stays when a new version comes.
fn suspect_mods_for(dir: &Path) -> Option<PathBuf> {
    let home = dir
        .ancestors()
        .take(4)
        .find(|d| is_suspect_home(d))
        .map(Path::to_path_buf)
        .or_else(|| suspect_launcher_in(dir).and_then(|_| suspect_home()))?;
    Some(home.join("mods"))
}

/// SUSPECT's folder when `mods` is the `mods` folder in it.
fn suspect_home_of(mods: &Path) -> Option<&Path> {
    mods.parent()
        .filter(|home| mods.file_name().is_some_and(|n| n.eq_ignore_ascii_case("mods")) && is_suspect_home(home))
}

/// SUSPECT's launcher may be anywhere: beside the other runners, most likely.
fn find_suspect_launcher(home: &Path) -> Option<PathBuf> {
    if let Some(found) = suspect_launcher_in(home) {
        return Some(found);
    }
    let bundle = bundle_dir();
    let mut around: Vec<PathBuf> = bundle.ancestors().skip(1).take(2).map(Path::to_path_buf).collect();
    for drive in fixed_drives() {
        for rel in [
            "Games\\Grand Theft Auto VI\\Translation Layers",
            "Games\\Grand Theft Auto VI",
            "Games\\GTA VI\\Translation Layers",
            "Games\\GTA VI",
            "Games",
        ] {
            around.push(drive.join(rel));
        }
    }
    if let Some(user) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
        around.extend(["Desktop", "Downloads", "Documents"].map(|sub| user.join(sub)));
    }
    around.iter().find_map(|dir| {
        suspect_launcher_in(dir).or_else(|| {
            fs::read_dir(dir).ok()?.flatten().take(60).find_map(|e| suspect_launcher_in(&e.path()))
        })
    })
}

/// The game's folder as SUSPECT's launcher has it.
fn suspect_game_dir(home: &Path) -> Option<PathBuf> {
    let raw = fs::read_to_string(home.join("launcher").join("config.json")).ok()?;
    let config: serde_json::Value = serde_json::from_str(raw.trim_start_matches('\u{feff}')).ok()?;
    config.get("game_dir").and_then(|v| v.as_str()).map(PathBuf::from).filter(|dir| dir.is_dir())
}

pub fn runner_short_name(dir: &Path) -> String {
    if let Some(home) = suspect_home_of(dir) {
        return home.file_name().map(|n| n.to_string_lossy().to_uppercase()).unwrap_or_else(|| "SUSPECT".to_string());
    }
    let leaf = dir
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    if leaf.eq_ignore_ascii_case("bin") || leaf.eq_ignore_ascii_case("release") || leaf.eq_ignore_ascii_case("diag") {
        if let Some(parent) = dir.parent() {
            if let Some(pname) = parent.file_name() {
                let ps = pname.to_string_lossy().to_string();
                if !ps.is_empty() && !ps.eq_ignore_ascii_case("target") {
                    return ps;
                }
            }
            if let Some(gp) = parent.parent().and_then(|p| p.file_name()) {
                return gp.to_string_lossy().to_string();
            }
        }
    }
    if leaf.is_empty() {
        dir.to_string_lossy().to_string()
    } else {
        leaf
    }
}

fn unique_suffix() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(1);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let t = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    format!("{:x}-{:x}", t & 0xFFFF_FFFF, n)
}

pub fn bundle_dir() -> PathBuf {
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("."));
    let dir = exe.parent().unwrap_or_else(|| Path::new("."));
    normalize_dir(dir)
}

pub fn normalize_dir(p: &Path) -> PathBuf {
    let abs = if p.is_absolute() {
        p.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_default().join(p)
    };
    let s = abs.to_string_lossy().replace('/', "\\");
    let trimmed = s.trim_end_matches('\\');
    if trimmed.len() == 2 && trimmed.ends_with(':') {
        PathBuf::from(format!("{trimmed}\\"))
    } else {
        PathBuf::from(trimmed)
    }
}

pub fn is_bundle_ready(bundle: &Path) -> bool {
    bundle.join("xinput1_4.dll").is_file() && bundle.join("vise_core.dll").is_file()
}

pub fn read_package_version(dir: &Path) -> Option<String> {
    let raw = fs::read_to_string(dir.join("vise-bundle.json")).ok()?;
    let val: serde_json::Value = serde_json::from_str(&raw).ok()?;
    let ver = val.get("trainer_version")?.as_str()?;
    Some(ver.to_string())
}

pub fn has_vitrainer_installed(dir: &Path) -> bool {
    dir.join("vise_core.dll").is_file() || dir.join(MANIFEST_NAME).is_file()
}

pub fn read_optional_mod_mask(dir: &Path) -> u32 {
    let path = dir.join(OPTIONAL_SELECTION_REL);
    if !path.is_file() {
        return OPTIONAL_ALL;
    }
    fs::read_to_string(path).map(|text| parse_optional_selection(&text)).unwrap_or(0)
}

fn parse_optional_selection(text: &str) -> u32 {
    let number = |key: &str| {
        text.lines().find_map(|line| {
            let (k, v) = line.split_once('=')?;
            if !k.trim().eq_ignore_ascii_case(key) {
                return None;
            }
            v.trim().parse::<u32>().ok()
        })
    };
    let Some(first) = number("mask").filter(|&n| n <= OPTIONAL_FIRST_ALL) else { return 0 };
    let later = match number("mask2") {
        Some(n) => n.checked_shl(OPTIONAL_FIRST).unwrap_or(0) & OPTIONAL_ALL,
        // Saved before the later mods existed: whoever had everything gets them too.
        None if first == OPTIONAL_FIRST_ALL => OPTIONAL_ALL & !OPTIONAL_FIRST_ALL,
        None => 0,
    };
    let known = number("known").unwrap_or(OPTIONAL_UNSAID);
    let mut mask = first | later;
    if known <= OPTIONAL_UNSAID {
        mask |= OPTIONAL_ONCE_BUILT_IN;
    }
    // Mods added since then: whoever had everything gets them too.
    let known_all = 1u32.checked_shl(known).map_or(u32::MAX, |bit| bit - 1);
    if mask & known_all & OPTIONAL_ALL == known_all & OPTIONAL_ALL {
        mask |= OPTIONAL_ALL & !known_all;
    }
    mask
}

fn optional_selection_text(mask: u32) -> String {
    format!(
        "[VITrainer]\r\nmask={}\r\nmask2={}\r\nknown={}\r\n",
        mask & OPTIONAL_FIRST_ALL,
        mask >> OPTIONAL_FIRST,
        OPTIONAL_MODS.len()
    )
}

pub fn parse_optional_mod_mask(text: &str) -> Option<u32> {
    let v = text.trim();
    if v.eq_ignore_ascii_case("all") {
        return Some(OPTIONAL_ALL);
    }
    if v.eq_ignore_ascii_case("none") {
        return Some(0);
    }
    let mut mask = 0u32;
    let mut any = false;
    for part in v.split(|c: char| c == ',' || c.is_whitespace()).filter(|s| !s.is_empty()) {
        let num: usize = part.parse().ok()?;
        if num < 1 || num > OPTIONAL_MODS.len() {
            return None;
        }
        mask |= 1 << (num - 1);
        any = true;
    }
    if any { Some(mask) } else { None }
}

pub fn read_auto_update_setting(dir: &Path) -> Option<bool> {
    let path = dir.join(MANIFEST_NAME);
    if let Ok(text) = fs::read_to_string(path) {
        if let Ok(m) = serde_json::from_str::<InstallManifest>(&text) {
            return m.auto_update;
        }
    }
    None
}

pub fn read_shortcuts_setting(dir: &Path) -> Option<bool> {
    let path = dir.join(MANIFEST_NAME);
    if let Ok(text) = fs::read_to_string(path) {
        if let Ok(m) = serde_json::from_str::<InstallManifest>(&text) {
            return m.create_shortcuts;
        }
    }
    None
}

fn read_recorded_shortcut_paths(dir: &Path) -> Vec<String> {
    let path = dir.join(MANIFEST_NAME);
    if let Ok(text) = fs::read_to_string(path) {
        if let Ok(m) = serde_json::from_str::<InstallManifest>(&text) {
            return m.shortcut_paths;
        }
    }
    Vec::new()
}

pub fn test_optional_mod(mask: u32, row: usize) -> bool {
    (mask & (1u32 << row)) != 0
}

pub fn sha256_file(path: &Path) -> io::Result<String> {
    let mut f = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{b:02x}");
    }
    Ok(hex)
}

pub fn get_runner_exes_in_dir(dir: &Path, primary_only: bool) -> Vec<String> {
    if !dir.is_dir() {
        return Vec::new();
    }
    let mut found = Vec::new();
    for exe in PRIMARY_RUNNER_EXES {
        if dir.join(exe).is_file() {
            found.push((*exe).to_string());
        }
    }
    if !primary_only && dir.join("game_scarlett_master.exe").is_file() {
        found.push("game_scarlett_master.exe".to_string());
    }
    found
}

pub fn is_pure_game_data_folder(dir: &Path) -> bool {
    if !dir.is_dir() {
        return false;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    let mut has_rpf = false;
    for e in entries.flatten() {
        let p = e.path();
        if !p.is_file() {
            continue;
        }
        if let Some(ext) = p.extension().and_then(|s| s.to_str()) {
            if ext.eq_ignore_ascii_case("exe") {
                return false;
            }
            if ext.eq_ignore_ascii_case("rpf") {
                has_rpf = true;
            }
        }
    }
    has_rpf
}

pub fn resolve_subfolder_redirect(dir: &Path) -> (PathBuf, Vec<String>, bool) {
    let dir = normalize_dir(dir);
    if let Some(mods) = suspect_mods_for(&dir) {
        let _ = fs::create_dir_all(&mods);
        let mods = normalize_dir(&mods);
        let redirected = mods != dir;
        return (mods, vec!["Suspect-Launcher.exe".to_string()], redirected);
    }
    // If the user selects TEQUILA\native, redirect up to the parent TEQUILA folder
    // because xinput1_4.dll / vise_core.dll / plugins live at the TEQUILA root.
    if dir
        .file_name()
        .map(|n| n.to_string_lossy().eq_ignore_ascii_case("native"))
        .unwrap_or(false)
    {
        if let Some(parent) = dir.parent() {
            if parent.join("tequila.exe").is_file() || parent.join("tequila-launcher.exe").is_file() {
                let p_exes = get_runner_exes_in_dir(parent, true);
                if !p_exes.is_empty() {
                    return (normalize_dir(parent), p_exes, true);
                }
            }
        }
    }
    let primary = get_runner_exes_in_dir(&dir, true);
    if !primary.is_empty() {
        return (dir, primary, false);
    }
    for sub in [
        "bin",
        "larp\\bin",
        "vodka\\bin",
        "tequila\\bin",
        "whiskey\\bin",
        "minixs\\bin",
        "jaxe\\bin",
        "dilih\\bin",
        "target\\release",
        "target\\diag",
    ] {
        let cand = dir.join(sub);
        let exes = get_runner_exes_in_dir(&cand, true);
        if !exes.is_empty() {
            return (normalize_dir(&cand), exes, true);
        }
    }
    let all = get_runner_exes_in_dir(&dir, false);
    (dir, all, false)
}

/// Checks whether a runner executable or core DLL in `target_dir` is currently locked by a running process,
/// using standard non-destructive file-lock probing (zero process-enumeration or OpenProcess APIs).
pub fn running_runners_in_dir(target_dir: &Path) -> Vec<RunningRunner> {
    let mut locked = Vec::new();
    for exe in RUNNER_PROCS {
        let p = target_dir.join(exe);
        if p.is_file() && is_file_locked(&p) {
            locked.push(RunningRunner {
                name: (*exe).to_string(),
                pid: 0,
                dir: Some(normalize_dir(target_dir)),
            });
        }
    }
    // Also check TEQUILA's native\ subfolder (native\tequila.exe / native\tequila-native.exe)
    let native_dir = target_dir.join("native");
    if native_dir.is_dir() {
        for exe in ["tequila.exe", "tequila-native.exe", "tequila_native.dll"] {
            let p = native_dir.join(exe);
            if p.is_file() && is_file_locked(&p) {
                locked.push(RunningRunner {
                    name: format!("native\\{exe}"),
                    pid: 0,
                    dir: Some(normalize_dir(target_dir)),
                });
            }
        }
    }
    if let Some(home) = suspect_home_of(target_dir) {
        let mut exes = suspect_classic_exes(home);
        exes.extend(["native\\native\\suspect-native.exe", "native\\suspect-native.exe"].map(|rel| home.join(rel)));
        for exe in exes {
            if exe.is_file() && is_file_locked(&exe) {
                locked.push(RunningRunner {
                    name: exe.file_name().unwrap_or_default().to_string_lossy().to_string(),
                    pid: 0,
                    dir: Some(normalize_dir(target_dir)),
                });
                break;
            }
        }
    }
    if locked.is_empty() {
        let core = target_dir.join("vise_core.dll");
        if core.is_file() && is_file_locked(&core) {
            locked.push(RunningRunner {
                name: "vise_core.dll".to_string(),
                pid: 0,
                dir: Some(normalize_dir(target_dir)),
            });
        }
    }
    locked
}

fn hidden_runners_path() -> PathBuf {
    crate::updater::vitrainer_data_dir().join("hidden_runners.json")
}

pub fn load_hidden_runners() -> HashSet<String> {
    let path = hidden_runners_path();
    let Ok(raw) = fs::read_to_string(path) else {
        return HashSet::new();
    };
    serde_json::from_str::<Vec<String>>(&raw)
        .map(|v| v.into_iter().map(|s| s.to_lowercase()).collect())
        .unwrap_or_default()
}

fn save_hidden_runners(set: &HashSet<String>) {
    let dir = crate::updater::vitrainer_data_dir();
    let _ = fs::create_dir_all(&dir);
    let mut list: Vec<String> = set.iter().cloned().collect();
    list.sort();
    if let Ok(json) = serde_json::to_string_pretty(&list) {
        let _ = fs::write(hidden_runners_path(), json + "\n");
    }
}

pub fn hide_runner_dir(dir: &Path) {
    let norm = normalize_dir(dir).to_string_lossy().to_lowercase();
    let mut set = load_hidden_runners();
    if set.insert(norm) {
        save_hidden_runners(&set);
    }
}

pub fn unhide_runner_dir(dir: &Path) {
    let norm = normalize_dir(dir).to_string_lossy().to_lowercase();
    let mut set = load_hidden_runners();
    if set.remove(&norm) {
        save_hidden_runners(&set);
    }
}

fn is_file_locked(path: &Path) -> bool {
    match OpenOptions::new().read(true).write(true).open(path) {
        Ok(_) => false,
        Err(e) => matches!(
            e.raw_os_error(),
            Some(32) | Some(33) // ERROR_SHARING_VIOLATION | ERROR_LOCK_VIOLATION
        ),
    }
}

fn fixed_drives() -> Vec<PathBuf> {
    let mut drives = Vec::new();
    let mask = unsafe { GetLogicalDrives() };
    for i in 0..26u32 {
        if (mask & (1 << i)) != 0 {
            let letter = (b'A' + i as u8) as char;
            let root_w: Vec<u16> = format!("{letter}:\\\0").encode_utf16().collect();
            if unsafe { GetDriveTypeW(root_w.as_ptr()) } == DRIVE_FIXED {
                drives.push(PathBuf::from(format!("{letter}:\\")));
            }
        }
    }
    drives
}

pub fn find_candidate_runners(bundle: &Path) -> Vec<RunnerCandidate> {
    let hidden = load_hidden_runners();
    let mut seen: HashSet<String> = HashSet::new();
    let mut out: Vec<RunnerCandidate> = Vec::new();
    let start = Instant::now();
    let budget = Duration::from_millis(2800);

    let mut add = |dir: &Path, exe: String, running: bool, source: &str| {
        let norm = normalize_dir(dir);
        if !norm.is_dir() {
            return;
        }
        // Never register TEQUILA\native as a standalone runner chip; redirect to parent TEQUILA.
        let norm = if norm
            .file_name()
            .map(|n| n.to_string_lossy().eq_ignore_ascii_case("native"))
            .unwrap_or(false)
            && norm
                .parent()
                .map(|p| p.join("tequila.exe").is_file() || p.join("tequila-launcher.exe").is_file())
                .unwrap_or(false)
        {
            normalize_dir(norm.parent().unwrap())
        } else {
            norm
        };
        let key = norm.to_string_lossy().to_lowercase();
        if hidden.contains(&key) {
            return;
        }
        if seen.insert(key) {
            let installed = has_vitrainer_installed(&norm);
            let ver = if installed { read_package_version(&norm) } else { None };
            let is_locked = running || !running_runners_in_dir(&norm).is_empty();
            out.push(RunnerCandidate {
                dir: norm,
                exe_name: exe,
                is_running: is_locked,
                vitrainer_installed: installed,
                installed_version: ver,
                source: source.to_string(),
            });
        }
    };

    let inspect_dir = |dir: &Path, source: &str, add: &mut dyn FnMut(&Path, String, bool, &str)| {
        if !dir.is_dir() {
            return;
        }
        let exes = get_runner_exes_in_dir(dir, true);
        if let Some(first) = exes.into_iter().next() {
            add(dir, first, false, source);
        }
        for sub in [
            "bin",
            "larp\\bin",
            "vodka\\bin",
            "whiskey\\bin",
            "minixs\\bin",
            "jaxe\\bin",
            "dilih\\bin",
            "target\\release",
            "target\\diag",
        ] {
            let sub_dir = dir.join(sub);
            let sub_exes = get_runner_exes_in_dir(&sub_dir, true);
            if let Some(first) = sub_exes.into_iter().next() {
                add(&sub_dir, first, false, source);
            }
        }
    };

    fn inspect_container(
        dir: &Path,
        source: &str,
        depth: usize,
        start: Instant,
        budget: Duration,
        inspect_dir: &dyn Fn(&Path, &str, &mut dyn FnMut(&Path, String, bool, &str)),
        add: &mut dyn FnMut(&Path, String, bool, &str),
    ) {
        if !dir.is_dir() || start.elapsed() > budget {
            return;
        }
        inspect_dir(dir, source, add);
        if depth == 0 {
            return;
        }
        if let Ok(rd) = fs::read_dir(dir) {
            for e in rd.flatten().take(40) {
                if start.elapsed() > budget {
                    break;
                }
                let p = e.path();
                if p.is_dir() {
                    if depth > 1 {
                        inspect_container(&p, source, depth - 1, start, budget, inspect_dir, add);
                    } else {
                        inspect_dir(&p, source, add);
                    }
                }
            }
        }
    }

    if let Some(home) = suspect_home() {
        add(&home.join("mods"), "Suspect-Launcher.exe".to_string(), false, "LocalAppData");
    }

    // 1. LocalAppData / AppData & BBC Mod Manager config
    if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
        let la = PathBuf::from(&local_app);
        for rel in [
            "cnf-larp",
            "cnf-larp\\bin",
            "vodka",
            "vodka\\bin",
            "tequila",
            "tequila\\bin",
            "whiskey",
            "whiskey\\bin",
            "minixs",
            "minixs\\bin",
            "jaxe",
            "jaxe\\bin",
            "Ignition",
            "Ignition\\larp",
            "Ignition\\larp\\bin",
            "Ignition\\vodka",
            "Ignition\\vodka\\bin",
        ] {
            inspect_dir(&la.join(rel), "LocalAppData", &mut add);
        }
        let ign = la.join("Ignition");
        if ign.is_dir() {
            inspect_container(&ign, "Ignition", 1, start, budget, &inspect_dir, &mut add);
        }
        if let Ok(raw) = fs::read_to_string(la.join("bbc-mod-manager\\config.json")) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
                for key in ["root", "larp_root", "vodka_root"] {
                    if let Some(s) = v.get(key).and_then(|x| x.as_str()) {
                        let p = PathBuf::from(s);
                        inspect_dir(&p, "BBC Mod Manager", &mut add);
                        if let Some(par) = p.parent() {
                            inspect_container(par, "Translation Layers", 1, start, budget, &inspect_dir, &mut add);
                        }
                    }
                }
            }
        }
    }
    if let Ok(roaming) = std::env::var("APPDATA") {
        let roam = PathBuf::from(&roaming);
        inspect_dir(&roam.join("Ignition"), "AppData", &mut add);
        for (cfg_rel, src_lbl) in [
            ("app.tequila.launcher\\launcher-config.json", "Tequila Launcher"),
            ("app.skuza.vodka\\launcher-config.json", "VODKA Launcher"),
        ] {
            if let Ok(raw) = fs::read_to_string(roam.join(cfg_rel)) {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
                    if let Some(exe_str) = v.pointer("/paths/larpExe").and_then(|x| x.as_str()) {
                        let p = PathBuf::from(exe_str);
                        if let Some(parent) = p.parent() {
                            inspect_dir(parent, src_lbl, &mut add);
                        }
                    }
                }
            }
        }
    }

    // 3. Bundle folder, parent, and siblings
    inspect_dir(bundle, "Bundle folder", &mut add);
    if let Some(parent) = bundle.parent() {
        inspect_dir(parent, "Parent folder", &mut add);
        if let Ok(rd) = fs::read_dir(parent) {
            for e in rd.flatten().take(40) {
                if start.elapsed() > budget {
                    break;
                }
                let p = e.path();
                if p.is_dir() && normalize_dir(&p) != normalize_dir(bundle) {
                    inspect_container(&p, "Nearby folder", 1, start, budget, &inspect_dir, &mut add);
                }
            }
        }
    }

    // 4. Fixed drives fast probes (G:\Games\Grand Theft Auto VI\Translation Layers, etc.)
    let drives = fixed_drives();
    for drv in &drives {
        for rel in [
            "Games\\Grand Theft Auto VI\\Translation Layers",
            "Games\\Grand Theft Auto VI",
            "Games\\GTA VI\\Translation Layers",
            "Games\\GTA VI",
            "Games\\GTA 6\\Translation Layers",
            "Games\\GTA 6",
            "Grand Theft Auto VI\\Translation Layers",
            "GTA VI\\Translation Layers",
            "Translation Layers",
        ] {
            let p = drv.join(rel);
            if p.is_dir() {
                inspect_container(&p, "Drive scan", 1, start, budget, &inspect_dir, &mut add);
            }
        }
    }

    // 5. Common user folders & matching drive folders
    if let Ok(up) = std::env::var("USERPROFILE") {
        let up = PathBuf::from(up);
        for sub in ["Desktop", "Downloads", "Documents"] {
            let r = up.join(sub);
            inspect_container(&r, "User folder", 1, start, budget, &inspect_dir, &mut add);
        }
    }

    let keywords = [
        "larp", "cnf", "gimzzy", "ignition", "vodka", "tequila", "whiskey", "minixs", "jaxe", "dilih",
        "ditto", "vesper", "victory", "foxhound", "darner", "oceandrive", "xmem", "runner",
        "translation", "launcher", "gta", "grand theft auto", "vitrainer",
    ];
    for drv in &drives {
        if start.elapsed() > budget {
            break;
        }
        if let Ok(rd) = fs::read_dir(drv) {
            for e in rd.flatten() {
                if start.elapsed() > budget {
                    break;
                }
                let p = e.path();
                if !p.is_dir() {
                    continue;
                }
                let name = e.file_name().to_string_lossy().to_lowercase();
                if keywords.iter().any(|k| name.contains(k)) {
                    inspect_container(&p, "Drive scan", 2, start, budget, &inspect_dir, &mut add);
                } else if matches!(name.as_str(), "games" | "modding" | "emulators") {
                    if let Ok(grd) = fs::read_dir(&p) {
                        for ge in grd.flatten().take(40) {
                            if start.elapsed() > budget {
                                break;
                            }
                            let gp = ge.path();
                            if !gp.is_dir() {
                                continue;
                            }
                            let gname = ge.file_name().to_string_lossy().to_lowercase();
                            if keywords.iter().any(|k| gname.contains(k)) {
                                inspect_container(&gp, "Games folder", 2, start, budget, &inspect_dir, &mut add);
                            } else {
                                inspect_dir(&gp, "Games folder", &mut add);
                            }
                        }
                    }
                }
            }
        }
    }

    // Sort: VITrainer installed first, then running, then alphabetical
    out.sort_by(|a, b| {
        b.vitrainer_installed
            .cmp(&a.vitrainer_installed)
            .then_with(|| b.is_running.cmp(&a.is_running))
            .then_with(|| a.dir.to_string_lossy().to_lowercase().cmp(&b.dir.to_string_lossy().to_lowercase()))
    });
    out
}

pub fn is_managed_payload(rel: &str) -> bool {
    let r = rel.replace('\\', "/");
    if r.is_empty()
        || r.starts_with('/')
        || r.contains(':')
        || r.contains("//")
        || r.bytes().any(|b| b < 0x20)
    {
        return false;
    }
    for seg in r.split('/') {
        if seg.is_empty() || seg == "." || seg == ".." || seg == ".data" || seg.ends_with('.') || seg.ends_with(' ') {
            return false;
        }
    }
    let rl = r.to_lowercase();
    if matches!(
        rl.as_str(),
        "xinput1_4.dll"
            | "vise_core.dll"
            | "vicehook.dll"
            | "vise-bundle.json"
            | "vise.ini"
            | "vitrainer.log"
            | "mods/readme.txt"
            | "mods/stream/readme.txt"
            | "mods/vitrainer-bootstrap.dll"
            | "mods/car_wardrobe.dll"
            | "tools/vitrainer-showroom.exe"
            | "tools/vi-body-preset-installer.exe"
            | "launch-vitrainer.cmd"
            | "launch-vitrainer.exe"
            | "tools/vitrainer-update.cmd"
            | "tools/vitrainer-update.exe"
            | "plugins/manualtransmission.ini"
            | "plugins/nativefirstperson.ini"
            | "plugins/vitrainer-nativefirstperson.ini"
            | "plugins/vitrainer-optionalmods.ini"
            | "plugins/fumee_drift.ini"
    ) {
        return true;
    }
    // plugins/[.disabled/]<name>.asi
    if let Some(rest) = rl.strip_prefix("plugins/") {
        if rest.ends_with(".asi") {
            let inner = rest.strip_prefix(".disabled/").unwrap_or(rest);
            if !inner.contains('/') {
                return true;
            }
        }
        if let Some(sub) = rest.strip_prefix("lucia_emotes/poses/") {
            if !sub.contains('/') && (sub.ends_with(".panim") || sub.ends_with(".json")) {
                return true;
            }
        }
        if let Some(sub) = rest.strip_prefix("intimacy/") {
            let ok_ext = sub.ends_with(".panim")
                || sub.ends_with(".json")
                || sub.ends_with(".linear")
                || sub.ends_with(".bin");
            if ok_ext && (sub.starts_with("packs/") || sub.starts_with("climax/")) {
                return true;
            }
        }
        if let Some(sub) = rest.strip_prefix("body_studio/presets/") {
            if !sub.contains('/') && sub.ends_with(".json") {
                return true;
            }
        }
    }
    if let Some(rest) = rl.strip_prefix("mods/body_studio/presets/") {
        if !rest.contains('/') && rest.ends_with(".json") {
            return true;
        }
    }
    if let Some(rest) = rl.strip_prefix("profiles/") {
        if !rest.contains('/') && rest.ends_with(".json") {
            return true;
        }
    }
    if let Some(rest) = rl.strip_prefix("tools/discord-rpc/") {
        if matches!(
            rest,
            "gta6_rpc.exe"
                | "config.json"
                | "map_regions.json"
                | "places.json"
                | "radio_tracks.json"
                | "vehicles.json"
                | "license"
        ) {
            return true;
        }
    }
    if let Some(rest) = rl.strip_prefix("tools/") {
        if !rest.contains('/')
            && (rest.ends_with(".py") || rest.ends_with(".ps1") || rest.ends_with(".sh") || rest.ends_with(".json"))
        {
            return true;
        }
    }
    if let Some(rest) = rl.strip_prefix("scripts/vi_emotes/") {
        if rest.ends_with(".vian")
            || rest.ends_with(".ogg")
            || rest.ends_with(".mp3")
            || rest.ends_with(".dds")
            || rest.ends_with(".jpg")
            || rest.ends_with(".jpeg")
            || rest.ends_with(".webp")
            || rest.ends_with(".json")
            || rest.ends_with(".txt")
            || rest.ends_with(".png")
            || rest.ends_with(".wav")
            || rest.ends_with(".luau")
        {
            return true;
        }
    }
    if rl.starts_with("scripts/") && (rl.ends_with(".luau") || rl.ends_with(".png") || rl.ends_with(".wav")) {
        return true;
    }
    false
}

pub fn optional_payload_row(rel: &str) -> Option<usize> {
    let r = rel.replace('\\', "/").to_lowercase();
    if r.starts_with("plugins/body_studio/")
        || r.starts_with("mods/body_studio/")
        || r == "tools/vi-body-preset-installer.exe"
    {
        return Some(4);
    }
    if r == "plugins/vi-emotes-pose.asi"
        || r == "plugins/.disabled/vi-emotes-pose.asi"
        || r.starts_with("scripts/vi_emotes/")
        || r == "scripts/vi_emotes.luau"
        || r == "scripts/.disabled/vi_emotes.luau"
        || r == "scripts/examples/vi_emotes.luau"
    {
        return Some(6);
    }
    if r == "mods/car_wardrobe.dll" {
        return Some(7);
    }
    if r == "plugins/nativefirstperson.asi"
        || r == "plugins/.disabled/nativefirstperson.asi"
        || r == "plugins/nativefirstperson.ini"
        || r == "plugins/.disabled/nativefirstperson.ini"
        || r == "plugins/vitrainer-nativefirstperson.ini"
    {
        return Some(8);
    }
    if r == "scripts/discord_rpc.luau"
        || r == "scripts/.disabled/discord_rpc.luau"
        || r.starts_with("tools/discord-rpc/")
    {
        return Some(9);
    }
    if r == "plugins/manualtransmission.asi"
        || r == "plugins/.disabled/manualtransmission.asi"
        || r == "plugins/manualtransmission.ini"
        || r == "plugins/.disabled/manualtransmission.ini"
    {
        return Some(10);
    }
    if r.starts_with("plugins/lucia_emotes/") {
        return Some(11);
    }
    if r.starts_with("plugins/intimacy/") {
        return Some(12);
    }
    if r == "plugins/fumee_drift.asi"
        || r == "plugins/.disabled/fumee_drift.asi"
        || r == "plugins/fumee_drift.ini"
        || r == "plugins/.disabled/fumee_drift.ini"
    {
        return Some(13);
    }
    None
}

fn optional_payload_selected(rel: &str, mask: u32) -> bool {
    match optional_payload_row(rel) {
        None => true,
        Some(row) => test_optional_mod(mask, row),
    }
}

fn is_preserved_plugin_file(rel: &str) -> bool {
    let r = rel.replace('\\', "/");
    PRESERVED_PLUGIN_FILES.iter().any(|p| p.eq_ignore_ascii_case(&r))
}

fn is_bbc_xinput_loader(path: &Path) -> bool {
    let Ok(meta) = fs::metadata(path) else { return false };
    if meta.len() < 64 || meta.len() > 16 * 1024 * 1024 {
        return false;
    }
    let Ok(bytes) = fs::read(path) else { return false };
    if bytes.len() < 2 || bytes[0] != b'M' || bytes[1] != b'Z' {
        return false;
    }
    let has_bbc = bytes.windows(18).any(|w| w == b"bbc_loader_active\0");
    let has_vitrainer = bytes.windows(33).any(|w| w == b"vitrainer_xinput_set_virtual_pad\0");
    has_bbc && !has_vitrainer
}

fn resolve_disabled_rel(dir: &Path, rel: &str) -> String {
    let r = rel.replace('\\', "/");
    if r.eq_ignore_ascii_case("xinput1_4.dll")
        && dir.join("xinput1_4.dll.off").is_file()
        && !dir.join(&r).is_file()
    {
        return "xinput1_4.dll.off".to_string();
    }
    if r.eq_ignore_ascii_case("mods/vitrainer-bootstrap.dll")
        && dir.join("mods/vitrainer-bootstrap.dll.off").is_file()
        && !dir.join(&r).is_file()
    {
        return "mods/vitrainer-bootstrap.dll.off".to_string();
    }
    if r.eq_ignore_ascii_case("scripts/.disabled/vi_emotes.luau")
        && dir.join("scripts/vi_emotes.luau").is_file()
    {
        return "scripts/vi_emotes.luau".to_string();
    }
    if let Some((prefix, file)) = r.split_once('/') {
        if (prefix.eq_ignore_ascii_case("plugins") || prefix.eq_ignore_ascii_case("scripts"))
            && !file.contains('/')
        {
            let disabled = format!("{prefix}/.disabled/{file}");
            if dir.join(&disabled).is_file() && !dir.join(&r).is_file() {
                return disabled;
            }
        }
    }
    r
}

fn backup_pre_vitrainer(path: &Path) -> io::Result<String> {
    let hash = sha256_file(path)?;
    let base = format!("{}.pre-vitrainer.bak", path.display());
    let mut candidate = PathBuf::from(&base);
    let mut n = 2usize;
    while candidate.is_file() {
        if sha256_file(&candidate).map(|h| h == hash).unwrap_or(false) {
            return Ok(candidate.file_name().unwrap().to_string_lossy().to_string());
        }
        candidate = PathBuf::from(format!("{base}-{n}"));
        n += 1;
    }
    fs::copy(path, &candidate)?;
    Ok(candidate.file_name().unwrap().to_string_lossy().to_string())
}

fn read_bundle_checksums(bundle: &Path) -> Result<HashMap<String, String>, String> {
    let list = bundle.join("SHA256SUMS.txt");
    let mut expected = HashMap::new();
    if !list.is_file() {
        return Ok(expected);
    }
    let text = fs::read_to_string(&list).map_err(|e| format!("Could not read SHA256SUMS.txt: {e}"))?;
    for line in text.lines() {
        let line = line.trim_end_matches('\r');
        if line.trim().is_empty() {
            continue;
        }
        if line.len() < 67 {
            return Err("Invalid entry in SHA256SUMS.txt".to_string());
        }
        let hash = &line[..64];
        let sep = &line[64..66];
        if !hash.bytes().all(|b| b.is_ascii_hexdigit()) || (sep != "  " && sep != " *") {
            return Err("Invalid entry in SHA256SUMS.txt".to_string());
        }
        let rel = line[66..].replace('\\', "/");
        let key = rel.to_lowercase();
        if expected.contains_key(&key) {
            return Err(format!("Duplicate SHA256SUMS.txt entry for {rel}"));
        }
        expected.insert(key, hash.to_ascii_lowercase());
    }
    Ok(expected)
}

fn collect_files_recursive(root: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.is_file() {
                files.push(path);
            }
        }
    }
    files.sort();
    Ok(files)
}

fn assert_bundle_checksums(bundle: &Path, progress: &mut dyn FnMut(f32, &str)) -> Result<(), String> {
    if !bundle.join("SHA256SUMS.txt").is_file() {
        return Ok(());
    }
    let mut expected = read_bundle_checksums(bundle)?;
    let retired = [
        "scripts/phone_mods.luau",
        "plugins/hello.asi",
        "scripts/vise_trainer.luau",
        "scripts/reminder.luau",
    ];
    let files = collect_files_recursive(bundle).map_err(|e| format!("Failed scanning bundle: {e}"))?;
    let total = files.len().max(1);
    for (idx, file) in files.iter().enumerate() {
        if idx % 25 == 0 {
            let pct = 0.04 + 0.22 * (idx as f32 / total as f32);
            progress(pct, &format!("Verifying package checksums ({}/{})...", idx + 1, total));
        }
        let rel = file
            .strip_prefix(bundle)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let key = rel.to_lowercase();
        if key == "sha256sums.txt" {
            continue;
        }
        // Skip source tree / tests / dev files that are not part of SHA256SUMS when running from source mirror
        if let Some(exp_hash) = expected.remove(&key) {
            let actual = sha256_file(file).map_err(|e| format!("Read failed for {rel}: {e}"))?;
            if actual != exp_hash {
                return Err(format!("SHA256SUMS.txt mismatch for {rel}"));
            }
        } else if retired.iter().any(|r| r.eq_ignore_ascii_case(&rel)) {
            let _ = fs::remove_file(file);
        } else if key == "xinput1_4.dll"
            || key == "vise_core.dll"
            || key == "vicehook.dll"
            || key == "vise.ini"
            || key == "vitrainer-bundle.json"
            || key.starts_with("profiles/")
            || key.starts_with("plugins/")
            || key.starts_with("scripts/")
            || key.starts_with("mods/")
            || key.starts_with("tools/")
        {
            return Err(format!("SHA256SUMS.txt has no checksum for {rel}"));
        }
    }
    if !expected.is_empty() {
        let missing: Vec<String> = expected.keys().take(5).cloned().collect();
        return Err(format!("Missing files from SHA256SUMS.txt: {}", missing.join(", ")));
    }
    Ok(())
}

fn read_install_record(dir: &Path) -> InstallRecord {
    let mut rec = InstallRecord::default();
    let path = dir.join(MANIFEST_NAME);
    if let Ok(text) = fs::read_to_string(&path) {
        if let Ok(m) = serde_json::from_str::<InstallManifest>(&text) {
            rec.files = m
                .installed_files
                .into_iter()
                .filter(|s| !s.trim().is_empty())
                .map(|s| s.replace('\\', "/"))
                .collect();
            for (k, v) in m.file_hashes {
                rec.hashes.insert(k.replace('\\', "/").to_lowercase(), v.to_lowercase());
            }
            rec.found = true;
        }
    }
    let cli_path = dir.join(CLI_MANIFEST_NAME);
    if cli_path.is_file() {
        rec.has_cli = true;
    }
    rec
}

fn invoke_canonical_migration(target_dir: &Path, journal: &mut InstallJournal) -> io::Result<()> {
    let moves = [
        ("vitrainer.ini", "vise.ini", "[vitrainer]", "[vise]"),
        ("plugins/vitrainer-mnk.ini", "plugins/vise-mnk.ini", "[vitrainer-mnk]", "[vise-mnk]"),
        ("plugins/vitrainer-vfs.ini", "plugins/vise-vfs.ini", "[vitrainer-vfs]", "[vise-vfs]"),
    ];
    for (old_rel, new_rel, old_sec, new_sec) in moves {
        let old_p = target_dir.join(old_rel);
        let new_p = target_dir.join(new_rel);
        if old_p.is_file() && !new_p.is_file() {
            if let Ok(text) = fs::read_to_string(&old_p) {
                let updated = text.replace(old_sec, new_sec);
                journal.write_text(&updated, &new_p)?;
            }
        }
    }
    for suffix in ["luau", "mnk", "vfs", "menu"] {
        for dir_rel in ["plugins", "plugins/.disabled"] {
            let old_p = target_dir.join(format!("{dir_rel}/vitrainer-{suffix}.asi"));
            let new_p = target_dir.join(format!("{dir_rel}/vise-{suffix}.asi"));
            if !old_p.is_file() {
                continue;
            }
            let _ = backup_pre_vitrainer(&old_p);
            if dir_rel == "plugins/.disabled"
                && suffix != "menu"
                && !new_p.is_file()
                && !target_dir.join(format!("plugins/vise-{suffix}.asi")).is_file()
            {
                journal.write_file(&old_p, &new_p)?;
            }
            journal.retire_file(&old_p)?;
        }
    }
    let legacy_core = target_dir.join("vitrainer_core.dll");
    if legacy_core.is_file() {
        let _ = backup_pre_vitrainer(&legacy_core);
        journal.retire_file(&legacy_core)?;
    }
    let inactive_menu = target_dir.join("plugins/.disabled/vise-menu.asi");
    if inactive_menu.is_file() {
        let _ = backup_pre_vitrainer(&inactive_menu);
        journal.retire_file(&inactive_menu)?;
    }
    Ok(())
}

/// The tire smoke plugin was a separate download at first, and saving it twice leaves
/// "fumee_drift_1.asi" or "fumee_drift (1).asi" beside it: both load, which doubles the smoke and
/// the work. Takes out the known builds under any such name; the bundle's copy goes in after this.
/// Anything Setup doesn't recognize stays.
fn retire_old_tire_smoke(target_dir: &Path, journal: &mut InstallJournal) -> io::Result<()> {
    let Ok(dir) = fs::read_dir(target_dir.join("plugins")) else { return Ok(()) };
    for entry in dir.flatten() {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if !name.starts_with("fumee_drift") || !name.ends_with(".asi") || !entry.path().is_file() {
            continue;
        }
        if sha256_file(&entry.path()).is_ok_and(|h| TIRE_SMOKE_BUILDS.contains(&h.as_str())) {
            journal.retire_file(&entry.path())?;
        }
    }
    Ok(())
}

/// Radio Volume was handed out as a plugin of its own (RadioVolume.asi) before it was built into the
/// trainer. Both together would count every press twice, so the plugin goes. Only files that are it:
/// the name and the text it writes to the log.
fn retire_radio_volume_plugin(target_dir: &Path, journal: &mut InstallJournal) -> io::Result<()> {
    const MARK: &[u8] = b"[Radio Volume] ";
    for folder in ["mods", "plugins"] {
        let Ok(dir) = fs::read_dir(target_dir.join(folder)) else { continue };
        for entry in dir.flatten() {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            let small = entry.metadata().is_ok_and(|m| m.is_file() && m.len() < 256 * 1024);
            if !small || !name.starts_with("radiovolume") || !name.ends_with(".asi") {
                continue;
            }
            if fs::read(entry.path()).is_ok_and(|data| data.windows(MARK.len()).any(|w| w == MARK)) {
                journal.retire_file(&entry.path())?;
            }
        }
    }
    Ok(())
}

fn remove_deselected_optional_files(
    target_dir: &Path,
    record: &InstallRecord,
    mask: u32,
    journal: &mut InstallJournal,
    keep_payload: bool,
) -> io::Result<()> {
    for (rel_lower, recorded_hash) in &record.hashes {
        let Some(row) = optional_payload_row(rel_lower) else { continue };
        if test_optional_mod(mask, row) || !is_managed_payload(rel_lower) || is_preserved_plugin_file(rel_lower) {
            continue;
        }
        let live_rel = resolve_disabled_rel(target_dir, rel_lower);
        let path = target_dir.join(&live_rel);
        if !path.is_file() {
            continue;
        }
        let Ok(cur_hash) = sha256_file(&path) else { continue };
        if cur_hash != *recorded_hash {
            continue;
        }
        if keep_payload {
            let cache = target_dir.join(".vitrainer-optional-cache").join(rel_lower);
            if !cache.is_file() {
                journal.write_file(&path, &cache)?;
            }
        }
        let bak = PathBuf::from(format!("{}.pre-vitrainer.bak", path.display()));
        if bak.is_file() && !keep_payload {
            journal.write_file(&bak, &path)?;
        } else {
            journal.retire_file(&path)?;
        }
    }
    Ok(())
}

fn restore_optional_payload_cache(
    target_dir: &Path,
    record: &InstallRecord,
    mask: u32,
    journal: &mut InstallJournal,
) -> io::Result<()> {
    let cache_root = target_dir.join(".vitrainer-optional-cache");
    if !cache_root.is_dir() {
        return Ok(());
    }
    for (rel_lower, recorded_hash) in &record.hashes {
        if optional_payload_row(rel_lower).is_none()
            || !optional_payload_selected(rel_lower, mask)
            || !is_managed_payload(rel_lower)
        {
            continue;
        }
        let cache = cache_root.join(rel_lower);
        let dest = target_dir.join(rel_lower);
        if cache.is_file() && !dest.exists() {
            if sha256_file(&cache).map(|h| h == *recorded_hash).unwrap_or(false) {
                journal.write_file(&cache, &dest)?;
            }
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn copy_dir_tracked(
    src_dir: &Path,
    dest_root: &Path,
    rel_root: &str,
    tracked: &mut BTreeSet<String>,
    same_folder: bool,
    old_hashes: &HashMap<String, String>,
    new_hashes: &mut BTreeMap<String, String>,
    journal: &mut InstallJournal,
    preserve_plugin_configs: bool,
    optional_mask: u32,
    warnings: &mut Vec<String>,
) -> io::Result<usize> {
    if !src_dir.is_dir() {
        return Ok(0);
    }
    fs::create_dir_all(dest_root.join(rel_root))?;
    let files = collect_files_recursive(src_dir)?;
    let mut count = 0usize;
    for f in files {
        let rel_inside = f.strip_prefix(src_dir).unwrap().to_string_lossy().replace('\\', "/");
        let rel_target = format!("{rel_root}/{rel_inside}");
        let rel_key = rel_target.to_lowercase();
        if !is_managed_payload(&rel_target) || !optional_payload_selected(&rel_target, optional_mask) {
            continue;
        }
        if same_folder && !old_hashes.contains_key(&rel_key) {
            continue;
        }
        let dest_rel = resolve_disabled_rel(dest_root, &rel_target);
        let dest_file = dest_root.join(&dest_rel);
        if preserve_plugin_configs && is_preserved_plugin_file(&rel_target) && dest_file.is_file() {
            continue;
        }
        let src_hash = sha256_file(&f)?;
        let old_hash = old_hashes.get(&rel_key);
        if same_folder {
            if let Some(h) = old_hash {
                new_hashes.insert(rel_target.clone(), h.clone());
            }
        } else {
            let is_plugin = rel_key.starts_with("plugins/") && rel_key.ends_with(".asi");
            let is_preset = (rel_key.starts_with("plugins/body_studio/presets/") && rel_key.ends_with(".json"))
                || (rel_key.starts_with("plugins/lucia_emotes/poses/")
                    && (rel_key.ends_with(".panim") || rel_key.ends_with(".json")));
            if is_preset && dest_file.is_file() {
                if let Ok(cur) = sha256_file(&dest_file) {
                    if cur != src_hash && old_hash.map(|h| cur != *h).unwrap_or(true) {
                        if let Some(h) = old_hash {
                            new_hashes.insert(rel_target.clone(), h.clone());
                        }
                        tracked.insert(rel_target);
                        continue;
                    }
                }
            }
            if (is_plugin || rel_key.starts_with("scripts/")) && dest_file.is_file() {
                if let Ok(cur) = sha256_file(&dest_file) {
                    if cur != src_hash {
                        if old_hash.is_none() || (is_plugin && old_hash.map(|h| cur != *h).unwrap_or(false)) {
                            let _ = backup_pre_vitrainer(&dest_file);
                        } else if old_hash.map(|h| cur != *h).unwrap_or(false) {
                            warnings.push(format!("Kept edited {dest_rel}"));
                            if let Some(h) = old_hash {
                                new_hashes.insert(rel_target.clone(), h.clone());
                            }
                            tracked.insert(rel_target);
                            continue;
                        }
                    }
                }
            }
            journal.write_file(&f, &dest_file)?;
            new_hashes.insert(rel_target.clone(), src_hash);
        }
        tracked.insert(rel_target);
        count += 1;
    }
    Ok(count)
}

fn find_game_root_for_showroom(target_dir: &Path, bundle_dir: &Path) -> Option<PathBuf> {
    let is_valid = |p: &Path| {
        p.join("data.rpf").is_file() && p.join("data/ttdb/ui/ttdb_ui.ttpf").is_file()
    };
    let mut roots = Vec::new();
    let mut push_pair = |p: PathBuf| {
        roots.push(p.clone());
        roots.push(p.join("AMERICAS"));
    };

    if let Some(dir) = suspect_home_of(target_dir).and_then(suspect_game_dir) {
        push_pair(dir);
    }
    for var in ["VITRAINER_GAME_ROOT", "VICTORY_GAME_DIR", "LARP_GAME_DIR", "VODKA_GAME_DIR", "TEQUILA_GAME_DIR"] {
        if let Ok(val) = std::env::var(var) {
            let v = val.trim().trim_matches('"');
            if !v.is_empty() {
                push_pair(PathBuf::from(v));
            }
        }
    }
    if let Ok(exe) = std::env::var("VITRAINER_GAME_EXE") {
        let p = PathBuf::from(exe.trim().trim_matches('"'));
        if let Some(par) = p.parent() {
            push_pair(par.to_path_buf());
        }
    }

    // Runner configs beside TargetDir or parent
    let mut runner_dirs = vec![target_dir.to_path_buf()];
    if let Some(par) = target_dir.parent() {
        runner_dirs.push(par.to_path_buf());
    }
    for rd in &runner_dirs {
        if let Ok(raw) = fs::read_to_string(rd.join("game-dir.txt")) {
            for line in raw.lines() {
                let t = line.trim();
                if !t.is_empty() && !t.starts_with('#') && !t.starts_with(';') {
                    push_pair(PathBuf::from(t));
                    break;
                }
            }
        }
        for cfg in ["victory.toml", "larp.toml", "vodka.toml", "tequila.toml", "whiskey.toml", "options.ini"] {
            if let Ok(raw) = fs::read_to_string(rd.join(cfg)) {
                for line in raw.lines() {
                    if let Some((k, v)) = line.split_once('=') {
                        let kl = k.trim().to_lowercase();
                        if matches!(kl.as_str(), "game_dir" | "gamedir" | "game_root" | "game_path") {
                            let val = v.trim().trim_matches('"').trim_matches('\'');
                            if !val.is_empty() {
                                push_pair(PathBuf::from(val));
                            }
                        }
                    }
                }
            }
        }
    }

    // VODKA / TEQUILA / BBC launcher configs
    if let Ok(ap) = std::env::var("APPDATA") {
        let ap_dir = PathBuf::from(ap);
        for cfg_rel in [
            "app.skuza.vodka\\launcher-config.json",
            "app.tequila.launcher\\launcher-config.json",
        ] {
            if let Ok(raw) = fs::read_to_string(ap_dir.join(cfg_rel)) {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
                    if let Some(gd) = v.pointer("/paths/gameDir").and_then(|x| x.as_str()) {
                        push_pair(PathBuf::from(gd));
                    }
                }
            }
        }
    }
    if let Ok(la) = std::env::var("LOCALAPPDATA") {
        if let Ok(raw) = fs::read_to_string(PathBuf::from(la).join("bbc-mod-manager\\config.json")) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
                if let Some(gd) = v.get("game_dir").and_then(|x| x.as_str()) {
                    push_pair(PathBuf::from(gd));
                }
            }
        }
    }

    // Ancestors of target and bundle
    for origin in [target_dir, bundle_dir] {
        let mut cur = Some(origin);
        for _ in 0..5 {
            if let Some(d) = cur {
                push_pair(d.to_path_buf());
                cur = d.parent();
            }
        }
    }

    for r in &roots {
        if is_valid(r) {
            return Some(r.clone());
        }
    }

    // Fixed drive scan
    for drv in fixed_drives() {
        for rel in [
            "AMERICAS",
            "Games\\Grand Theft Auto VI\\AMERICAS",
            "Games\\Grand Theft Auto VI",
            "Games\\GTA VI\\AMERICAS",
            "Games\\GTA VI",
            "Games\\GTA 6\\AMERICAS",
            "Games\\GTA 6",
            "Grand Theft Auto VI\\AMERICAS",
            "GTA VI\\AMERICAS",
        ] {
            let p = drv.join(rel);
            if is_valid(&p) {
                return Some(p);
            }
        }
        if let Ok(rd) = fs::read_dir(&drv) {
            for e in rd.flatten() {
                let p = e.path();
                if !p.is_dir() {
                    continue;
                }
                let n = e.file_name().to_string_lossy().to_lowercase();
                if n == "americas" || n.contains("gta") || n.contains("grand theft auto") {
                    if is_valid(&p) {
                        return Some(p);
                    }
                    let am = p.join("AMERICAS");
                    if is_valid(&am) {
                        return Some(am);
                    }
                } else if n == "games" || n == "modding" {
                    if let Ok(grd) = fs::read_dir(&p) {
                        for ge in grd.flatten().take(40) {
                            let gp = ge.path();
                            if is_valid(&gp) {
                                return Some(gp);
                            }
                            let am = gp.join("AMERICAS");
                            if is_valid(&am) {
                                return Some(am);
                            }
                        }
                    }
                }
            }
        }
    }
    None
}

pub fn resolve_launch_target(target_dir: &Path, runner_exes: &[String]) -> Option<String> {
    if let Ok(env_t) = std::env::var("VITRAINER_LAUNCH_TARGET") {
        let t = env_t.trim().trim_matches('"');
        if !t.is_empty() {
            let p = if Path::new(t).is_absolute() {
                PathBuf::from(t)
            } else {
                target_dir.join(t)
            };
            if p.is_file() {
                return Some(t.to_string());
            }
        }
    }
    if let Ok(raw) = fs::read_to_string(target_dir.join(MANIFEST_NAME)) {
        if let Ok(m) = serde_json::from_str::<InstallManifest>(&raw) {
            if let Some(t) = m.launch_target {
                let p = if Path::new(&t).is_absolute() {
                    PathBuf::from(&t)
                } else {
                    target_dir.join(&t)
                };
                if p.is_file() {
                    return Some(t);
                }
            }
        }
    }
    if let Some(home) = suspect_home_of(target_dir) {
        return find_suspect_launcher(home).map(|p| p.to_string_lossy().to_string());
    }
    if let Ok(rd) = fs::read_dir(target_dir) {
        let mut launchers: Vec<String> = rd
            .flatten()
            .filter(|e| e.path().is_file())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|n| n.to_lowercase().ends_with("-launcher.exe"))
            .collect();
        launchers.sort();
        if let Some(first) = launchers.into_iter().next() {
            return Some(first);
        }
    }
    // Also check parent folder when installed inside \bin (e.g. LMB\larp-launcher.exe)
    if target_dir
        .file_name()
        .map(|n| n.to_string_lossy().eq_ignore_ascii_case("bin"))
        .unwrap_or(false)
    {
        if let Some(parent) = target_dir.parent() {
            if let Ok(rd) = fs::read_dir(parent) {
                let mut launchers: Vec<PathBuf> = rd
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| {
                        p.is_file()
                            && p.file_name()
                                .map(|n| n.to_string_lossy().to_lowercase().ends_with("-launcher.exe"))
                                .unwrap_or(false)
                    })
                    .collect();
                launchers.sort();
                if let Some(first) = launchers.into_iter().next() {
                    return Some(first.to_string_lossy().to_string());
                }
            }
        }
    }
    for cand in ["series-x.cmd", "series-s.cmd"] {
        if target_dir.join(cand).is_file() {
            return Some(cand.to_string());
        }
    }
    for exe in runner_exes {
        if target_dir.join(exe).is_file() {
            return Some(exe.clone());
        }
    }
    None
}

pub fn install_core(
    bundle_dir: &Path,
    target_dir: &Path,
    optional_mask: u32,
    auto_update: bool,
    create_shortcuts: bool,
    mut progress: impl FnMut(f32, &str),
) -> OperationOutcome {
    let target_dir = normalize_dir(target_dir);
    let (resolved_dir, runner_exes, _) = resolve_subfolder_redirect(&target_dir);
    let target_dir = resolved_dir;

    if !is_bundle_ready(bundle_dir) {
        return OperationOutcome {
            exit_code: 2,
            title: "Bundle files missing".to_string(),
            subtitle: "Required files (xinput1_4.dll / vise_core.dll) were not found next to VITrainer-Setup.exe.".to_string(),
            details: vec!["Extract the full VITrainer ZIP archive to a folder, then run VITrainer-Setup.exe from there.".to_string()],
            target_dir,
            launch_target: None,
            warnings: Vec::new(),
        };
    }

    if runner_exes.is_empty() && is_pure_game_data_folder(&target_dir) {
        return OperationOutcome {
            exit_code: 1,
            title: "Wrong folder selected".to_string(),
            subtitle: "That looks like your GTA VI .rpf game data folder (no runner executable).".to_string(),
            details: vec!["Select your runner folder instead (e.g. LMB\\bin, VODKA, TEQUILA, SUSPECT, or Vesper).".to_string()],
            target_dir,
            launch_target: None,
            warnings: Vec::new(),
        };
    }

    let running = running_runners_in_dir(&target_dir);
    if !running.is_empty() {
        let names: Vec<String> = running.iter().map(|r| r.name.clone()).collect();
        return OperationOutcome {
            exit_code: 3,
            title: "Close your runner first".to_string(),
            subtitle: format!("Files are locked by a running runner: {}", names.join(", ")),
            details: vec!["Close the game and translation layer runner, then click Retry.".to_string()],
            target_dir,
            launch_target: None,
            warnings: Vec::new(),
        };
    }

    let same_folder = normalize_dir(bundle_dir)
        .to_string_lossy()
        .eq_ignore_ascii_case(&target_dir.to_string_lossy());
    let mut journal = InstallJournal::new();
    let mut warnings = Vec::new();
    let mut tracked: BTreeSet<String> = BTreeSet::new();
    let mut new_hashes: BTreeMap<String, String> = BTreeMap::new();

    let run = || -> Result<OperationOutcome, (i32, String)> {
        if !same_folder {
            progress(0.04, "Verifying package SHA-256 checksums...");
            assert_bundle_checksums(bundle_dir, &mut progress).map_err(|e| (1, e))?;
        }

        progress(0.28, "Reading existing installation manifest...");
        let mut record = read_install_record(&target_dir);
        if !same_folder {
            invoke_canonical_migration(&target_dir, &mut journal)
                .map_err(|e| (1, format!("Migration failed: {e}")))?;
        } else if let Ok(listed) = read_bundle_checksums(bundle_dir) {
            for (k, v) in listed {
                record.hashes.insert(k, v);
            }
        }

        if same_folder {
            restore_optional_payload_cache(&target_dir, &record, optional_mask, &mut journal)
                .map_err(|e| (1, format!("Cache restore failed: {e}")))?;
        }
        remove_deselected_optional_files(&target_dir, &record, optional_mask, &mut journal, same_folder)
            .map_err(|e| (1, format!("Cleaning deselected mods failed: {e}")))?;
        if !same_folder && test_optional_mod(optional_mask, 13) && bundle_dir.join("plugins/fumee_drift.asi").is_file() {
            retire_old_tire_smoke(&target_dir, &mut journal)
                .map_err(|e| (1, format!("Replacing the old tire smoke plugin failed: {e}")))?;
        }

        retire_radio_volume_plugin(&target_dir, &mut journal)
            .map_err(|e| (1, format!("Removing the separate Radio Volume plugin failed: {e}")))?;

        progress(0.35, "Installing core runtime & compatibility layer...");
        let bridge_rel = "mods/vitrainer-bootstrap.dll";
        let bridge_src = bundle_dir.join(bridge_rel);
        let mut core_files: Vec<&str> = vec!["vise_core.dll", "ViceHook.dll"];
        let bbc_loader = is_bbc_xinput_loader(&target_dir.join("xinput1_4.dll"));
        if bbc_loader {
            if !bridge_src.is_file() {
                return Err((1, "Missing mods/vitrainer-bootstrap.dll needed for BBC XInput compatibility.".to_string()));
            }
        } else {
            core_files.insert(0, "xinput1_4.dll");
        }

        for dll in &core_files {
            let live = resolve_disabled_rel(&target_dir, dll);
            let dst = target_dir.join(&live);
            let src = bundle_dir.join(dll);
            if !same_folder && dst.is_file() {
                if let (Ok(cur), Ok(src_h)) = (sha256_file(&dst), sha256_file(&src)) {
                    let rec_h = record.hashes.get(&dll.to_lowercase());
                    if cur != src_h && rec_h.map(|h| cur != *h).unwrap_or(true) {
                        let _ = backup_pre_vitrainer(&dst);
                    }
                }
            }
            if !same_folder {
                journal
                    .write_file(&src, &dst)
                    .map_err(|e| (3, format!("Could not write {live}: {e}")))?;
            }
            if same_folder && !record.hashes.contains_key(&dll.to_lowercase()) {
                continue;
            }
            tracked.insert((*dll).to_string());
            let hash = if same_folder {
                record.hashes.get(&dll.to_lowercase()).cloned().unwrap_or_default()
            } else {
                sha256_file(&src).map_err(|e| (1, format!("Hash failed for {dll}: {e}")))?
            };
            new_hashes.insert((*dll).to_string(), hash);
        }
        let has_xinput_bak = target_dir.join("xinput1_4.dll.pre-vitrainer.bak").is_file();

        let src_bundle_manifest = bundle_dir.join("vise-bundle.json");
        if src_bundle_manifest.is_file() {
            let dst_bm = target_dir.join("vise-bundle.json");
            if !same_folder {
                journal
                    .write_file(&src_bundle_manifest, &dst_bm)
                    .map_err(|e| (1, format!("Could not write vise-bundle.json: {e}")))?;
            }
            tracked.insert("vise-bundle.json".to_string());
            if let Ok(h) = sha256_file(&src_bundle_manifest) {
                new_hashes.insert("vise-bundle.json".to_string(), h);
            }
        }

        // vise.ini (preserve existing)
        let target_ini = target_dir.join("vise.ini");
        if target_ini.is_file() {
            if let Some(h) = record.hashes.get("vise.ini") {
                new_hashes.insert("vise.ini".to_string(), h.clone());
                tracked.insert("vise.ini".to_string());
            }
        } else {
            let ini_text = fs::read_to_string(bundle_dir.join("vise.ini"))
                .unwrap_or_else(|_| DEFAULT_VITRAINER_INI.to_string());
            journal
                .write_text(&ini_text, &target_ini)
                .map_err(|e| (1, format!("Could not create vise.ini: {e}")))?;
            if let Ok(h) = sha256_file(&target_ini) {
                new_hashes.insert("vise.ini".to_string(), h);
                tracked.insert("vise.ini".to_string());
            }
        }

        progress(0.46, "Installing build profiles...");
        copy_dir_tracked(
            &bundle_dir.join("profiles"),
            &target_dir,
            "profiles",
            &mut tracked,
            same_folder,
            &record.hashes,
            &mut new_hashes,
            &mut journal,
            false,
            optional_mask,
            &mut warnings,
        )
        .map_err(|e| (1, format!("Installing profiles/ failed: {e}")))?;

        progress(0.56, "Installing trainer & optional plugins...");
        let existing_fp_active = target_dir.join("plugins/NativeFirstPerson.asi").is_file();
        let fp_gate = target_dir.join("plugins/VITrainer-NativeFirstPerson.ini");
        let had_fp_gate = fp_gate.is_file();
        let plugins_count = copy_dir_tracked(
            &bundle_dir.join("plugins"),
            &target_dir,
            "plugins",
            &mut tracked,
            same_folder,
            &record.hashes,
            &mut new_hashes,
            &mut journal,
            true,
            optional_mask,
            &mut warnings,
        )
        .map_err(|e| (1, format!("Installing plugins/ failed: {e}")))?;

        if !same_folder && test_optional_mod(optional_mask, 8) && fp_gate.is_file() {
            let raw = fs::read_to_string(&fp_gate).unwrap_or_default();
            let mut live_val = "0".to_string();
            for line in raw.lines() {
                if let Some((k, v)) = line.split_once('=') {
                    let kl = k.trim().to_lowercase();
                    let vl = v.trim().to_lowercase();
                    if kl == "live_enabled" && matches!(vl.as_str(), "0" | "1" | "true" | "false") {
                        live_val = vl;
                        break;
                    }
                    if had_fp_gate && kl == "enabled" && matches!(vl.as_str(), "0" | "1" | "true" | "false") {
                        live_val = vl;
                    }
                }
            }
            if existing_fp_active && !had_fp_gate {
                live_val = "1".to_string();
            }
            let fp_text = format!("[VITrainer]\r\nenabled=1\r\nlive_enabled={live_val}\r\n");
            journal
                .write_text(&fp_text, &fp_gate)
                .map_err(|e| (1, format!("Could not update NativeFirstPerson gate: {e}")))?;
            if let Ok(h) = sha256_file(&fp_gate) {
                new_hashes.insert("plugins/VITrainer-NativeFirstPerson.ini".to_string(), h);
            }
        }

        if !same_folder && test_optional_mod(optional_mask, 10) {
            let mt_path = target_dir.join("plugins/ManualTransmission.ini");
            if mt_path.is_file() {
                if let Ok(mt) = fs::read_to_string(&mt_path) {
                    if !mt.contains("; VITrainer controller defaults v2.4.9")
                        && mt.contains("shift_up = X")
                        && mt.contains("shift_down = B")
                    {
                        let updated = format!(
                            "; VITrainer controller defaults v2.4.9\r\n{}",
                            mt.replace("shift_up = X", "shift_up = B").replace("shift_down = B", "shift_down = X")
                        );
                        journal
                            .write_text(&updated, &mt_path)
                            .map_err(|e| (1, format!("Could not update ManualTransmission.ini: {e}")))?;
                        if let Ok(h) = sha256_file(&mt_path) {
                            new_hashes.insert("plugins/ManualTransmission.ini".to_string(), h);
                        }
                    }
                }
            }
        }

        progress(0.68, "Installing Luau scripts & extensions...");
        copy_dir_tracked(
            &bundle_dir.join("scripts"),
            &target_dir,
            "scripts",
            &mut tracked,
            same_folder,
            &record.hashes,
            &mut new_hashes,
            &mut journal,
            false,
            optional_mask,
            &mut warnings,
        )
        .map_err(|e| (1, format!("Installing scripts/ failed: {e}")))?;

        // Clean up retired starters & superseded phone_mods.luau
        for (active, moved) in [
            ("plugins/hello.asi", "plugins/.disabled/hello.asi"),
            ("scripts/vise_trainer.luau", "scripts/examples/vise_trainer.luau"),
            ("scripts/reminder.luau", "scripts/examples/reminder.luau"),
        ] {
            let old_f = target_dir.join(active);
            let moved_f = target_dir.join(moved);
            let user_added = record.found && !record.files.iter().any(|x| x.eq_ignore_ascii_case(active));
            if !same_folder && !user_added && old_f.is_file() && moved_f.is_file() {
                let _ = journal.retire_file(&old_f);
            }
        }
        let legacy_phone = target_dir.join("scripts/phone_mods.luau");
        if legacy_phone.is_file() {
            let _ = journal.retire_file(&legacy_phone);
        }

        progress(0.76, "Installing companion tools...");
        if bundle_dir.join("tools").is_dir() {
            copy_dir_tracked(
                &bundle_dir.join("tools"),
                &target_dir,
                "tools",
                &mut tracked,
                same_folder,
                &record.hashes,
                &mut new_hashes,
                &mut journal,
                true,
                optional_mask,
                &mut warnings,
            )
            .map_err(|e| (1, format!("Installing tools/ failed: {e}")))?;
        }

        progress(0.82, "Preparing mods/ and compatibility bootstrap...");
        fs::create_dir_all(target_dir.join("mods/stream"))
            .map_err(|e| (1, format!("Could not create mods/stream: {e}")))?;
        if bridge_src.is_file() {
            let bridge_dst = target_dir.join(resolve_disabled_rel(&target_dir, bridge_rel));
            let src_hash = sha256_file(&bridge_src).map_err(|e| (1, e.to_string()))?;
            if !same_folder {
                if bridge_dst.is_file() {
                    if let Ok(cur) = sha256_file(&bridge_dst) {
                        let rec = record.hashes.get(bridge_rel);
                        if cur != src_hash && rec.map(|h| cur != *h).unwrap_or(true) {
                            return Err((
                                1,
                                format!("The folder already contains a different {bridge_rel}. Left in place."),
                            ));
                        }
                    }
                }
                journal
                    .write_file(&bridge_src, &bridge_dst)
                    .map_err(|e| (1, format!("Could not install {bridge_rel}: {e}")))?;
            }
            new_hashes.insert(bridge_rel.to_string(), src_hash);
            tracked.insert(bridge_rel.to_string());
        }

        let wardrobe_rel = "mods/car_wardrobe.dll";
        let wardrobe_src = bundle_dir.join(wardrobe_rel);
        if test_optional_mod(optional_mask, 7) && wardrobe_src.is_file() {
            let wardrobe_dst = target_dir.join(wardrobe_rel);
            let w_hash = sha256_file(&wardrobe_src).map_err(|e| (1, e.to_string()))?;
            if !same_folder {
                if wardrobe_dst.is_file()
                    && sha256_file(&wardrobe_dst).map(|h| h != w_hash).unwrap_or(false)
                {
                    let _ = backup_pre_vitrainer(&wardrobe_dst);
                }
                journal
                    .write_file(&wardrobe_src, &wardrobe_dst)
                    .map_err(|e| (1, format!("Could not install {wardrobe_rel}: {e}")))?;
            }
            tracked.insert(wardrobe_rel.to_string());
            new_hashes.insert(wardrobe_rel.to_string(), w_hash);
        }

        for (rel, fallback) in [
            ("mods/README.txt", DEFAULT_MODS_README),
            ("mods/stream/README.txt", DEFAULT_STREAM_README),
        ] {
            let dst = target_dir.join(rel);
            let src = bundle_dir.join(rel);
            if dst.is_file() {
                if let Some(h) = record.hashes.get(&rel.to_lowercase()) {
                    new_hashes.insert(rel.to_string(), h.clone());
                    tracked.insert(rel.to_string());
                }
            } else {
                if src.is_file() {
                    journal.write_file(&src, &dst).map_err(|e| (1, e.to_string()))?;
                } else {
                    journal.write_text(fallback, &dst).map_err(|e| (1, e.to_string()))?;
                }
                if let Ok(h) = sha256_file(&dst) {
                    new_hashes.insert(rel.to_string(), h);
                    tracked.insert(rel.to_string());
                }
            }
        }

        // Body studio starter presets migration + seeding
        let bundle_presets = bundle_dir.join("plugins/body_studio/presets");
        if test_optional_mod(optional_mask, 4) && bundle_presets.is_dir() {
            let dst_body = target_dir.join("plugins/body_studio");
            let dst_presets = dst_body.join("presets");
            let _ = fs::create_dir_all(&dst_presets);
            let legacy_body = target_dir.join("mods/body_studio");
            if legacy_body.is_dir() {
                for cfg in ["assignments.json", "garment_refit.json", "live_preview.json"] {
                    let s = legacy_body.join(cfg);
                    let d = dst_body.join(cfg);
                    if s.is_file() {
                        if !d.is_file() {
                            let _ = fs::copy(&s, &d);
                        }
                        let _ = fs::remove_file(&s);
                    }
                }
                let legacy_presets = legacy_body.join("presets");
                if legacy_presets.is_dir() {
                    if let Ok(rd) = fs::read_dir(&legacy_presets) {
                        for lf in rd.flatten() {
                            let lp = lf.path();
                            if lp.is_file() {
                                let d = dst_presets.join(lf.file_name());
                                if !d.is_file() {
                                    let _ = fs::copy(&lp, &d);
                                }
                                let _ = fs::remove_file(&lp);
                            }
                        }
                    }
                    let _ = fs::remove_dir(&legacy_presets);
                }
                let _ = fs::remove_dir(&legacy_body);
            }
            if let Ok(rd) = fs::read_dir(&bundle_presets) {
                for pf in rd.flatten() {
                    let p = pf.path();
                    if !p.is_file() {
                        continue;
                    }
                    let name = pf.file_name().to_string_lossy().to_string();
                    if !name.to_lowercase().ends_with(".json") {
                        continue;
                    }
                    let rel = format!("plugins/body_studio/presets/{name}");
                    let dst = dst_presets.join(&name);
                    if dst.is_file() {
                        if let Some(h) = record.hashes.get(&rel.to_lowercase()) {
                            new_hashes.insert(rel.clone(), h.clone());
                        }
                    } else {
                        if !same_folder {
                            journal.write_file(&p, &dst).map_err(|e| (1, e.to_string()))?;
                        }
                        if let Ok(h) = sha256_file(&p) {
                            new_hashes.insert(rel.clone(), h);
                        }
                    }
                    tracked.insert(rel);
                }
            }
        }

        // Write optional mods selection mask
        let opt_path = target_dir.join(OPTIONAL_SELECTION_REL);
        journal
            .write_text(&optional_selection_text(optional_mask), &opt_path)
            .map_err(|e| (1, format!("Could not write optional mods selection: {e}")))?;
        tracked.insert(OPTIONAL_SELECTION_REL.to_string());
        if let Ok(h) = sha256_file(&opt_path) {
            new_hashes.insert(OPTIONAL_SELECTION_REL.to_string(), h);
        }

        // SUSPECT tells mods nothing of the game's folder that they all know how to read: this file does.
        if let Some(game) = suspect_home_of(&target_dir).and_then(suspect_game_dir) {
            let rel = "game-dir.txt";
            let file = target_dir.join(rel);
            journal
                .write_text(&format!("{}\n", game.display()), &file)
                .map_err(|e| (1, format!("Could not write {rel}: {e}")))?;
            tracked.insert(rel.to_string());
            if let Ok(h) = sha256_file(&file) {
                new_hashes.insert(rel.to_string(), h);
            }
        }

        // Auto-update launch helper (silent zero-console Launch-VITrainer.exe + legacy cmd)
        let launch_target = resolve_launch_target(&target_dir, &runner_exes);
        if auto_update {
            let exe_self = std::env::current_exe().map_err(|e| (1, e.to_string()))?;
            let updater_dst = target_dir.join("tools/VITrainer-Update.exe");
            let launch_exe_dst = target_dir.join("Launch-VITrainer.exe");
            journal
                .write_file(&exe_self, &updater_dst)
                .map_err(|e| (1, format!("Could not install update helper: {e}")))?;
            journal
                .write_file(&exe_self, &launch_exe_dst)
                .map_err(|e| (1, format!("Could not install Launch-VITrainer.exe: {e}")))?;
            let launch_cmd = "@echo off\r\nstart \"\" \"%~dp0tools\\VITrainer-Update.exe\" /launch \"%~dp0.\"\r\nexit /b 0\r\n";
            let launch_dst = target_dir.join("Launch-VITrainer.cmd");
            journal
                .write_text(launch_cmd, &launch_dst)
                .map_err(|e| (1, format!("Could not create Launch-VITrainer.cmd: {e}")))?;
            for rel in ["Launch-VITrainer.cmd", "Launch-VITrainer.exe", "tools/VITrainer-Update.exe"] {
                tracked.insert(rel.to_string());
                if let Ok(h) = sha256_file(&target_dir.join(rel)) {
                    new_hashes.insert(rel.to_string(), h);
                }
            }
        } else {
            for rel in ["Launch-VITrainer.cmd", "Launch-VITrainer.exe", "tools/VITrainer-Update.cmd", "tools/VITrainer-Update.exe"] {
                let old = target_dir.join(rel);
                if old.is_file() {
                    if let (Ok(cur), Some(rec)) = (sha256_file(&old), record.hashes.get(&rel.to_lowercase())) {
                        if cur == *rec {
                            let _ = journal.retire_file(&old);
                        }
                    }
                }
            }
        }

        // Showroom cache (silent, non-fatal)
        let showroom_exe = target_dir.join("tools/VITrainer-Showroom.exe");
        if showroom_exe.is_file() {
            progress(0.89, "Preparing vehicle showroom previews...");
            if let Some(game_root) = find_game_root_for_showroom(&target_dir, bundle_dir) {
                let cache = target_dir.join("tools/showroom");
                let res = Command::new(&showroom_exe)
                    .arg(&game_root)
                    .arg(&cache)
                    .creation_flags(CREATE_NO_WINDOW)
                    .status();
                if !res.map(|s| s.success()).unwrap_or(false) {
                    warnings.push("Showroom cache could not be prepared (menu still works normally).".to_string());
                }
            } else {
                warnings.push("Game assets (data.rpf) not auto-detected for showroom previews.".to_string());
            }
        }

        let old_shortcuts = read_recorded_shortcut_paths(&target_dir);
        let mut created_shortcuts: Vec<String> = Vec::new();
        if create_shortcuts {
            let short_name = runner_short_name(&target_dir);
            let shortcut_target = if auto_update && target_dir.join("Launch-VITrainer.exe").is_file() {
                target_dir.join("Launch-VITrainer.exe")
            } else if let Some(ref lt) = launch_target {
                let p = PathBuf::from(lt);
                if p.is_absolute() { p } else { target_dir.join(p) }
            } else {
                target_dir.join("Launch-VITrainer.exe")
            };
            let icon_exe = if target_dir.join("Launch-VITrainer.exe").is_file() {
                target_dir.join("Launch-VITrainer.exe")
            } else if let Ok(self_exe) = std::env::current_exe() {
                self_exe
            } else {
                shortcut_target.clone()
            };
            if shortcut_target.is_file() {
                progress(0.94, "Creating Desktop & Start Menu shortcuts...");
                created_shortcuts = create_desktop_and_start_shortcuts(
                    &target_dir,
                    &shortcut_target,
                    &icon_exe,
                    &short_name,
                    auto_update,
                );
                // Remove any stale shortcut paths from a renamed folder
                for old in &old_shortcuts {
                    if !created_shortcuts.iter().any(|c| c.eq_ignore_ascii_case(old)) {
                        let _ = fs::remove_file(old);
                    }
                }
            }
        } else if !old_shortcuts.is_empty() {
            remove_shortcuts(&old_shortcuts);
        }

        progress(0.96, "Saving install manifest...");
        let bundle_name = bundle_dir
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "VITrainer".to_string());
        let manifest = InstallManifest {
            schema: "vitrainer.installer_manifest.v1".to_string(),
            installed_at_utc: utc_timestamp_iso(),
            bundle_name,
            optional_mod_mask: Some(optional_mask),
            auto_update: Some(auto_update),
            create_shortcuts: Some(create_shortcuts),
            shortcut_paths: created_shortcuts.clone(),
            launch_target: launch_target.clone(),
            runner_exes: runner_exes.clone(),
            backed_up_existing_xinput: has_xinput_bak,
            installed_files: tracked.into_iter().collect(),
            file_hashes: new_hashes,
        };
        let manifest_json = serde_json::to_string_pretty(&manifest)
            .map_err(|e| (1, format!("Manifest serialize failed: {e}")))?
            + "\n";
        journal
            .write_text(&manifest_json, &target_dir.join(MANIFEST_NAME))
            .map_err(|e| (1, format!("Could not write manifest: {e}")))?;

        journal.commit();
        progress(1.0, "VITrainer is ready!");

        let selected_count = (0..OPTIONAL_MODS.len()).filter(|&i| test_optional_mod(optional_mask, i)).count();
        let launch_path = launch_target.as_ref().map(|lt| {
            let p = PathBuf::from(lt);
            if p.is_absolute() { p } else { target_dir.join(p) }
        });
        let mut details = vec![
            format!("Folder: {}", target_dir.display()),
            format!("Plugins installed: {}  ·  Optional mods: {}/{}", plugins_count, selected_count, OPTIONAL_MODS.len()),
            "Press F4 or RB + D-pad Left in-game to open VITrainer.".to_string(),
        ];
        if bbc_loader {
            details.push("BBC Mod Manager XInput loader preserved (compatibility bootstrap active).".to_string());
        }
        if !created_shortcuts.is_empty() {
            let short_name = runner_short_name(&target_dir);
            details.push(format!("Shortcuts created: \"VITrainer - {short_name}\" on Desktop & Start Menu."));
        }
        Ok(OperationOutcome {
            exit_code: 0,
            title: "VITrainer is ready".to_string(),
            subtitle: format!("VITrainer v{APP_VERSION} installed cleanly into your runner."),
            details,
            target_dir: target_dir.clone(),
            launch_target: launch_path,
            warnings: warnings.clone(),
        })
    };

    match run() {
        Ok(outcome) => outcome,
        Err((code, msg)) => {
            journal.rollback();
            OperationOutcome {
                exit_code: code,
                title: "Installation failed".to_string(),
                subtitle: msg,
                details: vec!["All partial changes were rolled back cleanly.".to_string()],
                target_dir,
                launch_target: None,
                warnings,
            }
        }
    }
}

pub fn uninstall_optional_mods(
    bundle_dir: &Path,
    target_dir: &Path,
    remove_mask: u32,
    mut progress: impl FnMut(f32, &str),
) -> OperationOutcome {
    let target_dir = normalize_dir(target_dir);
    let (target_dir, _, _) = resolve_subfolder_redirect(&target_dir);

    let running = running_runners_in_dir(&target_dir);
    if !running.is_empty() {
        return OperationOutcome {
            exit_code: 3,
            title: "Close your runner first".to_string(),
            subtitle: "Your runner is currently running from this folder.".to_string(),
            details: vec!["Close the game and runner, then retry.".to_string()],
            target_dir,
            launch_target: None,
            warnings: Vec::new(),
        };
    }

    let record = read_install_record(&target_dir);
    if !record.found {
        return OperationOutcome {
            exit_code: 4,
            title: "Nothing to remove".to_string(),
            subtitle: "No VITrainer install manifest was found in this folder.".to_string(),
            details: vec!["Independent mods were left untouched.".to_string()],
            target_dir,
            launch_target: None,
            warnings: Vec::new(),
        };
    }

    let previous = read_optional_mod_mask(&target_dir);
    let keep_mask = previous & (OPTIONAL_ALL ^ remove_mask);
    let same_folder = normalize_dir(bundle_dir)
        .to_string_lossy()
        .eq_ignore_ascii_case(&target_dir.to_string_lossy());
    let mut journal = InstallJournal::new();

    progress(0.3, "Removing deselected optional mods...");
    if let Err(e) = remove_deselected_optional_files(&target_dir, &record, keep_mask, &mut journal, same_folder) {
        journal.rollback();
        return OperationOutcome {
            exit_code: 1,
            title: "Removal failed".to_string(),
            subtitle: e.to_string(),
            details: vec!["All changes were rolled back.".to_string()],
            target_dir,
            launch_target: None,
            warnings: Vec::new(),
        };
    }

    progress(0.75, "Updating selection manifest...");
    let opt_path = target_dir.join(OPTIONAL_SELECTION_REL);
    if let Err(e) = journal.write_text(&optional_selection_text(keep_mask), &opt_path) {
        journal.rollback();
        return OperationOutcome {
            exit_code: 1,
            title: "Removal failed".to_string(),
            subtitle: e.to_string(),
            details: vec![],
            target_dir,
            launch_target: None,
            warnings: Vec::new(),
        };
    }

    let manifest_path = target_dir.join(MANIFEST_NAME);
    let mut manifest = fs::read_to_string(&manifest_path)
        .ok()
        .and_then(|s| serde_json::from_str::<InstallManifest>(&s).ok())
        .unwrap_or_default();
    manifest.schema = "vitrainer.installer_manifest.v1".to_string();
    manifest.optional_mod_mask = Some(keep_mask);
    manifest
        .installed_files
        .retain(|f| optional_payload_selected(f, keep_mask));
    if !manifest
        .installed_files
        .iter()
        .any(|f| f.eq_ignore_ascii_case(OPTIONAL_SELECTION_REL))
    {
        manifest.installed_files.push(OPTIONAL_SELECTION_REL.to_string());
    }
    manifest.file_hashes.retain(|k, _| optional_payload_selected(k, keep_mask));
    if let Ok(h) = sha256_file(&opt_path) {
        manifest.file_hashes.insert(OPTIONAL_SELECTION_REL.to_string(), h);
    }
    if let Ok(json) = serde_json::to_string_pretty(&manifest) {
        let _ = journal.write_text(&(json + "\n"), &manifest_path);
    }

    journal.commit();
    progress(1.0, "Optional mods updated!");

    let remaining = (0..OPTIONAL_MODS.len()).filter(|&i| test_optional_mod(keep_mask, i)).count();
    OperationOutcome {
        exit_code: 0,
        title: "Extra mods removed".to_string(),
        subtitle: "VITrainer, its script extender, and saved settings remain installed.".to_string(),
        details: vec![
            format!("Folder: {}", target_dir.display()),
            format!("Remaining optional mods: {remaining}/{}", OPTIONAL_MODS.len()),
        ],
        target_dir,
        launch_target: None,
        warnings: Vec::new(),
    }
}

pub fn uninstall_core(
    bundle_dir: &Path,
    target_dir: &Path,
    mut progress: impl FnMut(f32, &str),
) -> OperationOutcome {
    let target_dir = normalize_dir(target_dir);
    let (target_dir, _, _) = resolve_subfolder_redirect(&target_dir);

    let running = running_runners_in_dir(&target_dir);
    if !running.is_empty() {
        return OperationOutcome {
            exit_code: 3,
            title: "Close your runner first".to_string(),
            subtitle: "Close the running game/runner before uninstalling.".to_string(),
            details: vec![],
            target_dir,
            launch_target: None,
            warnings: Vec::new(),
        };
    }

    progress(0.15, "Scanning installed VITrainer files...");
    let record = read_install_record(&target_dir);
    let mut candidates: BTreeSet<String> = BTreeSet::new();
    for f in &record.files {
        candidates.insert(f.replace('\\', "/"));
    }
    for kf in [
        "xinput1_4.dll",
        "vise_core.dll",
        "ViceHook.dll",
        "vise-bundle.json",
        "vise.ini",
        "vitrainer.log",
        "profiles/1.0.2.1.json",
        "profiles/1.0.2.1-tequila-native.json",
        "profiles/natives.1.0.2.1.json",
        "profiles/natives.example.json",
        "profiles/schema.json",
        "plugins/hello.asi",
        "plugins/.disabled/hello.asi",
        "plugins/vise-luau.asi",
        "plugins/vise-menu.asi",
        "plugins/vise-vfs.asi",
        "plugins/vise-mnk.asi",
        "scripts/reminder.luau",
        "scripts/vise_trainer.luau",
        "mods/README.txt",
        "mods/stream/README.txt",
        "mods/vitrainer-bootstrap.dll",
        "tools/vise-manage.py",
        "tools/vise-manage.ps1",
        "tools/vise-manage.sh",
        "Launch-VITrainer.cmd",
        "Launch-VITrainer.exe",
        "tools/VITrainer-Update.cmd",
        "tools/VITrainer-Update.exe",
    ] {
        candidates.insert(kf.to_string());
    }

    let same_folder = normalize_dir(bundle_dir)
        .to_string_lossy()
        .eq_ignore_ascii_case(&target_dir.to_string_lossy());
    let mut to_remove = Vec::new();
    let mut keep_proxy = false;

    for rel in candidates {
        if !is_managed_payload(&rel) {
            continue;
        }
        let rl = rel.to_lowercase();
        if rl == "sdl3.dll" || rl == "vise.ini.bak" || is_preserved_plugin_file(&rel) {
            continue;
        }
        let live_rel = resolve_disabled_rel(&target_dir, &rel);
        let full = target_dir.join(&live_rel);
        if !full.is_file() {
            continue;
        }
        let recorded = record.hashes.get(&rl);
        if (rl == "vise.ini" || rl.starts_with("mods/"))
            && recorded.map(|h| sha256_file(&full).map(|c| c != *h).unwrap_or(true)).unwrap_or(true)
        {
            continue;
        }
        if rl.starts_with("scripts/")
            || rl.starts_with("plugins/")
            || rl.starts_with("tools/")
            || rl.starts_with("profiles/")
            || rl == "vise_core.dll"
            || rl == "vise-bundle.json"
        {
            let Ok(cur) = sha256_file(&full) else { continue };
            let mut matched = recorded.map(|h| *h == cur).unwrap_or(false);
            if !matched && recorded.is_none() && !same_folder {
                let b_path = bundle_dir.join(&rel);
                if b_path.is_file() && sha256_file(&b_path).map(|h| h == cur).unwrap_or(false) {
                    matched = true;
                }
            }
            if !matched {
                continue;
            }
        }
        if rl == "xinput1_4.dll" {
            let Ok(cur) = sha256_file(&full) else { continue };
            let matches_rec = recorded.map(|h| *h == cur).unwrap_or(false);
            let matches_bundle = !same_folder
                && bundle_dir.join("xinput1_4.dll").is_file()
                && sha256_file(&bundle_dir.join("xinput1_4.dll")).map(|h| h == cur).unwrap_or(false);
            if !matches_rec && !matches_bundle {
                keep_proxy = true;
                continue;
            }
        }
        to_remove.push(live_rel);
    }

    let manifest_path = target_dir.join(MANIFEST_NAME);
    let xinput_bak = target_dir.join("xinput1_4.dll.pre-vitrainer.bak");
    if to_remove.is_empty() && !manifest_path.is_file() && !record.has_cli && !xinput_bak.is_file() {
        return OperationOutcome {
            exit_code: 4,
            title: "Nothing to uninstall".to_string(),
            subtitle: "No VITrainer files were found in this folder.".to_string(),
            details: vec![format!("Checked: {}", target_dir.display())],
            target_dir,
            launch_target: None,
            warnings: Vec::new(),
        };
    }

    let total = to_remove.len().max(1);
    let mut removed = 0usize;
    for (i, rel) in to_remove.iter().enumerate() {
        if i % 15 == 0 {
            progress(0.25 + 0.60 * (i as f32 / total as f32), &format!("Removing files ({}/{})...", i + 1, total));
        }
        let full = target_dir.join(rel);
        if full.is_file() {
            if let Err(e) = fs::remove_file(&full) {
                return OperationOutcome {
                    exit_code: 1,
                    title: "Uninstall error".to_string(),
                    subtitle: format!("Could not remove {rel}: {e}"),
                    details: vec!["Make sure your runner is closed and try again.".to_string()],
                    target_dir,
                    launch_target: None,
                    warnings: Vec::new(),
                };
            }
            removed += 1;
        }
    }
    let recorded_shortcuts = read_recorded_shortcut_paths(&target_dir);
    let _ = fs::remove_file(&manifest_path);
    if record.has_cli {
        let _ = fs::remove_file(target_dir.join(CLI_MANIFEST_NAME));
    }
    if !recorded_shortcuts.is_empty() {
        remove_shortcuts(&recorded_shortcuts);
    }

    progress(0.90, "Restoring backups & cleaning empty folders...");
    let mut restored_xinput = false;
    if !keep_proxy && xinput_bak.is_file() {
        let dst = target_dir.join("xinput1_4.dll");
        let _ = fs::remove_file(&dst);
        if fs::rename(&xinput_bak, &dst).is_ok() {
            restored_xinput = true;
        }
    }

    for d in [
        "mods/stream",
        "mods",
        "scripts/lib",
        "scripts/examples",
        "scripts",
        "plugins",
        "profiles",
        "tools",
    ] {
        let p = target_dir.join(d);
        if p.is_dir() {
            let _ = fs::remove_dir(&p); // only succeeds if empty
        }
    }

    progress(1.0, "VITrainer removed cleanly!");
    let mut details = vec![
        format!("Folder: {}", target_dir.display()),
        format!("Removed {removed} VITrainer-managed file(s)."),
        "Your runner executable, SDL3.dll, game saves, and custom mods were left untouched.".to_string(),
    ];
    if restored_xinput {
        details.push("Restored your previous xinput1_4.dll from backup.".to_string());
    }
    OperationOutcome {
        exit_code: 0,
        title: "VITrainer was removed".to_string(),
        subtitle: "Clean uninstallation completed.".to_string(),
        details,
        target_dir,
        launch_target: None,
        warnings: Vec::new(),
    }
}

pub fn launch_runner_exe(target_dir: &Path) -> Result<(), String> {
    let (_, exes, _) = resolve_subfolder_redirect(target_dir);
    let lt = resolve_launch_target(target_dir, &exes)
        .ok_or_else(|| "No runner executable found in this folder.".to_string())?;
    let full = if Path::new(&lt).is_absolute() {
        PathBuf::from(&lt)
    } else {
        target_dir.join(&lt)
    };
    let work_dir = full.parent().unwrap_or(target_dir);
    let ext = full.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
    if ext == "cmd" || ext == "bat" {
        Command::new("cmd.exe")
            .args(["/C", &full.to_string_lossy()])
            .current_dir(work_dir)
            .spawn()
            .map_err(|e| e.to_string())?;
    } else {
        Command::new(&full)
            .current_dir(work_dir)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

// ============================================================================
// Native Desktop & Start Menu shortcuts (COM IShellLinkW + IPersistFile)
// ============================================================================

fn known_folder_path(folder_id: &GUID) -> Option<PathBuf> {
    unsafe {
        let mut raw: *mut u16 = null_mut();
        if SHGetKnownFolderPath(folder_id, 0, null_mut(), &mut raw) != 0 || raw.is_null() {
            return None;
        }
        let mut len = 0usize;
        while *raw.add(len) != 0 {
            len += 1;
        }
        let slice = std::slice::from_raw_parts(raw, len);
        let path = PathBuf::from(String::from_utf16_lossy(slice));
        CoTaskMemFree(raw as *const c_void);
        Some(path)
    }
}

fn to_wide_z(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn create_lnk_file(
    lnk_path: &Path,
    target_exe: &Path,
    work_dir: &Path,
    icon_exe: &Path,
    description: &str,
) -> Result<(), String> {
    const CLSID_SHELL_LINK: GUID = GUID::from_u128(0x00021401_0000_0000_C000_000000000046);
    const IID_ISHELL_LINK_W: GUID = GUID::from_u128(0x000214F9_0000_0000_C000_000000000046);
    const IID_IPERSIST_FILE: GUID = GUID::from_u128(0x0000010B_0000_0000_C000_000000000046);

    type QueryInterfaceFn = unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> i32;
    type ReleaseFn = unsafe extern "system" fn(*mut c_void) -> u32;
    type SetStrFn = unsafe extern "system" fn(*mut c_void, *const u16) -> i32;
    type SetIconFn = unsafe extern "system" fn(*mut c_void, *const u16, i32) -> i32;
    type SaveFn = unsafe extern "system" fn(*mut c_void, *const u16, i32) -> i32;

    if let Some(parent) = lnk_path.parent() {
        let _ = fs::create_dir_all(parent);
    }

    unsafe {
        let hr_init = CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
        let did_init = hr_init == 0 || hr_init == 1;

        let mut sl_ptr: *mut c_void = null_mut();
        let hr_create = CoCreateInstance(
            &CLSID_SHELL_LINK,
            null_mut(),
            CLSCTX_INPROC_SERVER,
            &IID_ISHELL_LINK_W,
            &mut sl_ptr,
        );
        if hr_create < 0 || sl_ptr.is_null() {
            if did_init {
                CoUninitialize();
            }
            return Err(format!("CoCreateInstance(IShellLinkW) failed (0x{:08X})", hr_create as u32));
        }

        let vtbl = *(sl_ptr as *const *const usize);
        let qi: QueryInterfaceFn = std::mem::transmute(*vtbl.add(0));
        let sl_release: ReleaseFn = std::mem::transmute(*vtbl.add(2));
        let set_desc: SetStrFn = std::mem::transmute(*vtbl.add(7));
        let set_work: SetStrFn = std::mem::transmute(*vtbl.add(9));
        let set_icon: SetIconFn = std::mem::transmute(*vtbl.add(17));
        let set_path: SetStrFn = std::mem::transmute(*vtbl.add(20));

        let target_w = to_wide_z(&target_exe.to_string_lossy());
        let work_w = to_wide_z(&work_dir.to_string_lossy());
        let icon_w = to_wide_z(&icon_exe.to_string_lossy());
        let desc_w = to_wide_z(description);

        let _ = set_path(sl_ptr, target_w.as_ptr());
        let _ = set_work(sl_ptr, work_w.as_ptr());
        let _ = set_icon(sl_ptr, icon_w.as_ptr(), 0);
        let _ = set_desc(sl_ptr, desc_w.as_ptr());

        let mut pf_ptr: *mut c_void = null_mut();
        let hr_qi = qi(sl_ptr, &IID_IPERSIST_FILE, &mut pf_ptr);
        let save_res = if hr_qi >= 0 && !pf_ptr.is_null() {
            let pf_vtbl = *(pf_ptr as *const *const usize);
            let pf_release: ReleaseFn = std::mem::transmute(*pf_vtbl.add(2));
            let pf_save: SaveFn = std::mem::transmute(*pf_vtbl.add(6));
            let lnk_w = to_wide_z(&lnk_path.to_string_lossy());
            let hr_save = pf_save(pf_ptr, lnk_w.as_ptr(), 1);
            pf_release(pf_ptr);
            if hr_save >= 0 {
                Ok(())
            } else {
                Err(format!("IPersistFile::Save failed (0x{:08X})", hr_save as u32))
            }
        } else {
            Err(format!("QueryInterface(IPersistFile) failed (0x{:08X})", hr_qi as u32))
        };

        sl_release(sl_ptr);
        if did_init {
            CoUninitialize();
        }
        save_res
    }
}

fn sanitize_shortcut_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') { '_' } else { c })
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "Runner".to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn create_desktop_and_start_shortcuts(
    target_dir: &Path,
    target_exe: &Path,
    icon_exe: &Path,
    runner_label: &str,
    auto_update: bool,
) -> Vec<String> {
    let mut created = Vec::new();
    let safe_label = sanitize_shortcut_name(runner_label);
    let file_name = format!("VITrainer - {safe_label}.lnk");
    let work_dir = target_exe.parent().unwrap_or(target_dir);
    let desc = if auto_update {
        format!("Launch {safe_label} with VITrainer (checks for updates before launch)")
    } else {
        format!("Launch {safe_label} with VITrainer")
    };

    if let Some(desktop) = known_folder_path(&FOLDERID_Desktop) {
        let lnk = desktop.join(&file_name);
        if create_lnk_file(&lnk, target_exe, work_dir, icon_exe, &desc).is_ok() {
            created.push(lnk.to_string_lossy().to_string());
        }
    }
    if let Some(programs) = known_folder_path(&FOLDERID_Programs) {
        let start_dir = programs.join("VITrainer");
        let lnk = start_dir.join(&file_name);
        if create_lnk_file(&lnk, target_exe, work_dir, icon_exe, &desc).is_ok() {
            created.push(lnk.to_string_lossy().to_string());
        }
    }
    created
}

pub fn remove_shortcuts(paths: &[String]) {
    for p in paths {
        let path = Path::new(p);
        let _ = fs::remove_file(path);
        if let Some(parent) = path.parent() {
            if parent
                .file_name()
                .and_then(|s| s.to_str())
                .map(|s| s.eq_ignore_ascii_case("VITrainer"))
                .unwrap_or(false)
            {
                let _ = fs::remove_dir(parent); // only removes if empty
            }
        }
    }
}

// ============================================================================
// Verify installed files (SHA-256) & Open Logs for bug reports
// ============================================================================

pub fn verify_install(target_dir: &Path, mut progress: impl FnMut(f32, &str)) -> OperationOutcome {
    let target_dir = normalize_dir(target_dir);
    let (target_dir, _, _) = resolve_subfolder_redirect(&target_dir);
    progress(0.08, "Reading install manifest...");

    let manifest_path = target_dir.join(MANIFEST_NAME);
    let Ok(raw) = fs::read_to_string(&manifest_path) else {
        return OperationOutcome {
            exit_code: 2,
            title: "No VITrainer manifest found".to_string(),
            subtitle: "Install VITrainer into this folder first to enable SHA-256 verification.".to_string(),
            details: vec![format!("Folder: {}", target_dir.display())],
            target_dir,
            launch_target: None,
            warnings: Vec::new(),
        };
    };
    let Ok(manifest) = serde_json::from_str::<InstallManifest>(&raw) else {
        return OperationOutcome {
            exit_code: 2,
            title: "Corrupted install manifest".to_string(),
            subtitle: "Could not parse .vitrainer-install-manifest.json — run Repair / Update.".to_string(),
            details: vec![format!("Folder: {}", target_dir.display())],
            target_dir,
            launch_target: None,
            warnings: Vec::new(),
        };
    };

    let entries: Vec<(String, String)> = manifest
        .file_hashes
        .into_iter()
        .filter(|(rel, _)| !is_preserved_plugin_file(rel))
        .collect();
    let total = entries.len().max(1);
    let mut verified = 0usize;
    let mut missing: Vec<String> = Vec::new();
    let mut mismatched: Vec<String> = Vec::new();

    for (i, (rel, expected)) in entries.iter().enumerate() {
        if i % 10 == 0 {
            progress(
                0.12 + 0.85 * (i as f32 / total as f32),
                &format!("Verifying SHA-256 ({}/{})...", i + 1, entries.len()),
            );
        }
        let full = target_dir.join(rel);
        if !full.is_file() {
            // Check .disabled variant for optional mods
            if !target_dir.join(format!("{rel}.disabled")).is_file() {
                missing.push(rel.clone());
            } else {
                verified += 1;
            }
            continue;
        }
        match sha256_file(&full) {
            Ok(actual) if actual.eq_ignore_ascii_case(expected) => verified += 1,
            Ok(_) => mismatched.push(rel.clone()),
            Err(_) => mismatched.push(rel.clone()),
        }
    }

    progress(1.0, "Verification complete");
    if missing.is_empty() && mismatched.is_empty() {
        OperationOutcome {
            exit_code: 0,
            title: "All files verified".to_string(),
            subtitle: format!("Verified {verified}/{} VITrainer files — every SHA-256 matches.", entries.len()),
            details: vec![
                format!("Folder: {}", target_dir.display()),
                "No corrupted or missing files detected.".to_string(),
            ],
            target_dir,
            launch_target: None,
            warnings: Vec::new(),
        }
    } else {
        let mut details = vec![format!(
            "Checked {} files: {} OK · {} missing · {} modified/corrupted",
            entries.len(),
            verified,
            missing.len(),
            mismatched.len()
        )];
        for m in missing.iter().take(3) {
            details.push(format!("Missing: {m}"));
        }
        for c in mismatched.iter().take(3) {
            details.push(format!("Mismatch: {c}"));
        }
        OperationOutcome {
            exit_code: 10, // distinct code so UI offers one-click "Repair Now"
            title: "Files need repair".to_string(),
            subtitle: format!(
                "{} missing and {} mismatched file(s) detected.",
                missing.len(),
                mismatched.len()
            ),
            details,
            target_dir,
            launch_target: None,
            warnings: vec!["Click \"Repair now\" below to restore every mismatched or missing file cleanly.".to_string()],
        }
    }
}

#[allow(dead_code)]
pub fn open_logs_in_explorer(target_dir: &Path) -> Result<String, String> {
    let target_dir = normalize_dir(target_dir);
    let (target_dir, _, _) = resolve_subfolder_redirect(&target_dir);
    let candidates = [
        target_dir.join("VITrainer.log"),
        target_dir.join("vise.log"),
        target_dir.join("VITrainer-Diagnostics.log"),
        target_dir.join("logs").join("vitrainer-bbc.log"),
    ];
    if let Some(log_file) = candidates.into_iter().find(|p| p.is_file()) {
        // Explorer requires `/select,` OUTSIDE quotes and the spaced path INSIDE quotes (`raw_arg`);
        // normal `.arg()` quotes the whole string, causing Explorer to fall back to Documents.
        let path_str = log_file.to_string_lossy();
        let clean = path_str.strip_prefix(r"\\?\").unwrap_or(&path_str);
        let _ = Command::new("explorer.exe")
            .raw_arg(format!("/select,\"{clean}\""))
            .spawn();
        let name = log_file
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("VITrainer.log");
        Ok(format!("Opened {name} in Explorer"))
    } else if target_dir.is_dir() {
        let path_str = target_dir.to_string_lossy();
        let clean = path_str.strip_prefix(r"\\?\").unwrap_or(&path_str);
        let _ = Command::new("explorer.exe")
            .raw_arg(format!("\"{clean}\""))
            .spawn();
        Ok("Opened runner folder (no log created yet)".to_string())
    } else {
        Err("Select a valid runner folder first.".to_string())
    }
}

/// Copies UTF-8 text to the Windows clipboard (`CF_UNICODETEXT`).
pub fn copy_text_to_clipboard(text: &str) -> bool {
    const CF_UNICODETEXT: u32 = 13;
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = wide.len() * std::mem::size_of::<u16>();
    unsafe {
        if OpenClipboard(null_mut()) == 0 {
            return false;
        }
        EmptyClipboard();
        let hmem = GlobalAlloc(GMEM_MOVEABLE, bytes);
        if hmem.is_null() {
            CloseClipboard();
            return false;
        }
        let dst = GlobalLock(hmem) as *mut u16;
        if dst.is_null() {
            CloseClipboard();
            return false;
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), dst, wide.len());
        GlobalUnlock(hmem);
        let ok = !SetClipboardData(CF_UNICODETEXT, hmem).is_null();
        CloseClipboard();
        ok
    }
}

fn wrap_log_line(prefix: &str, text: &str, max_chars: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::from(prefix);
    let cont_prefix = "  ";
    for word in text.split_whitespace() {
        if current.chars().count() + word.chars().count() + 1 > max_chars && current.trim() != prefix.trim() {
            out.push(current);
            current = format!("{cont_prefix}{word}");
        } else {
            if !current.is_empty() && !current.ends_with(' ') {
                current.push(' ');
            }
            current.push_str(word);
        }
    }
    if !current.trim().is_empty() {
        out.push(current);
    }
    out
}

fn push_wrapped(entries: &mut Vec<LogEntry>, tone: LogTone, prefix: &str, text: &str) {
    for line in wrap_log_line(prefix, text, 76) {
        entries.push(LogEntry { tone, text: line });
    }
}

/// Reads `vise.log` (or `VITrainer.log` fallback) from the selected runner and organizes it
/// into clean, color-coded diagnostic sections for the in-app log viewer.
pub fn load_organized_vise_log(target_dir: &Path) -> OrganizedLog {
    let target_dir = normalize_dir(target_dir);
    let (target_dir, _, _) = resolve_subfolder_redirect(&target_dir);
    let short_name = runner_short_name(&target_dir);

    let candidates = [
        ("vise.log", target_dir.join("vise.log")),
        ("VITrainer.log", target_dir.join("VITrainer.log")),
        ("VITrainer-Diagnostics.log", target_dir.join("VITrainer-Diagnostics.log")),
    ];
    let found = candidates.into_iter().find(|(_, p)| p.is_file());
    let Some((file_name, log_path)) = found else {
        return OrganizedLog {
            title: format!("{short_name} — Session Log"),
            subtitle: format!("No vise.log found yet in {}", target_dir.display()),
            entries: vec![
                LogEntry { tone: LogTone::Header, text: "No Log File Yet".to_string() },
                LogEntry {
                    tone: LogTone::Normal,
                    text: "• Launch the game once with VITrainer installed to generate vise.log.".to_string(),
                },
                LogEntry {
                    tone: LogTone::Dim,
                    text: format!("  Expected location: {}", target_dir.join("vise.log").display()),
                },
            ],
            raw_text: String::new(),
        };
    };

    let raw = fs::read_to_string(&log_path).unwrap_or_default();
    let lines: Vec<&str> = raw.lines().filter(|l| !l.trim().is_empty()).collect();

    let mut vise_ver = String::new();
    let mut game_build = String::new();
    let mut trainer_ver = String::new();
    let mut bbc_status = String::new();
    let mut plugin_summary = String::new();

    let mut errors: Vec<String> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    let mut perf_hitches: usize = 0;
    let mut plugins: Vec<String> = Vec::new();
    let mut scripts: Vec<String> = Vec::new();
    let mut vitrainer_events: Vec<String> = Vec::new();
    let mut recent: Vec<(LogTone, String)> = Vec::new();

    for &line in &lines {
        let trimmed = line.trim();
        let (level, body) = if let Some(rest) = trimmed.strip_prefix("[ERROR]") {
            ("ERROR", rest.trim())
        } else if let Some(rest) = trimmed.strip_prefix("[WARN]") {
            ("WARN", rest.trim())
        } else if let Some(rest) = trimmed.strip_prefix("[INFO]") {
            ("INFO", rest.trim())
        } else {
            ("INFO", trimmed)
        };

        // Strip inner VITrainer timestamp like `[    36.775]` for readability
        let clean_body = if body.starts_with('[') {
            if let Some(end) = body.find(']') {
                let inside = body[1..end].trim();
                if inside.chars().all(|c| c.is_ascii_digit() || c == '.') && !inside.is_empty() {
                    body[end + 1..].trim()
                } else {
                    body
                }
            } else {
                body
            }
        } else {
            body
        };

        if vise_ver.is_empty() && clean_body.contains("vise_core bootstrap started") {
            if let Some(pos) = clean_body.find("version=") {
                let tail = &clean_body[pos + 8..];
                vise_ver = tail.split([';', ' ']).next().unwrap_or("").to_string();
            }
        }
        if game_build.is_empty() && clean_body.contains("matched target image:") {
            if let Some(pos) = clean_body.find("build='") {
                let tail = &clean_body[pos + 7..];
                game_build = tail.split('\'').next().unwrap_or("").to_string();
            }
        }
        if trainer_ver.is_empty() && clean_body.contains("VITrainer:") && clean_body.contains("loaded") {
            trainer_ver = clean_body.replace("VITrainer:", "").trim().to_string();
        }
        if clean_body.starts_with("bbc compat:") {
            bbc_status = clean_body.trim_start_matches("bbc compat:").trim().to_string();
        }
        if clean_body.starts_with("plugin directory load complete:") {
            plugin_summary = clean_body.trim_start_matches("plugin directory load complete:").trim().to_string();
        }

        if level == "ERROR" {
            errors.push(clean_body.to_string());
        } else if level == "WARN" {
            if clean_body.starts_with("perf hitch:") {
                perf_hitches += 1;
            } else if !clean_body.starts_with("game ui atlas:")
                && !clean_body.starts_with("game ui picture:")
                && !clean_body.starts_with("game ui phone:")
            {
                warnings.push(clean_body.to_string());
            }
        }

        if let Some(rest) = clean_body.strip_prefix("loaded plugin '") {
            if let Some(name) = rest.strip_suffix('\'') {
                plugins.push(name.to_string());
            }
        } else if clean_body.contains(": loaded") && !clean_body.contains("menu: movie loaded") {
            scripts.push(clean_body.to_string());
        } else if clean_body.starts_with("vitrainer_phone_folder:") {
            scripts.push(clean_body.to_string());
        }

        if clean_body.starts_with("character swap: on,")
            || clean_body.starts_with("Combat music:")
            || clean_body.starts_with("bbc_mods:")
            || clean_body.starts_with("engine swap:")
            || clean_body.starts_with("Opened VITrainer GitHub")
            || clean_body.starts_with("DX12 ImGui overlay")
            || clean_body.starts_with("VITrainer: linked into the game")
        {
            vitrainer_events.push(clean_body.to_string());
        }

        // Filter repetitive telemetry/input chatter out of the Recent Activity timeline
        let is_noise = clean_body.starts_with("script ticks:")
            || clean_body.starts_with("pad: menu buttons from")
            || clean_body.starts_with("the cheat-input handler also ran on")
            || clean_body.starts_with("menu: 2")
            || clean_body.starts_with("menu: the movie applied the look")
            || clean_body.starts_with("menu: style applied")
            || clean_body.starts_with("VISE::_")
            || clean_body.starts_with("action `")
            || clean_body.starts_with("perf hitch:");
        if !is_noise {
            let tone = match level {
                "ERROR" => LogTone::Error,
                "WARN" => LogTone::Warn,
                _ if clean_body.contains("ready") || clean_body.contains("loaded") || clean_body.contains("OK") => LogTone::Ok,
                _ => LogTone::Normal,
            };
            recent.push((tone, clean_body.to_string()));
        }
    }

    let mut entries: Vec<LogEntry> = Vec::new();

    // 1. Session Summary
    entries.push(LogEntry { tone: LogTone::Header, text: "Session Overview".to_string() });
    let build_str = if game_build.is_empty() { "Unknown".to_string() } else { format!("GTA VI {game_build}") };
    let vise_str = if vise_ver.is_empty() { "VISE Core".to_string() } else { format!("VISE Core v{vise_ver}") };
    entries.push(LogEntry {
        tone: LogTone::Normal,
        text: format!("• Runner: {short_name}  ·  {vise_str}  ·  {build_str}"),
    });
    if !trainer_ver.is_empty() {
        push_wrapped(&mut entries, LogTone::Ok, "•", &trainer_ver);
    }
    if !plugin_summary.is_empty() {
        entries.push(LogEntry {
            tone: LogTone::Ok,
            text: format!("• Plugins: {plugin_summary}"),
        });
    }
    if !bbc_status.is_empty() {
        push_wrapped(&mut entries, LogTone::Normal, "• BBC:", &bbc_status);
    }
    let health_tone = if !errors.is_empty() {
        LogTone::Error
    } else if !warnings.is_empty() {
        LogTone::Warn
    } else {
        LogTone::Ok
    };
    let hitch_note = if perf_hitches > 0 {
        format!("  ·  {perf_hitches} frame hitch notice(s)")
    } else {
        String::new()
    };
    entries.push(LogEntry {
        tone: health_tone,
        text: format!(
            "• Health: {} error(s)  ·  {} warning(s){hitch_note}  ({} total lines)",
            errors.len(),
            warnings.len(),
            lines.len()
        ),
    });

    // 2. Errors & Warnings (surfaced right at top!)
    if !errors.is_empty() || !warnings.is_empty() {
        entries.push(LogEntry { tone: LogTone::Normal, text: String::new() });
        entries.push(LogEntry { tone: LogTone::Header, text: "Errors & Warnings".to_string() });
        for e in errors.iter().take(15) {
            push_wrapped(&mut entries, LogTone::Error, "✖", e);
        }
        for w in warnings.iter().take(15) {
            push_wrapped(&mut entries, LogTone::Warn, "!", w);
        }
    }

    // 3. Loaded Plugins & Scripts
    if !plugins.is_empty() || !scripts.is_empty() {
        entries.push(LogEntry { tone: LogTone::Normal, text: String::new() });
        entries.push(LogEntry {
            tone: LogTone::Header,
            text: format!("Loaded Plugins & Scripts ({})", plugins.len() + scripts.len()),
        });
        if !plugins.is_empty() {
            push_wrapped(&mut entries, LogTone::Ok, "• Plugins:", &plugins.join(", "));
        }
        for s in scripts.iter().take(12) {
            push_wrapped(&mut entries, LogTone::Normal, "•", s);
        }
    }

    // 4. VITrainer Key Features
    if !vitrainer_events.is_empty() {
        entries.push(LogEntry { tone: LogTone::Normal, text: String::new() });
        entries.push(LogEntry { tone: LogTone::Header, text: "VITrainer Runtime".to_string() });
        for ev in vitrainer_events.iter().take(16) {
            push_wrapped(&mut entries, LogTone::Normal, "•", ev);
        }
    }

    // 5. Recent Activity
    entries.push(LogEntry { tone: LogTone::Normal, text: String::new() });
    entries.push(LogEntry { tone: LogTone::Header, text: "Recent Activity".to_string() });
    let start = recent.len().saturating_sub(35);
    for (tone, msg) in recent.iter().skip(start) {
        push_wrapped(&mut entries, *tone, "•", msg);
    }

    let size_kb = raw.len() as f64 / 1024.0;
    OrganizedLog {
        title: format!("{short_name} — {file_name}"),
        subtitle: format!("{:.1} KB  ·  {} lines organized for quick reading  ·  Scroll with wheel or arrows", size_kb, lines.len()),
        entries,
        raw_text: raw,
    }
}

/// Formats an install/update/verify/uninstall activity transcript for the in-app "Show Log" viewer.
pub fn build_operation_log(
    operation_title: &str,
    outcome: &OperationOutcome,
    steps: &[(f32, String)],
    total_secs: f32,
) -> OrganizedLog {
    let short_name = runner_short_name(&outcome.target_dir);
    let mut entries: Vec<LogEntry> = Vec::new();
    let mut raw_lines: Vec<String> = Vec::new();

    entries.push(LogEntry { tone: LogTone::Header, text: "Operation Summary".to_string() });
    let status_tone = if outcome.exit_code == 0 { LogTone::Ok } else { LogTone::Error };
    let status_lbl = if outcome.exit_code == 0 { "Completed successfully" } else { "Completed with issues" };
    let line1 = format!("{status_lbl} in {total_secs:.2}s  ·  Target: {short_name}");
    entries.push(LogEntry { tone: status_tone, text: format!("• {line1}") });
    raw_lines.push(format!("[SUMMARY] {operation_title} — {line1}"));
    push_wrapped(&mut entries, LogTone::Normal, "•", &outcome.subtitle);
    raw_lines.push(format!("[STATUS] {}", outcome.subtitle));
    for d in &outcome.details {
        push_wrapped(&mut entries, LogTone::Normal, "•", d);
        raw_lines.push(format!("[DETAIL] {d}"));
    }

    if !outcome.warnings.is_empty() {
        entries.push(LogEntry { tone: LogTone::Normal, text: String::new() });
        entries.push(LogEntry { tone: LogTone::Header, text: "Warnings & Notes".to_string() });
        for w in &outcome.warnings {
            push_wrapped(&mut entries, LogTone::Warn, "!", w);
            raw_lines.push(format!("[WARN] {w}"));
        }
    }

    entries.push(LogEntry { tone: LogTone::Normal, text: String::new() });
    entries.push(LogEntry { tone: LogTone::Header, text: "Activity Timeline".to_string() });
    for (ts, msg) in steps {
        let tone = if msg.to_lowercase().contains("fail") || msg.to_lowercase().contains("error") {
            LogTone::Error
        } else if msg.to_lowercase().contains("ready") || msg.to_lowercase().contains("complete") || msg.to_lowercase().contains("removed cleanly") {
            LogTone::Ok
        } else {
            LogTone::Normal
        };
        let formatted = format!("[{ts:5.2}s]  {msg}");
        push_wrapped(&mut entries, tone, "•", &formatted);
        raw_lines.push(formatted);
    }

    OrganizedLog {
        title: format!("{operation_title} — Log"),
        subtitle: format!(
            "{} step(s) recorded  ·  {:.2}s elapsed  ·  Scroll with wheel or arrows",
            steps.len(),
            total_secs
        ),
        entries,
        raw_text: raw_lines.join("\r\n"),
    }
}

/// Reads local release notes fallback if GitHub is unreachable or not fetched yet.
pub fn read_local_changelog_text(bundle_dir: &Path) -> Option<String> {
    for rel in ["CHANGELOG.md", "docs/CHANGELOG.md", "RELEASE_NOTES.md"] {
        let p = bundle_dir.join(rel);
        if let Ok(text) = fs::read_to_string(p) {
            if !text.trim().is_empty() {
                return Some(text);
            }
        }
    }
    None
}

pub fn utc_timestamp_iso() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // Civil date from Unix days (Howard Hinnant algorithm)
    let days = (secs / 86400) as i64;
    let rem = secs % 86400;
    let h = rem / 3600;
    let m = (rem % 3600) / 60;
    let s = rem % 60;
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 };
    let yr = if mo <= 2 { y + 1 } else { y };
    format!("{yr:04}-{mo:02}-{d:02}T{h:02}:{m:02}:{s:02}Z")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn optional_selection() {
        assert_eq!(OPTIONAL_ALL, 65535);
        let had = OPTIONAL_ONCE_BUILT_IN;
        // Saved by an older Setup.
        assert_eq!(parse_optional_selection("[VITrainer]\r\nmask=8191\r\n"), OPTIONAL_ALL);
        assert_eq!(parse_optional_selection("[VITrainer]\r\nmask=2433\r\n"), 2433 | had);
        assert_eq!(parse_optional_selection("mask=0"), had);
        assert_eq!(parse_optional_selection("mask=8191\nmask2=1"), OPTIONAL_ALL);
        assert_eq!(parse_optional_selection("mask=9000"), 0);
        assert_eq!(parse_optional_selection("mask=bad"), 0);
        // Everything but the tire smoke stays that way.
        assert_eq!(parse_optional_selection("mask=8191\nmask2=0"), 8191 | had);
        for mask in [0, 1, 8191, 8192, 8193, 16383, 1 << 14, 1 << 15, OPTIONAL_ALL] {
            assert_eq!(parse_optional_selection(&optional_selection_text(mask)), mask);
        }
        assert_eq!(parse_optional_mod_mask("14"), Some(8192));
        assert_eq!(parse_optional_mod_mask("15,16"), Some(had));
        assert_eq!(parse_optional_mod_mask("17"), None);
    }

    #[test]
    fn separate_radio_volume_plugin_goes() {
        let root = std::env::temp_dir().join(format!("vitrainer-radio-{}", unique_suffix()));
        let mods = root.join("mods");
        fs::create_dir_all(&mods).unwrap();
        let ours = b"MZ...[Radio Volume] ready...";
        for name in ["RadioVolume.asi", "RadioVolume (1).asi"] {
            fs::write(mods.join(name), ours).unwrap();
        }
        // Someone else's plugin of the same name, and other files, stay.
        fs::write(mods.join("RadioVolumeControl.asi"), b"MZ another one").unwrap();
        fs::write(mods.join("ViceLua.asi"), ours).unwrap();
        let mut journal = InstallJournal::new();
        retire_radio_volume_plugin(&root, &mut journal).unwrap();
        journal.commit();
        let mut left: Vec<String> = fs::read_dir(&mods).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        left.sort();
        assert_eq!(left, ["RadioVolumeControl.asi", "ViceLua.asi"]);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn suspect_folders_lead_to_its_mods() {
        let base = normalize_dir(&std::env::temp_dir()).join(format!("vitrainer-suspect-{}", unique_id()));
        let home = base.join("Suspect");
        let version = home.join("versions").join("v3.2.1");
        for exe in [version.join("suspect-classic.exe"), home.join("native").join("suspect-native.exe")] {
            fs::create_dir_all(exe.parent().unwrap()).unwrap();
            fs::write(exe, b"x").unwrap();
        }
        fs::create_dir_all(home.join("launcher")).unwrap();
        let config = serde_json::json!({ "game_dir": base.to_string_lossy() }).to_string();
        fs::write(home.join("launcher").join("config.json"), config).unwrap();
        let mods = home.join("mods");
        for picked in [home.clone(), version.clone(), home.join("native"), mods.clone(), home.join("launcher")] {
            let (dir, exes, _) = resolve_subfolder_redirect(&picked);
            assert_eq!(dir, normalize_dir(&mods), "{}", picked.display());
            assert_eq!(exes, ["Suspect-Launcher.exe"]);
        }
        assert_eq!(runner_short_name(&mods), "SUSPECT");
        assert_eq!(suspect_game_dir(&home), Some(base.clone()));
        assert!(running_runners_in_dir(&mods).is_empty());

        // Other runners keep their own folders.
        let other = base.join("TEQUILA");
        fs::create_dir_all(other.join("native")).unwrap();
        fs::write(other.join("tequila.exe"), b"x").unwrap();
        assert_eq!(resolve_subfolder_redirect(&other).0, normalize_dir(&other));
        assert_eq!(resolve_subfolder_redirect(&other.join("native")).0, normalize_dir(&other));
        assert_eq!(runner_short_name(&other), "TEQUILA");
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn tire_smoke_files() {
        for rel in ["plugins/fumee_drift.asi", "plugins/fumee_drift.ini"] {
            assert!(is_managed_payload(rel), "{rel}");
            assert_eq!(optional_payload_row(rel), Some(13), "{rel}");
        }
        assert!(is_preserved_plugin_file("plugins/fumee_drift.ini"));
        assert_eq!(optional_payload_row("plugins/fumee_drift_1.asi"), None);
    }
}
