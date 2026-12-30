//! Mods > Radio Volume: change the car radio's volume from the game's radio menu, without opening Settings.
//!
//! While the radio menu is up (its button held in a vehicle), Y / B or Up / Down change the volume, and a slider
//! under the song and artist shows it. The value is the game's own "car radio" setting; where the game keeps it is
//! known from Radio Volume Control by SpurgtFuglen (MIT, licenses/radio-volume-control.txt).

use alloc::{format, rc::Rc, string::String, vec, vec::Vec};
use core::cell::RefCell;
use core::sync::atomic::{AtomicU32, AtomicU8, Ordering::Relaxed};
use zrox::__private::rt::{engine, link, sys};
use zrox::menu::{Event, Menu, Page, Row};
use zrox::{controls, Flow, Game, Movie, MovieArg, Result};

const PAGE: u32 = 924;
const STYLES: u32 = 925;
const MOVIE: &[u8] = include_bytes!("../../../../crates/zrox/menu/radio-volume.gfx");
const KEY_ON: &str = "mods.radio_volume";
const KEY_STYLE: &str = "mods.radio_volume.style";
const KEY_LEVEL: &str = "mods.radio_volume.level";
/// The separate plugin this feature started as; both together would count every press twice.
const OLD_PLUGIN: &str = "RadioVolume.asi";

const LEVEL: u32 = 0x09f1_5e98;
/// `float VolumeOf(u32)`: reads the settings at LEVEL - 4 + 4 * i, i = 1 being the car radio.
const LEVEL_READER: u32 = 0x053a_58c0;
const LEVEL_READER_CODE: [u8; 12] = [0x89, 0xc8, 0x48, 0x8d, 0x15, 0xcb, 0x05, 0xb7, 0x04, 0x8b, 0x04, 0x82];
/// Set while a wheel menu slows the game down (among other things): only noted in the log.
const SLOWED: u32 = 0x09e2_ff10;
/// The game's list of its screens: entries at +0x20 (hash, pad, object), their count at +0x28; +0x3a is an object's state.
const SCREENS: u32 = 0x0999_abd8;

const OPEN_RADIO: controls::Control = zrox::control!("INPUT_OPEN_RADIO");
const PAD_LEFT: u16 = 0x0004;
const PAD_RB: u16 = 0x0200;
const PAD_B: u16 = 0x2000;
const PAD_Y: u16 = 0x8000;
const VK_Q: i32 = 0x51;
const VK_UP: i32 = 0x26;
const VK_DOWN: i32 = 0x28;

/// The radio menu, timed on a recording: it fades in this long after its button goes down...
const OPENS_MS: u64 = 350;
const FADE_IN_MS: u64 = 90;
/// ...and is gone this long after the button is let go, within a frame or two.
const CLOSES_MS: u64 = 160;
const FADE_OUT_MS: u64 = 30;
/// Holding Y or B goes on one step at a time.
const STEP_MS: u64 = 170;
const PREVIEW_MS: u64 = 4000;
/// How many times the radio menu is described in the log.
const NOTES: u32 = 6;

const LOOKS: [(&str, &str); 3] = [
    ("Style 1 - Slim Slider", "A thin line with a small round knob, the word in front of it and the number behind it."),
    ("Style 2 - Compact", "The smallest one: the thin slider under the word, without a number."),
    ("Style 3 - Station Bar", "Looks like the game's own bar between LB and RB above the station's name."),
];

static GENERATION: AtomicU32 = AtomicU32::new(0);
static ON: AtomicU8 = AtomicU8::new(0);
static STYLE: AtomicU8 = AtomicU8::new(1);

/// How much of the slider shows, from how long ago the menu opened or closed.
fn shown(held_ms: Option<u64>, let_go_ms: Option<u64>) -> f32 {
    let up = |held: u64| (held.saturating_sub(OPENS_MS) as f32 / FADE_IN_MS as f32).min(1.0);
    match (held_ms, let_go_ms) {
        (Some(held), None) => up(held),
        // Let go before the menu came up: it never does.
        (Some(held), Some(ago)) if held > OPENS_MS => {
            up(held) * (1.0 - (ago.saturating_sub(CLOSES_MS) as f32 / FADE_OUT_MS as f32).min(1.0))
        }
        _ => 0.0,
    }
}

/// What to do with the value the game holds now.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Keep {
    Nothing,
    /// The game wrote its own setting back (it does whenever settings are saved).
    PutBack(i32),
    /// The setting was changed in the game's menu: that is the volume from now on.
    Adopt(i32),
}

fn keep(now: i32, want: Option<i32>, own: i32) -> Keep {
    match want {
        Some(want) if now != want => if now == own { Keep::PutBack(want) } else { Keep::Adopt(now) },
        _ => Keep::Nothing,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Source { Game, Pad, Keys }

#[derive(Default)]
struct State {
    /// The volume picked here (none: the game's own setting is left alone).
    want: Option<i32>,
    /// The game's own setting, as last seen.
    own: Option<i32>,
    held_since: Option<u64>,
    source: Option<Source>,
    let_go: Option<(u64, u64)>,
    next_step: u64,
    /// The game's own "open radio" action has been seen to work here.
    action_seen: bool,
    preview_until: u64,
    movie: Option<Movie>,
    failures: u32,
    last: Option<(u32, u32, u8, i32, u32)>,
    odd: bool,
    notes: u32,
    seen: Vec<String>,
}

#[derive(Clone, Default)]
struct Bar(Rc<RefCell<State>>);

fn supported() -> bool {
    let reader = link::game_addr(LEVEL_READER);
    link::game_timestamp() == 0x6af7_83d4
        && sys::can_read(reader, LEVEL_READER_CODE.len())
        && unsafe { engine::rd::<[u8; 12]>(reader) } == LEVEL_READER_CODE
        && sys::can_read(link::game_addr(LEVEL), 4)
}
/// The game's value, if it is one (0 to 10).
fn level() -> Option<i32> {
    let value = unsafe { engine::rd::<i32>(link::game_addr(LEVEL)) };
    (0..=10).contains(&value).then_some(value)
}
fn set_level(value: i32) {
    // SAFETY: the setting checked in `supported`, a plain integer the game's sound update reads every frame.
    unsafe { core::ptr::write_volatile(link::game_addr(LEVEL) as *mut i32, value.clamp(0, 10)) };
}
fn old_plugin() -> bool {
    unsafe { zrox::host::find_module(OLD_PLUGIN) }.is_some()
}
fn key(vk: i32) -> bool {
    zrox::host::async_key_down(vk)
}
fn in_vehicle(g: &Game<'_>) -> bool {
    g.player().is_ok_and(|me| me.vehicle().is_ok_and(|vehicle| vehicle.is_some()))
}

/// The game's screens and movies that are up, for the log.
fn screens(g: &Game<'_>) -> Vec<String> {
    let mut out: Vec<String> = g.game_movies().into_iter().map(|movie| format!("movie {}", movie.name)).collect();
    let list = unsafe { engine::rd::<usize>(link::game_addr(SCREENS)) };
    if sys::can_read(list, 0x30) {
        let (entries, count) = unsafe { (engine::rd::<usize>(list + 0x20), engine::rd::<u16>(list + 0x28) as usize) };
        if count <= 512 && sys::can_read(entries, count * 16) {
            for i in 0..count {
                let (hash, object) = unsafe { (engine::rd::<u32>(entries + i * 16), engine::rd::<usize>(entries + i * 16 + 8)) };
                if object != 0 && sys::can_read(object, 0x3b) {
                    let state = unsafe { engine::rd::<u8>(object + 0x3a) };
                    if state != 0 { out.push(format!("screen {hash:08x} state {state}")); }
                }
            }
        }
    }
    if unsafe { engine::rd::<u8>(link::game_addr(SLOWED)) } != 0 { out.push(String::from("slowed")); }
    out
}

impl State {
    /// Logs what came up and went away since the radio button went down (`ms` ago).
    fn note(&mut self, g: &Game<'_>, ms: u64, what: &str) {
        let now = screens(g);
        let came: Vec<&str> = now.iter().filter(|s| !self.seen.contains(s)).map(String::as_str).collect();
        let went: Vec<&str> = self.seen.iter().filter(|s| !now.contains(s)).map(String::as_str).collect();
        if !came.is_empty() || !went.is_empty() || !what.is_empty() {
            zrox::log!("Radio Volume: {ms} ms {what} + [{}] - [{}]", came.join(", "), went.join(", "));
        }
        self.seen = now;
    }

    fn volume(&mut self, g: &Game<'_>, now: u64, in_menu: bool, up: bool, down: bool) {
        let Some(mut value) = level() else {
            if !self.odd {
                self.odd = true;
                zrox::log!("Radio Volume: the game holds no volume from 0 to 10, so it is left alone");
            }
            return;
        };
        let own = *self.own.get_or_insert(value);
        match keep(value, self.want, own) {
            Keep::Nothing => {}
            Keep::PutBack(want) => { set_level(want); value = want; }
            Keep::Adopt(new) => {
                self.own = Some(new);
                self.want = Some(new);
                let _ = g.store().set(KEY_LEVEL, new);
                zrox::log!("Radio Volume: {new}, set in the game's settings");
            }
        }
        if !in_menu || up == down {
            self.next_step = 0;
            return;
        }
        if now < self.next_step { return; }
        self.next_step = now + STEP_MS;
        let new = (value + if up { 1 } else { -1 }).clamp(0, 10);
        if new != value {
            set_level(new);
            self.want = Some(new);
            let _ = g.store().set(KEY_LEVEL, new);
            zrox::log!("Radio Volume: {value} -> {new}");
        }
    }

    fn draw(&mut self, g: &Game<'_>, alpha: f32) {
        let value = level();
        let alpha = if value.is_none() || crate::clean_recording() { 0.0 } else { alpha };
        let Some(movie) = &mut self.movie else { return };
        if alpha <= 0.0 {
            if movie.is_shown() { movie.hide(g); }
            self.last = None;
            return;
        }
        if !movie.ready(g) { return; }
        let Some((width, height)) = movie.extent().filter(|(w, h)| *w > 32 && *h > 32) else { return };
        let look = (width, height, STYLE.load(Relaxed), value.unwrap_or(0), (alpha * 100.0) as u32);
        if self.last != Some(look) {
            let done = movie.call(g, "root.zrox_set", &[
                MovieArg::UInt(width), MovieArg::UInt(height), MovieArg::UInt(u32::from(look.2)), MovieArg::UInt(look.3 as u32),
                MovieArg::Num(f64::from(look.4) / 100.0),
            ]);
            if let Err(error) = done {
                self.failures += 1;
                if self.failures == 25 { zrox::log!("Radio Volume: the slider can't be drawn: {error}"); }
                return;
            }
            self.last = Some(look);
        }
        if !movie.is_shown() { let _ = movie.show(g); }
    }

    fn tick(&mut self, g: &Game<'_>) {
        let now = g.now_ms();
        let menu = zrox::menu::is_open();
        let pad = controls::host_pad_axes().map_or(0, |pad| pad.buttons);
        let focused = zrox::host::focused_window().is_some();
        let action = controls::pressed(g, OPEN_RADIO);
        let pad_left = pad & PAD_LEFT != 0 && pad & PAD_RB == 0;

        let mut in_menu = false;
        match self.held_since {
            None => {
                // The game's own action follows whatever button the radio is on. Until it has been seen, the default ones count.
                let start = if action { Some(if pad_left { Source::Pad } else if key(VK_Q) { Source::Keys } else { Source::Game }) }
                    else if self.action_seen { None }
                    else if pad_left { Some(Source::Pad) }
                    else if focused && key(VK_Q) { Some(Source::Keys) }
                    else { None };
                if let Some(source) = start.filter(|_| !menu && in_vehicle(g) && !g.cutscene_active()) {
                    self.held_since = Some(now);
                    self.source = Some(source);
                    self.let_go = None;
                    if action { self.action_seen = true; }
                    if self.movie.is_none() && self.failures == 0 {
                        match g.load_movie(MOVIE) {
                            Ok(movie) => self.movie = Some(movie),
                            Err(error) => { self.failures = 1; zrox::log!("Radio Volume: the slider can't be loaded: {error}"); }
                        }
                    }
                    if self.notes < NOTES {
                        self.notes += 1;
                        self.seen = screens(g);
                        zrox::log!("Radio Volume: radio button down (game action {action}, pad {pad:04x}), up already: [{}]", self.seen.join(", "));
                    }
                }
            }
            Some(since) => {
                if action { self.action_seen = true; }
                let still = action || match self.source {
                    Some(Source::Pad) => pad & PAD_LEFT != 0,
                    Some(Source::Keys) => key(VK_Q),
                    _ => false,
                };
                if still && !menu && in_vehicle(g) {
                    in_menu = now - since >= OPENS_MS;
                } else {
                    self.let_go = Some((since, now));
                    self.held_since = None;
                    if self.notes <= NOTES && !self.seen.is_empty() { self.note(g, now - since, "let go"); }
                }
                if self.notes <= NOTES && !self.seen.is_empty() { self.note(g, now - since, ""); }
            }
        }
        // Everything the radio menu takes away is gone a second after it.
        if let Some((since, at)) = self.let_go {
            if !self.seen.is_empty() { self.note(g, now - since, ""); }
            if now - at > 1000 {
                self.let_go = None;
                self.seen = Vec::new();
            }
        }
        // Manual Transmission leaves B, X and LB alone while the radio menu has them.
        zrox::core_plugin::lend_buttons(in_menu);

        if self.held_since.is_some() || self.want.is_some() {
            let keys = in_menu && focused;
            self.volume(g, now, in_menu, pad & PAD_Y != 0 || (keys && key(VK_UP)), pad & PAD_B != 0 || (keys && key(VK_DOWN)));
        }
        let alpha = match (self.held_since, self.let_go) {
            (Some(since), _) => shown(Some(now - since), None),
            (None, Some((since, at))) => shown(Some(at - since), Some(now - at)),
            _ if now < self.preview_until && menu => 1.0,
            _ => 0.0,
        };
        self.draw(g, alpha);
    }

    fn stop(&mut self, g: &Game<'_>) {
        if let Some(movie) = &mut self.movie { movie.hide(g); }
        zrox::core_plugin::lend_buttons(false);
        // The game's own setting is back until this is switched on again.
        if let (Some(own), Some(want)) = (self.own, self.want) {
            if level() == Some(want) { set_level(own); }
        }
        self.held_since = None;
        self.let_go = None;
        self.last = None;
        self.seen = Vec::new();
    }
}

/// The one slider there is (the trainer runs on one thread).
struct Shared(zrox::host::Mutex<Option<Bar>>);
// SAFETY: only ever used from the game's script thread, where the trainer runs.
unsafe impl Sync for Shared {}
static BAR: Shared = Shared(zrox::host::Mutex::new(None));

fn bar() -> Bar {
    BAR.0.lock().get_or_insert_with(Bar::default).clone()
}

pub fn enabled() -> bool { ON.load(Relaxed) == 1 }

fn apply(g: &Game<'_>, on: bool) -> core::result::Result<(), &'static str> {
    if enabled() == on { return Ok(()); }
    let generation = GENERATION.fetch_add(1, Relaxed).wrapping_add(1);
    if !on {
        ON.store(0, Relaxed);
        bar().0.borrow_mut().stop(g);
        zrox::log!("Radio Volume: off");
        return Ok(());
    }
    if !supported() { return Err("Radio Volume needs game version 1.0.2.1."); }
    if old_plugin() { return Err("Delete RadioVolume.asi from the mods folder first: it is built into VITrainer now."); }
    ON.store(1, Relaxed);
    let bar = bar();
    {
        let mut state = bar.0.borrow_mut();
        state.want = g.store().get_i64(KEY_LEVEL).filter(|v| (0..=10).contains(v)).map(|v| v as i32);
        state.own = None;
        zrox::log!("Radio Volume: on, style {}, saved volume {:?}", STYLE.load(Relaxed), state.want);
    }
    g.every(1, move |g| {
        if !enabled() || GENERATION.load(Relaxed) != generation { return Ok(Flow::Stop); }
        bar.0.borrow_mut().tick(g);
        Ok(Flow::Continue)
    });
    Ok(())
}

pub fn load(g: &Game<'_>) {
    if !crate::integrated_mods::chosen(crate::integrated_mods::RADIO_VOLUME) { return; }
    STYLE.store(g.store().get_i64(KEY_STYLE).unwrap_or(1).clamp(1, 3) as u8, Relaxed);
    if let Err(why) = apply(g, g.store().get_bool(KEY_ON).unwrap_or(true)) { zrox::log!("Radio Volume: {why}"); }
}

/// Off, and the slider unloaded (when VITrainer unloads).
pub fn unload(g: &Game<'_>) {
    GENERATION.fetch_add(1, Relaxed);
    ON.store(0, Relaxed);
    let Some(bar) = BAR.0.lock().take() else { return };
    let mut state = bar.0.borrow_mut();
    state.stop(g);
    if let Some(movie) = state.movie.take() { movie.release(g); }
}

pub fn row() -> Row {
    Row::submenu("Radio Volume").detail(if enabled() { "On" } else { "Off" })
        .description("Turn the car radio up or down from the radio menu: hold the radio button, then Y / B or Up / Down.")
}

fn page() -> Page {
    let style = usize::from(STYLE.load(Relaxed));
    Page::new(PAGE, "Radio Volume", vec![
        Row::toggle("Radio Volume", enabled())
            .description("In a vehicle, hold the radio button (D-Pad Left, or Q) and press Y / B, or Up / Down, to change the radio's volume. It is saved and stays after a restart."),
        Row::submenu("Style").detail(format!("{style}"))
            .description("What the volume slider under the song and artist looks like."),
    ])
}

fn styles() -> Page {
    let style = usize::from(STYLE.load(Relaxed));
    let rows = LOOKS.iter().enumerate()
        .map(|(i, &(name, about))| Row::action(name).detail(if i + 1 == style { "Selected" } else { "" }).description(about))
        .collect();
    Page::new(STYLES, "Style", rows).with_selected(style - 1)
}

/// Shows the slider for a moment, so a style can be seen where it will be.
fn preview(g: &Game<'_>) {
    if !enabled() { return; }
    let bar = bar();
    let mut state = bar.0.borrow_mut();
    if state.movie.is_none() && state.failures == 0 { state.movie = g.load_movie(MOVIE).ok(); }
    state.preview_until = g.now_ms() + PREVIEW_MS;
}

pub fn open(menu: &mut Menu) { menu.push(page()); }

pub fn event(g: &Game<'_>, menu: &mut Menu, event: &Event) -> Result<bool> {
    match *event {
        Event::Toggled { page: PAGE, row: 0, on } => match apply(g, on) {
            Ok(()) => {
                g.store().set(KEY_ON, on)?;
                crate::say(g, if on { "Radio Volume: On" } else { "Radio Volume: Off" });
            }
            Err(why) => crate::say(g, why),
        },
        Event::Selected { page: PAGE, row: 1 } => {
            menu.push(styles());
            preview(g);
            return Ok(true);
        }
        Event::Selected { page: STYLES, row } if row < LOOKS.len() => {
            STYLE.store(row as u8 + 1, Relaxed);
            g.store().set(KEY_STYLE, row as i64 + 1)?;
            preview(g);
            if let Some(p) = menu.open_page_mut(STYLES) { crate::refill(p, styles()); }
        }
        Event::Selected { page: PAGE | STYLES, .. } | Event::Toggled { page: PAGE | STYLES, .. } | Event::Adjust { page: PAGE | STYLES, .. } => {}
        _ => return Ok(false),
    }
    if let Some(p) = menu.open_page_mut(PAGE) { crate::refill(p, page()); }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comes_and_goes_with_the_radio_menu() {
        assert_eq!(shown(None, None), 0.0);
        assert_eq!(shown(Some(OPENS_MS), None), 0.0);
        assert!((shown(Some(OPENS_MS + FADE_IN_MS / 2), None) - 0.5).abs() < 0.01);
        for held in [500, 5_000, 600_000] { assert_eq!(shown(Some(held), None), 1.0); }
        assert_eq!(shown(Some(5_000), Some(CLOSES_MS)), 1.0);
        assert_eq!(shown(Some(5_000), Some(CLOSES_MS + FADE_OUT_MS)), 0.0);
        // A tap never brings the menu up.
        assert_eq!(shown(Some(200), Some(0)), 0.0);
        assert_eq!(shown(Some(200), Some(100)), 0.0);
    }

    #[test]
    fn holds_the_volume_but_follows_the_settings_menu() {
        assert_eq!(keep(10, None, 10), Keep::Nothing);
        assert_eq!(keep(3, Some(3), 10), Keep::Nothing);
        assert_eq!(keep(10, Some(3), 10), Keep::PutBack(3));
        assert_eq!(keep(6, Some(3), 10), Keep::Adopt(6));
    }

    #[test]
    fn three_styles() {
        assert_eq!(LOOKS.len(), 3);
        assert!(LOOKS.iter().enumerate().all(|(i, (name, _))| name.starts_with(&format!("Style {}", i + 1))));
    }
}
