//! In-memory switch and multi-value choice registry for all embedded BBC mods.
//!
//! Does NOT read or write `mods.ini` — persistence is owned by VITrainer's
//! `store.txt` and synchronized via `vitrainer-bbc.asi`'s C-ABI exports so
//! standalone VITrainer never collides with BBC Mod Manager files.

use std::ffi::c_void;
use std::sync::Mutex;

#[derive(Clone, Copy)]
pub struct Switch {
    pub group: &'static str,
    pub key: &'static str,
    pub label: &'static str,
    pub help: &'static str,
    pub get: fn() -> bool,
    pub set: fn(bool),
}

#[derive(Clone, Copy)]
pub enum SwitchKind {
    Rust { get: fn() -> bool, set: fn(bool) },
    C { get: extern "C" fn() -> bool, set: extern "C" fn(bool) },
}

#[derive(Clone, Copy)]
pub struct SwitchEntry {
    pub group: &'static str,
    pub key: &'static str,
    pub label: &'static str,
    pub help: &'static str,
    pub kind: SwitchKind,
}

impl SwitchEntry {
    pub fn get(self) -> bool {
        match self.kind {
            SwitchKind::Rust { get, .. } => get(),
            SwitchKind::C { get, .. } => get(),
        }
    }

    pub fn set(self, v: bool) {
        match self.kind {
            SwitchKind::Rust { set, .. } => set(v),
            SwitchKind::C { set, .. } => set(v),
        }
    }
}

pub type CValuesPush = extern "C" fn(ctx: *mut c_void, ptr: *const u8, len: usize);
pub type CValuesFn = extern "C" fn(ctx: *mut c_void, push: CValuesPush);

#[derive(Clone, Copy)]
pub struct Choice {
    pub group: &'static str,
    pub key: &'static str,
    pub label: &'static str,
    pub help: &'static str,
    pub values: fn() -> Vec<String>,
    pub get: fn() -> usize,
    pub set: fn(usize),
}

#[derive(Clone, Copy)]
pub enum ChoiceKind {
    Rust {
        values: fn() -> Vec<String>,
        get: fn() -> usize,
        set: fn(usize),
    },
    C {
        values: CValuesFn,
        get: extern "C" fn() -> usize,
        set: extern "C" fn(usize),
    },
}

#[derive(Clone, Copy)]
pub struct ChoiceEntry {
    pub group: &'static str,
    pub key: &'static str,
    pub label: &'static str,
    pub help: &'static str,
    pub kind: ChoiceKind,
}

impl ChoiceEntry {
    pub fn values(self) -> Vec<String> {
        match self.kind {
            ChoiceKind::Rust { values, .. } => values(),
            ChoiceKind::C { values, .. } => {
                extern "C" fn push_str(ctx: *mut c_void, ptr: *const u8, len: usize) {
                    if ctx.is_null() || ptr.is_null() {
                        return;
                    }
                    let out = unsafe { &mut *(ctx as *mut Vec<String>) };
                    let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
                    if let Ok(s) = std::str::from_utf8(bytes) {
                        out.push(s.to_owned());
                    }
                }
                let mut out = Vec::new();
                values((&mut out as *mut Vec<String>).cast(), push_str);
                out
            }
        }
    }

    pub fn get(self) -> usize {
        match self.kind {
            ChoiceKind::Rust { get, .. } => get(),
            ChoiceKind::C { get, .. } => get(),
        }
    }

    pub fn set(self, idx: usize) {
        match self.kind {
            ChoiceKind::Rust { set, .. } => set(idx),
            ChoiceKind::C { set, .. } => set(idx),
        }
    }
}

static SWITCHES: Mutex<Vec<SwitchEntry>> = Mutex::new(Vec::new());
static CHOICES: Mutex<Vec<ChoiceEntry>> = Mutex::new(Vec::new());
/// Every key in the order it was registered, and whether it's a choice (the mods register their
/// rows in the order they show them, switches and choices mixed).
static ORDER: Mutex<Vec<(&'static str, bool)>> = Mutex::new(Vec::new());

fn note_order(key: &'static str, choice: bool) {
    let mut o = ORDER.lock().unwrap_or_else(|e| e.into_inner());
    if !o.iter().any(|&(k, c)| k == key && c == choice) {
        o.push((key, choice));
    }
}

/// One registered row of a group: key, label, help, and whether it's a choice.
#[derive(Clone, Copy)]
pub struct Entry {
    pub key: &'static str,
    pub label: &'static str,
    pub help: &'static str,
    pub choice: bool,
}

/// A group's rows, in the order the mod registered them.
pub fn entries(group: &str) -> Vec<Entry> {
    let order = ORDER.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let switches = SWITCHES.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let choices = CHOICES.lock().unwrap_or_else(|e| e.into_inner()).clone();
    order
        .into_iter()
        .filter_map(|(key, choice)| {
            if choice {
                choices.iter().find(|e| e.key == key && e.group == group)
                    .map(|e| Entry { key: e.key, label: e.label, help: e.help, choice: true })
            } else {
                switches.iter().find(|e| e.key == key && e.group == group)
                    .map(|e| Entry { key: e.key, label: e.label, help: e.help, choice: false })
            }
        })
        .collect()
}

pub fn register(sw: Switch) {
    let mut g = SWITCHES.lock().unwrap_or_else(|e| e.into_inner());
    g.retain(|e| e.key != sw.key);
    g.push(SwitchEntry {
        group: sw.group,
        key: sw.key,
        label: sw.label,
        help: sw.help,
        kind: SwitchKind::Rust { get: sw.get, set: sw.set },
    });
    drop(g);
    note_order(sw.key, false);
}

pub fn register_c_switch(
    group: &'static str,
    key: &'static str,
    label: &'static str,
    help: &'static str,
    get: extern "C" fn() -> bool,
    set: extern "C" fn(bool),
) {
    let mut g = SWITCHES.lock().unwrap_or_else(|e| e.into_inner());
    g.retain(|e| e.key != key);
    g.push(SwitchEntry {
        group,
        key,
        label,
        help,
        kind: SwitchKind::C { get, set },
    });
    drop(g);
    note_order(key, false);
}

pub fn register_choice(choice: Choice) {
    let mut g = CHOICES.lock().unwrap_or_else(|e| e.into_inner());
    g.retain(|e| e.key != choice.key);
    g.push(ChoiceEntry {
        group: choice.group,
        key: choice.key,
        label: choice.label,
        help: choice.help,
        kind: ChoiceKind::Rust {
            values: choice.values,
            get: choice.get,
            set: choice.set,
        },
    });
    drop(g);
    note_order(choice.key, true);
}

pub fn register_c_choice(
    group: &'static str,
    key: &'static str,
    label: &'static str,
    help: &'static str,
    values: CValuesFn,
    get: extern "C" fn() -> usize,
    set: extern "C" fn(usize),
) {
    let mut g = CHOICES.lock().unwrap_or_else(|e| e.into_inner());
    g.retain(|e| e.key != key);
    g.push(ChoiceEntry {
        group,
        key,
        label,
        help,
        kind: ChoiceKind::C { values, get, set },
    });
    drop(g);
    note_order(key, true);
}

pub fn find_switch(key: &str) -> Option<SwitchEntry> {
    SWITCHES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .copied()
        .find(|e| e.key == key)
}

pub fn find_choice(key: &str) -> Option<ChoiceEntry> {
    CHOICES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .copied()
        .find(|e| e.key == key)
}

/// Settings live in VITrainer's own store, not a `mods.ini`.
pub fn resolved_ini_path() -> Option<std::path::PathBuf> {
    None
}
