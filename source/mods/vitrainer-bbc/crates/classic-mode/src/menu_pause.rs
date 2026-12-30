//! Free combat steps aside while a wardrobe or shop menu is up.
//!
//! These menus switch the fighting buttons off, because LB and RB turn their pages. Free combat keeps those
//! buttons (and the zone's other locks) from being switched off, so the pages no longer turned. The game marks a
//! button as off for one frame at a time, so letting go of it while the menu is up is all it takes.
//!
//! The menu tells about itself in two ways: it asks for its list of clothes when it is made, and it sends an
//! event for whatever is focused or pressed in it. Closed with Exit it says so; closed another way, the player
//! soon walks off.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::time::Instant;

const RVA_UI_PUSH_EVENT: usize = 0x01B9_6760;
const RVA_CATALOG_CATEGORIES: usize = 0x03E9_B500;
/// Both begin with the same eight bytes.
const ENTRY: &[u8] = &[0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54];

const SHOP_MENU: u32 = 0x4CE0_2008;
const ITEM_UNFOCUSED: u32 = 0xDA4D_50F6;
const ITEM_SELECTED: u32 = 0xB841_988C;
const SCREEN_HOTKEY: u32 = 0x7344_6E9B;
const HOTKEY_ACTION: u32 = 0x3710_4AFD;
const EXIT: [u32; 2] = [0x728E_4B44, 0x7D8F_BFBA];

/// How long a request for a list of clothes counts by itself.
const LIST_MS: u64 = 3_000;
/// Events of a menu that is closing come in for this long after Exit.
const CLOSING_MS: u64 = 700;
/// The player stands still in a menu; farther than this from where it opened (m), it is closed.
const REACH: f32 = 3.0;
const LOOK_EVERY_MS: u64 = 50;

/// What is known of the menu. Times in ms, never 0.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Menu {
    /// Where the player stood when it was first heard of.
    open_at: Option<[f32; 3]>,
    list_until: u64,
    closing_until: u64,
}

impl Menu {
    const NONE: Menu = Menu { open_at: None, list_until: 0, closing_until: 0 };

    fn listed(&mut self, now: u64) {
        self.list_until = now + LIST_MS;
    }

    fn event(&mut self, ev: &[u32; 6], here: [f32; 3], now: u64) {
        let pressed = ev[0] == SCREEN_HOTKEY || ev[0] == HOTKEY_ACTION;
        if (pressed && (EXIT.contains(&ev[1]) || EXIT.contains(&ev[2]))) || (ev[0] == ITEM_SELECTED && EXIT.contains(&ev[2])) {
            *self = Menu { closing_until: now + CLOSING_MS, ..Menu::NONE };
        } else if ev[0] != ITEM_UNFOCUSED && now >= self.closing_until && self.open_at.is_none() {
            self.open_at = Some(here);
        }
    }

    /// Whether a menu is up.
    fn up(&mut self, here: [f32; 3], now: u64) -> bool {
        if let Some(at) = self.open_at {
            let far: f32 = at.iter().zip(&here).map(|(a, b)| (a - b) * (a - b)).sum();
            if far > REACH * REACH {
                *self = Menu::NONE;
            }
        }
        self.open_at.is_some() || now < self.list_until
    }
}

static MENU: Mutex<Menu> = Mutex::new(Menu::NONE);
static UP: AtomicBool = AtomicBool::new(false);
static LOOKED: AtomicU64 = AtomicU64::new(0);
static ORIG_EVENT: AtomicUsize = AtomicUsize::new(0);
static ORIG_CATEGORIES: AtomicUsize = AtomicUsize::new(0);

fn now_ms() -> u64 {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64 + 1
}

/// Where the player is (whole sectors of 32 m and what is left).
fn here() -> [f32; 3] {
    let base = super::BASE.load(Ordering::Acquire);
    if base == 0 {
        return [0.0; 3];
    }
    // SAFETY: the player's ped, read as the hooks beside this one do.
    unsafe {
        let ped = super::local_player_ped(base);
        if ped < 0x1_0000 {
            return [0.0; 3];
        }
        let raw = super::rd::<[u32; 4]>(ped + 0x70);
        let sector = |s: u32| f32::from(s as u16 as i16) * 32.0;
        [f32::from_bits(raw[0]) + sector(raw[3]), f32::from_bits(raw[1]) + sector(raw[3] >> 16), f32::from_bits(raw[2])]
    }
}

/// Whether a wardrobe or shop menu is up, as of the last look.
pub fn is_up() -> bool {
    UP.load(Ordering::Relaxed)
}

/// Looks whether the menu is still up, now and then: from the routines the game calls to switch buttons off,
/// many times a frame.
#[inline]
pub fn look() {
    let now = now_ms();
    let last = LOOKED.load(Ordering::Relaxed);
    if now.saturating_sub(last) < LOOK_EVERY_MS || LOOKED.compare_exchange(last, now, Ordering::Relaxed, Ordering::Relaxed).is_err() {
        return;
    }
    settle(now, |_| {});
}

fn settle(now: u64, change: impl FnOnce(&mut Menu)) {
    let up = {
        let mut menu = MENU.lock().unwrap_or_else(|e| e.into_inner());
        change(&mut menu);
        if *menu == Menu::NONE && !UP.load(Ordering::Relaxed) {
            return;
        }
        menu.up(here(), now)
    };
    if UP.swap(up, Ordering::AcqRel) != up {
        super::settle_free_combat();
    }
}

unsafe extern "win64" fn on_event(manager: usize, channel: u32, event: *const [u32; 6]) {
    if channel == SHOP_MENU && event as usize >= 0x1_0000 {
        // SAFETY: the game's own event, which its routine reads next.
        let ev = unsafe { event.read_unaligned() };
        settle(now_ms(), |menu| menu.event(&ev, here(), now_ms()));
    }
    let original: extern "win64" fn(usize, u32, *const [u32; 6]) =
        unsafe { std::mem::transmute(ORIG_EVENT.load(Ordering::Acquire)) };
    original(manager, channel, event);
}

unsafe extern "win64" fn on_categories(catalog: u32, path: usize, flags: u32) -> usize {
    if catalog != 0 {
        settle(now_ms(), |menu| menu.listed(now_ms()));
    }
    let original: extern "win64" fn(u32, usize, u32) -> usize =
        unsafe { std::mem::transmute(ORIG_CATEGORIES.load(Ordering::Acquire)) };
    original(catalog, path, flags)
}

pub fn install(base: usize) -> u32 {
    u32::from(super::place(base, "UI PushEvent", RVA_UI_PUSH_EVENT, ENTRY, on_event as *const () as usize, &ORIG_EVENT))
        + u32::from(super::place(base, "GetCatalogSubcategories", RVA_CATALOG_CATEGORIES, ENTRY, on_categories as *const () as usize, &ORIG_CATEGORIES))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FOCUSED: u32 = 0x9847_50E7;
    const TAB_NEXT: u32 = 0x29EB_385C;
    const HERE: [f32; 3] = [-755.1, 709.7, 2.8];

    fn ev(kind: u32, a: u32, b: u32) -> [u32; 6] {
        [kind, a, b, 0, 0, 0]
    }

    #[test]
    fn it_is_up_from_the_first_row_to_exit() {
        let mut m = Menu::NONE;
        assert!(!m.up(HERE, 1));
        m.event(&ev(FOCUSED, 0, 0), HERE, 1_000);
        // Minutes without a press, and pages turned: still up.
        assert!(m.up(HERE, 300_000));
        m.event(&ev(TAB_NEXT, 0, 0), HERE, 300_100);
        m.event(&ev(ITEM_UNFOCUSED, 0, 0), HERE, 300_200);
        assert!(m.up(HERE, 300_300));
        m.event(&ev(SCREEN_HOTKEY, EXIT[0], 0), HERE, 301_000);
        assert!(!m.up(HERE, 301_000));
        // What is left over of the closing menu does not open it again; a new visit does.
        m.event(&ev(FOCUSED, 0, 0), HERE, 301_400);
        assert!(!m.up(HERE, 301_400));
        m.event(&ev(FOCUSED, 0, 0), HERE, 305_000);
        assert!(m.up(HERE, 305_000));
        m.event(&ev(ITEM_SELECTED, 0, EXIT[1]), HERE, 306_000);
        assert!(!m.up(HERE, 306_000));
    }

    #[test]
    fn walking_off_closes_it() {
        let mut m = Menu::NONE;
        m.event(&ev(FOCUSED, 0, 0), HERE, 1_000);
        assert!(m.up([HERE[0] + 2.0, HERE[1], HERE[2]], 2_000));
        assert!(!m.up([HERE[0] + 3.5, HERE[1], HERE[2]], 3_000));
        assert!(!m.up(HERE, 3_100), "and it stays closed");
    }

    #[test]
    fn a_list_alone_counts_for_a_moment() {
        let mut m = Menu::NONE;
        m.listed(1_000);
        assert!(m.up(HERE, 1_000 + LIST_MS - 1));
        assert!(!m.up(HERE, 1_000 + LIST_MS));
    }
}
