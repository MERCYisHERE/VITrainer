//! VITrainer's extra menus: Teleport, Peds & bodyguards, Weapon tools, and the extra
//! rows on the Player, Vehicle, World, Camera and Graphics pages. Features and game functions
//! implemented in the trainer; see the source license notices.
//! catalog names from its `names.json`.

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use alloc::{format, vec};
use core::cell::{Cell, RefCell};
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

use zrox::extra::{Door, Stance};
use zrox::menu::{Event, Menu, Page, Row};
use zrox::{controls, Camera, CameraView, EntityKind, Error, Flow, Game, Model, Result, Rotation, ScriptHandle, Vec3, Weapon};

use crate::{catalog_data as md, openvi_assets};
use crate::say;

// -------------------------------------------------------------------------------------------------
// Page ids (the trainer's own pages are below 100).

const P_TELEPORT: u32 = 100;
const P_PLACE_CATS: u32 = 101;
const P_PLACES: u32 = 102;
const P_BOOKMARKS: u32 = 103;
const P_BOOKMARK: u32 = 104;
const P_PEDS: u32 = 110;
const P_PED_CATS: u32 = 111;
const P_PED_LIST: u32 = 112;
const P_SQUAD_WEAPON: u32 = 114;
const P_SQUAD_CATEGORY: u32 = 115;
const P_WEAPON_TOOLS: u32 = 120;
const WT_GRANT: usize = 0;
pub(crate) const WT_LONGARM: usize = 1;
const WT_REMOVE: usize = 2;
const WT_REFILL: usize = 3;
const WT_REFILL_ALL: usize = 4;
const WT_REMOVE_AMMO: usize = 5;
const WT_NO_RELOAD: usize = 6;
const WT_IMPACTS: usize = 7;
const WT_EFFECT: usize = 8;
const WT_EXPLOSION: usize = 9;
const WT_SIZE: usize = 10;
const WT_SOUND: usize = 11;
const WT_MELEE: usize = 12;
const WT_ONE_HIT: usize = 13;
pub(crate) const WT_DAMAGE: usize = 14;
const WT_GRAVITY: usize = 15;
const WT_DISTANCE: usize = 16;
const WT_FORCE: usize = 17;
const WT_FIRE: usize = 18;
const WT_EXTINGUISH: usize = 19;
const WT_ATTACHMENTS: usize = 20;
pub const P_ABILITIES: u32 = 130;
pub const ABILITIES_REGEN: usize = 9;
const P_PED_FLAGS: u32 = 131;
const P_ANIMS: u32 = 132;
const P_CLOTHING: u32 = 134;
const P_CLOTHING_LIST: u32 = 135;
/// Character > Clothes, its list of one slot, and its row for the pieces seen on people.
pub const CLOTHING_PAGE: u32 = P_CLOTHING;
pub const CLOTHING_LIST_PAGE: u32 = P_CLOTHING_LIST;
pub const CLOTHING_SEEN_ROW: usize = 1 + md::SLOTS.len();
const P_INVENTORY: u32 = 138;
const P_INV_LIST: u32 = 139;
const P_OUTFITS: u32 = 141;
const P_VEH_TOOLS: u32 = 150;
const P_DOORS: u32 = 151;
const P_LOOKS: u32 = 152;
const P_UNDERGLOW: u32 = 153;
const P_PAINT: u32 = 154;
const P_AUTOPILOT: u32 = 155;
const P_STUNTS: u32 = 156;
/// Vehicle > Lights & Dirt > Dirt.
const P_DIRT: u32 = 157;
const P_WORLD_MORE: u32 = 160;
const P_WATER: u32 = 161;
const P_CHAOS: u32 = 168;
const P_FREECAM: u32 = 170;
const P_FILTERS: u32 = 181;
const P_PICK: u32 = 190;
const P_HEIGHT: u32 = 193;

// Lightmod Neon Light Side, Front, and Back in the game's vehicle mod catalog.
const UNDERGLOW_SLOTS: [(&str, u32); 3] = [
    ("Side", 0xd0a6_f538),
    ("Front", 0x52b4_92a1),
    ("Back", 0x15ce_b2aa),
];

// The trainer pages this module contributes rows to.
const MAIN: u32 = 0;
const PLAYER: u32 = 2;
const VEHICLE: u32 = 3;
const WORLD: u32 = 5;
const CAMERA: u32 = 28;
const GRAPHICS: u32 = 31;
// Where this module's rows go on the trainer's pages (the trainer's own rows fill the rest, in
// lib.rs's order).
const PLAYER_AT: [usize; 3] = [17, 18, 19];
const VEHICLE_AT: [usize; 7] = [5, 10, 11, 12, 13, 14, 19];
/// Vehicle > Keep Vehicle Clean (under No cosmetic damage).
const VEHICLE_KEEP_CLEAN: usize = 5;
const WORLD_AT: [usize; 3] = [1, 2, 3];
const TIME_FREEZE: usize = 1;
const TIME_RAIN: usize = 6;
const TIME_WIND: usize = 8;
const TIME_SETTINGS: [Option<usize>; TIME_WIND] = [
    Some(S_HOUR), None, Some(S_CLOCK_SPEED), Some(S_GAME_SPEED), Some(S_GRAVITY),
    Some(S_TRAFFIC), Some(S_RAIN), Some(S_SNOW),
];
const WORLD_SETTINGS: [usize; 9] = [S_HOUR, S_CLOCK_SPEED, S_GAME_SPEED, S_GRAVITY, S_TRAFFIC, S_RAIN, S_SNOW, S_WATER, S_WAVES];
/// The order the Vehicle tools rows show in, most used first: for each row on screen, the row it
/// is in the page's list (and in its handlers).
// Left out, because another page already has them: 0 delete (Vehicle > Delete current vehicle),
// 6 drift tyres (the Tyre grip setting below has Drift and Ice), 11 steal the nearest car
// (Teleport > Into the nearest vehicle), 12 and 13 launch / explode the car you aim at (Weapon
// tools > Fun gun: Launch it, Vehicle launcher, Explosive impact).
const VEH_TOOLS_ORDER: [usize; 9] = [4, 3, 5, 8, 9, 7, 10, 1, 2];

/// Presents the vehicle tools in menu order.
/// `rows` with the VISE menu's features for `page` added at the end ([`crate::vise_port`]).
fn with_vise(page: u32, mut rows: Vec<Row>) -> Vec<Row> {
    crate::vise_port::append(page, &mut rows);
    rows
}

/// The pages the VISE menu's features go on.
pub fn vise_pages() -> crate::vise_port::Pages {
    crate::vise_port::Pages {
        doors: P_DOORS,
        vehicle_tools: P_VEH_TOOLS,
        weapon_tools: P_WEAPON_TOOLS,
        teleport: P_TELEPORT,
        chaos: P_CHAOS,
    }
}

fn reorder(rows: Vec<Row>, order: &[usize]) -> Vec<Row> {
    order.iter().filter_map(|&i| rows.get(i).cloned()).collect()
}

/// The Weapons page's first row: Weapon tools.
const WEAPONS: u32 = 4;
const CAMERA_OWN: usize = 2;
const GRAPHICS_OWN: usize = 0;
/// The main page rows this module owns: Teleport, Peds & bodyguards, Weapon tools.
pub const MAIN_TELEPORT: usize = 3;
pub const MAIN_PEDS: usize = 5;

// -------------------------------------------------------------------------------------------------
// Switches.

const T_SUPER_JUMP: usize = 0;
const T_EXPLOSIVE_MELEE: usize = 3;
const T_INVISIBLE: usize = 4;
const T_IGNORED: usize = 5;
const T_SEATBELT: usize = 6;
const T_NO_RELOAD: usize = 7;
const T_ONE_HIT: usize = 8;
const T_AUTO_CLEAN: usize = 9;

pub fn keep_clean() -> bool { on(T_AUTO_CLEAN) }
pub fn set_keep_clean(value: bool) { set_on(T_AUTO_CLEAN, value); }
const T_VEH_INVISIBLE: usize = 10;
const T_VEH_FREEZE: usize = 11;
const T_AUTO_FLIP: usize = 12;
const T_AUTO_REPAIR: usize = 13;
const T_BULLETPROOF_TYRES: usize = 14;
const T_LOW_GRIP: usize = 15;
const T_INFINITE_FUEL: usize = 16;
const T_RAINBOW_PAINT: usize = 17;
const T_HORN_BOOST: usize = 19;
const T_FLY: usize = 20;
const T_HEADLIGHTS: usize = 21;
const T_HIGH_BEAMS: usize = 22;
const T_SIREN: usize = 23;
const T_GRAVITY_GUN: usize = 26;
const T_AUTO_WAYPOINT: usize = 27;
const T_METEORS: usize = 28;
const T_FORCEFIELD: usize = 29;
const T_NIGHT_VISION: usize = 30;
const T_THERMAL: usize = 31;
const T_FREECAM: usize = 32;
const T_DOLLY_LOOP: usize = 33;
const T_GUARDS_INVINCIBLE: usize = 34;
const T_ANIM_UPPER: usize = 35;
const T_ANIM_HOLD: usize = 36;
const T_ANIM_NPC: usize = 37;
const T_FREECAM_SLOW: usize = 38;
const T_CLOTH_ALL: usize = 39;
const T_KEEP_VEHICLE_CLEAN: usize = 40;
const T_SILENT_IMPACTS: usize = 41;
const T_IMPACT_ON: usize = 42;
const T_COUNT: usize = 43;
const SAVED_SWITCHES: [(usize, &str); 14] = [
    (T_ONE_HIT, "pref.tools.one_hit"),
    (T_SUPER_JUMP, "pref.tools.super_jump"),
    (T_NO_RELOAD, "pref.tools.no_reload"),
    (T_IMPACT_ON, "pref.tools.impact_on"),
    (T_SILENT_IMPACTS, "pref.tools.silent_impacts"),
    (T_EXPLOSIVE_MELEE, "pref.tools.explosive_melee"),
    (T_AUTO_FLIP, "pref.tools.auto_flip"),
    (T_AUTO_REPAIR, "pref.tools.auto_repair"),
    (T_INFINITE_FUEL, "pref.tools.infinite_fuel"),
    (T_KEEP_VEHICLE_CLEAN, "pref.tools.keep_vehicle_clean"),
    (T_HORN_BOOST, "pref.tools.horn_boost"),
    (T_AUTO_WAYPOINT, "pref.tools.auto_waypoint"),
    (T_GUARDS_INVINCIBLE, "pref.tools.guards_invincible"),
    (T_DOLLY_LOOP, "pref.tools.dolly_loop"),
];

static ON: [AtomicBool; T_COUNT] = [const { AtomicBool::new(false) }; T_COUNT];

pub fn clip_flags() -> (bool, bool) {
    (on(T_ANIM_UPPER), on(T_ANIM_HOLD))
}

fn on(t: usize) -> bool {
    ON[t].load(Relaxed)
}

fn set_on(t: usize, v: bool) {
    ON[t].store(v, Relaxed);
}

fn yes(v: bool) -> &'static str {
    if v { "on" } else { "off" }
}

// -------------------------------------------------------------------------------------------------
// Settings with a list of choices (saved as `mx.<key>`).

struct Setting {
    key: &'static str,
    label: &'static str,
    description: &'static str,
    options: &'static [(&'static str, f32)],
    default: f32,
}

const S_CAM_SPEED: usize = 0;
const S_CAM_FOV: usize = 1;
const S_CAM_ROLL: usize = 2;
const S_DOLLY_SECONDS: usize = 3;
const S_CAM_VIEW: usize = 4;
const S_GRAVITY: usize = 5;
const S_GAME_SPEED: usize = 6;
const S_CLOCK_SPEED: usize = 7;
const S_HOUR: usize = 8;
const S_TRAFFIC: usize = 9;
const S_RAIN: usize = 10;
const S_WATER: usize = 11;
const S_WAVES: usize = 12;
const S_DETAIL: usize = 13;
const S_GRIP: usize = 14;
const S_DIRT: usize = 16;
const S_AUTOPILOT_SPEED: usize = 17;
const S_HEIGHT: usize = 18;
const S_GUN: usize = 19;
const S_EXPLOSION: usize = 20;
const S_HOLD_DISTANCE: usize = 21;
const S_LAUNCH_FORCE: usize = 22;
const S_DAMAGE_TAKEN: usize = 23;
const S_QUANTITY: usize = 24;
const S_ROLE: usize = 25;
const S_GENDER: usize = 26;
const S_SNOW: usize = 27;
const S_FILTER: usize = 28;
const S_FILTER_STRENGTH: usize = 29;
const S_EXPOSURE: usize = 30;
const S_SATURATION: usize = 31;
const S_CONTRAST: usize = 32;
const S_GAME_FOV: usize = 33;
const S_IMPACT_SCALE: usize = 34;

/// Screen filters are
/// timecycle modifiers, built from the game's own post-effect variables, loaded as game data.
const FILTERS: [(&str, &[(&str, f32)]); 14] = [
    ("None", &[]),
    ("Noir (black & white)", &[("postfx_desaturation", 0.0), ("postfx_local_exposure_dt_contrast", 1.5), ("postfx_vignette_intensity", 0.6)]),
    ("Cinematic", &[("postfx_desaturation", 0.85), ("postfx_local_exposure_dt_contrast", 1.3), ("postfx_vignette_intensity", 0.55)]),
    ("Golden hour", &[("postfx_vibrancy_amount", 0.6), ("postfx_exposure", 0.3), ("postfx_intensity_bloom", 1.5), ("postfx_vignette_intensity", 0.45), ("postfx_vignette_tint_r", 1.0), ("postfx_vignette_tint_g", 0.55), ("postfx_vignette_tint_b", 0.15)]),
    ("Vice 80s neon", &[("postfx_vibrancy_amount", 1.0), ("postfx_intensity_bloom", 2.0), ("chrom_aberration_coeff", 0.6), ("postfx_vignette_intensity", 0.55), ("postfx_vignette_tint_r", 1.0), ("postfx_vignette_tint_g", 0.1), ("postfx_vignette_tint_b", 0.8)]),
    ("Cyberpunk magenta", &[("postfx_vibrancy_amount", 0.8), ("postfx_exposure", -0.3), ("chrom_aberration_coeff", 1.0), ("postfx_vignette_intensity", 0.75), ("postfx_vignette_tint_r", 0.8), ("postfx_vignette_tint_g", 0.0), ("postfx_vignette_tint_b", 1.0)]),
    ("Vintage film", &[("postfx_desaturation", 0.55), ("postfx_noise", 0.6), ("postfx_vignette_intensity", 0.5), ("postfx_exposure", -0.2)]),
    ("Retro VHS", &[("postfx_noise", 1.2), ("postfx_noise_size", 2.0), ("chrom_aberration_coeff", 1.5), ("chrom_aberration_coeff2", 1.0), ("postfx_desaturation", 0.75)]),
    ("Vivid", &[("postfx_vibrancy_amount", 1.0), ("postfx_local_exposure_dt_contrast", 1.15)]),
    ("Dreamy", &[("postfx_intensity_bloom", 3.0), ("postfx_desaturation", 0.85), ("postfx_vignette_intensity", 0.4)]),
    ("Blackout (EMP)", &[("postfx_exposure", -1.6), ("postfx_desaturation", 0.7)]),
    ("Bright day", &[("postfx_exposure", 0.8), ("postfx_intensity_bloom", 1.5)]),
    ("Drunk", &[("lens_dist_coeff", 0.25), ("chrom_aberration_coeff", 2.0), ("postfx_motionblur_strength_scale", 3.0), ("postfx_intensity_bloom", 1.8)]),
    ("Clean view", &[("postfx_vignette_intensity", 0.0), ("postfx_dof_override_fnumber_blend", 1.0), ("postfx_dof_fnumber", 64.0), ("postfx_dof_max_plane_coc", 0.0), ("postfx_dof_max_plane_start_dist", 0.0), ("postfx_dof_max_plane_end_dist", 10000.0), ("postfx_ptfx_dof", 0.0), ("postfx_noise", 0.0), ("chrom_aberration_coeff", 0.0), ("chrom_aberration_coeff2", 0.0)]),
];

const FILTER_CHOICES: [(&str, f32); 16] = [
    ("None", 0.0), ("Noir (black & white)", 1.0), ("Cinematic", 2.0), ("Golden hour", 3.0), ("Vice 80s neon", 4.0), ("Cyberpunk magenta", 5.0),
    ("Vintage film", 6.0), ("Retro VHS", 7.0), ("Vivid", 8.0), ("Dreamy", 9.0), ("Blackout (EMP)", 10.0), ("Bright day", 11.0), ("Drunk", 12.0), ("Clean view", 13.0),
    ("Night vision", FILTER_NIGHT_VISION), ("Thermal vision", FILTER_THERMAL),
];
/// The two Filter choices that are the game's own vision modes, not a timecycle look.
const FILTER_NIGHT_VISION: f32 = 14.0;
const FILTER_THERMAL: f32 = 15.0;

/// Puts the game's night or thermal vision on or off to match the Filter choice.
fn apply_vision(g: &Game<'_>) {
    let f = val(S_FILTER);
    let night = f == FILTER_NIGHT_VISION;
    let thermal = f == FILTER_THERMAL;
    set_on(T_NIGHT_VISION, night);
    set_on(T_THERMAL, thermal);
    g.set_night_vision(night);
    g.set_thermal_vision(thermal);
}

const GUNS: &[(&str, f32)] = &[
    ("Explosive impact", 0.0),
    ("Teleport", 1.0),
    ("Fire", 2.0),
    ("Delete", 3.0),
    ("Freeze", 4.0),
    ("Launch it", 5.0),
    ("Vehicle launcher", 6.0),
    ("Heal & revive", 7.0),
    ("Lightning strike", 8.0),
    ("Firework", 9.0),
    ("Water blast", 10.0),
    ("Airstrike", 11.0),
];

const SETTINGS: &[Setting] = &[
    Setting { key: "cam_speed", label: "Free camera speed", description: "How fast the free camera flies (Sprint: 4x).", options: &[("Slow", 2.0), ("Normal", 6.0), ("Fast", 15.0), ("Very fast", 40.0)], default: 6.0 },
    Setting { key: "cam_fov", label: "Free camera field of view", description: "How wide the free camera sees, in degrees.", options: &[("20 (telephoto)", 20.0), ("35", 35.0), ("50", 50.0), ("60", 60.0), ("75", 75.0), ("90", 90.0), ("115 (ultra wide)", 115.0)], default: 50.0 },
    Setting { key: "cam_roll", label: "Free camera roll", description: "Tilts the free camera's horizon (a Dutch angle).", options: &[("-30\u{b0}", -30.0), ("-15\u{b0}", -15.0), ("Level", 0.0), ("15\u{b0}", 15.0), ("30\u{b0}", 30.0)], default: 0.0 },
    Setting { key: "dolly_s", label: "Dolly: seconds per keyframe", description: "How long the dolly takes from one keyframe to the next.", options: &[("1 s", 1.0), ("2 s", 2.0), ("4 s", 4.0), ("6 s", 6.0), ("10 s", 10.0), ("15 s", 15.0)], default: 4.0 },
    Setting { key: "cam_view", label: "Camera view", description: "Game's: the normal camera. First person: from your eyes, on foot or in a vehicle. Hood / Bumper: from the vehicle you drive. Only with Drift mode off (and not with the free camera).", options: &[("Game's", 0.0), ("First person", 1.0), ("Hood", 2.0), ("Bumper", 3.0)], default: 0.0 },
    Setting { key: "gravity", label: "World gravity", description: "Gravity for everything in the world.", options: &[("Zero-G", 0.0), ("Moon (0.25x)", 0.25), ("Low (0.5x)", 0.5), ("Earth (1x)", 1.0), ("Heavy (1.5x)", 1.5), ("Super heavy (2.5x)", 2.5)], default: 1.0 },
    Setting { key: "game_speed", label: "Game speed", description: "Slows the whole game down (bullet time).", options: &[("0.1x", 0.1), ("0.25x bullet time", 0.25), ("0.5x", 0.5), ("0.75x", 0.75), ("Normal", 1.0)], default: 1.0 },
    Setting { key: "clock_speed", label: "Day cycle speed", description: "How long a game minute lasts.", options: &[("Timelapse (0.15 s/min)", 150.0), ("Fast (1 s/min)", 1000.0), ("Normal", 0.0), ("Slow (15 s/min)", 15000.0), ("Real time (60 s/min)", 60000.0)], default: 0.0 },
    Setting { key: "hour", label: "Time", description: "Sets the world clock to this hour.", options: &[("00:00 midnight", 0.0), ("01:00", 1.0), ("02:00", 2.0), ("03:00", 3.0), ("04:00", 4.0), ("05:00", 5.0), ("06:00 dawn", 6.0), ("07:00", 7.0), ("08:00", 8.0), ("09:00", 9.0), ("10:00", 10.0), ("11:00", 11.0), ("12:00 noon", 12.0), ("13:00", 13.0), ("14:00", 14.0), ("15:00", 15.0), ("16:00", 16.0), ("17:00", 17.0), ("18:00", 18.0), ("19:00 sunset", 19.0), ("20:00", 20.0), ("21:00", 21.0), ("22:00", 22.0), ("23:00", 23.0)], default: 12.0 },
    Setting { key: "traffic", label: "Traffic", description: "How much moving traffic there is (the game can only be lowered).", options: &[("None", 0.0), ("A little (15%)", 0.15), ("Half", 0.5), ("Game's", 1.0)], default: 1.0 },
    Setting { key: "rain", label: "Rain", description: "Rain over the weather's own.", options: &[("Game's", -1.0), ("None", 0.0), ("Light", 0.3), ("Heavy", 0.7), ("Downpour", 1.0)], default: -1.0 },
    Setting { key: "water", label: "Sea level", description: "Raises or drains all water. Back to normal with Normal or Unload.", options: &[("Drain (-50 m)", -50.0), ("Normal", 0.0), ("Ankle flood (+3 m)", 3.0), ("Street flood (+8 m)", 8.0), ("Rooftop flood (+25 m)", 25.0), ("Atlantis (+60 m)", 60.0)], default: 0.0 },
    Setting { key: "waves", label: "Waves", description: "How rough the ocean is.", options: &[("Game's", -1.0), ("Calm", 0.0), ("Light", 2.0), ("Choppy", 5.0), ("Storm", 8.0), ("Hurricane", 12.0)], default: -1.0 },
    Setting { key: "detail", label: "Detail distance", description: "How far out the world keeps full detail. Lower is smoother on a slow PC.", options: &[("0.25x performance", 0.25), ("0.5x", 0.5), ("Normal", 1.0), ("1.75x", 1.75), ("2.5x ultra", 2.5)], default: 1.0 },
    Setting { key: "grip", label: "Tyre grip", description: "Grip of the vehicle you're in.", options: &[("Ice (0.25x)", 0.25), ("Drift (0.6x)", 0.6), ("Normal", 1.0), ("Sport (1.5x)", 1.5), ("Race slicks (2.5x)", 2.5)], default: 1.0 },
    Setting { key: "window_tint", label: "Window Tint", description: "", options: &[], default: 0.0 },
    Setting { key: "dirt", label: "Dirt", description: "How dirty the vehicle looks.", options: &[("Clean", 0.0), ("Dusty", 0.3), ("Dirty", 0.6), ("Filthy", 1.0)], default: 0.0 },
    Setting { key: "autopilot_speed", label: "Autopilot speed", description: "How fast the autopilot drives.", options: &[("Gentle (45 km/h)", 12.5), ("City (70 km/h)", 19.5), ("Highway (110 km/h)", 30.5), ("Fast (160 km/h)", 44.5), ("Flat out (300 km/h)", 83.0)], default: 19.5 },
    Setting { key: "height", label: "Height", description: "Visual height. Available values depend on the character model.", options: &[("Game Default", 0.0)], default: 0.0 },
    Setting { key: "impact_effect", label: "Impact Effect", description: "Choose what a confirmed shot does where it lands.", options: GUNS, default: 0.0 },
    Setting { key: "explosion", label: "Explosion type", description: "The explosion the explosive and airstrike guns make.", options: &[("Grenade", 0.0), ("Sticky bomb", 1.0), ("Molotov", 2.0), ("Hi-octane", 4.0), ("Water hydrant", 10.0), ("Smoke", 13.0), ("Gas", 14.0), ("Firework", 21.0), ("Dynamite", 25.0), ("Lightning", 33.0), ("Tanker", 39.0)], default: 0.0 },
    Setting { key: "hold", label: "Gravity gun: hold distance", description: "How far ahead the gravity gun holds what it picked up.", options: &[("4 m", 4.0), ("8 m", 8.0), ("12 m", 12.0), ("18 m", 18.0), ("25 m", 25.0)], default: 8.0 },
    Setting { key: "launch", label: "Launch force", description: "How hard the gravity gun and vehicle launcher throw.", options: &[("25 m/s", 25.0), ("50 m/s", 50.0), ("80 m/s", 80.0), ("120 m/s", 120.0), ("150 m/s", 150.0)], default: 50.0 },
    Setting { key: "damage_taken", label: "Damage you take", description: "How much damage hits do to you.", options: &[("None", 0.0), ("Quarter", 0.25), ("Half", 0.5), ("Normal", 1.0), ("Double", 2.0)], default: 1.0 },
    Setting { key: "qty", label: "How many", description: "How many of an item each pick gives.", options: &[("1", 1.0), ("5", 5.0), ("10", 10.0), ("25", 25.0), ("50", 50.0)], default: 5.0 },
    Setting { key: "role", label: "Spawn as", description: "What a person you spawn does.", options: &[("Bodyguard (fights for you)", 0.0), ("Attacker (hunts you)", 1.0), ("Just a person", 2.0)], default: 0.0 },
    Setting { key: "gender", label: "Show", description: "Which clothes the catalog lists.", options: &[("Everything", 0.0), ("Men's and unisex", 1.0), ("Women's and unisex", 2.0)], default: 0.0 },
    Setting { key: "snow", label: "Snow", description: "Snow over the weather's own.", options: &[("Game's", -1.0), ("None", 0.0), ("Light", 0.3), ("Heavy", 0.8)], default: -1.0 },
    Setting { key: "filter", label: "Filter", description: "A look over the whole screen.", options: &FILTER_CHOICES, default: 0.0 },
    Setting { key: "filter_strength", label: "Filter strength", description: "How strongly the filter (and the adjustments) show.", options: &[("25%", 0.25), ("50%", 0.5), ("75%", 0.75), ("100%", 1.0)], default: 1.0 },
    Setting { key: "exposure", label: "Exposure", description: "Brighter or darker, in stops.", options: &[("-1.0 EV", -1.0), ("-0.5 EV", -0.5), ("Normal", 0.0), ("+0.5 EV", 0.5), ("+1.0 EV", 1.0), ("+1.5 EV", 1.5)], default: 0.0 },
    Setting { key: "saturation", label: "Saturation", description: "How colourful the picture is.", options: &[("Black & white", -1.0), ("Muted", -0.5), ("Normal", 0.0), ("Vivid", 0.6), ("Extra vivid", 1.0)], default: 0.0 },
    Setting { key: "contrast", label: "Contrast", description: "How punchy the picture is.", options: &[("Soft", 0.7), ("Normal", 1.0), ("Punchy", 1.3), ("Hard", 1.7)], default: 1.0 },
    Setting { key: "game_fov", label: "Field of View", description: "How wide the camera sees in first and third person, on foot and in vehicles. Left and right change it.", options: &[("Narrower (-20%)", 0.8), ("Narrower (-10%)", 0.9), ("Game's", 1.0), ("Wider (+10%)", 1.1), ("Wider (+20%)", 1.2), ("Wider (+30%)", 1.3), ("Wider (+40%)", 1.4), ("Wider (+50%)", 1.5)], default: 1.0 },
    Setting { key: "impact_scale", label: "Explosion Size", description: "Scale of explosive impacts.", options: &[], default: 1.0 },
];

static AMBIENT_SUPPRESSED: AtomicBool = AtomicBool::new(false);
static RAIN_WEATHER: zrox::host::Mutex<Option<(u32, Option<u32>)>> = zrox::host::Mutex::new(None);
static ORIGINAL_FREEZE: zrox::host::Mutex<Option<bool>> = zrox::host::Mutex::new(None);
static VALUES: [AtomicU32; SETTINGS.len()] = [const { AtomicU32::new(0) }; SETTINGS.len()];

fn val(i: usize) -> f32 {
    f32::from_bits(VALUES[i].load(Relaxed))
}

fn set_val(i: usize, v: f32) {
    VALUES[i].store(v.to_bits(), Relaxed);
}

fn choice_name(i: usize) -> String {
    let v = val(i);
    if i == S_HEIGHT && v > 0.0 { return format!("{v:.0} cm"); }
    SETTINGS[i].options.iter().find(|(_, o)| (o - v).abs() < 1e-4).map_or_else(|| format!("{v}"), |(n, _)| String::from(*n))
}

fn setting_row(i: usize) -> Row {
    Row::submenu(SETTINGS[i].label).detail(choice_name(i)).description(SETTINGS[i].description)
}

/// Loads the saved settings (once, at start).
pub fn is_world_preference(key: &str) -> bool {
    key.starts_with("world.") || key.starts_with("weather.") ||
        key.strip_prefix("mx.").is_some_and(|key| WORLD_SETTINGS.iter().any(|&i| SETTINGS[i].key == key))
}

pub fn load(g: &Game<'_>) {
    for i in WORLD_SETTINGS {
        set_val(i, SETTINGS[i].default);
    }
    restore_settings(g);
}

pub fn restore_settings(g: &Game<'_>) {
    for (i, s) in SETTINGS.iter().enumerate() {
        if WORLD_SETTINGS.contains(&i) {
            continue;
        }
        let v = g.store().get_f64(&format!("mx.{}", s.key)).map(|v| v as f32)
            .filter(|v| v.is_finite()).unwrap_or(s.default);
        set_val(i, v);
    }
    for (index, key) in SAVED_SWITCHES {
        set_on(index, g.store().get_bool(key).unwrap_or(false));
    }
    if g.store().get_bool("pref.tools.impact_on").is_none() {
        let enabled = g.store().get_f64("mx.impact_effect").is_some_and(|mode| mode >= 0.0);
        set_on(T_IMPACT_ON, enabled);
    }
    if val(S_GUN) < 0.0 {
        set_val(S_GUN, 0.0);
    }
    // Legacy profiles used separate explosive and fire ammo toggles.
    let explosive = "pref.tools.explosive_ammo";
    let fire = "pref.tools.fire_ammo";
    if g.store().get_bool(explosive) == Some(true) || g.store().get_bool(fire) == Some(true) {
        let mode = if g.store().get_bool(explosive) == Some(true) { 0.0 } else { 2.0 };
        set_val(S_GUN, mode);
        set_on(T_IMPACT_ON, true);
        let _ = g.store().set("mx.impact_effect", mode);
        let _ = g.store().remove(explosive);
        let _ = g.store().remove(fire);
    }
    // Night and thermal vision were Graphics switches before they were Filter choices.
    for (key, choice) in [("pref.tools.night_vision", FILTER_NIGHT_VISION), ("pref.tools.thermal", FILTER_THERMAL)] {
        if g.store().get_bool(key) == Some(true) && val(S_FILTER) == 0.0 {
            set_val(S_FILTER, choice);
            let _ = g.store().set("mx.filter", choice);
        }
        let _ = g.store().remove(key);
    }
    crate::vise_port::restore_one_hit(g, on(T_ONE_HIT));
    apply_vision(g);
}

pub fn save_switches(g: &Game<'_>) -> Result<()> {
    let store = g.store();
    for (index, key) in SAVED_SWITCHES {
        let value = on(index);
        if value != store.get_bool(key).unwrap_or(false) {
            store.set(key, value)?;
        }
    }
    Ok(())
}

/// Puts back what this module changed in the world (at unload).
pub fn unload(g: &Game<'_>) {
    let _ = crate::player_height::apply(g, 0.0);
    if let Some(handle) = *NO_RELOAD_PED.lock() {
        let _ = no_reload(handle, false);
    }
    *NO_RELOAD_PED.lock() = None;
    if FILTER_ON.load(Relaxed) {
        g.clear_timecycle_modifier();
    }
    for i in WORLD_SETTINGS.into_iter().filter(|&i| i != S_HOUR) {
        if val(i) != SETTINGS[i].default {
            set_val(i, SETTINGS[i].default);
            let _ = apply_setting(g, i);
        }
    }
    crate::water::unload();
    if let Some(frozen) = ORIGINAL_FREEZE.lock().take() {
        g.freeze_clock(frozen);
    }
    g.set_night_vision(false);
    g.set_thermal_vision(false);
    if let Ok(me) = g.player() {
        if on(T_INVISIBLE) {
            let _ = me.reset_alpha();
        }
        let _ = me.entity().freeze(false);
        if let Ok(Some(v)) = me.vehicle() {
            let _ = v.entity().freeze(false);
        }
    }
    let cam = FREECAM_ID.load(Relaxed);
    if cam != u32::MAX {
        let _ = g.keep_cameras_on_screen(false);
        let _ = g.stop_rendering_cameras(0);
        Camera::from_id(cam as i32).destroy();
    }
}

pub fn suppress_ambient_traffic(g: &Game<'_>, suppressed: bool) -> Result<()> {
    AMBIENT_SUPPRESSED.store(suppressed, Relaxed);
    apply_traffic(g)
}

fn traffic_cap() -> f32 {
    if AMBIENT_SUPPRESSED.load(Relaxed) { 0.0 } else { val(S_TRAFFIC) }
}

fn apply_traffic(g: &Game<'_>) -> Result<()> {
    let cap = traffic_cap();
    g.set_traffic_density((cap < 1.0).then_some(cap))?;
    if cap < 1.0 {
        g.cap_traffic_this_frame(cap);
    }
    Ok(())
}

/// Use a precipitation weather when a dry weather profile cannot show rain particles.
fn apply_rain(g: &Game<'_>, level: f32) -> Result<()> {
    use zrox::weather;
    let mut held_for_rain = RAIN_WEATHER.lock();
    let held = g.held_weather();
    if level < 0.0 {
        if let Some((applied, original)) = held_for_rain.take() {
            if held == Some(applied) {
                match original {
                    Some(hash) => g.set_weather(hash)?,
                    None => g.clear_weather(),
                }
            }
        }
        return g.set_rain_level(None);
    }

    if level > 0.0 {
        let state = g.weather_state();
        let active = held.unwrap_or(if state.blend >= 0.5 { state.to } else { state.from });
        let has_rain = matches!(active, weather::DRIZZLE | weather::SHOWER | weather::RAIN |
            weather::THUNDER | weather::THUNDERSTORM | weather::HURRICANE);
        if !has_rain {
            let available = g.weather_types();
            let desired = if level >= 0.85 { weather::THUNDERSTORM }
                else if level >= 0.5 { weather::RAIN } else { weather::DRIZZLE };
            if let Some(hash) = [desired, weather::RAIN, weather::SHOWER].into_iter()
                .find(|hash| available.iter().any(|(id, _)| id == hash))
            {
                g.set_weather(hash)?;
                *held_for_rain = Some((hash, held));
            }
        }
    }
    g.set_rain_level(Some(level))
}

/// Applies setting `i` now (after a pick).
fn apply_setting(g: &Game<'_>, i: usize) -> Result<()> {
    let v = val(i);
    match i {
        // The views are kept (they show once Drift mode is off); say why nothing changes yet.
        S_CAM_VIEW if v != 0.0 && crate::DRIFT_MODE.load(Relaxed) => {
            return Err(Error::Refused("camera views show once Drift mode is off (Camera > Drift mode)"));
        }
        S_GRAVITY => g.set_world_gravity(v),
        S_GAME_SPEED => g.set_slow_motion(if v >= 0.999 { None } else { Some(v.max(0.05)) })?,
        S_CLOCK_SPEED => {
            if v == 0.0 {
                g.reset_minute_length()
            } else {
                g.set_minute_length(v as u32)?
            }
        }
        S_HOUR => {
            let h = v as u32;
            let m = ((v - h as f32) * 60.0) as u32;
            g.set_clock(h, m)?;
        }
        S_TRAFFIC => apply_traffic(g)?,
        S_RAIN => apply_rain(g, v)?,
        S_SNOW => g.set_snow_level(if v < 0.0 { None } else { Some(v) })?,
        S_WATER => crate::water::set_height(v)?,
        S_WAVES => crate::water::set_waves(v)?,
        S_GRIP => {
            with_vehicle(g, |v_| v_.set_grip(v).map(|_| ()))?;
        }
        S_DIRT => with_vehicle(g, |vehicle| {
            vehicle.set_dirt(v)?;
            if (vehicle.dirt()? - v).abs() > 0.02 {
                return Err(Error::Refused("the vehicle did not take the selected dirt level"));
            }
            Ok(())
        })?,
        S_HEIGHT => crate::player_height::apply(g, v)?,
        S_DAMAGE_TAKEN => {
            let me = g.player()?;
            for k in [zrox::DamageType::BULLET, zrox::DamageType::MELEE] {
                me.set_damage_multiplier(k, v)?;
            }
        }
        S_CAM_FOV => {
            let id = FREECAM_ID.load(Relaxed);
            if id != u32::MAX {
                let _ = Camera::from_id(id as i32).set_fov(v);
            }
        }
        _ => {}
    }
    Ok(())
}

fn set_trainer_door(vehicle: &zrox::Vehicle<'_>, door: Door, open: bool, broken: bool) -> Result<()> {
    if broken || !open {
        vehicle.keep_door_open(door, false)?;
    }
    if broken {
        vehicle.break_door(door)
    } else {
        vehicle.set_door_position(door, open, false, open)?;
        if open {
            vehicle.keep_door_open(door, true)?;
        }
        Ok(())
    }
}

fn with_vehicle<T>(g: &Game<'_>, f: impl FnOnce(&zrox::Vehicle<'_>) -> Result<T>) -> Result<T> {
    match g.player()?.vehicle()? {
        Some(v) => f(&v),
        None => Err(Error::Refused("get in a vehicle first")),
    }
}

// -------------------------------------------------------------------------------------------------
// State shared with the per-frame watch.

/// Whether a screen filter is shown (for unloading).
static FILTER_ON: AtomicBool = AtomicBool::new(false);

/// The free camera's id while it exists (`u32::MAX`: none).
static FREECAM_ID: AtomicU32 = AtomicU32::new(u32::MAX);
const IGNORE_FLAGS: [u32; 6] = [7, 57, 96, 97, 113, 193];

struct GhostObserver {
    player: ScriptHandle,
    alpha: u8,
    police_ignored: bool,
    flags: [bool; IGNORE_FLAGS.len()],
    previous_freecam: bool,
}

impl GhostObserver {
    fn start(g: &Game<'_>) -> Result<Self> {
        let player = g.player()?;
        let mut saved = Self {
            player: player.handle()?,
            alpha: player.alpha()?,
            police_ignored: player.ignored_by_police()?,
            flags: [false; IGNORE_FLAGS.len()],
            previous_freecam: on(T_FREECAM),
        };
        for (flag, value) in IGNORE_FLAGS.into_iter().zip(&mut saved.flags) {
            *value = player.config_flag(flag)?;
        }
        let apply = (|| {
            player.set_alpha(0)?;
            player.set_ignored_by_police(true)?;
            for flag in IGNORE_FLAGS {
                player.set_config_flag(flag, true)?;
            }
            Ok(())
        })();
        if let Err(error) = apply {
            saved.restore(g);
            return Err(error);
        }
        set_on(T_FREECAM, true);
        Ok(saved)
    }

    fn restore(self, g: &Game<'_>) {
        if let Some(ped) = g.ped_from_handle(self.player) {
            if self.alpha == 255 {
                let _ = ped.reset_alpha();
            } else {
                let _ = ped.set_alpha(self.alpha);
            }
            for (flag, value) in IGNORE_FLAGS.into_iter().zip(self.flags) {
                let _ = ped.set_config_flag(flag, value);
            }
        }
        if let Ok(player) = g.player() {
            if player.handle().ok() == Some(self.player) {
                let _ = player.set_ignored_by_police(self.police_ignored);
            }
        }
        set_on(T_FREECAM, self.previous_freecam);
    }
}

#[derive(Default)]
struct Shared {
    /// Keyframes of the dolly path.
    keyframes: Vec<CameraView>,
    /// The dolly is playing: the segment it is on and when that started.
    dolly: Option<(usize, u64)>,
    /// Teleport the player to the free camera on the next frame.
    to_camera: bool,
    bodyguards: Vec<ScriptHandle>,
    attackers: Vec<ScriptHandle>,
    squad: Option<zrox::TaskId>,
    deleting_vehicle: bool,
    lighting: Option<(ScriptHandle, u8)>,
    paint: Option<(ScriptHandle, [[f32; 3]; 2])>,
    giving_weapons: bool,
    /// The screen filter loaded now, and its name; how many were made (each gets a new name).
    filter: Option<(zrox::DataFile, String)>,
    filter_gen: u32,
    /// The filter needs (re)building.
    filter_dirty: bool,
    ghost_observer: Option<GhostObserver>,
}

struct Underglow {
    target: ScriptHandle,
    options: [Vec<u32>; 3],
    last_part: [u32; 3],
    pending: Rc<Cell<u8>>,
    refresh: Rc<Cell<bool>>,
}

impl Underglow {
    fn new(target: ScriptHandle) -> Self {
        Self {
            target,
            options: Default::default(),
            last_part: [0; 3],
            pending: Rc::new(Cell::new(0)),
            refresh: Rc::new(Cell::new(false)),
        }
    }

    fn read_options(&mut self, vehicle: &zrox::Vehicle<'_>) -> Result<()> {
        for (index, (_, slot)) in UNDERGLOW_SLOTS.into_iter().enumerate() {
            self.options[index] = vehicle.shop_options(slot)?;
        }
        Ok(())
    }

    fn page(&self, g: &Game<'_>) -> Page {
        let player = g.player().ok();
        let vehicle = player.as_ref().and_then(|player| player.vehicle().ok().flatten())
            .filter(|vehicle| vehicle.handle().ok() == Some(self.target));
        let rows = UNDERGLOW_SLOTS.iter().enumerate().map(|(index, &(label, slot))| {
            let fitted = vehicle.as_ref().and_then(|vehicle| vehicle.shop_equipped(slot).ok()).unwrap_or(0);
            let options = &self.options[index];
            let selected = if fitted != 0 {
                fitted
            } else if options.contains(&self.last_part[index]) {
                self.last_part[index]
            } else {
                options.first().copied().unwrap_or(0)
            };
            let detail = if self.pending.get() & (1 << index) != 0 {
                "Applying".into()
            } else if vehicle.is_none() || fitted == 0 && options.is_empty() {
                "Unavailable".into()
            } else {
                crate::customization_labels::name(g, selected).unwrap_or_default()
            };
            let adjustable = vehicle.is_some() && options.len() > 1 && self.pending.get() & (1 << index) == 0;
            Row::toggle(label, fitted != 0).detail(detail)
                .with_horizontal_adjustment(adjustable)
                .description("D-pad Left / Right previews a mod-shop color when multiple colors are available.")
        }).collect();
        Page::new(P_UNDERGLOW, "Underglow Neon", rows)
    }

    fn set(&mut self, g: &Game<'_>, index: usize, enabled: bool, direction: Option<bool>) -> Result<()> {
        let Some(&(label, slot)) = UNDERGLOW_SLOTS.get(index) else { return Ok(()) };
        let bit = 1 << index;
        if self.pending.get() & bit != 0 {
            return Err(Error::Refused("wait for this underglow change to finish"));
        }
        let target = self.target;
        let expected = with_vehicle(g, |vehicle| {
            if vehicle.handle()? != target {
                return Err(Error::Refused("reopen Underglow Neon for this vehicle"));
            }
            let current = vehicle.shop_equipped(slot)?;
            if direction.is_none() && enabled == (current != 0) {
                return Ok(None);
            }
            if !enabled {
                vehicle.remove_custom_item(current)?;
                self.last_part[index] = current;
                return Ok(Some((0, current)));
            }
            let compatible = vehicle.shop_options(slot)?;
            let previous = self.last_part[index];
            let first = compatible.first().copied()
                .ok_or(Error::Refused("the mod shop has no underglow for this position on this vehicle"))?;
            let choice = match direction {
                Some(right) => {
                    let n = compatible.len();
                    let current = if current != 0 { current } else { previous };
                    let index = compatible.iter().position(|&part| part == current)
                        .map_or(if right { 0 } else { n - 1 }, |i| (i + if right { 1 } else { n - 1 }) % n);
                    compatible[index]
                }
                None if compatible.contains(&previous) => previous,
                None => first,
            };
            if choice == current {
                return Ok(None);
            }
            vehicle.add_custom_item(choice)?;
            Ok(Some((choice, current)))
        })?;
        let Some((expected, former)) = expected else { return Ok(()) };
        self.pending.set(self.pending.get() | bit);
        let pending = self.pending.clone();
        let refresh = self.refresh.clone();
        g.when(2_500, move |g| {
            g.vehicle_from_handle(target).is_none_or(|v| v.shop_equipped(slot).ok() == Some(expected))
        }, move |g, finished| {
            pending.set(pending.get() & !bit);
            refresh.set(true);
            if let Some(vehicle) = g.vehicle_from_handle(target).filter(|_| finished) {
                if expected != 0 && former != 0 && vehicle.has_custom_item(former)? {
                    vehicle.remove_custom_item(former)?;
                }
                let detail = crate::customization_labels::name(g, expected)
                    .unwrap_or_else(|| if enabled { "On".into() } else { "Off".into() });
                say(g, &format!("{label} Underglow · {detail}"));
                return Ok(());
            }
            say(g, &format!("The game could not change {label} Underglow"));
            Ok(())
        });
        Ok(())
    }
}

/// The extra menus' state.
pub struct Extras {
    shared: Rc<RefCell<Shared>>,
    started: bool,
    pick: usize,
    pick_parent: u32,
    height_choices: Vec<u32>,
    place_cat: usize,
    places: Vec<usize>,
    community_places: crate::locations::Places,
    bookmark: usize,
    ped_cat: usize,
    peds: Vec<usize>,
    squad_groups: Vec<(String, Vec<zrox::WeaponModel>)>,
    squad_group: usize,
    squad_weapon: Option<Weapon>,
    scenarios: crate::scenario_browser::Browser,
    slot: usize,
    clothes: Vec<usize>,
    inv_cat: usize,
    inv: Vec<usize>,
    outfits: Vec<usize>,
    outfit_preview: OutfitPreview,
    paint_target: Option<ScriptHandle>,
    underglow: Option<Underglow>,
    next_world_values: u64,
}

/// Ready-made outfits show on the character as they are highlighted; leaving the list without
/// choosing one puts the look from before back.
#[derive(Default)]
struct OutfitPreview {
    /// The look before the first preview (`None` while nothing is previewed).
    before: Option<Vec<zrox::appearance::Item>>,
    /// The highlighted row, and when the highlight got there.
    want: Option<usize>,
    since: u64,
    /// The outfit on now.
    shown: Option<u32>,
    /// Whether `shown` actually dressed the character (vs. not found / failed).
    shown_ok: bool,
}

/// How long the highlight rests on an outfit before it goes on (scrolling past doesn't dress).
const OUTFIT_PREVIEW_SETTLE_MS: u64 = 250;

impl Default for Extras {
    fn default() -> Self {
        Extras {
            shared: Rc::new(RefCell::new(Shared::default())),
            started: false,
            pick: 0,
            pick_parent: 0,
            height_choices: Vec::new(),
            place_cat: 0,
            places: Vec::new(),
            community_places: crate::locations::Places::default(),
            bookmark: 0,
            ped_cat: 0,
            peds: Vec::new(),
            squad_groups: Vec::new(),
            squad_group: 0,
            squad_weapon: None,
            scenarios: crate::scenario_browser::Browser::default(),
            slot: 0,
            clothes: Vec::new(),
            inv_cat: 0,
            inv: Vec::new(),
            outfits: Vec::new(),
            outfit_preview: OutfitPreview::default(),
            paint_target: None,
            underglow: None,
            next_world_values: 0,
        }
    }
}

// -------------------------------------------------------------------------------------------------
// Rows added to the trainer's own pages.

/// The main page rows this module owns: Teleport (row [`MAIN_TELEPORT`]) and Peds & bodyguards
/// (row [`MAIN_PEDS`]).
pub fn main_rows() -> [Row; 2] {
    [
        Row::submenu("Teleport").description("The waypoint, 152 places across the map, your own saved spots, the nearest vehicle."),
        Row::submenu("Peds & bodyguards").description("Spawn any of 1,000+ people or animals as bodyguards or attackers, give orders, arm or disarm people."),
    ]
}

/// The Weapons page's first row.
pub fn weapon_tools_row() -> Row {
    Row::submenu("Weapon tools").description("Give all weapons, refill, explosive and fire ammo, one-hit kills, fun guns, the gravity gun.")
}

fn player_rows() -> Vec<Row> {
    vec![
        Row::submenu("Abilities").description("Super jump, invisibility, ignored by everyone, seatbelt, body armour, height, and more."),
        Row::submenu("Animations & stances").description("113 animations (dances, emotes, sitting, fitness) and stances (hands up, crouch, prone)."),
        Row::submenu("Inventory items").description("241 items: medical, food, drinks, tools, valuables and more."),
    ]
}

fn vehicle_rows() -> Vec<Row> {
    vec![
        Row::toggle("Keep Vehicle Clean", on(T_KEEP_VEHICLE_CLEAN)).description("Clears dirt from your current vehicle as it builds up."),
        Row::submenu("Vehicle tools").description("Auto-repair, auto-flip, bulletproof tyres, fuel, tyre grip, fly mode, invisible, freeze."),
        Row::submenu("Lights & Dirt").description("Headlights, high beams, siren, dirt and turn signals."),
        Row::submenu("Doors").description("Open, shut or break off any door, the hood and the trunk."),
        Row::submenu("Autopilot").description("Let the car drive you to the waypoint, or just cruise."),
        Row::submenu("Stunts").description("Hop, reverse slam, sky launch, barrel kick, instant stop, horn boost."),
        Row::action("Delete current vehicle").description("Requests a normal exit and removes the vehicle when it is empty."),
    ]
}

fn world_rows() -> Vec<Row> {
    vec![
        Row::submenu("Water Menu").description("Sea level and ocean waves."),
        Row::submenu("Time & Physics").description("Time, day speed, game speed, gravity, traffic, rain, snow and wind."),
        Row::submenu("Chaos").description("Explode or launch nearby cars, riots, meteor shower, fireworks, orbital strike, force field."),
    ]
}

fn camera_rows() -> Vec<Row> {
    vec![
        Row::submenu("Free camera").description("Fly the camera anywhere while you stay put: photo mode, dolly shots, roll and field of view."),
        setting_row(S_CAM_VIEW),
        setting_row(S_GAME_FOV).with_horizontal_adjustment(true),
    ]
}

fn graphics_rows() -> Vec<Row> {
    vec![
        Row::submenu("Screen filters").detail(choice_name(S_FILTER)).description("Noir, cinematic, golden hour, Vice 80s neon, cyberpunk, VHS, drunk, night and thermal vision and more, with exposure, saturation and contrast."),
        setting_row(S_DETAIL),
    ]
}

/// Combines a new trainer page with the rows handled by this module.
pub fn with_rows(mut page: Page) -> Page {
    let (at, rows): (&[usize], Vec<Row>) = match page.id {
        PLAYER => (&PLAYER_AT, player_rows()),
        VEHICLE => (&VEHICLE_AT, vehicle_rows()),
        WORLD => (&WORLD_AT, world_rows()),
        CAMERA => (&[2, 3, 4, 5], camera_rows()),
        GRAPHICS => (&[0, 1], graphics_rows()),
        _ => return page,
    };
    let mut all = core::mem::take(&mut page.rows);
    for (&i, row) in at.iter().zip(rows) {
        all.insert(i, row);
    }
    page.set_rows(all);
    page
}

#[cfg(test)]
mod routing_tests {
    use super::*;

    #[test]
    fn vehicle_and_camera_rows_go_where_they_belong() {
        let lib: Vec<Row> = ["Repair & clean", "Spawn vehicle", "Flip upright", "Invincible vehicle", "No cosmetic damage",
            "More power", "Infinite Boost", "Never Fall", "Customization", "Vehicle Utilities", "Boost", "Remove Tracker", "Clone Key"]
            .iter().map(|l| Row::action(*l)).collect();
        let page = with_rows(Page::new(VEHICLE, "Vehicle", lib));
        let labels: Vec<_> = page.rows.iter().map(|row| row.label.as_str()).collect();
        assert_eq!(labels, ["Repair & clean", "Spawn vehicle", "Flip upright", "Invincible vehicle", "No cosmetic damage",
            "Keep Vehicle Clean", "More power", "Infinite Boost", "Never Fall", "Customization", "Vehicle tools", "Lights & Dirt",
            "Doors", "Autopilot", "Stunts", "Vehicle Utilities", "Boost", "Remove Tracker", "Clone Key", "Delete current vehicle"]);
        let camera = with_rows(Page::new(CAMERA, "Camera", vec![Row::toggle("Drift mode", false), Row::submenu("Drift mode settings")]));
        let labels: Vec<_> = camera.rows.iter().map(|row| row.label.as_str()).collect();
        assert_eq!(labels, ["Drift mode", "Drift mode settings", "Free camera", "Camera view", "Field of View"]);
    }

    #[test]
    fn every_setting_has_a_value() {
        for (i, s) in SETTINGS.iter().enumerate() {
            set_val(i, s.default);
            assert_eq!(val(i), s.default, "{}", s.label);
            let _ = choice_name(i);
        }
        assert_eq!(VALUES.len(), SETTINGS.len());
    }

    #[test]
    fn graphics_has_one_set_of_effects() {
        let page = with_rows(Page::new(GRAPHICS, "Graphics", vec![
            Row::submenu("Default Filters"),
        ]));
        let labels: Vec<_> = page.rows.iter().map(|row| row.label.as_str()).collect();
        assert_eq!(labels, ["Screen filters", "Detail distance", "Default Filters"]);
        assert!(FILTER_CHOICES.iter().any(|(n, _)| *n == "Night vision"));
        assert!(FILTER_CHOICES.iter().any(|(n, _)| *n == "Thermal vision"));
    }

    #[test]
    fn cleaning_and_weapon_effects_have_one_primary_page() {
        let abilities = Extras::abilities_page();
        assert_eq!(abilities.rows[ABILITIES_REGEN].label, "Health Regeneration");
        assert!(!abilities.rows.iter().any(|row| {
            ["Keep clean", "Wash off blood & dirt", "Explosive ammo", "Fire ammo", "Explosive melee"]
                .contains(&row.label.as_str())
        }));
        let tools = Extras::weapon_tools_page();
        let labels: Vec<_> = tools.rows.iter().map(|row| row.label.as_str()).collect();
        assert_eq!(&labels[WT_IMPACTS..=WT_SIZE], ["Enable Impact Effects", "Impact Effect", "Explosion Type", "Explosion Size"]);
        assert_eq!(labels.iter().filter(|&&label| label.starts_with("Start a Fire")).count(), 1);
        assert_eq!(labels[WT_FIRE], "Start a Fire Where I Am");
    }
}

// -------------------------------------------------------------------------------------------------
// Pages.

impl Extras {
    pub fn refresh_world_values(&mut self, g: &Game<'_>, menu: &mut Menu) {
        if let Some(page) = menu.page_mut().filter(|page| page.id == P_WORLD_MORE) {
            if g.now_ms() < self.next_world_values {
                return;
            }
            self.next_world_values = g.now_ms() + 200;
            let (hour, minute) = g.clock();
            let detail = format!("{hour:02}:{minute:02}");
            if page.rows[0].detail != detail {
                page.rows[0].detail = detail;
            }
            if let Some(rain) = page.rows.get_mut(TIME_RAIN) {
                let detail = choice_name(S_RAIN);
                if rain.detail != detail {
                    rain.detail = detail;
                }
            }
        } else if let Some(page) = menu.page_mut().filter(|page| page.id == P_PICK && self.pick == S_HOUR) {
            if g.now_ms() < self.next_world_values {
                return;
            }
            self.next_world_values = g.now_ms() + 200;
            let (hour, minute) = g.clock();
            let detail = format!("{hour:02}:{minute:02}");
            if let Some(first) = page.rows.first_mut() {
                if first.detail != detail {
                    first.detail = detail;
                }
            }
        } else {
            self.next_world_values = 0;
        }
    }

    /// Dresses the character in the highlighted ready-made outfit; puts the look from before back
    /// when the list is left without choosing one.
    pub fn refresh_outfit_preview(&mut self, g: &Game<'_>, menu: &Menu, state: crate::looks::EditState) {
        let p = &mut self.outfit_preview;
        let selected = menu.page().filter(|page| page.id == P_OUTFITS).map(|page| page.selected());
        let Some(row) = selected else {
            if let Some(items) = p.before.take() {
                if p.shown.take().is_some() && p.shown_ok {
                    if let Err(e) = crate::looks::restore(g, items, state) {
                        zrox::log!("outfit preview: couldn't put the look back ({e})");
                    }
                }
            }
            p.want = None;
            p.shown = None;
            p.shown_ok = false;
            return;
        };
        let now = g.now_ms();
        if p.want != Some(row) {
            p.want = Some(row);
            p.since = now;
        }
        let Some(&i) = self.outfits.get(row) else { return };
        let (hash, _, _) = md::OUTFITS[i];
        if p.shown == Some(hash) || now.saturating_sub(p.since) < OUTFIT_PREVIEW_SETTLE_MS || state.get().pending {
            return;
        }
        let Ok(me) = g.player() else { return };
        if p.before.is_none() {
            match crate::wardrobe_piece::worn(g, &me) {
                Ok(worn) if !worn.is_empty() => p.before = Some(worn),
                _ => return,
            }
        }
        if crate::character_swap::active_model(g).is_some() {
            g.request_ready_made_outfit(hash);
            match g.poll_ready_made_outfit(hash) {
                Err(zrox::character_swap::ReadyMadePoll::Pending) => return,
                Err(zrox::character_swap::ReadyMadePoll::NotFound) => {
                    p.shown = Some(hash);
                    p.shown_ok = false;
                    return;
                }
                Ok(items) => {
                    p.shown = Some(hash);
                    p.shown_ok = false;
                    let Some(base) = p.before.as_deref() else { return };
                    if let Ok((merged, added)) = crate::presets::merge_garments_onto(g, base, &items) {
                        if added > 0 {
                            crate::looks::quietly(&state);
                            if crate::looks::restore(g, merged, state).is_ok() {
                                p.shown_ok = true;
                            }
                        }
                    }
                    return;
                }
            }
        }
        // Shown either way: an outfit this character has none of isn't tried again and again.
        p.shown = Some(hash);
        p.shown_ok = me.wear_outfit(hash).unwrap_or(false);
    }

    pub fn refresh_underglow(&self, g: &Game<'_>, menu: &mut Menu) {
        if let Some(glow) = self.underglow.as_ref() {
            if glow.refresh.replace(false) {
                if let Some(page) = menu.open_page_mut(P_UNDERGLOW) {
                    page.set_rows(glow.page(g).rows);
                }
            }
        }
    }

    fn teleport_page(g: &Game<'_>) -> Page {
        let n = bookmark_count(g);
        Page::new(
            P_TELEPORT,
            "Teleport",
            with_vise(P_TELEPORT, vec![
                Row::action("Teleport to waypoint").description("Takes you (and your vehicle) to the waypoint on your map."),
                Row::toggle("Auto-teleport to waypoint", on(T_AUTO_WAYPOINT)).description("Takes you there the moment you place a waypoint."),
                Row::submenu("Places").description("152 places: gyms, chop shops, mod shops, clubs, safehouses, views, airports, islands, gun stores, landmarks."),
                Row::submenu("My saved spots").detail(format!("{n}")).description("Spots you saved, to come back to any time."),
                Row::action("Save this spot").description("Saves where you stand (and the way you face) to My saved spots."),
                Row::action("Into the nearest vehicle").description("Puts you in the driver's seat of the closest vehicle: an empty one within 60 m, else the nearest car (its driver is put out)."),
                Row::action("Show my coordinates").description("Shows where you are: X, Y, Z and heading."),
                Row::action("Teleport To Coordinates").description("Enter X, Y, and Z to move there."),
                Row::action("Enter Last Vehicle").description("Return to the driver's seat of your last vehicle."),
                Row::submenu("Community Locations").description("Search 1,414 community map locations."),
                Row::action("Undo Last Teleport").description("Returns you to where you were before your last recorded teleport."),
            ]),
        )
    }

    fn place_cats_page() -> Page {
        let rows = md::PLACE_CATEGORIES
            .iter()
            .enumerate()
            .map(|(i, c)| Row::submenu(*c).detail(format!("{}", md::PLACES.iter().filter(|p| p.0 as usize == i).count())))
            .collect();
        Page::new(P_PLACE_CATS, "Places", rows)
    }

    fn places_page(&mut self) -> Page {
        self.places = (0..md::PLACES.len()).filter(|&i| md::PLACES[i].0 as usize == self.place_cat).collect();
        let rows = self.places.iter().map(|&i| Row::action(md::PLACES[i].1).description(md::PLACES[i].5)).collect();
        Page::new(P_PLACES, md::PLACE_CATEGORIES[self.place_cat], rows)
    }

    fn bookmarks_page(g: &Game<'_>) -> Page {
        let rows: Vec<Row> = (1..=bookmark_count(g))
            .map(|n| match bookmark(g, n) {
                Some((name, p, _)) => Row::submenu(name).detail(format!("{:.0}, {:.0}", p.x, p.y)),
                None => Row::action("Unavailable Saved Spot"),
            })
            .collect();
        let mut page = Page::new(P_BOOKMARKS, "My saved spots", rows);
        if page.rows.is_empty() {
            page.rows.push(Row::action("Nothing saved yet").description("Use Save this spot on the Teleport page."));
        }
        page
    }

    fn bookmark_page(g: &Game<'_>, index: usize) -> Result<Page> {
        let (name, _, _) = bookmark(g, index).ok_or(Error::NotFound)?;
        Ok(Page::new(P_BOOKMARK, name, vec![
            Row::action("Go There"),
            Row::action("Rename"),
            Row::action("Overwrite").description("Saves where you stand now (and the way you face) over this spot."),
            Row::action("Delete"),
            Row::action("Move Up").detail(if index > 1 { "" } else { "First" }),
            Row::action("Move Down").detail(if index < bookmark_count(g) { "" } else { "Last" }),
            Row::action("Set As Waypoint"),
        ]))
    }

    fn peds_page(&self) -> Page {
        let (g_, a_) = {
            let s = self.shared.borrow();
            (s.bodyguards.len(), s.attackers.len())
        };
        let weapon = self.squad_weapon.map_or(String::from("Pistol (default)"), |w| md::weapon_name(w.hash()).map_or_else(|| format!("{:#010x}", w.hash()), String::from));
        Page::new(
            P_PEDS,
            "Peds & bodyguards",
            vec![
                Row::submenu("Spawn a person or animal").description("1,000+ named people, story characters and animals."),
                setting_row(S_ROLE),
                Row::submenu("Squad weapon").detail(weapon).description("The weapon bodyguards and attackers get."),
                Row::toggle("Bodyguards are invincible", on(T_GUARDS_INVINCIBLE)).description("Your bodyguards take no damage."),
                Row::action("Dismiss bodyguards").detail(format!("{g_} bodyguards")).description("Removes your bodyguards."),
                Row::action("Dismiss attackers").detail(format!("{a_} attackers")).description("Removes the attackers you spawned."),
                Row::action("Clone me as a bodyguard").description("A copy of your character who fights for you."),
                Row::action("Bodyguards: attack").detail(format!("{g_} bodyguards")).description("Your bodyguards attack the nearest attacker, or anyone hostile nearby."),
                Row::action("Bodyguards: follow me").description("Your bodyguards fall back in around you."),
                Row::action("Bodyguards: hold here").description("Your bodyguards stay where they are."),
                Row::action("Arm bodyguards").description("Gives every bodyguard the squad weapon."),
                Row::action("Disarm the nearest person").description("Takes the closest person's weapons."),
                Row::action("Disarm everyone nearby").description("Takes the weapons of everyone within 30 m."),
            ],
        )
    }

    fn ped_cats_page() -> Page {
        let rows = md::PED_CATEGORIES
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let name = match *c {
                    "Animal" => "Animals",
                    "Npc" => "People",
                    "Player" => "Story characters",
                    other => other,
                };
                Row::submenu(name).detail(format!("{}", md::PEDS.iter().filter(|p| p.1 as usize == i).count()))
            })
            .collect();
        Page::new(P_PED_CATS, "Spawn a person or animal", rows)
    }

    fn ped_list_rows(&mut self, query: &str) -> Vec<Row> {
        let q = query.trim().to_ascii_lowercase();
        let asset = Model::from_asset_name(query);
        self.peds = (0..md::PEDS.len())
            .filter(|&i| {
                let (hash, category, name) = md::PEDS[i];
                category as usize == self.ped_cat
                    && (q.is_empty() || name.to_ascii_lowercase().contains(&q)
                        || Some(Model::from_hash(hash)) == asset
                        || openvi_assets::model_name(Model::from_hash(hash)).is_some_and(|name| name.contains(&q))
                        || format!("{hash:016x}").starts_with(q.trim_start_matches("0x")))
            })
            .collect();
        self.peds.iter().map(|&i| {
            let (hash, _, name) = md::PEDS[i];
            Row::action(name).description(openvi_assets::model_name(Model::from_hash(hash)).unwrap_or(""))
        }).collect()
    }

    fn weapon_tools_page() -> Page {
        Page::new(
            P_WEAPON_TOOLS,
            "Weapon tools",
            vec![
                Row::action("Give All Weapons").description("Fills empty weapon slots without replacing anything you carry."),
                crate::vise_port::weapon_carry_row(),
                Row::action("Remove all weapons").description("Takes every weapon off you."),
                Row::action("Refill ammo").description("Fills the clip of the weapon in your hand and tops up its ammo."),
                Row::action("Fill All Owned Ammo Types").description("Tops up each ammo type used by weapons you carry."),
                Row::action("Remove All Ammo").description("Empties every weapon you carry."),
                Row::toggle("No Reload", on(T_NO_RELOAD))
                    .description("Keeps the current magazine full through the game's infinite clip setting."),
                Row::toggle("Enable Impact Effects", on(T_IMPACT_ON))
                    .description("Runs the selected Impact Effect when the game confirms a shot."),
                setting_row(S_GUN).with_horizontal_adjustment(true),
                Row::action("Explosion Type").detail(choice_name(S_EXPLOSION))
                    .with_slider((val(S_EXPLOSION).clamp(0.0, 80.0) * 1.25) as u8)
                    .description("Use D-pad Left or Right to change explosion type. Select for named types."),
                Row::action("Explosion Size").detail(format!("{:.1}×", val(S_IMPACT_SCALE)))
                    .with_slider(((val(S_IMPACT_SCALE).clamp(0.1, 10.0) - 0.1) * (100.0 / 9.9)) as u8)
                    .description("Use D-pad Left or Right to change the impact scale."),
                Row::toggle("Explosion Sound", !on(T_SILENT_IMPACTS)),
                Row::toggle("Explosive melee", on(T_EXPLOSIVE_MELEE)).description("Your punches explode."),
                Row::toggle("One-hit kills", crate::vise_port::one_hit()).description("Boosts only the damage you deal with bullets and melee attacks."),
                crate::vise_port::weapon_damage_row(),
                Row::toggle("Gravity gun", on(T_GRAVITY_GUN)).description("Aim and shoot to pick up a car, person or prop; it floats ahead while you aim. Shoot again to throw it, stop aiming to drop it."),
                setting_row(S_HOLD_DISTANCE),
                setting_row(S_LAUNCH_FORCE),
                Row::action("Start a Fire Where I Am").description("Starts a ground fire at your current position."),
                Row::action("Put out fires nearby").description("Puts out every fire within 30 m, you included."),
                Row::submenu("Ammu-Nation Snapshot").description("Record diagnostics from the game's attachment editor."),
            ],
        )
    }

    fn abilities_page() -> Page {
        Page::new(
            P_ABILITIES,
            "Abilities",
            vec![
                Row::toggle("Super jump", on(T_SUPER_JUMP)).description("Jump many times higher."),
                Row::toggle("Invisible", on(T_INVISIBLE)).description("Others can't see your character (you can't either)."),
                Row::toggle("Ignored by everyone", on(T_IGNORED)).description("Police and people don't react to you or your crimes."),
                Row::toggle("Seatbelt", on(T_SEATBELT)).description("You never fly out through the windscreen or get dragged out."),
                setting_row(S_HEIGHT),
                setting_row(S_DAMAGE_TAKEN),
                Row::action("Launch Player Up").description("Throws you 180 m up for a skydive."),
                Row::action("Trip").description("Knocks you over."),
                Row::submenu("Character flags").description("Never lose your hat, no knockouts, keep the engine running, stay armed, and more."),
                Row::submenu("Health Regeneration"),
            ],
        )
    }

    fn ped_flags_page(g: &Game<'_>) -> Page {
        let me = g.player().ok();
        let rows = PED_FLAGS
            .iter()
            .map(|(label, desc, flag, inverted)| {
                let v = me.as_ref().and_then(|m| m.config_flag(*flag).ok()).unwrap_or(false) != *inverted;
                Row::toggle(*label, v).description(*desc)
            })
            .collect();
        Page::new(P_PED_FLAGS, "Character flags", rows)
    }

    fn anims_page(&self) -> Page {
        let mut rows = vec![
            Row::action("Stop Animation").description("Stop the current animation and return to standing."),
            Row::toggle("Upper body only", on(T_ANIM_UPPER)).description("Animate the upper body only, so you can walk while animating."),
            Row::toggle("Hold the last pose", on(T_ANIM_HOLD)).description("Freezes on the last frame instead of ending."),
            self.scenarios.target_row(),
            Row::action("Hands up").description("Surrender pose."),
            Row::action("Cower").description("Duck and cover."),
            Row::action("Crouch"),
            Row::action("Low stealth"),
            Row::action("Alert stance"),
            Row::action("Prone"),
            Row::action("Use the nearest bench, wall or ATM").description("Sits, leans or uses whatever is closest."),
        ];
        self.scenarios.append_rows(&mut rows);
        Page::new(P_ANIMS, "Animations & Stances", rows)
    }

    fn clothing_page() -> Page {
        let mut rows = vec![setting_row(S_GENDER)];
        for (i, s) in md::SLOTS.iter().enumerate() {
            rows.push(
                Row::submenu(*s)
                    .detail(format!("{}", md::WARDROBE.iter().filter(|w| w.2 as usize == i).count()))
                    .description("Select a piece and you're wearing it (it takes the place of what you wear there)."),
            );
        }
        rows.push(Row::submenu("More pieces seen on people").description("Everything else people around you were seen wearing: face, makeup, body hair and pieces with no name."));
        Page::new(P_CLOTHING, "Clothes", rows)
    }

    /// Ready-made outfits for the character you play (and the ones for anyone), filtered by `query`.
    fn outfit_rows(&mut self, g: &Game<'_>, query: &str) -> Vec<Row> {
        // Jason: men's; Lucia: women's; Character-Swapped or anyone else: all.
        let swapped = crate::character_swap::active_model(g).is_some();
        let model = g.player().ok().and_then(|me| me.model().ok()).map(|m| m.hash());
        let gender = if swapped {
            None
        } else {
            match model {
                Some(0xFBF1_DAE4_1545_B75D) => Some(0u8),
                Some(0x6B13_B6B4_3F95_9856) => Some(1u8),
                _ => None,
            }
        };
        let q = query.to_lowercase();
        self.outfits = (0..md::OUTFITS.len())
            .filter(|&i| {
                let (_, sex, name) = md::OUTFITS[i];
                gender.map_or(true, |s| sex == s || sex == 2) && (q.is_empty() || name.to_lowercase().contains(&q))
            })
            .collect();
        self.outfits.iter().map(|&i| Row::action(md::OUTFITS[i].2).description("Puts this whole outfit on (it takes a moment to load).")).collect()
    }

    /// The clothing piece on row `row` of the open slot list.
    pub fn clothing_item(&self, row: usize) -> Option<zrox::appearance::Item> {
        self.clothes.get(row).map(|&i| zrox::appearance::Item { hash: md::WARDROBE[i].0, variant: 0 })
    }

    fn clothing_rows(&mut self, query: &str) -> Vec<Row> {
        let q = query.to_lowercase();
        let gender = val(S_GENDER) as u8;
        self.clothes = (0..md::WARDROBE.len())
            .filter(|&i| {
                let w = &md::WARDROBE[i];
                w.2 as usize == self.slot
                    && (gender == 0 || w.3 == 2 || w.3 + 1 == gender)
                    && (q.is_empty() || w.4.to_lowercase().contains(&q))
            })
            .collect();
        let _ = on(T_CLOTH_ALL);
        self.clothes
            .iter()
            .map(|&i| {
                let w = &md::WARDROBE[i];
                Row::action(w.4).detail(match w.3 {
                    0 => "M",
                    1 => "F",
                    _ => "",
                })
            })
            .collect()
    }

    fn inventory_page() -> Page {
        let mut rows = vec![setting_row(S_QUANTITY)];
        for (i, c) in md::ITEM_CATEGORIES.iter().enumerate() {
            rows.push(Row::submenu(*c).detail(format!("{}", md::ITEMS.iter().filter(|it| it.1 as usize == i).count())));
        }
        Page::new(P_INVENTORY, "Inventory items", rows)
    }

    fn inv_list_page(&mut self) -> Page {
        self.inv = (0..md::ITEMS.len()).filter(|&i| md::ITEMS[i].1 as usize == self.inv_cat).collect();
        let rows = self.inv.iter().map(|&i| Row::action(md::ITEMS[i].2).description(md::ITEMS[i].3)).collect();
        Page::new(P_INV_LIST, md::ITEM_CATEGORIES[self.inv_cat], rows)
    }

    fn veh_tools_page() -> Page {
        Page::new(
            P_VEH_TOOLS,
            "Vehicle tools",
            with_vise(P_VEH_TOOLS, reorder(
                vec![
                Row::action("Delete this vehicle").description("Gets you out and removes the vehicle you're in."),
                Row::toggle("Invisible vehicle", on(T_VEH_INVISIBLE)).description("Your vehicle can't be seen."),
                Row::toggle("Freeze vehicle", on(T_VEH_FREEZE)).description("Your vehicle stays exactly where it is."),
                Row::toggle("Auto-flip", on(T_AUTO_FLIP)).description("Puts your vehicle back on its wheels when it rolls over."),
                Row::toggle("Auto-repair", on(T_AUTO_REPAIR)).description("Keeps repairing the vehicle you're in."),
                Row::toggle("Bulletproof tyres", on(T_BULLETPROOF_TYRES)).description("Your tyres never burst."),
                Row::toggle("Drift tyres", on(T_LOW_GRIP)).description("Low-grip tyres for easy powerslides."),
                setting_row(S_GRIP),
                Row::toggle("Infinite fuel", on(T_INFINITE_FUEL)).description("The tank stays full."),
                Row::action("Refuel").description("Fills the tank now."),
                Row::toggle("Fly mode", on(T_FLY)).description("Fly your vehicle where the camera looks: gas to go, sprint for more. Lift off the gas to hover."),
                Row::action("Steal the nearest car").description("Puts you in the driver's seat of the closest car, driver or not."),
                Row::action("Launch the car I aim at").description("Throws the vehicle under your crosshair into the sky."),
                Row::action("Explode the car I aim at").description("Blows up the vehicle under your crosshair."),
            ],
                &VEH_TOOLS_ORDER,
            )),
        )
    }

    fn doors_page() -> Page {
        let mut rows = vec![
            Row::action("Open all"),
            Row::action("Shut all"),
            Row::action("Break off all").description("Breaks every door, the hood and the trunk off."),
        ];
        for d in DOOR_NAMES {
            rows.push(Row::action(format!("Open {d}")));
            rows.push(Row::action(format!("Shut {d}")));
        }
        Page::new(P_DOORS, "Doors", with_vise(P_DOORS, rows))
    }

    pub fn is_underglow_page(&self, id: u32) -> bool {
        id == P_UNDERGLOW
    }

    pub fn open_underglow(&mut self, g: &Game<'_>, menu: &mut Menu) -> Result<()> {
        with_vehicle(g, |vehicle| {
            let target = vehicle.handle()?;
            if self.underglow.as_ref().is_none_or(|glow| glow.target != target) {
                self.underglow = Some(Underglow::new(target));
            }
            let glow = self.underglow.as_mut().unwrap();
            glow.read_options(vehicle)?;
            menu.push(glow.page(g));
            Ok(())
        })
    }

    fn disable_keep_vehicle_clean(g: &Game<'_>, menu: &mut Menu) -> Result<()> {
        if on(T_KEEP_VEHICLE_CLEAN) {
            set_on(T_KEEP_VEHICLE_CLEAN, false);
            save_switches(g)?;
            if let Some(row) = menu.open_page_mut(VEHICLE).and_then(|page| page.rows.get_mut(VEHICLE_KEEP_CLEAN)) {
                *row = vehicle_rows().remove(0);
            }
        }
        Ok(())
    }

    fn looks_page() -> Page {
        Page::new(
            P_LOOKS,
            "Lights & Dirt",
            vec![
                Row::toggle("Headlights", on(T_HEADLIGHTS)),
                Row::toggle("High Beams", on(T_HIGH_BEAMS)),
                Row::toggle("Siren & Emergency Lights", on(T_SIREN)).description("For vehicles that have them."),
                Row::submenu("Dirt").detail(choice_name(S_DIRT)).description("How dirty the vehicle is, the color of the dirt, and rainbow dirt."),
                Row::submenu("Turn Signals & Hazards").description("Left, right, hazards or off."),
            ],
        )
    }

    fn dirt_page() -> Page {
        Page::new(
            P_DIRT,
            "Dirt",
            vec![
                setting_row(S_DIRT),
                Row::submenu("Dirt Color").description("The color of the dirt on the vehicle."),
                Row::toggle("Rainbow Dirt", on(T_RAINBOW_PAINT)).description("The dirt cycles through every color."),
            ],
        )
    }

    fn colours_page(page: u32, title: &str) -> Page {
        Page::new(page, title, COLOURS.iter().map(|(name, _)| Row::action(*name)).collect())
    }

    fn autopilot_page() -> Page {
        Page::new(
            P_AUTOPILOT,
            "Autopilot",
            vec![
                Row::action("Drive to the waypoint").description("You take your hands off: the car drives you to the map waypoint."),
                Row::action("Cruise around").description("The car drives around on its own."),
                Row::action("Stop").description("Takes back the wheel."),
                setting_row(S_AUTOPILOT_SPEED),
            ],
        )
    }

    fn stunts_page() -> Page {
        Page::new(
            P_STUNTS,
            "Stunts",
            vec![
                Row::action("Hop").description("A quick jump."),
                Row::action("Reverse slam").description("Slams it backwards."),
                Row::action("Launch Vehicle Up").description("Throws the vehicle high into the sky."),
                Row::action("Barrel kick").description("Kicks it sideways and up for a roll."),
                Row::action("Instant stop").description("Stops dead."),
                Row::toggle("Horn boost", on(T_HORN_BOOST)).description("Hold the horn for a forward boost."),
            ],
        )
    }

    fn world_more_page(g: &Game<'_>) -> Page {
        let (hour, minute) = g.clock();
        Page::new(
            P_WORLD_MORE,
            "Time & Physics",
            with_vise(P_WORLD_MORE, vec![
                Row::submenu("Time").detail(format!("{hour:02}:{minute:02}"))
                    .with_horizontal_adjustment(true)
                    .description("Left and right: an hour back or ahead. Select: set a custom Hour:Minute time or pick a preset hour."),
                Row::toggle("Freeze Time", g.is_clock_frozen()),
                setting_row(S_CLOCK_SPEED),
                setting_row(S_GAME_SPEED),
                setting_row(S_GRAVITY),
                setting_row(S_TRAFFIC),
                setting_row(S_RAIN),
                setting_row(S_SNOW),
                Row::submenu("Wind Controls"),
            ]),
        )
    }

    fn water_page() -> Page {
        Page::new(P_WATER, "Water Menu", vec![setting_row(S_WATER), setting_row(S_WAVES)])
    }

    fn chaos_page() -> Page {
        Page::new(
            P_CHAOS,
            "Chaos",
            with_vise(P_CHAOS, vec![
                Row::action("Explode nearby cars").description("Every car within 65 m except yours."),
                Row::action("Launch nearby cars").description("Throws every car within 60 m into the air."),
                Row::action("Freeze nearby cars").description("Traffic within 60 m stops dead where it is."),
                Row::action("Unfreeze nearby cars"),
                Row::action("Remove nearby cars").description("Clears the cars within 80 m (not yours)."),
                Row::action("Remove nearby props").description("Clears loose props within 50 m."),
                Row::action("Orbital strike where I aim").description("A column of explosions comes down on your crosshair."),
                Row::action("Ground slam").description("A shockwave throws cars and people away from you."),
                Row::action("Fireworks").description("Six fireworks over your head."),
                Row::toggle("Meteor shower", on(T_METEORS)).description("Fireballs keep falling around you (not on you)."),
                Row::toggle("Force field", on(T_FORCEFIELD)).description("Pushes people and cars away from you."),
            ]),
        )
    }

    fn freecam_page(&self) -> Page {
        let keys = self.shared.borrow().keyframes.len();
        Page::new(
            P_FREECAM,
            "Free camera",
            vec![
                Row::toggle("Free camera", on(T_FREECAM)).description("Close the menu and fly: left stick (WASD) moves, right stick (mouse) looks, jump up, crouch down, sprint 4x. You stay frozen where you are."),
                setting_row(S_CAM_SPEED),
                setting_row(S_CAM_FOV),
                setting_row(S_CAM_ROLL),
                Row::toggle("Slow the world while flying", on(T_FREECAM_SLOW)).description("The world runs at a tenth of its speed for photos."),
                Row::action("Teleport me here").description("Takes you to the free camera."),
                Row::action("Dolly: add keyframe").detail(format!("{keys}")).description("Records the free camera's view as the next point of a smooth camera path."),
                Row::action("Dolly: play").description("Glides the camera through the keyframes."),
                Row::toggle("Dolly: loop", on(T_DOLLY_LOOP)).description("Keeps going round from the last keyframe to the first."),
                setting_row(S_DOLLY_SECONDS),
                Row::action("Dolly: stop & clear").description("Stops the path and clears its keyframes."),
                Row::toggle("Ghost Observer", self.shared.borrow().ghost_observer.is_some())
                    .description("Free camera with your character frozen, invisible, and ignored."),
            ],
        )
    }

    fn filters_page() -> Page {
        Page::new(
            P_FILTERS,
            "Screen filters",
            vec![
                setting_row(S_FILTER),
                setting_row(S_FILTER_STRENGTH),
                setting_row(S_EXPOSURE),
                setting_row(S_SATURATION),
                setting_row(S_CONTRAST),
                Row::action("Filters off").description("Takes the filter and the adjustments off."),
            ],
        )
    }

    fn height_page(&mut self, g: &Game<'_>) -> Result<Page> {
        let (min, max, default) = crate::player_height::range(g)?;
        self.height_choices = core::iter::once(0).chain((min..=max).filter(|height| height % 5 == 0 && *height != default)).collect();
        let current = val(S_HEIGHT);
        let rows = self.height_choices.iter().map(|&height| {
            let label = if height == 0 { format!("Game Default · {default} cm") } else { format!("{height} cm") };
            Row::action(label).detail(if height as f32 == current { "Equipped" } else { "" })
                .description("Changes visual scale. Ground contact can vary with the model and animation.")
        }).collect();
        Ok(Page::new(P_HEIGHT, "Height", rows))
    }

    fn pick_page(&mut self, i: usize, parent: u32) -> Page {
        self.pick = i;
        self.pick_parent = parent;
        let s = &SETTINGS[i];
        let v = val(i);
        let mut rows = Vec::with_capacity(s.options.len() + 1);
        if i == S_HOUR {
            rows.push(
                Row::action("Set Custom Time")
                    .detail("HH:MM")
                    .description("Enter a custom time in 24-hour Hour:Minute format (e.g. 08:30, 14:45, or 23:00)."),
            );
        }
        rows.extend(
            s.options
                .iter()
                .map(|(n, o)| Row::action(*n).detail(if (o - v).abs() < 1e-4 { "now" } else { "" })),
        );
        if i == S_RAIN {
            rows.push(Row::action("Custom Rain Level").description("Enter a rain amount from zero to one."));
        }
        Page::new(P_PICK, s.label, rows)
    }

    /// The page `id` built afresh (for after a change).
    fn rebuild(&mut self, g: &Game<'_>, id: u32) -> Option<Page> {
        Some(match id {
            P_TELEPORT => Self::teleport_page(g),
            P_BOOKMARKS => Self::bookmarks_page(g),
            P_PEDS => self.peds_page(),
            P_WEAPON_TOOLS => Self::weapon_tools_page(),
            P_ABILITIES => Self::abilities_page(),
            P_ANIMS => self.anims_page(),
            P_CLOTHING => Self::clothing_page(),
            P_INVENTORY => Self::inventory_page(),
            P_VEH_TOOLS => Self::veh_tools_page(),
            P_LOOKS => Self::looks_page(),
            P_DIRT => Self::dirt_page(),
            P_UNDERGLOW => self.underglow.as_ref()?.page(g),
            P_AUTOPILOT => Self::autopilot_page(),
            P_STUNTS => Self::stunts_page(),
            P_WORLD_MORE => Self::world_more_page(g),
            P_WATER => Self::water_page(),
            P_CHAOS => Self::chaos_page(),
            P_FREECAM => self.freecam_page(),
            P_FILTERS => Self::filters_page(),
            _ => return None,
        })
    }

    /// Redraws the top page's rows (after a change), when it is one of this module's or one it
    /// decorates.
    /// Rebuilds page `id` wherever it is in the menu (a page under the current one too), so it is
    /// up to date when the player goes back to it.
    fn refresh_open(&mut self, g: &Game<'_>, menu: &mut Menu, id: u32) {
        if menu.page().is_some_and(|p| p.id == id) {
            self.refresh(g, menu);
            return;
        }
        if matches!(id, CAMERA | GRAPHICS) {
            if let Some(p) = menu.open_page_mut(id) {
                let own = if id == CAMERA { CAMERA_OWN } else { GRAPHICS_OWN };
                let fresh = if id == CAMERA { camera_rows() } else { graphics_rows() };
                if p.rows.len() >= own + fresh.len() {
                    for (k, row) in fresh.into_iter().enumerate() {
                        p.rows[own + k] = row;
                    }
                }
            }
            return;
        }
        if menu.open_page_mut(id).is_none() {
            return;
        }
        if let Some(fresh) = self.rebuild(g, id) {
            if let Some(p) = menu.open_page_mut(id) {
                p.set_rows(fresh.rows);
            }
        }
    }

    fn refresh(&mut self, g: &Game<'_>, menu: &mut Menu) {
        let Some(id) = menu.page().map(|p| p.id) else { return };
        let rows = match id {
            CAMERA | GRAPHICS => {
                if let Some(p) = menu.page_mut() {
                    let own = if id == CAMERA { CAMERA_OWN } else { GRAPHICS_OWN };
                    let fresh = if id == CAMERA { camera_rows() } else { graphics_rows() };
                    // The page's own rows after these (e.g. Graphics > Default Filters) stay.
                    let tail: Vec<Row> = p.rows.iter().skip(own + fresh.len()).cloned().collect();
                    let mut rows = p.rows.clone();
                    rows.truncate(own);
                    rows.extend(fresh);
                    rows.extend(tail);
                    p.set_rows(rows);
                }
                return;
            }
            _ => match self.rebuild(g, id) {
                Some(p) => p.rows,
                None => return,
            },
        };
        if let Some(p) = menu.page_mut() {
            p.set_rows(rows);
        }
    }
}

// -------------------------------------------------------------------------------------------------
// Tables.

/// Character flags: (label, description, flag, shown on when the flag is off).
const PED_FLAGS: [(&str, &str, u32, bool); 12] = [
    ("Keep the engine running when you get out", "Getaway-ready: the engine stays on.", 72, false),
    ("Stay armed", "Your weapon stays out instead of being put away.", 108, false),
    ("No melee knockouts", "You can't be knocked out in a fight.", 242, false),
    ("Never lose your hat or glasses", "Hits and falls don't knock them off.", 310, true),
    ("Stealth walk", "Always move in a stealthy crouch.", 123, false),
    ("Floating ragdoll", "When you ragdoll, you float.", 477, false),
    ("Never drown", "Breathe underwater forever.", 211, true),
    ("Can't be shot in vehicles", "Bullets don't reach you while you're inside a vehicle.", 216, true),
    ("Fast reloads", "No sluggish reloads.", 424, false),
    ("Can't witness crimes", "You don't count as a witness.", 113, false),
    // From the VISE menu.
    ("No critical hits", "Headshots and critical hits do no extra damage to you.", 209, false),
    ("Don't slide into the driver's seat", "As a passenger you stay in your seat when the driver's seat is free.", 51, false),
];

const DOOR_NAMES: [&str; 6] = ["front left door", "front right door", "rear left door", "rear right door", "hood", "trunk"];

const COLOURS: [(&str, (u8, u8, u8)); 14] = [
    ("Electric cyan", (0, 230, 255)),
    ("Hot pink", (255, 20, 147)),
    ("Sunset orange", (255, 110, 30)),
    ("Engine blue", (20, 70, 255)),
    ("Mint green", (60, 255, 170)),
    ("Lime", (150, 255, 0)),
    ("Golden yellow", (255, 200, 0)),
    ("Crimson red", (220, 10, 30)),
    ("Royal purple", (120, 40, 220)),
    ("Pure white", (255, 255, 255)),
    ("Obsidian black", (8, 8, 10)),
    ("Silver", (175, 180, 185)),
    ("Racing green", (0, 80, 40)),
    ("Midnight blue", (10, 20, 60)),
];

// -------------------------------------------------------------------------------------------------
// Bookmarks (`bm.count`, `bm.<n>` = `name|x|y|z|heading`).

fn bookmark_count(g: &Game<'_>) -> usize {
    g.store().get("bm.count").and_then(|v| v.parse().ok()).unwrap_or(0)
}

fn bookmark(g: &Game<'_>, n: usize) -> Option<(String, Vec3, f32)> {
    let v = g.store().get(&format!("bm.{n}"))?;
    let mut p = v.split('|');
    let name = String::from(p.next()?);
    let mut f = p.filter_map(|x| x.parse::<f32>().ok());
    Some((name, Vec3::new(f.next()?, f.next()?, f.next()?), f.next().unwrap_or(0.0)))
}

fn save_bookmark(g: &Game<'_>) -> Result<String> {
    let me = g.player()?;
    let n = bookmark_count(g) + 1;
    let name = format!("Spot {n}");
    add_bookmark(g, &name, me.position()?, me.heading()?)?;
    Ok(name)
}

/// Adds a saved spot at the end of My saved spots.
pub(crate) fn add_bookmark(g: &Game<'_>, name: &str, p: Vec3, heading: f32) -> Result<()> {
    let n = bookmark_count(g) + 1;
    let name: String = name.chars().filter(|&c| c != '|' && !c.is_control()).take(48).collect();
    g.store().set(&format!("bm.{n}"), format!("{name}|{}|{}|{}|{}", p.x, p.y, p.z, heading))?;
    g.store().set("bm.count", n)?;
    Ok(())
}

fn delete_bookmark(g: &Game<'_>, n: usize) -> Result<()> {
    let count = bookmark_count(g);
    for k in n..count {
        match g.store().get(&format!("bm.{}", k + 1)) {
            Some(v) => g.store().set(&format!("bm.{k}"), v)?,
            None => {}
        }
    }
    let _ = g.store().remove(&format!("bm.{count}"));
    g.store().set("bm.count", count.saturating_sub(1))?;
    Ok(())
}

fn move_bookmark(g: &Game<'_>, index: usize, up: bool) -> Result<usize> {
    let target = if up { index.saturating_sub(1) } else { index.saturating_add(1) };
    if target == 0 || target > bookmark_count(g) {
        return Ok(index);
    }
    let store = g.store();
    let a = format!("bm.{index}");
    let b = format!("bm.{target}");
    let a_value = store.get(&a).ok_or(Error::NotFound)?;
    let b_value = store.get(&b).ok_or(Error::NotFound)?;
    store.set(&a, b_value)?;
    store.set(&b, a_value)?;
    Ok(target)
}

// -------------------------------------------------------------------------------------------------
// Actions.

/// Takes the player (and the vehicle they're in) to `at`.
pub(crate) fn warp(g: &Game<'_>, at: Vec3, heading: Option<f32>) -> Result<()> {
    let _ = g.request_collision_at(at);
    let me = g.player()?;
    match me.vehicle()? {
        Some(v) => {
            v.entity().set_position(at)?;
            if let Some(h) = heading {
                let _ = v.entity().set_heading(h);
            }
            let _ = v.entity().set_velocity(Vec3::new(0.0, 0.0, 0.0));
        }
        None => {
            me.teleport(at)?;
            if let Some(h) = heading {
                let _ = me.set_heading(h);
            }
        }
    }
    me.cancel_ground_teleport();
    Ok(())
}

static NO_RELOAD_PED: zrox::host::Mutex<Option<ScriptHandle>> = zrox::host::Mutex::new(None);

fn no_reload(ped: ScriptHandle, enabled: bool) -> bool {
    let mut args = zrox::__private::rt::command::Args::new();
    args.handle(ped).bool(enabled);
    zrox::core_plugin::call_native_hash(0x4943_58BE_0455_E1F9, &args).is_some()
}

/// The stock camera ray and synchronous probe used for confirmed bullet impacts.
fn impact_camera() -> Result<(Vec3, Vec3)> {
    use zrox::__private::rt::command::Args;
    let call = zrox::core_plugin::call_native_hash;
    let Some(origin) = call(0xF467_A691_A6AC_DFDF, &Args::new()).map(|r| r.vec3()) else {
        return Err(Error::Refused("gameplay camera coordinates are unavailable"));
    };
    let mut args = Args::new();
    args.i32(2);
    let Some(rot) = call(0xA7D6_A859_FDAD_2D4A, &args).map(|r| r.vec3()) else {
        return Err(Error::Refused("gameplay camera rotation is unavailable"));
    };
    Ok((origin, rot))
}

fn impact_direction(rot: Vec3, degrees: bool) -> Vec3 {
    let angle = |value: f32| if degrees { value.to_radians() } else { value };
    zrox::look_direction(Rotation { pitch: angle(rot.x), roll: angle(rot.y), yaw: angle(rot.z) })
}

#[derive(Default)]
struct ImpactCameraUnits {
    degree_votes: u32,
    radian_votes: u32,
    degrees: Option<bool>,
}

impl ImpactCameraUnits {
    fn observe(&mut self, ped: &zrox::Ped<'_>) -> Result<()> {
        use zrox::__private::rt::command::Args;
        if self.degrees.is_some() || !zrox::core_plugin::call_native_hash(0xB7CB_1BED_799F_158E, &Args::new())
            .is_some_and(|result| result.bool()) {
            return Ok(());
        }
        let (origin, rotation) = impact_camera()?;
        let offset = ped.position()? + Vec3::new(0.0, 0.0, 0.4) - origin;
        let length = offset.length();
        let toward_player = if length > 1e-5 { offset * length.recip() } else { Vec3::new(0.0, 1.0, 0.0) };
        let degrees = impact_direction(rotation, true).dot(toward_player);
        let radians = impact_direction(rotation, false).dot(toward_player);
        if (degrees - radians).abs() < 0.4 {
            return Ok(());
        }
        if degrees > 0.8 && degrees > radians {
            self.degree_votes += 1;
        }
        if radians > 0.8 && radians > degrees {
            self.radian_votes += 1;
        }
        if self.degree_votes >= 12 && self.degree_votes > self.radian_votes * 4 {
            self.degrees = Some(true);
        }
        if self.radian_votes >= 12 && self.radian_votes > self.degree_votes * 4 {
            self.degrees = Some(false);
        }
        Ok(())
    }
}

fn impact_trace<'g>(
    g: &'g Game<'_>, ped: ScriptHandle, degrees: bool,
) -> Result<Option<(Vec3, Option<zrox::Entity<'g>>, Vec3)>> {
    use zrox::__private::rt::command::Args;
    let call = zrox::core_plugin::call_native_hash;
    let (origin, rotation) = impact_camera()?;
    let direction = impact_direction(rotation, degrees);
    let mut args = Args::new();
    args.vec3(origin).vec3(origin + direction * 1000.0).i32(-1).handle(ped).i32(7);
    let Some(probe) = call(0x5CE1_AA79_C886_F927, &args).map(|r| r.i32()).filter(|&id| id > 0) else {
        return Ok(None);
    };
    #[repr(align(16))]
    struct Output([u64; 2]);
    let mut hit = Output([0; 2]);
    let mut end = Output([0; 2]);
    let mut normal = Output([0; 2]);
    let mut entity = Output([0; 2]);
    let mut args = Args::new();
    args.i32(probe).ptr(hit.0.as_mut_ptr()).ptr(end.0.as_mut_ptr())
        .ptr(normal.0.as_mut_ptr()).ptr(entity.0.as_mut_ptr()).bool(false);
    if !call(0xAEF7_04E2_1217_5383, &args).is_some_and(|r| r.i32() == 2) || hit.0[0] & 0xff == 0 {
        return Ok(None);
    }
    let point = Vec3::new(f32::from_bits(end.0[0] as u32), f32::from_bits((end.0[0] >> 32) as u32),
        f32::from_bits(end.0[1] as u32));
    let handle = zrox::__private::rt::command::Handle(entity.0);
    Ok(Some((point, g.entity_from_handle(handle).ok(), origin)))
}

fn impact_explosion(at: Vec3, kind: u32, scale: f32, sound: bool) -> Result<()> {
    let mut args = zrox::__private::rt::command::Args::new();
    args.vec3(at).u32(kind).f32(scale).bool(sound).bool(false).f32(1.0);
    zrox::core_plugin::call_native_hash(0x6256_DACF_8290_A709, &args)
        .map(|_| ()).ok_or(Error::Refused("the native explosion command is unavailable"))
}

fn start_impact_fire(at: Vec3) -> Result<()> {
    let mut args = zrox::__private::rt::command::Args::new();
    args.vec3(at).f32(25.0).u64(0).f32(1.0).i32(0);
    match zrox::core_plugin::call_native_hash(0xFBAF_C777_947C_9E81, &args) {
        Some(result) if result.i32() >= 0 => Ok(()),
        _ => Err(Error::Refused("the game couldn't start a fire here")),
    }
}

fn carry_slot(group: &str) -> Option<usize> {
    match group {
        "Pistol" | "Revolver" | "Stun gun" => Some(0),
        "Rifle" | "Shotgun" | "SMG" | "Sniper" | "Machine gun" | "Launcher" | "Heavy" => Some(1),
        "Melee" => Some(2),
        "Thrown" => Some(3),
        _ => None,
    }
}

fn give_available_weapons(g: &Game<'_>, shared: &Rc<RefCell<Shared>>) -> Result<()> {
    if shared.borrow().giving_weapons {
        return Ok(());
    }
    let player = g.player()?;
    let target = player.handle()?;
    let mut room = [2u8, 2, 1, 1];
    let mut choices: Vec<_> = g.weapons().into_iter().filter_map(|entry| {
        carry_slot(&entry.group).map(|slot| (slot, entry.weapon))
    }).collect();
    choices.retain(|&(slot, weapon)| {
        if player.has_weapon(weapon).unwrap_or(true) {
            room[slot] = room[slot].saturating_sub(1);
            false
        } else {
            true
        }
    });
    let mut pending: Option<(usize, Weapon, u64)> = None;
    let mut weapons = choices.into_iter();
    let mut added = 0;
    let state = Rc::clone(shared);
    state.borrow_mut().giving_weapons = true;
    g.every(100, move |g| {
        if !state.borrow().giving_weapons {
            return Ok(Flow::Stop);
        }
        let Ok(player) = g.player() else {
            state.borrow_mut().giving_weapons = false;
            return Ok(Flow::Stop);
        };
        if player.handle().ok() != Some(target) {
            state.borrow_mut().giving_weapons = false;
            return Ok(Flow::Stop);
        }
        if let Some((slot, weapon, deadline)) = pending {
            if player.has_weapon(weapon).unwrap_or(false) {
                room[slot] = room[slot].saturating_sub(1);
                added += 1;
            } else if g.now_ms() < deadline {
                return Ok(Flow::Continue);
            } else {
                room[slot] = 0;
            }
        }
        for (slot, weapon) in weapons.by_ref() {
            if room[slot] != 0 && player.can_take_weapon(weapon).unwrap_or(false)
                && player.put_weapon_in_inventory(weapon, 250).is_ok() {
                pending = Some((slot, weapon, g.now_ms() + 1_500));
                return Ok(Flow::Continue);
            }
        }
        state.borrow_mut().giving_weapons = false;
        say(g, &format!("Added {added} weapons to free slots"));
        Ok(Flow::Stop)
    });
    Ok(())
}

/// Where the gameplay camera looks: its position and the unit direction.
fn aim(g: &Game<'_>) -> (Vec3, Vec3) {
    let v = g.gameplay_camera();
    (v.position, zrox::look_direction(v.rotation))
}

/// What the crosshair is on: the hit point and entity, up to `range` metres.
fn aimed<'g>(g: &'g Game<'_>, range: f32) -> Result<Option<(Vec3, Option<zrox::Entity<'g>>)>> {
    let me = g.player()?;
    let (from, dir) = aim(g);
    let ignore = me.vehicle()?.map(|v| v.entity()).unwrap_or_else(|| me.entity());
    Ok(g.raycast(from + dir * 1.5, from + dir * range, zrox::query::Hits::EVERYTHING, Some(&ignore))?.map(|h| (h.position, h.entity)))
}

/// Everyone within `radius`, except the player and their bodyguards.
fn others<'g>(g: &'g Game<'_>, radius: f32, keep: &[ScriptHandle]) -> Vec<zrox::Ped<'g>> {
    let Ok(me) = g.player() else { return Vec::new() };
    g.nearby_peds(radius)
        .unwrap_or_default()
        .into_iter()
        .filter(|p| p.address() != me.address() && !p.handle().is_ok_and(|h| keep.contains(&h)))
        .collect()
}

fn hsv(h: f32) -> (u8, u8, u8) {
    let h = (h - libm::floorf(h)) * 6.0;
    let i = h as i32;
    let f = h - i as f32;
    let (q, t) = (1.0 - f, f);
    let (r, g_, b) = match i {
        0 => (1.0, t, 0.0),
        1 => (q, 1.0, 0.0),
        2 => (0.0, 1.0, t),
        3 => (0.0, q, 1.0),
        4 => (t, 0.0, 1.0),
        _ => (1.0, 0.0, q),
    };
    ((r * 255.0) as u8, (g_ * 255.0) as u8, (b * 255.0) as u8)
}

fn body_color(rgb: (u8, u8, u8)) -> [[f32; 3]; 2] {
    [[rgb.0, rgb.1, rgb.2].map(|channel| f32::from(channel) / 255.0); 2]
}

fn explode(g: &Game<'_>, at: Vec3, kind: u32) {
    let _ = g.add_explosion(at, kind, 1.0, true, false, 1.0);
}

/// Gives `ped` the squad weapon.
fn arm(g: &Game<'_>, ped: &zrox::Ped<'_>, weapon: Option<Weapon>) -> Result<()> {
    g.give_weapon(ped, weapon.unwrap_or_else(|| Weapon::from_name("Pistol")), 500)
}

impl Extras {
    /// Spawns person `i` of the catalog in the chosen role, once its model has loaded.
    fn spawn_person(&mut self, g: &Game<'_>, i: usize) -> Result<()> {
        let (hash, _, name) = md::PEDS[i];
        spawn_role(g, &self.shared, Model::from_hash(hash), name, val(S_ROLE) as u32, self.squad_weapon)
    }
}

fn spawn_role(
    g: &Game<'_>, shared: &Rc<RefCell<Shared>>, model: Model, name: &'static str, role: u32, weapon: Option<Weapon>,
) -> Result<()> {
    let shared = shared.clone();
    let me = g.player()?;
    crate::model_changer::spawn_dressed(g, model, me.ahead(3.0)?, me.heading()? + core::f32::consts::PI, move |g, result| {
        let handle = match result {
            Ok(handle) => handle,
            Err(error) => {
                say(g, &format!("Couldn't spawn {name} ({error})"));
                return Ok(());
            }
        };
        let ped = g.ped_from_handle(handle).ok_or(Error::EntityGone)?;
        if let Err(error) = finish_spawn_role(g, &shared, ped, handle, role, weapon) {
            let _ = ped.entity().delete();
            return Err(error);
        }
        say(g, &format!("Spawned {name}"));
        Ok(())
    })
}

fn finish_spawn_role(
    g: &Game<'_>, shared: &Rc<RefCell<Shared>>, ped: zrox::Ped<'_>, h: ScriptHandle, role: u32, weapon: Option<Weapon>,
) -> Result<()> {
    ped.entity().set_visible(true)?;
    let _ = ped.entity().reset_alpha();
    if role != 1 {
        let _ = ped.clear_tasks();
        let _ = ped.set_relationship_group(zrox::RelationshipGroup::PLAYER);
        let mut args = zrox::commands::Args::new();
        args.handle(h).bool(true);
        let _ = zrox::core_plugin::call_native_hash(0x9268_240B_6075_56B2, &args);
    }
    match role {
        0 => {
            if ped.is_human().unwrap_or(false) {
                let _ = arm(g, &ped, weapon);
            }
            if on(T_GUARDS_INVINCIBLE) {
                for kind in zrox::DamageType::all() {
                    let _ = ped.set_damage_multiplier(kind, 0.0);
                }
            }
            shared.borrow_mut().bodyguards.push(h);
            restart_squad(g, shared);
        }
        1 => {
            let hates = zrox::RelationshipGroup::from_name("HATES_PLAYER");
            if g.has_relationship_group(hates) {
                let _ = ped.set_relationship_group(hates);
            }
            if ped.is_human().unwrap_or(false) {
                let _ = arm(g, &ped, weapon);
            }
            let _ = ped.fight(&*g.player()?);
            shared.borrow_mut().attackers.push(h);
        }
        _ => { let _ = ped.stand_still(None); }
    }
    Ok(())
}

fn guard_target<'g>(g: &'g Game<'_>, leader: ScriptHandle, guards: &[ScriptHandle], attackers: &[ScriptHandle]) -> Option<zrox::Ped<'g>> {
    for candidate in others(g, 30.0, guards).into_iter().take(18) {
        if !candidate.is_alive() { continue; }
        let Ok(handle) = candidate.handle() else { continue };
        let combat = |source, target| {
            let mut args = zrox::commands::Args::new();
            args.handle(source).handle(target);
            zrox::core_plugin::call_native_hash(0x9959_D871_B7A6_0E03, &args).is_some_and(|r| r.bool())
        };
        let damaged = |victim, attacker| {
            let mut args = zrox::commands::Args::new();
            args.handle(victim).handle(attacker).i32(0).f32(3.0);
            zrox::core_plugin::call_native_hash(0xA82B_4234_B92E_EF97, &args).is_some_and(|r| r.bool())
        };
        if attackers.contains(&handle) || combat(handle, leader) || combat(leader, handle)
            || damaged(handle, leader) || damaged(leader, handle)
        {
            return Some(candidate);
        }
    }
    None
}

/// Follow the actual player, and fight only a confirmed opponent. Task replacement is
/// throttled so guard animations and animal locomotion can finish.
fn restart_squad(g: &Game<'_>, shared: &Rc<RefCell<Shared>>) {
    let mut s = shared.borrow_mut();
    if let Some(t) = s.squad.take() {
        g.cancel(t);
    }
    s.bodyguards.retain(|&h| g.ped_from_handle(h).is_some_and(|p| p.is_alive()));
    if s.bodyguards.is_empty() { return; }
    let shared = shared.clone();
    let mut last_target = None;
    let mut target_until = 0;
    let mut next_scan = 0;
    s.squad = Some(g.every(250, move |g| {
        let _perf = g.profile("peds.bodyguards");
        let Ok(leader) = g.player() else { return Ok(Flow::Continue) };
        let leader_handle = leader.handle()?;
        let at = leader.position()?;
        let (guards, attackers) = {
            let state = shared.borrow();
            (state.bodyguards.clone(), state.attackers.clone())
        };
        if guards.is_empty() { return Ok(Flow::Stop); }
        let now = g.now_ms();
        if now >= next_scan {
            next_scan = now + 500;
            if let Some(handle) = guard_target(g, leader_handle, &guards, &attackers).and_then(|p| p.handle().ok()) {
                last_target = Some(handle);
                target_until = now + 4_000;
            }
        }
        let target = last_target.filter(|h| *h != leader_handle && !guards.contains(h) && now < target_until)
            .and_then(|h| g.ped_from_handle(h))
            .filter(|p| p.is_alive() && p.position().is_ok_and(|pos| pos.distance(at) < 45.0));
        let vehicle = leader.vehicle()?;
        for (index, handle) in guards.into_iter().take(15).enumerate() {
            let Some(ped) = g.ped_from_handle(handle).filter(|p| p.is_alive()) else { continue };
            let active = |kind| ped.task_of(kind).is_ok_and(|task| task.status(g).is_active());
            if let Some(car) = &vehicle {
                if ped.is_human().unwrap_or(false) && (index as u32) < car.passenger_seats().unwrap_or(0) {
                    if !ped.vehicle().ok().flatten().is_some_and(|current| current.address() == car.address())
                        && !active(zrox::TaskKind::ENTER_VEHICLE)
                    {
                        let _ = ped.enter_vehicle(car, zrox::Seat::Passenger(index as u8), zrox::Gait::Run, Some(10_000));
                    }
                    continue;
                }
            } else if let Ok(Some(car)) = ped.vehicle() {
                if !active(zrox::TaskKind::LEAVE_VEHICLE) {
                    let _ = ped.leave_vehicle(&car);
                }
                continue;
            }
            if let Some(target) = &target {
                if !active(zrox::TaskKind::FIGHT) {
                    let _ = ped.fight(target);
                }
                continue;
            }
            let distance = ped.position().map_or(0.0, |position| position.distance(at));
            let row = (index / 2) as f32;
            let side = if index % 2 == 0 { -1.0 } else { 1.0 };
            if distance > 4.5 + row * 0.65 {
                if !active(zrox::TaskKind::FOLLOW) {
                    let offset = Vec3::new(side * (1.0 + row * 0.4), -2.0 - row * 0.75, 0.0);
                    let _ = ped.follow(&leader.entity(), offset, zrox::Gait::Run, None);
                }
            } else if !active(zrox::TaskKind::STAND_STILL) {
                let _ = ped.stand_still(None);
            }
        }
        Ok(Flow::Continue)
    }));
}

/// The player, or the nearest person with "On the nearest person" on.
fn target_ped<'g>(g: &'g Game<'_>) -> Result<zrox::Ped<'g>> {
    if on(T_ANIM_NPC) {
        others(g, 25.0, &[]).into_iter().next().ok_or(Error::Refused("nobody within 25 m"))
    } else {
        Ok(*g.player()?)
    }
}

// -------------------------------------------------------------------------------------------------
// Events.

impl Extras {
    pub fn refresh_animations(&mut self, g: &Game<'_>, menu: &mut Menu) {
        self.scenarios.refresh(g, menu);
    }

    /// Handles `event` if it belongs to this module; true when handled.
    pub fn stop_rainbow_paint(&mut self) {
        self.shared.borrow_mut().paint = None;
        set_on(T_RAINBOW_PAINT, false);
    }

    pub fn restore_temporary_effects(&self) -> impl Fn(&Game<'_>) + use<> {
        let shared = self.shared.clone();
        move |g| {
            if let Some(ghost) = shared.borrow_mut().ghost_observer.take() {
                ghost.restore(g);
            }
            if let Some((handle, original)) = shared.borrow_mut().paint.take() {
                if let Some(vehicle) = g.vehicle_from_handle(handle) {
                    let _ = vehicle.set_body_paint(original);
                }
            }
            set_on(T_RAINBOW_PAINT, false);
        }
    }

    pub fn event(&mut self, g: &Game<'_>, menu: &mut Menu, event: &Event, outfit_edit: &crate::looks::EditState) -> Result<bool> {
        if self.scenarios.event(P_ANIMS, g, menu, event)? {
            set_on(T_ANIM_NPC, self.scenarios.target() != 0);
            if let Some(page) = menu.page_mut().filter(|page| page.id == P_ANIMS) {
                page.set_rows(self.anims_page().rows);
            }
            return Ok(true);
        }
        if self.community_places.event(g, menu, event)? {
            return Ok(true);
        }
        self.start(g);
        let r = self.handle(g, menu, event, outfit_edit);
        match r {
            Ok(true) => {
                if !matches!(event, Event::Selected { page: P_PICK, .. }) {
                    self.refresh(g, menu);
                }
                Ok(true)
            }
            Ok(false) => Ok(false),
            Err(e) => {
                self.refresh(g, menu);
                Err(e)
            }
        }
    }

    fn handle(&mut self, g: &Game<'_>, menu: &mut Menu, event: &Event, outfit_edit: &crate::looks::EditState) -> Result<bool> {
        match *event {
            Event::Selected { page: MAIN, row: MAIN_TELEPORT } => menu.push(Self::teleport_page(g)),
            Event::Selected { page: MAIN, row: MAIN_PEDS } => menu.push(self.peds_page()),
            Event::Selected { page: WEAPONS, row: 0 } => menu.push(Self::weapon_tools_page()),
            // Rows on the trainer's own pages.
            Event::Selected { page: PLAYER, row } if PLAYER_AT.contains(&row) => match row {
                17 => menu.push(Self::abilities_page()),
                18 => menu.push(self.anims_page()),
                _ => menu.push(Self::inventory_page()),
            },
            Event::Toggled { page: VEHICLE, row: VEHICLE_KEEP_CLEAN, on: value } => {
                if value {
                    let _ = with_vehicle(g, |vehicle| vehicle.set_dirt(0.0));
                    set_val(S_DIRT, 0.0);
                }
                set_on(T_KEEP_VEHICLE_CLEAN, value);
                say(g, &format!("Keep Vehicle Clean: {}", yes(value)));
            }
            Event::Selected { page: VEHICLE, row } if VEHICLE_AT.contains(&row) && row != VEHICLE_KEEP_CLEAN => match row {
                10 => menu.push(Self::veh_tools_page()),
                11 => {
                    with_vehicle(g, |vehicle| {
                        let target = vehicle.handle()?;
                        let mut state = self.shared.borrow_mut();
                        if state.lighting.is_none_or(|(handle, _)| handle != target) {
                            state.lighting = Some((target, 0));
                        }
                        let lights = vehicle.headlight_channels()?.unwrap_or_default();
                        set_on(T_HEADLIGHTS, lights[0]);
                        set_on(T_HIGH_BEAMS, lights[1]);
                        set_on(T_SIREN, vehicle.siren_requested()?.unwrap_or(false));
                        if let Ok(dirt) = vehicle.dirt() {
                            set_val(S_DIRT, dirt);
                        }
                        Ok(())
                    })?;
                    menu.push(Self::looks_page());
                }
                12 => menu.push(Self::doors_page()),
                13 => menu.push(Self::autopilot_page()),
                14 => menu.push(Self::stunts_page()),
                // Delete current vehicle: Vehicle tools' delete.
                _ => self.vehicle_action(g, menu, 0)?,
            },
            Event::Selected { page: WORLD, row } if WORLD_AT.contains(&row) => match row {
                1 => menu.push(Self::water_page()),
                2 => menu.push(Self::world_more_page(g)),
                _ => menu.push(Self::chaos_page()),
            },
            Event::Selected { page: CAMERA, row } if row == CAMERA_OWN => menu.push(self.freecam_page()),
            Event::Selected { page: CAMERA, row } if row == CAMERA_OWN + 1 => menu.push(self.pick_page(S_CAM_VIEW, CAMERA)),
            Event::Selected { page: CAMERA, row } if row == CAMERA_OWN + 2 => menu.push(self.pick_page(S_GAME_FOV, CAMERA)),
            Event::Adjust { page: CAMERA, right }
                if menu.page().is_some_and(|p| p.selected() == CAMERA_OWN + 2) =>
            {
                let setting = &SETTINGS[S_GAME_FOV];
                let options = setting.options;
                let now = options.iter().position(|(_, v)| (v - val(S_GAME_FOV)).abs() < 1e-4).unwrap_or(2);
                let next = if right { (now + 1).min(options.len() - 1) } else { now.saturating_sub(1) };
                let (name, v) = options[next];
                set_val(S_GAME_FOV, v);
                g.store().set(&format!("mx.{}", setting.key), v)?;
                self.refresh_open(g, menu, CAMERA);
                say(g, &format!("{}: {name}", setting.label));
            }
            Event::Selected { page: GRAPHICS, row } if row == GRAPHICS_OWN => menu.push(Self::filters_page()),
            Event::Selected { page: P_FILTERS, row } => match row {
                0..=4 => menu.push(self.pick_page([S_FILTER, S_FILTER_STRENGTH, S_EXPOSURE, S_SATURATION, S_CONTRAST][row], P_FILTERS)),
                _ => {
                    for i in [S_FILTER, S_EXPOSURE, S_SATURATION, S_CONTRAST] {
                        set_val(i, SETTINGS[i].default);
                        let _ = g.store().remove(&format!("mx.{}", SETTINGS[i].key));
                    }
                    apply_vision(g);
                    self.shared.borrow_mut().filter_dirty = true;
                    say(g, "Screen filters off");
                }
            },
            Event::Selected { page: GRAPHICS, row } if row == GRAPHICS_OWN + 1 => menu.push(self.pick_page(S_DETAIL, GRAPHICS)),

            Event::Selected { page: P_HEIGHT, row } => {
                if let Some(&height) = self.height_choices.get(row) {
                    let height = height as f32;
                    crate::player_height::apply(g, height)?;
                    set_val(S_HEIGHT, height);
                    g.store().set("mx.height", height)?;
                    let rows = self.height_page(g)?.rows;
                    if let Some(page) = menu.page_mut() {
                        page.set_rows(rows);
                    }
                    self.refresh_open(g, menu, P_ABILITIES);
                }
            }
            // Pick pages.
            Event::Selected { page: P_PICK, row } => {
                let i = self.pick;
                if i == S_HOUR && row == 0 {
                    let (cur_h, cur_m) = g.clock();
                    let initial = format!("{cur_h:02}:{cur_m:02}");
                    g.ask_text("Set Custom Time (24h HH:MM, e.g. 14:30)", &initial, |g, input| {
                        let Some(raw) = input else { return Ok(()) };
                        let trimmed = raw.trim();
                        let parsed = trimmed.split_once(':').and_then(|(h_str, m_str)| {
                            let h: u32 = h_str.trim().parse().ok()?;
                            let m: u32 = m_str.trim().parse().ok()?;
                            (h < 24 && m < 60).then_some((h, m))
                        });
                        let Some((hour, minute)) = parsed else {
                            say(g, "Invalid format — enter 24-hour Hour:Minute (e.g. 08:30 or 21:45)");
                            return Ok(());
                        };
                        g.set_clock(hour, minute)?;
                        set_val(S_HOUR, hour as f32 + minute as f32 / 60.0);
                        say(g, &format!("Time set to {hour:02}:{minute:02}"));
                        Ok(())
                    })?;
                    menu.close();
                    return Ok(true);
                }
                if i == S_RAIN && row == SETTINGS[i].options.len() {
                    g.ask_text("Rain Level (0–1)", &choice_name(i), |g, input| {
                        let Some(value) = input else { return Ok(()) };
                        let Some(level) = value.trim().parse::<f32>().ok().filter(|level| level.is_finite()) else {
                            say(g, "Enter a finite rain level");
                            return Ok(());
                        };
                        let level = level.clamp(0.0, 1.0);
                        apply_rain(g, level)?;
                        set_val(S_RAIN, level);
                        say(g, &format!("Rain level set to {level:.2}"));
                        Ok(())
                    })?;
                    menu.close();
                    return Ok(true);
                }
                let opt_idx = if i == S_HOUR { row.saturating_sub(1) } else { row };
                let Some(&(name, v)) = SETTINGS[i].options.get(opt_idx) else { return Ok(true) };
                let previous = val(i);
                set_val(i, v);
                if let Err(error) = apply_setting(g, i) {
                    set_val(i, previous);
                    return Err(error);
                }
                if !WORLD_SETTINGS.contains(&i) {
                    g.store().set(&format!("mx.{}", SETTINGS[i].key), v)?;
                }
                if i == S_DIRT {
                    Self::disable_keep_vehicle_clean(g, menu)?;
                }
                // Stay on the choices (the new one marked now), and update the page under them.
                let parent = self.pick_parent;
                let rows = self.pick_page(i, parent).rows;
                if let Some(page) = menu.page_mut() {
                    page.set_rows(rows);
                }
                self.refresh_open(g, menu, parent);
                if (S_FILTER..=S_CONTRAST).contains(&i) {
                    self.shared.borrow_mut().filter_dirty = true;
                }
                if i == S_FILTER {
                    apply_vision(g);
                }
                say(g, &format!("{}: {name}", SETTINGS[i].label));
            }

            // Teleport.
            Event::Selected { page: P_TELEPORT, row } => match row {
                0 => crate::locations::record(g, || g.player()?.teleport_to_waypoint())?,
                2 => menu.push(Self::place_cats_page()),
                3 => menu.push(Self::bookmarks_page(g)),
                4 => {
                    let name = save_bookmark(g)?;
                    say(g, &format!("Saved as {name}"));
                }
                5 => {
                    let me = g.player()?;
                    let free = g
                        .nearby_vehicles(60.0)?
                        .into_iter()
                        .find(|v| v.is_seat_free(zrox::Seat::Driver).unwrap_or(false));
                    match free {
                        Some(v) => me.put_in_vehicle(&v, zrox::Seat::Driver)?,
                        // None empty: the nearest car, its driver put out (what Vehicle tools'
                        // "Steal the nearest car" did).
                        None => self.vehicle_action(g, menu, 11)?,
                    }
                }
                6 => {
                    let me = g.player()?;
                    let p = me.position()?;
                    let h = me.heading()?.to_degrees();
                    zrox::log!("coordinates: {:.2}, {:.2}, {:.2}, heading {h:.1}", p.x, p.y, p.z);
                    say(g, &format!("X {:.1}  Y {:.1}  Z {:.1}  Heading {h:.0}\u{b0}", p.x, p.y, p.z));
                }
                7 => crate::quick::teleport_prompt(g, menu)?,
                8 => crate::quick::enter_last_vehicle(g)?,
                9 => menu.push(self.community_places.page(g)),
                10 => {
                    crate::locations::undo(g)?;
                    say(g, "Returned To Previous Position");
                }
                _ => {}
            },
            Event::Toggled { page: P_TELEPORT, row: 1, on: v } => set_on(T_AUTO_WAYPOINT, v),
            Event::Selected { page: P_PLACE_CATS, row } => {
                self.place_cat = row.min(md::PLACE_CATEGORIES.len() - 1);
                let p = self.places_page();
                menu.push(p);
            }
            Event::Selected { page: P_PLACES, row } => {
                if let Some(&i) = self.places.get(row) {
                    let (_, name, x, y, z, _) = md::PLACES[i];
                    crate::locations::record(g, || warp(g, Vec3::new(x, y, z), None))?;
                    say(g, name);
                }
            }
            Event::Selected { page: P_BOOKMARKS, row } => {
                if bookmark(g, row + 1).is_some() {
                    self.bookmark = row + 1;
                    menu.push(Self::bookmark_page(g, self.bookmark)?);
                }
            }
            Event::Selected { page: P_BOOKMARK, row } => {
                if row == 0 {
                    if let Some((_, p, h)) = bookmark(g, self.bookmark) {
                        crate::locations::record(g, || warp(g, p, Some(h)))?;
                    }
                } else if row == 1 {
                    let n = self.bookmark;
                    let (name, _, _) = bookmark(g, n).ok_or(Error::NotFound)?;
                    let old = name.clone();
                    g.ask_text("Rename Saved Spot", &name, move |g, input| {
                        let Some(input) = input else { return Ok(()) };
                        let name = input.trim();
                        if name.is_empty() || name.chars().count() > 60 || name.contains('|') || name.chars().any(char::is_control) {
                            return Err(Error::InvalidArgument("enter a name of 1 to 60 characters without a vertical bar"));
                        }
                        let (_, p, heading) = bookmark(g, n).ok_or(Error::NotFound)?;
                        g.store().set(&format!("bm.{n}"), format!("{name}|{}|{}|{}|{heading}", p.x, p.y, p.z))?;
                        g.relabel_menu(&old, name);
                        say(g, "Saved spot renamed");
                        Ok(())
                    })?;
                    menu.close();
                } else if row == 2 {
                    let n = self.bookmark;
                    let (name, _, _) = bookmark(g, n).ok_or(Error::NotFound)?;
                    let me = g.player()?;
                    let p = me.position()?;
                    g.store().set(&format!("bm.{n}"), format!("{name}|{}|{}|{}|{}", p.x, p.y, p.z, me.heading()?))?;
                    say(g, &format!("Overwrote {name} with where you stand"));
                } else if row == 3 {
                    delete_bookmark(g, self.bookmark)?;
                    menu.pop();
                    self.refresh(g, menu);
                    say(g, "Deleted");
                } else if row == 4 || row == 5 {
                    let target = move_bookmark(g, self.bookmark, row == 4)?;
                    if target != self.bookmark {
                        self.bookmark = target;
                        menu.pop();
                        self.refresh(g, menu);
                        menu.push(Self::bookmark_page(g, target)?);
                    }
                } else if row == 6 {
                    let (_, position, _) = bookmark(g, self.bookmark).ok_or(Error::NotFound)?;
                    g.set_waypoint(position)?;
                    say(g, "Waypoint set to saved spot");
                }
            }

            // Peds & bodyguards.
            Event::Selected { page: P_PEDS, row } => self.peds_action(g, menu, row)?,
            Event::Toggled { page: P_PEDS, row: 3, on: v } => {
                set_on(T_GUARDS_INVINCIBLE, v);
                for ped in self.shared.borrow().bodyguards.iter().filter_map(|&h| g.ped_from_handle(h)) {
                    for kind in zrox::DamageType::all() {
                        let _ = ped.set_damage_multiplier(kind, if v { 0.0 } else { 1.0 });
                    }
                }
            }
            Event::Selected { page: P_PED_CATS, row } => {
                self.ped_cat = row.min(md::PED_CATEGORIES.len() - 1);
                let rows = self.ped_list_rows("");
                menu.push(Page::new(P_PED_LIST, "Spawn", rows).with_search());
            }
            Event::Search { page: P_PED_LIST, ref text } => {
                let rows = self.ped_list_rows(text);
                if let Some(p) = menu.page_mut() {
                    p.set_rows(rows);
                }
            }
            Event::Selected { page: P_PED_LIST, row } => {
                if let Some(&i) = self.peds.get(row) {
                    self.spawn_person(g, i)?;
                }
            }
            Event::Selected { page: P_SQUAD_CATEGORY, row } => {
                self.squad_group = row;
                if let Some((title, weapons)) = self.squad_groups.get(row) {
                    let rows = weapons.iter().map(|w| Row::action(w.label())
                        .detail(if self.squad_weapon == Some(w.weapon) { "Selected" } else { "" })).collect();
                    menu.push(Page::new(P_SQUAD_WEAPON, title.clone(), rows));
                }
            }
            Event::Selected { page: P_SQUAD_WEAPON, row } => {
                if let Some(weapon) = self.highlighted_squad_weapon(P_SQUAD_WEAPON, row) {
                    let label = weapon.label();
                    self.squad_weapon = Some(weapon.weapon);
                    if let Some(page) = menu.page_mut() {
                        for (index, entry) in page.rows.iter_mut().enumerate() {
                            entry.detail = if index == row { "Selected" } else { "" }.into();
                        }
                    }
                    say(g, &format!("Squad weapon: {label}"));
                    self.refresh_open(g, menu, P_PEDS);
                }
            }

            // Weapons.
            Event::Selected { page: P_WEAPON_TOOLS, row } => match row {
                WT_GRANT => give_available_weapons(g, &self.shared)?,
                WT_REMOVE => {
                    self.shared.borrow_mut().giving_weapons = false;
                    g.player()?.remove_all_weapons()?;
                    say(g, "Weapons removed");
                }
                WT_REFILL => {
                    crate::quick::refill_held(g)?;
                    say(g, "Ammo refilled");
                }
                WT_REFILL_ALL => say(g, &format!("{} ammo types refilled", crate::quick::refill_all(g)?)),
                WT_EFFECT => menu.push(self.pick_page(S_GUN, P_WEAPON_TOOLS)),
                WT_EXPLOSION => menu.push(self.pick_page(S_EXPLOSION, P_WEAPON_TOOLS)),
                WT_DISTANCE => menu.push(self.pick_page(S_HOLD_DISTANCE, P_WEAPON_TOOLS)),
                WT_FORCE => menu.push(self.pick_page(S_LAUNCH_FORCE, P_WEAPON_TOOLS)),
                WT_ATTACHMENTS => menu.push(crate::shop_capture::page()),
                WT_FIRE => {
                    let me = g.player()?;
                    let at = me.position()?;
                    let from = at + Vec3::new(0.0, 0.0, 1.0);
                    let to = at - Vec3::new(0.0, 0.0, 3.0);
                    let ground = g.raycast(from, to, zrox::query::Hits::MAP, Some(&me.entity()))
                        .ok().flatten().map_or(at, |hit| hit.position);
                    start_impact_fire(ground)?;
                }
                WT_REMOVE_AMMO => {
                    let mut args = zrox::__private::rt::command::Args::new();
                    args.handle(g.player()?.handle()?);
                    if zrox::core_plugin::call_native_hash(0x1434_4DEB_E47C_3F21, &args).is_none() {
                        return Err(Error::Refused("this game profile couldn't remove the ammo"));
                    }
                }
                WT_EXTINGUISH => {
                    let me = g.player()?;
                    let n = g.extinguish_fires_in_range(me.position()?, 30.0)?;
                    let _ = me.extinguish();
                    say(g, &format!("Put out {n} fires"));
                }
                _ => {}
            },
            Event::Toggled { page: P_WEAPON_TOOLS, row, on: v } => match row {
                WT_ONE_HIT => {
                    crate::vise_port::set_one_hit(g, v)?;
                    set_on(T_ONE_HIT, v);
                }
                WT_GRAVITY => set_on(T_GRAVITY_GUN, v),
                WT_MELEE => set_on(T_EXPLOSIVE_MELEE, v),
                WT_SOUND => set_on(T_SILENT_IMPACTS, !v),
                WT_NO_RELOAD => set_on(T_NO_RELOAD, v),
                WT_IMPACTS => set_on(T_IMPACT_ON, v),
                _ => {}
            },
            Event::Adjust { page: P_WEAPON_TOOLS, right } if menu.page().is_some_and(|p| p.selected() == WT_EFFECT) => {
                let value = val(S_GUN);
                let index = GUNS.iter().position(|(_, option)| *option == value).unwrap_or(0);
                let next = (index + if right { 1 } else { GUNS.len() - 1 }) % GUNS.len();
                set_val(S_GUN, GUNS[next].1);
                g.store().set(&format!("mx.{}", SETTINGS[S_GUN].key), GUNS[next].1)?;
                if let Some(page) = menu.page_mut() {
                    page.set_rows(Self::weapon_tools_page().rows);
                }
            },

            Event::Adjust { page: P_WEAPON_TOOLS, right } => {
                let direction = if right { 1.0 } else { -1.0 };
                let (setting, next) = match menu.page().map(|p| p.selected()) {
                    Some(WT_EXPLOSION) => (S_EXPLOSION, (val(S_EXPLOSION) + direction).clamp(0.0, 80.0)),
                    Some(WT_SIZE) => (S_IMPACT_SCALE, (val(S_IMPACT_SCALE) + 0.1 * direction).clamp(0.1, 10.0)),
                    _ => return Ok(false),
                };
                set_val(setting, next);
                g.store().set(&format!("mx.{}", SETTINGS[setting].key), next)?;
                if let Some(page) = menu.page_mut() {
                    page.set_rows(Self::weapon_tools_page().rows);
                }
            }

            // Player.
            Event::Selected { page: P_ABILITIES, row } => {
                let me = g.player()?;
                match row {
                    4 => menu.push(self.height_page(g)?),
                    5 => menu.push(self.pick_page(S_DAMAGE_TAKEN, P_ABILITIES)),
                    6 => {
                        let p = me.position()?;
                        warp(g, p + Vec3::new(0.0, 0.0, 180.0), None)?;
                        let f = zrox::look_direction(g.gameplay_camera().rotation);
                        let _ = me.set_velocity(Vec3::new(f.x * 10.0, f.y * 10.0, 0.0));
                    }
                    7 => {
                        let f = zrox::look_direction(g.gameplay_camera().rotation);
                        me.set_velocity(Vec3::new(f.x * 4.0, f.y * 4.0, 3.0))?;
                    }
                    8 => menu.push(Self::ped_flags_page(g)),
                    _ => {}
                }
            }
            Event::Toggled { page: P_ABILITIES, row, on: v } => {
                let me = g.player()?;
                match row {
                    0 => set_on(T_SUPER_JUMP, v),
                    1 => {
                        set_on(T_INVISIBLE, v);
                        if v {
                            me.set_alpha(0)?;
                        } else {
                            me.reset_alpha()?;
                        }
                    }
                    2 => {
                        set_on(T_IGNORED, v);
                        let _ = me.set_ignored_by_police(v);
                        for f in IGNORE_FLAGS {
                            let _ = me.set_config_flag(f, v);
                        }
                    }
                    3 => {
                        set_on(T_SEATBELT, v);
                        for (f, x) in [(3, v), (21, !v), (37, !v), (90, v), (125, v), (32, !v)] {
                            let _ = me.set_config_flag(f, x);
                        }
                    }
                    _ => {}
                }
            }
            Event::Toggled { page: P_PED_FLAGS, row, on: v } => {
                if let Some(&(_, _, flag, inverted)) = PED_FLAGS.get(row) {
                    g.player()?.set_config_flag(flag, v != inverted)?;
                    if flag == 211 {
                        let _ = g.player()?.set_config_flag(213, v != inverted);
                    }
                }
            }
            Event::Selected { page: P_ANIMS, row } => self.anims_action(g, row)?,
            Event::Toggled { page: P_ANIMS, row, on: v } => match row {
                1 => set_on(T_ANIM_UPPER, v),
                2 => set_on(T_ANIM_HOLD, v),
                _ => {}
            },
            Event::Selected { page: P_CLOTHING, row: 0 } => menu.push(self.pick_page(S_GENDER, P_CLOTHING)),
            // The trainer's own wardrobe, and putting a piece on, are the trainer's.
            Event::Selected { page: P_CLOTHING, row: CLOTHING_SEEN_ROW } | Event::Selected { page: P_CLOTHING_LIST, .. } => return Ok(false),
            Event::Selected { page: P_CLOTHING, row } => {
                self.slot = (row - 1).min(md::SLOTS.len() - 1);
                let rows = self.clothing_rows("");
                menu.push(Page::new(P_CLOTHING_LIST, md::SLOTS[self.slot], rows).with_search());
            }
            Event::Search { page: P_CLOTHING_LIST, ref text } => {
                let rows = self.clothing_rows(text);
                if let Some(p) = menu.page_mut() {
                    p.set_rows(rows);
                }
            }
            Event::Search { page: P_OUTFITS, ref text } => {
                let rows = self.outfit_rows(g, text);
                if let Some(p) = menu.page_mut() {
                    p.set_rows(rows);
                }
            }
            Event::Selected { page: P_OUTFITS, row } => {
                if let Some(&i) = self.outfits.get(row) {
                    let (hash, _, name) = md::OUTFITS[i];
                    if crate::character_swap::active_model(g).is_some() {
                        if self.outfit_preview.shown == Some(hash) && self.outfit_preview.shown_ok {
                            zrox::log!("outfit: ready-made {hash:08x} ({name}) kept on swapped character");
                            say(g, &format!("Outfit: {name}"));
                            self.outfit_preview.before = None;
                            return Ok(true);
                        }
                        let base = match self.outfit_preview.before.clone() {
                            Some(b) if !b.is_empty() => b,
                            _ => crate::wardrobe_piece::worn(g, &*g.player()?)?,
                        };
                        g.request_ready_made_outfit(hash);
                        match g.poll_ready_made_outfit(hash) {
                            Ok(items) => {
                                let (merged, added) = crate::presets::merge_garments_onto(g, &base, &items)?;
                                if added == 0 {
                                    return Err(Error::Refused("no wearable clothing items found in this outfit"));
                                }
                                crate::looks::restore(g, merged, outfit_edit.clone())?;
                                zrox::log!("outfit: ready-made {hash:08x} ({name}) applied onto swapped character ({added} items)");
                                say(g, &format!("Outfit: {name}"));
                                self.outfit_preview.before = None;
                                self.outfit_preview.shown = Some(hash);
                                self.outfit_preview.shown_ok = true;
                            }
                            Err(zrox::character_swap::ReadyMadePoll::NotFound) => {
                                return Err(Error::Refused("the game has no such outfit"));
                            }
                            Err(zrox::character_swap::ReadyMadePoll::Pending) => {
                                let state = outfit_edit.clone();
                                let label = String::from(name);
                                self.outfit_preview.before = None;
                                self.outfit_preview.shown = Some(hash);
                                self.outfit_preview.shown_ok = true;
                                say(g, &format!("Loading outfit: {name}..."));
                                g.when(
                                    3500,
                                    move |g| !matches!(g.poll_ready_made_outfit(hash), Err(zrox::character_swap::ReadyMadePoll::Pending)),
                                    move |g, ready| {
                                        if !ready {
                                            say(g, "Outfit timed out while loading");
                                            return Ok(());
                                        }
                                        match g.poll_ready_made_outfit(hash) {
                                            Ok(items) => {
                                                let (merged, added) = crate::presets::merge_garments_onto(g, &base, &items)?;
                                                if added == 0 {
                                                    say(g, "No wearable clothing items found in this outfit");
                                                    return Ok(());
                                                }
                                                crate::looks::restore(g, merged, state)?;
                                                zrox::log!("outfit: ready-made {hash:08x} ({label}) applied onto swapped character ({added} items)");
                                                say(g, &format!("Outfit: {label}"));
                                            }
                                            Err(_) => say(g, "The game has no such outfit"),
                                        }
                                        Ok(())
                                    },
                                );
                            }
                        }
                    } else {
                        if !g.player()?.wear_outfit(hash)? {
                            return Err(Error::Refused("the game has no such outfit for this character"));
                        }
                        zrox::log!("outfit: ready-made {hash:08x} ({name})");
                        say(g, &format!("Outfit: {name}"));
                        // Kept: leaving the list no longer puts the look from before back.
                        self.outfit_preview.before = None;
                        self.outfit_preview.shown = Some(hash);
                        self.outfit_preview.shown_ok = true;
                    }
                }
            }
            Event::Selected { page: P_INVENTORY, row: 0 } => menu.push(self.pick_page(S_QUANTITY, P_INVENTORY)),
            Event::Selected { page: P_INVENTORY, row } => {
                self.inv_cat = (row - 1).min(md::ITEM_CATEGORIES.len() - 1);
                let p = self.inv_list_page();
                menu.push(p);
            }
            Event::Selected { page: P_INV_LIST, row } => {
                if let Some(&i) = self.inv.get(row) {
                    let (hash, _, name, _, _) = md::ITEMS[i];
                    let n = val(S_QUANTITY) as u32;
                    g.player()?.give_item(zrox::Item::from_hash(hash), n)?;
                    say(g, &format!("Gave {n} x {name}"));
                }
            }

            // Vehicle.
            Event::Selected { page: P_VEH_TOOLS, row } => {
                let row = VEH_TOOLS_ORDER.get(row).copied().unwrap_or(usize::MAX);
                self.vehicle_action(g, menu, row)?
            }
            Event::Toggled { page: P_VEH_TOOLS, row, on: v } => {
                let row = VEH_TOOLS_ORDER.get(row).copied().unwrap_or(usize::MAX);
                let t = [usize::MAX, T_VEH_INVISIBLE, T_VEH_FREEZE, T_AUTO_FLIP, T_AUTO_REPAIR, T_BULLETPROOF_TYRES, T_LOW_GRIP, usize::MAX, T_INFINITE_FUEL, usize::MAX, T_FLY];
                if let Some(&t) = t.get(row).filter(|t| **t != usize::MAX) {
                    set_on(t, v);
                    let me = g.player()?;
                    let veh = me.vehicle()?;
                    if let Some(veh) = veh {
                        match t {
                            T_VEH_INVISIBLE => {
                                if v {
                                    veh.entity().set_alpha(0)?
                                } else {
                                    veh.entity().reset_alpha()?
                                }
                            }
                            T_VEH_FREEZE => veh.entity().freeze(v)?,
                            T_BULLETPROOF_TYRES => veh.set_tyres_can_burst(!v)?,
                            T_LOW_GRIP => {
                                veh.set_low_grip(v)?;
                            }
                            _ => {}
                        }
                    }
                }
            }
            Event::Selected { page: P_DOORS, row } => {
                with_vehicle(g, |v| {
                    if row <= 2 {
                        for door in Door::ALL {
                            set_trainer_door(v, door, row == 0, row == 2)?;
                        }
                    } else if let Some(&door) = Door::ALL.get((row - 3) / 2) {
                        set_trainer_door(v, door, (row - 3) % 2 == 0, false)?;
                    }
                    Ok(())
                })?;
            }
            Event::Toggled { page: on_page @ (P_LOOKS | P_DIRT), row, on: value } => {
                let control = match (on_page, row) {
                    (P_LOOKS, 0) => T_HEADLIGHTS,
                    (P_LOOKS, 1) => T_HIGH_BEAMS,
                    (P_LOOKS, 2) => T_SIREN,
                    (P_DIRT, 2) => T_RAINBOW_PAINT,
                    _ => return Ok(true),
                };
                let response = with_vehicle(g, |veh| {
                    let handle = veh.handle()?;
                    let mut state = self.shared.borrow_mut();
                    if control == T_RAINBOW_PAINT {
                        if value {
                            let original = veh.body_paint()?;
                            veh.set_body_paint(body_color(hsv(0.0)))?;
                            state.paint = Some((handle, original));
                        } else if let Some((_, original)) = state.paint.filter(|(target, _)| *target == handle) {
                            veh.set_body_paint(original)?;
                            state.paint = None;
                        }
                        set_on(control, value);
                        zrox::log!("vehicle dirt: rainbow {value}");
                        return Ok(());
                    }
                    if state.lighting.is_none_or(|(target, _)| target != handle) {
                        return Err(Error::Refused("reopen Lights & Dirt for this vehicle"));
                    }

                    let accepted = match control {
                        T_HEADLIGHTS => {
                            if !value {
                                let _ = veh.set_headlights(true, false);
                                set_on(T_HIGH_BEAMS, false);
                            }
                            veh.set_headlights(false, value)?
                        }
                        T_HIGH_BEAMS => {
                            if value && !veh.set_headlights(false, true)? {
                                return Err(Error::Refused("the headlights must work before the high beams can turn on"));
                            }
                            let accepted = veh.set_headlights(true, value)?;
                            if value && accepted {
                                set_on(T_HEADLIGHTS, true);
                            }
                            accepted
                        }
                        T_SIREN => veh.set_siren(value)?,
                        _ => false,
                    };
                    if !accepted {
                        return Err(Error::Refused("this vehicle did not accept the light change"));
                    }
                    if row <= 1 {
                        if let Some((_, mask)) = state.lighting.as_mut() {
                            *mask |= if row == 0 && value { 1 } else { 3 };
                        }
                    }
                    set_on(control, value);
                    zrox::log!(
                        "vehicle lights: row {row} {value}; beams={:?}, siren={:?}",
                        veh.headlight_channels()?, veh.siren_requested()?
                    );
                    Ok(())
                });
                if let Some(page) = menu.page_mut() {
                    page.set_rows(if on_page == P_DIRT { Self::dirt_page().rows } else { Self::looks_page().rows });
                }
                response?;
                if control == T_RAINBOW_PAINT && value {
                    Self::disable_keep_vehicle_clean(g, menu)?;
                }
            }
            Event::Selected { page: P_LOOKS, row } => match row {
                3 => {
                    if let Ok(dirt) = with_vehicle(g, |vehicle| vehicle.dirt()) {
                        set_val(S_DIRT, dirt);
                    }
                    menu.push(Self::dirt_page());
                }
                4 => menu.push(crate::quick::indicators_page()),
                _ => {}
            },
            Event::Selected { page: P_DIRT, row } => match row {
                0 => menu.push(self.pick_page(S_DIRT, P_DIRT)),
                1 => {
                    self.paint_target = Some(with_vehicle(g, |v| {
                        v.body_paint()?;
                        v.handle()
                    })?);
                    menu.push(Self::colours_page(P_PAINT, "Dirt Color"));
                }
                _ => {}
            },
            Event::Toggled { page: P_UNDERGLOW, row, on } => {
                if let Some(glow) = self.underglow.as_mut() {
                    glow.set(g, row, on, None)?;
                }
            }
            Event::Adjust { page: P_UNDERGLOW, right } => {
                if let (Some(page), Some(glow)) = (menu.page(), self.underglow.as_mut()) {
                    let index = page.selected();
                    if glow.options.get(index).is_some_and(|options| options.len() > 1) && glow.pending.get() & (1 << index) == 0 {
                        glow.set(g, index, true, Some(right))?;
                    }
                }
            }
            Event::Selected { page: P_PAINT, row } => {
                if let Some(&(name, rgb)) = COLOURS.get(row) {
                    with_vehicle(g, |vehicle| {
                        if Some(vehicle.handle()?) != self.paint_target {
                            return Err(Error::Refused("reopen Dirt Color for this vehicle"));
                        }
                        vehicle.set_body_paint(body_color(rgb))
                    })?;
                    Self::disable_keep_vehicle_clean(g, menu)?;
                    self.stop_rainbow_paint();
                    zrox::log!("vehicle dirt color: {name} accepted");
                    say(g, name);
                }
            }
            Event::Selected { page: P_AUTOPILOT, row } => {
                let me = g.player()?;
                match row {
                    0 => {
                        let (x, y) = g.waypoint().ok_or(Error::Refused("place a waypoint on the map first"))?;
                        with_vehicle(g, |v| me.drive_to(v, Vec3::new(x, y, me.position()?.z), val(S_AUTOPILOT_SPEED), zrox::DrivingStyle::NORMAL, 10.0))?;
                        say(g, "Autopilot: driving to the waypoint");
                    }
                    1 => {
                        with_vehicle(g, |v| me.cruise(v, val(S_AUTOPILOT_SPEED), zrox::DrivingStyle::NORMAL))?;
                        say(g, "Autopilot: cruising");
                    }
                    2 => {
                        me.clear_tasks()?;
                        say(g, "Autopilot off");
                    }
                    _ => menu.push(self.pick_page(S_AUTOPILOT_SPEED, P_AUTOPILOT)),
                }
            }
            Event::Selected { page: P_STUNTS, row } => {
                with_vehicle(g, |v| {
                    let e = v.entity();
                    let [right, fwd, _] = e.basis()?;
                    let vel = e.velocity().unwrap_or_default();
                    let new = match row {
                        0 => vel + Vec3::new(0.0, 0.0, 10.5),
                        1 => fwd * -26.0,
                        2 => vel + Vec3::new(0.0, 0.0, 22.0),
                        3 => vel + right * 12.0 + Vec3::new(0.0, 0.0, 9.0),
                        4 => Vec3::new(0.0, 0.0, 0.0),
                        _ => return Ok(()),
                    };
                    e.set_velocity(new)
                })?;
            }
            Event::Toggled { page: P_STUNTS, row: 5, on: v } => set_on(T_HORN_BOOST, v),

            // World.
            Event::Selected { page: P_WATER, row } => {
                if let Some(&i) = [S_WATER, S_WAVES].get(row) { menu.push(self.pick_page(i, P_WATER)); }
            }
            Event::Selected { page: P_WORLD_MORE, row } => {
                if row == TIME_WIND {
                    menu.push(crate::wind::page());
                } else if let Some(Some(i)) = TIME_SETTINGS.get(row) {
                    menu.push(self.pick_page(*i, P_WORLD_MORE));
                }
            }
            Event::Toggled { page: P_WORLD_MORE, row: TIME_FREEZE, on } => {
                ORIGINAL_FREEZE.lock().get_or_insert_with(|| g.is_clock_frozen());
                g.freeze_clock(on);
            }
            // Time: left and right move the clock an hour (the minutes stay).
            Event::Adjust { page: P_WORLD_MORE, right } if menu.page().is_some_and(|p| p.selected() == 0) => {
                let (hour, minute) = g.clock();
                let hour = (hour + if right { 1 } else { 23 }) % 24;
                g.set_clock(hour, minute)?;
                let value = hour as f32 + minute as f32 / 60.0;
                set_val(S_HOUR, value);
                if let Some(page) = menu.page_mut() {
                    page.rows[0].detail = format!("{hour:02}:{minute:02}");
                }
            }
            Event::Selected { page: P_CHAOS, row } => self.chaos_action(g, row)?,
            Event::Toggled { page: P_CHAOS, row, on: v } => match row {
                9 => set_on(T_METEORS, v),
                10 => set_on(T_FORCEFIELD, v),
                _ => {}
            },

            // Camera.
            // The free camera takes the view from Drift mode while it is on (Drift mode waits).
            Event::Toggled { page: P_FREECAM, row: 0, on: v } => {
                if !v {
                    if let Some(ghost) = self.shared.borrow_mut().ghost_observer.take() {
                        ghost.restore(g);
                    }
                }
                set_on(T_FREECAM, v);
            }
            Event::Toggled { page: P_FREECAM, row: 11, on: v } => {
                let mut shared = self.shared.borrow_mut();
                if v && shared.ghost_observer.is_none() {
                    shared.ghost_observer = Some(GhostObserver::start(g)?);
                } else if !v {
                    if let Some(ghost) = shared.ghost_observer.take() {
                        ghost.restore(g);
                    }
                }
            }
            Event::Toggled { page: P_FREECAM, row: 4, on: v } => {
                set_on(T_FREECAM_SLOW, v);
                if !v {
                    let _ = apply_setting(g, S_GAME_SPEED);
                }
            }
            Event::Toggled { page: P_FREECAM, row: 8, on: v } => set_on(T_DOLLY_LOOP, v),
            Event::Selected { page: P_FREECAM, row } => match row {
                1 => menu.push(self.pick_page(S_CAM_SPEED, P_FREECAM)),
                2 => menu.push(self.pick_page(S_CAM_FOV, P_FREECAM)),
                3 => menu.push(self.pick_page(S_CAM_ROLL, P_FREECAM)),
                5 => {
                    if !on(T_FREECAM) {
                        return Err(Error::Refused("switch the free camera on first"));
                    }
                    self.shared.borrow_mut().to_camera = true;
                }
                6 => {
                    let id = FREECAM_ID.load(Relaxed);
                    if id == u32::MAX {
                        return Err(Error::Refused("switch the free camera on, fly to the spot, then add it"));
                    }
                    let view = Camera::from_id(id as i32).view()?;
                    let n = {
                        let mut s = self.shared.borrow_mut();
                        s.keyframes.push(view);
                        s.keyframes.len()
                    };
                    say(g, &format!("Keyframe {n} added"));
                }
                7 => {
                    if self.shared.borrow().keyframes.len() < 2 {
                        return Err(Error::Refused("add at least 2 keyframes first"));
                    }
                    if !on(T_FREECAM) {
                        return Err(Error::Refused("switch the free camera on first"));
                    }
                    self.shared.borrow_mut().dolly = Some((0, 0));
                    say(g, "Dolly: playing (close the menu to watch)");
                }
                9 => menu.push(self.pick_page(S_DOLLY_SECONDS, P_FREECAM)),
                10 => {
                    let mut s = self.shared.borrow_mut();
                    s.keyframes.clear();
                    s.dolly = None;
                }
                _ => {}
            },
            _ => return Ok(false),
        }
        Ok(true)
    }

    pub fn shows_squad_weapon(&self, page: u32) -> bool {
        page == P_SQUAD_WEAPON
    }

    pub fn highlighted_squad_weapon(&self, page: u32, row: usize) -> Option<&zrox::WeaponModel> {
        if page != P_SQUAD_WEAPON {
            return None;
        }
        self.squad_groups.get(self.squad_group)?.1.get(row)
    }

    fn peds_action(&mut self, g: &Game<'_>, menu: &mut Menu, row: usize) -> Result<()> {
        let guards = self.shared.borrow().bodyguards.clone();
        let each_guard = |f: &dyn Fn(&zrox::Ped<'_>)| {
            for &handle in &guards {
                if let Some(ped) = g.ped_from_handle(handle) {
                    f(&ped);
                }
            }
        };
        match row {
            0 => menu.push(Self::ped_cats_page()),
            1 => menu.push(self.pick_page(S_ROLE, P_PEDS)),
            2 => {
                let me = g.player()?;
                self.squad_groups = crate::grouped_weapons(g.weapons().into_iter().filter(|w|
                    w.group != "Unarmed" && (me.can_take_weapon(w.weapon).unwrap_or(false) || me.has_weapon(w.weapon).unwrap_or(false))
                ));
                let rows = self.squad_groups.iter().map(|(group, weapons)|
                    Row::submenu(group.clone()).detail(format!("{}", weapons.len()))).collect();
                menu.push(Page::new(P_SQUAD_CATEGORY, "Squad Weapon", rows));
            }
            4 | 5 => {
                let list = {
                    let mut state = self.shared.borrow_mut();
                    if row == 4 {
                        if let Some(task) = state.squad.take() { g.cancel(task); }
                        core::mem::take(&mut state.bodyguards)
                    } else {
                        core::mem::take(&mut state.attackers)
                    }
                };
                for handle in list {
                    if let Some(ped) = g.ped_from_handle(handle) {
                        let _ = ped.entity().delete();
                    }
                }
                self.refresh_open(g, menu, P_PEDS);
            }
            6 => spawn_role(g, &self.shared, g.player()?.model()?, "Your Bodyguard Clone", 0, self.squad_weapon)?,
            7 => {
                let leader = g.player()?.handle()?;
                let attackers = self.shared.borrow().attackers.clone();
                let target = guard_target(g, leader, &guards, &attackers).ok_or(Error::Refused("no hostile target nearby"))?;
                each_guard(&|ped| { let _ = ped.fight(&target); });
            }
            8 => restart_squad(g, &self.shared),
            9 => {
                if let Some(task) = self.shared.borrow_mut().squad.take() { g.cancel(task); }
                each_guard(&|ped| { let _ = ped.stand_still(None); });
            }
            10 => each_guard(&|ped| {
                if ped.is_human().unwrap_or(false) { let _ = arm(g, ped, self.squad_weapon); }
            }),
            11 => {
                let ped = others(g, 40.0, &guards).into_iter().next().ok_or(Error::Refused("nobody within 40 m"))?;
                ped.remove_all_weapons()?;
            }
            12 => {
                for ped in others(g, 30.0, &guards).iter().take(16) {
                    let _ = ped.remove_all_weapons();
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn anims_action(&mut self, g: &Game<'_>, row: usize) -> Result<()> {
        let ped = target_ped(g)?;
        match row {
            0 => {
                self.scenarios.stop(g);
                ped.stop_now()?;
                ped.set_stance(Stance::Standing)?;
            }
            4 => {
                ped.hands_up(-1)?;
            }
            5 => {
                ped.cower(10_000)?;
            }
            // A stance replaces a playing animation at once rather than waiting for it to end.
            6..=9 => {
                self.scenarios.stop(g);
                if !ped.vehicle().is_ok_and(|v| v.is_some()) {
                    ped.stop_now()?;
                }
                ped.set_stance(match row {
                    6 => Stance::Crouch,
                    7 => Stance::LowStealth,
                    8 => Stance::Alert,
                    _ => Stance::Prone,
                })?;
            }
            10 => {
                if !ped.use_nearest_scenario(25.0)? {
                    return Err(Error::Refused("nothing to use nearby"));
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn vehicle_action(&mut self, g: &Game<'_>, menu: &mut Menu, row: usize) -> Result<()> {
        let me = g.player()?;
        match row {
            0 => {
                if self.shared.borrow().deleting_vehicle {
                    return Ok(());
                }
                let v = me.vehicle()?.ok_or(Error::Refused("get in a vehicle first"))?;
                let created = v.was_spawned_by_mod()?;
                if !created && v.has_script_owner()? {
                    return Err(Error::Refused("a game script owns this vehicle"));
                }
                let handle = v.handle()?;
                let address = v.address();
                let slot = v.entity().slot();
                let player = me.handle()?;
                let deleted_model = v.model().ok();
                let deleted_plate = v.license_plate().ok().flatten();
                let deleted_at = v.entity().position().ok();
                let shared = self.shared.clone();
                shared.borrow_mut().deleting_vehicle = true;
                say(g, "Exit to Delete Current Vehicle");
                let deadline = g.now_ms() + 20_000;
                let mut empty_since = None;
                let mut requested = None;
                g.every(100, move |g| {
                    let now = g.now_ms();
                    let message = match (g.vehicle_from_handle(handle), g.player()) {
                        (None, _) if requested.is_some() => {
                            crate::spawner::untrack(handle);
                            let stopped_at = now + 45_000;
                            let plate = deleted_plate.clone();
                            let mut checked = false;
                            g.every(1_000, move |g| {
                                if let Some(reappeared) = g.vehicle_from_handle(handle) {
                                    zrox::log!("vehicle delete: original handle reappeared model={:?} slot={}", reappeared.model().ok(), reappeared.entity().slot());
                                    return Ok(Flow::Stop);
                                }
                                let now = g.now_ms();
                                if !checked && now + 15_000 >= stopped_at {
                                    checked = true;
                                    if let (Some(at), Some(model), Some(plate)) = (deleted_at, deleted_model, &plate) {
                                        let nearby = g.player().ok().and_then(|p| p.position().ok())
                                            .is_some_and(|p| p.distance(at) < 90.0);
                                        if nearby {
                                            for candidate in g.nearby_vehicles(90.0)?.into_iter().filter(|c| {
                                                c.model().ok() == Some(model)
                                                    && c.entity().position().is_ok_and(|p| p.distance(at) < 12.0)
                                            }) {
                                                if candidate.license_plate().ok().flatten().as_ref() == Some(plate) {
                                                    zrox::log!("vehicle delete: matching model and plate returned with handle {:?}; original {handle:?}", candidate.handle().ok());
                                                }
                                            }
                                        }
                                    }
                                }
                                Ok(if now < stopped_at { Flow::Continue } else { Flow::Stop })
                            });
                            "Vehicle deleted"
                        }
                        (None, _) => "The vehicle is no longer available",
                        (Some(car), Ok(me)) if car.address() == address && car.entity().slot() == slot && me.handle().ok() == Some(player) => {
                            if requested.is_some_and(|at| now >= at + 3_000) {
                                "The game did not finish removing this vehicle"
                            } else if requested.is_some() {
                                return Ok(Flow::Continue);
                            } else if now >= deadline {
                                "Vehicle deletion expired"
                            } else if !created && car.has_script_owner() != Ok(false) {
                                "The vehicle is required by the game"
                            } else {
                                let exited = me.vehicle().is_ok_and(|current| current.is_none_or(|v| v.address() != address));
                                if exited && car.occupants().is_ok_and(|occupants| occupants.is_empty()) {
                                    let since = *empty_since.get_or_insert(now);
                                    if now >= since + 350 {
                                        zrox::log!("vehicle delete: {handle:?}, manual exit verified and empty for {} ms", now - since);
                                        if let Err(error) = car.delete_empty() {
                                            shared.borrow_mut().deleting_vehicle = false;
                                            say(g, &format!("Couldn't delete vehicle ({error})"));
                                            return Ok(Flow::Stop);
                                        }
                                        requested = Some(now);
                                    }
                                } else {
                                    empty_since = None;
                                }
                                return Ok(Flow::Continue);
                            }
                        }
                        _ => "Vehicle deletion cancelled because the player or vehicle changed",
                    };
                    shared.borrow_mut().deleting_vehicle = false;
                    say(g, message);
                    Ok(Flow::Stop)
                });
            }
            7 => menu.push(self.pick_page(S_GRIP, P_VEH_TOOLS)),
            9 => {
                if !with_vehicle(g, |v| v.refuel())? {
                    return Err(Error::Refused("this vehicle has no fuel tank"));
                }
                say(g, "Tank filled");
            }
            11 => {
                let v = g
                    .nearby_vehicles(80.0)?
                    .into_iter()
                    .find(|v| me.vehicle().ok().flatten().map(|m| m.address()) != Some(v.address()) && v.door_count().unwrap_or(0) > 0)
                    .ok_or(Error::Refused("no car within 80 m"))?;
                if let Ok(Some(d)) = v.driver() {
                    let _ = d.entity().delete().or_else(|_| d.teleport(d.position()? + Vec3::new(0.0, 0.0, 0.0) + Vec3::new(3.0, 3.0, 0.0)));
                }
                me.put_in_vehicle(&v, zrox::Seat::Driver)?;
            }
            12 | 13 => {
                let Some((_, Some(e))) = aimed(g, 250.0)? else { return Err(Error::Refused("aim at a vehicle")) };
                if e.kind() != EntityKind::Vehicle {
                    return Err(Error::Refused("that isn't a vehicle"));
                }
                if row == 12 {
                    e.set_velocity(e.velocity().unwrap_or_default() + Vec3::new(0.0, 0.0, 24.0))?;
                } else {
                    explode(g, e.position()?, 7);
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn chaos_action(&mut self, g: &Game<'_>, row: usize) -> Result<()> {
        let me = g.player()?;
        let mine = me.vehicle()?.map(|v| v.address());
        let cars = |r: f32| -> Vec<zrox::Vehicle<'_>> { g.nearby_vehicles(r).unwrap_or_default().into_iter().filter(|v| Some(v.address()) != mine).collect() };
        match row {
            0 => {
                for v in cars(65.0) {
                    if let Ok(p) = v.position() {
                        explode(g, p, 7);
                    }
                }
            }
            1 => {
                for v in cars(60.0) {
                    let _ = v.set_velocity(Vec3::new(0.0, 0.0, 18.0));
                }
            }
            2 | 3 => {
                for v in cars(60.0) {
                    let _ = v.entity().freeze(row == 2);
                }
            }
            4 => {
                let mut n = 0;
                for v in cars(80.0) {
                    if v.entity().delete().is_ok() {
                        n += 1;
                    }
                }
                say(g, &format!("Removed {n} vehicles"));
            }
            5 => {
                let mut n = 0;
                for o in g.nearby_objects(50.0)? {
                    if o.entity().delete().is_ok() {
                        n += 1;
                    }
                }
                say(g, &format!("Removed {n} props"));
            }
            6 => {
                let Some((at, _)) = aimed(g, 400.0)? else { return Err(Error::Refused("aim at the ground")) };
                for i in 0..5u64 {
                    g.after(i * 180, move |g| {
                        explode(g, at + Vec3::new(0.0, 0.0, (4 - i) as f32 * 8.0), if i == 4 { 33 } else { 4 });
                        Ok(())
                    });
                }
            }
            7 => {
                let c = me.position()?;
                for k in 0..8 {
                    let a = k as f32 * core::f32::consts::PI / 4.0;
                    explode(g, c + Vec3::new(libm::cosf(a) * 12.0, libm::sinf(a) * 12.0, 0.0), 13);
                }
                push_away(g, c, 44.0, 25.0, mine);
            }
            8 => {
                let c = me.position()?;
                for i in 0..6u64 {
                    g.after(i * 400, move |g| {
                        explode(g, c + Vec3::new((i as f32 - 2.5) * 6.0, 8.0, 18.0 + i as f32 * 3.0), 21);
                        Ok(())
                    });
                }
            }
            _ => {}
        }
        Ok(())
    }
}

/// The screen filter's variables now: the chosen filter's, then the adjustments over them.
fn filter_vars() -> Vec<(&'static str, f32)> {
    let mut vars: Vec<(&'static str, f32)> = FILTERS.get(val(S_FILTER) as usize).map(|f| f.1.to_vec()).unwrap_or_default();
    let mut put = |k: &'static str, v: f32| {
        vars.retain(|(n, _)| *n != k);
        vars.push((k, v));
    };
    let exposure = val(S_EXPOSURE);
    if exposure != 0.0 {
        let base = FILTERS.get(val(S_FILTER) as usize).and_then(|f| f.1.iter().find(|(n, _)| *n == "postfx_exposure")).map_or(0.0, |x| x.1);
        put("postfx_exposure", base + exposure);
    }
    let sat = val(S_SATURATION);
    // The game's `postfx_desaturation` is how much colour is kept: 1 full colour, 0 black & white.
    if sat < 0.0 {
        put("postfx_desaturation", 1.0 + sat);
    } else if sat > 0.0 {
        put("postfx_vibrancy_amount", sat);
    }
    let contrast = val(S_CONTRAST);
    if (contrast - 1.0).abs() > 1e-3 {
        put("postfx_local_exposure_dt_contrast", contrast);
    }
    vars
}

/// Builds and loads the screen filter as it is set now, and shows it (or takes it off).
fn apply_filter(g: &Game<'_>, shared: &Rc<RefCell<Shared>>) -> Result<()> {
    let mut s = shared.borrow_mut();
    s.filter_dirty = false;
    let vars = filter_vars();
    if let Some((file, _)) = s.filter.take() {
        g.clear_timecycle_modifier();
        g.unload_data_file(file);
    }
    FILTER_ON.store(false, Relaxed);
    if vars.is_empty() {
        return Ok(());
    }
    s.filter_gen += 1;
    let name = format!("vitrainer_filter_{}", s.filter_gen);
    let mut xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<timecycle_modifier_data version=\"1.000000\">\n  <modifier name=\"{name}\" description=\"\" groupApplyTag=\"final\" localApplyIndex=\"0\" userFlags=\"0\">\n"
    );
    for (k, v) in &vars {
        xml.push_str(&format!("    <{k}>{v:.6} 0.000000</{k}>\n"));
    }
    xml.push_str("  </modifier>\n</timecycle_modifier_data>\n");
    // The game reads the file in place, so it has to stay: each filter made is kept (a few KB).
    let bytes: &'static [u8] = xml.into_bytes().leak();
    let file = g.load_data_bytes(zrox::DataFileKind::TimecycleModifiers, &format!("{name}.xml"), bytes)?;
    g.set_timecycle_modifier(&name)?;
    let _ = g.set_timecycle_modifier_strength(val(S_FILTER_STRENGTH));
    zrox::log!("filter: {} ({} setting(s))", choice_name(S_FILTER), vars.len());
    s.filter = Some((file, name));
    FILTER_ON.store(true, Relaxed);
    Ok(())
}

/// Throws everything within `radius` of `c` away from it.
fn push_away(g: &Game<'_>, c: Vec3, radius: f32, speed: f32, mine: Option<usize>) {
    let away = |p: Vec3| {
        let d = p - c;
        let l = libm::sqrtf(d.x * d.x + d.y * d.y).max(0.5);
        Vec3::new(d.x / l * speed, d.y / l * speed, speed * 0.5)
    };
    let me = g.player().ok().map(|m| m.address());
    for p in g.nearby_peds(radius).unwrap_or_default() {
        if Some(p.address()) != me {
            if let Ok(pos) = p.position() {
                let _ = p.set_velocity(away(pos));
            }
        }
    }
    for v in g.nearby_vehicles(radius).unwrap_or_default() {
        if Some(v.address()) != mine {
            if let Ok(pos) = v.position() {
                let _ = v.set_velocity(away(pos));
            }
        }
    }
}

// -------------------------------------------------------------------------------------------------
// The per-frame watch: everything that has to happen every frame or every so often.

struct Watch {
    last_ms: u64,
    cam: Option<Camera>,
    freecam_recheck: u64,
    freecam_lens: Option<(Rotation, f32)>,
    yaw: f32,
    pitch: f32,
    pos: Vec3,
    frozen: Vec<ScriptHandle>,
    held: Option<ScriptHandle>,
    last_shot: u64,
    impact_camera_units: ImpactCameraUnits,
    attack_held: bool,
    every_ms: u64,
    meteor_ms: u64,
    waypoint: Option<(i32, i32)>,
    view_cam: Option<(Camera, usize, u8, f32)>,
    /// The field-of-view scale last handed to the game camera.
    fov_scale: f32,
    slowed: bool,
    detail: bool,
    /// Where you were left while the free camera flies.
    anchor: Option<Vec3>,
    filter_ms: u64,
    vehicle_lights_ms: u64,
    clean_ms: u64,
}

impl Extras {
    /// Starts the per-frame watch (once).
    fn start(&mut self, g: &Game<'_>) {
        if self.started {
            return;
        }
        self.started = true;
        let shared = self.shared.clone();
        // A filter saved from before is built on the first tick.
        shared.borrow_mut().filter_dirty = val(S_FILTER) != 0.0 || val(S_EXPOSURE) != 0.0 || val(S_SATURATION) != 0.0 || (val(S_CONTRAST) - 1.0).abs() > 1e-3;
        let mut w = Watch {
            last_ms: 0,
            cam: None,
            freecam_recheck: 0,
            freecam_lens: None,
            yaw: 0.0,
            pitch: 0.0,
            pos: Vec3::new(0.0, 0.0, 0.0),
            frozen: Vec::new(),
            held: None,
            last_shot: 0,
            impact_camera_units: ImpactCameraUnits::default(),
            attack_held: false,
            every_ms: 0,
            meteor_ms: 0,
            waypoint: None,
            view_cam: None,
            fov_scale: 1.0,
            slowed: false,
            detail: false,
            anchor: None,
            filter_ms: 0,
            vehicle_lights_ms: 0,
            clean_ms: 0,
        };
        let mut warned = false;
        g.every(0, move |g| {
            if let Err(e) = w.step(g, &shared) {
                if !warned {
                    warned = true;
                    zrox::log!("extras: a frame was skipped ({e}); carrying on");
                }
            }
            Ok(Flow::Continue)
        });
    }
}

impl Watch {
    fn step(&mut self, g: &Game<'_>, shared: &Rc<RefCell<Shared>>) -> Result<()> {
        crate::water::tick();
        let now = g.now_ms();
        let dt = if self.last_ms == 0 { 0.0 } else { ((now - self.last_ms) as f32 / 1000.0).min(0.25) };
        self.last_ms = now;
        let traffic = traffic_cap();
        if traffic < 1.0 {
            g.cap_traffic_this_frame(traffic);
        }
        let menu_open = zrox::menu::is_open();
        let me = g.player()?;
        g.time("camera.free", || self.free_camera(g, &me, dt, menu_open, shared))?;

        // Player frame flags.
        if val(S_HEIGHT) != 0.0 {
            let _ = crate::player_height::apply(g, val(S_HEIGHT));
        }
        let mut flags = 0u8;
        for (t, bit) in [(T_EXPLOSIVE_MELEE, 4u8), (T_SUPER_JUMP, 8)] {
            if on(t) {
                flags |= bit;
            }
        }
        if flags != 0 {
            let _ = me.set_player_frame_flags(flags);
        }
        let detail = val(S_DETAIL);
        if (detail - 1.0).abs() > 1e-3 {
            g.set_detail_scale_this_frame(detail);
            self.detail = true;
        }

        // Weapons.
        let _ = self.impact_camera_units.observe(&me);
        if on(T_IMPACT_ON) || (!menu_open && on(T_GRAVITY_GUN)) || crate::vise_port::one_hit() {
            self.guns(g, &me, now)?;
        } else {
            self.attack_held = false;
            self.held = None;
        }

        // Slower jobs, ten times a second.
        if now >= self.every_ms {
            self.every_ms = now + 100;
            let mut old = NO_RELOAD_PED.lock();
            let wanted = me.handle().ok().filter(|_| on(T_NO_RELOAD));
            if *old != wanted {
                if let Some(stale) = old.take() {
                    let _ = no_reload(stale, false);
                }
                if let Some(current) = wanted {
                    if no_reload(current, true) {
                        *old = Some(current);
                    }
                }
            }
            g.time("gameplay.periodic", || self.tenth(g, &me, now, shared))?;
        }

        // Vehicle flight and boosts.
        if !menu_open && (on(T_FLY) || on(T_HORN_BOOST)) {
            if let Ok(Some(v)) = me.vehicle() {
                let e = v.entity();
                if on(T_FLY) {
                    let (_, dir) = aim(g);
                    let gas = controls::value(g, controls::VEH_ACCELERATE);
                    let fast = if controls::pressed(g, controls::SPRINT) { 3.0 } else { 1.0 };
                    let vel = if gas > 0.05 { dir * (40.0 * gas * fast) } else { e.velocity().unwrap_or_default() * 0.9 };
                    let _ = e.set_velocity(Vec3::new(vel.x, vel.y, vel.z.max(if gas > 0.05 { vel.z } else { 0.0 })));
                    let _ = e.set_heading(zrox::heading_of(dir));
                }
                if on(T_HORN_BOOST) && controls::pressed(g, HORN) {
                    if let Ok([_, fwd, _]) = e.basis() {
                        let vel = e.velocity().unwrap_or_default();
                        let _ = e.set_velocity(vel + fwd * (30.0 * dt));
                    }
                }
            }
        }


        self.camera_view(g, &me)?;
        self.field_of_view(g);
        Ok(())
    }

    /// Ten times a second: auto-repair, flips, fuel, rainbow, meteors, the force field, waypoint.
    fn tenth(&mut self, g: &Game<'_>, me: &zrox::Player<'_>, now: u64, shared: &Rc<RefCell<Shared>>) -> Result<()> {
        // The screen filter: build it when it changed (or at the start), and put it back when the
        // game showed one of its own instead (a cutscene, a phone call).
        if shared.borrow().filter_dirty {
            if let Err(e) = apply_filter(g, shared) {
                zrox::log!("filter: couldn't load it ({e})");
            }
        } else if now >= self.filter_ms {
            self.filter_ms = now + 1000;
            let name = shared.borrow().filter.as_ref().map(|(_, n)| n.clone());
            if let Some(name) = name {
                if g.timecycle_modifier_index() != g.timecycle_modifier_index_of(&name) {
                    let _ = g.set_timecycle_modifier(&name);
                    let _ = g.set_timecycle_modifier_strength(val(S_FILTER_STRENGTH));
                }
            }
        }
        if on(T_AUTO_CLEAN) && now >= self.clean_ms {
            self.clean_ms = now + 300;
            let _ = me.clean();
        }
        if on(T_AUTO_WAYPOINT) {
            let wp = g.waypoint().map(|(x, y)| (x as i32, y as i32));
            if wp.is_some() && wp != self.waypoint && self.waypoint.is_some() {
                let _ = me.teleport_to_waypoint();
            }
            self.waypoint = wp.or(Some((i32::MIN, i32::MIN)));
        } else {
            self.waypoint = None;
        }
        let paint = shared.borrow().paint;
        let track_lights = shared.borrow().lighting.is_some();
        let track_paint = on(T_RAINBOW_PAINT) || paint.is_some();
        let use_vehicle = track_lights || track_paint || on(T_AUTO_REPAIR) || on(T_KEEP_VEHICLE_CLEAN)
            || on(T_AUTO_FLIP) || on(T_INFINITE_FUEL) || on(T_VEH_FREEZE);
        let current = if use_vehicle { me.vehicle()? } else { None };
        if let Some(v) = current.as_ref() {
            let e = v.entity();
            if on(T_AUTO_REPAIR) {
                let (hp, max) = e.health().unwrap_or((1.0, 1.0));
                if hp < max {
                    let _ = v.repair();
                }
            }
            if on(T_KEEP_VEHICLE_CLEAN) && v.dirt().is_ok_and(|dirt| dirt > 0.01) {
                let _ = v.set_dirt(0.0);
            }
            if on(T_AUTO_FLIP) {
                if let Ok([_, _, up]) = e.basis() {
                    if up.z < 0.2 && e.speed().unwrap_or(0.0) < 3.0 {
                        let _ = v.flip_upright();
                    }
                }
            }
            if on(T_INFINITE_FUEL) {
                let _ = v.refuel();
            }
            if track_lights && now >= self.vehicle_lights_ms {
                self.vehicle_lights_ms = now + 100;
                let mut state = shared.borrow_mut();
                let here = v.handle().ok();
                if let Some((target, controls)) = state.lighting {
                    if here.is_some() && here != Some(target) && controls != 0 {
                        // Another vehicle (spawned, taken or switched to): the lights you set come
                        // with you, and the siren if you had it on.
                        state.lighting = here.map(|handle| (handle, controls));
                        if on(T_SIREN) {
                            let _ = v.set_siren(true);
                        }
                    }
                }
                if let Some((target, controls)) = state.lighting {
                    if here == Some(target) {
                        if controls & 1 != 0 {
                            let _ = v.set_headlight_channels(false, on(T_HEADLIGHTS));
                        }
                        if controls & 2 != 0 {
                            let _ = v.set_headlight_channels(true, on(T_HIGH_BEAMS));
                        }
                    }
                }
            }
            if on(T_VEH_FREEZE) {
                let _ = e.freeze(true);
            }
        }
        let here = if track_paint { current.as_ref().and_then(|v| v.handle().ok()) } else { None };
        if let Some((target, original)) = paint {
            if here != Some(target) {
                // You left that vehicle: it gets its own color back.
                if let Some(vehicle) = g.vehicle_from_handle(target) {
                    let _ = vehicle.set_body_paint(original);
                }
                shared.borrow_mut().paint = None;
            }
        }
        if on(T_RAINBOW_PAINT) {
            if let (Some(vehicle), Some(handle)) = (current, here) {
                if shared.borrow().paint.is_none() {
                    // Rainbow dirt stays on: it follows you into the next vehicle.
                    if let Ok(original) = vehicle.body_paint() {
                        shared.borrow_mut().paint = Some((handle, original));
                    }
                }
                if shared.borrow().paint.is_some() {
                    let rgb = hsv((now % 6_000) as f32 / 6_000.0);
                    if let Err(error) = vehicle.set_body_paint(body_color(rgb)) {
                        zrox::log!("Rainbow dirt stopped: {error}");
                        shared.borrow_mut().paint = None;
                        set_on(T_RAINBOW_PAINT, false);
                    }
                }
            }
        }
        if on(T_METEORS) && now >= self.meteor_ms {
            self.meteor_ms = now + 700;
            let c = me.position()?;
            let a = (now % 6283) as f32 / 1000.0;
            let r = 15.0 + (now % 30) as f32;
            explode(g, c + Vec3::new(libm::cosf(a) * r, libm::sinf(a) * r, 0.0), 4);
        }
        if on(T_FORCEFIELD) {
            let mine = me.vehicle()?.map(|v| v.address());
            push_away(g, me.position()?, 8.0, 12.0, mine);
        }
        Ok(())
    }

    /// Fun guns and the gravity gun.
    fn guns(&mut self, g: &Game<'_>, me: &zrox::Player<'_>, now: u64) -> Result<()> {
        let down = |control| controls::pressed(g, control) || controls::value(g, control) > 0.2;
        let aiming = down(controls::AIM) || down(controls::Control::named("INPUT_VEH_AIM"))
            || down(controls::Control::named("INPUT_VEH_PASSENGER_AIM"));
        let attack = down(controls::ATTACK) || down(controls::Control::named("INPUT_VEH_ATTACK"))
            || down(controls::Control::named("INPUT_VEH_PASSENGER_ATTACK"));
        let trigger = attack && !self.attack_held;
        self.attack_held = attack;
        // The gravity gun: each pull grabs or throws once.
        if on(T_GRAVITY_GUN) && !zrox::menu::is_open() {
            let fired = trigger && now >= self.last_shot + 200;
            if let Some(h) = self.held {
                let e = g.entity_from_handle(h);
                match e {
                    Ok(e) if aiming => {
                        let (from, dir) = aim(g);
                        if fired {
                            self.last_shot = now;
                            let _ = e.set_velocity(dir * val(S_LAUNCH_FORCE));
                            self.held = None;
                        } else {
                            let _ = e.set_position(from + dir * val(S_HOLD_DISTANCE));
                            let _ = e.set_velocity(Vec3::new(0.0, 0.0, 0.0));
                        }
                    }
                    _ => self.held = None,
                }
                return Ok(());
            }
            if aiming && fired {
                self.last_shot = now;
                if let Some((_, Some(e))) = aimed(g, 120.0)? {
                    if e.kind() != EntityKind::Building {
                        self.held = e.handle().ok();
                    }
                }
                return Ok(());
            }
        }
        let mode = if on(T_IMPACT_ON) { val(S_GUN) } else { -1.0 };
        if (mode < 0.0 && !crate::vise_port::one_hit()) || now < self.last_shot + 80 {
            return Ok(());
        }
        let mut shot_args = zrox::__private::rt::command::Args::new();
        shot_args.handle(me.handle()?);
        let shooting = zrox::core_plugin::call_native_hash(0x32F8_0E5E_CB9E_97D7, &shot_args)
            .is_some_and(|result| result.bool());
        if !shooting {
            return Ok(());
        }
        self.last_shot = now;
        let gun = mode as i32;
        let kind = val(S_EXPLOSION) as u32;
        if gun == 6 {
            let (from, dir) = aim(g);
            // The vehicle launcher: a copy of the nearest vehicle model, fired nose first.
            let model = crate::nearest_vehicle_model(g)?;
            let at = from + dir * 6.5;
            let force = val(S_LAUNCH_FORCE);
            let _ = g.request_model(model);
            g.when(
                3000,
                move |g| g.is_model_loaded(model).unwrap_or(false),
                move |g, ok| {
                    if ok {
                        g.spawn_factory_vehicle(model, None, at, zrox::heading_of(dir), move |g, handle| {
                            if let Some(vehicle) = handle.and_then(|handle| g.vehicle_from_handle(handle)) {
                                let _ = vehicle.entity().set_velocity(dir * force);
                            }
                            Ok(())
                        })?;
                    }
                    Ok(())
                },
            );
            return Ok(());
        }
        let Some((at, hit, origin)) = impact_trace(g, me.handle()?, self.impact_camera_units.degrees.unwrap_or(true))?
            else { return Ok(()) };
        if crate::vise_port::one_hit() {
            if let Some(ped) = hit.as_ref().and_then(|entity| entity.as_ped()) {
                if ped.address() != me.address() {
                    let mut args = zrox::__private::rt::command::Args::new();
                    args.handle(ped.handle()?).i32(0).handle(me.handle()?).bool(false).bool(false);
                    let _ = zrox::core_plugin::call_native_hash(0x7420_54EA_53D8_9812, &args);
                }
            }
        }
        let scale = val(S_IMPACT_SCALE).clamp(0.1, 10.0);
        if matches!(gun, 0 | 2) && at.distance(me.position()?) < 3.0 * libm::sqrtf(scale.max(1.0)) {
            return Ok(());
        }
        match gun {
            0 => impact_explosion(at, kind, scale, !on(T_SILENT_IMPACTS))?,
            1 => crate::locations::record(g, || warp(g, at + Vec3::new(0.0, 0.0, 1.0), None))?,
            2 => start_impact_fire(at)?,
            3 => {
                if let Some(e) = hit {
                    if e.address() != me.address()
                        && !me.vehicle()?.is_some_and(|vehicle| vehicle.entity().address() == e.address()) {
                        let _ = e.delete();
                    }
                }
            }
            4 => {
                if let Some(e) = hit {
                    let _ = e.freeze(true);
                }
            }
            5 => {
                if let Some(e) = hit {
                    let direction = at - origin;
                    let length = direction.length();
                    if length > 0.01 && e.address() != me.address() {
                        let force = direction * (60.0 / length) + Vec3::new(0.0, 0.0, 10.0);
                        let mut args = zrox::__private::rt::command::Args::new();
                        args.handle(e.handle()?).i32(1).vec3(force).vec3(Vec3::ZERO).i32(0)
                            .bool(false).bool(true).bool(true).bool(false).bool(true);
                        let _ = zrox::core_plugin::call_native_hash(0xCCC0_F63B_0EA1_70A2, &args);
                    }
                }
            }
            7 => {
                if let Some(p) = hit.and_then(|e| e.as_ped()) {
                    if p.death_state().map(|d| d.is_dead()).unwrap_or(false) {
                        let _ = p.resurrect();
                    }
                    if let Ok(max) = p.max_health() {
                        let _ = p.set_health(max);
                    }
                }
            }
            8 => impact_explosion(at, 33, scale, !on(T_SILENT_IMPACTS))?,
            9 => impact_explosion(at, 21, scale, !on(T_SILENT_IMPACTS))?,
            10 => impact_explosion(at, 10, scale, !on(T_SILENT_IMPACTS))?,
            11 => {
                for k in 0..5u64 {
                    let off = Vec3::new(((k * 37) % 9) as f32 - 4.0, ((k * 53) % 9) as f32 - 4.0, 0.0);
                    g.after(k * 150, move |g| {
                        impact_explosion(at + off, kind, scale, !on(T_SILENT_IMPACTS))?;
                        Ok(())
                    });
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// The free camera, and the dolly path.
    fn free_camera(&mut self, g: &Game<'_>, me: &zrox::Player<'_>, dt: f32, menu_open: bool, shared: &Rc<RefCell<Shared>>) -> Result<()> {
        {
            let mut shared = shared.borrow_mut();
            if shared.ghost_observer.as_ref().is_some_and(|ghost| me.handle().ok() != Some(ghost.player)) {
                if let Some(ghost) = shared.ghost_observer.take() {
                    ghost.restore(g);
                }
            }
        }
        let want = on(T_FREECAM);
        if !want {
            if let Some(c) = self.cam.take() {
                c.stop_world_glide();
                let _ = g.keep_cameras_on_screen(false);
                let _ = g.stop_rendering_cameras(300);
                c.destroy();
                FREECAM_ID.store(u32::MAX, Relaxed);
                for h in self.frozen.drain(..) {
                    if let Ok(e) = g.entity_from_handle(h) {
                        let _ = e.freeze(false);
                    }
                }
                if self.slowed {
                    self.slowed = false;
                    let _ = apply_setting(g, S_GAME_SPEED);
                }
                self.anchor = None;
                self.freecam_lens = None;
                shared.borrow_mut().dolly = None;
            }
            return Ok(());
        }
        if self.cam.is_none() {
            let v = g.gameplay_camera();
            let c = g.create_camera(v.position, v.rotation, val(S_CAM_FOV))?;
            let _ = g.keep_cameras_on_screen(true);
            g.render_cameras(&c, 0)?;
            self.cam = Some(c);
            self.freecam_recheck = g.now_ms() + 500;
            FREECAM_ID.store(c.id() as u32, Relaxed);
            zrox::log!("free camera: on (camera {}, showing: {})", c.id(), c.is_rendering());
            self.pos = v.position;
            self.yaw = v.rotation.yaw;
            self.pitch = v.rotation.pitch;
            // You stay where you are.
            let ent = match me.vehicle()? {
                Some(v) => v.entity(),
                None => me.entity(),
            };
            let _ = ent.freeze(true);
            if let Ok(h) = ent.handle() {
                self.frozen.push(h);
            }
            self.anchor = ent.position().ok();
        }
        // Pin the same entity that was anchored on entry. An unrelated vehicle or a new ped
        // must never be teleported back to this camera's anchor.
        if let Some((handle, anchor)) = self.frozen.first().copied().zip(self.anchor) {
            if let Ok(entity) = g.entity_from_handle(handle) {
                if entity.position().is_ok_and(|p| p.distance(anchor) > 0.01) {
                    let _ = entity.set_position(anchor);
                    let _ = entity.set_velocity(Vec3::new(0.0, 0.0, 0.0));
                }
            }
        }
        use zrox::controls::Control;
        let steer = |foot, driving| {
            let val = controls::raw_value(g, foot);
            let other = controls::raw_value(g, Control::named(driving));
            if other.abs() > val.abs() { other } else { val }
        };
        use zrox::__private::rt::keys::{read_keyboard, KeyState};
        let keys = read_keyboard();
        let typing = g.text_prompt_open();
        let down_key = |key| !typing && keys.is_down(key);
        let key_axis = |positive, negative| i32::from(down_key(positive)) as f32 - i32::from(down_key(negative)) as f32;
        let axis = |keyboard: f32, game: f32| {
            if typing { 0.0 } else if keyboard != 0.0 { keyboard } else if game.abs() > 0.12 {
                game.clamp(-1.0, 1.0)
            } else { 0.0 }
        };
        let ahead = axis(key_axis(zrox::Key::S, zrox::Key::W), steer(controls::MOVE_UD, "INPUT_VEH_MOVE_UD"));
        let side = axis(key_axis(zrox::Key::D, zrox::Key::A), steer(controls::MOVE_LR, "INPUT_VEH_MOVE_LR"));
        let up = !typing && (down_key(zrox::Key::Space) || (!menu_open && controls::pressed(g, controls::JUMP)));
        let down = !typing && (down_key(zrox::Key::Ctrl) || (!menu_open && controls::pressed(g, controls::DUCK)));
        let sprint = !typing && (down_key(zrox::Key::Shift) || (!menu_open && controls::pressed(g, controls::SPRINT)));
        for name in [
            "INPUT_MOVE_LR", "INPUT_MOVE_UD", "INPUT_MOVE_LEFT_ONLY", "INPUT_MOVE_RIGHT_ONLY",
            "INPUT_MOVE_UP_ONLY", "INPUT_MOVE_DOWN_ONLY", "INPUT_SPRINT", "INPUT_JUMP", "INPUT_DUCK",
            "INPUT_ENTER", "INPUT_VEH_EXIT", "INPUT_VEH_ACCELERATE", "INPUT_VEH_BRAKE", "INPUT_VEH_MOVE_LR",
            "INPUT_VEH_MOVE_UD", "INPUT_VEH_MOVE_LEFT_ONLY", "INPUT_VEH_MOVE_RIGHT_ONLY",
            "INPUT_VEH_MOVE_UP_ONLY", "INPUT_VEH_MOVE_DOWN_ONLY", "INPUT_VEH_FLY_YAW_LEFT",
            "INPUT_VEH_FLY_YAW_RIGHT", "INPUT_VEH_FLY_THROTTLE_UP", "INPUT_VEH_FLY_THROTTLE_DOWN",
        ] {
            controls::disable(g, Control::named(name));
        }
        let Some(c) = self.cam else { return Ok(()) };
        if on(T_FREECAM_SLOW) && !self.slowed {
            self.slowed = true;
            let _ = g.set_slow_motion(Some(0.1));
        } else if !on(T_FREECAM_SLOW) && self.slowed {
            self.slowed = false;
            let _ = apply_setting(g, S_GAME_SPEED);
        }
        // Teleport to it.
        if core::mem::take(&mut shared.borrow_mut().to_camera) {
            let ent = match me.vehicle()? {
                Some(v) => v.entity(),
                None => me.entity(),
            };
            c.stop_world_glide();
            let _ = ent.freeze(false);
            warp(g, self.pos, Some(self.yaw))?;
            let _ = ent.freeze(true);
            self.anchor = Some(self.pos);
        }
        // The dolly path.
        let dolly = shared.borrow().dolly;
        if let Some((seg, started)) = dolly {
            c.stop_world_glide();
            self.freecam_lens = None;
            let keys = shared.borrow().keyframes.clone();
            let now = g.now_ms();
            if seg + 1 >= keys.len() && !(on(T_DOLLY_LOOP) && keys.len() > 1) {
                shared.borrow_mut().dolly = None;
            } else {
                let next = (seg + 1) % keys.len();
                if started == 0 {
                    let _ = c.set_view(keys[seg]);
                    let _ = g.move_camera(&c, keys[next], (val(S_DOLLY_SECONDS) * 1000.0) as u32, zrox::Ease::InOut);
                    shared.borrow_mut().dolly = Some((seg, now));
                } else if now >= started + (val(S_DOLLY_SECONDS) * 1000.0) as u64 {
                    let v = keys[next];
                    self.pos = v.position;
                    self.yaw = v.rotation.yaw;
                    self.pitch = v.rotation.pitch;
                    let after = next;
                    if after + 1 >= keys.len() && !on(T_DOLLY_LOOP) {
                        shared.borrow_mut().dolly = None;
                    } else {
                        shared.borrow_mut().dolly = Some((after, 0));
                    }
                }
            }
            return Ok(());
        }
        if g.now_ms() >= self.freecam_recheck {
            self.freecam_recheck = g.now_ms() + 500;
            if !g.cutscene_active() && (!c.is_active() || !g.cameras_rendering()) {
                g.render_cameras(&c, 0)?;
            }
        }
        // Freecam consumes the movement controls while reading their raw axes.
        let dt = dt.min(0.05);
        let look_x = if typing { 0.0 } else { controls::raw_value(g, controls::LOOK_LR) };
        let look_y = if typing { 0.0 } else { controls::raw_value(g, controls::LOOK_UD) };
        let speed = val(S_CAM_SPEED) * if sprint { 4.0 } else { 1.0 };
        let roll = val(S_CAM_ROLL).to_radians();
        let vertical = i32::from(up) as f32 - i32::from(down) as f32;
        let movement = Vec3::new(-ahead, side, vertical);
        let rate = speed / movement.length().max(1.0);
        let input = zrox::__private::rt::cam_smooth::FlightInput {
            forward: movement.x * rate,
            right: movement.y * rate,
            vertical: movement.z * rate,
            yaw_per_second: -look_x * 2.2,
            pitch_per_second: -look_y * 1.8,
            roll,
        };
        let initial = Rotation { pitch: self.pitch, roll, yaw: self.yaw };
        let fov = val(S_CAM_FOV);
        if let Some((position, rot)) = zrox::__private::rt::cam_smooth::fly(c.id(), self.pos, initial, input) {
            self.pos = position;
            self.yaw = rot.yaw;
            self.pitch = rot.pitch;
            if self.freecam_lens.is_none_or(|(_, last)| last != fov) { c.set_fov(fov)?; }
            self.freecam_lens = Some((rot, fov));
            return Ok(());
        }
        self.yaw -= look_x * 2.2 * dt;
        self.pitch = (self.pitch - look_y * 1.8 * dt).clamp(-1.5, 1.5);
        let rot = Rotation { pitch: self.pitch, roll: val(S_CAM_ROLL).to_radians(), yaw: self.yaw };
        let fwd = zrox::look_direction(rot);
        let flat = libm::sqrtf(fwd.x * fwd.x + fwd.y * fwd.y).max(1e-3);
        let right = Vec3::new(fwd.y / flat, -fwd.x / flat, 0.0);
        let mut dir = fwd * -ahead + right * side;
        if up {
            dir = dir + Vec3::new(0.0, 0.0, 1.0);
        }
        if down {
            dir = dir + Vec3::new(0.0, 0.0, -1.0);
        }
        let length = dir.length();
        let position = if length > 0.001 { self.pos + dir * (speed * dt / length.max(1.0)) } else { self.pos };
        if position != self.pos || self.freecam_lens.is_none_or(|(last, _)| last != rot) {
            c.glide_world_pose(position, rot)?;
            self.pos = position;
        }
        if self.freecam_lens.is_none_or(|(_, last)| last != fov) {
            c.set_fov(fov)?;
        }
        self.freecam_lens = Some((rot, fov));
        Ok(())
    }

    /// The shared scale for the gameplay camera. Script cameras and cutscenes use their own FOV.
    fn field_of_view(&mut self, g: &Game<'_>) {
        // Drift mode has its own camera only in a vehicle: on foot the field of view applies.
        let in_vehicle = g.player().is_ok_and(|p| p.vehicle().is_ok_and(|v| v.is_some()));
        let drifting = crate::DRIFT_MODE.load(Relaxed) && in_vehicle;
        let busy = on(T_FREECAM) || drifting || self.view_cam.is_some() || g.cutscene_active();
        let native_first_person = crate::integrated_mods::first_person_loaded() && g.first_person_active();
        let scale = if busy || native_first_person { 1.0 } else { val(S_GAME_FOV) };
        if (scale - self.fov_scale).abs() > 1e-4 {
            match g.set_camera_fov_scale(scale) {
                Ok(()) => self.fov_scale = scale,
                Err(error) => {
                    zrox::log!("field of view: {error}");
                    self.fov_scale = scale; // don't ask again every tick
                }
            }
        }
    }

    /// First person, hood and bumper views.
    fn camera_view(&mut self, g: &Game<'_>, me: &zrox::Player<'_>) -> Result<()> {
        let mode = val(S_CAM_VIEW) as u8;
        let veh = me.vehicle()?;
        let target = match mode {
            // First person: from your eyes, on foot or in a vehicle (you face its way in a seat).
            1 => Some((me.entity(), Vec3::new(0.0, 0.2, 0.68), Vec3::new(0.0, 10.0, 0.6))),
            2 => veh.map(|v| (v.entity(), Vec3::new(0.0, 0.9, 1.05), Vec3::new(0.0, 15.0, 0.8))),
            3 => veh.map(|v| (v.entity(), Vec3::new(0.0, 2.4, 0.45), Vec3::new(0.0, 15.0, 0.45))),
            _ => None,
        };
        // The views only work with the free camera off, and in a vehicle with Drift mode off (on
        // foot, Drift mode's camera isn't used).
        let busy = on(T_FREECAM) || (crate::DRIFT_MODE.load(Relaxed) && veh.is_some());
        match target {
            Some((e, ride, look)) if !busy => {
                let key = (e.address(), mode);
                let fov = if mode == 1 { (70.0 * val(S_GAME_FOV)).clamp(30.0, 120.0) } else { 70.0 };
                if self.view_cam.map(|(_, address, mode, _)| (address, mode)) != Some(key) {
                    if let Some((c, _, _, _)) = self.view_cam.take() {
                        c.destroy();
                    }
                    let at = e.position()?;
                    let c = g.create_camera(at, Rotation { pitch: 0.0, roll: 0.0, yaw: e.heading()? }, fov)?;
                    c.attach_to(&e, ride)?;
                    c.point_at(&e, look)?;
                    let _ = g.keep_cameras_on_screen(true);
                    g.render_cameras(&c, 0)?;
                    self.view_cam = Some((c, key.0, key.1, fov));
                } else if let Some((c, _, _, applied_fov)) = self.view_cam.as_mut() {
                    if *applied_fov != fov {
                        c.set_fov(fov)?;
                        *applied_fov = fov;
                    }
                    if !c.is_rendering() {
                        let _ = g.render_cameras(&c, 0);
                    }
                }
            }
            _ => {
                if let Some((c, _, _, _)) = self.view_cam.take() {
                    if !busy {
                        let _ = g.keep_cameras_on_screen(false);
                        let _ = g.stop_rendering_cameras(0);
                    }
                    c.destroy();
                }
            }
        }
        Ok(())
    }
}

/// The horn (holding it boosts with Horn boost on).
const HORN: controls::Control = controls::Control::named("INPUT_VEH_HORN");

/// Drift mode came on: the free camera hands over to it.
pub fn drift_started() {
    set_on(T_FREECAM, false);
}

/// Character > Clothes: every named piece by slot, and the pieces seen on people.
pub fn clothing_page() -> Page {
    Extras::clothing_page()
}

/// Character > Ready-made outfits.
pub fn outfits_page(e: &mut Extras, g: &Game<'_>) -> Page {
    let rows = e.outfit_rows(g, "");
    Page::new(P_OUTFITS, "Ready-made outfits", rows).with_search()
}

/// Character > Tattoo studio.
/// Whether the free camera is on (the drift camera leaves it the view).
pub fn free_camera_on() -> bool {
    on(T_FREECAM)
}

