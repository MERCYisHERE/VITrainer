//! Keys for the intimacy mod in bbc-mods (`bbc_mods.dll`, loaded by the BBC Mod Manager), set in
//! `VITrainer-Intimacy-Keys.ini` beside VITrainer.log.
//!
//! The intimacy mod reads its keys with `GetAsyncKeyState` and has no settings for them. Once
//! `bbc_mods.dll` is in the game, its import slot for `GetAsyncKeyState` is pointed at a small
//! routine of ours: a call that comes from the intimacy mod's key code asks for the key the ini
//! names instead of the mod's own; every other call (the DLL's other mods, which have keys of
//! their own) goes to `GetAsyncKeyState` untouched. The routine is plain code on a page of its
//! own (it calls nothing of VITrainer's), and [`uninstall`] points the slot back.
//!
//! The intimacy mod's key code is found in the DLL itself, not by fixed addresses: the routines
//! (by the DLL's unwind table) that call `GetAsyncKeyState` with one of the intimacy mod's own
//! keys (F8, F10 or the number pad, which none of the DLL's other mods uses). A version of the
//! DLL with none of those is left alone.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// One of the intimacy mod's keys: its name in the ini, its key (virtual-key code) and what it does.
pub struct Action {
    pub id: &'static str,
    pub key: u8,
    pub what: &'static str,
}

#[rustfmt::skip]
pub const ACTIONS: [Action; 29] = [
    Action { id: "choice_menu", key: 0x76, what: "open the choice menu near a partner" },
    Action { id: "quick_start", key: 0x77, what: "start (or replay) a scene with the nearest partner" },
    Action { id: "bikini_modifier", key: 0x10, what: "held with quick_start: bikini outfits" },
    Action { id: "stop", key: 0x79, what: "end the scene" },
    Action { id: "stop_2", key: 0x08, what: "end the scene (second key)" },
    Action { id: "next_stage", key: 0xDD, what: "next stage" },
    Action { id: "next_stage_2", key: 0x21, what: "next stage (second key)" },
    Action { id: "previous_stage", key: 0xDB, what: "previous stage" },
    Action { id: "previous_stage_2", key: 0x22, what: "previous stage (second key)" },
    Action { id: "faster", key: 0xBB, what: "speed up" },
    Action { id: "slower", key: 0xBD, what: "slow down" },
    Action { id: "camera", key: 0x75, what: "next camera" },
    Action { id: "outfit", key: 0x78, what: "next outfit mode" },
    Action { id: "orbit_left", key: 0x4A, what: "camera orbit left (held)" },
    Action { id: "orbit_right", key: 0x4C, what: "camera orbit right (held)" },
    Action { id: "orbit_up", key: 0x49, what: "camera orbit up (held)" },
    Action { id: "orbit_down", key: 0x4B, what: "camera orbit down (held)" },
    Action { id: "zoom_in", key: 0x4F, what: "camera closer (held)" },
    Action { id: "zoom_out", key: 0x50, what: "camera farther (held)" },
    Action { id: "angle_down", key: 0x61, what: "angle adjustment down" },
    Action { id: "angle_up", key: 0x63, what: "angle adjustment up" },
    Action { id: "nudge_actor", key: 0x60, what: "which actor the nudge keys move" },
    Action { id: "nudge_left", key: 0x64, what: "nudge the actor left" },
    Action { id: "nudge_right", key: 0x66, what: "nudge the actor right" },
    Action { id: "nudge_forward", key: 0x68, what: "nudge the actor forward" },
    Action { id: "nudge_back", key: 0x62, what: "nudge the actor back" },
    Action { id: "nudge_down", key: 0x67, what: "nudge the actor down" },
    Action { id: "nudge_up", key: 0x69, what: "nudge the actor up" },
    Action { id: "nudge_reset", key: 0x65, what: "reset the nudge" },
];

/// The ini file's name, beside VITrainer.log.
pub const FILE_NAME: &str = "VITrainer-Intimacy-Keys.ini";
/// How often the ini is read again and the DLL looked for.
pub const EVERY_MS: u64 = 2000;

fn actions() -> impl Iterator<Item = &'static Action> {
    ACTIONS.iter()
}

const NAMED: [(&str, u8); 37] = [
    ("shift", 0x10), ("ctrl", 0x11), ("control", 0x11), ("alt", 0x12), ("space", 0x20), ("enter", 0x0D),
    ("backspace", 0x08), ("tab", 0x09), ("insert", 0x2D), ("delete", 0x2E), ("home", 0x24), ("end", 0x23),
    ("pageup", 0x21), ("pagedown", 0x22), ("up", 0x26), ("down", 0x28), ("left", 0x25), ("right", 0x27),
    ("[", 0xDB), ("]", 0xDD), ("leftbracket", 0xDB), ("rightbracket", 0xDD), ("-", 0xBD), ("minus", 0xBD),
    ("=", 0xBB), ("plus", 0xBB), ("equals", 0xBB), ("semicolon", 0xBA), ("quote", 0xDE), ("comma", 0xBC),
    ("period", 0xBE), ("slash", 0xBF), ("backslash", 0xDC), ("grave", 0xC0), ("numpad.", 0x6E),
    ("numpad+", 0x6B), ("numpad-", 0x6D),
];

/// A key's name (as the ini takes it) to its key code; `Some(0)` for `none`.
pub fn parse_key(name: &str) -> Option<u8> {
    let n = name.trim().to_ascii_lowercase().replace(' ', "");
    if n == "none" || n == "off" {
        return Some(0);
    }
    if let Some(f) = n.strip_prefix('f').and_then(|d| d.parse::<u8>().ok()).filter(|d| (1..=24).contains(d)) {
        return Some(0x6F + f);
    }
    if let Some(d) = n.strip_prefix("numpad").and_then(|d| d.parse::<u8>().ok()).filter(|d| *d <= 9) {
        return Some(0x60 + d);
    }
    if n.len() == 1 {
        let c = n.as_bytes()[0];
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            return Some(c.to_ascii_uppercase());
        }
    }
    NAMED.iter().find(|(k, _)| *k == n).map(|&(_, v)| v)
}

/// The ini's name for a key code.
pub fn key_name(vk: u8) -> String {
    match vk {
        0 => String::from("None"),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        0x60..=0x69 => format!("Numpad{}", vk - 0x60),
        b'A'..=b'Z' | b'0'..=b'9' => String::from(vk as char),
        _ => {
            let names = ["Shift", "Ctrl", "Alt", "Space", "Enter", "Backspace", "Tab", "Insert", "Delete", "Home", "End", "PageUp", "PageDown", "Up", "Down", "Left", "Right", "[", "]", "-", "=", "Semicolon", "Quote", "Comma", "Period", "Slash", "Backslash", "Grave", "Numpad.", "Numpad+", "Numpad-"];
            names
                .iter()
                .find(|n| parse_key(n) == Some(vk))
                .map_or_else(|| format!("{vk:#04x}"), |n| String::from(*n))
        }
    }
}

/// The ini as first written: every key as the mod has it.
pub fn default_text() -> String {
    let mut t = String::from(
        "; VITrainer: keys for the intimacy mod (bbc_mods.dll from the BBC Mod Manager).\r\n\
         ; Put a key after the = and save: it applies within a few seconds, no restart needed.\r\n\
         ; Keys: F1-F24, A-Z, 0-9, Numpad0-Numpad9, Shift, Ctrl, Alt, Space, Enter, Backspace, Tab,\r\n\
         ; Insert, Delete, Home, End, PageUp, PageDown, Up, Down, Left, Right, [, ], -, =, Semicolon,\r\n\
         ; Quote, Comma, Period, Slash, Backslash, Grave, Numpad., Numpad+, Numpad-, or None (off).\r\n\
         ; Two actions on one key both happen. The controller buttons stay as the mod has them.\r\n\
         ; Delete this file to get the mod's own keys back.\r\n\r\n",
    );
    for a in actions() {
        t.push_str(&format!("; {}\r\n{} = {}\r\n", a.what, a.id, key_name(a.key)));
    }
    t
}

/// The key table from the ini's text: entry `k` is the key asked for when the mod asks for `k`.
/// Lines it doesn't understand are reported (and leave that action as the mod has it).
pub fn parse(text: &str) -> ([u8; 256], Vec<String>) {
    let mut table = [0u8; 256];
    for (i, t) in table.iter_mut().enumerate() {
        *t = i as u8;
    }
    let mut problems = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        let Some((id, value)) = line.split_once('=') else {
            problems.push(format!("line {}: no '='", n + 1));
            continue;
        };
        // `faster = =`: the key is what follows the first '='.
        let (id, value) = (id.trim().to_ascii_lowercase(), value.trim());
        let Some(action) = actions().find(|a| a.id == id) else {
            problems.push(format!("line {}: no action `{id}`", n + 1));
            continue;
        };
        match parse_key(value) {
            Some(key) => table[action.key as usize] = key,
            None => problems.push(format!("line {}: `{value}` is no key VITrainer knows", n + 1)),
        }
    }
    (table, problems)
}

// --- Finding the intimacy mod's key code in the DLL ------------------------------------------------

fn u16_at(img: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(img.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(img: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(img.get(at..at + 4)?.try_into().ok()?))
}

fn cstr_eq(img: &[u8], at: usize, name: &str) -> bool {
    let n = name.as_bytes();
    img.get(at..at + n.len() + 1).is_some_and(|s| s[..n.len()].eq_ignore_ascii_case(n) && s[n.len()] == 0)
}

/// The PE optional header's data directory `index` (RVA, size), of a mapped image.
fn directory(img: &[u8], index: usize) -> Option<(usize, usize)> {
    let pe = u32_at(img, 0x3c)? as usize;
    if img.get(pe..pe + 4)? != b"PE\0\0" || u16_at(img, pe + 0x18)? != 0x20b {
        return None;
    }
    let at = pe + 0x18 + 0x70 + index * 8;
    Some((u32_at(img, at)? as usize, u32_at(img, at + 4)? as usize))
}

/// The RVA of the import slot for `dll!func` in a mapped image.
pub fn import_slot(img: &[u8], dll: &str, func: &str) -> Option<usize> {
    let (imports, size) = directory(img, 1)?;
    let mut d = imports;
    while d + 20 <= imports + size {
        let (names, name, slots) = (u32_at(img, d)? as usize, u32_at(img, d + 12)? as usize, u32_at(img, d + 16)? as usize);
        if name == 0 {
            break;
        }
        if cstr_eq(img, name, dll) {
            let lookup = if names != 0 { names } else { slots };
            for i in 0..4096 {
                let entry = u64::from_le_bytes(img.get(lookup + i * 8..lookup + i * 8 + 8)?.try_into().ok()?);
                if entry == 0 {
                    break;
                }
                if entry >> 63 == 0 && cstr_eq(img, entry as usize + 2, func) {
                    return Some(slots + i * 8);
                }
            }
        }
        d += 20;
    }
    None
}

/// The routines (start and end RVA, from the unwind table) of a mapped image that call through
/// the import slot `slot` right after `mov ecx, key` with a key of `keys`.
pub fn routines_calling(img: &[u8], slot: usize, keys: &[u8]) -> Vec<(u32, u32)> {
    let Some((pdata, size)) = directory(img, 3) else { return Vec::new() };
    let funcs: Vec<(u32, u32)> = (0..size / 12)
        .filter_map(|i| Some((u32_at(img, pdata + i * 12)?, u32_at(img, pdata + i * 12 + 4)?)))
        .collect();
    let mut found: Vec<(u32, u32)> = Vec::new();
    // mov ecx, imm32 (B9 kk 00 00 00), then call [rip+d] (FF 15 d32) through the slot.
    for at in 0..img.len().saturating_sub(11) {
        let b = &img[at..at + 11];
        if b[0] != 0xB9 || b[2..5] != [0, 0, 0] || b[5] != 0xFF || b[6] != 0x15 || !keys.contains(&b[1]) {
            continue;
        }
        let d = i32::from_le_bytes([b[7], b[8], b[9], b[10]]) as i64;
        if (at as i64 + 11 + d) as usize != slot {
            continue;
        }
        if let Some(&f) = funcs.iter().find(|(lo, hi)| (*lo as usize) <= at && at < *hi as usize) {
            if !found.contains(&f) {
                found.push(f);
            }
        }
    }
    found
}

/// The intimacy mod's own keys, which none of the DLL's other mods uses: F8, F10, the number pad.
pub const MARKER_KEYS: [u8; 12] = [0x77, 0x79, 0x60, 0x61, 0x62, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69];

/// The routine the import slot is pointed at: when the return address lies in one of `ranges`
/// (absolute), the key asked for goes through `table` (256 bytes); then on to `real`.
pub fn remap_code(ranges: &[(u64, u64)], table: u64, real: u64) -> Vec<u8> {
    let mut c: Vec<u8> = alloc::vec![0x48, 0x8B, 0x04, 0x24]; // mov rax, [rsp]
    // Each range: lo <= rax < hi jumps to `remap`; patched once its place is known.
    let mut to_remap: Vec<usize> = Vec::new();
    for &(lo, hi) in ranges {
        c.extend([0x49, 0xBA]);
        c.extend(lo.to_le_bytes()); // mov r10, lo
        c.extend([0x4C, 0x39, 0xD0]); // cmp rax, r10
        c.extend([0x72, 15]); // jb next (the 15 bytes below)
        c.extend([0x49, 0xBA]);
        c.extend(hi.to_le_bytes()); // mov r10, hi
        c.extend([0x4C, 0x39, 0xD0]); // cmp rax, r10
        c.extend([0x72, 0]); // jb remap
        to_remap.push(c.len() - 1);
    }
    c.extend([0xEB, 18]); // jmp pass (the 18 bytes below)
    let remap = c.len();
    c.extend([0x49, 0xBA]);
    c.extend(table.to_le_bytes()); // mov r10, table
    c.extend([0x0F, 0xB6, 0xC9]); // movzx ecx, cl
    c.extend([0x41, 0x0F, 0xB6, 0x0C, 0x0A]); // movzx ecx, byte [r10 + rcx]
    // pass:
    c.extend([0xFF, 0x25, 0, 0, 0, 0]); // jmp [rip]
    c.extend(real.to_le_bytes());
    for at in to_remap {
        c[at] = (remap - (at + 1)) as u8;
    }
    c
}

/// Bytes at the start of a page of ours, to know it again (and where the real function is).
#[cfg_attr(not(all(target_os = "windows", target_arch = "x86_64")), allow(dead_code))]
const MAGIC: [u8; 8] = *b"VITRKEYS";

// --- Running ---------------------------------------------------------------------------------------

#[cfg_attr(not(all(target_os = "windows", target_arch = "x86_64")), allow(dead_code))]
struct State {
    path: String,
    next: u64,
    /// The slot (absolute), what it held before, our page (magic, real, code) and its table.
    slot: usize,
    real: usize,
    code: usize,
    table: usize,
    text: Option<Vec<u8>>,
    said_missing: bool,
}

static STATE: crate::sys::Mutex<State> = crate::sys::Mutex::new(State {
    path: String::new(),
    next: 0,
    slot: 0,
    real: 0,
    code: 0,
    table: 0,
    text: None,
    said_missing: false,
});

/// Where the ini is (set once at start).
pub fn set_path(path: String) {
    STATE.lock().path = path;
}

fn log(args: core::fmt::Arguments<'_>) {
    crate::log::write_fmt(format_args!("intimacy keys: {args}"));
}

/// Every [`EVERY_MS`]: writes the ini if there is none, reads it, and once `bbc_mods.dll` is in
/// the game, points its key reads at the remap routine; then keeps the table as the ini says.
pub fn refresh(now_ms: u64) {
    let mut s = STATE.lock();
    if s.path.is_empty() || now_ms < s.next {
        return;
    }
    s.next = now_ms + EVERY_MS;
    let text = match crate::win32::read_host_file(&s.path, 64 * 1024) {
        Some(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        None => {
            let fresh = default_text();
            if crate::win32::write_host_file_atomic(&s.path, fresh.as_bytes()) {
                log(format_args!("wrote {}", s.path));
            }
            fresh
        }
    };
    if s.table == 0 && !install(&mut s) {
        return;
    }
    if s.text.as_deref() == Some(text.as_bytes()) {
        return;
    }
    let (table, problems) = parse(&text);
    for p in &problems {
        log(format_args!("{}: {p}", FILE_NAME));
    }
    // SAFETY: our own 256-byte table on our data page; byte writes, read by the remap routine.
    unsafe { core::ptr::copy_nonoverlapping(table.as_ptr(), s.table as *mut u8, 256) };
    let moved: Vec<String> = actions()
        .filter(|a| table[a.key as usize] != a.key)
        .map(|a| format!("{} {}", a.id, key_name(table[a.key as usize])))
        .collect();
    log(format_args!("{}", if moved.is_empty() { String::from("every key as the mod has it") } else { format!("moved: {}", moved.join(", ")) }));
    s.text = Some(text.into_bytes());
}

#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
fn install(s: &mut State) -> bool {
    // SAFETY: the loader's module list.
    let Some(base) = (unsafe { crate::win32::find_module("bbc_mods.dll") }) else { return false };
    let base = base as usize;
    // SAFETY: the DLL's mapped headers; its size from them, then its whole image (mapped).
    let img = unsafe {
        let pe = core::ptr::read_unaligned((base + 0x3c) as *const u32) as usize;
        let size = core::ptr::read_unaligned((base + pe + 0x18 + 0x38) as *const u32) as usize;
        core::slice::from_raw_parts(base as *const u8, size)
    };
    let Some(slot_rva) = import_slot(img, "user32.dll", "GetAsyncKeyState") else {
        if !core::mem::replace(&mut s.said_missing, true) {
            log(format_args!("bbc_mods.dll doesn't import GetAsyncKeyState: its keys stay as they are"));
        }
        return false;
    };
    let routines = routines_calling(img, slot_rva, &MARKER_KEYS);
    if routines.is_empty() || routines.len() > 8 {
        if !core::mem::replace(&mut s.said_missing, true) {
            log(format_args!("the intimacy mod's key code wasn't found in this bbc_mods.dll: its keys stay as they are"));
        }
        return false;
    }
    let slot = base + slot_rva;
    // SAFETY: the DLL's import slot, mapped.
    let mut real = unsafe { core::ptr::read_volatile(slot as *const usize) };
    // A page of an earlier VITrainer (not unloaded cleanly): go on from what it went to.
    // SAFETY: only read when the address is readable code of ours.
    if crate::sys::query(real.wrapping_sub(16)).is_some_and(|r| r.readable())
        && unsafe { core::slice::from_raw_parts((real - 16) as *const u8, 8) } == MAGIC
    {
        real = unsafe { core::ptr::read_unaligned((real - 8) as *const usize) };
    }
    let Ok(table) = crate::hooks::data_page() else { return false };
    let ranges: Vec<(u64, u64)> = routines.iter().map(|&(lo, hi)| ((base + lo as usize) as u64, (base + hi as usize) as u64)).collect();
    let mut page = Vec::with_capacity(256);
    page.extend(MAGIC);
    page.extend((real as u64).to_le_bytes());
    page.extend(remap_code(&ranges, table as u64, real as u64));
    // The table says "the same key" until the ini is read.
    // SAFETY: our fresh data page.
    unsafe {
        for i in 0..256 {
            *((table + i) as *mut u8) = i as u8;
        }
    }
    // SAFETY: complete code: the routine above (after its 16-byte header).
    let Ok(at) = (unsafe { crate::hooks::place_code(&page) }) else { return false };
    let code = at + 16;
    // SAFETY: the DLL's import slot, swapped if it still holds what was read.
    let current = unsafe { core::ptr::read_volatile(slot as *const usize) };
    if let Err(e) = unsafe { crate::hooks::swap_slot(slot, current, code) } {
        log(format_args!("bbc_mods.dll's key slot couldn't be changed: {e}"));
        return false;
    }
    s.slot = slot;
    s.real = real;
    s.code = code;
    s.table = table;
    log(format_args!("bbc_mods.dll found: the intimacy mod's keys follow {} ({} routine(s) of its key code)", FILE_NAME, routines.len()));
    true
}

#[cfg(not(all(target_os = "windows", target_arch = "x86_64")))]
fn install(_s: &mut State) -> bool {
    false
}

/// Points the DLL's slot back at `GetAsyncKeyState` (if it still points here).
pub fn uninstall() {
    let mut s = STATE.lock();
    if s.slot != 0 {
        // SAFETY: the DLL's import slot, put back if it is still ours.
        let _ = unsafe { crate::hooks::swap_slot(s.slot, s.code, s.real) };
        s.slot = 0;
        s.table = 0;
        s.text = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_names_go_both_ways() {
        for vk in [0x76u8, 0x08, 0xDD, 0xDB, 0x21, 0x22, 0xBB, 0xBD, 0x4A, 0x61, 0x10, 0] {
            assert_eq!(parse_key(&key_name(vk)), Some(vk), "{}", key_name(vk));
        }
        assert_eq!(parse_key("f3"), Some(0x72));
        assert_eq!(parse_key("Numpad 7"), Some(0x67));
        assert_eq!(parse_key("x"), Some(b'X'));
        assert_eq!(parse_key("none"), Some(0));
        assert_eq!(parse_key("F99"), None);
        assert_eq!(parse_key("banana"), None);
    }

    #[test]
    fn the_first_ini_keeps_every_key_and_a_change_moves_one() {
        let (table, problems) = parse(&default_text());
        assert!(problems.is_empty(), "{problems:?}");
        assert!(table.iter().enumerate().all(|(i, &k)| k as usize == i));
        let text = default_text().replace("choice_menu = F7", "choice_menu = F3").replace("faster = =", "faster = Numpad+");
        let (table, problems) = parse(&text);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(table[0x76], 0x72);
        assert_eq!(table[0xBB], 0x6B);
        assert_eq!(table[0x77], 0x77);
        let (table, problems) = parse("stop = none\nnope = F1\nquick_start = F99\n");
        assert_eq!(table[0x79], 0);
        assert_eq!(problems.len(), 2);
        assert_eq!(table[0x77], 0x77, "a bad key leaves the action as it was");
    }

    #[test]
    fn ids_are_unique_and_each_key_is_one_actions() {
        let all: Vec<&Action> = actions().collect();
        for (i, a) in all.iter().enumerate() {
            assert!(!all[i + 1..].iter().any(|b| b.id == a.id || b.key == a.key), "{}", a.id);
        }
    }

    #[test]
    fn the_remap_routine_checks_the_caller_then_jumps_on() {
        let code = remap_code(&[(0x1000, 0x2000), (0x5000, 0x6000)], 0xAAAA, 0xBBBB);
        assert_eq!(&code[..4], &[0x48, 0x8B, 0x04, 0x24]);
        // Each range: 10 + 3 + 2 + 10 + 3 + 2 bytes; "jb next" skips the 15 after it.
        let range = 30;
        assert_eq!(code[4 + 13], 0x72);
        assert_eq!(code[4 + 14], 15);
        let remap = 4 + 2 * range + 2;
        for r in 0..2 {
            let jb = 4 + r * range + 29;
            assert_eq!(code[jb - 1], 0x72);
            assert_eq!(jb + 1 + code[jb] as usize, remap, "range {r} jumps to the remap");
        }
        assert_eq!(&code[remap - 2..remap], &[0xEB, 18]);
        assert_eq!(&code[remap..remap + 2], &[0x49, 0xBA]);
        assert_eq!(&code[remap + 2..remap + 10], &0xAAAAu64.to_le_bytes());
        let pass = remap + 18;
        assert_eq!(&code[pass..pass + 6], &[0xFF, 0x25, 0, 0, 0, 0]);
        assert_eq!(&code[pass + 6..], &0xBBBBu64.to_le_bytes());
    }

    /// The real DLL, when it is beside the tests (mapped by its sections).
    #[test]
    fn the_intimacy_key_code_is_found_in_the_released_dll() {
        let Ok(file) = std::fs::read("/home/claude/work/bbcdll/bbc_mods.dll") else { return };
        let pe = u32_at(&file, 0x3c).unwrap() as usize;
        let size = u32_at(&file, pe + 0x18 + 0x38).unwrap() as usize;
        let headers = u32_at(&file, pe + 0x18 + 0x3c).unwrap() as usize;
        let mut img = alloc::vec![0u8; size];
        img[..headers].copy_from_slice(&file[..headers]);
        let sections = u16_at(&file, pe + 6).unwrap() as usize;
        let first = pe + 0x18 + u16_at(&file, pe + 0x14).unwrap() as usize;
        for i in 0..sections {
            let h = first + i * 40;
            let (va, raw_size, raw) = (u32_at(&file, h + 12).unwrap() as usize, u32_at(&file, h + 16).unwrap() as usize, u32_at(&file, h + 20).unwrap() as usize);
            let n = raw_size.min(size - va).min(file.len() - raw);
            img[va..va + n].copy_from_slice(&file[raw..raw + n]);
        }
        let slot = import_slot(&img, "user32.dll", "GetAsyncKeyState").unwrap();
        assert_eq!(slot, 0xf2388);
        let routines = routines_calling(&img, slot, &MARKER_KEYS);
        assert_eq!(routines, alloc::vec![(0x1a810, 0x1a810 + 0x3fc0)], "only the intimacy mod's key routine");
    }
}
