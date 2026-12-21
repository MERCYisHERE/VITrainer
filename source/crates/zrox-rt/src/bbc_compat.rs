//! BBC Mod Manager (`bbc_mods.dll` / `mods.ini` / `character-swap.ini`) runtime coexistence helpers.
//!
//! Resolves the BBC root directory across all translation layer layouts (e.g. `<larp_root>\bin\` ->
//! `<larp_root>\`, `<vodka_root>\` -> `<vodka_root>\`, `<whiskey_root>\` -> `<whiskey_root>\`),
//! inspects whether `bbc_mods.dll` is loaded, and updates `mods.ini` / `character-swap.ini`
//! atomically without disturbing comments or unrelated keys.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::sys::Mutex;
use crate::win32;

struct Paths {
    runner_dir: String,
    bbc_root: String,
}

static PATHS: Mutex<Paths> = Mutex::new(Paths {
    runner_dir: String::new(),
    bbc_root: String::new(),
});

/// Strips a trailing `bin\` (case-insensitive) so LARP installs resolve `<larp_root>\` while
/// flat runners (VODKA, Whiskey, VIctory) resolve `<runner_dir>\`.
fn derive_bbc_root(runner_dir: &str) -> String {
    let trimmed = runner_dir.trim_end_matches(['\\', '/']);
    if let Some(sep) = trimmed.rfind(['\\', '/']) {
        if trimmed[sep + 1..].eq_ignore_ascii_case("bin") {
            return format!("{}\\", &trimmed[..sep]);
        }
    }
    if trimmed.is_empty() {
        String::new()
    } else {
        format!("{trimmed}\\")
    }
}

/// Records the runner directory (trailing `\`, beside `VITrainer.log`).
pub fn set_runner_dir(dir: String) {
    let bbc_root = derive_bbc_root(&dir);
    let mut p = PATHS.lock();
    p.runner_dir = dir;
    p.bbc_root = bbc_root;
}

/// True when `bbc_mods.dll` is currently mapped in the host process.
pub fn bbc_mods_loaded() -> bool {
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        // SAFETY: queries PEB loader list for a loaded module by name.
        unsafe { win32::find_module("bbc_mods.dll").is_some() }
    }
    #[cfg(not(all(target_os = "windows", target_arch = "x86_64")))]
    {
        false
    }
}

/// Authoritative check for whether BBC Mod Manager / `bbc_mods.dll` is actually present and active
/// in this game session. All BBC compatibility behavior (Character Swap handoff, BBC Jiggle
/// Physics toggle, and INI synchronization) gates on this so VITrainer runs completely standalone
/// when BBC is not loaded.
pub fn is_bbc_present() -> bool {
    bbc_mods_loaded()
}

fn candidate_paths(filename: &str) -> Vec<String> {
    let p = PATHS.lock();
    let mut out = Vec::new();
    if !p.bbc_root.is_empty() {
        out.push(format!("{}{filename}", p.bbc_root));
    }
    if !p.runner_dir.is_empty() && !p.runner_dir.eq_ignore_ascii_case(&p.bbc_root) {
        out.push(format!("{}{filename}", p.runner_dir));
    }
    out
}

fn find_existing(filename: &str) -> Option<(String, String)> {
    for path in candidate_paths(filename) {
        if let Some(bytes) = win32::read_host_file(&path, 256 * 1024) {
            return Some((path, String::from_utf8_lossy(&bytes).into_owned()));
        }
    }
    None
}

fn parse_ini_key<'a>(text: &'a str, target_key: &str) -> Option<&'a str> {
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') || line.starts_with('[') {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else { continue };
        if k.trim().eq_ignore_ascii_case(target_key) {
            return Some(v.trim());
        }
    }
    None
}

fn parse_bool(val: &str) -> Option<bool> {
    let v = val.trim();
    if v == "1" || v.eq_ignore_ascii_case("true") || v.eq_ignore_ascii_case("on") || v.eq_ignore_ascii_case("yes") {
        Some(true)
    } else if v == "0" || v.eq_ignore_ascii_case("false") || v.eq_ignore_ascii_case("off") || v.eq_ignore_ascii_case("no") {
        Some(false)
    } else {
        None
    }
}

/// Updates `updates` (`(key, value)`) inside `text`, preserving comments, line endings, and order.
/// Appends any missing keys at the end. Returns `(new_text, changed)`.
pub fn update_ini_text(text: &str, updates: &[(&str, &str)]) -> (String, bool) {
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let trailing_nl = text.ends_with('\n');
    let mut seen = alloc::vec![false; updates.len()];
    let mut changed = false;
    let mut lines: Vec<String> = Vec::new();

    for raw in text.split('\n') {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        let trimmed = line.trim();
        if !trimmed.is_empty()
            && !trimmed.starts_with(';')
            && !trimmed.starts_with('#')
            && !trimmed.starts_with('[')
        {
            if let Some((k, v)) = line.split_once('=') {
                let k_trim = k.trim();
                if let Some((idx, &(_, new_val))) = updates
                    .iter()
                    .enumerate()
                    .find(|(_, (uk, _))| k_trim.eq_ignore_ascii_case(uk))
                {
                    seen[idx] = true;
                    if v.trim() != new_val {
                        changed = true;
                        lines.push(format!("{k_trim} = {new_val}"));
                        continue;
                    }
                }
            }
        }
        lines.push(String::from(line));
    }

    // Avoid turning a trailing newline's empty split element into a gap before appended keys.
    if trailing_nl && lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    for (idx, &(k, v)) in updates.iter().enumerate() {
        if !seen[idx] {
            changed = true;
            lines.push(format!("{k} = {v}"));
        }
    }

    let mut out = lines.join(nl);
    if trailing_nl || changed {
        out.push_str(nl);
    }
    (out, changed)
}

/// True if BBC is loaded and BBC's `mods.ini` exists in the runner tree.
pub fn has_mods_ini() -> bool {
    is_bbc_present() && find_existing("mods.ini").is_some()
}

/// Reads BBC's intimacy jiggle state from `mods.ini`: `Some(true)` if BBC is loaded,
/// `intimacy.enabled = 1`, and either `intimacy.breast_physics = 1` or `intimacy.butt_physics = 1`.
pub fn bbc_jiggle_ini_enabled() -> Option<bool> {
    if !is_bbc_present() {
        return None;
    }
    let (_, text) = find_existing("mods.ini")?;
    let intimacy_on = parse_ini_key(&text, "intimacy.enabled").and_then(parse_bool).unwrap_or(false);
    if !intimacy_on {
        return Some(false);
    }
    let breast = parse_ini_key(&text, "intimacy.breast_physics").and_then(parse_bool).unwrap_or(false);
    let butt = parse_ini_key(&text, "intimacy.butt_physics").and_then(parse_bool).unwrap_or(false);
    Some(breast || butt)
}

/// Sets `intimacy.breast_physics` and `intimacy.butt_physics` in BBC's `mods.ini` (when BBC is loaded).
/// Returns `true` if `mods.ini` was found (whether or not a write was needed).
pub fn set_bbc_jiggle_ini(enabled: bool) -> bool {
    if !is_bbc_present() {
        return false;
    }
    let Some((path, text)) = find_existing("mods.ini") else {
        return false;
    };
    let val = if enabled { "1" } else { "0" };
    let (updated, changed) = update_ini_text(
        &text,
        &[("intimacy.breast_physics", val), ("intimacy.butt_physics", val)],
    );
    if changed {
        let ok = win32::write_host_file_atomic(&path, updated.as_bytes());
        crate::log::write_fmt(format_args!(
            "bbc compat: set mods.ini jiggle physics={} ({}, {})",
            val,
            path,
            if ok { "saved" } else { "write failed" }
        ));
    }
    true
}

/// True if BBC is loaded and BBC's `character-swap.ini` exists in the runner tree.
pub fn has_character_swap_ini() -> bool {
    is_bbc_present() && find_existing("character-swap.ini").is_some()
}

/// Reads `mod = on|off` from BBC's `character-swap.ini` (only when BBC is loaded).
pub fn bbc_character_swap_ini_on() -> Option<bool> {
    if !is_bbc_present() {
        return None;
    }
    let (_, text) = find_existing("character-swap.ini")?;
    parse_ini_key(&text, "mod").and_then(parse_bool)
}

/// Sets `mod = on|off` in BBC's `character-swap.ini` (re-read live by BBC while the game runs;
/// no-op when BBC is not loaded). Returns `true` if `character-swap.ini` was found and updated.
pub fn set_bbc_character_swap_ini(on: bool) -> bool {
    if !is_bbc_present() {
        return false;
    }
    let Some((path, text)) = find_existing("character-swap.ini") else {
        return false;
    };
    let val = if on { "on" } else { "off" };
    let (updated, changed) = update_ini_text(&text, &[("mod", val)]);
    if changed {
        let ok = win32::write_host_file_atomic(&path, updated.as_bytes());
        crate::log::write_fmt(format_args!(
            "bbc compat: set character-swap.ini mod={} ({}, {})",
            val,
            path,
            if ok { "saved" } else { "write failed" }
        ));
        return ok;
    }
    false
}
