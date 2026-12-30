//! Built-in **BBC Mods** menu (`Classic Mode`, `Undress Wheel`, `Mandy & Vicky Wardrobe Tab`,
//! `Chainsaw Weapon (WIP)`, and `VI CBBE - Body Studio & Naked Wardrobe`).
//!
//! Communicates with the companion native plugin `plugins/vitrainer-bbc.asi` over the C-ABI
//! bridge in `zrox::bbc_mods`. When external BBC Mod Manager (`bbc_mods.dll`) is detected,
//! every control locks read-only with `"Overridden by BBC Mod Manager"` so BBC stays in full
//! control. When BBC Mod Manager is absent, all 5 mods run standalone inside VITrainer and
//! persist their settings in VITrainer's `store.txt`.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, Ordering};

use zrox::bbc_mods as bridge;
use zrox::menu::{Event, Menu, Page, Row};
use zrox::{Game, Result};

pub const PAGE_ROOT: u32 = 910;
const PAGE_CLASSIC: u32 = 911;
const PAGE_CHAINSAW: u32 = 912;
const PAGE_VIBODY: u32 = 913;
const PAGE_VIBODY_SCULPT: u32 = 914;
const PAGE_VIBODY_CHEST: u32 = 915;
const PAGE_VIBODY_ABS: u32 = 916;
const PAGE_VIBODY_JASON: u32 = 917;
const PAGE_PHOTOMODE: u32 = 918;
const PAGE_VIBODY_SKIN: u32 = 919;
const PAGE_VIBODY_NPC: u32 = 920;
const PAGE_LUCIA: u32 = 940;
/// VISF (BBC's VI Sex Framework): its settings, its keyboard keys and its controller buttons.
const PAGE_VISF: u32 = 950;
const PAGE_VISF_KEYS: u32 = 951;
const PAGE_VISF_PAD: u32 = 952;
const PAGE_LUCIA_ANIMS: u32 = 941;
const LUCIA_TITLES: &[&str] = &["Twerk","Seductive Dance","Strip & Tease","Floor & Lounge","Flirt & Model","Custom Poses"];
const LUCIA_KEYS: &[&str] = &["lucia_emotes.slot0","lucia_emotes.slot1","lucia_emotes.slot2","lucia_emotes.slot3","lucia_emotes.slot4","lucia_emotes.slot5"];

const OVERRIDDEN_TEXT: &str = "Overridden by BBC Mod Manager";
const MISSING_TEXT: &str = "Plugin not loaded";

static SYNCED: AtomicBool = AtomicBool::new(false);

struct SwitchSpec {
    key: &'static str,
    store_key: &'static str,
    label: &'static str,
    desc: &'static str,
    default: bool,
}

struct ChoiceSpec {
    key: &'static str,
    store_key: Option<&'static str>,
    label: &'static str,
    desc: &'static str,
    default: usize,
}

const CLASSIC_SWITCHES: &[SwitchSpec] = &[
    SwitchSpec {
        key: "classic_mode.free_combat",
        store_key: "bbc.classic_mode.free_combat",
        label: "Free Combat",
        desc: "Guns work everywhere: no-weapon areas, calm zones, and protected targets no longer stop you.",
        default: false,
    },
    SwitchSpec {
        key: "classic_mode.steal_any_car",
        store_key: "bbc.classic_mode.steal_any_car",
        label: "Steal Any Car",
        desc: "Steal any vehicle using vanilla GTA 6 break-in/minigame mechanics, including neighborhood and locked cars (also active with Free Combat).",
        default: false,
    },
    SwitchSpec {
        key: "classic_mode.kill_essential",
        store_key: "bbc.classic_mode.kill_essential",
        label: "Kill Essential Characters",
        desc: "With Free Combat: the other protagonist, companions, and story characters can be hurt and killed.",
        default: false,
    },
    SwitchSpec {
        key: "classic_mode.kill_allies",
        store_key: "bbc.classic_mode.kill_allies",
        label: "Kill Mission Allies",
        desc: "With Free Combat: allies on your side in a mission can be targeted too.",
        default: false,
    },
    SwitchSpec {
        key: "classic_mode.free_karma",
        store_key: "bbc.classic_mode.free_karma",
        label: "Free Karma",
        desc: "No negative reputation or relationship changes from what you do.",
        default: false,
    },
    SwitchSpec {
        key: "classic_mode.reset_karma_positive",
        store_key: "bbc.classic_mode.reset_karma_positive",
        label: "Reset Karma & Relationship to Positive Max",
        desc: "Maxes Jason & Lucia's relationship (100/100) and resets all reputation/temperament stats to positive max immediately when enabled and on save load.",
        default: false,
    },
];

const UNDRESS_SWITCH: SwitchSpec = SwitchSpec {
    key: "undress.on",
    store_key: "bbc.undress.on",
    label: "Undress Wheel",
    desc: "Adds a dedicated CLOTHES tab at the top of the loadout wheel (WEAPONS | ITEMS | CLOTHES, cycled with RB / Q) with slots for Top, Bra / Pasties, Bottoms, Underwear, Shoes, and Accessories.",
    default: false,
};

const WARDROBE_MV_SWITCH: SwitchSpec = SwitchSpec {
    key: "wardrobe.mv_tab",
    store_key: "bbc.wardrobe.mv_tab",
    label: "Mandy & Vicky Wardrobe Tab",
    desc: "Adds a 'Mandy and Vicki' mix-and-match tab with 33 curated outfits & pieces to Lucia, Mandy, and Vicki's safehouse wardrobe.",
    default: false,
};

const CHAINSAW_ENABLED: SwitchSpec = SwitchSpec {
    key: "chainsaw.on",
    store_key: "bbc.chainsaw.on",
    label: "Chainsaw Weapon",
    desc: "Enables the playable gas Chainsaw on the native Weapon Wheel. Hold RT/LMB to rev & saw; hold LT+RT / RMB+LMB for a wide horizontal sweep.",
    default: false,
};

const CHAINSAW_AUTO_GRANT: SwitchSpec = SwitchSpec {
    key: "chainsaw.auto_grant",
    store_key: "bbc.chainsaw.auto_grant",
    label: "Auto-Grant to Weapon Wheel",
    desc: "Automatically adds the Chainsaw's Weapon Wheel slot to your inventory when loading into freeroam.",
    default: true,
};

const CHAINSAW_VFX: SwitchSpec = SwitchSpec {
    key: "chainsaw.vfx",
    store_key: "bbc.chainsaw.vfx",
    label: "Blood & Spark VFX",
    desc: "Triggers native GTA 6 blood spray, wound decals, vehicle metal sparks, and 2-stroke exhaust smoke.",
    default: true,
};

const CHAINSAW_RUMBLE: SwitchSpec = SwitchSpec {
    key: "chainsaw.rumble",
    store_key: "bbc.chainsaw.rumble",
    label: "Controller Rumble",
    desc: "Triggers native controller vibration when revving and sawing through targets.",
    default: true,
};

const CHAINSAW_SLOT: ChoiceSpec = ChoiceSpec {
    key: "chainsaw.slot",
    store_key: Some("bbc.chainsaw.slot"),
    label: "Weapon Wheel Slot",
    desc: "Select which standalone weapon slot becomes the Chainsaw (keeps your Hunting Knife untouched). Left/Right or Enter to change.",
    default: 0,
};

const CHAINSAW_WEDGE: ChoiceSpec = ChoiceSpec {
    key: "chainsaw.wedge",
    store_key: Some("bbc.chainsaw.wedge"),
    label: "Weapon Wheel Wedge",
    desc: "Choose whether the Chainsaw cycles inside the Melee wedge alongside your Knife or occupies the Longarm wedge. Left/Right or Enter to change.",
    default: 0,
};

const CHAINSAW_VOLUME: ChoiceSpec = ChoiceSpec {
    key: "chainsaw.volume",
    store_key: Some("bbc.chainsaw.volume"),
    label: "2-Stroke Engine Volume",
    desc: "Volume of the pull-start ignition, 2-stroke idle, rev scream, and cutting audio. Left/Right or Enter to change.",
    default: 2,
};

const VIBODY_ENABLED: SwitchSpec = SwitchSpec {
    key: "vi_body.enabled",
    store_key: "bbc.vi_body.enabled",
    label: "Enable Body Studio (Applies on Restart)",
    desc: "Enables Body Studio and its wardrobe controls on the next game launch.",
    default: false,
};

const VIBODY_NPCS: SwitchSpec = SwitchSpec {
    key: "vi_body.npcs",
    store_key: "bbc.vi_body.npcs",
    label: "Apply Presets to World NPCs",
    desc: "Also applies assigned body presets onto world and cutscene NPCs (Mandy, Vicky, Lucia, and Jason).",
    default: true,
};

const VIBODY_JASON_BODY: SwitchSpec = SwitchSpec {
    key: "vi_body.jason_body",
    store_key: "bbc.vi_body.jason_body",
    label: "Jason Body Presets",
    desc: "Turn off to keep Jason's in-game physique while face edits remain active.",
    default: true,
};

const VIBODY_UNCAPPED: SwitchSpec = SwitchSpec {
    key: "vi_body.uncapped",
    store_key: "",
    label: "Uncapped Slider Limits",
    desc: "Allow extreme body slider ranges beyond Rockstar's vanilla clamps for the active sculpt target.",
    default: false,
};

const VIBODY_PRESET_CHOICES: &[ChoiceSpec] = &[
    ChoiceSpec {
        key: "vi_body.mandy",
        store_key: None,
        label: "Mandy Auto-Load Preset",
        desc: "Body preset automatically applied to Mandy (Left/Right or Enter to cycle presets).",
        default: 0,
    },
    ChoiceSpec {
        key: "vi_body.vicky",
        store_key: None,
        label: "Vicky Auto-Load Preset",
        desc: "Body preset automatically applied to Vicky (Left/Right or Enter to cycle presets).",
        default: 0,
    },
    ChoiceSpec {
        key: "vi_body.lucia",
        store_key: None,
        label: "Lucia Auto-Load Preset",
        desc: "Body preset automatically applied to Lucia (Left/Right or Enter to cycle presets).",
        default: 0,
    },
    ChoiceSpec {
        key: "vi_body.jason",
        store_key: None,
        label: "Jason Auto-Load Preset",
        desc: "Body preset automatically applied to Jason, including male anatomy (Left/Right or Enter to cycle presets).",
        default: 0,
    },
];

const VIBODY_TARGET: ChoiceSpec = ChoiceSpec {
    key: "vi_body.target",
    store_key: None,
    label: "Sculpt Target Character",
    desc: "Which character the Body Sculpting sliders edit live (Active Player, Mandy, Vicky, Lucia, or Jason).",
    default: 0,
};

const VIBODY_NORMALS: ChoiceSpec = ChoiceSpec {
    key: "vi_body.normals",
    store_key: None,
    label: "Skin Normal / Abs Tier",
    desc: "Select Smooth, Athletic, Six-Pack Abs, or Heavy sculpted skin normals for the target character.",
    default: 0,
};

const CHEST_SLIDERS: &[ChoiceSpec] = &[
    ChoiceSpec { key: "vi_body.breasts", store_key: None, label: "Breasts / Bust Size", desc: "Native GTA 6 breast size morph (gcbreasts). Use Left/Right to scrub live.", default: 20 },
    ChoiceSpec { key: "vi_body.bheight", store_key: None, label: "Breast Height / Perk", desc: "Vertical breast lift & fullness (gcbreastheight). Use Left/Right to scrub live.", default: 20 },
    ChoiceSpec { key: "vi_body.bspace", store_key: None, label: "Breast Spacing", desc: "Horizontal breast spacing (gcbreastspacing). Use Left/Right to scrub live.", default: 20 },
    ChoiceSpec { key: "vi_body.cleavage", store_key: None, label: "Cleavage Push", desc: "Inner chest cleavage depth (gccleavage). Use Left/Right to scrub live.", default: 20 },
    ChoiceSpec { key: "vi_body.plastic", store_key: None, label: "Breast Roundness", desc: "High-set round breast shape (gcplasticbreasts). Use Left/Right to scrub live.", default: 20 },
    ChoiceSpec { key: "vi_body.butt", store_key: None, label: "Butt Size", desc: "Native glute projection & fullness (gcbutt). Use Left/Right to scrub live.", default: 20 },
    ChoiceSpec { key: "vi_body.hipw", store_key: None, label: "Hip Width", desc: "Hip & hourglass width (gchipwidth). Use Left/Right to scrub live.", default: 20 },
    ChoiceSpec { key: "vi_body.hiph", store_key: None, label: "Hip Height", desc: "Hip curve vertical height (gchipheight). Use Left/Right to scrub live.", default: 20 },
    ChoiceSpec { key: "vi_body.bbone", store_key: None, label: "Breast Hyper Bone", desc: "Multiplicative BM_L/R_Breast bone scale (100% = stock). Use Left/Right to scrub live.", default: 10 },
    ChoiceSpec { key: "vi_body.glbone", store_key: None, label: "Butt Hyper Bone", desc: "Multiplicative BM/MH_L/R_Butt bone scale (100% = stock). Use Left/Right to scrub live.", default: 10 },
];

const ABS_SLIDERS: &[ChoiceSpec] = &[
    ChoiceSpec { key: "vi_body.mabs", store_key: None, label: "Abs / Abdomen Muscle", desc: "Sculpted abs & core definition (gcmusclebelly). Use Left/Right to scrub live.", default: 20 },
    ChoiceSpec { key: "vi_body.mglutes", store_key: None, label: "Glutes Muscle", desc: "Athletic lifted glute muscle (gcmusclebutt). Use Left/Right to scrub live.", default: 20 },
    ChoiceSpec { key: "vi_body.mquads", store_key: None, label: "Thigh / Quad Muscle", desc: "Athletic thigh & quad definition (gcmusclethigh). Use Left/Right to scrub live.", default: 20 },
    ChoiceSpec { key: "vi_body.mchest", store_key: None, label: "Chest / Pec Muscle", desc: "Upper chest / pec muscle volume (gcmusclechest). Use Left/Right to scrub live.", default: 20 },
    ChoiceSpec { key: "vi_body.mbiceps", store_key: None, label: "Biceps Muscle", desc: "Upper arm biceps volume (gcmusclebiceps). Use Left/Right to scrub live.", default: 20 },
    ChoiceSpec { key: "vi_body.mshoulders", store_key: None, label: "Shoulders Muscle", desc: "Deltoid & shoulder width (gcmuscleshoulder). Use Left/Right to scrub live.", default: 20 },
    ChoiceSpec { key: "vi_body.wbelly", store_key: None, label: "Waist / Belly Weight", desc: "Midriff & belly fullness (negative = slimmer waist). Use Left/Right to scrub live.", default: 20 },
    ChoiceSpec { key: "vi_body.wmuffin", store_key: None, label: "Love Handles / Muffin", desc: "Side waist fullness (negative = tighter hourglass). Use Left/Right to scrub live.", default: 20 },
    ChoiceSpec { key: "vi_body.whip", store_key: None, label: "Hip Fullness", desc: "Soft hip curve fullness (gcweighthip). Use Left/Right to scrub live.", default: 20 },
    ChoiceSpec { key: "vi_body.wthigh", store_key: None, label: "Thigh Fullness", desc: "Thick soft thighs (gcweightthigh). Use Left/Right to scrub live.", default: 20 },
    ChoiceSpec { key: "vi_body.wbutt", store_key: None, label: "Butt Softness", desc: "Plush glute volume (gcweightbutt). Use Left/Right to scrub live.", default: 20 },
    ChoiceSpec { key: "vi_body.wchest", store_key: None, label: "Chest Fullness", desc: "Soft chest & bust weight (gcweightchest). Use Left/Right to scrub live.", default: 20 },
    ChoiceSpec { key: "vi_body.waistb", store_key: None, label: "Waist Hyper Bone", desc: "Multiplicative BM_Stomach bone scale (100% = stock). Use Left/Right to scrub live.", default: 10 },
    ChoiceSpec { key: "vi_body.thighb", store_key: None, label: "Thigh Hyper Bone", desc: "Multiplicative BM_L/R_Thigh bone scale (100% = stock). Use Left/Right to scrub live.", default: 10 },
    ChoiceSpec { key: "vi_body.mcalves", store_key: None, label: "Calf Muscle", desc: "Athletic calf muscle definition (gcmusclecalf).", default: 20 },
    ChoiceSpec { key: "vi_body.wcalf", store_key: None, label: "Calf Fullness", desc: "Lower-leg calf fullness & thickness (gcweightcalf).", default: 20 },
    ChoiceSpec { key: "vi_body.calfb", store_key: None, label: "Calf Hyper Bone", desc: "Multiplicative BM_L/R_Calf radial bone scale (100% = stock).", default: 10 },
];

const JASON_SLIDERS: &[ChoiceSpec] = &[
    ChoiceSpec { key: "vi_body.plen", store_key: None, label: "Jason Dick Length", desc: "Multiplicative MH_C_Penis shaft length (100% = stock). Use Left/Right to scrub live.", default: 10 },
    ChoiceSpec { key: "vi_body.pgirth", store_key: None, label: "Jason Dick Girth", desc: "Multiplicative MH_C_Penis girth / thickness (100% = stock). Use Left/Right to scrub live.", default: 10 },
    ChoiceSpec { key: "vi_body.phead", store_key: None, label: "Jason Glans / Head Size", desc: "Multiplicative MH_C_PenisHead scale (100% = stock). Use Left/Right to scrub live.", default: 10 },
    ChoiceSpec { key: "vi_body.scrot", store_key: None, label: "Jason Scrotum / Balls", desc: "Multiplicative MH_C_Scrotum & testicles scale (100% = stock). Use Left/Right to scrub live.", default: 10 },
];

const SKIN_CHOICES: &[ChoiceSpec] = &[
    ChoiceSpec { key: "vi_body.cellulite", store_key: None, label: "Cellulite", desc: "Native lower-body cellulite normal-map dimpling (0-100%).", default: 0 },
    ChoiceSpec { key: "vi_body.stretch_style", store_key: None, label: "Stretchmark Area", desc: "Native pure-normal stretchmarks on hips/thighs, butt, or full body.", default: 0 },
    ChoiceSpec { key: "vi_body.stretch_amt", store_key: None, label: "Stretchmarks Strength", desc: "Stretchmark normal-map intensity (0-100%).", default: 0 },
    ChoiceSpec { key: "vi_body.tan_style", store_key: None, label: "Tanlines Style", desc: "Native chromophore tanline / sunburn silhouette (Bikini, Halter, Tank & Shorts, Crop, Sunburn).", default: 0 },
    ChoiceSpec { key: "vi_body.tan_amt", store_key: None, label: "Tanlines Strength", desc: "Tanline / sunburn intensity (0-100%).", default: 0 },
    ChoiceSpec { key: "vi_body.body_sweat", store_key: None, label: "Body Sweat", desc: "Native the Xbox title glistening sweat & anatomical Mode 9 sweat sheen (0-100%, updates live).", default: 0 },
    ChoiceSpec { key: "vi_body.body_oil", store_key: None, label: "Body Oil", desc: "Native the Xbox title Mode 7 glossy body oil film across torso, arms, legs & light neck/face blend (0-100%, skin only).", default: 0 },
    ChoiceSpec { key: "vi_body.facepaint_style", store_key: None, label: "Facepaint Style", desc: "Native the Xbox title head decoration facepaint (renders cleanly under all native makeup across all 15 styles).", default: 0 },
    ChoiceSpec { key: "vi_body.facepaint_color", store_key: None, label: "Facepaint Color", desc: "Live RGB tint override for facepaint (Default, White, Porcelain, Black, Red, Pink, Gold, Green, Cyan, Blue, Purple, Silver).", default: 0 },
    ChoiceSpec { key: "vi_body.facepaint_finish", store_key: None, label: "Facepaint Finish", desc: "Smooth cosmetic surface finish for facepaint (Glossy, Wet Gloss, Satin, Matte â€” zero powdery grain).", default: 0 },
    ChoiceSpec { key: "vi_body.facepaint_opacity", store_key: None, label: "Facepaint Opacity", desc: "Native facepaint opacity (0-100%).", default: 0 },
    ChoiceSpec { key: "vi_body.pubic_style", store_key: None, label: "Pubic Hair Style", desc: "Native 3D strand pubic hair density (Default, Shaved, Light, Natural, Full Bush).", default: 0 },
    ChoiceSpec { key: "vi_body.pubic_color", store_key: None, label: "Pubic Hair Color", desc: "native in-game hair colour set override for pubic hair.", default: 0 },
    ChoiceSpec { key: "vi_body.armpit_style", store_key: None, label: "Armpit Hair Style", desc: "Native 3D strand armpit hair density (Default, Shaved, Stubble, Light, Regular, Thick).", default: 0 },
    ChoiceSpec { key: "vi_body.armpit_color", store_key: None, label: "Armpit Hair Color", desc: "native in-game hair colour set override for armpit hair.", default: 0 },
    ChoiceSpec { key: "vi_body.chest_hair", store_key: None, label: "Jason Chest Hair", desc: "Show or hide Jason's 3D chest hair independently of arm hair.", default: 0 },
    ChoiceSpec { key: "vi_body.arm_hair", store_key: None, label: "Jason Arm Hair", desc: "Show or hide Jason's 3D arm hair independently of chest hair.", default: 0 },
];

const NPC_SWITCHES: &[SwitchSpec] = &[
    SwitchSpec { key: "vi_body.obody.on", store_key: "", label: "Enable OBody NPC Switcher", desc: "Stare at any female NPC and press your keybind to open the native CBBE preset list window.", default: false },
    SwitchSpec { key: "vi_body.obody.hold", store_key: "", label: "Hold Targeted NPC Still", desc: "Pause the targeted NPC's walking while you browse CBBE presets so she stays in front of you.", default: false },
    SwitchSpec { key: "vi_body.obody.autodist", store_key: "", label: "World Auto-Distribution (Female NPCs)", desc: "Optional OBody NG style random CBBE preset distribution across spawned female street & club NPCs.", default: false },
];

const NPC_CHOICES: &[ChoiceSpec] = &[
    ChoiceSpec { key: "vi_body.obody.kb", store_key: None, label: "Keyboard Keybind", desc: "Key to open the live OBody preset list while staring at an NPC (default: O).", default: 0 },
    ChoiceSpec { key: "vi_body.obody.pad", store_key: None, label: "Controller Combo", desc: "Controller button combo to open OBody live (default: LB + D-Pad Down).", default: 0 },
    ChoiceSpec { key: "vi_body.obody.range", store_key: None, label: "Max Stare Range", desc: "Maximum distance in meters for staring at an NPC to target her.", default: 0 },
];

const LUCIA_SWITCHES: &[SwitchSpec] = &[
    SwitchSpec {key:"lucia_emotes.enabled",store_key:"",label:"Lucia Emotes",desc:"Toggle the native loadout wheel EMOTES tab for eligible player characters.",default:false},
    SwitchSpec {key:"lucia_emotes.expressions",store_key:"",label:"Facial Expressions",desc:"Apply native facial expressions during animations.",default:true},
    SwitchSpec {key:"lucia_emotes.move_to_cancel",store_key:"",label:"Move To Cancel",desc:"Cancel the current animation with WASD or the left stick.",default:true},
    SwitchSpec {key:"lucia_emotes.panim_jiggle",store_key:"",label:"Custom Pose Jiggle Physics",desc:"Enable the native runtime's physics during custom poses.",default:true},
];
const LUCIA_MOOD: ChoiceSpec = ChoiceSpec {key:"lucia_emotes.default_mood",store_key:None,label:"Facial Expression Mood",desc:"Choose the native mood. Left / Right adjusts it.",default:1};

const PHOTOMODE_UNLOCKED: SwitchSpec = SwitchSpec {
    key: "photo_mode.unlocked",
    store_key: "bbc.photo_mode.unlocked",
    label: "Unlocked Photomode",
    desc: "Removes Photo Mode camera distance, boundary, and collision limits so you can fly freely anywhere — including through walls, vehicles, and floors — and removes the 'Currently Unavailable' camera movement lock while naked.",
    default: false,
};

const PHOTOMODE_LIVE: SwitchSpec = SwitchSpec {
    key: "photo_mode.live",
    store_key: "bbc.photo_mode.live",
    label: "Live",
    desc: "When On, the game world keeps running live (peds, traffic, weather, physics, and animations continue) while Photo Mode is open without locking any inputs. When Off, the world freezes like default Photo Mode.",
    default: false,
};

const ALL_PERSISTED_SWITCHES: &[&SwitchSpec] = &[
    &CLASSIC_SWITCHES[0],
    &CLASSIC_SWITCHES[1],
    &CLASSIC_SWITCHES[2],
    &CLASSIC_SWITCHES[3],
    &CLASSIC_SWITCHES[4],
    &CLASSIC_SWITCHES[5],
    &UNDRESS_SWITCH,
    &WARDROBE_MV_SWITCH,
    &CHAINSAW_ENABLED,
    &CHAINSAW_AUTO_GRANT,
    &CHAINSAW_VFX,
    &CHAINSAW_RUMBLE,
    &VIBODY_ENABLED,
    &VIBODY_NPCS,
    &VIBODY_JASON_BODY,
    &PHOTOMODE_UNLOCKED,
    &PHOTOMODE_LIVE,
];

const ALL_PERSISTED_CHOICES: &[&ChoiceSpec] = &[
    &CHAINSAW_SLOT,
    &CHAINSAW_WEDGE,
    &CHAINSAW_VOLUME,
];

/// Main menu row for **BBC Mods**.
pub fn main_row() -> Row {
    Row::submenu("Mods").description("Integrated gameplay, camera, emote, transmission and Discord mods.")
}

/// Syncs saved VITrainer `bbc.*` toggles & choices into `vitrainer-bbc.asi` on game startup.
pub fn start(g: &Game<'_>) {
    if bridge::is_overridden() {
        zrox::log!("bbc_mods: Overridden by BBC Mod Manager (bbc_mods.dll loaded); syncing Unlocked Photomode only");
    }
    sync_saved_to_plugin(g);
    // The plugin may register its switches after the trainer's first script tick.
    // Apply the saved startup choice when it is actually ready.
    let mut tries = 0u32;
    g.every(1000, move |g| {
        tries += 1;
        sync_saved_to_plugin(g);
        let done = SYNCED.load(Ordering::Acquire) && (!bridge::optional_enabled(12) || visf_sync(g));
        Ok(if done || tries > 120 || bridge::is_overridden() { zrox::Flow::Stop } else { zrox::Flow::Continue })
    });
}

fn sync_saved_to_plugin(g: &Game<'_>) {
    if !bridge::is_plugin_loaded() || (!bridge::is_ready() && !bridge::is_overridden()) {
        return;
    }
    if SYNCED.swap(true, Ordering::AcqRel) {
        return;
    }
    let store = g.store();
    let overridden = bridge::is_overridden();
    for spec in ALL_PERSISTED_SWITCHES {
        if overridden && !spec.key.starts_with("photo_mode.") {
            continue;
        }
        let on = store.get_bool(spec.store_key).unwrap_or(spec.default);
        let key = if spec.key == "vi_body.enabled" { "vi_body.startup_enabled" } else { spec.key };
        let _ = bridge::set_switch(key, on);
    }
    if !overridden {
        for spec in ALL_PERSISTED_CHOICES {
            if let Some(sk) = spec.store_key {
                let idx = store
                    .get(sk)
                    .and_then(|s| s.parse::<usize>().ok())
                    .unwrap_or(spec.default);
                let _ = bridge::set_choice(spec.key, idx);
            }
        }
    }
    zrox::log!("bbc_mods: synced persisted BBC Mods settings into vitrainer-bbc.asi");
}

pub fn open(g: &Game<'_>, menu: &mut Menu) {
    sync_saved_to_plugin(g);
    menu.push(root_page(g));
}

fn lock_status() -> Option<&'static str> {
    if bridge::is_overridden() {
        Some(OVERRIDDEN_TEXT)
    } else if !bridge::is_ready() {
        Some(MISSING_TEXT)
    } else {
        None
    }
}

fn lock_status_for_key(key: &str) -> Option<&'static str> {
    if key.starts_with("lucia_emotes.") {
        if bridge::get_switch("lucia_emotes.enabled").is_some() { None } else if bridge::is_overridden() { Some(OVERRIDDEN_TEXT) } else { Some(MISSING_TEXT) }
    } else if key.starts_with("photo_mode.") {
        if bridge::is_plugin_loaded() {
            None
        } else {
            Some(MISSING_TEXT)
        }
    } else {
        lock_status()
    }
}

fn format_desc(desc: &str) -> String {
    match lock_status() {
        Some(status) => format!("{status} — {desc}"),
        None => String::from(desc),
    }
}

fn read_switch(g: &Game<'_>, spec: &SwitchSpec) -> bool {
    if lock_status_for_key(spec.key).is_some() {
        return false;
    }
    bridge::get_switch(spec.key).unwrap_or_else(|| {
        if spec.store_key.is_empty() {
            spec.default
        } else {
            g.store().get_bool(spec.store_key).unwrap_or(spec.default)
        }
    })
}

fn switch_row(g: &Game<'_>, spec: &SwitchSpec) -> Row {
    if let Some(status) = lock_status_for_key(spec.key) {
        Row::action(spec.label)
            .detail(status)
            .description(format!("{status} — {}", spec.desc))
    } else {
        Row::toggle(spec.label, read_switch(g, spec)).description(spec.desc)
    }
}

fn choice_row(spec: &ChoiceSpec) -> Row {
    if let Some(status) = lock_status_for_key(spec.key) {
        return Row::action(spec.label)
            .detail(status)
            .description(format_desc(spec.desc));
    }
    let idx = bridge::get_choice(spec.key).unwrap_or(spec.default);
    let label = bridge::choice_label(spec.key, idx).unwrap_or_else(|| format!("#{idx}"));
    Row::action(spec.label)
        .detail(label)
        .with_horizontal_adjustment(true)
        .description(spec.desc)
}

fn slider_row(spec: &ChoiceSpec) -> Row {
    if let Some(status) = lock_status() {
        return Row::action(spec.label)
            .detail(status)
            .description(format_desc(spec.desc));
    }
    let count = bridge::choice_count(spec.key).max(2);
    let idx = bridge::get_choice(spec.key).unwrap_or(spec.default).min(count - 1);
    let label = bridge::choice_label(spec.key, idx).unwrap_or_else(|| format!("#{idx}"));
    let pct = ((idx * 100) / (count - 1)).min(100) as u8;
    Row::action(spec.label)
        .detail(label)
        .with_slider(pct)
        .with_horizontal_adjustment(true)
        .description(spec.desc)
}

fn action_row(label: &str, desc: &str) -> Row {
    if let Some(status) = lock_status() {
        Row::action(label)
            .detail(status)
            .description(format_desc(desc))
    } else {
        Row::action(label).description(desc)
    }
}

fn submenu_row(label: &str, active_detail: String, desc: &str) -> Row {
    if let Some(status) = lock_status() {
        Row::submenu(label)
            .detail(status)
            .description(format_desc(desc))
    } else {
        Row::submenu(label)
            .detail(active_detail)
            .description(desc)
    }
}

const ROOT_OPT_INDEX: [usize; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 9, 10, 11, 12];

/// Whether the mod on this row of Mods was chosen in Setup.
fn root_row_chosen(row: usize) -> bool {
    use crate::integrated_mods::{chosen, LEGAL_OPEN_CARRY, RADIO_VOLUME};
    match row {
        // Volumetric Tire Smoke goes by its plugin.
        12 => true,
        13 => chosen(LEGAL_OPEN_CARRY),
        14 => chosen(RADIO_VOLUME),
        _ => ROOT_OPT_INDEX.get(row).is_none_or(|&opt| bridge::optional_enabled(opt)),
    }
}

pub fn native_fp_row() -> Row {
    if !bridge::optional_enabled(8) {
        Row::action("Native First Person")
            .detail("Not Installed")
            .description("Run VITrainer-Setup.exe and select Native First Person in Optional Mods to install it.")
    } else {
        Row::submenu("Native First Person")
            .description("Native first-person camera and individual FOV settings.")
    }
}

pub fn open_native_fp(g: &Game<'_>, menu: &mut Menu) {
    if !bridge::optional_enabled(8) {
        crate::say(g, "Native First Person was not selected during installation. Run VITrainer-Setup.exe and select it under Optional Mods.");
    } else {
        crate::integrated_mods::open(menu, crate::integrated_mods::FIRST_PERSON);
    }
}

fn root_page(g: &Game<'_>) -> Page {
    let classic_active = CLASSIC_SWITCHES
        .iter()
        .filter(|s| read_switch(g, s))
        .count();
    let classic_detail = if classic_active > 0 {
        format!("{classic_active} On")
    } else {
        String::from("Off")
    };
    let chainsaw_detail = if read_switch(g, &CHAINSAW_ENABLED) {
        String::from("On")
    } else {
        String::from("Off")
    };
    let vibody_detail = if read_switch(g, &VIBODY_ENABLED) {
        String::from("On")
    } else {
        String::from("Off")
    };
    let pm_unlocked = read_switch(g, &PHOTOMODE_UNLOCKED);
    let pm_live = read_switch(g, &PHOTOMODE_LIVE);
    let photomode_detail = match (pm_unlocked, pm_live) {
        (true, true) => String::from("On · Live"),
        (true, false) => String::from("On"),
        (false, true) => String::from("Live"),
        (false, false) => String::from("Off"),
    };
    let photomode_row = if bridge::is_plugin_loaded() {
        Row::submenu("Unlocked Photomode")
            .detail(photomode_detail)
            .description("Move the Photo Mode camera freely anywhere without collision or distance limits (including while naked), plus a Live world toggle.")
    } else {
        Row::submenu("Unlocked Photomode")
            .detail(MISSING_TEXT)
            .description("Plugin not loaded — Move the Photo Mode camera freely anywhere without collision or distance limits (including while naked), plus a Live world toggle.")
    };

    let mut page = Page::new(
        PAGE_ROOT,
        "Mods",
        vec![
            submenu_row(
                "Classic Mode",
                classic_detail,
                "Free Combat, Steal Any Car, Kill Essential Characters, Kill Mission Allies, Free Karma, and Positive Max Karma & Relationship Reset.",
            ),
            switch_row(g, &UNDRESS_SWITCH),
            switch_row(g, &WARDROBE_MV_SWITCH),
            submenu_row(
                "Chainsaw Weapon (WIP)",
                chainsaw_detail,
                "Playable gas Chainsaw on the native Weapon Wheel with pull-start 2-stroke engine audio, custom wheel icon, IK posing, blood & spark VFX, and controller rumble.",
            ),
            submenu_row(
                "VI CBBE - Body Studio & Naked Wardrobe",
                vibody_detail,
                "Native CBBE / BodySlide engine: live body morphs, hyper-bones, auto-load presets, Safehouse Wardrobe 'Body Studio' tab, and Wardrobe OUTFITS -> 'Naked' option.",
            ),
            photomode_row,
            Row::submenu("VI Emotes")
                .description("Turn the emote wheel on or off and configure emotes, music, and NPC sync."),
            match car_wardrobe_enabled() {
                Some(on) => Row::toggle("Car Trunk Wardrobe", on)
                    .description("Open the Safehouse Wardrobe from behind your vehicle."),
                None if bridge::is_overridden() => Row::action("Car Trunk Wardrobe").detail(OVERRIDDEN_TEXT)
                    .description("Use the BBC Mod Settings switch, or reinstall VITrainer to restore its compatible wardrobe bridge."),
                None => Row::action("Car Trunk Wardrobe").detail(MISSING_TEXT)
                    .description("The Car Trunk Wardrobe plugin has not initialized."),
            },
            Row::submenu("Discord RPC").description("Discord Rich Presence, display fields, presets and update alerts."),
            Row::submenu("Manual Transmission").description("Manual gearbox, clutch, shift bindings and gauge."),
            Row::submenu("Lucia Emotes").description("Native emote wheel, animation choices, custom poses and settings."),
            Row::submenu("VISF - VI Sex Framework").detail(visf_detail())
                .description("BBC's paired animation framework: animation packs, phone apps (WhatUp!, Fappages, Pester), companions, flirting, the strip club job and pole dancing, with all of its settings and keys."),
            crate::integrated_mods::tire_smoke_row(),
            Row::toggle("Legal Open Carry", crate::open_carry::enabled())
                .description("Hold a gun or wear it on your back and nobody minds, police included. Aiming at people, shooting and killing still get the usual reaction, and so does the gun while you are wanted."),
            crate::radio_volume::row(),
        ],
    );
    for (row_idx, row) in page.rows.iter_mut().enumerate() {
        if !root_row_chosen(row_idx) {
            *row = Row::action(row.label.clone()).detail("Not Installed")
                .description("Run VITrainer-Setup.exe and select this mod under Optional Mods.");
        }
    }
    page
}

// ---- VISF - VI Sex Framework ----------------------------------------------------------------

const VISF_GROUP: &str = "Intimacy";
/// VITrainer keeps VISF's settings as `bbc.visf.<key>` (the plugin itself saves nothing).
const VISF_STORE: &str = "bbc.visf.";
static VISF_SYNCED: AtomicBool = AtomicBool::new(false);

/// Which VISF page a setting is on: its controller buttons, its keyboard keys, or the main page.
fn visf_section(key: &str) -> u32 {
    if key.starts_with("intimacy.pad_") {
        PAGE_VISF_PAD
    } else if key.starts_with("intimacy.key_") && key != "intimacy.key_preset" {
        PAGE_VISF_KEYS
    } else {
        PAGE_VISF
    }
}

fn visf_entries(page: u32) -> Vec<bridge::Entry> {
    bridge::entries(VISF_GROUP).into_iter().filter(|e| visf_section(&e.key) == page).collect()
}

fn visf_detail() -> String {
    match bridge::get_switch("intimacy.enabled") {
        Some(true) => String::from("On"),
        Some(false) => String::from("Off"),
        None => String::from(lock_status().unwrap_or(MISSING_TEXT)),
    }
}

fn visf_store_key(key: &str) -> String {
    format!("{VISF_STORE}{key}")
}

/// Puts VITrainer's saved VISF settings into the plugin once it has registered them. VISF itself
/// starts switched off; VITrainer turns it on unless you've switched it off.
fn visf_sync(g: &Game<'_>) -> bool {
    if VISF_SYNCED.load(Ordering::Acquire) {
        return true;
    }
    if !bridge::is_ready() {
        return false;
    }
    let entries = bridge::entries(VISF_GROUP);
    if entries.is_empty() {
        return false;
    }
    let store = g.store();
    for e in &entries {
        let saved = store.get(&visf_store_key(&e.key)).and_then(|s| s.trim().parse::<u64>().ok());
        if e.choice {
            if let Some(index) = saved {
                let _ = bridge::set_choice(&e.key, index as usize);
            }
        } else {
            let on = store.get_bool(&visf_store_key(&e.key)).or((e.key == "intimacy.enabled").then_some(true));
            if let Some(on) = on {
                let _ = bridge::set_switch(&e.key, on);
            }
        }
    }
    VISF_SYNCED.store(true, Ordering::Release);
    zrox::log!("bbc_mods: VISF settings synced ({} rows)", entries.len());
    true
}

fn visf_page(g: &Game<'_>, page: u32) -> Page {
    visf_sync(g);
    let entries = visf_entries(page);
    let mut rows: Vec<Row> = entries
        .iter()
        .map(|e| {
            if e.choice {
                let index = bridge::get_choice(&e.key).unwrap_or(0);
                let value = bridge::choice_label(&e.key, index).unwrap_or_else(|| format!("#{index}"));
                Row::action(e.label.clone()).detail(value).with_horizontal_adjustment(true).description(e.help.clone())
            } else {
                Row::toggle(e.label.clone(), bridge::get_switch(&e.key).unwrap_or(false)).description(e.help.clone())
            }
        })
        .collect();
    if entries.is_empty() {
        let status = lock_status().unwrap_or("VISF has not registered its settings yet");
        rows.push(Row::action("VISF unavailable").detail(status)
            .description("VISF runs inside vitrainer-bbc.asi. Check logs/vitrainer-bbc.log if this stays."));
    }
    let title = match page {
        PAGE_VISF_KEYS => "VISF Keyboard Keys",
        PAGE_VISF_PAD => "VISF Controller Buttons",
        _ => "VISF - VI Sex Framework",
    };
    if page == PAGE_VISF && !entries.is_empty() {
        rows.push(Row::submenu("Keyboard Keys").description("The key for each VISF action (scenes, stages, speed, camera, outfit, packs)."));
        rows.push(Row::submenu("Controller Buttons").description("The controller button for each VISF action."));
    }
    Page::new(page, title, rows)
}

fn visf_event(g: &Game<'_>, menu: &mut Menu, event: &Event) -> Result<bool> {
    let (page, row) = match *event {
        Event::Selected { page, row } | Event::Toggled { page, row, .. } => (page, row),
        Event::Adjust { page, .. } => (page, menu.page().map_or(usize::MAX, |p| p.selected())),
        _ => return Ok(false),
    };
    if !(PAGE_VISF..=PAGE_VISF_PAD).contains(&page) {
        return Ok(false);
    }
    let entries = visf_entries(page);
    if page == PAGE_VISF && !entries.is_empty() && matches!(event, Event::Selected { .. }) {
        if row == entries.len() {
            menu.push(visf_page(g, PAGE_VISF_KEYS));
            return Ok(true);
        }
        if row == entries.len() + 1 {
            menu.push(visf_page(g, PAGE_VISF_PAD));
            return Ok(true);
        }
    }
    let Some(e) = entries.get(row) else {
        if entries.is_empty() { warn_locked(g, menu); }
        return Ok(true);
    };
    match *event {
        Event::Toggled { on, .. } if !e.choice => {
            if bridge::set_switch(&e.key, on) {
                g.store().set(&visf_store_key(&e.key), on)?;
                crate::say(g, &format!("{}: {}", e.label, if on { "On" } else { "Off" }));
            } else {
                crate::say(g, &format!("{}: could not update VISF", e.label));
            }
        }
        Event::Selected { .. } | Event::Adjust { .. } if e.choice => {
            let step: i64 = if matches!(event, Event::Adjust { right: false, .. }) { -1 } else { 1 };
            let count = bridge::choice_count(&e.key);
            if count > 0 {
                let cur = bridge::get_choice(&e.key).unwrap_or(0).min(count - 1);
                let next = (cur as i64 + step).rem_euclid(count as i64) as usize;
                if bridge::set_choice(&e.key, next) {
                    g.store().set(&visf_store_key(&e.key), next)?;
                    if let Some(label) = bridge::choice_label(&e.key, next) {
                        crate::say(g, &format!("{}: {label}", e.label));
                    }
                }
            }
        }
        _ => {}
    }
    refresh_visf_pages(g, menu);
    Ok(true)
}

fn refresh_visf_pages(g: &Game<'_>, menu: &mut Menu) {
    for page in [PAGE_VISF, PAGE_VISF_KEYS, PAGE_VISF_PAD] {
        if let Some(p) = menu.open_page_mut(page) {
            crate::refill(p, visf_page(g, page));
        }
    }
    if let Some(p) = menu.open_page_mut(PAGE_ROOT) {
        crate::refill(p, root_page(g));
    }
}

fn lucia_page(g: &Game<'_>) -> Page {
    let mut rows: Vec<Row> = LUCIA_SWITCHES.iter().map(|spec| switch_row(g,spec)).collect();
    rows.push(choice_row(&LUCIA_MOOD));
    for title in LUCIA_TITLES { rows.push(Row::submenu(*title).description("Select an animation from the native wheel catalog.")); }
    rows.push(Row::action("Stop Emote").description("Stop the active animation or pose."));
    rows.push(Row::action("Reload Custom Poses").description("Refresh the supplied and user-added pose files."));
    Page::new(PAGE_LUCIA,"Lucia Emotes",rows)
}
fn lucia_anim_page(slot:usize)->Page{
    let key=LUCIA_KEYS[slot];
    let active=bridge::get_choice(key);
    let rows=bridge::choice_labels(key).into_iter().enumerate().map(|(i,name)|
        Row::action(name).detail(if active==Some(i){"Active"}else{""}).description("Select to play. Select the active animation again to stop.")
    ).collect();
    Page::new(PAGE_LUCIA_ANIMS+slot as u32,LUCIA_TITLES[slot],rows)
}
pub fn refresh_lucia(menu:&mut Menu){
    let Some(page)=menu.page_mut() else{return;};
    if (PAGE_LUCIA_ANIMS..PAGE_LUCIA_ANIMS+LUCIA_KEYS.len() as u32).contains(&page.id){
        let active=bridge::get_choice(LUCIA_KEYS[(page.id-PAGE_LUCIA_ANIMS) as usize]);
        for (i,row) in page.rows.iter_mut().enumerate(){
            let detail=if active==Some(i){"Active"}else{""};
            if row.detail!=detail{row.detail=detail.into();}
        }
    }
}

fn car_wardrobe_enabled() -> Option<bool> {
    let address = unsafe { zrox::host::resolve_proc("car_wardrobe.dll", "vi_car_wardrobe_status") }?;
    // This export belongs to the bundled Car Trunk Wardrobe plugin.
    let status: extern "C" fn() -> i32 = unsafe { core::mem::transmute(address) };
    match status() {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    }
}

fn set_car_wardrobe(on: bool) -> bool {
    let Some(address) = (unsafe { zrox::host::resolve_proc("car_wardrobe.dll", "vi_car_wardrobe_set_enabled") }) else {
        return false;
    };
    // This export saves the setting and applies it to the running plugin.
    let set: extern "C" fn(i32) -> i32 = unsafe { core::mem::transmute(address) };
    set(i32::from(on)) == 1
}

fn photomode_page(g: &Game<'_>) -> Page {
    Page::new(
        PAGE_PHOTOMODE,
        "Unlocked Photomode",
        vec![
            switch_row(g, &PHOTOMODE_UNLOCKED),
            switch_row(g, &PHOTOMODE_LIVE),
        ],
    )
}

fn classic_page(g: &Game<'_>) -> Page {
    let rows: Vec<Row> = CLASSIC_SWITCHES
        .iter()
        .map(|spec| switch_row(g, spec))
        .collect();
    Page::new(PAGE_CLASSIC, "Classic Mode", rows)
}

fn chainsaw_page(g: &Game<'_>) -> Page {
    Page::new(
        PAGE_CHAINSAW,
        "Chainsaw Weapon (WIP)",
        vec![
            switch_row(g, &CHAINSAW_ENABLED),
            action_row(
                "Equip Chainsaw Now",
                "Grants and immediately equips the Chainsaw into your hands as soon as you close the menu.",
            ),
            switch_row(g, &CHAINSAW_AUTO_GRANT),
            choice_row(&CHAINSAW_SLOT),
            choice_row(&CHAINSAW_WEDGE),
            choice_row(&CHAINSAW_VOLUME),
            switch_row(g, &CHAINSAW_VFX),
            switch_row(g, &CHAINSAW_RUMBLE),
        ],
    )
}

fn vibody_page(g: &Game<'_>) -> Page {
    let mut rows = vec![
        switch_row(g, &VIBODY_ENABLED),
        switch_row(g, &VIBODY_NPCS),
        switch_row(g, &VIBODY_JASON_BODY),
    ];
    for spec in VIBODY_PRESET_CHOICES {
        rows.push(choice_row(spec));
    }
    rows.push(submenu_row(
        "Body Sculpting",
        String::new(),
        "Live Chest & Butt, Abs & Curves, and Jason Anatomy sliders, skin normal-map tier, uncapped mode, and saving custom presets.",
    ));
    rows.push(submenu_row("Skin & Hair", String::new(), "Live cosmetic surface, hair and facepaint controls."));
    rows.push(submenu_row("NPC Presets", String::new(), "Configure the NPC preset switcher and its shortcuts."));
    Page::new(PAGE_VIBODY, "VI CBBE - Body Studio & Naked Wardrobe", rows)
}

fn vibody_skin_page() -> Page {
    Page::new(PAGE_VIBODY_SKIN, "Skin & Hair", SKIN_CHOICES.iter().map(choice_row).collect())
}

fn vibody_npc_page(g: &Game<'_>) -> Page {
    let mut rows: Vec<Row> = NPC_SWITCHES.iter().map(|spec| switch_row(g, spec)).collect();
    rows.extend(NPC_CHOICES.iter().map(choice_row));
    rows.push(action_row("Clear Saved NPC Models", "Clear all persistent NPC preset assignments."));
    Page::new(PAGE_VIBODY_NPC, "NPC Presets", rows)
}

fn vibody_sculpt_page(g: &Game<'_>) -> Page {
    Page::new(
        PAGE_VIBODY_SCULPT,
        "VI CBBE Body Sculpting",
        vec![
            choice_row(&VIBODY_TARGET),
            choice_row(&VIBODY_NORMALS),
            switch_row(g, &VIBODY_UNCAPPED),
            submenu_row(
                "Chest & Butt Sliders",
                String::new(),
                "Live morph & hyper-bone sliders for breasts, height, spacing, cleavage, roundness, butt, and hips.",
            ),
            submenu_row(
                "Abs, Muscle & Curves Sliders",
                String::new(),
                "Live sliders for abs, glutes, quads, chest, biceps, shoulders, waist, love handles, and thighs.",
            ),
            submenu_row(
                "Jason Anatomy Sliders",
                String::new(),
                "Live multiplicative bone sliders for Jason's length, girth, glans size, and scrotum.",
            ),
            action_row(
                "Save & Auto-Load Sculpt Draft",
                "Saves your sculpted sliders under '<Character> Custom' and assigns it to auto-load.",
            ),
            action_row(
                "Save as New Preset",
                "Saves your sculpted sliders to a brand-new preset JSON file inside mods/body_studio/presets/.",
            ),
            action_row(
                "Reset Target Sliders to Stock",
                "Clears the active target character's custom draft and restores vanilla stock proportions.",
            ),
        ],
    )
}

fn sliders_page(id: u32, title: &str, specs: &[ChoiceSpec]) -> Page {
    let rows = specs.iter().map(slider_row).collect();
    Page::new(id, title, rows)
}

fn refresh_open_pages(g: &Game<'_>, menu: &mut Menu) {
    if let Some(p) = menu.open_page_mut(PAGE_ROOT) {
        crate::refill(p, root_page(g));
    }
    if let Some(p) = menu.open_page_mut(PAGE_CLASSIC) {
        crate::refill(p, classic_page(g));
    }
    if let Some(p) = menu.open_page_mut(PAGE_CHAINSAW) {
        crate::refill(p, chainsaw_page(g));
    }
    if let Some(p) = menu.open_page_mut(PAGE_VIBODY) {
        crate::refill(p, vibody_page(g));
    }
    if let Some(p) = menu.open_page_mut(PAGE_VIBODY_SCULPT) {
        crate::refill(p, vibody_sculpt_page(g));
    }
    if let Some(p) = menu.open_page_mut(PAGE_VIBODY_CHEST) {
        crate::refill(p, sliders_page(PAGE_VIBODY_CHEST, "Chest & Butt Sliders", CHEST_SLIDERS));
    }
    if let Some(p) = menu.open_page_mut(PAGE_VIBODY_ABS) {
        crate::refill(p, sliders_page(PAGE_VIBODY_ABS, "Abs, Muscle & Curves Sliders", ABS_SLIDERS));
    }
    if let Some(p) = menu.open_page_mut(PAGE_VIBODY_JASON) {
        crate::refill(p, sliders_page(PAGE_VIBODY_JASON, "Jason Anatomy Sliders", JASON_SLIDERS));
    }
    if let Some(p) = menu.open_page_mut(PAGE_VIBODY_SKIN) {
        crate::refill(p, vibody_skin_page());
    }
    if let Some(p) = menu.open_page_mut(PAGE_VIBODY_NPC) {
        crate::refill(p, vibody_npc_page(g));
    }
    if let Some(p) = menu.open_page_mut(PAGE_LUCIA) { crate::refill(p,lucia_page(g)); }
    if let Some(p) = menu.open_page_mut(PAGE_PHOTOMODE) {
        crate::refill(p, photomode_page(g));
    }
}

fn warn_locked(g: &Game<'_>, menu: &mut Menu) {
    if bridge::is_overridden() {
        crate::say(g, OVERRIDDEN_TEXT);
    } else {
        crate::say(g, "BBC Mods plugin (vitrainer-bbc.asi) is not loaded.");
    }
    refresh_open_pages(g, menu);
}

fn apply_switch(g: &Game<'_>, menu: &mut Menu, spec: &SwitchSpec, on: bool) -> Result<()> {
    if lock_status_for_key(spec.key).is_some() {
        warn_locked(g, menu);
        return Ok(());
    }
    if !spec.store_key.is_empty() {
        g.store().set(spec.store_key, on)?;
    }
    let ok = bridge::set_switch(spec.key, on);
    if !ok {
        crate::say(g, &format!("{}: could not update plugin state", spec.label));
    } else if spec.key == "vi_body.enabled" {
        crate::say(g, &format!("Body Studio: {} on next game restart", if on { "On" } else { "Off" }));
    } else if spec.key == "classic_mode.reset_karma_positive" && on {
        let _ = bridge::reset_karma_now();
        crate::say(g, "Karma & Relationship reset to positive max.");
    } else {
        crate::say(g, &format!("{}: {}", spec.label, if on { "On" } else { "Off" }));
    }
    refresh_open_pages(g, menu);
    Ok(())
}

fn step_choice(g: &Game<'_>, menu: &mut Menu, spec: &ChoiceSpec, delta: i32, wrap: bool) -> Result<()> {
    if lock_status_for_key(spec.key).is_some() {
        warn_locked(g, menu);
        return Ok(());
    }
    let count = bridge::choice_count(spec.key);
    if count == 0 {
        return Ok(());
    }
    let cur = bridge::get_choice(spec.key).unwrap_or(spec.default).min(count - 1);
    let next = if wrap {
        ((cur as i64 + delta as i64).rem_euclid(count as i64)) as usize
    } else {
        (cur as i64 + delta as i64).clamp(0, (count - 1) as i64) as usize
    };
    if bridge::set_choice(spec.key, next) {
        if let Some(sk) = spec.store_key {
            g.store().set(sk, format!("{next}"))?;
        }
        if let Some(label) = bridge::choice_label(spec.key, next) {
            crate::say(g, &format!("{}: {label}", spec.label));
        }
    }
    refresh_open_pages(g, menu);
    Ok(())
}

pub fn owns(page: u32) -> bool {
    (PAGE_ROOT..=PAGE_VIBODY_NPC).contains(&page) || (PAGE_LUCIA..PAGE_LUCIA_ANIMS+LUCIA_KEYS.len() as u32).contains(&page)
        || (PAGE_VISF..=PAGE_VISF_PAD).contains(&page)
}

pub fn event(
    g: &Game<'_>,
    menu: &mut Menu,
    scripts: &mut crate::scripts_mods::ScriptsMods,
    event: &Event,
) -> Result<bool> {
    let page = match *event {
        Event::Selected { page, .. }
        | Event::Toggled { page, .. }
        | Event::Adjust { page, .. } => page,
        _ => return Ok(false),
    };
    if let Event::Selected { page: PAGE_ROOT, row } | Event::Toggled { page: PAGE_ROOT, row, .. } = *event {
        if !root_row_chosen(row) {
            crate::say(g, "This mod was not selected during installation. Run VITrainer-Setup.exe and select it under Optional Mods.");
            return Ok(true);
        }
    }
    if crate::integrated_mods::event(g, menu, event)? {
        // Mods shows the tire smoke's On / Off next to its name.
        if page == crate::integrated_mods::TIRE_SMOKE {
            if let Some(p) = menu.open_page_mut(PAGE_ROOT) { crate::refill(p, root_page(g)); }
        }
        return Ok(true);
    }
    if crate::radio_volume::event(g, menu, event)? {
        if let Some(p) = menu.open_page_mut(PAGE_ROOT) { crate::refill(p, root_page(g)); }
        return Ok(true);
    }
    if visf_event(g, menu, event)? { return Ok(true); }
    if !owns(page) {
        return Ok(false);
    }

    match *event {
        // ---- Root Page ----
        Event::Selected { page: PAGE_ROOT, row } => match row {
            0 => menu.push(classic_page(g)),
            1 => warn_locked(g, menu),
            2 => warn_locked(g, menu),
            3 => menu.push(chainsaw_page(g)),
            4 => menu.push(vibody_page(g)),
            5 => menu.push(photomode_page(g)),
            6 => scripts.open_emotes(menu),
            7 => crate::say(g, if bridge::is_overridden() { "Car Trunk Wardrobe is managed by BBC Mod Manager." } else { "Car Trunk Wardrobe has not initialized. Check logs/car-wardrobe.log." }),
            8 => scripts.open_discord_rpc(menu),
            9 => crate::integrated_mods::open(menu, crate::integrated_mods::TRANSMISSION),
            10 => menu.push(lucia_page(g)),
            11 => menu.push(visf_page(g, PAGE_VISF)),
            12 => crate::integrated_mods::open_tire_smoke(g, menu),
            14 => crate::radio_volume::open(menu),
            _ => {}
        },
        Event::Toggled { page: PAGE_ROOT, row, on } => match row {
            1 => apply_switch(g, menu, &UNDRESS_SWITCH, on)?,
            2 => apply_switch(g, menu, &WARDROBE_MV_SWITCH, on)?,
            7 => {
                if !set_car_wardrobe(on) {
                    crate::say(g, "Could not save Car Trunk Wardrobe.");
                }
                refresh_open_pages(g, menu);
            }
            13 => {
                let done = crate::open_carry::set(g, on);
                refresh_open_pages(g, menu);
                match done {
                    Ok(()) => crate::say(g, if on { "Legal Open Carry: On" } else { "Legal Open Carry: Off" }),
                    Err(error) => crate::say(g, &alloc::format!("Legal Open Carry could not be changed: {error}")),
                }
            }
            _ => {}
        },

        Event::Toggled {page:PAGE_LUCIA,row,on} => {
            if let Some(spec)=LUCIA_SWITCHES.get(row){apply_switch(g,menu,spec,on)?;}
        }
        Event::Selected {page:PAGE_LUCIA,row} => {
            if lock_status_for_key("lucia_emotes.enabled").is_some(){
                crate::say(g,"Lucia Emotes is unavailable in the embedded runtime. Check the native plugin log or BBC Mod Manager.");
            }else if row==4{
                step_choice(g,menu,&LUCIA_MOOD,1,true)?;
            }else if (5..11).contains(&row){
                menu.push(lucia_anim_page(row-5));
            }else if row==11{
                let _=bridge::set_choice("lucia_emotes.slot7",0);
            }else if row==12{
                if bridge::set_switch("lucia_emotes.reload_poses",true){crate::say(g,"Custom poses reloaded.");}
            }
        }
        Event::Adjust {page:PAGE_LUCIA,right} => {
            if menu.page().is_some_and(|p|p.selected()==4){step_choice(g,menu,&LUCIA_MOOD,if right{1}else{-1},true)?;}
        }
        Event::Selected {page,row} if (PAGE_LUCIA_ANIMS..PAGE_LUCIA_ANIMS+LUCIA_KEYS.len() as u32).contains(&page) => {
            if bridge::get_switch("lucia_emotes.enabled")!=Some(true){
                crate::say(g,"Enable Lucia Emotes before selecting an animation.");
            }else{
                let key=LUCIA_KEYS[(page-PAGE_LUCIA_ANIMS)as usize];
                if row<bridge::choice_count(key)&&bridge::set_choice(key,row){
                    crate::say(g,"Requested animation. Available while an eligible character is on foot.");
                }
            }
        }
        // ---- Unlocked Photomode ----
        Event::Selected { page: PAGE_PHOTOMODE, .. } => {
            if !bridge::is_plugin_loaded() {
                warn_locked(g, menu);
            }
        }
        Event::Toggled { page: PAGE_PHOTOMODE, row, on } => match row {
            0 => apply_switch(g, menu, &PHOTOMODE_UNLOCKED, on)?,
            1 => apply_switch(g, menu, &PHOTOMODE_LIVE, on)?,
            _ => {}
        },

        // ---- Classic Mode ----
        Event::Selected { page: PAGE_CLASSIC, .. } => warn_locked(g, menu),
        Event::Toggled { page: PAGE_CLASSIC, row, on } => {
            if let Some(spec) = CLASSIC_SWITCHES.get(row) {
                apply_switch(g, menu, spec, on)?;
            }
        }

        // ---- Chainsaw Weapon (WIP) ----
        Event::Selected { page: PAGE_CHAINSAW, row } => match row {
            1 => {
                if lock_status().is_some() {
                    warn_locked(g, menu);
                } else {
                    if !read_switch(g, &CHAINSAW_ENABLED) {
                        apply_switch(g, menu, &CHAINSAW_ENABLED, true)?;
                    }
                    let _ = bridge::set_switch("chainsaw.equip_now", true);
                    crate::say(g, "Chainsaw queued — close menu to equip.");
                    refresh_open_pages(g, menu);
                }
            }
            3 => step_choice(g, menu, &CHAINSAW_SLOT, 1, true)?,
            4 => step_choice(g, menu, &CHAINSAW_WEDGE, 1, true)?,
            5 => step_choice(g, menu, &CHAINSAW_VOLUME, 1, true)?,
            _ => warn_locked(g, menu),
        },
        Event::Toggled { page: PAGE_CHAINSAW, row, on } => match row {
            0 => apply_switch(g, menu, &CHAINSAW_ENABLED, on)?,
            2 => apply_switch(g, menu, &CHAINSAW_AUTO_GRANT, on)?,
            6 => apply_switch(g, menu, &CHAINSAW_VFX, on)?,
            7 => apply_switch(g, menu, &CHAINSAW_RUMBLE, on)?,
            _ => {}
        },
        Event::Adjust { page: PAGE_CHAINSAW, right } => {
            let delta = if right { 1 } else { -1 };
            match menu.page().map(|p| p.selected()).unwrap_or(usize::MAX) {
                3 => step_choice(g, menu, &CHAINSAW_SLOT, delta, true)?,
                4 => step_choice(g, menu, &CHAINSAW_WEDGE, delta, true)?,
                5 => step_choice(g, menu, &CHAINSAW_VOLUME, delta, false)?,
                _ => {}
            }
        }

        // ---- VI CBBE - Body Studio & Naked Wardrobe ----
        Event::Selected { page: PAGE_VIBODY, row } => match row {
            3..=6 => {
                if let Some(spec) = VIBODY_PRESET_CHOICES.get(row - 3) {
                    step_choice(g, menu, spec, 1, true)?;
                }
            }
            7 => menu.push(vibody_sculpt_page(g)),
            8 => menu.push(vibody_skin_page()),
            9 => menu.push(vibody_npc_page(g)),
            _ => warn_locked(g, menu),
        },
        Event::Toggled { page: PAGE_VIBODY, row, on } => match row {
            0 => apply_switch(g, menu, &VIBODY_ENABLED, on)?,
            1 => apply_switch(g, menu, &VIBODY_NPCS, on)?,
            2 => apply_switch(g, menu, &VIBODY_JASON_BODY, on)?,
            _ => {}
        },
        Event::Adjust { page: PAGE_VIBODY, right } => {
            let delta = if right { 1 } else { -1 };
            let row = menu.page().map(|p| p.selected()).unwrap_or(usize::MAX);
            if (3..=6).contains(&row) {
                if let Some(spec) = VIBODY_PRESET_CHOICES.get(row - 3) {
                    step_choice(g, menu, spec, delta, true)?;
                }
            }
        }

        // ---- VI CBBE Body Sculpting ----
        Event::Selected { page: PAGE_VIBODY_SCULPT, row } => match row {
            0 => step_choice(g, menu, &VIBODY_TARGET, 1, true)?,
            1 => step_choice(g, menu, &VIBODY_NORMALS, 1, true)?,
            2 => warn_locked(g, menu),
            3 => menu.push(sliders_page(PAGE_VIBODY_CHEST, "Chest & Butt Sliders", CHEST_SLIDERS)),
            4 => menu.push(sliders_page(PAGE_VIBODY_ABS, "Abs, Muscle & Curves Sliders", ABS_SLIDERS)),
            5 => menu.push(sliders_page(PAGE_VIBODY_JASON, "Jason Anatomy Sliders", JASON_SLIDERS)),
            6 => {
                if lock_status().is_some() {
                    warn_locked(g, menu);
                } else {
                    let _ = bridge::set_choice("vi_body.save", 1);
                    crate::say(g, "Saved & assigned custom body preset.");
                    refresh_open_pages(g, menu);
                }
            }
            7 => {
                if lock_status().is_some() {
                    warn_locked(g, menu);
                } else {
                    let _ = bridge::set_choice("vi_body.save", 2);
                    crate::say(g, "Saved as new preset in mods/body_studio/presets/.");
                    refresh_open_pages(g, menu);
                }
            }
            8 => {
                if lock_status().is_some() {
                    warn_locked(g, menu);
                } else {
                    let _ = bridge::set_choice("vi_body.save", 3);
                    crate::say(g, "Reset target character body sliders to vanilla stock.");
                    refresh_open_pages(g, menu);
                }
            }
            _ => {}
        },
        Event::Toggled { page: PAGE_VIBODY_SCULPT, row: 2, on } => {
            apply_switch(g, menu, &VIBODY_UNCAPPED, on)?;
        }
        Event::Adjust { page: PAGE_VIBODY_SCULPT, right } => {
            let delta = if right { 1 } else { -1 };
            match menu.page().map(|p| p.selected()).unwrap_or(usize::MAX) {
                0 => step_choice(g, menu, &VIBODY_TARGET, delta, true)?,
                1 => step_choice(g, menu, &VIBODY_NORMALS, delta, true)?,
                _ => {}
            }
        }

        Event::Selected { page: PAGE_VIBODY_SKIN, row } => {
            if let Some(spec) = SKIN_CHOICES.get(row) { step_choice(g, menu, spec, 1, true)?; }
        }
        Event::Adjust { page: PAGE_VIBODY_SKIN, right } => {
            if let Some(spec) = menu.page().and_then(|p| SKIN_CHOICES.get(p.selected())) {
                step_choice(g, menu, spec, if right { 1 } else { -1 }, true)?;
            }
        }
        Event::Toggled { page: PAGE_VIBODY_NPC, row, on } => {
            if let Some(spec) = NPC_SWITCHES.get(row) { apply_switch(g, menu, spec, on)?; }
        }
        Event::Selected { page: PAGE_VIBODY_NPC, row } => {
            if let Some(spec) = row.checked_sub(NPC_SWITCHES.len()).and_then(|index| NPC_CHOICES.get(index)) {
                step_choice(g, menu, spec, 1, true)?;
            } else if row == NPC_SWITCHES.len() + NPC_CHOICES.len() && lock_status().is_none() {
                if bridge::set_choice("vi_body.obody.clear", 1) {
                    crate::say(g, "Cleared saved NPC model presets.");
                    refresh_open_pages(g, menu);
                }
            }
        }
        Event::Adjust { page: PAGE_VIBODY_NPC, right } => {
            if let Some(spec) = menu.page().and_then(|p| p.selected().checked_sub(NPC_SWITCHES.len())).and_then(|index| NPC_CHOICES.get(index)) {
                step_choice(g, menu, spec, if right { 1 } else { -1 }, true)?;
            }
        }

        // ---- Slider Submenus ----
        Event::Selected { page: PAGE_VIBODY_CHEST, row } => {
            if let Some(spec) = CHEST_SLIDERS.get(row) {
                step_choice(g, menu, spec, 1, false)?;
            }
        }
        Event::Adjust { page: PAGE_VIBODY_CHEST, right } => {
            let delta = if right { 1 } else { -1 };
            if let Some(row) = menu.page().map(|p| p.selected()) {
                if let Some(spec) = CHEST_SLIDERS.get(row) {
                    step_choice(g, menu, spec, delta, false)?;
                }
            }
        }
        Event::Selected { page: PAGE_VIBODY_ABS, row } => {
            if let Some(spec) = ABS_SLIDERS.get(row) {
                step_choice(g, menu, spec, 1, false)?;
            }
        }
        Event::Adjust { page: PAGE_VIBODY_ABS, right } => {
            let delta = if right { 1 } else { -1 };
            if let Some(row) = menu.page().map(|p| p.selected()) {
                if let Some(spec) = ABS_SLIDERS.get(row) {
                    step_choice(g, menu, spec, delta, false)?;
                }
            }
        }
        Event::Selected { page: PAGE_VIBODY_JASON, row } => {
            if let Some(spec) = JASON_SLIDERS.get(row) {
                step_choice(g, menu, spec, 1, false)?;
            }
        }
        Event::Adjust { page: PAGE_VIBODY_JASON, right } => {
            let delta = if right { 1 } else { -1 };
            if let Some(row) = menu.page().map(|p| p.selected()) {
                if let Some(spec) = JASON_SLIDERS.get(row) {
                    step_choice(g, menu, spec, delta, false)?;
                }
            }
        }

        _ => {}
    }

    Ok(true)
}
