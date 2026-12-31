//! Dedicated setting pages for the integrated native mods. The actual ini files are
//! authoritative so standalone installs and companion plugin reloads share settings.
use alloc::{format, string::String, vec::Vec};
use zrox::{Game, Result, host as fs};
use zrox::menu::{Event, Menu, Page, Row};

pub const FIRST_PERSON: u32 = 921;
pub const TRANSMISSION: u32 = 922;
pub const TIRE_SMOKE: u32 = 923;
const FP_GATE: &str = "VITrainer-NativeFirstPerson.ini";
const FP_INI: &str = "NativeFirstPerson.ini";
const MT_INI: &str = "ManualTransmission.ini";
/// The volumetric tire smoke plugin. It rereads its ini while the game runs, so every setting here,
/// the on/off switch included, applies within about a second and never reloads the plugin.
const SMOKE_INI: &str = "fumee_drift.ini";
const SMOKE_ASI: &str = "fumee_drift.asi";
const SMOKE_DEFAULTS: &str = include_str!("fumee_drift.ini");

#[derive(Clone, Copy)]
enum Kind {
    Toggle,
    Choice(&'static [&'static str]),
    Number { min: i32, max: i32, step: i32, divisor: i32, suffix: &'static str },
    /// A share stored as a fraction (0.75) and shown as a percentage (75%).
    Percent { min: i32, max: i32, step: i32 },
}
#[derive(Clone, Copy)]
struct Setting {
    file: &'static str,
    key: &'static str,
    label: &'static str,
    default: &'static str,
    kind: Kind,
    live: bool,
}

const KEYS: &[&str] = &[
    "A","B","C","D","E","F","G","H","I","J","K","L","M","N","O","P","Q","R","S","T","U","V","W","X","Y","Z",
    "0","1","2","3","4","5","6","7","8","9",
    "F1","F2","F3","F4","F5","F6","F7","F8","F9","F10","F11","F12","F13","F14","F15","F16","F17","F18","F19","F20","F21","F22","F23","F24",
    "-", "=", "[", "]", "\\", "'", ",", ".", "/", "\x60",
];
const OPTIONAL_KEYS: &[&str] = &[
    "off","A","B","C","D","E","F","G","H","I","J","K","L","M","N","O","P","Q","R","S","T","U","V","W","X","Y","Z",
    "0","1","2","3","4","5","6","7","8","9",
    "F1","F2","F3","F4","F5","F6","F7","F8","F9","F10","F11","F12","F13","F14","F15","F16","F17","F18","F19","F20","F21","F22","F23","F24",
    "-", "=", "[", "]", "\\", "'", ",", ".", "/", "\x60",
];
const BUTTONS: &[&str] = &["A","B","X","Y","LB","RB","LS","RS","UP","DOWN","LEFT","RIGHT","VIEW","MENU"];
const OPTIONAL_BUTTONS: &[&str] = &["off","A","B","X","Y","LB","RB","LS","RS","UP","DOWN","LEFT","RIGHT","VIEW","MENU"];

const fn toggle(file: &'static str, key: &'static str, label: &'static str, default: &'static str) -> Setting {
    Setting { file, key, label, default, kind: Kind::Toggle, live: false }
}
const fn choice(file: &'static str, key: &'static str, label: &'static str, default: &'static str, values: &'static [&'static str], live: bool) -> Setting {
    Setting { file, key, label, default, kind: Kind::Choice(values), live }
}
const fn number(file: &'static str, key: &'static str, label: &'static str, default: &'static str,
    min: i32, max: i32, step: i32, divisor: i32, suffix: &'static str, live: bool) -> Setting {
    Setting { file, key, label, default, kind: Kind::Number { min, max, step, divisor, suffix }, live }
}
const fn percent(key: &'static str, label: &'static str, default: &'static str, min: i32, max: i32, step: i32) -> Setting {
    Setting { file: SMOKE_INI, key, label, default, kind: Kind::Percent { min, max, step }, live: true }
}
const fn smoke_number(key: &'static str, label: &'static str, default: &'static str,
    min: i32, max: i32, step: i32, divisor: i32, suffix: &'static str) -> Setting {
    number(SMOKE_INI, key, label, default, min, max, step, divisor, suffix, true)
}
const fn smoke_toggle(key: &'static str, label: &'static str) -> Setting {
    Setting { file: SMOKE_INI, key, label, default: "1", kind: Kind::Toggle, live: true }
}
/// The limits are the ones the plugin itself clamps to.
const SMOKE_SETTINGS: &[Setting] = &[
    smoke_toggle("Actif", "Volumetric Tire Smoke"),
    smoke_toggle("DynamicSmoke", "Smoke Follows RPM & Wheel Speed"),
    percent("SmokeAtLowRPM", "Smoke At Low RPM", "0.03", 0, 100, 1),
    percent("SmokeAtLimiter", "Smoke On The Rev Limiter", "2.2", 50, 300, 10),
    smoke_number("EmissionRate", "Smoke Amount", "2.8", 1, 40, 1, 10, ""),
    smoke_number("SmokeOpacity", "Smoke Thickness", "2.1", 1, 40, 1, 10, ""),
    percent("SmokeBrightness", "Smoke Brightness", "1.15", 10, 400, 5),
    smoke_number("LowerHalfLife", "Ground Smoke Fade Time", "14", 5, 200, 5, 10, " s"),
    smoke_number("UpperHalfLife", "Rising Smoke Fade Time", "13", 5, 200, 5, 10, " s"),
    smoke_number("Chauffe", "Tire Warm-Up Time", "2.2", 2, 50, 1, 10, " s"),
    smoke_number("TireCooldown", "Tire Cooldown Time", "8", 1, 60, 1, 1, " s"),
    smoke_toggle("HardSurfacesOnly", "Only On Hard Surfaces"),
    smoke_toggle("EnleverFumeeOrigine", "Hide The Game's Own Tire Smoke"),
    percent("Resolution", "Smoke Resolution", "0.75", 33, 100, 1),
    smoke_number("FineRaySteps", "Smoke Detail", "144", 32, 192, 8, 1, ""),
    smoke_number("RenderDistance", "Smoke Draw Distance", "400", 25, 400, 25, 1, " m"),
];
/// The row after the settings.
const SMOKE_RESET: usize = SMOKE_SETTINGS.len();

const FP_SETTINGS: &[Setting] = &[
    toggle(FP_GATE, "live_enabled", "Native First Person", "1"),
    number(FP_INI, "fov_on_foot", "FOV (On Foot)", "90", 70,120,1,1,"°",false),
    number(FP_INI, "fov_in_vehicle", "FOV (Vehicle)", "90", 70,120,1,1,"°",false),
    toggle(FP_INI, "check_updates", "Startup Update Alerts", "false"),
    toggle(FP_INI, "pause_menu", "Native Pause Menu Settings", "false"),
];
const MT_SETTINGS: &[Setting] = &[
    toggle(MT_INI, "enabled", "Manual Transmission", "false"),
    toggle(MT_INI, "start_manual", "Start In Manual", "false"),
    choice(MT_INI, "input", "Input Method", "gamepad", &["keyboard","gamepad"],false),
    choice(MT_INI, "key_up", "Keyboard Shift Up", "[",KEYS,false),
    choice(MT_INI, "key_down", "Keyboard Shift Down", "]",KEYS,false),
    choice(MT_INI, "key_clutch", "Keyboard Clutch", "-",OPTIONAL_KEYS,false),
    choice(MT_INI, "key_toggle", "Keyboard Manual / Automatic", "=",OPTIONAL_KEYS,false),
    choice(MT_INI, "key_gauge", "Keyboard Gauge", "0",OPTIONAL_KEYS,false),
    choice(MT_INI, "shift_up", "Controller Shift Up", "B",BUTTONS,false),
    choice(MT_INI, "shift_down", "Controller Shift Down", "X",BUTTONS,false),
    choice(MT_INI, "clutch", "Controller Clutch", "LB",OPTIONAL_BUTTONS,false),
    choice(MT_INI, "hands_off", "Hands-Off Modifier", "DOWN",OPTIONAL_BUTTONS,false),
    choice(MT_INI, "gauge_toggle", "Controller Gauge", "B",OPTIONAL_BUTTONS,false),
    number(MT_INI, "over_rev_limit", "Downshift Over-Rev Limit", "1.15",100,200,5,100,"×",false),
    toggle(MT_INI, "clutch_kick", "Clutch Kick", "true"),
    number(MT_INI, "clutch_kick_strength", "Clutch Kick Strength", "100",25,300,25,1,"%",false),
    toggle(MT_INI, "hud", "RPM & Gear Gauge", "true"),
    number(MT_INI, "hud_size", "Gauge Size", "150",75,400,5,1," px",true),
    number(MT_INI, "hud_x", "Gauge Horizontal Position", "18.5",0,1000,5,10,"%",true),
    number(MT_INI, "hud_y", "Gauge Vertical Position", "96.5",0,1000,5,10,"%",true),
    number(MT_INI, "prompt_x", "Gauge Prompt Horizontal Position", "98",0,1000,5,10,"%",true),
    number(MT_INI, "prompt_y", "Gauge Prompt Vertical Position", "86.4",0,1000,5,10,"%",true),
    choice(MT_INI, "speed_unit", "Speed Unit", "kmh",&["kmh","mph"],true),
    toggle(MT_INI, "log", "Gearbox Diagnostics", "false"),
];

/// Mods that are part of the trainer but chosen in Setup like the others: their number there, from 0.
pub const LEGAL_OPEN_CARRY: u32 = 14;
pub const RADIO_VOLUME: u32 = 15;

/// Whether a selection file has a mod from 14 on. One saved before they could be chosen had them all.
fn chosen_in(text: &str, number: u32) -> bool {
    let value = |key: &str| get(text, key).and_then(|v| v.parse::<u32>().ok());
    if value("known").unwrap_or(14) <= number { return true; }
    // `mask` holds the first 13 mods, `mask2` the rest.
    value("mask2").unwrap_or(0) >> (number - 13) & 1 == 1
}

/// Whether a built-in mod was chosen in Setup (asked once: Setup only runs with the game closed).
pub fn chosen(number: u32) -> bool {
    use core::sync::atomic::{AtomicU32, Ordering::Relaxed};
    static ASKED: AtomicU32 = AtomicU32::new(0);
    static CHOSEN: AtomicU32 = AtomicU32::new(0);
    let bit = 1 << number;
    if ASKED.load(Relaxed) & bit == 0 {
        if read("VITrainer-OptionalMods.ini").is_none_or(|text| chosen_in(&text, number)) { CHOSEN.fetch_or(bit, Relaxed); }
        ASKED.fetch_or(bit, Relaxed);
    }
    CHOSEN.load(Relaxed) & bit != 0
}

fn path(file: &str) -> Option<String> {
    Some(format!("{}plugins\\{file}", zrox::core_plugin::core_dir()?))
}
fn read(file: &str) -> Option<String> {
    let bytes = fs::read_host_file(&path(file)?, 64 * 1024)?;
    String::from_utf8(bytes).ok()
}
fn get<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines().find_map(|line| {
        let (k,v) = line.split_once('=')?;
        // "Actif = 1 ; comment": the smoke plugin's ini explains its values on the same line.
        k.trim().eq_ignore_ascii_case(key).then_some(v.split(';').next().unwrap_or(v).trim())
    })
}
fn read_value(spec: &Setting) -> String {
    let raw = read(spec.file);
    String::from(raw.as_deref().and_then(|s| get(s,spec.key)).unwrap_or(spec.default))
}
fn save(spec: &Setting, value: &str) -> bool {
    let Some(file) = path(spec.file) else { return false };
    let Some(old) = read(spec.file) else { return false };
    let mut out = String::new();
    let mut found = false;
    for line in old.lines() {
        if line.split_once('=').is_some_and(|(k,_)| k.trim().eq_ignore_ascii_case(spec.key)) {
            if !found {
                out.push_str(&format!("{} = {}",spec.key,value));
                if let Some((_,note)) = line.split_once(';') { out.push_str(&format!(" ; {}",note.trim())); }
                out.push_str("\r\n");
                found = true;
            }
        } else { out.push_str(line); out.push_str("\r\n"); }
    }
    if !found { out.push_str(&format!("{} = {}\r\n",spec.key,value)); }
    fs::write_host_file_atomic(&file,out.as_bytes())
}
fn on(s: &str) -> bool { s == "1" || s.eq_ignore_ascii_case("true") || s.eq_ignore_ascii_case("on") }

fn num_value(value: &str, min: i32, max: i32, divisor: i32) -> i32 {
    let v = value.parse::<f32>().unwrap_or(min as f32 / divisor as f32);
    (libm::roundf(v * divisor as f32) as i32).clamp(min,max)
}
fn num_text(v: i32, divisor: i32) -> String {
    match divisor { 100 => format!("{:.2}", v as f32 / 100.0), 10 => format!("{:.1}",v as f32 / 10.0), _ => format!("{v}") }
}
fn settings(page: u32) -> &'static [Setting] {
    match page { FIRST_PERSON => FP_SETTINGS, TIRE_SMOKE => SMOKE_SETTINGS, _ => MT_SETTINGS }
}
fn title(page: u32) -> &'static str {
    match page { FIRST_PERSON => "Native First Person", TIRE_SMOKE => "Volumetric Tire Smoke", _ => "Manual Transmission" }
}
fn describe(spec: &Setting) -> &'static str {
    if spec.file == MT_INI {
        match spec.key {
            "enabled" => return "Turns the plugin on or off (it reloads). While playing, LB + RB + Right Stick click switches it off and back on instantly.",
            "clutch_kick" => return "In manual: hold the clutch with the throttle down to rev the engine, then let go sharply; the stored revs hit the rear tyres as a burst of torque that breaks them loose (starts or extends a drift). Lifting off the throttle ends it.",
            "clutch_kick_strength" => return "How hard a clutch kick hits, as a share of the burst worked out from the revs you let go at. The plugin reloads after the setting changes.",
            "start_manual" => return "Start every session in manual. The gear decides the direction: Right Trigger drives, in Reverse it drives backwards, and Left Trigger is only ever the brake.",
            "shift_up" => return "Up through the gears, from Reverse to 1st. With the clutch held it shifts the moment you press; without the clutch the shift is slower, unless the vehicle has the Level 3 transmission upgrade.",
            "shift_down" => return "Down through the gears, and below 1st into Reverse once you are nearly stopped. Standing still, one press drops any gear to 1st.",
            "clutch" => return "Hold it to shift quickly, to rev the engine at a standstill, to coast, or for a clutch kick. Letting go at low revs bogs the engine down off the line.",
            _ => {}
        }
    }
    if spec.file == SMOKE_INI {
        return match spec.key {
            "Actif" => "Turns the tire smoke on or off right away, no restart needed. Off gives you the game's own tire smoke back.",
            "DynamicSmoke" => "Low revs and slow wheels make thin wisps, the rev limiter makes the most smoke. Off: always the same amount.",
            "SmokeAtLowRPM" => "How much smoke there is when the engine barely turns the wheels, as a share of Smoke Amount.",
            "SmokeAtLimiter" => "How much smoke there is when you hit the rev limiter, as a share of Smoke Amount.",
            "EmissionRate" => "How much smoke the tires make.",
            "SmokeOpacity" => "How solid the smoke looks.",
            "SmokeBrightness" => "Raise it for whiter smoke.",
            "LowerHalfLife" => "How long smoke near the road takes to fade by half.",
            "UpperHalfLife" => "How long the smoke that has risen takes to fade by half.",
            "Chauffe" => "Seconds of full wheelspin until the tires are fully hot. They start to smoke before that.",
            "TireCooldown" => "Seconds until hot tires are cold again. Warm tires smoke again sooner.",
            "HardSurfacesOnly" => "Smoke only on asphalt, concrete, stone, metal, wood and tile. Off: everywhere.",
            "EnleverFumeeOrigine" => "Hides the game's flat tire smoke while the volumetric smoke is on.",
            "Resolution" | "FineRaySteps" => "Lower it if big clouds cost you frames.",
            _ => "How far away smoke is still drawn.",
        };
    }
    if spec.file == MT_INI && !spec.live { "The transmission plugin reloads after the setting changes." }
    else { "Applies live while the plugin is active. Left / Right changes the value." }
}
/// A controller button as both kinds of pad call it.
fn button_label(name: &str) -> &str {
    match name {
        "A" => "A / Cross", "B" => "B / Circle", "X" => "X / Square", "Y" => "Y / Triangle",
        "LB" => "LB / L1", "RB" => "RB / R1", "LS" => "LS / L3", "RS" => "RS / R3",
        "VIEW" => "VIEW / Touchpad", "MENU" => "MENU / Options",
        other => other,
    }
}
fn page(id: u32) -> Page {
    let mut rows: Vec<Row> = settings(id).iter().map(|spec| {
        let raw = read_value(spec);
        match spec.kind {
            Kind::Toggle => Row::toggle(spec.label, on(&raw)).description(describe(spec)),
            Kind::Choice(names) => Row::action(spec.label)
                .detail(if names == BUTTONS || names == OPTIONAL_BUTTONS { String::from(button_label(&raw)) } else { raw })
                .with_horizontal_adjustment(true).description(describe(spec)),
            Kind::Number { min,max,divisor,suffix,.. } => {
                let v = num_value(&raw,min,max,divisor);
                let pct = ((v-min)*100/(max-min)) as u8;
                Row::action(spec.label).detail(format!("{}{}",num_text(v,divisor),suffix))
                    .with_slider(pct).with_horizontal_adjustment(true).description(describe(spec))
            }
            Kind::Percent { min,max,.. } => {
                let v = num_value(&raw,min,max,100);
                Row::action(spec.label).detail(format!("{v}%"))
                    .with_slider(((v-min)*100/(max-min)) as u8).with_horizontal_adjustment(true).description(describe(spec))
            }
        }
    }).collect();
    if id == TIRE_SMOKE {
        rows.push(Row::action("Restore Default Settings").description("Puts every tire smoke setting back to its default."));
    }
    Page::new(id,title(id),rows)
}
pub fn open(menu: &mut Menu,id: u32) { menu.push(page(id)); }

fn legal_binding(spec: &Setting, value: &str) -> bool {
    let other = match spec.key {
        "shift_up" => "shift_down", "shift_down" => "shift_up",
        "key_up" => "key_down", "key_down" => "key_up", _ => return true,
    };
    let text = read(spec.file).unwrap_or_default();
    let other = get(&text,other).unwrap_or("");
    !other.eq_ignore_ascii_case(value) && !((value == "LS" && other == "RS") || (value == "RS" && other == "LS"))
}

pub fn event(g: &Game<'_>,menu: &mut Menu,event: &Event) -> Result<bool> {
    let (id,row,delta,toggle) = match *event {
        Event::Selected {page,row} => (page,row,1,None),
        Event::Toggled {page,row,on} => (page,row,0,Some(on)),
        Event::Adjust {page,right} => (page,menu.page().map(|p| p.selected()).unwrap_or(usize::MAX),if right {1} else {-1},None),
        _ => return Ok(false),
    };
    if !matches!(id,FIRST_PERSON|TRANSMISSION|TIRE_SMOKE) { return Ok(false); }
    if id == TIRE_SMOKE && row == SMOKE_RESET {
        if matches!(event, Event::Selected {..}) {
            let done = path(SMOKE_INI).is_some_and(|file| fs::write_host_file_atomic(&file,SMOKE_DEFAULTS.as_bytes()));
            crate::say(g, if done { "Tire smoke settings restored." } else { "Could not save the mod configuration." });
            if let Some(p)=menu.open_page_mut(id) {crate::refill(p,page(id));}
        }
        return Ok(true);
    }
    let Some(spec) = settings(id).get(row) else { return Ok(true) };
    let current = read_value(spec);
    let value = match spec.kind {
        Kind::Toggle => {
            let Some(value) = toggle else { return Ok(true) };
            String::from(if value {"true"} else {"false"})
        }
        Kind::Choice(values) => {
            let i = values.iter().position(|v| v.eq_ignore_ascii_case(&current)).unwrap_or(0);
            String::from(values[(i as i32+delta).rem_euclid(values.len() as i32) as usize])
        }
        Kind::Number {min,max,step,divisor,..} => num_text((num_value(&current,min,max,divisor)+delta*step).clamp(min,max),divisor),
        Kind::Percent {min,max,step} => num_text((num_value(&current,min,max,100)+delta*step).clamp(min,max),100),
    };
    if !legal_binding(spec,&value) { crate::say(g,"Choose distinct shift bindings. LS + RS is reserved by the game."); }
    else {
        // The loader's gate uses GetPrivateProfileInt; preserve the user's physical native ASI.
        let value = if spec.file == FP_GATE || (spec.file == SMOKE_INI && matches!(spec.kind,Kind::Toggle)) { if on(&value) {"1"} else {"0"} } else {value.as_str()};
        // A deleted ini comes back with the defaults.
        if spec.file == SMOKE_INI && read(SMOKE_INI).is_none() {
            if let Some(file) = path(SMOKE_INI) { fs::write_host_file_atomic(&file,SMOKE_DEFAULTS.as_bytes()); }
        }
        if save(spec,value) {
            if spec.key == "Actif" {
                // Someone may have switched the whole plugin off before.
                if value == "1" && smoke_plugin() == Some(false) {
                    if let Err(error) = crate::scripts_mods::set_plugin_active(SMOKE_ASI,true) { crate::say(g,&error); }
                }
                if let Some(p)=menu.open_page_mut(id) {crate::refill(p,page(id));}
                crate::say(g, if value == "1" { "Volumetric Tire Smoke: On" } else { "Volumetric Tire Smoke: Off" });
                return Ok(true);
            }
            if spec.file == FP_GATE && value == "1" {
                // An earlier install might have physically disabled the ASI.
                if crate::scripts_mods::plugins().iter().any(|p| p.file.eq_ignore_ascii_case("NativeFirstPerson.asi") && !p.active) {
                    if let Err(error) = crate::scripts_mods::set_plugin_active("NativeFirstPerson.asi",true) { crate::say(g,&error); }
                }
            }
            if spec.file == FP_GATE {
                FP_ENABLED.store(on(value), core::sync::atomic::Ordering::Release);
            }
            if spec.file == MT_INI && !spec.live {
                schedule_transmission_reload(g);
            }
            crate::say(g, "Setting saved.");
        } else { crate::say(g,"Could not save the mod configuration. Reinstall VITrainer to restore its files."); }
    }
    if let Some(p)=menu.open_page_mut(id) {crate::refill(p,page(id));}
    Ok(true)
}

// The core records successful NativeFirstPerson loading. Keep the trainer's independent
// camera scale on third-person views and yield when the native first-person view is active.
static FP_ENABLED: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
static MT_RELOAD: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);

pub fn start() {
    let enabled = read(FP_GATE).and_then(|text| get(&text, "live_enabled").map(on)).unwrap_or(true);
    FP_ENABLED.store(enabled, core::sync::atomic::Ordering::Release);
    renew_smoke_defaults();
}

/// Longer, thicker drift trails for a tire smoke ini that still has the first defaults; an update
/// keeps the ini, and anything you changed yourself stays.
fn renew_smoke_defaults() {
    const RENEWED: [(&str, f32, &str); 4] = [
        ("SmokeOpacity", 1.8, "2.1"), ("LowerHalfLife", 10.0, "14.0"),
        ("UpperHalfLife", 9.0, "13.0"), ("MovingEmission", 1.6, "1.9"),
    ];
    let Some(text) = read(SMOKE_INI) else { return };
    let first = |key: &str, value: f32| get(&text, key).and_then(|v| v.parse::<f32>().ok()).is_some_and(|v| (v - value).abs() < 1e-4);
    if !RENEWED.iter().all(|&(key, old, _)| first(key, old)) { return; }
    let done = RENEWED.iter().all(|&(key, _, new)| save(&smoke_number(key, "", new, 0, 0, 0, 1, ""), new));
    zrox::log!("tire smoke: new default trail length and thickness {}", if done { "set" } else { "could not be saved" });
}

fn schedule_transmission_reload(g: &Game<'_>) {
    use core::sync::atomic::Ordering;
    let revision = MT_RELOAD.fetch_add(1, Ordering::AcqRel) + 1;
    g.after(500, move |g| {
        if MT_RELOAD.load(Ordering::Acquire) == revision {
            let reloaded = unsafe {
                fs::resolve_proc("vise_core.dll", "vise_core_reload_plugin").is_some_and(|f| {
                    let reload: extern "C" fn(*const u8) -> i32 = core::mem::transmute(f);
                    reload(b"ManualTransmission.asi\0".as_ptr()) != 0
                })
            };
            crate::say(g, if reloaded { "Manual Transmission reload requested." } else { "Manual Transmission reload was refused by the runtime." });
        }
        Ok(())
    });
}

/// Whether the tire smoke plugin is installed, and if so whether it is in use (not in `.disabled`).
fn smoke_plugin() -> Option<bool> {
    crate::scripts_mods::plugins().iter().find(|p| p.file.eq_ignore_ascii_case(SMOKE_ASI)).map(|p| p.active)
}

pub fn tire_smoke_row() -> Row {
    match smoke_plugin() {
        None => Row::action("Volumetric Tire Smoke").detail("Not Installed")
            .description("Run VITrainer-Setup.exe and select this mod under Optional Mods."),
        Some(active) => Row::submenu("Volumetric Tire Smoke")
            .detail(if active && on(&read_value(&SMOKE_SETTINGS[0])) { "On" } else { "Off" })
            .description("Thick, rolling tire smoke that follows your RPM and wheel speed, on hard surfaces only. Turn it on or off while you play."),
    }
}

pub fn open_tire_smoke(g: &Game<'_>, menu: &mut Menu) {
    if smoke_plugin().is_none() {
        crate::say(g, "This mod was not selected during installation. Run VITrainer-Setup.exe and select it under Optional Mods.");
    } else {
        open(menu, TIRE_SMOKE);
    }
}

pub fn first_person_loaded() -> bool {
    if !FP_ENABLED.load(core::sync::atomic::Ordering::Acquire) { return false; }
    use core::sync::atomic::{AtomicUsize,Ordering};
    static ENTRY: AtomicUsize=AtomicUsize::new(0);
    let mut entry=ENTRY.load(Ordering::Acquire);
    if entry==0 {
        entry=unsafe {fs::resolve_proc("vise_core.dll","vitrainer_core_native_first_person_active")}.map_or(0,|p|p as usize);
        if entry!=0 {ENTRY.store(entry,Ordering::Release);}
    }
    if entry==0 {return false;}
    let f: extern "C" fn()->i32=unsafe {core::mem::transmute(entry)};
    f()!=0
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_mods_are_chosen_in_setup() {
        // Saved before they could be chosen: everyone had them.
        for text in ["mask=0", "mask=8191\r\nmask2=0\r\n", "[VITrainer]\r\nmask=8191\r\nmask2=1\r\n"] {
            assert!(chosen_in(text, LEGAL_OPEN_CARRY) && chosen_in(text, RADIO_VOLUME), "{text}");
        }
        let with = |mask2: u32| format!("[VITrainer]\r\nmask=0\r\nmask2={mask2}\r\nknown=16\r\n");
        assert_eq!((chosen_in(&with(0), LEGAL_OPEN_CARRY), chosen_in(&with(0), RADIO_VOLUME)), (false, false));
        assert_eq!((chosen_in(&with(2), LEGAL_OPEN_CARRY), chosen_in(&with(2), RADIO_VOLUME)), (true, false));
        assert_eq!((chosen_in(&with(5), LEGAL_OPEN_CARRY), chosen_in(&with(5), RADIO_VOLUME)), (false, true));
        assert_eq!((chosen_in(&with(7), LEGAL_OPEN_CARRY), chosen_in(&with(7), RADIO_VOLUME)), (true, true));
    }
}
