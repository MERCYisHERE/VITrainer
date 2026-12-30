use crate::models::{
    env_value, is_accepted_bundle_schema, EnvMap, InstalledBundle, LaunchTarget, RunnerInstall,
    ViseError, ViseResult,
};
mod game;
mod launch;
use launch::*;
pub(crate) use launch::configured_data_dir;
pub use game::{discover_installs, valid_game_dir};
use game::*;
use sha2::{Digest, Sha256};
use std::collections::{HashSet, VecDeque};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[cfg(windows)]
use std::os::windows::fs::MetadataExt;
#[cfg(windows)]
use std::os::windows::process::CommandExt;

pub const MANIFEST_FILE_NAME: &str = "vise-bundle.json";
pub const VISE_INI_NAME: &str = "vise.ini";
pub const VISE_LOG_NAME: &str = "vise.log";
pub const CORE_LIBRARY_NAME: &str = "vise_core.dll";
pub const PROXY_ENABLED_NAME: &str = "xinput1_4.dll";
pub const PROXY_DISABLED_NAME: &str = "xinput1_4.dll.off";

/// Files that indicate a folder already hosts (part of) a VISE installation.
const VISE_MARKER_FILES: &[&str] = &[
    PROXY_ENABLED_NAME,
    PROXY_DISABLED_NAME,
    CORE_LIBRARY_NAME,
    MANIFEST_FILE_NAME,
    VISE_INI_NAME,
];

/// Runner executable patterns (lower-case globs), mirrored 1-to-1 from runners.py.
const RUNNER_EXE_PATTERNS: &[&str] = &[
    "larp*.exe",
    "cointosser*.exe",
    "larpsandwich*.exe",
    "lmb*.exe",
    "larpmorebetter*.exe",
    "cnf*.exe",
    "inevitable*.exe",
    "fidelity-hustler*.exe",
    "cnf-larp*.exe",
    "aura*.exe",
    "scarlett*.exe",
    "thanos*.exe",
    "kittygasm*.exe",
    "dilih*.exe",
    "jaxe*.exe",
    "sousa*.exe",
    "vodka*.exe",
    "tequila*.exe",
    "gimzzy*.exe",
    "gimmzy*.exe",
    "minixs*.exe",
    "minivi*.exe",
    "darner*.exe",
    "suspect-native.exe",
    "anachronic.exe",
    "victory*.exe",
    "oceandrive*.exe",
    "revictory*.exe",
    "nvictory*.exe",
    "bandaid.exe",
    "clancy.exe",
    "ctavi.exe",
    "darlinglucia.exe",
    "fatality.exe",
    "flint-vi*.exe",
    "justcity.exe",
    "kestrel-next.exe",
    "kovak.exe",
    "leila.exe",
    "leonida.exe",
    "palmline.exe",
    "pengvin*.exe",
    "port.exe",
    "ravana.exe",
    "revive-runtime.exe",
    "sixmoon.exe",
    "vivid.exe",
    "xcl.exe",
    "whiskey.exe",
    "vice-tay.exe",
    "vesper*.exe",
    "foxhound.exe",
    "ditto.exe",
    "xmem.exe",
    "xmem-win.exe",
    "hustler*.exe",
    "vice.exe",
    "vibox.exe",
    "vibox-*.exe",
    "yotikz.exe",
    "yotikz-*.exe",
    "dagorhir*.exe",
    "off-record.exe",
    "ghostx-engine.exe",
    "shadder-v10-engine.exe",
    "vcrr*.exe",
    "jhx.exe",
    "legend-fac.exe",
    "legend*.exe",
    "larp-viking*.exe",
    "viking-engine.exe",
    "sludgemu.exe",
    "jbox.exe",
    "leonida larp city.exe",
];

/// Root GUI shells that sit above bin/, Larp/bin/, runtime/bin/, engine/, or runtime/.
const GUI_WRAPPER_EXE_PATTERNS: &[&str] = &[
    "bandaid.exe",
    "ryuki.exe",
    "dilih-stable.exe",
    "dilih*.exe",
    "gimzzylarp*.exe",
    "gimmzylarp*.exe",
    "goldenhour*.exe",
    "darp.exe",
    "delusion*.exe",
    "classy.exe",
    "kxr.exe",
    "nerr.exe",
    "unvitect.exe",
    "yotikz.exe",
    "cnf - inevitable build.exe",
    "larpslop.exe",
    "vibox.exe",
    "anachronic.exe",
    "larpsandwich.exe",
];

/// Names that match the patterns above but are not runnable game runners.
const NON_RUNNER_EXE_PATTERNS: &[&str] = &[
    "*setup*",
    "*install*",
    "unins*",
    "*crash*",
    "*updat*",
    "*launcher*",
    "*helper*",
    "kelvaroq*",
    "coroq*",
    "vc_redist*",
    "build-script-*",
    "game_*",
    "gta6",
    "gtavi",
    "ignition",
    "xsemu",
    "revive",
    "larpgpufixer",
    "shadermaker*",
    "packtool*",
    "dxc",
    "cargo",
    "rustc",
    "*trainer*",
    "probe",
    "larp-pack",
    "larp-convert",
    "larp-baker",
    "larp-shader-baker",
    "darner-native",
    "make-pack",
    "sixm-server*",
    "buildengine*",
    "play-series-*",
    "play-ps5-*",
    "quicksilver*",
    // Tequila's native\tequila-native.exe starts its optional native version; tequila.exe is the runner.
    "tequila-native*",
];

/// Subfolders an external runner folder may use for the actual runner directory.
const OBVIOUS_RUNNER_SUBDIRS: &[&[&str]] = &[
    &["bin"],
    &["Larp", "bin"],
    &["runtime", "bin"],
    &["native"],
    &["amd"],
    &["engine"],
    &["runtime"],
    &["target", "release"],
    &["vesper"],
    &["LARPSLOP"],
];

const LAUNCH_CMD_NAMES: &[&str] = &["play.cmd", "start.cmd"];
const SECONDARY_CMD_NAMES: &[&str] = &[
    "jaxe launcher.cmd",
    "launcher.cmd",
    "series-x.cmd",
    "series-s.cmd",
];
const SECONDARY_PS1_NAMES: &[&str] = &["play.ps1", "start.ps1", "launch.ps1"];
const GAME_DIR_FILES: &[&str] = &["game-dir.txt", "game-folder.txt", "play.txt"];

const CURATED_GUI_EXES: &[&str] = &[
    "larpslop.exe",
    "larp-launcher.exe",
    "vespera-launcher.exe",
    "vesperlauncher.exe",
    "funk-launcher.exe",
    "jhxlauncher.exe",
    "off-record-launcher.exe",
    "sas-launcher.exe",
    "ghostx-launcher.exe",
    "triple-j launcher.exe",
    "jaxe launcher.exe",
    "yotikz-launcher.exe",
    "yotikz.exe",
    "jbox-launcher.exe",
    "vikit-launcher.exe",
    "dilih-stable.exe",
    "gimzzylarp.exe",
    "gimmzylarp.exe",
    "goldenhour.exe",
    "darp.exe",
    "delusion.exe",
    "classy.exe",
    "kxr.exe",
    "nerr.exe",
    "ryuki.exe",
    "bandaid.exe",
    "unvitect.exe",
    "cnf - inevitable build.exe",
    "leonida larp city.exe",
    "anachronic.exe",
    "larpsandwich.exe",
];

const CLI_RUN_EXES: &[&str] = &["larp.exe", "off-record.exe", "vcrr.exe"];
const NESTED_HOST_DIR_NAMES: &[&str] = &["bin", "engine", "runtime", "native", "amd"];

const LMB_NATIVE_DLLS: &[&str] = &[
    "lmb_native.dll",
    "larp_native.dll",
    "larpmorebetter_native.dll",
    "lmb_game.dll",
    "larp_game.dll",
];
const NATIVE_MODE_DLLS: &[&str] = &["hustler_game.dll", "darner_native.dll", "suspect_native.dll", "render.pack"];
const NATIVE_MODE_LAUNCHERS: &[&str] = &["PLAY.cmd", "START.cmd", "MAKE.cmd"];
const KELVAROQ_HOOK_NAME: &str = "vise_kelvaroq_hook.dll";
const COROQ_MARKER_DLLS: &[&str] = &["coroq_simd.dll"];

const VODKA_PATH_KEYS: &[&str] = &[
    "larpExe",
    "larp_exe",
    "vodkaExe",
    "vodka_exe",
    "exePath",
    "exe_path",
];

const VIKIT_TOP_KEYS: &[&str] = &[
    "victory_path",
    "victoryPath",
    "runtime_path",
    "runtimePath",
    "larp_exe",
    "larpExe",
];
const VIKIT_COLLECTION_KEYS: &[&str] = &[
    "runtimes",
    "runtime_profiles",
    "runtimeProfiles",
    "profiles",
    "games",
];
const VIKIT_ITEM_KEYS: &[&str] = &[
    "path",
    "exe",
    "exe_path",
    "exePath",
    "victory_path",
    "victoryPath",
    "runtime_path",
    "runtimePath",
];

/// Ordered launcher prefix table: more-specific prefixes MUST precede shorter ones they shadow.
const KNOWN_LAUNCHERS: &[(&str, &str)] = &[
    ("americaslauncher", "AmericasLauncher"),
    ("ignition", "Ignition"),
    ("xsemu", "XSEmu"),
    ("vilauncher", "VILauncher"),
    ("vicelauncher", "ViceLauncher"),
    ("larp-more-better", "LMB"),
    ("larp more better", "LMB"),
    ("larplauncher", "LarpLauncher"),
    ("larp-launcher", "LarpLauncher"),
    ("darner", "Darner"),
    ("suspect", "Suspect"),
    ("larpsandwich", "LarpSandwich"),
    ("larpslop", "LARPSLOP"),
    ("larp-lite", "Larp-Lite"),
    ("larp-zer0", "Larp-Zer0"),
    ("larp-winner", "Larp-Winner"),
    ("larp-frontier", "Larp-Frontier"),
    ("larp-battlemage", "Larp-Battlemage"),
    ("larp-dilih", "DILIH"),
    ("fidelity-hustler", "Fidelity-Hustler"),
    ("fidelity", "Fidelity"),
    ("anachronic", "Anachronic"),
    ("hustler", "Hustler"),
    ("cointosser", "CoinTosser"),
    ("lmb", "LMB"),
    ("larpmorebetter", "LMB"),
    ("cnf-kittygasm", "KittyGasm"),
    ("cnf", "CNF"),
    ("inevitable", "Inevitable"),
    ("kittygasm", "KittyGasm"),
    ("pengvin", "PengVIn"),
    ("vibox", "VIBox"),
    ("bandaid", "Bandaid"),
    ("jaxe", "Jaxe"),
    ("rodrion", "Rodrion"),
    ("ryuki", "Ryuki"),
    ("jordsplayset", "Jord's Playset"),
    ("delusion", "Delusion"),
    ("sludgemu", "sludgemu"),
    ("vespera", "Vespera"),
    ("vesper", "Vesper"),
    ("larpcity", "LarpCity"),
    ("vcrr", "VCRR"),
    ("jhx", "JHX"),
    ("dilih", "DILIH"),
    ("gimzzy", "GimzzyLarp"),
    ("gimmzy", "GimzzyLarp"),
    ("goldenhour", "Golden Hour"),
    ("golden-hour", "Golden Hour"),
    ("jbox", "J-Box"),
    ("j-box", "J-Box"),
    ("darp", "Darp"),
    ("legend", "Legend"),
    ("funk", "FUNK"),
    ("leonida", "Leonida"),
    ("yotikz", "Yotikz"),
    ("dagorhir", "Dagorhir"),
    ("sas", "SAS"),
    ("kxr", "KXR"),
    ("nerr", "Nerr"),
    ("sacirema", "Sacirema"),
    ("triple-j", "Sacirema"),
    ("ghostx", "GhostX"),
    ("offrecord", "Off Record"),
    ("off-record", "Off Record"),
    ("classy", "Classy"),
    ("foxhound", "Foxhound"),
    ("unvitect", "UnVItect"),
    ("battlemage", "Battlemage"),
    ("slopsoup", "SlopSoup"),
    ("soggybiscot", "LarpFork"),
    ("larp", "Larp"),
];

#[cfg(windows)]
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0000_0400;
#[cfg(windows)]
const DETACHED_PROCESS: u32 = 0x0000_0008;
#[cfg(windows)]
const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
#[cfg(windows)]
const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

// ---------------------------------------------------------------------------
// Small filesystem, path & pattern helpers
// ---------------------------------------------------------------------------

fn glob_match(text: &str, pattern: &str) -> bool {
    let t: Vec<char> = text.chars().collect();
    let p: Vec<char> = pattern.chars().collect();
    let (mut ti, mut pi) = (0usize, 0usize);
    let mut star_pi: Option<usize> = None;
    let mut star_ti: usize = 0;

    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            ti += 1;
            pi += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_pi = Some(pi);
            star_ti = ti;
            pi += 1;
        } else if let Some(sp) = star_pi {
            pi = sp + 1;
            star_ti += 1;
            ti = star_ti;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

fn strip_verbatim_prefix(path: PathBuf) -> PathBuf {
    #[cfg(windows)]
    {
        let s = path.to_string_lossy();
        if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
            return PathBuf::from(format!(r"\\{}", rest));
        }
        if let Some(rest) = s.strip_prefix(r"\\?\") {
            let bytes = rest.as_bytes();
            if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
                return PathBuf::from(rest);
            }
        }
        path
    }
    #[cfg(not(windows))]
    {
        path
    }
}

fn clean_lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push(comp.as_os_str());
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn resolve_path(path: &Path) -> PathBuf {
    if let Ok(canon) = fs::canonicalize(path) {
        return strip_verbatim_prefix(canon);
    }
    let stripped = strip_verbatim_prefix(path.to_path_buf());
    let abs = if stripped.is_absolute() {
        clean_lexical(&stripped)
    } else if let Ok(cwd) = std::env::current_dir() {
        clean_lexical(&strip_verbatim_prefix(cwd).join(stripped))
    } else {
        clean_lexical(&stripped)
    };
    // Canonicalize the deepest existing ancestor so Windows 8.3 short paths (e.g. RUNNER~1)
    // expand consistently even for not-yet-created subdirectories like `<Coroq>\VISE-Hook`.
    let mut tail: Vec<std::ffi::OsString> = Vec::new();
    let mut cur = abs.as_path();
    while let Some(parent) = cur.parent() {
        if let Some(name) = cur.file_name() {
            tail.push(name.to_os_string());
        } else {
            break;
        }
        if let Ok(canon_parent) = fs::canonicalize(parent) {
            let mut out = strip_verbatim_prefix(canon_parent);
            for seg in tail.into_iter().rev() {
                out.push(seg);
            }
            return clean_lexical(&out);
        }
        cur = parent;
    }
    abs
}

/// Normalize a path into a deduplication key (case-insensitive on Windows).
pub fn norm_path_key(path: &Path) -> String {
    let resolved = resolve_path(path);
    let mut s = resolved.to_string_lossy().to_string();
    #[cfg(windows)]
    {
        s = s.replace('/', "\\");
        while s.len() > 3 && s.ends_with('\\') {
            s.pop();
        }
        s.to_lowercase()
    }
    #[cfg(not(windows))]
    {
        while s.len() > 1 && s.ends_with('/') {
            s.pop();
        }
        s
    }
}

/// Return true when two paths refer to the same resolved location.
pub fn same_path(left: &Path, right: &Path) -> bool {
    norm_path_key(left) == norm_path_key(right)
}

fn short_path_hash(path: &Path) -> String {
    let mut hasher = Sha256::new();
    hasher.update(path.to_string_lossy().as_bytes());
    let digest = hasher.finalize();
    hex::encode(&digest[..4])
}

fn path_name_lower(path: &Path) -> String {
    path.file_name()
        .map(|s| s.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

fn path_ext_lower(path: &Path) -> String {
    path.extension()
        .map(|s| format!(".{}", s.to_string_lossy().to_lowercase()))
        .unwrap_or_default()
}

fn path_stem_lower(path: &Path) -> String {
    path.file_stem()
        .map(|s| s.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

fn is_reparse_meta(_path: &Path, meta: &fs::Metadata) -> bool {
    if meta.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        if (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0
        {
            return true;
        }
    }
    false
}

fn is_reparse_point(path: &Path) -> bool {
    match fs::symlink_metadata(path) {
        Ok(meta) => is_reparse_meta(path, &meta),
        Err(_) => true,
    }
}

fn safe_dir(path: &Path) -> bool {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return false;
    };
    if is_reparse_meta(path, &meta) {
        return false;
    }
    meta.is_dir()
}

fn safe_file(path: &Path) -> bool {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return false;
    };
    if is_reparse_meta(path, &meta) {
        return false;
    }
    meta.is_file()
}

fn read_text_utf8_sig(path: &Path) -> Result<String, std::io::Error> {
    let raw = fs::read_to_string(path)?;
    Ok(raw.trim_start_matches('\u{FEFF}').to_string())
}

fn iter_files(directory: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(directory) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .collect();
    files.sort_by(|a, b| {
        let an = a.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let bn = b.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        (an.to_lowercase(), an).cmp(&(bn.to_lowercase(), bn))
    });
    files
}

fn iter_subdirs(directory: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(directory) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort_by(|a, b| {
        let an = a.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let bn = b.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        (an.to_lowercase(), an).cmp(&(bn.to_lowercase(), bn))
    });
    dirs
}

fn count_files(directory: &Path, suffix: &str) -> usize {
    let suffix_lower = suffix.to_lowercase();
    iter_files(directory)
        .into_iter()
        .filter(|entry| path_name_lower(entry).ends_with(&suffix_lower))
        .count()
}

fn has_file_ci(directory: &Path, filename: &str) -> bool {
    let want = filename.to_lowercase();
    iter_files(directory)
        .into_iter()
        .any(|entry| path_name_lower(&entry) == want)
}

fn named_file(folder: &Path, filename: &str) -> Option<PathBuf> {
    if !safe_dir(folder) {
        return None;
    }
    #[cfg(windows)]
    return safe_file(&folder.join(filename)).then(|| resolve_path(&folder.join(filename)));
    #[cfg(not(windows))]
    let want = filename.to_lowercase();
    #[cfg(not(windows))]
    for entry in iter_files(folder) {
        if path_name_lower(&entry) != want {
            continue;
        }
        if safe_file(&entry) {
            return Some(resolve_path(&entry));
        }
    }
    #[cfg(not(windows))]
    { None }
}

fn dedupe_dirs(folders: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut unique = Vec::new();
    let mut seen = HashSet::new();
    for folder in folders {
        if !safe_dir(&folder) {
            continue;
        }
        let key = norm_path_key(&folder);
        if seen.insert(key) {
            unique.push(folder);
        }
    }
    unique
}

fn join_parts(base: &Path, parts: &[&str]) -> PathBuf {
    let mut path = base.to_path_buf();
    for part in parts {
        path.push(part);
    }
    path
}

fn env_appdata_dirs(env: Option<&EnvMap>) -> (Option<PathBuf>, Option<PathBuf>) {
    let local = env_value(env, "LOCALAPPDATA").map(PathBuf::from);
    let roaming = env_value(env, "APPDATA").map(PathBuf::from);
    if local.is_some() || roaming.is_some() {
        return (local, roaming);
    }
    let local_explicit_empty = env
        .and_then(|m| {
            m.iter()
                .find(|(k, _)| k.eq_ignore_ascii_case("LOCALAPPDATA"))
                .map(|(_, v)| v.trim().is_empty())
        })
        .unwrap_or(false);
    if !local_explicit_empty {
        if let Some(profile) = env_value(env, "USERPROFILE") {
            let base = PathBuf::from(profile);
            let l = base.join("AppData").join("Local");
            let r = base.join("AppData").join("Roaming");
            return (
                if safe_dir(&l) { Some(l) } else { None },
                if safe_dir(&r) { Some(r) } else { None },
            );
        }
    }
    (None, None)
}

fn env_local_appdata(env: Option<&EnvMap>) -> Option<PathBuf> {
    env_appdata_dirs(env).0
}

fn appdata_children(base: &Path) -> Vec<PathBuf> {
    if !safe_dir(base) {
        return Vec::new();
    }
    iter_subdirs(base)
}

// ---------------------------------------------------------------------------
// Runner executable / directory recognition
// ---------------------------------------------------------------------------

fn is_development_exe(path: &Path) -> bool {
    let stem = path_stem_lower(path);
    ["-test", "_test", "-debug", "_debug", "-bench", "_bench"]
        .iter()
        .any(|suffix| stem.ends_with(suffix))
}

fn is_non_runner_exe(name: &str) -> bool {
    let stem = path_stem_lower(Path::new(name));
    if is_development_exe(Path::new(name)) || stem.contains("victory-bogdy-launcher") {
        return true;
    }
    NON_RUNNER_EXE_PATTERNS
        .iter()
        .any(|&pattern| glob_match(&stem, pattern))
}

fn matches_known_runner_pattern(name: &str) -> bool {
    if is_non_runner_exe(name) {
        return false;
    }
    let low = path_name_lower(Path::new(name));
    RUNNER_EXE_PATTERNS
        .iter()
        .any(|&pattern| glob_match(&low, pattern))
}

fn is_gui_wrapper_exe(name: &str) -> bool {
    let low = path_name_lower(Path::new(name));
    GUI_WRAPPER_EXE_PATTERNS
        .iter()
        .any(|&pattern| glob_match(&low, pattern))
}

fn is_cli_run_exe(exe: &Path) -> bool {
    let low = path_name_lower(exe);
    CLI_RUN_EXES.iter().any(|&c| c == low)
}

fn manifest_has_entry_hook(directory: &Path) -> bool {
    let manifest_path = directory.join(MANIFEST_FILE_NAME);
    if !safe_file(&manifest_path) {
        return false;
    }
    let Ok(text) = read_text_utf8_sig(&manifest_path) else {
        return false;
    };
    let Ok(data) = serde_json::from_str::<serde_json::Value>(&text) else {
        return false;
    };
    data.as_object()
        .and_then(|map| map.get("entry_hook"))
        .and_then(|v| v.as_str())
        .is_some_and(|s| !s.trim().is_empty())
}

fn dir_script_hook_host(directory: &Path) -> Option<&'static str> {
    if !safe_dir(directory) {
        return None;
    }
    for entry in iter_files(directory) {
        let low = path_name_lower(&entry);
        if COROQ_MARKER_DLLS.iter().any(|&dll| dll == low) {
            return Some("Coroq");
        }
        if path_ext_lower(&entry) == ".exe" && !is_development_exe(&entry) {
            let stem = path_stem_lower(&entry);
            if glob_match(&stem, "coroq*") {
                return Some("Coroq");
            }
            if glob_match(&stem, "kelvaroq*") {
                return Some("Kelvaroq");
            }
        }
    }
    if directory.join(KELVAROQ_HOOK_NAME).is_file() || manifest_has_entry_hook(directory) {
        return Some("Kelvaroq / Coroq");
    }
    let name_low = path_name_lower(directory);
    if name_low == "coroq"
        && (directory.join("mods").is_dir()
            || directory.join("settings").is_dir()
            || directory.join("settings").is_file())
    {
        return Some("Coroq");
    }
    if (name_low == "mods" || name_low == "settings")
        && directory
            .parent()
            .is_some_and(|p| path_name_lower(p) == "coroq")
    {
        return Some("Coroq");
    }
    None
}

/// Identify a non-proxy script-hook host (Coroq / Kelvaroq) from a file or folder.
pub fn detect_script_hook_host(path: &Path) -> Option<&'static str> {
    if path.is_file() {
        let low = path_name_lower(path);
        if COROQ_MARKER_DLLS.iter().any(|&dll| dll == low) {
            return Some("Coroq");
        }
        if path_ext_lower(path) == ".exe" && !is_development_exe(path) {
            let stem = path_stem_lower(path);
            if glob_match(&stem, "coroq*") {
                return Some("Coroq");
            }
            if glob_match(&stem, "kelvaroq*") {
                return Some("Kelvaroq");
            }
        }
        if let Some(parent) = path.parent() {
            if let Some(parent_host) = dir_script_hook_host(parent) {
                return Some(parent_host);
            }
        }
        if low == KELVAROQ_HOOK_NAME {
            return Some("Kelvaroq / Coroq");
        }
        return None;
    }

    if let Some(host) = dir_script_hook_host(path) {
        return Some(host);
    }
    for parts in OBVIOUS_RUNNER_SUBDIRS {
        let sub = join_parts(path, parts);
        if let Some(sub_host) = dir_script_hook_host(&sub) {
            return Some(sub_host);
        }
    }
    None
}

/// Return user-facing hook-mode guidance for non-proxy script-hook hosts.
pub fn script_hook_guidance(host: &str) -> String {
    if host == "Coroq" {
        return "Coroq ignores xinput1_4.dll proxy DLLs and loads VISE as a script hook \
via coroq_on_title_mapped. Extract VISE-Kelvaroq-<version>-windows-x64.zip \
to its own dedicated folder (do not drop xinput1_4.dll into the Coroq folder) \
and add vise_kelvaroq_hook.dll from Coroq's Mods tab (Add a mod...)."
            .to_string();
    }
    if host == "Kelvaroq" {
        return "Kelvaroq ignores xinput1_4.dll proxy DLLs and loads VISE as a script hook \
via kelvaroq_on_title_mapped. Extract VISE-Kelvaroq-<version>-windows-x64.zip \
to its own dedicated folder and add vise_kelvaroq_hook.dll from Kelvaroq's \
Mods tab (Add a script hook.)."
            .to_string();
    }
    "This folder contains a Kelvaroq / Coroq script-hook bundle \
(vise_kelvaroq_hook.dll), not a Windows xinput1_4.dll proxy runner. \
Load vise_kelvaroq_hook.dll from Coroq's Mods tab (Add a mod...) or \
Kelvaroq's Mods tab (Add a script hook.) instead of installing xinput1_4.dll here."
        .to_string()
}

/// Only the public GUI reads the registered hook list.
pub fn find_script_hook_exe(directory: &Path) -> Option<PathBuf> {
    ["Kelvaroq.exe", "Coroq.exe", "kelvaroq-launcher.exe", "coroq-launcher.exe"]
        .iter().find_map(|name| named_file(directory, name))
}

/// Return true if `directory` directly hosts a Coroq or Kelvaroq app installation
/// (contains `Coroq*.exe`, `coroq_simd.dll`, `Kelvaroq*.exe`, or Coroq user-data dirs).
pub fn dir_is_script_hook_app_root(directory: &Path) -> Option<&'static str> {
    if !safe_dir(directory) {
        return None;
    }
    for entry in iter_files(directory) {
        let low = path_name_lower(&entry);
        if COROQ_MARKER_DLLS.iter().any(|&dll| dll == low) {
            return Some("Coroq");
        }
        if path_ext_lower(&entry) == ".exe" && !is_development_exe(&entry) {
            let stem = path_stem_lower(&entry);
            if glob_match(&stem, "coroq*") {
                return Some("Coroq");
            }
            if glob_match(&stem, "kelvaroq*") {
                return Some("Kelvaroq");
            }
        }
    }
    let name_low = path_name_lower(directory);
    if name_low == "coroq"
        && (directory.join("mods").is_dir()
            || directory.join("settings").is_dir()
            || directory.join("settings").is_file())
    {
        return Some("Coroq");
    }
    if (name_low == "mods" || name_low == "settings")
        && directory
            .parent()
            .is_some_and(|p| path_name_lower(p) == "coroq")
    {
        return Some("Coroq");
    }
    None
}

fn build_script_hook_install(
    folder: &Path,
    host: &str,
    detected_by: &str,
    is_custom: bool,
) -> RunnerInstall {
    let source_path = resolve_path(folder);
    let mut base_dir = if folder.is_file() {
        folder
            .parent()
            .map(resolve_path)
            .unwrap_or_else(|| source_path.clone())
    } else {
        source_path.clone()
    };

    if path_name_lower(&base_dir) == "native" {
        if let Some(parent) = base_dir.parent().filter(|p| find_script_hook_exe(p).is_some()) {
            base_dir = parent.to_owned();
        }
    }
    let base_low = path_name_lower(&base_dir);
    if (base_low == "mods" || base_low == "settings")
        && base_dir
            .parent()
            .is_some_and(|p| path_name_lower(p) == "coroq")
    {
        if let Some(parent) = base_dir.parent() {
            base_dir = resolve_path(parent);
        }
    }

    let is_standalone_hook = dir_is_script_hook_app_root(&base_dir).is_none()
        && (base_dir.join(KELVAROQ_HOOK_NAME).is_file() || manifest_has_entry_hook(&base_dir));

    let (runner_dir, launcher_dir, runner_exe) = if is_standalone_hook {
        let parent_host = base_dir
            .parent()
            .filter(|p| dir_is_script_hook_app_root(p).is_some())
            .map(resolve_path);
        let exe = parent_host.as_deref().and_then(find_script_hook_exe);
        (
            base_dir.clone(),
            Some(parent_host.unwrap_or(base_dir)),
            exe,
        )
    } else {
        let exe = find_script_hook_exe(&base_dir);
        (base_dir.join("VISE-Hook"), Some(base_dir), exe)
    };

    let digest = short_path_hash(&runner_dir);
    let slug = slug_token(host);
    RunnerInstall {
        id: format!("{}-hook-{}", slug, digest),
        launcher: host.to_string(),
        label: format!("{} (Script Hook)", host),
        runner_dir,
        launcher_dir,
        runner_exe,
        detected_by: detected_by.to_string(),
        source_path: Some(source_path),
        is_custom,
    }
}

/// Return true when `runner_dir` is a Kelvaroq install or extracted Kelvaroq/Coroq script-hook bundle.
pub fn is_kelvaroq_dir(runner_dir: &Path) -> bool {
    matches!(
        detect_script_hook_host(runner_dir),
        Some("Kelvaroq") | Some("Kelvaroq / Coroq")
    )
}

/// Return true when `runner_dir` is a Coroq install or Coroq user-data directory.
pub fn is_coroq_dir(runner_dir: &Path) -> bool {
    matches!(detect_script_hook_host(runner_dir), Some("Coroq"))
}

/// Return true when `runner_dir` is any non-proxy script-hook host (Kelvaroq or Coroq).
pub fn is_script_hook_host(runner_dir: &Path) -> bool {
    is_kelvaroq_dir(runner_dir) || is_coroq_dir(runner_dir)
}

fn has_raw_game_files(directory: &Path) -> bool {
    if !directory.is_dir() {
        return false;
    }
    if directory.join("game_scarlett_master.exe").is_file() {
        return true;
    }
    let data_dir = directory.join("data");
    if data_dir.is_dir() {
        if data_dir.join("ttdb").exists() {
            return true;
        }
        if let Ok(entries) = fs::read_dir(&data_dir) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_lowercase();
                if name == "ttdb" || name.starts_with("ttdb.") {
                    return true;
                }
            }
        }
    }
    iter_files(directory)
        .into_iter()
        .any(|entry| path_ext_lower(&entry) == ".rpf")
}

/// Best-effort lookup of the runner executable directly inside `runner_dir`.
pub fn find_runner_exe(runner_dir: &Path) -> Option<PathBuf> {
    if !safe_dir(runner_dir) || dir_script_hook_host(runner_dir).is_some()
        || runner_dir.ancestors().any(|d| matches!(path_name_lower(d).as_str(), "diag" | "debug")
            && d.parent().is_some_and(|p| path_name_lower(p) == "target"))
        || orphaned_darner(runner_dir) {
        return None;
    }
    let files: Vec<PathBuf> = iter_files(runner_dir)
        .into_iter()
        .filter(|entry| path_ext_lower(entry) == ".exe")
        .collect();
    if files.is_empty() {
        return None;
    }
    let eligible: Vec<PathBuf> = files
        .into_iter()
        .filter(|entry| {
            let name = entry
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            safe_file(entry) && !is_non_runner_exe(&name)
        })
        .collect();

    // The canonical runtime takes priority over wildcard builds in the same package.
    for preferred in ["darner.exe", "larpslop.exe", "vodka-continued.exe", "vodka.exe", "tequila.exe", "larp.exe"] {
        if let Some(exe) = eligible.iter().find(|exe| path_name_lower(exe) == preferred) {
            return Some(resolve_path(exe));
        }
    }
    for &pattern in RUNNER_EXE_PATTERNS {
        for entry in &eligible {
            if glob_match(&path_name_lower(entry), pattern) {
                return Some(resolve_path(entry));
            }
        }
    }
    if eligible.len() == 1 && !has_raw_game_files(runner_dir) {
        return Some(resolve_path(&eligible[0]));
    }
    None
}

fn launcher_family(name: &str) -> Option<&'static str> {
    KNOWN_LAUNCHERS
        .iter()
        .find_map(|&(prefix, label)| name.starts_with(prefix).then_some(label))
}

fn has_lmb_native_dll(dir: &Path) -> bool {
    LMB_NATIVE_DLLS
        .iter()
        .any(|name| safe_file(&dir.join(name)))
}

fn is_lmb_runtime(name: &str) -> bool {
    matches!(launcher_family(name), Some("Larp" | "LMB"))
}

fn is_native_lmb_root(dir: &Path) -> bool {
    is_native_lmb_layout(dir, find_runner_exe(dir).as_deref())
}

fn is_native_lmb_layout(dir: &Path, exe: Option<&Path>) -> bool {
    if path_name_lower(dir) == "bin" {
        return false;
    }
    let lmb_package = launcher_family(&path_name_lower(dir)) == Some("LMB");
    let Some(exe) = exe else { return false };
    let name = path_name_lower(exe);
    is_lmb_runtime(&name)
        && (has_lmb_native_dll(dir)
            || launcher_family(&name) == Some("LMB")
            || lmb_package || name.contains("native")
            || ["larp-launcher.exe", "game_scarlett_master.exe", "larp-manifest.json",
                "moonshot-setup.json", "larp-game-dir.txt", "native-vi-game-dir.txt"]
                .iter().any(|file| safe_file(&dir.join(file)))
            || (safe_file(&dir.join("larp_runtime.dll")) && safe_file(&dir.join("larp_hal.dll"))))
}

fn lmb_setup(dir: &Path) -> bool {
    safe_file(&dir.join("larp-launcher.exe")) && !safe_file(&dir.join("bin/larp.exe"))
}

fn orphaned_darner(dir: &Path) -> bool {
    path_name_lower(dir) == "native" && safe_file(&dir.join("darner-native.exe"))
        && suspect_native_root(dir).is_none()
        && !dir.parent().is_some_and(|p| safe_file(&p.join("darner.exe")))
}

// Suspect 3 ships a renamed outer bootstrap and a nested native runtime. The
// proxy belongs beside the service DLL, while Play must use the outer bootstrap.
fn suspect_native_root(dir: &Path) -> Option<&Path> {
    [dir.parent(), Some(dir)].into_iter().flatten().find(|root| {
        safe_file(&root.join("suspect-native.exe")) && safe_dir(&root.join("native"))
            && ["darner_native.dll", "suspect_native.dll"].iter()
                .any(|name| safe_file(&root.join("native").join(name)))
    })
}

fn darner_root(dir: &Path) -> Option<&Path> {
    if path_name_lower(dir) == "native" {
        if let Some(p) = dir.parent().filter(|p| safe_file(&p.join("darner.exe"))) {
            return Some(p);
        }
    }
    (safe_file(&dir.join("darner.exe")) && !orphaned_darner(dir)).then_some(dir)
}

fn darner_bundle(root: &Path) -> PathBuf {
    let native = root.join("native");
    // The generated child only explicitly loads root XInput when native XInput
    // is absent. Keep a disabled native installation together across rescans.
    if safe_dir(&native) && (safe_file(&native.join(PROXY_ENABLED_NAME))
        || (safe_file(&native.join(PROXY_DISABLED_NAME)) && !safe_file(&root.join(PROXY_ENABLED_NAME)))) {
        native
    } else { root.to_owned() }
}

fn macko_runtime(root: &Path) -> Option<PathBuf> {
    let amd = root.join("amd");
    (safe_dir(&amd)
        && (safe_file(&amd.join("hustler.exe")) || safe_file(&amd.join("hustler_game.dll")))
        && (safe_file(&amd.join("launch.cmd")) || small_text(&root.join("PLAY.cmd"))
            .is_some_and(|s| s.to_lowercase().replace('/', "\\").contains("amd\\"))))
        .then_some(amd)
}

pub fn layout_warning(dir: &Path) -> Option<String> {
    if let Some(root) = darner_root(dir) {
        if has_vise_markers(root) && has_vise_markers(&root.join("native")) {
            return Some(format!("Darner has competing VISE copies. Managing only {}. Native XInput takes precedence when enabled.", dir.display()));
        }
    }
    if is_native_lmb_root(dir) && has_vise_markers(&dir.join("bin")) {
        return Some("Moonshot uses the root runtime. A stale VISE installation remains in bin.".into());
    }
    if dir.parent().is_some_and(|p| p.join("Anachronic.exe").is_file()) {
        return Some("Anachronic manages loose mods in its root mods folder. VISE plugins belong in bin\\plugins.".into());
    }
    None
}

/// Re-evaluate saved paths after an upgrade, even if the old bin was removed.
pub(crate) fn current_runner_path(path: &Path) -> PathBuf {
    let dir = if path.is_file() { path.parent().unwrap_or(path) } else { path };
    if let Some(root) = suspect_native_root(dir) { return root.join("native"); }
    if let Some(root) = darner_root(dir) { return darner_bundle(root); }
    if path_name_lower(dir) == "bin" {
        if let Some(parent) = dir.parent() {
            if is_native_lmb_root(parent) { return parent.to_owned(); }
            if let Some(amd) = macko_runtime(parent) { return amd; }
        }
    }
    resolve_runner_dir(dir).unwrap_or_else(|| dir.to_owned())
}

/// Return true when `runner_dir` contains native-build runtime markers.
pub fn is_native_mode_dir(runner_dir: &Path) -> bool {
    if !runner_dir.is_dir() {
        return false;
    }
    is_native_lmb_root(runner_dir) || has_native_markers(runner_dir)
}

fn has_native_markers(runner_dir: &Path) -> bool {
    if (path_name_lower(runner_dir) == "native" && runner_dir.join("darner.exe").is_file())
        || NATIVE_MODE_DLLS
            .iter()
            .any(|name| safe_file(&runner_dir.join(name)))
    {
        return true;
    }
    if path_name_lower(runner_dir) == "bin" {
        if let Some(parent) = runner_dir.parent() {
            if !parent.join("larp-launcher.exe").is_file()
                && !has_raw_game_files(parent)
                && NATIVE_MODE_LAUNCHERS
                    .iter()
                    .any(|&name| has_file_ci(parent, name))
            {
                return true;
            }
        }
    }
    false
}

/// Return true when `root` contains the DILIH stable GUI (`dilih-stable.exe`).
pub fn is_dilih_package_root(root: &Path) -> bool {
    has_file_ci(root, "dilih-stable.exe")
}

fn has_vise_markers(directory: &Path) -> bool {
    VISE_MARKER_FILES
        .iter()
        .any(|&name| directory.join(name).is_file())
}

fn dilih_sidecar_initialized(directory: &Path) -> bool {
    if !safe_dir(directory) {
        return false;
    }
    if has_vise_markers(directory) {
        return true;
    }
    directory.join("plugins").is_dir() || directory.join("scripts").is_dir()
}

/// Return true for an initialized-or-not DILIH `bin\vise` sidecar folder.
pub fn is_dilih_sidecar_dir(directory: &Path) -> bool {
    if path_name_lower(directory) != "vise" {
        return false;
    }
    let Some(bin_dir) = directory.parent() else {
        return false;
    };
    if path_name_lower(bin_dir) != "bin" || find_runner_exe(bin_dir).is_none() {
        return false;
    }
    let Some(package) = bin_dir.parent() else {
        return false;
    };
    iter_files(package).into_iter().any(|entry| {
        path_ext_lower(&entry) == ".exe" && glob_match(&path_name_lower(&entry), "dilih*.exe")
    })
}

fn wants_parent_launch_search(directory: &Path) -> bool {
    let name = path_name_lower(directory);
    if NESTED_HOST_DIR_NAMES.iter().any(|&n| n == name)
        || is_native_mode_dir(directory)
        || is_dilih_sidecar_dir(directory)
    {
        return directory
            .parent()
            .is_some_and(|parent| !has_raw_game_files(parent));
    }
    false
}

fn launch_search_dirs(directory: &Path) -> Vec<PathBuf> {
    let mut extra = Vec::new();
    if wants_parent_launch_search(directory) {
        if let Some(parent) = directory.parent() {
            extra.push(parent.to_path_buf());
            let parent_name = path_name_lower(parent);
            if path_name_lower(directory) == "bin"
                && (parent_name == "runtime" || parent_name == "larp")
            {
                if let Some(grand) = parent.parent() {
                    extra.push(grand.to_path_buf());
                }
            }
            if is_dilih_sidecar_dir(directory) {
                if let Some(grand) = parent.parent() {
                    extra.push(grand.to_path_buf());
                }
            }
        }
    }
    let native_bin = is_native_mode_dir(directory) && path_name_lower(directory) == "bin";
    let mut ordered = Vec::new();
    if native_bin {
        ordered.extend(extra);
        ordered.push(directory.to_path_buf());
    } else {
        ordered.push(directory.to_path_buf());
        ordered.extend(extra);
    }
    dedupe_dirs(ordered)
}

fn game_dir_search_dirs(directory: &Path) -> Vec<PathBuf> {
    let mut folders = vec![directory.to_path_buf()];
    if let Some(parent) = directory.parent() {
        folders.push(parent.to_path_buf());
        let name = path_name_lower(directory);
        let parent_name = path_name_lower(parent);
        if (name == "bin" && (parent_name == "larp" || parent_name == "runtime"))
            || (name == "vise" && parent_name == "bin")
        {
            if let Some(grand) = parent.parent() {
                folders.push(grand.to_path_buf());
            }
        }
    }
    dedupe_dirs(folders)
}

/// Return `PLAY.cmd` or `START.cmd` for any runner directory (Bogdy, Native, Macko, etc.).
pub fn find_launcher_script(runner_dir: &Path) -> Option<PathBuf> {
    if !runner_dir.is_dir() {
        return None;
    }
    for folder in launch_search_dirs(runner_dir) {
        for &name in LAUNCH_CMD_NAMES {
            if let Some(found) = named_file(&folder, name) {
                return Some(found);
            }
        }
    }
    None
}

/// Return `PLAY.cmd` or `START.cmd` for a native-mode runner directory.
pub fn find_native_launcher(runner_dir: &Path) -> Option<PathBuf> {
    if !is_native_mode_dir(runner_dir) {
        return None;
    }
    find_launcher_script(runner_dir)
}

/// Read a game-directory pointer from `game-dir.txt`, `game-folder.txt`, or `play.txt`.
pub fn read_game_dir_txt(runner_dir: &Path) -> Option<PathBuf> {
    let folders = game_dir_search_dirs(runner_dir);
    for &filename in GAME_DIR_FILES {
        for folder in &folders {
            let Some(candidate) = named_file(folder, filename) else {
                continue;
            };
            let Ok(text) = read_text_utf8_sig(&candidate) else {
                continue;
            };
            let Some(first_line) = text.lines().next() else {
                continue;
            };
            let raw = first_line.trim().trim_matches('"').trim();
            if !raw.is_empty() && !raw.contains('\0') {
                return Some(PathBuf::from(raw));
            }
        }
    }
    None
}

fn looks_like_runner_dir(directory: &Path) -> bool {
    if !safe_dir(directory) || dir_script_hook_host(directory).is_some() {
        return false;
    }
    find_runner_exe(directory).is_some()
        || has_vise_markers(directory)
        || is_native_mode_dir(directory)
        || is_dilih_sidecar_dir(directory)
}

fn find_nested_runtime_dir(root: &Path) -> Option<PathBuf> {
    if !safe_dir(root) {
        return None;
    }
    for parts in OBVIOUS_RUNNER_SUBDIRS {
        let sub = join_parts(root, parts);
        if !safe_dir(&sub) || dir_script_hook_host(&sub).is_some() || orphaned_darner(&sub)
            || (path_name_lower(&sub) == "native" && has_vodka_exe(&sub)) {
            continue;
        }
        if find_runner_exe(&sub).is_none()
            && !is_native_mode_dir(&sub)
            && !has_vise_markers(&sub)
        {
            continue;
        }
        if path_name_lower(&sub) == "bin" && is_dilih_package_root(root) {
            let sidecar = sub.join("vise");
            if safe_dir(&sidecar) && dilih_sidecar_initialized(&sidecar) {
                return Some(sidecar);
            }
        }
        return Some(sub);
    }
    None
}

fn outer_shadowed_by_nested(directory: &Path) -> bool {
    let nested = find_nested_runtime_dir(directory);
    if nested.is_none() || has_vise_markers(directory) {
        return false;
    }
    let Some(exe) = find_runner_exe(directory) else {
        return true;
    };
    let name = exe
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    is_gui_wrapper_exe(&name) || !matches_known_runner_pattern(&name)
}

fn has_victory_exe(directory: &Path) -> bool {
    iter_files(directory).into_iter().any(|entry| {
        let name = entry
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let low = name.to_lowercase();
        low.ends_with(".exe") && low.contains("victory") && !is_non_runner_exe(&name)
    })
}

/// Runner executables of VODKA and of its fork Tequila, which keeps VODKA's launcher settings layout.
const VODKA_FAMILY_EXE_PATTERNS: &[&str] = &["vodka*.exe", "tequila*.exe"];

fn has_vodka_exe(directory: &Path) -> bool {
    iter_files(directory).into_iter().any(|entry| {
        let name = entry
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let low = name.to_lowercase();
        low.ends_with(".exe")
            && VODKA_FAMILY_EXE_PATTERNS
                .iter()
                .any(|&pattern| glob_match(&low, pattern))
            && !is_non_runner_exe(&name)
    })
}

// ---------------------------------------------------------------------------
// Manifest inspection
// ---------------------------------------------------------------------------

fn manifest_str(map: &serde_json::Map<String, serde_json::Value>, key: &str) -> Option<String> {
    map.get(key)
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Inspect a runner directory and return its installed VISE bundle state.
///
/// Never panics or errors; missing/invalid manifests set `bundle.error`.
pub fn inspect_install(runner_dir: &Path) -> InstalledBundle {
    let mut bundle = InstalledBundle {
        version: None,
        abi: None,
        target_build: None,
        platform: None,
        manifest: serde_json::json!({}),
        enabled: runner_dir.join(PROXY_ENABLED_NAME).is_file()
            || runner_dir.join(KELVAROQ_HOOK_NAME).is_file(),
        has_ini: runner_dir.join(VISE_INI_NAME).is_file(),
        has_log: runner_dir.join(VISE_LOG_NAME).is_file(),
        plugin_count: count_files(&runner_dir.join("plugins"), ".asi"),
        disabled_plugin_count: count_files(&runner_dir.join("plugins").join(".disabled"), ".asi"),
        script_count: count_files(&runner_dir.join("scripts"), ".luau"),
        disabled_script_count: count_files(&runner_dir.join("scripts").join(".disabled"), ".luau"),
        error: None,
    };

    let manifest_path = runner_dir.join(MANIFEST_FILE_NAME);
    if !manifest_path.is_file() {
        bundle.error = Some(format!("{} not found", MANIFEST_FILE_NAME));
        return bundle;
    }

    let text = match read_text_utf8_sig(&manifest_path) {
        Ok(t) => t,
        Err(exc) => {
            bundle.error = Some(format!("cannot read {}: {}", MANIFEST_FILE_NAME, exc));
            return bundle;
        }
    };

    let data: serde_json::Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(exc) => {
            bundle.error = Some(format!("invalid {}: {}", MANIFEST_FILE_NAME, exc));
            return bundle;
        }
    };

    let Some(map) = data.as_object() else {
        bundle.error = Some(format!(
            "invalid {}: expected a JSON object",
            MANIFEST_FILE_NAME
        ));
        return bundle;
    };

    let schema = map.get("schema").and_then(|v| v.as_str());
    if !schema.is_some_and(is_accepted_bundle_schema) {
        bundle.error = Some(format!(
            "unsupported {} schema: {:?}",
            MANIFEST_FILE_NAME,
            map.get("schema")
        ));
        return bundle;
    }

    bundle.version = manifest_str(map, "version");
    bundle.abi = manifest_str(map, "abi");
    bundle.target_build = manifest_str(map, "target_build");
    bundle.platform = manifest_str(map, "platform");
    bundle.manifest = data;
    bundle
}

// ---------------------------------------------------------------------------
// Auto-detection
// ---------------------------------------------------------------------------

fn is_safe_version_token(name: &str) -> bool {
    if name.is_empty() || name == "." || name == ".." || name.starts_with('.') {
        return false;
    }
    if name != name.trim() {
        return false;
    }
    if name
        .chars()
        .any(|ch| matches!(ch, '/' | '\\' | ':' | '\0') || (ch as u32) < 32 || (ch as u32) == 127)
    {
        return false;
    }
    true
}

fn slug_token(value: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in value.trim().to_ascii_lowercase().chars() {
        let valid =
            ch.is_ascii_lowercase() || ch.is_ascii_digit() || matches!(ch, '.' | '_' | '-');
        if valid {
            out.push(ch);
            prev_dash = false;
        } else if !prev_dash {
            out.push('-');
            prev_dash = true;
        }
    }
    let trimmed = out.trim_matches(|c| matches!(c, '-' | '.' | '_'));
    if trimmed.is_empty() {
        "unknown".to_string()
    } else {
        trimmed.to_string()
    }
}

fn read_bogdy_selected(launcher_root: &Path) -> Option<String> {
    let config_path = launcher_root.join("config.json");
    if !safe_file(&config_path) {
        return None;
    }
    let text = read_text_utf8_sig(&config_path).ok()?;
    let data: serde_json::Value = serde_json::from_str(&text).ok()?;
    let selected = data.as_object()?.get("selected")?.as_str()?.trim();
    if is_safe_version_token(selected) {
        Some(selected.to_string())
    } else {
        None
    }
}

fn detect_bogdy(env: Option<&EnvMap>) -> Vec<RunnerInstall> {
    let Some(local) = env_local_appdata(env) else {
        return Vec::new();
    };
    let launcher_root = local.join("VIctoryBogdy").join("launcher");
    if !safe_dir(&launcher_root) {
        return Vec::new();
    }
    let versions = launcher_root.join("versions");
    if !safe_dir(&versions) {
        return Vec::new();
    }

    let children = iter_subdirs(&versions);
    let selected = read_bogdy_selected(&launcher_root);
    let ordered: Vec<PathBuf> = if let Some(ref sel) = selected {
        let sel_lower = sel.to_lowercase();
        let mut list: Vec<PathBuf> = children
            .iter()
            .filter(|c| path_name_lower(c) == sel_lower)
            .cloned()
            .collect();
        list.extend(
            children
                .into_iter()
                .filter(|c| path_name_lower(c) != sel_lower),
        );
        list
    } else {
        children
    };

    let config_path = launcher_root.join("config.json");
    let source_path = if config_path.is_file() {
        resolve_path(&config_path)
    } else {
        resolve_path(&versions)
    };
    let launcher_resolved = resolve_path(&launcher_root);

    let mut installs = Vec::new();
    let mut seen_ids = HashSet::new();
    for child in ordered {
        if !looks_like_runner_dir(&child) {
            continue;
        }
        let version = child
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let base_id = format!("bogdy-{}", slug_token(&version));
        let mut install_id = base_id.clone();
        let mut counter = 2usize;
        while seen_ids.contains(&install_id) {
            install_id = format!("{}-{}", base_id, counter);
            counter += 1;
        }
        seen_ids.insert(install_id.clone());

        let is_selected = selected
            .as_ref()
            .is_some_and(|s| s.eq_ignore_ascii_case(&version));
        let label = if is_selected {
            format!("VIctory/Bogdy {} (selected)", version)
        } else {
            format!("VIctory/Bogdy {}", version)
        };
        let resolved = resolve_path(&child);
        installs.push(RunnerInstall {
            id: install_id,
            launcher: "Bogdy".to_string(),
            label,
            runner_exe: find_runner_exe(&resolved),
            runner_dir: resolved,
            launcher_dir: Some(launcher_resolved.clone()),
            detected_by: "bogdy-versions".to_string(),
            source_path: Some(source_path.clone()),
            is_custom: false,
        });
    }
    installs
}

fn is_absolute_path_text(raw: &str) -> bool {
    if Path::new(raw).is_absolute() {
        return true;
    }
    let bytes = raw.as_bytes();
    if bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/')
    {
        return true;
    }
    raw.starts_with(r"\\") && raw.len() > 2
}

fn first_path_string(
    map: &serde_json::Map<String, serde_json::Value>,
    keys: &[&str],
) -> Option<String> {
    for &key in keys {
        if let Some(raw) = map.get(key).and_then(|v| v.as_str()) {
            let trimmed = raw.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

fn read_vodka_exe(config_path: &Path) -> Option<PathBuf> {
    if !safe_file(config_path) {
        return None;
    }
    let text = read_text_utf8_sig(config_path).ok()?;
    let data: serde_json::Value = serde_json::from_str(&text).ok()?;
    let map = data.as_object()?;

    let raw = map
        .get("paths")
        .and_then(|v| v.as_object())
        .and_then(|paths| first_path_string(paths, VODKA_PATH_KEYS))
        .or_else(|| first_path_string(map, VODKA_PATH_KEYS))?;

    let raw = raw.trim();
    if raw.is_empty() || raw.contains('\0') || !is_absolute_path_text(raw) {
        return None;
    }
    let exe = PathBuf::from(raw);
    if path_ext_lower(&exe) != ".exe" {
        return None;
    }
    let exe_name = exe.file_name()?.to_string_lossy().to_string();
    if is_non_runner_exe(&exe_name) {
        return None;
    }
    Some(exe)
}

fn vodka_layout_roots(env: Option<&EnvMap>) -> Vec<PathBuf> {
    let (local, roaming) = env_appdata_dirs(env);
    let mut roots = Vec::new();
    let mut seen = HashSet::new();
    for base_path in [local, roaming].into_iter().flatten() {
        for container in [base_path.clone(), base_path.join("Programs")] {
            for child in appdata_children(&container) {
                let low = path_name_lower(&child);
                if !(low.contains("vodka") || low.contains("tequila")) {
                    continue;
                }
                let key = norm_path_key(&child);
                if seen.insert(key) {
                    roots.push(child);
                }
            }
        }
    }
    roots
}

fn candidate_vodka_dirs(root: &Path) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if safe_dir(root) {
        candidates.push(root.to_path_buf());
    }
    for parts in OBVIOUS_RUNNER_SUBDIRS {
        if parts == &["native"] { continue; }
        let candidate = join_parts(root, parts);
        if safe_dir(&candidate) {
            candidates.push(candidate);
        }
    }
    candidates
}

fn vodka_configs(env: Option<&EnvMap>) -> Vec<PathBuf> {
    let (local, roaming) = env_appdata_dirs(env);
    let mut configs = Vec::new();
    if let Some(ref r) = roaming {
        configs.push(r.join("app.skuza.vodka").join("launcher-config.json"));
        configs.push(
            r.join("app.vglalala.vodka-rdna")
                .join("launcher-config.json"),
        );
        configs.push(r.join("vodka-continued").join("launcher-config.json"));
        configs.push(r.join("app.tequila.launcher").join("launcher-config.json"));
    }
    if let Some(ref l) = local {
        for name in [
            "VODKA",
            "app.skuza.vodka",
            "app.vglalala.vodka-rdna",
            "vodka-continued",
            "app.tequila.launcher",
        ] {
            configs.push(l.join(name).join("launcher-config.json"));
        }
    }

    if env.is_none() { configs.push(PathBuf::from("F:/UserData/larp-launcher/launcher-config.json")); }
    configs
}

fn detect_vodka(env: Option<&EnvMap>) -> Vec<RunnerInstall> {
    let mut configs = vodka_configs(env);
    configs.extend(vodka_layout_roots(env).iter().map(|root| root.join("launcher-config.json")));
    let mut candidates: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut seen_dirs = HashSet::new();

    for config_path in configs {
        if let Some(exe) = read_vodka_exe(&config_path) {
            if let Some(parent) = exe.parent() {
                if path_name_lower(parent) != "native" && safe_dir(parent) && dir_script_hook_host(parent).is_none() {
                    let exe_exists = exe.is_file();
                    let runner_exe = find_runner_exe(parent);
                    if exe_exists
                        || runner_exe.is_some()
                        || has_vise_markers(parent)
                        || has_vodka_exe(parent)
                    {
                        let resolved = resolve_path(parent);
                        let key = norm_path_key(&resolved);
                        if seen_dirs.insert(key) {
                            candidates.push((resolved, resolve_path(&config_path)));
                        }
                    }
                }
            }
        }
    }

    for root in vodka_layout_roots(env) {
        for candidate in candidate_vodka_dirs(&root) {
            if dir_script_hook_host(&candidate).is_some() {
                continue;
            }
            if !(has_vodka_exe(&candidate) || has_vise_markers(&candidate)) {
                continue;
            }
            let resolved = resolve_path(&candidate);
            let key = norm_path_key(&resolved);
            if !seen_dirs.insert(key) {
                break;
            }
            candidates.push((resolved, resolve_path(&root)));
            break;
        }
    }

    let single = candidates.len() == 1;
    let mut installs = Vec::new();
    let mut seen_id_bases = HashSet::new();
    for (runner_dir, source_path) in candidates {
        let origin = format!(
            "{} {}",
            source_path.to_string_lossy(),
            runner_dir.to_string_lossy()
        )
        .to_lowercase();
        let brand = if origin.contains("vodka-rdna") {
            "VODKA-RDNA"
        } else if origin.contains("app.tequila.launcher")
            || find_runner_exe(&runner_dir)
                .is_some_and(|exe| path_name_lower(&exe).starts_with("tequila"))
        {
            "Tequila"
        } else {
            "VODKA"
        };
        // The first install of VODKA and the first of Tequila keep the plain id.
        let id_base = if brand == "Tequila" { "tequila" } else { "vodka" };
        let install_id = if seen_id_bases.insert(id_base) {
            id_base.to_string()
        } else {
            format!("{}-{}", id_base, short_path_hash(&runner_dir))
        };
        let dir_name = runner_dir
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let label = if single {
            brand.to_string()
        } else {
            format!("{} ({})", brand, dir_name)
        };
        let runner_exe = find_runner_exe(&runner_dir);
        installs.push(RunnerInstall {
            id: install_id,
            launcher: brand.to_string(),
            label,
            launcher_dir: Some(runner_dir.clone()),
            runner_dir,
            runner_exe,
            detected_by: "vodka-config".to_string(),
            source_path: Some(source_path),
            is_custom: false,
        });
    }
    installs
}

fn is_revictory_root_name(name: &str) -> bool {
    let low = name.to_lowercase();
    if low.contains("bogdy") || low.contains("trainer") {
        return false;
    }
    low.starts_with("revictory") || low.starts_with("victory")
}

fn iter_scan_dirs(root: &Path, max_depth: usize, max_dirs: usize) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut queue = VecDeque::new();
    queue.push_back((root.to_path_buf(), 0usize));
    while let Some((directory, depth)) = queue.pop_front() {
        if found.len() >= max_dirs {
            break;
        }
        if !safe_dir(&directory) {
            continue;
        }
        if depth < max_depth {
            for child in iter_subdirs(&directory) {
                let name = child
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_default();
                if name.starts_with('.') {
                    continue;
                }
                let low = name.to_lowercase();
                if low == "node_modules" || low == "__pycache__" {
                    continue;
                }
                queue.push_back((child, depth + 1));
            }
        }
        found.push(directory);
    }
    found
}

fn revictory_brand(root: &Path) -> &'static str {
    if path_name_lower(root).contains("rodrion") {
        return "Rodrion";
    }
    "ReVictory"
}

fn revictory_roots(env: Option<&EnvMap>) -> Vec<PathBuf> {
    let (local, roaming) = env_appdata_dirs(env);
    let mut roots = Vec::new();
    let mut seen = HashSet::new();
    for base_path in [local, roaming].into_iter().flatten() {
        for container in [base_path.clone(), base_path.join("Programs")] {
            for child in appdata_children(&container) {
                let name = child
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_default();
                if !is_revictory_root_name(&name) {
                    continue;
                }
                let key = norm_path_key(&child);
                if seen.insert(key) {
                    roots.push(child);
                }
            }
        }
    }
    roots
}

fn detect_revictory(env: Option<&EnvMap>) -> Vec<RunnerInstall> {
    let mut seen_ids = HashSet::new();
    let mut seen_dirs = HashSet::new();
    let mut matched: Vec<(PathBuf, PathBuf)> = Vec::new();

    for root in revictory_roots(env) {
        let mut vise_dirs = Vec::new();
        let mut exe_dirs = Vec::new();
        for directory in iter_scan_dirs(&root, 3, 200) {
            if dir_script_hook_host(&directory).is_some() {
                continue;
            }
            if outer_shadowed_by_nested(&directory) {
                continue;
            }
            if has_vise_markers(&directory) {
                vise_dirs.push(directory);
            } else if has_victory_exe(&directory) {
                exe_dirs.push(directory);
            }
        }
        let chosen = if !vise_dirs.is_empty() {
            vise_dirs
        } else {
            exe_dirs
        };
        let root_resolved = resolve_path(&root);
        for directory in chosen {
            let resolved = resolve_path(&directory);
            let key = norm_path_key(&resolved);
            if seen_dirs.insert(key) {
                matched.push((resolved, root_resolved.clone()));
            }
        }
    }

    let single = matched.len() == 1;
    let mut installs = Vec::new();
    for (directory, root) in matched {
        let install_id = if !seen_ids.contains("revictory") {
            "revictory".to_string()
        } else {
            format!("revictory-{}", short_path_hash(&directory))
        };
        seen_ids.insert(install_id.clone());
        let brand = revictory_brand(&root);
        let dir_name = directory
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let label = if single {
            brand.to_string()
        } else {
            format!("{} ({})", brand, dir_name)
        };
        let runner_exe = find_runner_exe(&directory);
        installs.push(RunnerInstall {
            id: install_id,
            launcher: brand.to_string(),
            label,
            runner_dir: directory,
            launcher_dir: Some(root.clone()),
            runner_exe,
            detected_by: "revictory".to_string(),
            source_path: Some(root),
            is_custom: false,
        });
    }
    installs
}

fn plausible_runtime_exe(raw: &str) -> Option<PathBuf> {
    let text = raw.trim();
    if text.is_empty() || text.contains('\0') || !is_absolute_path_text(text) {
        return None;
    }
    let exe = PathBuf::from(text);
    if path_ext_lower(&exe) != ".exe" {
        return None;
    }
    let name = exe.file_name()?.to_string_lossy().to_string();
    if is_non_runner_exe(&name) || name.eq_ignore_ascii_case("vikit-launcher.exe") {
        return None;
    }
    let parent = exe.parent()?;
    if !safe_dir(parent) || dir_script_hook_host(parent).is_some() {
        return None;
    }
    if exe.is_file() || find_runner_exe(parent).is_some() || has_vise_markers(parent) {
        return Some(exe);
    }
    None
}

fn iter_vikit_path_strings(map: &serde_json::Map<String, serde_json::Value>) -> Vec<String> {
    let mut found = Vec::new();
    for &key in VIKIT_TOP_KEYS {
        if let Some(raw) = map.get(key).and_then(|v| v.as_str()) {
            found.push(raw.to_string());
        }
    }
    for &key in VIKIT_COLLECTION_KEYS {
        let Some(collection) = map.get(key) else {
            continue;
        };
        let items: Vec<&serde_json::Value> = match collection {
            serde_json::Value::Array(arr) => arr.iter().collect(),
            serde_json::Value::Object(obj) => obj.values().collect(),
            _ => continue,
        };
        for item in items {
            let Some(item_map) = item.as_object() else {
                continue;
            };
            for &item_key in VIKIT_ITEM_KEYS {
                if let Some(raw) = item_map.get(item_key).and_then(|v| v.as_str()) {
                    found.push(raw.to_string());
                }
            }
        }
    }
    found
}

fn vikit_launcher_dir(env: Option<&EnvMap>, config_path: &Path, exe: &Path) -> PathBuf {
    let mut candidates = Vec::new();
    if let Some(local) = env_local_appdata(env) {
        candidates.push(local.join("VIKitLauncher"));
        let programs = local.join("Programs");
        for child in appdata_children(&programs) {
            if path_name_lower(&child).starts_with("vikit") {
                candidates.push(child);
            }
        }
    }
    if let Some(parent) = config_path.parent() {
        candidates.push(parent.to_path_buf());
    }
    if let Some(grand) = exe.parent().and_then(|p| p.parent()) {
        candidates.push(grand.to_path_buf());
    }
    for folder in candidates {
        if !safe_dir(&folder) {
            continue;
        }
        if named_file(&folder, "vikit-launcher.exe").is_some() {
            return resolve_path(&folder);
        }
    }
    exe.parent()
        .map(resolve_path)
        .unwrap_or_else(|| resolve_path(exe))
}

fn detect_vikit(env: Option<&EnvMap>) -> Vec<RunnerInstall> {
    let (local, roaming) = env_appdata_dirs(env);
    let mut configs = Vec::new();
    if let Some(l) = local {
        configs.push(l.join("VIKitLauncher").join("config.json"));
    }
    if let Some(r) = roaming {
        configs.push(r.join("VIKitLauncher").join("config.json"));
    }

    let mut installs = Vec::new();
    let mut seen_dirs = HashSet::new();
    for config_path in configs {
        if !safe_file(&config_path) {
            continue;
        }
        let Ok(text) = read_text_utf8_sig(&config_path) else {
            continue;
        };
        let Ok(data) = serde_json::from_str::<serde_json::Value>(&text) else {
            continue;
        };
        let Some(map) = data.as_object() else {
            continue;
        };
        for raw in iter_vikit_path_strings(map) {
            let Some(exe) = plausible_runtime_exe(&raw) else {
                continue;
            };
            let Some(parent) = exe.parent() else {
                continue;
            };
            let runner_dir = resolve_path(parent);
            let key = norm_path_key(&runner_dir);
            if !seen_dirs.insert(key) {
                continue;
            }
            let install_id = if installs.is_empty() {
                "vikit".to_string()
            } else {
                format!("vikit-{}", short_path_hash(&runner_dir))
            };
            let launcher_dir = vikit_launcher_dir(env, &config_path, &exe);
            let runner_exe = if exe.is_file() {
                Some(resolve_path(&exe))
            } else {
                find_runner_exe(&runner_dir)
            };
            installs.push(RunnerInstall {
                id: install_id,
                launcher: "VIKit".to_string(),
                label: "VIKit".to_string(),
                runner_dir,
                launcher_dir: Some(launcher_dir),
                runner_exe,
                detected_by: "vikit-config".to_string(),
                source_path: Some(resolve_path(&config_path)),
                is_custom: false,
            });
        }
    }
    if installs.len() > 1 {
        for item in &mut installs {
            let name = item
                .runner_dir
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            item.label = format!("VIKit ({})", name);
        }
    }
    installs
}

/// Infer the family of a manually selected package, including its wrapper and runtime.
fn runner_family(root: &Path, dir: &Path, exe: Option<&Path>) -> Option<String> {
    let root_family = launcher_family(&path_name_lower(root));
    let name = exe.map(path_name_lower).unwrap_or_default();
    let family = if root.join("Anachronic.exe").is_file()
        || (name.starts_with("vodka") && (root_family == Some("Anachronic") || root.join("Update my Vodka.cmd").is_file())) {
        "Anachronic"
    } else if suspect_native_root(dir).is_some() || name == "suspect-native.exe" {
        "Suspect"
    } else if name.starts_with("darner") || dir.join("darner_native.dll").is_file() {
        "Darner"
    } else if path_name_lower(root).starts_with("cointosser") {
        "CoinTosser"
    } else if lmb_setup(dir) || is_native_lmb_layout(dir, exe)
        || (is_lmb_runtime(&name) && root.join("larp-launcher.exe").is_file())
    {
        "LMB"
    } else if let Some(wrapper) = iter_files(root).into_iter().find_map(|entry| {
        let name = path_name_lower(&entry);
        (is_gui_wrapper_exe(&name) && !is_development_exe(&entry))
            .then(|| launcher_family(&name))
            .flatten()
    }) {
        wrapper
    } else if let Some(brand) =
        root_family.filter(|_| name.is_empty() || launcher_family(&name) == Some("Larp"))
    {
        brand
    } else if name.starts_with("tequila") || root.join("tequila-launcher.exe").is_file() {
        "Tequila"
    } else if name.starts_with("vodka-rdna") || path_name_lower(root).contains("vodka-rdna") {
        "VODKA-RDNA"
    } else if name.starts_with("vodka") || root.join("vodka-launcher.exe").is_file() {
        "VODKA"
    } else if name.starts_with("revictory") || path_name_lower(root).starts_with("revictory") || root.join("Launch-ReVIctory.bat").is_file() {
        "ReVictory"
    } else if name.starts_with("victory") && is_bogdy_launcher_root(root) {
        "Bogdy"
    } else if name.starts_with("victory") && path_name_lower(root).contains("rodrion") {
        "Rodrion"
    } else if name.starts_with("victory") {
        "VIctory"
    } else if let Some(brand) = launcher_family(&name).or(root_family) {
        brand
    } else if dir.join("hustler_game.dll").is_file() {
        "Hustler"
    } else if matches_known_runner_pattern(&name) {
        // Retain the actual spelling of recognized forks without a curated brand.
        return exe?.file_stem()?.to_str().map(str::to_owned);
    } else {
        return None;
    };
    Some(family.to_string())
}

// Treat launcher history as hints only. Resolve a real Darner runtime on disk,
// including when a stale entry names a development build.
fn configured_darner_dirs(root: &Path) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    for filename in ["launcher-config.json", "config.json", "settings.json"] {
        let path = root.join(filename);
        if !safe_file(&path) || !fs::metadata(&path).is_ok_and(|m| m.len() <= 1024 * 1024) {
            continue;
        }
        let Some(config) = read_text_utf8_sig(&path)
            .ok()
            .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        else {
            continue;
        };
        for section in [&config, &config["paths"]] {
            for key in [
                "darnerExe",
                "darner_exe",
                "larpExe",
                "exePath",
                "runnerPath",
                "installDir",
                "recentPaths",
                "recent_paths",
                "recent",
            ] {
                let value = &section[key];
                let paths = value
                    .as_array()
                    .map(Vec::as_slice)
                    .unwrap_or(std::slice::from_ref(value));
                for raw in paths.iter().take(32).filter_map(|v| v.as_str()) {
                    let path = Path::new(raw.trim());
                    if !path.is_absolute() || raw.contains('\0') {
                        continue;
                    }
                    let dir = if path_ext_lower(path) == ".exe" {
                        path.parent().unwrap_or(path)
                    } else {
                        path
                    };
                    if safe_dir(dir)
                        && (safe_file(&dir.join("darner.exe"))
                            || safe_file(&dir.join("native/darner.exe")))
                    {
                        dirs.push(dir.to_path_buf());
                    }
                }
            }
        }
    }
    dirs
}

fn darner_search_dirs(env: Option<&EnvMap>) -> Vec<PathBuf> {
    let mut containers = Vec::new();
    if let Some(profile) = env_value(env, "USERPROFILE") {
        for sub in ["Games", "Desktop", "Downloads", "Documents"] {
            containers.push(Path::new(&profile).join(sub));
        }
    }
    for key in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(path) = env_value(env, key) {
            containers.push(PathBuf::from(path));
        }
    }
    containers
        .iter()
        .flat_map(|base| appdata_children(base))
        .filter(|path| path_name_lower(path).contains("darner") && safe_dir(path))
        .collect()
}

fn detect_other_runners(env: Option<&EnvMap>) -> Vec<RunnerInstall> {
    let (local, roaming) = env_appdata_dirs(env);
    let mut roots: Vec<(PathBuf, &'static str)> = Vec::new();
    let mut seen_roots = HashSet::new();

    for base_path in [local, roaming].into_iter().flatten() {
        for container in [base_path.clone(), base_path.join("Programs")] {
            for child in appdata_children(&container) {
                let low = path_name_lower(&child);
                if low.contains("vodka")
                    || low.contains("tequila")
                    || low.contains("bogdy")
                    || low.starts_with("revictory")
                    || low.starts_with("victory")
                    || low.starts_with("kelvaroq")
                    || low.starts_with("coroq")
                {
                    continue;
                }
                let Some(label) =
                    launcher_family(&low).or_else(|| low.contains("darner").then_some("Darner"))
                else {
                    continue;
                };
                let key = norm_path_key(&child);
                if seen_roots.insert(key) {
                    roots.push((child, label));
                }
            }
        }
    }

    for dir in darner_search_dirs(env) {
        if seen_roots.insert(norm_path_key(&dir)) {
            roots.push((dir, "Darner"));
        }
    }

    let configured: Vec<_> = roots
        .iter()
        .filter(|(_, label)| *label == "Darner")
        .flat_map(|(root, _)| configured_darner_dirs(root))
        .collect();
    for dir in configured {
        if seen_roots.insert(norm_path_key(&dir)) {
            roots.push((dir, "Darner"));
        }
    }

    let mut installs = Vec::new();
    let mut seen_ids = HashSet::new();
    for (root, root_label) in roots {
        let root_resolved = resolve_path(&root);
        let mut native_packages = HashSet::new();
        for directory in iter_scan_dirs(&root, 3, 120) {
            if native_packages.iter().any(|package: &PathBuf|
                suspect_native_root(package).is_some() && directory != *package && directory.starts_with(package)) {
                continue;
            }
            if directory.ancestors().take_while(|p| *p != root).any(|d| {
                let name = path_name_lower(d);
                name == "tools" || (name == "native" && (orphaned_darner(d)
                    || d.parent().is_some_and(|p| safe_file(&p.join("darner.exe")))))
                    || (name == "bin" && d.parent().and_then(macko_runtime).is_some())
            }) { continue; }
            if suspect_native_root(&directory).is_some()
                || safe_file(&directory.join("darner.exe")) || lmb_setup(&directory)
                || macko_runtime(&directory).is_some() {
                if let Ok(mut item) = add_custom_runner(&directory) {
                    item.is_custom = false;
                    item.detected_by = "launcher-scan".into();
                    installs.push(item);
                }
                native_packages.insert(directory.clone());
                continue;
            }
            // Scan order is parent first, including packages nested under a launcher.
            if !native_packages.is_empty()
                && directory.ancestors().any(|path| {
                    path_name_lower(path) == "bin"
                        && path
                            .parent()
                            .is_some_and(|parent| native_packages.contains(parent))
                })
            {
                continue;
            }
            if dir_script_hook_host(&directory).is_some() {
                continue;
            }
            let exe = find_runner_exe(&directory);
            let native_lmb = is_native_lmb_layout(&directory, exe.as_deref());
            if native_lmb {
                native_packages.insert(directory.clone());
            } else if outer_shadowed_by_nested(&directory)
                || (directory.join("bin").is_dir() && ["Anachronic.exe", "LarpSandwich.exe"]
                    .iter().any(|name| directory.join(name).is_file())) {
                continue;
            }
            if path_name_lower(&directory) == "bin" {
                let vise_dir = directory.join("vise");
                if is_dilih_sidecar_dir(&vise_dir)
                    && dilih_sidecar_initialized(&vise_dir)
                    && !has_vise_markers(&directory)
                {
                    continue;
                }
            }
            let native_mode = native_lmb || has_native_markers(&directory);
            let dilih_sidecar =
                is_dilih_sidecar_dir(&directory) && dilih_sidecar_initialized(&directory);
            if exe.is_none() && !native_mode && !dilih_sidecar {
                continue;
            }
            let resolved = resolve_path(&directory);
            let digest = short_path_hash(&resolved);
            let darner = directory.join("darner_native.dll").is_file()
                || exe
                    .as_deref()
                    .is_some_and(|path| path_name_lower(path).starts_with("darner"));
            if root_label == "Darner" && !darner {
                continue;
            }
            let launcher_name = if native_lmb {
                "LMB"
            } else if darner {
                "Darner"
            } else {
                root_label
            };
            let slug = slug_token(launcher_name);
            let install_id = if native_mode {
                format!("{}-native-{}", slug, digest)
            } else {
                format!("{}-{}", slug, digest)
            };
            if !seen_ids.insert(install_id.clone()) {
                continue;
            }
            let suffix = if native_mode { " (Native mode)" } else { "" };
            let folder_note = if !same_path(&resolved, &root_resolved) {
                let name = resolved
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_default();
                format!(" · {}", name)
            } else {
                String::new()
            };
            installs.push(RunnerInstall {
                id: install_id,
                launcher: if native_mode {
                    format!("{} Native", launcher_name)
                } else {
                    launcher_name.to_string()
                },
                label: format!("{}{}{}", launcher_name, folder_note, suffix),
                runner_dir: resolved,
                launcher_dir: Some(root_resolved.clone()),
                runner_exe: exe,
                detected_by: if native_mode {
                    "native-runner".to_string()
                } else {
                    "launcher-scan".to_string()
                },
                source_path: Some(root_resolved.clone()),
                is_custom: false,
            });
        }
    }
    installs
}

fn add_install(installs: &mut Vec<RunnerInstall>, seen: &mut HashSet<String>, mut install: RunnerInstall) {
    let resolved = resolve_path(&install.runner_dir);
    let key = norm_path_key(&resolved);
    if !seen.insert(key) {
        return;
    }
    install.runner_dir = resolved;
    installs.push(install);
}

fn detect_script_hook_hosts(env: Option<&EnvMap>) -> Vec<RunnerInstall> {
    let (local, roaming) = env_appdata_dirs(env);
    let mut roots: Vec<(PathBuf, &'static str)> = Vec::new();
    let mut seen_roots = HashSet::new();

    for base_path in [local, roaming].into_iter().flatten() {
        for container in [base_path.clone(), base_path.join("Programs")] {
            for child in appdata_children(&container) {
                let low = path_name_lower(&child);
                if !low.starts_with("coroq") && !low.starts_with("kelvaroq") {
                    continue;
                }
                if let Some(host) = detect_script_hook_host(&child) {
                    let key = norm_path_key(&child);
                    if seen_roots.insert(key) {
                        roots.push((child, host));
                    }
                }
            }
        }
    }

    let mut installs = Vec::new();
    for (root, host) in roots {
        installs.push(build_script_hook_install(
            &root,
            host,
            "script-hook-scan",
            false,
        ));
    }
    installs
}

/// Auto-detect VISE runner installs using `env` (or OS environment when `None`).
///
/// Order is deterministic: Bogdy (selected first), VODKA and Tequila, VIKit, ReVictory/Rodrion,
/// other launcher folders, then Coroq/Kelvaroq script-hook hosts. Deduplicated by normalized `runner_dir`.
pub fn detect_runners(env: Option<&EnvMap>) -> Vec<RunnerInstall> {
    discover_installs(env, &[], Path::new("")).0
}

fn detect_base(env: Option<&EnvMap>) -> Vec<RunnerInstall> {
    let mut installs = Vec::new();
    let mut seen = HashSet::new();

    for install in detect_bogdy(env) {
        add_install(&mut installs, &mut seen, install);
    }
    for install in detect_vodka(env) {
        add_install(&mut installs, &mut seen, install);
    }
    for install in detect_vikit(env) {
        add_install(&mut installs, &mut seen, install);
    }
    for install in detect_revictory(env) {
        add_install(&mut installs, &mut seen, install);
    }
    for install in detect_other_runners(env) {
        add_install(&mut installs, &mut seen, install);
    }
    for install in detect_script_hook_hosts(env) {
        add_install(&mut installs, &mut seen, install);
    }
    installs
}

// ---------------------------------------------------------------------------
// Custom runners
// ---------------------------------------------------------------------------

fn resolve_runner_dir(root: &Path) -> Option<PathBuf> {
    if !safe_dir(root) {
        return None;
    }
    if let Some(outer) = suspect_native_root(root) { return Some(outer.join("native")); }
    if let Some(outer) = darner_root(root) { return Some(darner_bundle(outer)); }
    if orphaned_darner(root) { return None; }
    if let Some(amd) = macko_runtime(root) { return Some(amd); }
    if path_name_lower(root) == "bin" {
        if let Some(parent) = root.parent() {
            if let Some(amd) = macko_runtime(parent) { return Some(amd); }
            if is_native_lmb_root(parent) { return Some(parent.to_owned()); }
        }
    }
    if safe_file(&root.join("larp-launcher.exe")) && !is_native_lmb_layout(root,find_runner_exe(root).as_deref())
        && safe_file(&root.join("bin/larp.exe")) { return Some(root.join("bin")); }
    if lmb_setup(root) { return Some(root.to_owned()); }
    if (safe_file(&root.join("LarpSandwich.exe")) || safe_file(&root.join("Anachronic.exe")))
        && safe_dir(&root.join("bin")) { return Some(root.join("bin")); }
    let root_exe = find_runner_exe(root);
    if is_native_lmb_layout(root, root_exe.as_deref()) {
        return Some(root.to_path_buf());
    }
    if !root.join("darner.exe").is_file() {
        let native = root.join("native");
        if safe_dir(&native) && !orphaned_darner(&native) && safe_file(&native.join("darner.exe")) {
            return Some(native);
        }
    }
    let nested = find_nested_runtime_dir(root);
    if let Some(ref nested_dir) = nested {
        if !has_vise_markers(root) {
            let shadowed = match root_exe {
                None => true,
                Some(ref exe) => {
                    let name = exe
                        .file_name()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_default();
                    is_gui_wrapper_exe(&name) || !matches_known_runner_pattern(&name)
                }
            };
            if shadowed {
                return Some(nested_dir.clone());
            }
        }
    }
    if path_name_lower(root) == "bin" {
        let sidecar = root.join("vise");
        if is_dilih_sidecar_dir(&sidecar)
            && dilih_sidecar_initialized(&sidecar)
            && !has_vise_markers(root)
        {
            return Some(sidecar);
        }
    }
    if looks_like_runner_dir(root) {
        return Some(root.to_path_buf());
    }
    nested
}

/// Validate and wrap a user-supplied runner folder or executable as a `RunnerInstall`.
///
/// Resolves outer wrapper folders to nested `bin/`, `Larp/bin/`, `native/`, `amd/`,
/// `bin/vise/`, etc., routes Coroq/Kelvaroq to dedicated script-hook installs,
/// and refuses raw GTA VI game data folders (`data/ttdb`, `game_scarlett_master.exe`, `*.rpf`).
pub fn add_custom_runner(folder: &Path) -> ViseResult<RunnerInstall> {
    if folder.as_os_str().is_empty() || folder.to_string_lossy().trim().is_empty() {
        return Err(ViseError::runner("Runner path is empty."));
    }
    if !folder.exists() {
        return Err(ViseError::runner(format!(
            "Runner path does not exist: {}",
            folder.display()
        )));
    }

    let candidate_root: PathBuf;
    if folder.is_file() {
        let low_name = path_name_lower(folder);
        let is_hook_file = low_name == KELVAROQ_HOOK_NAME
            || COROQ_MARKER_DLLS.iter().any(|&dll| dll == low_name);
        if path_ext_lower(folder) != ".exe" && !is_hook_file {
            return Err(ViseError::runner(format!(
                "Expected a runner folder or .exe file: {}",
                folder.display()
            )));
        }
        if let Some(host) = detect_script_hook_host(folder) {
            return Ok(build_script_hook_install(folder, host, "custom-hook", true));
        }
        candidate_root = folder
            .parent()
            .ok_or_else(|| {
                ViseError::runner(format!("Invalid runner path: {}", folder.display()))
            })?
            .to_path_buf();
    } else if folder.is_dir() {
        if let Some(host) = detect_script_hook_host(folder) {
            return Ok(build_script_hook_install(folder, host, "custom-hook", true));
        }
        candidate_root = folder.to_path_buf();
    } else {
        return Err(ViseError::runner(format!(
            "Runner path is not a file or folder: {}",
            folder.display()
        )));
    }

    let candidate_root = candidate_root.as_path();
    if orphaned_darner(candidate_root) || orphaned_darner(&candidate_root.join("native")) {
        return Err(ViseError::runner("Darner bootstrap missing. Restore the outer darner.exe."));
    }
    let Some(resolved_root) = resolve_runner_dir(candidate_root) else {
        if has_raw_game_files(candidate_root) {
            return Err(ViseError::runner(format!(
                "'{}' looks like a raw GTA VI game data folder, not a VISE runner folder \
(select your runner/launcher folder instead).",
                folder.display()
            )));
        }
        return Err(ViseError::runner(format!(
            "'{}' does not look like a VISE runner folder \
(expected a runner executable, xinput1_4.dll, vise_core.dll, or vise-bundle.json).",
            folder.display()
        )));
    };

    let runner_dir = resolve_path(&resolved_root);
    let digest = short_path_hash(&runner_dir);
    let launcher_dir = if is_dilih_sidecar_dir(candidate_root) {
        candidate_root
            .parent()
            .and_then(Path::parent)
            .unwrap_or(candidate_root)
    } else if NESTED_HOST_DIR_NAMES.contains(&path_name_lower(candidate_root).as_str()) {
        candidate_root.parent().unwrap_or(candidate_root)
    } else {
        candidate_root
    };
    let launcher_dir = resolve_path(launcher_dir);
    let source_path = resolve_path(folder);
    let runner_exe = suspect_native_root(&runner_dir).map(|r| r.join("suspect-native.exe"))
        .or_else(|| darner_root(&runner_dir).map(|r| r.join("darner.exe")))
        .or_else(|| find_runner_exe(&runner_dir));
    let family = runner_family(&launcher_dir, &runner_dir, runner_exe.as_deref());
    let mut launcher = family.unwrap_or_else(|| "Custom".to_string());
    if is_native_lmb_layout(&runner_dir, runner_exe.as_deref()) || has_native_markers(&runner_dir) {
        launcher.push_str(" Native");
    }
    let base_name = launcher_dir
        .file_name()
        .unwrap_or_default()
        .to_string_lossy();
    let label = if launcher.eq_ignore_ascii_case(&base_name) {
        launcher.clone()
    } else {
        format!("{} ({})", launcher, base_name)
    };

    Ok(RunnerInstall {
        id: format!("custom-{}", digest),
        launcher,
        label,
        runner_dir,
        launcher_dir: Some(launcher_dir),
        runner_exe,
        detected_by: "custom".to_string(),
        source_path: Some(source_path),
        is_custom: true,
    })
}

/// Resolve persisted custom runner paths and deduplicate against `detected` and each other
/// using normalized paths (case-insensitive on Windows).
pub fn resolve_saved_custom_runners(
    paths: &[String],
    detected: &[RunnerInstall],
) -> Vec<RunnerInstall> {
    let mut seen: HashSet<String> = detected
        .iter()
        .map(|inst| norm_path_key(&inst.runner_dir))
        .collect();
    let mut resolved = Vec::new();
    for raw in paths {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let saved = Path::new(trimmed);
        // Older versions persisted the resolved runtime instead of the selected package.
        let folder = if saved.exists() { saved.to_owned() } else { current_runner_path(saved) };
        if let Ok(mut custom) = add_custom_runner(&folder) {
            custom.source_path = Some(saved.to_path_buf());
            let key = norm_path_key(&custom.runner_dir);
            if seen.insert(key) {
                resolved.push(custom);
            }
        }
    }
    resolved
}

// ---------------------------------------------------------------------------
// Launch target resolution & spawning
// ---------------------------------------------------------------------------

fn is_bogdy_launcher_root(directory: &Path) -> bool {
    if directory.components().any(|c| {
        c.as_os_str()
            .to_string_lossy()
            .eq_ignore_ascii_case("victorybogdy")
    }) {
        return true;
    }
    iter_files(directory).into_iter().any(|entry| {
        let low = path_name_lower(&entry);
        low.starts_with("victory-bogdy-launcher") && path_ext_lower(&entry) == ".exe"
    })
}

fn is_env_profile_root(directory: &Path, env: Option<&EnvMap>) -> bool {
    let resolved = norm_path_key(directory);
    let (local, roaming) = env_appdata_dirs(env);
    for base_path in [local, roaming].into_iter().flatten() {
        for candidate in [base_path.clone(), base_path.join("Programs")] {
            if norm_path_key(&candidate) == resolved {
                return true;
            }
        }
    }
    false
}

fn package_search_dirs(
    runner_dir: &Path,
    launcher_dir: Option<&Path>,
    env: Option<&EnvMap>,
) -> Vec<PathBuf> {
    let mut folders = vec![runner_dir.to_path_buf()];
    let name = path_name_lower(runner_dir);
    if NESTED_HOST_DIR_NAMES.iter().any(|&n| n == name) || is_native_mode_dir(runner_dir) {
        if let Some(parent) = runner_dir.parent() {
            folders.push(parent.to_path_buf());
        }
    }
    if name == "bin" {
        if let Some(parent) = runner_dir.parent() {
            let parent_name = path_name_lower(parent);
            if parent_name == "runtime" || parent_name == "larp" {
                if let Some(grand) = parent.parent() {
                    folders.push(grand.to_path_buf());
                }
            }
        }
    }
    if is_dilih_sidecar_dir(runner_dir) {
        if let Some(parent) = runner_dir.parent() {
            folders.push(parent.to_path_buf());
            if let Some(grand) = parent.parent() {
                folders.push(grand.to_path_buf());
            }
        }
    }
    if let Some(ld) = launcher_dir {
        if safe_dir(ld)
            && !same_path(ld, runner_dir)
            && !is_bogdy_launcher_root(ld)
            && !is_env_profile_root(ld, env)
        {
            folders.push(ld.to_path_buf());
        }
    }
    dedupe_dirs(folders)
}

fn is_safe_gui_candidate(entry: &Path) -> bool {
    if path_ext_lower(entry) != ".exe" {
        return false;
    }
    let stem = path_stem_lower(entry);
    if is_development_exe(entry) || stem.contains("victory-bogdy-launcher") {
        return false;
    }
    const BANNED: &[&str] = &[
        "*setup*",
        "*install*",
        "unins*",
        "*updat*",
        "*crash*",
        "*trainer*",
        "coroq*",
        "kelvaroq*",
    ];
    !BANNED.iter().any(|&pattern| glob_match(&stem, pattern))
}

fn gui_target(entry: &Path) -> LaunchTarget {
    let resolved = resolve_path(entry);
    let cwd = resolved
        .parent()
        .map(resolve_path)
        .unwrap_or_else(|| resolved.clone());
    LaunchTarget {
        path: resolved,
        cwd,
        kind: "exe".to_string(),
        args: Vec::new(),
        needs_console: false,
    }
}

fn find_exe_named(folders: &[PathBuf], filename: &str) -> Option<PathBuf> {
    let want = filename.to_lowercase();
    for folder in folders {
        if let Some(found) = named_file(folder, &want) {
            if path_ext_lower(&found) == ".exe" {
                return Some(found);
            }
        }
    }
    None
}

/// Tequila ships `tequila-launcher.exe` beside `tequila.exe`.
fn tequila_gui_target(runner_dir: &Path, exe: &Path) -> Option<LaunchTarget> {
    let mut sibling_dirs = vec![runner_dir.to_path_buf()];
    if let Some(parent) = runner_dir.parent() {
        sibling_dirs.push(parent.to_path_buf());
    }
    let launcher = find_exe_named(&sibling_dirs, "tequila-launcher.exe")
        .or_else(|| find_exe_named(&sibling_dirs, "tequila-launcher-x64.exe"))?;
    if same_path(&launcher, exe) {
        return None;
    }
    Some(gui_target(&launcher))
}

fn vodka_gui_target(
    runner_dir: &Path,
    exe: &Path,
    env: Option<&EnvMap>,
) -> Option<LaunchTarget> {
    let mut sibling_dirs = vec![runner_dir.to_path_buf()];
    if let Some(parent) = runner_dir.parent() {
        sibling_dirs.push(parent.to_path_buf());
    }
    if let Some(sibling) = find_exe_named(&sibling_dirs, "vodka-continued-launcher.exe")
        .or_else(|| find_exe_named(&sibling_dirs, "vodka-launcher.exe")) {
        if !same_path(&sibling, exe) {
            return Some(gui_target(&sibling));
        }
    }

    let has_configure = sibling_dirs
        .iter()
        .any(|folder| has_file_ci(folder, "configure.cmd"));
    let is_jords = has_configure && find_exe_named(&sibling_dirs, "vodka-launcher.exe").is_none();
    let runner_text = runner_dir.to_string_lossy().to_lowercase();
    let is_rdna = runner_text.contains("vodka-rdna")
        || named_file(runner_dir, "play.ps1").is_some()
        || named_file(runner_dir, "play.txt").is_some();
    if is_jords || is_rdna {
        return None;
    }

    let mut candidates = Vec::new();
    if let Some(parent) = runner_dir.parent() {
        candidates.push(parent.join("vodka-continued-launcher.exe"));
    }
    if let Some(local) = env_local_appdata(env) {
        candidates.push(local.join("VODKA").join("vodka-launcher.exe"));
        candidates.push(local.join("VODKA").join("vodka-continued-launcher.exe"));
        candidates.push(
            local
                .join("Programs")
                .join("vodka")
                .join("vodka-launcher.exe"),
        );
        candidates.push(local.join("Programs").join("vodka").join("vodka-continued-launcher.exe"));
    }
    for cand in candidates {
        if !cand.is_file() || is_reparse_point(&cand) {
            continue;
        }
        if same_path(&cand, exe) {
            continue;
        }
        return Some(gui_target(&cand));
    }
    None
}

fn vikit_gui_target(
    package_dirs: &[PathBuf],
    launcher_dir: Option<&Path>,
    env: Option<&EnvMap>,
) -> Option<LaunchTarget> {
    let mut mentions = launcher_dir
        .is_some_and(|ld| ld.to_string_lossy().to_lowercase().contains("vikit"));
    if !mentions {
        for folder in package_dirs {
            if named_file(folder, "vikit-launcher.exe").is_some() {
                mentions = true;
                break;
            }
        }
    }
    if !mentions {
        return None;
    }
    let mut folders = Vec::new();
    if let Some(ld) = launcher_dir {
        folders.push(ld.to_path_buf());
    }
    if let Some(local) = env_local_appdata(env) {
        folders.push(local.join("VIKitLauncher"));
    }
    folders.extend(package_dirs.iter().cloned());
    let deduped = dedupe_dirs(folders);
    let found = find_exe_named(&deduped, "vikit-launcher.exe")?;
    Some(gui_target(&found))
}

fn curated_gui_target(
    runner_dir: &Path,
    exe: Option<&Path>,
    package_dirs: &[PathBuf],
) -> Option<LaunchTarget> {
    let parents: Vec<PathBuf> = package_dirs
        .iter()
        .filter(|folder| !same_path(folder, runner_dir))
        .cloned()
        .collect();
    let mut parent_first = parents.clone();
    parent_first.push(runner_dir.to_path_buf());

    for &filename in CURATED_GUI_EXES {
        let beside = filename == "larpslop.exe" || filename.contains("launcher");
        let search: &[PathBuf] = if filename == "yotikz.exe" || !beside {
            &parents
        } else {
            &parent_first
        };
        let Some(found) = find_exe_named(search, filename) else {
            continue;
        };
        if exe.is_some_and(|e| same_path(&found, e)) {
            continue;
        }
        if filename == "yotikz.exe"
            && found.parent().is_some_and(|p| same_path(p, runner_dir))
        {
            continue;
        }
        return Some(gui_target(&found));
    }

    for folder in &parents {
        for entry in iter_files(folder) {
            if !path_name_lower(&entry).contains("launcher") {
                continue;
            }
            if !is_safe_gui_candidate(&entry) {
                continue;
            }
            if exe.is_some_and(|e| same_path(&entry, e)) {
                continue;
            }
            return Some(gui_target(&entry));
        }
    }
    None
}

fn secondary_script_target(
    runner_dir: &Path,
    exe: Option<&Path>,
    package_dirs: &[PathBuf],
    env: Option<&EnvMap>,
) -> Option<LaunchTarget> {
    let parents: Vec<PathBuf> = package_dirs
        .iter()
        .filter(|folder| !same_path(folder, runner_dir))
        .cloned()
        .collect();
    let name = path_name_lower(runner_dir);
    let nested = NESTED_HOST_DIR_NAMES.iter().any(|&n| n == name)
        || is_native_mode_dir(runner_dir)
        || is_dilih_sidecar_dir(runner_dir);
    let ordered: Vec<PathBuf> = if nested {
        let mut list = parents;
        list.push(runner_dir.to_path_buf());
        list
    } else {
        package_dirs.to_vec()
    };

    if env_value(env, "LARP_CONSOLE").as_deref() == Some("series-s") {
        if let Some(path) = ordered.iter().find_map(|p| named_file(p, "series-s.cmd")) {
            return Some(cmd_target(path));
        }
    }
    for &filename in SECONDARY_CMD_NAMES {
        for folder in &ordered {
            if let Some(candidate) = named_file(folder, filename) {
                let cwd = candidate
                    .parent()
                    .map(Path::to_path_buf)
                    .unwrap_or_else(|| folder.clone());
                return Some(LaunchTarget {
                    path: candidate,
                    cwd,
                    kind: "cmd".to_string(),
                    args: Vec::new(),
                    needs_console: true,
                });
            }
        }
    }

    for &filename in SECONDARY_PS1_NAMES {
        let mut search_dirs = ordered.clone();
        if filename == "start.ps1"
            && exe.is_some_and(|e| path_name_lower(e) == "larp.exe")
            && (read_game_dir_txt(runner_dir).is_some()
                || runner_dir
                    .parent()
                    .is_some_and(|p| p.join("config").join("settings.ini").is_file()))
        {
            if let Some(local) = env_local_appdata(env) {
                search_dirs.push(local.join("larp"));
            }
        }
        for folder in &search_dirs {
            if let Some(candidate) = named_file(folder, filename) {
                let cwd = candidate
                    .parent()
                    .map(Path::to_path_buf)
                    .unwrap_or_else(|| folder.clone());
                return Some(LaunchTarget {
                    path: candidate,
                    cwd,
                    kind: "ps1".to_string(),
                    args: Vec::new(),
                    needs_console: true,
                });
            }
        }
    }
    None
}

fn cmd_target(path: PathBuf) -> LaunchTarget {
    let mut target = gui_target(&path);
    target.kind = "cmd".into();
    target.needs_console = true;
    target
}

fn translation_core(name: &str) -> bool {
    matches!(name, "vodka.exe" | "vodka-continued.exe" | "tequila.exe")
}

fn direct_exe_target(runner_dir: &Path, exe: &Path, env: Option<&EnvMap>) -> LaunchTarget {
    let mut target = gui_target(exe);
    let name = path_name_lower(exe);
    if translation_core(&name) || (is_cli_run_exe(exe) && !is_native_mode_dir(runner_dir)) {
        target.needs_console = true;
        if let Some(game) = resolve_game_folder(runner_dir,None,None,env) {
            target.args = run_args(&game);
        }
    } else if matches!(name.as_str(), "larp.exe" | "hustler.exe") && has_native_markers(runner_dir) {
        target.args.push("-skipToIIS".into());
    }
    target
}

fn run_args(game: &Path) -> Vec<String> {
    vec!["run".into(), game.join(TITLE).to_string_lossy().into_owned(), "--execute".into()]
}

/// Resolve a launch target without writing to the package or starting any process.
pub fn find_launch_target(
    runner_dir: &Path,
    runner_exe: Option<&Path>,
    launcher_dir: Option<&Path>,
    env: Option<&EnvMap>,
) -> Option<LaunchTarget> {
    if detect_script_hook_host(runner_dir).is_some()
        || launcher_dir.is_some_and(|ld| detect_script_hook_host(ld).is_some())
    {
        return launcher_dir.and_then(find_script_hook_exe)
            .or_else(|| find_script_hook_exe(runner_dir)).map(|p| gui_target(&p));
    }
    if let Some(outer) = suspect_native_root(runner_dir) {
        return Some(gui_target(&outer.join("suspect-native.exe")));
    }
    if let Some(outer) = darner_root(runner_dir) {
        if let Some(script) = named_file(outer,"Start-Darner.cmd") {
            if script_game(&script).is_none_or(|p| valid_game_dir(&p).is_some()) {
                return Some(cmd_target(script));
            }
        }
        return Some(gui_target(&outer.join("darner.exe")));
    }
    if orphaned_darner(runner_dir) { return None; }
    let exe = find_runner_exe(runner_dir).or_else(|| runner_exe
        .filter(|p| safe_file(p) && !is_non_runner_exe(&path_name_lower(p))
            && p.parent().is_some_and(|d| same_path(d,runner_dir))).map(resolve_path));
    let name = exe.as_deref().map(path_name_lower).unwrap_or_default();
    if is_native_lmb_layout(runner_dir,exe.as_deref()) || lmb_setup(runner_dir) {
        if let Some(gui) = named_file(runner_dir, "larp-launcher.exe") {
            let mut target = gui_target(&gui);
            if name == "larp.exe" { target.args.push("--play".into()); }
            return Some(target);
        }
        return exe.as_deref().map(gui_target);
    }
    if name.starts_with("victory") || name.starts_with("revictory") {
        if let Some(script) = named_file(runner_dir,"Launch-ReVIctory.bat") {
            return Some(cmd_target(script));
        }
    }
    if name.starts_with("vesper") {
        if let Some(gui) = named_file(runner_dir,"VesperLauncher.exe")
            .or_else(|| named_file(runner_dir.parent()?,"VesperLauncher.exe")) {
            return Some(gui_target(&gui));
        }
    }
    if name == "larpslop.exe" { return exe.as_deref().map(gui_target); }
    if path_name_lower(runner_dir) == "amd" {
        if let Some(root) = runner_dir.parent().filter(|p| macko_runtime(p).is_some()) {
            if let Some(script) = named_file(root, "PLAY.cmd").or_else(|| named_file(root,"AMD-START-QUALITY.cmd")) {
                return Some(cmd_target(script));
            }
            let mut target = cmd_target(named_file(runner_dir,"launch.cmd")?);
            target.args.push("quality".into());
            return Some(target);
        }
    }
    let package_dirs = package_search_dirs(runner_dir, launcher_dir, env);
    if path_name_lower(runner_dir) == "bin" {
        if let Some(gui) = named_file(runner_dir.parent()?, "Anachronic.exe") {
            return Some(gui_target(&gui));
        }
    }
    if name == "larp.exe" {
        for gui in ["vodka-continued-launcher.exe","vodka-launcher.exe","tequila-launcher.exe","tequila-launcher-x64.exe"] {
            if let Some(path) = find_exe_named(&package_dirs,gui) { return Some(gui_target(&path)); }
        }
    }
    if let Some(ref e) = exe {
        let name = e
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        if glob_match(&name.to_lowercase(), "vodka*.exe") && !is_non_runner_exe(&name) {
            if let Some(vodka_gui) = vodka_gui_target(runner_dir, e, env) {
                return Some(vodka_gui);
            }
        }
        if glob_match(&name.to_lowercase(), "tequila*.exe") && !is_non_runner_exe(&name) {
            if let Some(tequila_gui) = tequila_gui_target(runner_dir, e) {
                return Some(tequila_gui);
            }
        }
    }
    if let Some(script) = find_launcher_script(runner_dir) { return Some(cmd_target(script)); }
    if let Some(vikit_gui) = vikit_gui_target(&package_dirs, launcher_dir, env) {
        return Some(vikit_gui);
    }
    if let Some(curated) = curated_gui_target(runner_dir, exe.as_deref(), &package_dirs) {
        return Some(curated);
    }
    if let Some(secondary) =
        secondary_script_target(runner_dir, exe.as_deref(), &package_dirs, env)
    {
        return Some(secondary);
    }

    let exe = exe?;
    if !exe.is_file() {
        return None;
    }
    Some(direct_exe_target(runner_dir, &exe, env))
}

fn mode_root(dir: &Path) -> &Path {
    dir.parent().filter(|_| path_name_lower(dir) == "bin").unwrap_or(dir)
}

fn hosted_script(root: &Path) -> Option<PathBuf> {
    ["PLAY.cmd", "START.cmd", "launch.cmd", "run.cmd"].iter()
        .find_map(|name| named_file(&root.join("bin"), name))
}

pub fn launch_mode_options(dir: &Path) -> Vec<&'static str> {
    let root = mode_root(dir);
    if darner_root(dir).is_some() || macko_runtime(root).is_some() { return vec![]; }
    if safe_file(&root.join("LarpSandwich.exe")) && safe_file(&root.join("START.cmd")) {
        return vec!["launcher", "classic"];
    }
    if safe_file(&root.join("larp-launcher.exe")) && safe_file(&root.join("larp.exe"))
        && (has_lmb_native_dll(root) || (safe_file(&root.join("larp_runtime.dll")) && safe_file(&root.join("larp_hal.dll"))))
        && safe_dir(&root.join("bin"))
        && (safe_file(&root.join("bin/larp.exe")) || hosted_script(root).is_some()) {
        return vec!["native", "classic"];
    }
    vec![]
}

pub fn launch_runner_process(
    runner_dir: &Path,
    runner_exe: Option<&Path>,
    launcher_dir: Option<&Path>,
    env: Option<&EnvMap>,
    saved: Option<&Path>,
    mode: Option<&str>,
) -> ViseResult<serde_json::Value> {
    let plan = plan_launch(runner_dir,runner_exe,launcher_dir,env,saved,mode)?;
    let target = plan.target;
    if !launcher_dir.is_some_and(|ld| find_script_hook_exe(ld).is_some())
        && !is_script_hook_host(runner_dir) && !(lmb_setup(runner_dir) && target.args.is_empty()) {
        let enabled = safe_file(&runner_dir.join(PROXY_ENABLED_NAME));
        let disabled = safe_file(&runner_dir.join(PROXY_DISABLED_NAME));
        if enabled && disabled { return Err(ViseError::runner("Both active and disabled XInput proxies exist. Resolve the conflict before Play.")); }
        if !enabled && !disabled { return Err(ViseError::runner("VISE is not installed in this runtime. Install VISE before Play.")); }
    }
    if target.kind == "cmd" {
        if runner_dir.join("scripts/START_PACKAGE.cmd").is_file() &&
            !std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).any(|p| p.join("pwsh.exe").is_file()) {
            return Err(ViseError::runner("Bogdy requires PowerShell 7 (pwsh.exe) on PATH."));
        }
        if let Some(game) = plan.game.as_deref() { seed_game_dir_files_if_needed(runner_dir,game,&target)?; }
    }

    let mut cmd = match target.kind.as_str() {
        "cmd" => {
            #[cfg(windows)]
            {
                let mut c = Command::new("cmd.exe");
                c.args(["/d", "/c"]).arg(target.path.file_name().unwrap()).args(&target.args);
                c
            }
            #[cfg(not(windows))]
            {
                let mut c = Command::new(&target.path);
                c.args(&target.args);
                c
            }
        }
        "ps1" => {
            #[cfg(windows)]
            {
                let mut c = Command::new("powershell.exe");
                c.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
                    .arg(&target.path)
                    .args(&target.args);
                c
            }
            #[cfg(not(windows))]
            {
                let mut c = Command::new("pwsh");
                c.args(["-NoProfile", "-File"])
                    .arg(&target.path)
                    .args(&target.args);
                c
            }
        }
        _ => {
            let mut c = Command::new(&target.path);
            c.args(&target.args);
            c
        }
    };

    cmd.current_dir(&target.cwd);

    cmd.envs(plan.vars);
    if plan.darner { cmd.env_remove("LARP_GAME_DIR"); }
    if !target.needs_console { cmd.stdin(Stdio::null()); }
    #[cfg(windows)]
    cmd.creation_flags(if target.needs_console { CREATE_NEW_CONSOLE } else { DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP });
    let exe_name = target.path.file_name().unwrap_or_default().to_string_lossy();
    let pid = spawn_watched(cmd,&exe_name)?;
    Ok(serde_json::json!({
        "ok": true,
        "exe": exe_name,
        "path": target.path.to_string_lossy().to_string(),
        "pid": pid,
    }))
}

// ---------------------------------------------------------------------------
// Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::BUNDLE_MANIFEST_SCHEMA;

    fn touch_bytes(path: &Path, bytes: &[u8]) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, bytes).unwrap();
    }

    fn touch_exe(path: &Path) {
        touch_bytes(path, b"MZ");
    }

    fn touch_text(path: &Path, text: &str) {
        touch_bytes(path, text.as_bytes());
    }

    fn make_runner(root: &Path, rel: &str, version: &str) -> PathBuf {
        let dir = root.join(rel);
        fs::create_dir_all(dir.join("plugins")).unwrap();
        fs::create_dir_all(dir.join("scripts")).unwrap();
        touch_exe(&dir.join("larp.exe"));
        touch_exe(&dir.join(PROXY_ENABLED_NAME));
        touch_exe(&dir.join(CORE_LIBRARY_NAME));
        touch_text(&dir.join(VISE_INI_NAME), "[vise]\nlog_level=info\n");
        touch_text(&dir.join(VISE_LOG_NAME), "[INFO] boot\n");
        touch_exe(&dir.join("plugins").join("vise-menu.asi"));
        touch_exe(&dir.join("plugins").join("vise-luau.asi"));
        touch_text(&dir.join("scripts").join("hello.luau"), "print('hi')\n");
        let manifest = serde_json::json!({
            "schema": BUNDLE_MANIFEST_SCHEMA,
            "version": version,
            "abi": "1.7",
            "target_build": "1.0.2.1",
            "platform": "windows-x64",
        });
        touch_text(
            &dir.join(MANIFEST_FILE_NAME),
            &serde_json::to_string_pretty(&manifest).unwrap(),
        );
        dir
    }

    fn env_pair(local: &Path, roaming: &Path) -> EnvMap {
        let mut env = EnvMap::new();
        env.insert(
            "LOCALAPPDATA".to_string(),
            local.to_string_lossy().to_string(),
        );
        env.insert(
            "APPDATA".to_string(),
            roaming.to_string_lossy().to_string(),
        );
        env
    }

    #[test]
    fn darner_discovery_and_play_ignore_development_builds() {
        let tmp = tempfile::tempdir().unwrap();
        let local = tmp.path().join("local");
        let mut env = env_pair(&local, &tmp.path().join("roaming"));
        env.insert(
            "USERPROFILE".into(),
            tmp.path().to_string_lossy().into_owned(),
        );
        let app = local.join("Programs/app.darner.launcher");
        let portable = tmp.path().join("Games/Portable Darner");
        let external = tmp.path().join("outside");
        let recent = tmp.path().join("recent/native");
        let config = serde_json::json!({
            "paths": {"darnerExe": external.join("darner-test.exe")},
            "recentPaths": [recent.parent().unwrap(), "relative", tmp.path().join("unknown")]
        });
        touch_text(&app.join("launcher-config.json"), &config.to_string());
        touch_exe(&tmp.path().join("unknown/random.exe"));
        let dirs = [app.clone(), app.join("native"), portable, external, recent];
        for dir in &dirs {
            touch_exe(&dir.join("darner-test.exe"));
            touch_exe(&dir.join("darner.exe"));
        }
        let found = detect_runners(Some(&env));
        assert_eq!(found.len(), dirs.len()-1);
        for dir in dirs.iter().filter(|dir| **dir != app.join("native")) {
            let install = found
                .iter()
                .find(|i| same_path(&i.runner_dir, dir))
                .unwrap();
            let family = if dir.ends_with("native") {
                "Darner Native"
            } else {
                "Darner"
            };
            assert_eq!(install.launcher, family);
            let good = dir.join("darner.exe");
            let stale = dir.join("darner-test.exe");
            let manual = add_custom_runner(&stale).unwrap();
            assert_eq!(manual.launcher, family);
            for candidate in [install.runner_exe.as_deref(), manual.runner_exe.as_deref()] {
                assert!(same_path(candidate.unwrap(), &good));
            }
            let target = find_launch_target(dir, Some(&stale), None, Some(&env)).unwrap();
            assert!(same_path(&target.path, &good));
            assert!(same_path(&target.cwd, dir));
        }
        fs::remove_file(app.join("darner.exe")).unwrap();
        touch_exe(&app.join("bin/vise_core.dll"));
        let native = add_custom_runner(&app).unwrap();
        assert!(same_path(&native.runner_dir, &app.join("native")));
    }

    #[test]
    fn development_exes_are_excluded_from_all_launch_paths() {
        let tmp = tempfile::tempdir().unwrap();
        for name in [
            "Darner-test.exe",
            "victory_TEST.exe",
            "larp-debug.exe",
            "hustler-bench.exe",
            "Kelvaroq_debug.exe",
            "Coroq-test.exe",
        ] {
            let dir = tmp.path().join(name);
            let exe = dir.join(name);
            touch_exe(&exe);
            assert!(find_runner_exe(&dir).is_none());
            assert!(find_script_hook_exe(&dir).is_none());
            assert!(add_custom_runner(&dir).is_err());
            assert!(find_launch_target(&dir, Some(&exe), None, Some(&EnvMap::new())).is_none());
        }
        let host = tmp.path().join("hook");
        touch_exe(&host.join("Coroq-test.exe"));
        touch_exe(&host.join("Coroq.exe"));
        let hook = add_custom_runner(&host).unwrap();
        assert_eq!(path_name_lower(&hook.runner_exe.unwrap()), "coroq.exe");
    }

    #[test]
    fn custom_families_are_inferred_again_on_reload() {
        let tmp = tempfile::tempdir().unwrap();
        for (i, (exe, family)) in [
            ("tequila.exe", "Tequila"),
            ("vodka.exe", "VODKA"),
            ("vodka-rdna.exe", "VODKA-RDNA"),
            ("Anachronic.exe", "Anachronic"),
            ("Hustler-AMD.exe", "Hustler"),
            ("victory-amd.exe", "VIctory"),
            ("LarpSandwich.exe", "LarpSandwich"),
            ("LarpMoreBetter.exe", "LMB Native"),
            ("darner.exe", "Darner"),
            ("unknown.exe", "Custom"),
        ]
        .iter()
        .enumerate()
        {
            let dir = tmp.path().join(format!("package-{i}"));
            touch_exe(&dir.join("vise_core.dll"));
            assert_eq!(add_custom_runner(&dir).unwrap().launcher, "Custom");
            touch_exe(&dir.join(exe));
            assert_eq!(add_custom_runner(&dir).unwrap().launcher, *family);
            let saved = vec![dir.to_string_lossy().into_owned()];
            let loaded = resolve_saved_custom_runners(&saved, &[]);
            assert_eq!(loaded.len(), 1);
            assert_eq!(loaded[0].launcher, *family);
            assert!(loaded[0].label.contains(family));
            assert!(loaded[0].is_custom);
            assert!(same_path(
                loaded[0].runner_exe.as_ref().unwrap(),
                &dir.join(exe)
            ));
        }
    }

    #[test]
    fn nested_lmb_upgrade_ignores_legacy_bin_and_its_subdirectories() {
        let tmp = tempfile::tempdir().unwrap();
        let local = tmp.path().join("local");
        let env = env_pair(&local, &tmp.path().join("roaming"));
        let package = local.join("LarpLauncher/LMB-0.9.0");
        touch_exe(&package.join("larp.exe"));
        touch_exe(&package.join("Bin/larp.exe"));
        touch_exe(&package.join("Bin/backup/larp.exe"));
        let detected = detect_runners(Some(&env));
        assert_eq!(detected.len(), 1);
        assert_eq!(detected[0].launcher, "LMB Native");
        assert!(same_path(&detected[0].runner_dir, &package));
    }

    #[test]
    fn lmb_legacy_native_and_upgraded_layouts_have_one_active_runtime() {
        let tmp = tempfile::tempdir().unwrap();
        let base = resolve_path(tmp.path());
        let local = base.join("local");
        let env = env_pair(&local, &base.join("roaming"));
        let root = local.join("larp-more-better");
        let bin = root.join("bin");
        touch_exe(&root.join("larp-launcher.exe"));
        touch_exe(&bin.join("larp.exe"));
        touch_exe(&bin.join("vise_core.dll"));
        let old = add_custom_runner(&root).unwrap();
        assert_eq!(old.launcher, "LMB");
        assert!(same_path(&old.runner_dir, &bin));
        let old_target = find_launch_target(&bin, None, Some(&root), Some(&env)).unwrap();
        assert!(same_path(&old_target.path, &root.join("larp-launcher.exe")));
        touch_text(&root.join("START.cmd"), "@echo off");
        assert!(!is_native_mode_dir(&bin));
        fs::remove_file(root.join("START.cmd")).unwrap();
        let saved = vec![bin.to_string_lossy().into_owned()];
        for marker in ["larp_runtime.dll", "larp_hal.dll", "larp-manifest.json", "moonshot-setup.json"] {
            touch_exe(&root.join(marker));
            assert_eq!(add_custom_runner(&root).unwrap().runner_dir,bin);
        }
        touch_exe(&root.join("larp.exe"));
        let detected = detect_runners(Some(&env));
        assert_eq!(detected.len(),1);
        let restored = resolve_saved_custom_runners(&saved,&[]);
        for item in [&add_custom_runner(&root).unwrap(), &detected[0], &restored[0]] {
            assert!(same_path(&item.runner_dir,&root));
            assert_eq!(item.launcher,"LMB Native");
            assert!(layout_warning(&item.runner_dir).unwrap().contains("bin"));
            let target = find_launch_target(&item.runner_dir,item.runner_exe.as_deref(),item.launcher_dir.as_deref(),Some(&env)).unwrap();
            assert_eq!(target.args,["--play"]);
            assert!(same_path(&target.path,&root.join("larp-launcher.exe")));
            assert!(same_path(&target.cwd,&root));
        }
    }

    #[test]
    fn suspect_native_nested_runtime_keeps_outer_bootstrap() {
        let tmp = tempfile::tempdir().unwrap();
        let root = resolve_path(tmp.path()).join("Suspect/native");
        let inner = root.join("native");
        for dll in ["darner_native.dll", "suspect_native.dll"] {
            touch_exe(&root.join("suspect-native.exe"));
            touch_exe(&inner.join("suspect-native.exe"));
            touch_exe(&inner.join("darner-native.exe"));
            touch_exe(&inner.join(dll));
            for selected in [&root, &inner, &inner.join("suspect-native.exe")] {
                let item = add_custom_runner(selected).unwrap();
                assert_eq!(item.runner_dir, inner);
                assert_eq!(item.launcher, "Suspect Native");
                assert_eq!(item.runner_exe, Some(root.join("suspect-native.exe")));
                assert_eq!(current_runner_path(selected), inner);
                let target = find_launch_target(&item.runner_dir, item.runner_exe.as_deref(),
                    item.launcher_dir.as_deref(), None).unwrap();
                assert_eq!(target.path, root.join("suspect-native.exe"));
                assert_eq!(target.cwd, root);
            }
            let env = EnvMap::from([("LOCALAPPDATA".into(), tmp.path().to_string_lossy().into_owned())]);
            let detected = detect_other_runners(Some(&env));
            assert_eq!(detected.len(), 1);
            assert_eq!(detected[0].runner_dir, inner);
            assert_eq!(detected[0].launcher, "Suspect Native");
            fs::remove_file(inner.join(dll)).unwrap();
        }
        fs::remove_file(root.join("suspect-native.exe")).unwrap();
        assert!(add_custom_runner(&inner).is_err());
    }

    #[test]
    fn darner_bootstrap_proxy_precedence_and_scoped_game_override() {
        let tmp = tempfile::tempdir().unwrap();
        let base = resolve_path(tmp.path());
        let root = base.join("Darner");
        let native = root.join("native");
        let game = base.join("Game");
        let mut env = EnvMap::new();
        for name in ["darner.exe","darner-test.exe","native/darner.exe","native/darner-native.exe"] {
            touch_exe(&root.join(name));
        }
        assert_eq!(plan_launch(&root,None,None,Some(&env),None,None).err().unwrap().kind,"no_game_dir");
        touch_exe(&game.join(TITLE));
        for selected in [&root,&native] {
            let item = add_custom_runner(selected).unwrap();
            assert_eq!(item.runner_dir,root);
            let plan = plan_launch(selected,Some(&native.join("darner.exe")),None,Some(&env),None,None).unwrap();
            assert_eq!(plan.target.path,root.join("darner.exe"));
            assert!(plan.target.args.is_empty() && plan.darner);
            assert_eq!(plan.vars,EnvMap::from([("DARNER_GAME_DIR".into(),game.to_string_lossy().into_owned())]));
        }
        touch_exe(&native.join(PROXY_ENABLED_NAME));
        assert_eq!(add_custom_runner(&root).unwrap().runner_dir,native);
        touch_exe(&root.join(PROXY_ENABLED_NAME));
        assert_eq!(current_runner_path(&root),native);
        assert!(layout_warning(&native).is_some());
        touch_text(&root.join("Start-Darner.cmd"),&format!("set \"DARNER_GAME_DIR={}\"\n",game.display()));
        let plan = plan_launch(&native,None,Some(&root),Some(&env),None,None).unwrap();
        assert_eq!(path_name_lower(&plan.target.path),"start-darner.cmd");
        assert_eq!(plan.target.cwd,root);
        touch_text(&root.join("Start-Darner.cmd"),&format!("set \"DARNER_GAME_DIR={}\"\n",game.join("gone").display()));
        env.insert("DARNER_GAME_DIR".into(),game.to_string_lossy().into_owned());
        let plan = plan_launch(&native,None,None,Some(&env),None,None).unwrap();
        assert_eq!(plan.target.path,root.join("darner.exe"));
        assert!(plan.vars.is_empty());
        touch_exe(&root.join(TITLE));
        assert!(plan_launch(&root,None,None,Some(&EnvMap::new()),None,None).unwrap().vars.is_empty());
        fs::remove_file(root.join("darner.exe")).unwrap();
        assert!(add_custom_runner(&native).is_err());
        assert!(find_launch_target(&native,None,None,Some(&env)).is_none());
    }

    #[test]
    fn launch_modes_require_two_working_targets_and_keep_darner_outer() {
        let tmp = tempfile::tempdir().unwrap();
        let root = resolve_path(tmp.path());
        let env = EnvMap::new();
        let game = root.join("game");
        touch_exe(&game.join(TITLE));
        let plan = |dir: &Path, mode| plan_launch(dir, None, None, Some(&env), Some(&game), Some(mode)).unwrap().target;
        let lmb = root.join("LMB");
        for file in ["larp-launcher.exe","larp.exe","bin/larp.exe"] { touch_exe(&lmb.join(file)); }
        assert!(launch_mode_options(&lmb).is_empty());
        touch_exe(&lmb.join("larp_native.dll"));
        assert_eq!(launch_mode_options(&lmb), ["native","classic"]);
        let native = plan(&lmb,"native");
        assert_eq!(native.path,lmb.join("larp-launcher.exe"));
        assert_eq!(native.cwd,lmb);
        assert_eq!(native.args,["--play"]);
        let classic = plan(&lmb,"classic");
        assert_eq!(classic.path,lmb.join("bin/larp.exe"));
        assert_eq!(classic.args,run_args(&game));
        let sandwich = root.join("LarpSandwich");
        touch_exe(&sandwich.join("LarpSandwich.exe"));
        touch_text(&sandwich.join("START.cmd"),"");
        let bin = sandwich.join("bin");
        touch_exe(&bin.join("larp.exe"));
        assert_eq!(launch_mode_options(&bin),["launcher","classic"]);
        assert_eq!(plan(&bin,"launcher").path,sandwich.join("LarpSandwich.exe"));
        assert_eq!(plan(&bin,"classic").path,sandwich.join("START.cmd"));
        let darner = root.join("Darner");
        touch_exe(&darner.join("darner.exe"));
        touch_exe(&darner.join("native/darner.exe"));
        assert!(launch_mode_options(&darner).is_empty());
        assert_eq!(plan(&darner.join("native"),"classic").path,darner.join("darner.exe"));
    }

    #[test]
    fn moonshot_setup_and_direct_source_beat_stale_parent() {
        let tmp = tempfile::tempdir().unwrap();
        let base = resolve_path(tmp.path());
        let root = base.join("portable");
        let env = EnvMap::new();
        for tool in ["larp-convert.exe","larp-baker.exe","larp-shader-baker.exe"] {
            touch_exe(&root.join(tool));
            assert!(find_runner_exe(&root).is_none());
        }
        touch_exe(&root.join("larp-launcher.exe"));
        let setup = add_custom_runner(&root).unwrap();
        assert!(plan_launch(&setup.runner_dir,None,None,Some(&env),None,None).unwrap().target.args.is_empty());
        fs::remove_file(root.join("larp-launcher.exe")).unwrap();
        for name in ["larp.exe","larp_runtime.dll","larp_hal.dll"] { touch_exe(&root.join(name)); }
        assert!(is_native_lmb_root(&root));
        let stale = base.join("old");
        let game = base.join("recorded");
        for g in [&game,&stale] { touch_exe(&g.join(TITLE)); }
        touch_text(&base.join("game-dir.txt"),&stale.to_string_lossy());
        touch_text(&root.join("lmb.toml"),&format!("[meta]\ngame_dir = '{}'\ndata_dir = 'data'\n",game.display()));
        assert_eq!(moonshot_source(&root),Some(game.clone()));
        touch_text(&root.join("larp-game-dir.txt"),&game.to_string_lossy());
        let plan = plan_launch(&root,None,None,Some(&env),Some(&stale),None).unwrap();
        assert_eq!(plan.target.path,root.join("larp.exe"));
        assert!(plan.target.args.is_empty() && !plan.target.needs_console);
        assert_eq!(plan.vars["LARP_GAME_DIR"],game.to_string_lossy());
        assert_eq!(plan.vars["LARP_CONFIG"],root.join("lmb.toml").to_string_lossy());
        assert_eq!(plan.vars["LARP_DATA_DIR"],root.join("data").to_string_lossy());
    }

    #[test]
    fn translation_gui_and_bare_core_contracts() {
        let tmp = tempfile::tempdir().unwrap();
        let base = resolve_path(tmp.path());
        let game = base.join("Game Files");
        touch_exe(&game.join(TITLE));
        let env = EnvMap::new();
        for (core,gui) in [("vodka.exe","vodka-launcher.exe"),("vodka-continued.exe","vodka-continued-launcher.exe"),
            ("tequila.exe","tequila-launcher.exe"),("tequila.exe","tequila-launcher-x64.exe")] {
            let dir = base.join(gui);
            let cache = dir.join("managed");
            let shader = dir.join("replacements");
            touch_exe(&dir.join(core));
            touch_text(&dir.join("launcher-config.json"),&serde_json::json!({"paths":{
                "gameDir":game,"cacheDir":cache,"shaderReplace":shader,"larpExe":dir.join(core)}}).to_string());
            let plan = plan_launch(&dir,None,None,Some(&env),None,None).unwrap();
            assert_eq!(plan.target.path,dir.join(core));
            assert_eq!(plan.target.args,run_args(&game));
            assert_eq!(plan.vars,EnvMap::from([("LARP_GAME_DIR".into(),game.to_string_lossy().into_owned()),
                ("LARP_CACHE_DIR".into(),cache.to_string_lossy().into_owned()),
                ("LARP_SHADER_REPLACE".into(),shader.to_string_lossy().into_owned())]));
            touch_exe(&dir.join(gui));
            touch_text(&dir.join("PLAY.cmd"),"");
            let plan = plan_launch(&dir,None,None,Some(&env),None,None).unwrap();
            assert_eq!(plan.target.path,dir.join(gui));
            assert!(plan.target.args.is_empty() && plan.vars.is_empty());
        }
    }

    #[test]
    fn sibling_discovery_resolves_wrappers_and_rejects_unrelated_folders() {
        let tmp = tempfile::tempdir().unwrap();
        let root = resolve_path(tmp.path()).join("packages");
        let game = root.join("Title");
        touch_exe(&game.join(TITLE));
        let env = EnvMap::new();
        let fixtures = [
            ("ReVIctory-v0.6.0","victory.exe","Launch-ReVIctory.bat"),
            ("Vesper-v0.9.3","vesper/vesper.exe","VesperLauncher.exe"),
            ("LarpCity","Larp/bin/larp.exe","Larp/series-x.cmd"),
            ("CNF-Larp","bin/larp.exe","series-x.cmd"),
            ("LARPSLOP-1","LARPSLOP/larp.exe","LARPSLOP/larpslop.exe"),
            ("VIctory-Bogdy-v2.5.0","victory-amd.exe","PLAY.cmd"),
            ("CoinTosser","bin/larp.exe","PLAY.cmd"),
            ("LarpSandwich","bin/larp.exe","START.cmd"),
            ("Anachronic-1.0.1","bin/hustler.exe","Anachronic.exe"),
        ];
        for (name, exe, target) in fixtures {
            touch_exe(&root.join(name).join(exe));
            touch_text(&root.join(name).join(target),"");
        }
        for name in ["LarpSandwich/LarpSandwich.exe","CoinTosser/bin/hustler_game.dll","LarpCity/Larp/series-s.cmd",
            "VIctory-Bogdy-v2.5.0/VIctory-Bogdy-Launcher.exe","cache/larp.exe",".hidden/larp.exe",
            "random/other.exe","Belobug/target/diag/victory.exe","tools/larp-baker.exe","deep/unrelated/larp.exe"] {
            touch_exe(&root.join(name));
        }
        let seed = root.join("ReVIctory-v0.6.0").to_string_lossy().into_owned();
        let (found,g) = discover_installs(Some(&env),&[seed.clone(),seed],Path::new(""));
        assert_eq!(g,Some(game.clone()));
        assert_eq!(found.len(),fixtures.len(),"{found:#?}");
        for (name,exe,target) in fixtures {
            let folder = root.join(name);
            let dir = folder.join(exe).parent().unwrap().to_owned();
            let item = found.iter().find(|i| same_path(&i.runner_dir,&dir)).unwrap();
            assert!(!item.is_custom);
            let plan = plan_launch(&dir,item.runner_exe.as_deref(),item.launcher_dir.as_deref(),Some(&env),Some(&game),None).unwrap();
            assert!(same_path(&plan.target.path,&folder.join(target)),"{name} {:?}",plan.target.path);
            assert!(plan.target.args.is_empty());
            if target.ends_with(".exe") { assert!(plan.vars.is_empty()); }
        }
        let sandwich = root.join("LarpSandwich");
        fs::remove_file(sandwich.join("START.cmd")).unwrap();
        assert_eq!(find_launch_target(&sandwich.join("bin"),None,Some(&sandwich),Some(&env)).unwrap().path,sandwich.join("LarpSandwich.exe"));
    }

    #[test]
    fn hook_hosts_only_select_public_gui_even_with_saved_engine() {
        let tmp = tempfile::tempdir().unwrap();
        let base = resolve_path(tmp.path());
        for host in ["Kelvaroq","Coroq"] {
            let dir = base.join(host);
            let engine = dir.join("native").join(format!("{host}-engine.exe"));
            touch_exe(&engine);
            touch_exe(&dir.join(format!("{host}-cli.exe")));
            assert!(find_launch_target(&dir,Some(&engine),None,None).is_none());
            let gui = dir.join(format!("{host}.exe"));
            touch_exe(&gui);
            let plan = plan_launch(&dir.join("VISE-Hook"),Some(&engine),Some(&dir),None,None,None).unwrap();
            assert_eq!(plan.target.path,gui);
            assert!(plan.vars.is_empty() && plan.target.args.is_empty());
        }
    }

    #[cfg(windows)]
    #[test]
    fn read_only_local_package_plans_when_present() {
        let Some(base) = std::env::var_os("VISE_TEST_PACKAGE_ROOT").map(PathBuf::from) else {return};
        let game = base.join("GTA6.Xbox.v1.0.2.1-CYBERLEEK");
        let env = EnvMap::new();
        let (items,found) = discover_installs(Some(&env),&[base.join("Darner-Native").to_string_lossy().into_owned()],Path::new(""));
        assert_eq!(found,Some(game.clone()));
        for (name,script) in [("Darner-Native","Start-Darner.cmd"),("Hustler-AMD-Macko","PLAY.cmd")] {
            let package = base.join(name);
            let matching: Vec<_> = items.iter().filter(|i| i.runner_dir.starts_with(&package)).collect();
            assert_eq!(matching.len(),1,"{matching:?}");
            let item = matching[0];
            let plan = plan_launch(&item.runner_dir,item.runner_exe.as_deref(),item.launcher_dir.as_deref(),Some(&env),None,None).unwrap();
            assert!(same_path(&plan.target.path,&package.join(script)));
            if plan.darner { assert_eq!(plan.vars["DARNER_GAME_DIR"],game.to_string_lossy()); }
            else { assert_eq!(item.runner_dir,package.join("amd")); }
            println!("{} -> {} {:?}",item.runner_dir.display(),plan.target.path.display(),plan.vars);
        }
    }

    #[test]
    fn detect_bogdy_versions_prefers_selected_and_play_cmd() {
        let tmp = tempfile::tempdir().unwrap();
        let local = tmp.path().join("local");
        let roaming = tmp.path().join("roaming");
        let runner_a = make_runner(
            tmp.path(),
            "local/VIctoryBogdy/launcher/versions/1.0.1.0",
            "0.9.8",
        );
        let runner_b = make_runner(
            tmp.path(),
            "local/VIctoryBogdy/launcher/versions/1.0.2.1",
            "0.9.9",
        );
        let launcher = local.join("VIctoryBogdy").join("launcher");
        touch_text(
            &launcher.join("config.json"),
            r#"{"selected": "1.0.1.0"}"#,
        );
        touch_exe(&launcher.join("VIctory-Bogdy-Launcher.exe"));
        touch_text(&runner_a.join("PLAY.cmd"), "@echo off\r\n");

        let version_c = launcher.join("versions").join("1.0.0.9");
        touch_exe(&version_c.join("victory-amd.exe"));

        // Non-runner folder must be ignored.
        touch_text(&launcher.join("versions").join("notes").join("readme.txt"), "hi");

        let env = env_pair(&local, &roaming);
        let installs = detect_runners(Some(&env));
        let ids: Vec<&str> = installs.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids, vec!["bogdy-1.0.1.0", "bogdy-1.0.0.9", "bogdy-1.0.2.1"]);
        assert_eq!(installs[0].launcher, "Bogdy");
        assert_eq!(installs[0].label, "VIctory/Bogdy 1.0.1.0 (selected)");
        assert!(same_path(&installs[0].runner_dir, &runner_a));
        assert!(same_path(&installs[2].runner_dir, &runner_b));

        // PLAY.cmd wins over VIctory-Bogdy-Launcher.exe.
        let target = find_launch_target(
            &installs[0].runner_dir,
            installs[0].runner_exe.as_deref(),
            installs[0].launcher_dir.as_deref(),
            Some(&env),
        )
        .unwrap();
        assert_eq!(target.kind, "cmd");
        assert!(target.needs_console);
        assert_eq!(path_name_lower(&target.path), "play.cmd");
        assert!(same_path(&target.cwd, &runner_a));
    }

    #[test]
    fn detect_tequila_config_beside_vodka() {
        let tmp = tempfile::tempdir().unwrap();
        let local = tmp.path().join("local");
        let roaming = tmp.path().join("roaming");
        let env = env_pair(&local, &roaming);

        // The layout of a Tequila release: the runner beside its launcher, and the
        // starter of the optional native version one folder down.
        let tequila = tmp.path().join("tequila-win64");
        touch_exe(&tequila.join("tequila.exe"));
        touch_exe(&tequila.join("tequila-launcher.exe"));
        touch_exe(&tequila.join("native").join("tequila-native.exe"));
        let cfg = roaming
            .join("app.tequila.launcher")
            .join("launcher-config.json");
        let payload = serde_json::json!({
            "paths": { "larpExe": tequila.join("tequila.exe").to_string_lossy().to_string() }
        });
        touch_text(&cfg, &payload.to_string());

        let installs = detect_runners(Some(&env));
        assert_eq!(installs.len(), 1);
        assert_eq!(installs[0].id, "tequila");
        assert_eq!(installs[0].launcher, "Tequila");
        assert_eq!(installs[0].label, "Tequila");
        assert!(same_path(&installs[0].runner_dir, &tequila));
        let exe = installs[0].runner_exe.clone().unwrap();
        assert_eq!(path_name_lower(&exe), "tequila.exe");
        assert!(find_runner_exe(&tequila.join("native")).is_none());

        // Play starts Tequila's own launcher, not the runner without its settings.
        let target = find_launch_target(
            &installs[0].runner_dir,
            installs[0].runner_exe.as_deref(),
            installs[0].launcher_dir.as_deref(),
            Some(&env),
        )
        .unwrap();
        assert_eq!(target.kind, "exe");
        assert_eq!(path_name_lower(&target.path), "tequila-launcher.exe");

        // VODKA beside it keeps its own id and name.
        let vodka = make_runner(tmp.path(), "vodka_runtime", "1.0.0");
        touch_exe(&vodka.join("vodka.exe"));
        let vodka_cfg = roaming.join("app.skuza.vodka").join("launcher-config.json");
        let payload = serde_json::json!({
            "paths": { "larpExe": vodka.join("vodka.exe").to_string_lossy().to_string() }
        });
        touch_text(&vodka_cfg, &payload.to_string());
        let installs = detect_runners(Some(&env));
        let ids: Vec<&str> = installs.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids, vec!["vodka", "tequila"]);
        assert_eq!(installs[0].launcher, "VODKA");
        assert_eq!(installs[1].launcher, "Tequila");
        assert!(same_path(&installs[1].runner_dir, &tequila));
    }

    #[test]
    fn detect_vodka_config_and_continued_and_rdna() {
        let tmp = tempfile::tempdir().unwrap();
        let local = tmp.path().join("local");
        let roaming = tmp.path().join("roaming");
        let env = env_pair(&local, &roaming);

        // Empty env never touches real user profile.
        assert!(detect_runners(Some(&EnvMap::new())).is_empty());

        let runtime = make_runner(tmp.path(), "vodka_runtime", "1.0.0");
        let cfg = roaming.join("app.skuza.vodka").join("launcher-config.json");
        let payload = serde_json::json!({
            "paths": { "larp_exe": runtime.join("larp.exe").to_string_lossy().to_string() }
        });
        touch_text(&cfg, &format!("\u{FEFF}{}", payload));

        // Sibling vodka-continued layout under LOCALAPPDATA.
        let continued = local.join("vodka-continued").join("bin");
        touch_exe(&continued.join("vodka.exe"));

        // vodka-rdna with play.ps1 + play.txt.
        let rdna = tmp.path().join("vodka-rdna");
        touch_exe(&rdna.join("vodka.exe"));
        touch_text(&rdna.join("play.ps1"), "Write-Output hi\r\n");
        touch_text(&rdna.join("play.txt"), r"D:\Games\GTA6");

        let installs = detect_runners(Some(&env));
        assert_eq!(installs.len(), 3);
        assert!(installs.iter().any(|i| same_path(&i.runner_dir, &rdna)));
        assert_eq!(installs[0].id, "vodka");
        assert_eq!(installs[0].launcher, "VODKA");
        assert!(same_path(&installs[0].runner_dir, &runtime));
        assert!(same_path(&installs[1].runner_dir, &continued));

        // vodka-rdna launches play.ps1 rather than VODKA GUI.
        let rdna_inst = add_custom_runner(&rdna).unwrap();
        let target = find_launch_target(
            &rdna_inst.runner_dir,
            rdna_inst.runner_exe.as_deref(),
            rdna_inst.launcher_dir.as_deref(),
            Some(&env),
        )
        .unwrap();
        assert_eq!(target.kind, "ps1");
        assert!(target.needs_console);
        assert_eq!(path_name_lower(&target.path), "play.ps1");
    }

    #[test]
    fn detect_rodrion_and_dilih_sidecar_and_nested_guis() {
        let tmp = tempfile::tempdir().unwrap();
        let local = tmp.path().join("local");
        let roaming = tmp.path().join("roaming");
        let env = env_pair(&local, &roaming);

        // VIctory-Rodrion with nested Classy/bin/victory.exe.
        let rodrion = local.join("VIctory-Rodrion");
        touch_text(&rodrion.join("victory.toml"), "name = 'rodrion'\n");
        touch_exe(&rodrion.join("Classy").join("Classy.exe"));
        touch_exe(&rodrion.join("Classy").join("bin").join("victory.exe"));

        // DILIH >= 1.4 with initialized bin/vise sidecar.
        let dilih = local.join("dilih-stable-install");
        touch_exe(&dilih.join("dilih-stable.exe"));
        touch_exe(&dilih.join("bin").join("larp.exe"));
        touch_exe(&dilih.join("bin").join("vise").join(CORE_LIBRARY_NAME));

        // Ryuki with Larp/bin/larp.exe.
        let ryuki = local.join("Ryuki");
        touch_exe(&ryuki.join("RYUKI.exe"));
        touch_exe(&ryuki.join("Larp").join("bin").join("larp.exe"));

        // Bandaid with Play.cmd + Bandaid.exe + bin/larp.exe.
        let bandaid = local.join("Bandaid");
        touch_exe(&bandaid.join("Bandaid.exe"));
        touch_text(&bandaid.join("Play.cmd"), "@echo off\r\n");
        touch_exe(&bandaid.join("bin").join("larp.exe"));

        let found = detect_runners(Some(&env));

        let rodrion_match = found
            .iter()
            .find(|i| same_path(&i.runner_dir, &rodrion.join("Classy").join("bin")))
            .expect("Rodrion Classy/bin should be detected");
        assert_eq!(rodrion_match.launcher, "Rodrion");
        assert!(!found
            .iter()
            .any(|i| same_path(&i.runner_dir, &rodrion.join("Classy"))));

        let dilih_match = found
            .iter()
            .find(|i| i.launcher == "DILIH")
            .expect("DILIH bin/vise should be detected");
        assert_eq!(add_custom_runner(&dilih_match.runner_dir).unwrap().launcher, "DILIH");
        assert!(same_path(&dilih_match.runner_dir, &dilih.join("bin").join("vise")));
        assert!(is_dilih_sidecar_dir(&dilih_match.runner_dir));
        let dilih_target = find_launch_target(
            &dilih_match.runner_dir,
            dilih_match.runner_exe.as_deref(),
            dilih_match.launcher_dir.as_deref(),
            Some(&env),
        )
        .unwrap();
        assert_eq!(path_name_lower(&dilih_target.path), "dilih-stable.exe");
        assert_eq!(dilih_target.kind, "exe");
        assert!(!dilih_target.needs_console);
        assert!(same_path(&dilih_target.cwd, &dilih));

        let ryuki_match = found
            .iter()
            .find(|i| i.launcher == "Ryuki")
            .expect("Ryuki Larp/bin should be detected");
        assert!(same_path(&ryuki_match.runner_dir, &ryuki.join("Larp").join("bin")));
        let ryuki_target = find_launch_target(
            &ryuki_match.runner_dir,
            ryuki_match.runner_exe.as_deref(),
            ryuki_match.launcher_dir.as_deref(),
            Some(&env),
        )
        .unwrap();
        assert_eq!(path_name_lower(&ryuki_target.path), "ryuki.exe");
        assert!(!ryuki_target.needs_console);

        let bandaid_match = found
            .iter()
            .find(|i| i.launcher.starts_with("Bandaid"))
            .expect("Bandaid bin should be detected");
        let bandaid_target = find_launch_target(
            &bandaid_match.runner_dir,
            bandaid_match.runner_exe.as_deref(),
            bandaid_match.launcher_dir.as_deref(),
            Some(&env),
        )
        .unwrap();
        assert_eq!(path_name_lower(&bandaid_target.path), "play.cmd");
        assert_eq!(bandaid_target.kind, "cmd");
        assert!(bandaid_target.needs_console);
    }

    #[test]
    fn macko_hustler_amd_resolves_and_launches_parent_play_cmd() {
        let tmp = tempfile::tempdir().unwrap();
        let local = tmp.path().join("local");
        let roaming = tmp.path().join("roaming");
        let env = env_pair(&local, &roaming);

        let root = local.join("Hustler-AMD-Macko");
        let amd_dir = root.join("amd");
        touch_text(&root.join("PLAY.cmd"), "@echo off\r\n");
        touch_exe(&amd_dir.join("hustler.exe"));
        touch_exe(&root.join("bin/hustler.exe"));
        touch_text(&amd_dir.join("launch.cmd"),"");
        touch_text(&root.join("START.cmd"),"");
        touch_exe(&amd_dir.join("hustler_game.dll"));

        assert!(is_native_mode_dir(&amd_dir));

        let custom = add_custom_runner(&root).unwrap();
        assert!(same_path(&custom.runner_dir, &amd_dir));
        assert_eq!(custom.launcher, "Hustler Native");

        let detected = detect_runners(Some(&env));
        assert_eq!(detected.len(), 1);
        assert!(same_path(&detected[0].runner_dir, &amd_dir));
        assert_eq!(detected[0].launcher, "Hustler Native");

        let target = find_launch_target(
            &custom.runner_dir,
            custom.runner_exe.as_deref(),
            custom.launcher_dir.as_deref(),
            Some(&env),
        )
        .unwrap();
        assert!(same_path(&target.path, &root.join("PLAY.cmd")));
        assert!(same_path(&target.cwd, &root));
        assert_eq!(target.kind, "cmd");
        assert!(target.needs_console);
    }

    #[test]
    fn anachronic_installs_into_bin_and_launches_root_exe() {
        let tmp = tempfile::tempdir().unwrap();
        let local = tmp.path().join("local");
        let roaming = tmp.path().join("roaming");
        let env = env_pair(&local, &roaming);

        // Fresh archive: the launcher makes bin/larp.exe on its first start.
        let root = local.join("Anachronic-1.0.1");
        let bin = root.join("bin");
        touch_exe(&root.join("Anachronic.exe"));
        touch_exe(&bin.join("hustler.exe"));
        touch_exe(&bin.join("hustler_game.dll"));
        touch_exe(&bin.join("shadermaker.exe"));

        for prepared in [false, true] {
            if prepared {
                touch_exe(&bin.join("larp.exe"));
            }
            let custom = add_custom_runner(&root).unwrap();
            assert!(same_path(&custom.runner_dir, &bin));
            assert_eq!(custom.launcher, "Anachronic Native");

            let detected = detect_runners(Some(&env));
            assert_eq!(detected.len(), 1);
            assert!(same_path(&detected[0].runner_dir, &bin));
            assert_eq!(detected[0].launcher, "Anachronic Native");

            let target = find_launch_target(
                &custom.runner_dir,
                custom.runner_exe.as_deref(),
                custom.launcher_dir.as_deref(),
                Some(&env),
            )
            .unwrap();
            assert!(same_path(&target.path, &root.join("Anachronic.exe")));
            assert!(same_path(&target.cwd, &root));
        }
    }

    #[test]
    fn coroq_and_kelvaroq_supported_via_dedicated_hook_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let local = tmp.path().join("local");
        let roaming = tmp.path().join("roaming");
        let env = env_pair(&local, &roaming);

        // Coroq program dir + %LOCALAPPDATA%\Coroq\mods.
        let coroq_prog = tmp.path().join("Program Files").join("Coroq");
        touch_exe(&coroq_prog.join("Coroq.exe"));
        touch_exe(&coroq_prog.join("coroq_simd.dll"));
        let coroq_data = local.join("Coroq");
        fs::create_dir_all(coroq_data.join("mods")).unwrap();

        // Kelvaroq dir + extracted hook bundle dir.
        let kelvaroq = local.join("Kelvaroq");
        touch_exe(&kelvaroq.join("Kelvaroq.exe"));
        let hook_dir = tmp.path().join("LarpHooks");
        touch_exe(&hook_dir.join(KELVAROQ_HOOK_NAME));
        touch_exe(&hook_dir.join(CORE_LIBRARY_NAME));

        // Standard proxy runner next door is still detected.
        let hustler_bin = local.join("Hustler-release").join("bin");
        touch_exe(&hustler_bin.join("Hustler.exe"));

        assert!(is_coroq_dir(&coroq_prog));
        assert!(is_coroq_dir(&coroq_data));
        assert!(is_script_hook_host(&coroq_prog));
        assert!(!is_kelvaroq_dir(&coroq_prog));

        assert!(is_kelvaroq_dir(&kelvaroq));
        assert!(is_kelvaroq_dir(&hook_dir));
        assert!(is_script_hook_host(&kelvaroq));
        assert!(is_script_hook_host(&hook_dir));
        assert!(!is_coroq_dir(&kelvaroq));
        assert!(!is_script_hook_host(&hustler_bin));

        // Custom add routes Coroq & Kelvaroq to dedicated `<host>/VISE-Hook` subfolder (never root!).
        let coroq_inst = add_custom_runner(&coroq_prog).unwrap();
        assert_eq!(coroq_inst.launcher, "Coroq");
        assert!(same_path(&coroq_inst.runner_dir, &coroq_prog.join("VISE-Hook")));
        assert_eq!(
            coroq_inst.runner_exe.as_deref().map(path_name_lower).as_deref(),
            Some("coroq.exe")
        );
        let coroq_launch = find_launch_target(
            &coroq_inst.runner_dir,
            coroq_inst.runner_exe.as_deref(),
            coroq_inst.launcher_dir.as_deref(),
            Some(&env),
        )
        .unwrap();
        assert_eq!(path_name_lower(&coroq_launch.path), "coroq.exe");

        let kelv_inst = add_custom_runner(&kelvaroq).unwrap();
        assert_eq!(kelv_inst.launcher, "Kelvaroq");
        assert!(same_path(&kelv_inst.runner_dir, &kelvaroq.join("VISE-Hook")));

        // Standalone extracted hook dir stays in place.
        let standalone = add_custom_runner(&hook_dir).unwrap();
        assert!(same_path(&standalone.runner_dir, &hook_dir));
        assert!(inspect_install(&hook_dir).enabled);

        // Auto-detection finds Hustler, Coroq (VISE-Hook), and Kelvaroq (VISE-Hook).
        let detected = detect_runners(Some(&env));
        assert!(detected.iter().any(|i| same_path(&i.runner_dir, &hustler_bin)));
        assert!(detected
            .iter()
            .any(|i| i.launcher == "Coroq" && same_path(&i.runner_dir, &coroq_data.join("VISE-Hook"))));
        assert!(detected
            .iter()
            .any(|i| i.launcher == "Kelvaroq" && same_path(&i.runner_dir, &kelvaroq.join("VISE-Hook"))));
    }

    #[test]
    fn custom_runner_validation_refuses_raw_game_dir_and_deduplicates_saved() {
        let tmp = tempfile::tempdir().unwrap();

        // Empty / missing / non-exe file rejected.
        assert!(add_custom_runner(Path::new("")).is_err());
        assert!(add_custom_runner(&tmp.path().join("missing")).is_err());
        let note = tmp.path().join("notes.txt");
        touch_text(&note, "hello");
        assert!(add_custom_runner(&note).is_err());

        // Raw game data folder containing data/ttdb and game_scarlett_master.exe is refused.
        let raw_game = tmp.path().join("GTA6_Raw");
        fs::create_dir_all(raw_game.join("data").join("ttdb")).unwrap();
        touch_exe(&raw_game.join("game_scarlett_master.exe"));
        touch_exe(&raw_game.join("misc_tool.exe"));
        touch_text(&raw_game.join("PLAY.cmd"), "@echo off\r\n");
        fs::create_dir_all(raw_game.join("bin")).unwrap();
        assert!(!is_native_mode_dir(&raw_game.join("bin")));
        let raw_err = add_custom_runner(&raw_game).unwrap_err();
        assert!(raw_err.message.contains("raw GTA VI game data folder"));

        // Valid runner + saved custom runner deduplication (case-insensitive on Windows).
        let r1 = make_runner(tmp.path(), "CustomOne", "1.0.0");
        let r2 = make_runner(tmp.path(), "CustomTwo", "1.0.0");
        let detected = vec![add_custom_runner(&r1).unwrap()];
        let saved = vec![
            r1.to_string_lossy().to_uppercase(),
            r2.to_string_lossy().to_string(),
            r2.to_string_lossy().to_string(),
            tmp.path().join("gone").to_string_lossy().to_string(),
        ];
        let resolved = resolve_saved_custom_runners(&saved, &detected);
        assert_eq!(resolved.len(), 1);
        assert!(same_path(&resolved[0].runner_dir, &r2));
    }

    #[test]
    fn inspect_install_reads_manifest_and_counts_plugins_and_scripts() {
        let tmp = tempfile::tempdir().unwrap();
        let runner = make_runner(tmp.path(), "runner", "1.2.3");
        touch_exe(&runner.join("plugins").join("custom.asi"));
        touch_exe(&runner.join("plugins").join(".disabled").join("off.asi"));
        touch_text(
            &runner.join("scripts").join(".disabled").join("off.luau"),
            "print('off')\n",
        );
        touch_text(
            &runner.join("scripts").join("lib").join("mod.luau"),
            "return {}\n",
        );

        let bundle = inspect_install(&runner);
        assert_eq!(bundle.version.as_deref(), Some("1.2.3"));
        assert_eq!(bundle.abi.as_deref(), Some("1.7"));
        assert_eq!(bundle.target_build.as_deref(), Some("1.0.2.1"));
        assert_eq!(bundle.platform.as_deref(), Some("windows-x64"));
        assert!(bundle.enabled);
        assert!(bundle.has_ini);
        assert!(bundle.has_log);
        assert_eq!(bundle.plugin_count, 3);
        assert_eq!(bundle.disabled_plugin_count, 1);
        assert_eq!(bundle.script_count, 1);
        assert_eq!(bundle.disabled_script_count, 1);
        assert!(bundle.error.is_none());

        // Legacy schema is accepted.
        touch_text(
            &runner.join(MANIFEST_FILE_NAME),
            r#"{"schema": "vise.runner_bundle.v1", "version": "0.9.8"}"#,
        );
        let legacy = inspect_install(&runner);
        assert!(legacy.error.is_none());
        assert_eq!(legacy.version.as_deref(), Some("0.9.8"));

        // Invalid / missing manifest never panics and reports error.
        touch_text(&runner.join(MANIFEST_FILE_NAME), "{broken");
        let broken = inspect_install(&runner);
        assert!(broken.error.is_some());
        assert!(broken.version.is_none());
        assert_eq!(broken.manifest, serde_json::json!({}));

        let missing = inspect_install(&tmp.path().join("nope"));
        assert!(missing.error.is_some());
        assert!(!missing.enabled);
        assert_eq!(missing.plugin_count, 0);
    }

    #[test]
    fn cli_larp_receives_run_args_and_needs_console() {
        let tmp = tempfile::tempdir().unwrap();
        let base = resolve_path(tmp.path());
        let game = base.join("GTA6");
        touch_exe(&game.join("game_scarlett_master.exe"));
        let release = base.join("wieszjak").join("target").join("release");
        touch_exe(&release.join("larp.exe"));
        touch_text(&release.join("game-dir.txt"), &game.to_string_lossy());

        let inst = add_custom_runner(&base.join("wieszjak")).unwrap();
        assert!(same_path(&inst.runner_dir, &release));

        let target = find_launch_target(
            &inst.runner_dir,
            inst.runner_exe.as_deref(),
            inst.launcher_dir.as_deref(),
            Some(&EnvMap::new()),
        )
        .unwrap();
        assert_eq!(target.kind, "exe");
        assert!(target.needs_console);
        assert_eq!(
            target.args,
            vec![
                "run".to_string(),
                game.join("game_scarlett_master.exe")
                    .to_string_lossy()
                    .to_string(),
                "--execute".to_string(),
            ]
        );
    }

    #[test]
    fn detect_fresh_native_and_standalone_windows_runners() {
        let tmp = tempfile::tempdir().unwrap();
        let local = tmp.path().join("local");
        let roaming = tmp.path().join("roaming");
        let env = env_pair(&local, &roaming);

        // Fresh LarpSandwich_Native (START.cmd + MAKE.cmd + bin/render.pack + shadermaker.exe).
        let lsn = local.join("LarpSandwich_Native");
        touch_text(&lsn.join("START.cmd"), "@echo off\r\n");
        touch_text(&lsn.join("MAKE.cmd"), "@echo off\r\n");
        touch_text(&lsn.join("game-dir.txt"), "  \"D:\\Games\\GTA6\"  \r\n");
        touch_exe(&lsn.join("bin").join("shadermaker.exe"));
        touch_bytes(&lsn.join("bin").join("render.pack"), b"PACK");

        // Darner native.
        let darner_native = local.join("Darner").join("native");
        touch_exe(&darner_native.join("darner.exe"));
        touch_exe(&darner_native.join("darner_native.dll"));

        // CoinTosser, Fidelity-Hustler, AmericasLauncher, Ignition, PengVIn.
        touch_exe(&local.join("CoinTosser-release/bin/hustler.exe"));
        touch_text(&local.join("CoinTosser-release/PLAY.cmd"),"");
        touch_exe(
            &local
                .join("Fidelity-Hustler-release")
                .join("bin")
                .join("Fidelity-Hustler.exe"),
        );
        touch_exe(&local.join("AmericasLauncher").join("bin").join("larp.exe"));
        touch_exe(&local.join("Ignition").join("bin").join("larp.exe"));
        touch_exe(&local.join("PengVIn-release").join("bin").join("PengVIn.exe"));

        assert_eq!(
            read_game_dir_txt(&lsn.join("bin")),
            Some(PathBuf::from(r"D:\Games\GTA6"))
        );
        assert!(find_native_launcher(&lsn.join("bin")).is_some());
        assert!(find_runner_exe(&lsn.join("bin")).is_none());

        let found = detect_runners(Some(&env));
        let launchers: Vec<&str> = found.iter().map(|i| i.launcher.as_str()).collect();
        assert!(launchers.contains(&"LarpSandwich Native"));
        assert!(launchers.contains(&"Darner Native"));
        assert!(launchers.contains(&"CoinTosser Native"));
        assert!(launchers.contains(&"Fidelity-Hustler"));
        assert!(launchers.contains(&"AmericasLauncher"));
        assert!(launchers.contains(&"Ignition"));
        assert!(launchers.contains(&"PengVIn"));
    }

    #[test]
    fn detect_vikit_and_userprofile_fallback() {
        let tmp = tempfile::tempdir().unwrap();
        let profile = tmp.path().join("profile");
        let local = profile.join("AppData").join("Local");
        let runtime = tmp.path().join("games").join("victory-bin");
        touch_exe(&runtime.join("victory.exe"));
        touch_exe(&local.join("VIKitLauncher").join("vikit-launcher.exe"));
        let cfg = serde_json::json!({
            "victoryPath": r"relative\nope.exe",
            "runtimes": [{"exePath": runtime.join("victory.exe").to_string_lossy().to_string()}]
        });
        touch_text(
            &local.join("VIKitLauncher").join("config.json"),
            &cfg.to_string(),
        );

        let mut env = EnvMap::new();
        env.insert(
            "USERPROFILE".to_string(),
            profile.to_string_lossy().to_string(),
        );
        let found = detect_runners(Some(&env));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, "vikit");
        assert_eq!(found[0].launcher, "VIKit");
        assert!(same_path(&found[0].runner_dir, &runtime));

        let target = find_launch_target(
            &found[0].runner_dir,
            found[0].runner_exe.as_deref(),
            found[0].launcher_dir.as_deref(),
            Some(&env),
        )
        .unwrap();
        assert_eq!(path_name_lower(&target.path), "vikit-launcher.exe");
        assert_eq!(target.kind, "exe");
        assert!(!target.needs_console);
    }

    #[test]
    fn seed_bogdy_game_folder_and_game_dir_txt() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("GTA6");
        touch_exe(&game.join("game_scarlett_master.exe"));

        // Bogdy layout: scripts/START_PACKAGE.cmd triggers game-folder.txt seeding.
        let launcher_root = tmp.path().join("VIctoryBogdy").join("launcher");
        let ver_dir = launcher_root.join("versions").join("v3.0.0");
        touch_text(
            &launcher_root.join("config.json"),
            &serde_json::json!({"game_dir": game.to_string_lossy().to_string()}).to_string(),
        );
        touch_exe(&ver_dir.join("victory-amd.exe"));
        touch_text(&ver_dir.join("PLAY.cmd"), "@echo off\r\nexit /b 0\r\n");
        touch_text(
            &ver_dir.join("scripts").join("START_PACKAGE.cmd"),
            "@echo off\r\n",
        );

        let target = find_launch_target(&ver_dir, None, Some(&launcher_root), Some(&EnvMap::new()))
            .unwrap();
        seed_game_dir_files_if_needed(&ver_dir, &game, &target).unwrap();
        assert_eq!(
            fs::read_to_string(ver_dir.join("game-folder.txt")).unwrap(),
            game.to_string_lossy().to_string()
        );

        // Generic PLAY.cmd referencing game-dir.txt triggers game-dir.txt seeding.
        let alt_root = tmp.path().join("AltRunner");
        let alt_bin = alt_root.join("bin");
        touch_text(
            &alt_root.join("config.json"),
            &serde_json::json!({"game_dir": game.to_string_lossy().to_string()}).to_string(),
        );
        touch_exe(&alt_bin.join("larp.exe"));
        touch_text(
            &alt_root.join("PLAY.cmd"),
            "@echo off\r\nset /p G=<game-dir.txt\r\n",
        );
        let alt_target =
            find_launch_target(&alt_bin, None, Some(&alt_root), Some(&EnvMap::new())).unwrap();
        seed_game_dir_files_if_needed(&alt_bin, &game, &alt_target).unwrap();
        assert_eq!(
            fs::read_to_string(alt_root.join("game-dir.txt")).unwrap(),
            game.to_string_lossy().to_string()
        );
    }

    #[cfg(windows)]
    #[test]
    fn captures_immediate_exit_without_running_a_package() {
        for redirect in ["", " >&2"] {
            let mut cmd = Command::new("cmd.exe");
            cmd.args(["/d","/c"]).raw_arg(format!("echo first & echo Missing game_scarlett_master.exe{redirect} & exit /b 2"));
            let e = spawn_watched(cmd,"diagnostic").unwrap_err();
            assert_eq!(e.kind,"early_exit");
            assert!(e.message.contains("code 2") && e.message.contains("Missing game_scarlett_master.exe") && e.message.contains("Set Game Folder"), "{e}");
        }
    }
}
