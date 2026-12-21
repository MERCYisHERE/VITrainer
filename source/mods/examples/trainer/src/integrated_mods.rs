//! Dedicated setting pages for the integrated native mods. The actual ini files are
//! authoritative so standalone installs and companion plugin reloads share settings.
use alloc::{format, string::String, vec::Vec};
use zrox::{Game, Result, host as fs};
use zrox::menu::{Event, Menu, Page, Row};

pub const FIRST_PERSON: u32 = 921;
pub const TRANSMISSION: u32 = 922;
const FP_GATE: &str = "VITrainer-NativeFirstPerson.ini";
const FP_INI: &str = "NativeFirstPerson.ini";
const MT_INI: &str = "ManualTransmission.ini";

#[derive(Clone, Copy)]
enum Kind {
    Toggle,
    Choice(&'static [&'static str]),
    Number { min: i32, max: i32, step: i32, divisor: i32, suffix: &'static str },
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
        k.trim().eq_ignore_ascii_case(key).then_some(v.trim())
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
            if !found { out.push_str(&format!("{} = {}\r\n",spec.key,value)); found = true; }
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
    if page == FIRST_PERSON { FP_SETTINGS } else { MT_SETTINGS }
}
fn title(page: u32) -> &'static str {
    if page == FIRST_PERSON { "Native First Person" } else { "Manual Transmission" }
}
fn describe(spec: &Setting) -> &'static str {
    if spec.file == MT_INI {
        match spec.key {
            "enabled" => return "Turns the plugin on or off (it reloads). While playing, LB + RB + Right Stick click switches it off and back on instantly.",
            "clutch_kick" => return "In manual: hold the clutch with the throttle down to rev the engine, then let go sharply; the stored revs hit the rear tyres as a burst of torque that breaks them loose (starts or extends a drift). Lifting off the throttle ends it.",
            "clutch_kick_strength" => return "How hard a clutch kick hits, as a share of the burst worked out from the revs you let go at. The plugin reloads after the setting changes.",
            _ => {}
        }
    }
    if spec.file == MT_INI && !spec.live { "The transmission plugin reloads after the setting changes." }
    else { "Applies live while the plugin is active. Left / Right changes the value." }
}
fn page(id: u32) -> Page {
    let rows: Vec<Row> = settings(id).iter().map(|spec| {
        let raw = read_value(spec);
        match spec.kind {
            Kind::Toggle => Row::toggle(spec.label, on(&raw)).description(describe(spec)),
            Kind::Choice(_) => Row::action(spec.label).detail(raw).with_horizontal_adjustment(true).description(describe(spec)),
            Kind::Number { min,max,divisor,suffix,.. } => {
                let v = num_value(&raw,min,max,divisor);
                let pct = ((v-min)*100/(max-min)) as u8;
                Row::action(spec.label).detail(format!("{}{}",num_text(v,divisor),suffix))
                    .with_slider(pct).with_horizontal_adjustment(true).description(describe(spec))
            }
        }
    }).collect();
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
    if !matches!(id,FIRST_PERSON|TRANSMISSION) { return Ok(false); }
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
    };
    if !legal_binding(spec,&value) { crate::say(g,"Choose distinct shift bindings. LS + RS is reserved by the game."); }
    else {
        // The loader's gate uses GetPrivateProfileInt; preserve the user's physical native ASI.
        let value = if spec.file == FP_GATE { if on(&value) {"1"} else {"0"} } else {value.as_str()};
        if save(spec,value) {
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

