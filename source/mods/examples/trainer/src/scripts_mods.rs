//! Scripts & Mods: the Luau scripts in `scripts\`, the plug-ins in `plugins\`, and the menus that
//! plug-ins and scripts add to VITrainer (the mouse-and-keyboard and VFS plug-ins add theirs).
//!
//! * **Luau Scripts**: turn each script on or off (it moves between `scripts\` and
//!   `scripts\.disabled\`; the Luau plug-in notices and loads or unloads it), reload one or all,
//!   make a starter script, install an example from `scripts\examples\`. At most 8 run at once.
//! * **Plugin Menus**: the menus plug-ins register through `vitrainer_menu_get_ext_v1` (C ABI,
//!   exported by this module, also under its old name `vise_menu_get_ext_v1`) and the ones Luau
//!   scripts publish in `%LOCALAPPDATA%\VISE\custom_menu.json` (their commands go back through
//!   `custom_menu_cmd.json`).
//! * **Plugins**: turn each `.asi` on or off (it moves between `plugins\` and `plugins\.disabled\`),
//!   and reload the ones the core can reload.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::ffi::c_void;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use zrox::host as fs;
use zrox::menu::{Event, Menu, Page, Row};
use zrox::{Game, Result};

pub const PAGE: u32 = 480;
pub const LUAU: u32 = 481;
pub const EXAMPLES: u32 = 482;
pub const MENUS: u32 = 483;
pub const MENU_PAGE: u32 = 484;
pub const PLUGINS: u32 = 485;
const EMOTES: u32 = 960;
const EMOTES_SCRIPT: &str = "vi_emotes.luau";

fn is_emote_menu(id: &str) -> bool {
    id == "vi_emotes"
        || id.strip_prefix("vi_emotes_rdr_")
            .is_some_and(|page| !page.is_empty() && page.bytes().all(|b| b.is_ascii_digit()))
}

/// At most this many Luau scripts run at once (the Luau plug-in's limit).
pub const ACTIVE_SCRIPT_LIMIT: usize = 8;
const MAX_DIR_ENTRIES: usize = 256;
/// The Luau plug-in loads scripts up to this size.
pub const MAX_SCRIPT_BYTES: u64 = 256 * 1024;
const MAX_SUBMENUS: usize = 64;
const MAX_ITEMS: usize = 512;
const MAX_MENU_JSON: usize = 256 * 1024;
/// This menu's own plug-in file: always on, never moved.
pub const SELF_PLUGIN: &str = "vise-menu.asi";

// ------------------------------------------------------------------------------------------------
// Names
// ------------------------------------------------------------------------------------------------

fn is_reserved_stem(stem: &str) -> bool {
    let s = stem.to_ascii_uppercase();
    matches!(s.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (s.len() == 4 && (s.starts_with("COM") || s.starts_with("LPT")) && matches!(s.as_bytes()[3], b'1'..=b'9'))
}

/// A plain file name with extension `ext` (no folders, dots at either end, wildcards, control
/// characters or reserved device names), as the scripts and plug-ins folders take them.
pub fn is_valid_file_name(name: &str, ext: &str) -> bool {
    if name.len() <= ext.len() || name.len() > 128 {
        return false;
    }
    if name.starts_with(['.', ' ']) || name.ends_with([' ', '.']) || name.contains("..") {
        return false;
    }
    if name.chars().any(|c| (c as u32) < 0x20 || c as u32 == 0x7F || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')) {
        return false;
    }
    let (stem, tail) = name.split_at(name.len() - ext.len());
    if !tail.eq_ignore_ascii_case(ext) || stem.is_empty() {
        return false;
    }
    let base = stem.split('.').next().unwrap_or("");
    !base.is_empty() && !is_reserved_stem(stem) && !is_reserved_stem(base)
}

/// `storm_director.luau` → `Storm Director`.
pub fn display_name(file: &str) -> String {
    let stem = file.rsplit_once('.').map_or(file, |(s, _)| s);
    let mut out = String::with_capacity(stem.len());
    let mut cap = true;
    for c in stem.chars() {
        if c == '_' || c == '-' {
            if !out.is_empty() && !out.ends_with(' ') {
                out.push(' ');
            }
            cap = true;
        } else if cap && c.is_ascii_alphabetic() {
            out.push(c.to_ascii_uppercase());
            cap = false;
        } else {
            out.push(c);
            cap = c == ' ';
        }
    }
    let t = out.trim_end();
    if t.is_empty() { String::from(file) } else { String::from(t) }
}

pub fn size_text(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else {
        let tenths = (bytes * 10 + 512) / 1024;
        format!("{}.{} KB", tenths / 10, tenths % 10)
    }
}

// ------------------------------------------------------------------------------------------------
// Folders
// ------------------------------------------------------------------------------------------------

/// Where the VITrainer core runs (the runner's folder), with a trailing `\`.
fn root() -> Option<String> {
    zrox::core_plugin::core_dir()
}

/// A plain file of `dir` (no folders, links or hidden files) with extension `ext`.
fn files(dir: &str, ext: &str) -> Vec<(String, u64)> {
    let mut out: Vec<(String, u64)> = fs::list_host_dir(dir, MAX_DIR_ENTRIES)
        .unwrap_or_default()
        .into_iter()
        .filter(|e| !e.is_dir() && !e.is_link() && e.attributes & 0x2 == 0 && is_valid_file_name(&e.name, ext))
        .map(|e| (e.name, e.size))
        .collect();
    out.sort_by_key(|(n, _)| n.to_ascii_lowercase());
    out
}

fn exists(path: &str) -> bool {
    // A folder listing of its parent would do too; reading one byte is simpler.
    fs::read_host_file(path, 1).is_some()
}

// ------------------------------------------------------------------------------------------------
// Luau scripts
// ------------------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Script {
    pub file: String,
    pub size: u64,
    pub active: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Scripts {
    /// The `scripts\` folder (trailing `\`), when the core's folder is known.
    pub dir: Option<String>,
    pub scripts: Vec<Script>,
    /// `(file, size, installed, active)` under `scripts\examples\`.
    pub examples: Vec<(String, u64, bool, bool)>,
}

impl Scripts {
    pub fn active_count(&self) -> usize {
        self.scripts.iter().filter(|s| s.active).count()
    }

    /// Merges the active and disabled listings: an active copy wins over a disabled one of the same
    /// name, sorted by name.
    pub fn from_listings(dir: Option<String>, active: Vec<(String, u64)>, disabled: Vec<(String, u64)>, examples: Vec<(String, u64)>) -> Self {
        let mut scripts: Vec<Script> = active.into_iter().map(|(file, size)| Script { file, size, active: true }).collect();
        for (file, size) in disabled {
            if !scripts.iter().any(|s| s.file.eq_ignore_ascii_case(&file)) {
                scripts.push(Script { file, size, active: false });
            }
        }
        scripts.sort_by_key(|s| s.file.to_ascii_lowercase());
        let examples = examples
            .into_iter()
            .map(|(file, size)| {
                let found = scripts.iter().find(|s| s.file.eq_ignore_ascii_case(&file));
                (file, size, found.is_some(), found.is_some_and(|s| s.active))
            })
            .collect();
        Self { dir, scripts, examples }
    }

    pub fn scan() -> Self {
        let Some(root) = root() else { return Self::default() };
        let dir = format!("{root}scripts\\");
        Self::from_listings(
            Some(dir.clone()),
            files(&dir, ".luau"),
            files(&format!("{dir}.disabled"), ".luau"),
            files(&format!("{dir}examples"), ".luau"),
        )
    }
}

/// What a script action did, for the notice.
pub type Outcome = core::result::Result<String, String>;

fn scripts_dir() -> core::result::Result<String, String> {
    root().map(|r| format!("{r}scripts\\")).ok_or_else(|| String::from("The VITrainer core isn't running"))
}

pub fn set_script_active(file: &str, on: bool) -> Outcome {
    if !is_valid_file_name(file, ".luau") {
        return Err(String::from("That isn't a script name VITrainer accepts"));
    }
    let dir = scripts_dir()?;
    let disabled = format!("{dir}.disabled\\");
    if on {
        if Scripts::scan().active_count() >= ACTIVE_SCRIPT_LIMIT {
            return Err(format!("{ACTIVE_SCRIPT_LIMIT} scripts are already on: turn one off first"));
        }
        if exists(&format!("{dir}{file}")) {
            return Err(format!("{file} is already on"));
        }
        if fs::move_host_file(&format!("{disabled}{file}"), &format!("{dir}{file}")) {
            Ok(format!("{file} is on"))
        } else {
            Err(format!("Couldn't turn {file} on"))
        }
    } else {
        if !fs::create_host_dir(disabled.trim_end_matches('\\')) {
            return Err(String::from("Couldn't make the scripts\\.disabled folder"));
        }
        if exists(&format!("{disabled}{file}")) {
            return Err(format!("A turned-off copy of {file} is already in scripts\\.disabled"));
        }
        if fs::move_host_file(&format!("{dir}{file}"), &format!("{disabled}{file}")) {
            Ok(format!("{file} is off"))
        } else {
            Err(format!("Couldn't turn {file} off"))
        }
    }
}

pub fn reload_script(file: &str) -> Outcome {
    if !is_valid_file_name(file, ".luau") {
        return Err(String::from("That isn't a script name VITrainer accepts"));
    }
    let dir = scripts_dir()?;
    if fs::touch_host_file(&format!("{dir}{file}")) {
        Ok(format!("{file} reloads now"))
    } else {
        Err(format!("Couldn't reload {file}"))
    }
}

pub fn reload_all() -> Outcome {
    let s = Scripts::scan();
    let active: Vec<&Script> = s.scripts.iter().filter(|s| s.active).collect();
    if active.is_empty() {
        return Err(String::from("No scripts are on"));
    }
    let failed = active.iter().filter(|s| reload_script(&s.file).is_err()).count();
    if failed == 0 {
        Ok(format!("{} script{} reload now", active.len(), if active.len() == 1 { "" } else { "s" }))
    } else {
        Err(format!("{} of {} scripts couldn't be reloaded", failed, active.len()))
    }
}

const STARTER: &str = "-- A VITrainer Luau script, made from the menu (Scripts & Mods > Luau Scripts).
-- Change it and save while the game runs: it reloads at once.

local elapsed = 0
vitrainer.log_info(\"[starter_demo] Loaded\")

vitrainer.on_tick(function(dt)
    elapsed += dt
    if elapsed >= 10.0 then
        elapsed = 0
        vitrainer.log_info(\"[starter_demo] Still running\")
    end
end)
";

pub fn create_starter() -> Outcome {
    let dir = scripts_dir()?;
    if !fs::create_host_dir(dir.trim_end_matches('\\')) {
        return Err(String::from("Couldn't make the scripts folder"));
    }
    if Scripts::scan().active_count() >= ACTIVE_SCRIPT_LIMIT {
        return Err(format!("{ACTIVE_SCRIPT_LIMIT} scripts are already on: turn one off first"));
    }
    for i in 1..=16 {
        let name = if i == 1 { String::from("starter_demo.luau") } else { format!("starter_demo_{i}.luau") };
        if exists(&format!("{dir}{name}")) || exists(&format!("{dir}.disabled\\{name}")) {
            continue;
        }
        return if fs::write_new_file(&format!("{dir}{name}"), STARTER.as_bytes()) {
            Ok(format!("Made {name} in the scripts folder"))
        } else {
            Err(format!("Couldn't write {name}"))
        };
    }
    Err(String::from("starter_demo.luau to starter_demo_16.luau all exist already"))
}

pub fn install_example(file: &str) -> Outcome {
    if !is_valid_file_name(file, ".luau") {
        return Err(String::from("That isn't a script name VITrainer accepts"));
    }
    let dir = scripts_dir()?;
    let s = Scripts::scan();
    let Some((_, size, installed, active)) = s.examples.iter().find(|e| e.0.eq_ignore_ascii_case(file)) else {
        return Err(format!("{file} isn't in scripts\\examples"));
    };
    if *active {
        return Err(format!("{file} is already on"));
    }
    if *installed {
        return Err(format!("{file} is installed but off: turn it on in Luau Scripts"));
    }
    if *size > MAX_SCRIPT_BYTES {
        return Err(format!("{file} is over the 256 KB script limit"));
    }
    if s.active_count() >= ACTIVE_SCRIPT_LIMIT {
        return Err(format!("{ACTIVE_SCRIPT_LIMIT} scripts are already on: turn one off first"));
    }
    if fs::copy_host_file(&format!("{dir}examples\\{file}"), &format!("{dir}{file}"), false) {
        Ok(format!("{file} is installed and on"))
    } else {
        Err(format!("Couldn't install {file}"))
    }
}

// ------------------------------------------------------------------------------------------------
// Plug-ins
// ------------------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plugin {
    pub file: String,
    pub size: u64,
    pub active: bool,
}

pub fn plugins() -> Vec<Plugin> {
    let Some(root) = root() else { return Vec::new() };
    let dir = format!("{root}plugins\\");
    let mut out: Vec<Plugin> = files(&dir, ".asi").into_iter().map(|(file, size)| Plugin { file, size, active: true }).collect();
    for (file, size) in files(&format!("{dir}.disabled"), ".asi") {
        if !out.iter().any(|p| p.file.eq_ignore_ascii_case(&file)) {
            out.push(Plugin { file, size, active: false });
        }
    }
    out.sort_by_key(|p| p.file.to_ascii_lowercase());
    out
}

pub fn set_plugin_active(file: &str, on: bool) -> Outcome {
    if !is_valid_file_name(file, ".asi") {
        return Err(String::from("That isn't a plug-in name VITrainer accepts"));
    }
    if file.eq_ignore_ascii_case(SELF_PLUGIN) {
        return Err(String::from("This menu's own plug-in stays on"));
    }
    let root = root().ok_or_else(|| String::from("The VITrainer core isn't running"))?;
    let dir = format!("{root}plugins\\");
    let disabled = format!("{dir}.disabled\\");
    let (from, to) = if on { (format!("{disabled}{file}"), format!("{dir}{file}")) } else { (format!("{dir}{file}"), format!("{disabled}{file}")) };
    if !on && !fs::create_host_dir(disabled.trim_end_matches('\\')) {
        return Err(String::from("Couldn't make the plugins\\.disabled folder"));
    }
    if exists(&to) {
        return Err(format!("{file} is in both folders: remove one copy"));
    }
    if fs::move_host_file(&from, &to) {
        Ok(format!("{file} is {}; this takes effect the next time the game starts", if on { "on" } else { "off" }))
    } else {
        Err(format!("Couldn't move {file}{}", if on { "" } else { " (a loaded plug-in can be locked until the game closes)" }))
    }
}

/// Asks the core to reload every plug-in it can (VITrainer's own ones excepted). `false` when the
/// core can't now.
pub fn reload_plugins() -> bool {
    // SAFETY: the core's exports, looked up through the PEB.
    unsafe {
        let Some(f) = fs::resolve_proc("vise_core.dll", "vise_core_reload_plugin") else { return false };
        let reload: extern "C" fn(*const u8) -> i32 = core::mem::transmute(f);
        reload(core::ptr::null()) != 0
    }
}

/// How many plug-ins the core can reload.
pub fn reloadable_plugins() -> u32 {
    // SAFETY: as above.
    unsafe {
        let Some(f) = fs::resolve_proc("vise_core.dll", "vise_core_get_reloadable_plugin_count") else { return 0 };
        let count: extern "C" fn() -> u32 = core::mem::transmute(f);
        count()
    }
}

// ------------------------------------------------------------------------------------------------
// JSON (the Luau bridge's files)
// ------------------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(fields) => fields.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    pub fn str(&self) -> Option<&str> {
        if let Json::Str(s) = self { Some(s) } else { None }
    }
    pub fn arr(&self) -> &[Json] {
        if let Json::Arr(a) = self { a } else { &[] }
    }
}

struct Parser<'a> {
    b: &'a [u8],
    i: usize,
    depth: u32,
}

impl Parser<'_> {
    fn ws(&mut self) {
        while self.i < self.b.len() && matches!(self.b[self.i], b' ' | b'\t' | b'\r' | b'\n') {
            self.i += 1;
        }
    }
    fn eat(&mut self, c: u8) -> bool {
        self.ws();
        if self.b.get(self.i) == Some(&c) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn value(&mut self) -> Option<Json> {
        self.ws();
        self.depth += 1;
        if self.depth > 32 {
            return None;
        }
        let v = match *self.b.get(self.i)? {
            b'{' => {
                self.i += 1;
                let mut fields = Vec::new();
                if !self.eat(b'}') {
                    loop {
                        self.ws();
                        let k = self.string()?;
                        if !self.eat(b':') {
                            return None;
                        }
                        let v = self.value()?;
                        fields.push((k, v));
                        if self.eat(b',') {
                            continue;
                        }
                        if self.eat(b'}') {
                            break;
                        }
                        return None;
                    }
                }
                Json::Obj(fields)
            }
            b'[' => {
                self.i += 1;
                let mut items = Vec::new();
                if !self.eat(b']') {
                    loop {
                        items.push(self.value()?);
                        if self.eat(b',') {
                            continue;
                        }
                        if self.eat(b']') {
                            break;
                        }
                        return None;
                    }
                }
                Json::Arr(items)
            }
            b'"' => Json::Str(self.string()?),
            b't' if self.b[self.i..].starts_with(b"true") => {
                self.i += 4;
                Json::Bool(true)
            }
            b'f' if self.b[self.i..].starts_with(b"false") => {
                self.i += 5;
                Json::Bool(false)
            }
            b'n' if self.b[self.i..].starts_with(b"null") => {
                self.i += 4;
                Json::Null
            }
            b'-' | b'0'..=b'9' => {
                let start = self.i;
                while self.i < self.b.len() && matches!(self.b[self.i], b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9') {
                    self.i += 1;
                }
                let text = core::str::from_utf8(&self.b[start..self.i]).ok()?;
                Json::Num(text.parse::<f64>().ok()?)
            }
            _ => return None,
        };
        self.depth -= 1;
        Some(v)
    }
    fn string(&mut self) -> Option<String> {
        if self.b.get(self.i) != Some(&b'"') {
            return None;
        }
        self.i += 1;
        let mut out: Vec<u8> = Vec::new();
        loop {
            let c = *self.b.get(self.i)?;
            self.i += 1;
            match c {
                b'"' => break,
                b'\\' => {
                    let e = *self.b.get(self.i)?;
                    self.i += 1;
                    match e {
                        b'"' | b'\\' | b'/' => out.push(e),
                        b'b' => out.push(8),
                        b'f' => out.push(12),
                        b'n' => out.push(b'\n'),
                        b'r' => out.push(b'\r'),
                        b't' => out.push(b'\t'),
                        b'u' => {
                            let hex = |p: &mut Self| -> Option<u32> {
                                let h = core::str::from_utf8(p.b.get(p.i..p.i + 4)?).ok()?;
                                p.i += 4;
                                u32::from_str_radix(h, 16).ok()
                            };
                            let mut cp = hex(self)?;
                            if (0xD800..0xDC00).contains(&cp) && self.b.get(self.i..self.i + 2) == Some(b"\\u") {
                                self.i += 2;
                                let lo = hex(self)?;
                                if (0xDC00..0xE000).contains(&lo) {
                                    cp = 0x10000 + ((cp - 0xD800) << 10) + (lo - 0xDC00);
                                }
                            }
                            let ch = char::from_u32(cp).unwrap_or('\u{FFFD}');
                            let mut buf = [0u8; 4];
                            out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                        }
                        _ => return None,
                    }
                }
                c if c < 0x20 => return None,
                c => out.push(c),
            }
        }
        Some(String::from_utf8_lossy(&out).into_owned())
    }
}

pub fn parse_json(text: &[u8]) -> Option<Json> {
    let mut p = Parser { b: text, i: 0, depth: 0 };
    // A UTF-8 byte order mark is fine.
    if text.starts_with(&[0xEF, 0xBB, 0xBF]) {
        p.i = 3;
    }
    let v = p.value()?;
    p.ws();
    (p.i == text.len()).then_some(v)
}

pub fn escape_json(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

// ------------------------------------------------------------------------------------------------
// The registry of plug-in and script menus
// ------------------------------------------------------------------------------------------------

/// Letters, digits, `_`, `-`, `.`; at most 64.
pub fn clean_id(raw: &str) -> String {
    raw.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.')).take(64).collect()
}

/// No control characters, trimmed, at most `max` characters.
pub fn clean_text(raw: &str, max: usize) -> String {
    let s: String = raw.chars().filter(|&c| (c as u32) >= 0x20 && c as u32 != 0x7F).take(max).collect();
    String::from(s.trim())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Plugin,
    Luau,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Action,
    Toggle,
}

#[derive(Clone, Debug)]
pub struct Submenu {
    pub handle: u64,
    pub id: String,
    pub title: String,
    pub description: String,
    pub source: Source,
}

#[derive(Clone, Debug)]
pub struct Item {
    pub handle: u64,
    pub page: String,
    pub command: String,
    pub kind: Kind,
    pub label: String,
    pub description: String,
    pub on: bool,
    pub source: Source,
    /// The plug-in's callback (`fn(user)` or `fn(user, enabled)`) and its user pointer.
    pub callback: usize,
    pub user: usize,
}

pub struct Registry {
    next: u64,
    pub submenus: Vec<Submenu>,
    pub items: Vec<Item>,
    /// The Luau bridge file as last read (its bytes' hash), and the command counter.
    json_stamp: u64,
    session: u64,
    seq: u64,
}

impl Registry {
    pub const fn new() -> Self {
        Self { next: 1, submenus: Vec::new(), items: Vec::new(), json_stamp: 0, session: 0, seq: 0 }
    }

    fn handle(&mut self) -> u64 {
        let h = self.next;
        self.next += 1;
        h
    }

    pub fn register_submenu(&mut self, id: &str, title: &str, description: &str, source: Source) -> core::result::Result<u64, i32> {
        let (id, title, description) = (clean_id(id), clean_text(title, 80), clean_text(description, 240));
        if id.is_empty() || title.is_empty() {
            return Err(ERR_INVALID_ARG);
        }
        let existing = self.submenus.iter().position(|s| s.id == id);
        if existing.is_none() && self.submenus.len() >= MAX_SUBMENUS {
            return Err(ERR_OUT_OF_MEMORY);
        }
        let handle = self.handle();
        let description = if description.is_empty() {
            String::from(match source {
                Source::Plugin => "Added by a plug-in.",
                Source::Luau => "Added by a Luau script.",
            })
        } else {
            description
        };
        let entry = Submenu { handle, id: id.clone(), title, description, source };
        match existing {
            Some(i) => {
                self.items.retain(|it| it.page != id);
                self.submenus[i] = entry;
            }
            None => self.submenus.push(entry),
        }
        bump();
        Ok(handle)
    }

    pub fn unregister_submenu(&mut self, handle: u64) -> i32 {
        let Some(i) = self.submenus.iter().position(|s| s.handle == handle) else { return ERR_NOT_FOUND };
        let id = self.submenus.remove(i).id;
        self.items.retain(|it| it.page != id);
        bump();
        OK
    }

    #[allow(clippy::too_many_arguments)]
    pub fn register_item(&mut self, page: &str, label: &str, description: &str, kind: Kind, on: bool, source: Source, command: &str, callback: usize, user: usize) -> core::result::Result<u64, i32> {
        let page_id = clean_id(page);
        if !page.is_empty() && page_id.is_empty() {
            return Err(ERR_INVALID_ARG);
        }
        let (label, description) = (clean_text(label, 80), clean_text(description, 240));
        if label.is_empty() || (source == Source::Plugin && callback == 0) {
            return Err(ERR_INVALID_ARG);
        }
        if self.items.len() >= MAX_ITEMS {
            return Err(ERR_OUT_OF_MEMORY);
        }
        if !page_id.is_empty() && !self.submenus.iter().any(|s| s.id == page_id) {
            return Err(ERR_NOT_FOUND);
        }
        let handle = self.handle();
        let command = clean_id(command);
        let command = if command.is_empty() { label.clone() } else { command };
        self.items.push(Item { handle, page: page_id, command, kind, label, description, on, source, callback, user });
        bump();
        Ok(handle)
    }

    pub fn unregister_item(&mut self, handle: u64) -> i32 {
        let Some(i) = self.items.iter().position(|it| it.handle == handle) else { return ERR_NOT_FOUND };
        self.items.remove(i);
        bump();
        OK
    }

    pub fn set_toggle(&mut self, handle: u64, on: bool) -> i32 {
        match self.items.iter_mut().find(|it| it.handle == handle && it.kind == Kind::Toggle) {
            Some(it) => {
                if it.on != on {
                    it.on = on;
                    bump();
                }
                OK
            }
            None => ERR_NOT_FOUND,
        }
    }

    /// Replaces the Luau scripts' menus with `json`'s (`{"menus":[{id,title,description,items:[{id,
    /// label,description,type,value}]}]}`), keeping each toggle's state by its menu and item ids.
    /// `false` (nothing changed) when it isn't such a file.
    pub fn load_luau_menus(&mut self, json: &Json) -> bool {
        let Some(menus) = json.get("menus") else { return false };
        let kept: Vec<(String, String, bool)> = self
            .items
            .iter()
            .filter(|it| it.source == Source::Luau && it.kind == Kind::Toggle)
            .map(|it| (it.page.clone(), it.command.clone(), it.on))
            .collect();
        let luau_pages: Vec<String> = self.submenus.iter().filter(|s| s.source == Source::Luau).map(|s| s.id.clone()).collect();
        self.submenus.retain(|s| s.source != Source::Luau);
        self.items.retain(|it| it.source != Source::Luau && !luau_pages.contains(&it.page));
        for m in menus.arr() {
            if self.submenus.len() >= MAX_SUBMENUS {
                break;
            }
            let (Some(id), Some(title)) = (m.get("id").and_then(Json::str), m.get("title").and_then(Json::str)) else { continue };
            let (id, title) = (clean_id(id), clean_text(title, 80));
            if id.is_empty() || title.is_empty() || self.submenus.iter().any(|s| s.id == id) {
                continue;
            }
            let description = clean_text(m.get("description").and_then(Json::str).unwrap_or(""), 240);
            let handle = self.handle();
            self.submenus.push(Submenu {
                handle,
                id: id.clone(),
                title,
                description: if description.is_empty() { String::from("Added by a Luau script.") } else { description },
                source: Source::Luau,
            });
            for it in m.get("items").map_or(&[][..], Json::arr) {
                if self.items.len() >= MAX_ITEMS {
                    break;
                }
                let Some(label) = it.get("label").and_then(Json::str).map(|l| clean_text(l, 80)).filter(|l| !l.is_empty()) else { continue };
                let mut command = clean_id(it.get("id").and_then(Json::str).unwrap_or(""));
                if command.is_empty() {
                    command = clean_id(&label);
                }
                let kind = if it.get("type").and_then(Json::str) == Some("toggle") { Kind::Toggle } else { Kind::Action };
                let initial = matches!(it.get("value"), Some(Json::Bool(true)));
                let on = kept.iter().find(|(p, c, _)| *p == id && *c == command).map_or(initial, |k| k.2);
                let handle = self.handle();
                self.items.push(Item {
                    handle,
                    page: id.clone(),
                    command,
                    kind,
                    label,
                    description: clean_text(it.get("description").and_then(Json::str).unwrap_or(""), 240),
                    on,
                    source: Source::Luau,
                    callback: 0,
                    user: 0,
                });
            }
        }
        bump();
        true
    }

    /// Removes the Luau scripts' menus (their file is gone).
    pub fn clear_luau_menus(&mut self) {
        let before = (self.submenus.len(), self.items.len());
        let pages: Vec<String> = self.submenus.iter().filter(|s| s.source == Source::Luau).map(|s| s.id.clone()).collect();
        self.submenus.retain(|s| s.source != Source::Luau);
        self.items.retain(|it| it.source != Source::Luau && !pages.contains(&it.page));
        if before != (self.submenus.len(), self.items.len()) {
            bump();
        }
    }

    /// The command a Luau menu item sends back (`custom_menu_cmd.json`).
    pub fn command_json(&mut self, item: &Item, toggle_to: Option<bool>) -> String {
        if self.session == 0 {
            self.session = clock_ms().max(1);
        }
        self.seq += 1;
        format!(
            "{{\n  \"session\": \"{}\",\n  \"seq\": {},\n  \"menu_id\": \"{}\",\n  \"item_id\": \"{}\",\n  \"type\": \"{}\",\n  \"value\": {}\n}}\n",
            self.session,
            self.seq,
            escape_json(&item.page),
            escape_json(&item.command),
            if toggle_to.is_some() { "toggle" } else { "action" },
            toggle_to.unwrap_or(false),
        )
    }
}

impl Default for Registry {
    fn default() -> Self {
        Self::new()
    }
}

static REGISTRY: Lock<Registry> = Lock::new(Registry::new());

// The game's lock (a Windows SRW lock); tests, which have no Windows, use a plain spin lock.
#[cfg(not(test))]
use zrox::host::Mutex as Lock;
#[cfg(test)]
use test_lock::Lock;

#[cfg(test)]
mod test_lock {
    use core::cell::UnsafeCell;
    use core::ops::{Deref, DerefMut};
    use core::sync::atomic::{AtomicBool, Ordering};

    pub struct Lock<T> {
        held: AtomicBool,
        value: UnsafeCell<T>,
    }

    // SAFETY: access to `value` only through a guard, which `held` makes exclusive.
    unsafe impl<T: Send> Sync for Lock<T> {}

    pub struct Guard<'a, T>(&'a Lock<T>);

    impl<T> Lock<T> {
        pub const fn new(value: T) -> Self {
            Lock { held: AtomicBool::new(false), value: UnsafeCell::new(value) }
        }

        pub fn lock(&self) -> Guard<'_, T> {
            while self.held.compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed).is_err() {
                core::hint::spin_loop();
            }
            Guard(self)
        }
    }

    impl<T> Deref for Guard<'_, T> {
        type Target = T;
        fn deref(&self) -> &T {
            // SAFETY: the guard holds the lock.
            unsafe { &*self.0.value.get() }
        }
    }

    impl<T> DerefMut for Guard<'_, T> {
        fn deref_mut(&mut self) -> &mut T {
            // SAFETY: the guard holds the lock.
            unsafe { &mut *self.0.value.get() }
        }
    }

    impl<T> Drop for Guard<'_, T> {
        fn drop(&mut self) {
            self.0.held.store(false, Ordering::Release);
        }
    }
}
/// Bumped on every change, so open pages know to redraw.
static GENERATION: AtomicU32 = AtomicU32::new(0);
static LAST_JSON_CHECK: AtomicU64 = AtomicU64::new(0);

/// The game's clock in milliseconds (a fixed time in tests, which have no Windows clock).
#[cfg(not(test))]
fn clock_ms() -> u64 {
    zrox::__private::rt::sys::now_ms()
}

#[cfg(test)]
fn clock_ms() -> u64 {
    1_000
}

fn bump() {
    GENERATION.fetch_add(1, Ordering::AcqRel);
}

fn generation() -> u32 {
    GENERATION.load(Ordering::Acquire)
}

fn bridge_dir() -> Option<String> {
    fs::env_var("LOCALAPPDATA").filter(|d| !d.is_empty()).map(|d| format!("{}\\VISE\\", d.trim_end_matches('\\')))
}

/// Re-reads `custom_menu.json` when it changed (or when `force`). `true` when the menus changed.
pub fn sync_luau_menus(force: bool) -> bool {
    let Some(dir) = bridge_dir() else { return false };
    let file = fs::read_host_file(&format!("{dir}custom_menu.json"), MAX_MENU_JSON + 1);
    let mut reg = REGISTRY.lock();
    match file {
        None => {
            let had = reg.json_stamp != 0;
            reg.json_stamp = 0;
            reg.clear_luau_menus();
            had
        }
        Some(bytes) if bytes.is_empty() || bytes.len() > MAX_MENU_JSON => false,
        Some(bytes) => {
            let stamp = zrox::__private::rt::hot::fnv1a(&bytes).max(1);
            if !force && stamp == reg.json_stamp {
                return false;
            }
            let Some(json) = parse_json(&bytes) else { return false };
            if !reg.load_luau_menus(&json) {
                return false;
            }
            reg.json_stamp = stamp;
            true
        }
    }
}

/// Every couple of seconds while a menu page shows these menus.
fn sync_now_and_then() {
    let now = clock_ms();
    if now.saturating_sub(LAST_JSON_CHECK.load(Ordering::Relaxed)) >= 2000 {
        LAST_JSON_CHECK.store(now, Ordering::Relaxed);
        sync_luau_menus(false);
    }
}

/// Runs an item (an action, or a toggle set to `on`): a plug-in's callback, or a Luau script's
/// command file. Returns what to tell the player when it couldn't.
pub fn invoke(handle: u64, on: Option<bool>) -> core::result::Result<(), String> {
    let (item, command) = {
        let mut reg = REGISTRY.lock();
        let Some(item) = reg.items.iter().find(|it| it.handle == handle).cloned() else {
            return Err(String::from("That menu item is gone"));
        };
        let command = (item.source == Source::Luau).then(|| reg.command_json(&item, on.filter(|_| item.kind == Kind::Toggle)));
        if let (Some(v), Kind::Toggle) = (on, item.kind) {
            if let Some(it) = reg.items.iter_mut().find(|it| it.handle == handle) {
                it.on = v;
            }
            bump();
        }
        (item, command)
    };
    if let Some(cmd) = command {
        let Some(dir) = bridge_dir() else { return Err(String::from("No %LOCALAPPDATA% folder")) };
        if !fs::write_host_file_atomic(&format!("{dir}custom_menu_cmd.json"), cmd.as_bytes()) {
            return Err(String::from("Couldn't hand the command to the script"));
        }
        return Ok(());
    }
    // Outside the lock: a callback may register or change items itself.
    // SAFETY: the plug-in registered these function pointers with these signatures.
    unsafe {
        match (item.kind, on) {
            (Kind::Toggle, Some(v)) => {
                let f: extern "C" fn(*mut c_void, i32) = core::mem::transmute(item.callback);
                f(item.user as *mut c_void, v as i32);
            }
            _ => {
                let f: extern "C" fn(*mut c_void) = core::mem::transmute(item.callback);
                f(item.user as *mut c_void);
            }
        }
    }
    Ok(())
}

// ------------------------------------------------------------------------------------------------
// The C ABI table (vitrainer_menu_ext_v1, menu extension ABI 1.1)
// ------------------------------------------------------------------------------------------------

const OK: i32 = 0;
const ERR_INVALID_ARG: i32 = 1;
const ERR_OUT_OF_MEMORY: i32 = 5;
const ERR_NOT_FOUND: i32 = 6;
const ERR_UNAVAILABLE: i32 = 7;

type CStr = *const u8;

/// A C string (at most 512 bytes read), `""` for null.
///
/// # Safety
/// `p` must be null or NUL-terminated.
unsafe fn c_text(p: CStr) -> String {
    if p.is_null() {
        return String::new();
    }
    let mut n = 0;
    while n < 512 && *p.add(n) != 0 {
        n += 1;
    }
    String::from_utf8_lossy(core::slice::from_raw_parts(p, n)).into_owned()
}

#[repr(C)]
pub struct ExtV1 {
    pub size: u32,
    pub abi_major: u16,
    pub abi_minor: u16,
    pub register_submenu: unsafe extern "C" fn(CStr, CStr, CStr, *mut u64) -> i32,
    pub unregister_submenu: extern "C" fn(u64) -> i32,
    pub register_action: unsafe extern "C" fn(CStr, CStr, CStr, usize, *mut c_void, *mut u64) -> i32,
    pub register_toggle: unsafe extern "C" fn(CStr, CStr, CStr, i32, usize, *mut c_void, *mut u64) -> i32,
    pub unregister_item: extern "C" fn(u64) -> i32,
    pub set_toggle_state: extern "C" fn(u64, i32) -> i32,
    pub is_menu_open: extern "C" fn() -> i32,
}

fn ready() -> bool {
    // The registry lives on the game's heap, which the trainer reaches once it has linked itself in.
    cfg!(test) || zrox::core_plugin::active()
}

unsafe extern "C" fn ext_register_submenu(id: CStr, title: CStr, description: CStr, out: *mut u64) -> i32 {
    if out.is_null() || id.is_null() || title.is_null() {
        return ERR_INVALID_ARG;
    }
    *out = 0;
    if !ready() {
        return ERR_UNAVAILABLE;
    }
    match REGISTRY.lock().register_submenu(&c_text(id), &c_text(title), &c_text(description), Source::Plugin) {
        Ok(h) => {
            *out = h;
            OK
        }
        Err(e) => e,
    }
}

extern "C" fn ext_unregister_submenu(handle: u64) -> i32 {
    if handle == 0 || !ready() {
        return if handle == 0 { ERR_INVALID_ARG } else { ERR_UNAVAILABLE };
    }
    REGISTRY.lock().unregister_submenu(handle)
}

unsafe extern "C" fn ext_register_action(page: CStr, label: CStr, description: CStr, f: usize, user: *mut c_void, out: *mut u64) -> i32 {
    if out.is_null() || label.is_null() || f == 0 {
        return ERR_INVALID_ARG;
    }
    *out = 0;
    if !ready() {
        return ERR_UNAVAILABLE;
    }
    match REGISTRY.lock().register_item(&c_text(page), &c_text(label), &c_text(description), Kind::Action, false, Source::Plugin, "", f, user as usize) {
        Ok(h) => {
            *out = h;
            OK
        }
        Err(e) => e,
    }
}

unsafe extern "C" fn ext_register_toggle(page: CStr, label: CStr, description: CStr, initial: i32, f: usize, user: *mut c_void, out: *mut u64) -> i32 {
    if out.is_null() || label.is_null() || f == 0 {
        return ERR_INVALID_ARG;
    }
    *out = 0;
    if !ready() {
        return ERR_UNAVAILABLE;
    }
    match REGISTRY.lock().register_item(&c_text(page), &c_text(label), &c_text(description), Kind::Toggle, initial != 0, Source::Plugin, "", f, user as usize) {
        Ok(h) => {
            *out = h;
            OK
        }
        Err(e) => e,
    }
}

extern "C" fn ext_unregister_item(handle: u64) -> i32 {
    if handle == 0 || !ready() {
        return if handle == 0 { ERR_INVALID_ARG } else { ERR_UNAVAILABLE };
    }
    REGISTRY.lock().unregister_item(handle)
}

extern "C" fn ext_set_toggle_state(handle: u64, on: i32) -> i32 {
    if handle == 0 || !ready() {
        return if handle == 0 { ERR_INVALID_ARG } else { ERR_UNAVAILABLE };
    }
    REGISTRY.lock().set_toggle(handle, on != 0)
}

extern "C" fn ext_is_menu_open() -> i32 {
    zrox::menu::is_open() as i32
}

pub static EXT_V1: ExtV1 = ExtV1 {
    size: core::mem::size_of::<ExtV1>() as u32,
    abi_major: 1,
    abi_minor: 1,
    register_submenu: ext_register_submenu,
    unregister_submenu: ext_unregister_submenu,
    register_action: ext_register_action,
    register_toggle: ext_register_toggle,
    unregister_item: ext_unregister_item,
    set_toggle_state: ext_set_toggle_state,
    is_menu_open: ext_is_menu_open,
};

/// The table, or null until the trainer has linked itself in (plug-ins ask again later).
pub fn ext_table() -> *const ExtV1 {
    if ready() { &EXT_V1 } else { core::ptr::null() }
}

// ------------------------------------------------------------------------------------------------
// The pages
// ------------------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
enum LuauRow {
    Refresh,
    ReloadAll,
    Starter,
    Examples,
    Toggle(String),
    Reload(String),
    Missing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum MenuRowRef {
    Refresh,
    Submenu(String),
    Item(u64),
}

#[derive(Default)]
pub struct ScriptsMods {
    luau: Vec<LuauRow>,
    examples: Vec<String>,
    menus: Vec<MenuRowRef>,
    menu_page: String,
    menu_items: Vec<u64>,
    plugins: Vec<String>,
    emote_menus: Vec<String>,
    shown_generation: u32,
}

fn say(g: &Game<'_>, outcome: &Outcome) {
    match outcome {
        Ok(m) | Err(m) => crate::say(g, m),
    }
}

impl ScriptsMods {
    pub fn main_row() -> Row {
        Row::submenu("Scripts & Mods").description("Luau scripts, plug-ins, and the menus they add (mouse and keyboard, VFS, your scripts).")
    }

    fn page(&self) -> Page {
        let s = Scripts::scan();
        let reg = REGISTRY.lock();
        let menus = reg.submenus.len() + reg.items.iter().filter(|it| it.page.is_empty()).count();
        drop(reg);
        let plugins = plugins();
        let mut rows = alloc::vec![
            Row::submenu("Luau Scripts")
                .detail(format!("{}/{ACTIVE_SCRIPT_LIMIT} on", s.active_count()))
                .description("Turn scripts on or off, reload them, make a starter script, or install an example."),
            Row::submenu("Plugin Menus")
                .detail(format!("{menus}"))
                .description("Menus and settings that plug-ins and Luau scripts add: mouse and keyboard, VFS loose files, and your scripts' own menus."),
            Row::submenu("Plugins")
                .detail(format!("{} on", plugins.iter().filter(|p| p.active).count()))
                .description("Turn .asi plug-ins on or off. A change takes effect the next time the game starts."),
        ];
        let reloadable = reloadable_plugins();
        rows.push(
            Row::action("Reload Plugins")
                .detail(format!("{reloadable}"))
                .description("Loads every plug-in the core can reload again from its file (VITrainer's own ones stay as they are). See VITrainer.log for the results."),
        );
        if root().is_none() {
            rows.push(Row::action("VITrainer core not found").description("Scripts and plug-ins are managed while VITrainer runs from Install-VITrainer.cmd's install."));
        }
        Page::new(PAGE, "Scripts & Mods", rows)
    }

    fn luau_page(&mut self) -> Page {
        let s = Scripts::scan();
        let mut rows = Vec::new();
        self.luau.clear();
        let push = |r: Row, k: LuauRow, rows: &mut Vec<Row>, map: &mut Vec<LuauRow>| {
            rows.push(r);
            map.push(k);
        };
        let map = &mut self.luau;
        if s.dir.is_none() {
            push(Row::action("VITrainer core not found").description("Scripts are managed while VITrainer runs from its install."), LuauRow::Missing, &mut rows, map);
            return Page::new(LUAU, "Luau Scripts", rows);
        }
        push(
            Row::action("Refresh List").detail(format!("{} found", s.scripts.len())).description("Looks at the scripts folder again."),
            LuauRow::Refresh,
            &mut rows,
            map,
        );
        push(
            Row::action("Reload All Scripts").detail(format!("{} on", s.active_count())).description("Every script that is on loads again from its file."),
            LuauRow::ReloadAll,
            &mut rows,
            map,
        );
        push(
            Row::action("Create Starter Script").description("Makes starter_demo.luau in the scripts folder, on and ready: change it and save while the game runs to see it reload."),
            LuauRow::Starter,
            &mut rows,
            map,
        );
        if !s.examples.is_empty() {
            push(
                Row::submenu("Install Example Script").detail(format!("{}", s.examples.len())).description("Copies one of the scripts in scripts\\examples into the scripts folder, on."),
                LuauRow::Examples,
                &mut rows,
                map,
            );
        }
        for sc in s.scripts.iter().filter(|s| !s.file.eq_ignore_ascii_case(EMOTES_SCRIPT)) {
            let big = if sc.size > MAX_SCRIPT_BYTES { ", over the 256 KB limit" } else { "" };
            push(
                Row::toggle(&sc.file, sc.active).detail(size_text(sc.size)).description(format!(
                    "{} ({}{big}). {}",
                    display_name(&sc.file),
                    size_text(sc.size),
                    if sc.active { "On: select to turn it off." } else { "Off: select to turn it on." }
                )),
                LuauRow::Toggle(sc.file.clone()),
                &mut rows,
                map,
            );
        }
        for sc in s.scripts.iter().filter(|s| s.active && !s.file.eq_ignore_ascii_case(EMOTES_SCRIPT)) {
            push(
                Row::action(format!("Reload {}", sc.file)).description("Loads this script again from its file."),
                LuauRow::Reload(sc.file.clone()),
                &mut rows,
                map,
            );
        }
        Page::new(LUAU, format!("Luau Scripts ({}/{ACTIVE_SCRIPT_LIMIT})", s.active_count()), rows)
    }

    fn examples_page(&mut self) -> Page {
        let s = Scripts::scan();
        self.examples = s.examples.iter().map(|e| e.0.clone()).collect();
        let rows = s
            .examples
            .iter()
            .map(|(file, size, installed, active)| {
                let (detail, what) = match (installed, active) {
                    (_, true) => ("on", "Already installed and on."),
                    (true, false) => ("off", "Already installed, turned off: turn it on in Luau Scripts."),
                    _ => ("", "Copies it into the scripts folder, on."),
                };
                Row::action(file.as_str()).detail(detail).description(format!("{} ({}). {what}", display_name(file), size_text(*size)))
            })
            .collect();
        Page::new(EXAMPLES, "Example Scripts", rows)
    }

    fn menus_page(&mut self) -> Page {
        sync_luau_menus(false);
        let reg = REGISTRY.lock();
        let mut rows = Vec::new();
        self.menus.clear();
        rows.push(Row::action("Refresh Script Menus").description("Reads the menus your Luau scripts publish again (%LOCALAPPDATA%\\VISE\\custom_menu.json)."));
        self.menus.push(MenuRowRef::Refresh);
        for s in reg.submenus.iter().filter(|s| !is_emote_menu(&s.id) && s.id != "discord_rpc") {
            let n = reg.items.iter().filter(|it| it.page == s.id).count();
            let by = if s.source == Source::Luau { "Luau" } else { "Plugin" };
            rows.push(Row::submenu(s.title.as_str()).detail(format!("{by} ({n})")).description(s.description.as_str()));
            self.menus.push(MenuRowRef::Submenu(s.id.clone()));
        }
        for it in reg.items.iter().filter(|it| it.page.is_empty()) {
            rows.push(item_row(it));
            self.menus.push(MenuRowRef::Item(it.handle));
        }
        if rows.len() == 1 {
            rows.push(Row::action("No plug-in or script menus yet").description(
                "Plug-ins add theirs with vitrainer_menu_get_ext_v1 (from vise-menu.asi); Luau scripts with the menu_bridge library.",
            ));
            self.menus.push(MenuRowRef::Refresh);
        }
        self.shown_generation = generation();
        Page::new(MENUS, "Plugin Menus", rows)
    }

    pub fn open_discord_rpc(&mut self, menu: &mut Menu) {
        sync_luau_menus(true);
        let page = self.menu_page("discord_rpc");
        menu.push(page);
    }

    pub fn open_emotes(&mut self, menu: &mut Menu) {
        sync_luau_menus(false);
        menu.push(self.emotes_page());
    }

    fn emotes_page(&mut self) -> Page {
        self.emote_menus.clear();
        self.shown_generation = generation();
        let scripts = Scripts::scan();
        let Some(emotes) = scripts.scripts.iter().find(|s| s.file.eq_ignore_ascii_case(EMOTES_SCRIPT)) else {
            return Page::new(EMOTES, "VI Emotes", alloc::vec![
                Row::action("VI Emotes script missing").description("Check the VITrainer bundle's scripts folder."),
            ]);
        };
        let mut rows = alloc::vec![
            Row::toggle("VI Emotes", emotes.active)
                .description("Enables your emote shortcuts and settings. The choice is saved between sessions."),
        ];
        if emotes.active {
            let registry = REGISTRY.lock();
            for page in registry.submenus.iter().filter(|p| is_emote_menu(&p.id)) {
                let title = if page.id == "vi_emotes" { "Settings" } else { page.title.as_str() };
                rows.push(Row::submenu(title).description(page.description.as_str()));
                self.emote_menus.push(page.id.clone());
            }
            if self.emote_menus.is_empty() {
                rows.push(Row::action("Waiting for VI Emotes").description("Settings appear after Luau loads the script."));
            }
        }
        Page::new(EMOTES, "VI Emotes", rows)
    }

    fn menu_page(&mut self, id: &str) -> Page {
        let reg = REGISTRY.lock();
        self.menu_page = String::from(id);
        self.menu_items.clear();
        let title = reg.submenus.iter().find(|s| s.id == id).map_or_else(|| String::from(id), |s| s.title.clone());
        let mut rows = Vec::new();
        if !reg.submenus.iter().any(|s| s.id == id) {
            rows.push(Row::action("This menu is gone").description("The plug-in or script that added it removed it."));
            self.menu_items.push(0);
        }
        for it in reg.items.iter().filter(|it| it.page == id) {
            rows.push(item_row(it));
            self.menu_items.push(it.handle);
        }
        if rows.is_empty() {
            rows.push(Row::action("Nothing here yet").description("The plug-in or script hasn't added anything to this menu."));
            self.menu_items.push(0);
        }
        if id == "discord_rpc" {
            let status = zrox::core_plugin::core_dir().and_then(|dir| {
                zrox::host::read_host_file(&format!("{dir}tools/discord-rpc/VITrainer-DiscordRPC.status"), 512)
                    .and_then(|bytes| String::from_utf8(bytes).ok())
            }).unwrap_or_else(|| String::from("Waiting For Companion"));
            rows.push(Row::action("Discord Connection Status").detail(status)
                .description("Companion output is saved in tools/discord-rpc/VITrainer-DiscordRPC.log."));
            self.menu_items.push(0);
        }
        self.shown_generation = generation();
        Page::new(MENU_PAGE, title, rows)
    }

    fn plugins_page(&mut self) -> Page {
        let list = plugins();
        self.plugins = list.iter().map(|p| p.file.clone()).collect();
        let rows: Vec<Row> = list
            .iter()
            .map(|p| {
                if p.file.eq_ignore_ascii_case(SELF_PLUGIN) {
                    Row::action(p.file.as_str()).detail("this menu").description("VITrainer's menu itself: it stays on.")
                } else {
                    Row::toggle(p.file.as_str(), p.active).detail(size_text(p.size)).description(format!(
                        "{}. Select to turn it {}; it takes effect the next time the game starts.",
                        if p.active { "On" } else { "Off" },
                        if p.active { "off" } else { "on" }
                    ))
                }
            })
            .collect();
        let rows = if rows.is_empty() {
            self.plugins.push(String::new());
            alloc::vec![Row::action("No plug-ins found").description("Plug-ins are .asi files in the plugins folder next to the runner.")]
        } else {
            rows
        };
        Page::new(PLUGINS, "Plugins", rows)
    }

    /// Redraws a shown page of plug-in menus when a plug-in or script changed them.
    pub fn refresh(&mut self, menu: &mut Menu) {
        let shown = menu.page().map(|p| p.id);
        if !matches!(shown, Some(MENUS | MENU_PAGE | EMOTES)) {
            return;
        }
        sync_now_and_then();
        if generation() == self.shown_generation {
            return;
        }
        let selected = menu.page().map_or(0, Page::selected);
        let page = if shown == Some(MENUS) {
            self.menus_page()
        } else if shown == Some(EMOTES) {
            self.emotes_page()
        } else {
            let id = self.menu_page.clone();
            self.menu_page(&id)
        };
        if let Some(p) = menu.page_mut() {
            p.set_rows(page.rows);
            p.select(selected);
        }
    }

    /// Handles this module's events; `Ok(false)` for others'.
    pub fn event(&mut self, g: &Game<'_>, menu: &mut Menu, event: &Event) -> Result<bool> {
        match *event {
            Event::Toggled { page: EMOTES, row: 0, on } => {
                say(g, &set_script_active(EMOTES_SCRIPT, on));
                self.redraw(menu, EMOTES);
            }
            Event::Selected { page: EMOTES, row } => {
                if let Some(id) = row.checked_sub(1).and_then(|i| self.emote_menus.get(i)).cloned() {
                    menu.push(self.menu_page(&id));
                }
            }
            Event::Selected { page: PAGE, row } => match row {
                0 => menu.push(self.luau_page()),
                1 => menu.push(self.menus_page()),
                2 => menu.push(self.plugins_page()),
                3 => {
                    let n = reloadable_plugins();
                    if n > 0 && reload_plugins() {
                        crate::say(g, &format!("Reloading {n} plug-in{}: see VITrainer.log", if n == 1 { "" } else { "s" }));
                    } else {
                        crate::say(g, "No plug-ins can be reloaded now");
                    }
                }
                _ => {}
            },
            Event::Selected { page: LUAU, row } | Event::Toggled { page: LUAU, row, .. } => {
                let Some(k) = self.luau.get(row).cloned() else { return Ok(true) };
                let outcome = match k {
                    LuauRow::Refresh => {
                        let s = Scripts::scan();
                        Ok(format!("{} scripts: {} on, {} off", s.scripts.len(), s.active_count(), s.scripts.len() - s.active_count()))
                    }
                    LuauRow::ReloadAll => reload_all(),
                    LuauRow::Starter => create_starter(),
                    LuauRow::Examples => {
                        menu.push(self.examples_page());
                        return Ok(true);
                    }
                    LuauRow::Toggle(file) => {
                        let on = matches!(event, Event::Toggled { on: true, .. });
                        set_script_active(&file, on)
                    }
                    LuauRow::Reload(file) => reload_script(&file),
                    LuauRow::Missing => return Ok(true),
                };
                say(g, &outcome);
                self.redraw(menu, LUAU);
            }
            Event::Selected { page: EXAMPLES, row } => {
                if let Some(file) = self.examples.get(row).cloned() {
                    let outcome = install_example(&file);
                    say(g, &outcome);
                    let page = self.examples_page();
                    if let Some(p) = menu.page_mut() {
                        let sel = p.selected();
                        p.set_rows(page.rows);
                        p.select(sel);
                    }
                    if let Some(p) = menu.open_page_mut(LUAU) {
                        let sel = p.selected();
                        let fresh = self.luau_page();
                        p.set_rows(fresh.rows);
                        p.select(sel);
                    }
                }
            }
            Event::Selected { page: MENUS, row } | Event::Toggled { page: MENUS, row, .. } => match self.menus.get(row).cloned() {
                Some(MenuRowRef::Refresh) => {
                    let changed = sync_luau_menus(true);
                    crate::say(g, if changed { "Script menus read again" } else { "No script menus (custom_menu.json) found" });
                    self.redraw(menu, MENUS);
                }
                Some(MenuRowRef::Submenu(id)) => menu.push(self.menu_page(&id)),
                Some(MenuRowRef::Item(h)) => self.run_item(g, menu, h, event),
                None => {}
            },
            Event::Selected { page: MENU_PAGE, row } | Event::Toggled { page: MENU_PAGE, row, .. } => {
                if let Some(&h) = self.menu_items.get(row).filter(|&&h| h != 0) {
                    self.run_item(g, menu, h, event);
                }
            }
            Event::Selected { page: PLUGINS, row } | Event::Toggled { page: PLUGINS, row, .. } => {
                if let Some(file) = self.plugins.get(row).cloned().filter(|f| !f.is_empty()) {
                    if let Event::Toggled { on, .. } = *event {
                        let outcome = set_plugin_active(&file, on);
                        say(g, &outcome);
                        self.redraw(menu, PLUGINS);
                    } else if file.eq_ignore_ascii_case(SELF_PLUGIN) {
                        crate::say(g, "VITrainer's menu stays on");
                    }
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn run_item(&mut self, g: &Game<'_>, menu: &mut Menu, handle: u64, event: &Event) {
        let on = match *event {
            Event::Toggled { on, .. } => Some(on),
            _ => None,
        };
        if let Err(why) = invoke(handle, on) {
            crate::say(g, &why);
        }
        let shown = menu.page().map(|p| p.id);
        if let Some(id) = shown {
            self.redraw(menu, id);
        }
    }

    /// Rebuilds the shown page `id`, keeping the highlighted row.
    fn redraw(&mut self, menu: &mut Menu, id: u32) {
        let page = match id {
            EMOTES => self.emotes_page(),
            LUAU => self.luau_page(),
            MENUS => self.menus_page(),
            MENU_PAGE => {
                let p = self.menu_page.clone();
                self.menu_page(&p)
            }
            PLUGINS => self.plugins_page(),
            _ => return,
        };
        if let Some(p) = menu.open_page_mut(id) {
            let sel = p.selected();
            p.set_rows(page.rows);
            p.select(sel);
            p.title = page.title;
        }
    }

    pub fn open(&mut self, menu: &mut Menu) {
        sync_luau_menus(false);
        menu.push(self.page());
    }
}

fn item_row(it: &Item) -> Row {
    match it.kind {
        Kind::Toggle => Row::toggle(it.label.as_str(), it.on),
        Kind::Action => Row::action(it.label.as_str()),
    }
    .description(if it.description.is_empty() { "Added by a plug-in or script." } else { it.description.as_str() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names_are_checked_like_the_old_menu() {
        assert!(is_valid_file_name("storm_director.luau", ".luau"));
        assert!(is_valid_file_name("A.B.LUAU", ".luau"));
        for bad in ["", ".luau", ".hidden.luau", "../x.luau", "a\\b.luau", "con.luau", "COM1.luau", "lpt9.x.luau", "x.lua", "a?.luau", "x.luau.", " x.luau"] {
            assert!(!is_valid_file_name(bad, ".luau"), "{bad}");
        }
        assert!(is_valid_file_name("com.luau", ".luau"), "COM alone is not a device");
        assert!(is_valid_file_name("vitrainer-mnk.asi", ".asi"));
    }

    #[test]
    fn display_names_and_sizes_read_well() {
        assert_eq!(display_name("storm_director.luau"), "Storm Director");
        assert_eq!(display_name("ped-companions_v2.luau"), "Ped Companions V2");
        assert_eq!(size_text(900), "900 B");
        assert_eq!(size_text(2048), "2.0 KB");
        assert_eq!(size_text(1536), "1.5 KB");
    }

    #[test]
    fn active_scripts_win_over_disabled_copies() {
        let s = Scripts::from_listings(
            Some(String::from("x\\")),
            alloc::vec![(String::from("b.luau"), 10)],
            alloc::vec![(String::from("B.luau"), 11), (String::from("a.luau"), 12)],
            alloc::vec![(String::from("a.luau"), 12), (String::from("c.luau"), 5), (String::from("b.luau"), 10)],
        );
        assert_eq!(s.scripts.iter().map(|s| (s.file.as_str(), s.active)).collect::<Vec<_>>(), [("a.luau", false), ("b.luau", true)]);
        assert_eq!(s.active_count(), 1);
        assert_eq!(s.examples, [
            (String::from("a.luau"), 12, true, false),
            (String::from("c.luau"), 5, false, false),
            (String::from("b.luau"), 10, true, true),
        ]);
    }

    #[test]
    fn json_parses_the_bridge_files() {
        let text = r#"{"menus":[{"id":"my mod!","title":"My Mod\n","description":"x","items":[{"id":"t","label":"Turbo","type":"toggle","value":true},{"label":"Ping é😀"}]}],"n":-1.5e2,"z":null}"#;
        let j = parse_json(text.as_bytes()).unwrap();
        assert_eq!(j.get("n"), Some(&Json::Num(-150.0)));
        assert_eq!(j.get("z"), Some(&Json::Null));
        let items = j.get("menus").unwrap().arr()[0].get("items").unwrap().arr();
        assert_eq!(items[1].get("label").and_then(Json::str), Some("Ping é😀"));
        for bad in [&b"{"[..], b"{\"a\":}", b"[1,]", b"{\"a\":1} x", b"\"\x01\"", b"tru"] {
            assert!(parse_json(bad).is_none(), "{:?}", core::str::from_utf8(bad));
        }
        let deep: Vec<u8> = core::iter::repeat(b'[').take(40).chain(core::iter::repeat(b']').take(40)).collect();
        assert!(parse_json(&deep).is_none(), "nesting is limited");
        assert_eq!(parse_json(b"\xEF\xBB\xBF{}"), Some(Json::Obj(Vec::new())));
    }

    #[test]
    fn the_registry_keeps_plugin_and_script_menus() {
        let mut r = Registry::new();
        extern "C" fn act(_: *mut c_void) {}
        let sub = r.register_submenu("vitrainer-mnk", "PC Mouse & Keyboard", "", Source::Plugin).unwrap();
        assert_eq!(r.submenus[0].description, "Added by a plug-in.");
        assert_eq!(r.register_item("nope", "X", "", Kind::Action, false, Source::Plugin, "", act as usize, 0), Err(ERR_NOT_FOUND));
        assert_eq!(r.register_item("vitrainer-mnk", "X", "", Kind::Action, false, Source::Plugin, "", 0, 0), Err(ERR_INVALID_ARG), "a plug-in item needs a callback");
        let t = r.register_item("vitrainer-mnk", "Mouse Look", "d", Kind::Toggle, true, Source::Plugin, "", act as usize, 7).unwrap();
        assert_eq!(r.set_toggle(t, false), OK);
        assert!(!r.items[0].on);
        // A script's menus come and go with its file; the plug-in's stay.
        let json = parse_json(br#"{"menus":[{"id":"cars","title":"Cars","items":[{"id":"fast","label":"Fast","type":"toggle","value":false},{"label":"Spawn"}]},{"id":"vitrainer-mnk","title":"Clash"}]}"#).unwrap();
        assert!(r.load_luau_menus(&json));
        assert_eq!(r.submenus.len(), 2, "a script can't take a plug-in's menu id");
        let fast = r.items.iter().find(|i| i.command == "fast").unwrap().handle;
        assert_eq!(r.set_toggle(fast, true), OK);
        assert!(r.load_luau_menus(&json));
        assert!(r.items.iter().find(|i| i.command == "fast").unwrap().on, "a toggle keeps its state over a reload");
        assert_eq!(r.items.iter().find(|i| i.label == "Spawn").unwrap().command, "Spawn");
        r.clear_luau_menus();
        assert_eq!(r.submenus.len(), 1);
        assert_eq!(r.items.len(), 1);
        assert_eq!(r.unregister_submenu(sub), OK);
        assert!(r.items.is_empty(), "its items go with it");
        assert_eq!(r.unregister_item(t), ERR_NOT_FOUND);
    }

    #[test]
    fn script_commands_match_the_luau_bridge() {
        let mut r = Registry::new();
        let json = parse_json(br#"{"menus":[{"id":"cars","title":"Cars","items":[{"id":"fast","label":"Fast \"x\"","type":"toggle"}]}]}"#).unwrap();
        r.load_luau_menus(&json);
        let it = r.items[0].clone();
        let a = r.command_json(&it, Some(true));
        let b = r.command_json(&it, None);
        let pa = parse_json(a.as_bytes()).unwrap();
        let pb = parse_json(b.as_bytes()).unwrap();
        assert_eq!(pa.get("menu_id").and_then(Json::str), Some("cars"));
        assert_eq!(pa.get("item_id").and_then(Json::str), Some("fast"));
        assert_eq!(pa.get("type").and_then(Json::str), Some("toggle"));
        assert_eq!(pa.get("value"), Some(&Json::Bool(true)));
        assert_eq!(pb.get("type").and_then(Json::str), Some("action"));
        assert_eq!(pa.get("seq"), Some(&Json::Num(1.0)));
        assert_eq!(pb.get("seq"), Some(&Json::Num(2.0)));
        assert_eq!(pa.get("session"), pb.get("session"));
    }

    #[test]
    fn the_c_table_has_the_old_menus_layout() {
        assert_eq!(core::mem::size_of::<ExtV1>(), 8 + 7 * 8);
        assert_eq!(EXT_V1.size as usize, core::mem::size_of::<ExtV1>());
        assert_eq!((EXT_V1.abi_major, EXT_V1.abi_minor), (1, 1));
        // Through the table, as a plug-in calls it.
        extern "C" fn toggled(user: *mut c_void, on: i32) {
            unsafe { *(user as *mut i32) = on + 10 };
        }
        let mut out = 0u64;
        let id = b"ext_test\0";
        let r = unsafe { (EXT_V1.register_submenu)(id.as_ptr(), b"Ext Test\0".as_ptr(), core::ptr::null(), &mut out) };
        assert_eq!(r, OK);
        let mut user = 0i32;
        let mut h = 0u64;
        let r = unsafe { (EXT_V1.register_toggle)(id.as_ptr(), b"On\0".as_ptr(), core::ptr::null(), 0, toggled as usize, &mut user as *mut i32 as *mut c_void, &mut h) };
        assert_eq!(r, OK);
        assert!(invoke(h, Some(true)).is_ok());
        assert_eq!(user, 11);
        assert!(REGISTRY.lock().items.iter().find(|i| i.handle == h).unwrap().on);
        assert_eq!((EXT_V1.unregister_submenu)(out), OK);
        assert!(invoke(h, Some(false)).is_err(), "gone with its menu");
    }
}
