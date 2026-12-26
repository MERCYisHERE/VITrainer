//! In-memory switch, choice, and numeric slider registry for all embedded BBC mods.
//!
//! Does NOT read or write `mods.ini` — persistence is owned by VITrainer's
//! `store.txt` and synchronized via `vitrainer-bbc.asi`'s C-ABI exports so
//! standalone VITrainer never collides with BBC Mod Manager files.
//!
//! Sliders registered via `register_slider` / `register_c_slider` are seamlessly
//! exposed as `Choice` entries (`"0%"`, `"5%"`, ..., `"200%"`) so VITrainer's
//! existing `BBC Mods` menu renders and persists them without changing the C-ABI.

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

#[derive(Clone, Copy)]
pub struct Slider {
    pub group: &'static str,
    pub key: &'static str,
    pub label: &'static str,
    pub help: &'static str,
    pub min: i32,
    pub max: i32,
    pub step: i32,
    pub suffix: &'static str,
    pub legacy_on: Option<i32>,
    pub get: fn() -> i32,
    pub set: fn(i32),
}

#[derive(Clone, Copy)]
pub enum SliderKind {
    Rust { get: fn() -> i32, set: fn(i32) },
    C { get: extern "C" fn() -> i32, set: extern "C" fn(i32) },
}

#[derive(Clone, Copy)]
pub struct SliderEntry {
    pub group: &'static str,
    pub key: &'static str,
    pub label: &'static str,
    pub help: &'static str,
    pub min: i32,
    pub max: i32,
    pub step: i32,
    pub suffix: &'static str,
    pub legacy_on: Option<i32>,
    pub kind: SliderKind,
}

impl SliderEntry {
    fn step_i64(self) -> i64 {
        i64::from(self.step.max(1))
    }

    pub fn max_steps(self) -> usize {
        let span = i64::from(self.max.max(self.min)) - i64::from(self.min);
        (span / self.step_i64()).min(i64::from(i32::MAX)) as usize
    }

    pub fn value_at(self, index: usize) -> i32 {
        (i64::from(self.min) + index.min(self.max_steps()) as i64 * self.step_i64()) as i32
    }

    pub fn index_of(self, value: i32) -> usize {
        let offset = i64::from(value.max(self.min)) - i64::from(self.min);
        let nearest = (offset + self.step_i64() / 2) / self.step_i64();
        (nearest as usize).min(self.max_steps())
    }

    pub fn get(self) -> i32 {
        match self.kind {
            SliderKind::Rust { get, .. } => get(),
            SliderKind::C { get, .. } => get(),
        }
    }

    pub fn set(self, value: i32) {
        let clamped = value.clamp(self.min, self.max);
        match self.kind {
            SliderKind::Rust { set, .. } => set(clamped),
            SliderKind::C { set, .. } => set(clamped),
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
    Slider(SliderEntry),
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
            ChoiceKind::Slider(s) => {
                let steps = s.max_steps();
                let mut out = Vec::with_capacity(steps + 1);
                for idx in 0..=steps {
                    out.push(format!("{}{}", s.value_at(idx), s.suffix));
                }
                out
            }
        }
    }

    pub fn get(self) -> usize {
        match self.kind {
            ChoiceKind::Rust { get, .. } => get(),
            ChoiceKind::C { get, .. } => get(),
            ChoiceKind::Slider(s) => s.index_of(s.get()),
        }
    }

    pub fn set(self, idx: usize) {
        match self.kind {
            ChoiceKind::Rust { set, .. } => set(idx),
            ChoiceKind::C { set, .. } => set(idx),
            ChoiceKind::Slider(s) => s.set(s.value_at(idx)),
        }
    }
}

static SWITCHES: Mutex<Vec<SwitchEntry>> = Mutex::new(Vec::new());
static CHOICES: Mutex<Vec<ChoiceEntry>> = Mutex::new(Vec::new());
/// Every key in the order it was registered, and whether it's a choice/slider.
static ORDER: Mutex<Vec<(&'static str, bool)>> = Mutex::new(Vec::new());

fn note_order(key: &'static str, choice: bool) {
    let mut o = ORDER.lock().unwrap_or_else(|e| e.into_inner());
    if !o.iter().any(|&(k, c)| k == key && c == choice) {
        o.push((key, choice));
    }
}

/// One registered row of a group: key, label, help, and whether it's a choice/slider.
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

fn register_slider_entry(entry: SliderEntry) {
    let mut g = CHOICES.lock().unwrap_or_else(|e| e.into_inner());
    g.retain(|e| e.key != entry.key);
    g.push(ChoiceEntry {
        group: entry.group,
        key: entry.key,
        label: entry.label,
        help: entry.help,
        kind: ChoiceKind::Slider(entry),
    });
    drop(g);
    note_order(entry.key, true);
}

pub fn register_slider(slider: Slider) {
    register_slider_entry(SliderEntry {
        group: slider.group,
        key: slider.key,
        label: slider.label,
        help: slider.help,
        min: slider.min,
        max: slider.max,
        step: slider.step,
        suffix: slider.suffix,
        legacy_on: slider.legacy_on,
        kind: SliderKind::Rust { get: slider.get, set: slider.set },
    });
}

#[allow(clippy::too_many_arguments)]
pub fn register_c_slider(
    group: &'static str,
    key: &'static str,
    label: &'static str,
    help: &'static str,
    min: i32,
    max: i32,
    step: i32,
    suffix: &'static str,
    legacy_on: Option<i32>,
    get: extern "C" fn() -> i32,
    set: extern "C" fn(i32),
) {
    register_slider_entry(SliderEntry {
        group,
        key,
        label,
        help,
        min,
        max,
        step,
        suffix,
        legacy_on,
        kind: SliderKind::C { get, set },
    });
}

pub fn set_slider_index(key: &str, index: usize) -> bool {
    if let Some(c) = find_choice(key) {
        c.set(index);
        true
    } else {
        false
    }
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
