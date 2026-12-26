const DATA: &[u8] = include_bytes!("openvi-vehicle-mods.bin");
const RECORD_SIZE: usize = 12;

fn number(bytes: &[u8]) -> u32 {
    u32::from_le_bytes(bytes[..4].try_into().unwrap())
}

fn record(hash: u32) -> Option<(&'static [u8; RECORD_SIZE], &'static [u8])> {
    let split = 4 + number(DATA) as usize * RECORD_SIZE;
    let records = DATA[4..split].as_chunks::<RECORD_SIZE>().0;
    let index = records.binary_search_by_key(&hash, |row| number(row)).ok()?;
    Some((&records[index], &DATA[split..]))
}

pub fn slot(hash: u32) -> Option<u32> {
    record(hash).map(|(row, _)| number(&row[4..])).filter(|&slot| slot != 0)
}

pub fn name(hash: u32) -> Option<&'static str> {
    let (row, strings) = record(hash)?;
    let rest = strings.get(number(&row[8..]) as usize..)?;
    let len = rest.iter().position(|&b| b == 0)?;
    (len > 0).then(|| core::str::from_utf8(&rest[..len]).ok()).flatten()
}

fn named_record(data: &'static str, hash: u32) -> Option<&'static str> {
    data.lines().find_map(|line| {
        let (key, value) = line.split_once('|')?;
        (u32::from_str_radix(key, 16).ok()? == hash).then_some(value)
    })
}

pub fn shop_slot(hash: u32) -> Option<(&'static str, u8)> {
    // This slot sets the complete wheel assembly; the reference label is also used
    // for the safe, separate rims slot.
    if hash == 0x975a_c445 {
        return Some(("Wheels", 1));
    }
    let row = crate::reference_data::find(include_str!("vehicle-reference-slots.txt"), hash)
        .or_else(|| named_record(include_str!("vehicle-shop-slots.txt"), hash))?;
    let (group, name) = row.split_once('|')?;
    Some((name, group.parse().ok()?))
}

pub fn shop_name(hash: u32) -> Option<&'static str> {
    crate::reference_data::find(include_str!("vehicle-reference-names.txt"), hash)
        .or_else(|| name(hash)).or_else(|| named_record(include_str!("vehicle-shop-names.txt"), hash))
}

/// The parts shipped with the base and special kits for the exact model.
pub fn model_kit_parts(model: u64) -> impl Iterator<Item = u32> {
    let model = models().find(|name| zrox::Model::from_asset_name(name).is_some_and(|id| id.hash() == model));
    model.into_iter().flat_map(|model| {
        include_str!("vehicle-reference-model-parts.txt").lines()
            .filter_map(|row| row.split_once('|'))
            .filter(move |(name, _)| *name == model)
            .flat_map(|(_, parts)| parts.split(','))
            .filter_map(|hash| u32::from_str_radix(hash, 16).ok())
    })
}

pub fn live_slot(hash: u32) -> Option<u32> {
    let mut args = zrox::__private::rt::command::Args::new();
    args.u64(hash as u64);
    zrox::core_plugin::call_native_hash(0xAC7E_989C_A030_3B7A, &args)
        .map(|value| value.u32()).filter(|&slot| slot != 0 && slot != hash)
        .or_else(|| slot(hash))
}

pub fn models() -> impl Iterator<Item = &'static str> {
    include_str!("vehicle-models.txt").lines()
}

/// Weapon/turret configuration applied when spawning a military or emergency variant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeaponMode {
    /// Leave whatever weapons/turrets the factory preset includes.
    Default,
    /// Fit all specified weapon/turret mod items onto the spawned vehicle.
    Weaponized(&'static [u32]),
    /// Remove all specified weapon/turret mod items so the vehicle spawns unarmed.
    Unarmed(&'static [u32]),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Variant {
    pub model: &'static str,
    /// The preset's asset name; empty for a configuration known only by its id ([`Variant::hash`]).
    pub asset: &'static str,
    pub name: &'static str,
    /// The configuration's id when it has no asset name, such as a version seen on the street
    /// (0: the joaat of [`Variant::asset`], or base model when `asset` is also empty).
    pub hash: u32,
    /// Listed under Spawn Vehicle > Military.
    pub is_military: bool,
    /// Explicitly listed under Spawn Vehicle > Emergency (even without emergency words in `asset`).
    pub is_emg: bool,
    /// Weaponized or non-weaponized equipment override applied after spawn.
    pub weapon_mode: WeaponMode,
    /// Apply `hash` via `VEHICLE::_APPLY_VEHICLE_PRESET_BY_HASH` if the factory does not accept it.
    pub preset_apply: bool,
}

const APC_WEAPONS: &[u32] = &[0x7d49_571e, 0x07b6_16d2];
const BRIGADE_WEAPONS: &[u32] = &[0x4dab_e7f6];
const BUZZARD_WEAPONS: &[u32] = &[0x5212_2fc6, 0xcef4_1ea2];
const COASTGUARD_WEAPONS: &[u32] = &[0xf412_faf2];
const RHINO_WEAPONS: &[u32] = &[0xc94c_e5e2];
const RIDGWAY_TURRET_1: &[u32] = &[0x341d_e5d4];
const RIDGWAY_TURRET_2: &[u32] = &[0xdf4d_406f];
const RIDGWAY_ALL_WEAPONS: &[u32] = &[0x341d_e5d4, 0xdf4d_406f];
const SEASPARROW_WEAPONS: &[u32] = &[0xe5ce_5aa1, 0xae11_5261, 0xc2b5_2987, 0x9cb0_e25f];
const VALKYRIE_WEAPONS: &[u32] = &[0x42de_f39b, 0x34cd_5778, 0xf41b_5611];

const fn sp(
    model: &'static str,
    name: &'static str,
    hash: u32,
    is_military: bool,
    is_emg: bool,
    weapon_mode: WeaponMode,
) -> Variant {
    Variant {
        model,
        asset: "",
        name,
        hash,
        is_military,
        is_emg,
        weapon_mode,
        preset_apply: hash != 0,
    }
}

/// Weaponized, non-weaponized, military, police, emergency, coast guard and service variants
/// built from the game's verified mod-kit presets and vehicle weapon/turret definitions.
pub const SPECIAL_VARIANTS: &[Variant] = &[
    // --- Military & Weaponized Vehicles (Non-Weaponized + Weaponized + All Kit Presets) ---
    sp("apc", "APC (Non-Weaponized)", 0, true, false, WeaponMode::Unarmed(APC_WEAPONS)),
    sp("apc", "APC (Weaponized)", 0, true, false, WeaponMode::Weaponized(APC_WEAPONS)),
    sp("apc", "Military APC 1", 0x823f_16ee, true, false, WeaponMode::Unarmed(APC_WEAPONS)),
    sp("apc", "Military APC 1 (Weaponized)", 0x823f_16ee, true, false, WeaponMode::Weaponized(APC_WEAPONS)),
    sp("apc", "Military APC 2", 0xace2_c9df, true, false, WeaponMode::Unarmed(APC_WEAPONS)),
    sp("apc", "Military APC 2 (Weaponized)", 0xace2_c9df, true, false, WeaponMode::Weaponized(APC_WEAPONS)),
    sp("apc", "Police APC", 0xc144_5b20, false, true, WeaponMode::Unarmed(APC_WEAPONS)),
    sp("apc", "Police APC (Weaponized)", 0xc144_5b20, true, true, WeaponMode::Weaponized(APC_WEAPONS)),

    sp("brigade", "Brigade (Non-Weaponized)", 0, true, false, WeaponMode::Unarmed(BRIGADE_WEAPONS)),
    sp("brigade", "Brigade (Weaponized)", 0, true, false, WeaponMode::Weaponized(BRIGADE_WEAPONS)),
    sp("brigade", "Military Brigade 1", 0xcd60_b940, true, false, WeaponMode::Unarmed(BRIGADE_WEAPONS)),
    sp("brigade", "Military Brigade 1 (Weaponized)", 0xcd60_b940, true, false, WeaponMode::Weaponized(BRIGADE_WEAPONS)),
    sp("brigade", "Military Brigade 2", 0x8317_79c5, true, false, WeaponMode::Unarmed(BRIGADE_WEAPONS)),
    sp("brigade", "Military Brigade 2 (Weaponized)", 0x8317_79c5, true, false, WeaponMode::Weaponized(BRIGADE_WEAPONS)),
    sp("brigade", "Military Brigade 3", 0x534c_3554, true, false, WeaponMode::Unarmed(BRIGADE_WEAPONS)),
    sp("brigade", "Military Brigade 4", 0x0cd4_c351, true, false, WeaponMode::Unarmed(BRIGADE_WEAPONS)),
    sp("brigade", "Military Brigade 5", 0x90e2_cb6b, true, false, WeaponMode::Unarmed(BRIGADE_WEAPONS)),
    sp("brigade", "Police Brigade", 0x86a3_b6ed, false, true, WeaponMode::Unarmed(BRIGADE_WEAPONS)),
    sp("brigade", "Police Brigade (Weaponized)", 0x86a3_b6ed, true, true, WeaponMode::Weaponized(BRIGADE_WEAPONS)),

    sp("rhino", "Rhino Tank (Non-Weaponized)", 0, true, false, WeaponMode::Unarmed(RHINO_WEAPONS)),
    sp("rhino", "Rhino Tank (Weaponized)", 0, true, false, WeaponMode::Weaponized(RHINO_WEAPONS)),
    sp("rhino", "Rhino Tank Variant 1 (Weaponized)", 0x74d0_1722, true, false, WeaponMode::Weaponized(RHINO_WEAPONS)),
    sp("rhino", "Rhino Tank Variant 2 (Weaponized)", 0xb8ee_a7c8, true, false, WeaponMode::Weaponized(RHINO_WEAPONS)),
    sp("rhino", "Rhino Tank Variant 3 (Weaponized)", 0xaa27_8a3a, true, false, WeaponMode::Weaponized(RHINO_WEAPONS)),

    sp("ridgway", "Ridgway (Non-Weaponized)", 0, true, false, WeaponMode::Unarmed(RIDGWAY_ALL_WEAPONS)),
    sp("ridgway", "Ridgway (Weaponized - Turret 1)", 0, true, false, WeaponMode::Weaponized(RIDGWAY_TURRET_1)),
    sp("ridgway", "Ridgway (Weaponized - Turret 2)", 0, true, false, WeaponMode::Weaponized(RIDGWAY_TURRET_2)),
    sp("ridgway", "Military Ridgway 1", 0x97ec_0642, true, false, WeaponMode::Unarmed(RIDGWAY_ALL_WEAPONS)),
    sp("ridgway", "Military Ridgway 1 (Weaponized)", 0x97ec_0642, true, false, WeaponMode::Weaponized(RIDGWAY_TURRET_1)),
    sp("ridgway", "Military Ridgway 2", 0x5172_9ebf, true, false, WeaponMode::Unarmed(RIDGWAY_ALL_WEAPONS)),
    sp("ridgway", "Military Ridgway 2 (Weaponized)", 0x5172_9ebf, true, false, WeaponMode::Weaponized(RIDGWAY_TURRET_2)),

    sp("valkyrie", "Valkyrie (Non-Weaponized)", 0, true, false, WeaponMode::Unarmed(VALKYRIE_WEAPONS)),
    sp("valkyrie", "Valkyrie (Weaponized)", 0, true, false, WeaponMode::Weaponized(VALKYRIE_WEAPONS)),
    sp("valkyrie", "Military Valkyrie 1", 0x3a87_5396, true, false, WeaponMode::Unarmed(VALKYRIE_WEAPONS)),
    sp("valkyrie", "Military Valkyrie 1 (Weaponized)", 0x3a87_5396, true, false, WeaponMode::Weaponized(VALKYRIE_WEAPONS)),
    sp("valkyrie", "Military Valkyrie 2 (Weaponized)", 0x84f5_5045, true, false, WeaponMode::Weaponized(VALKYRIE_WEAPONS)),
    sp("valkyrie", "Military Valkyrie 3 (Weaponized)", 0x249f_a678, true, false, WeaponMode::Weaponized(VALKYRIE_WEAPONS)),
    sp("valkyrie", "Military Valkyrie 4 (Weaponized)", 0x12d6_02e5, true, false, WeaponMode::Weaponized(VALKYRIE_WEAPONS)),
    sp("valkyrie", "Military Valkyrie 5 (Weaponized)", 0xf370_222c, true, false, WeaponMode::Weaponized(VALKYRIE_WEAPONS)),

    sp("buzzard", "Buzzard (Non-Weaponized)", 0, true, false, WeaponMode::Unarmed(BUZZARD_WEAPONS)),
    sp("buzzard", "Buzzard (Weaponized)", 0, true, false, WeaponMode::Weaponized(BUZZARD_WEAPONS)),
    sp("buzzard", "Police Buzzard 1", 0xfb55_78d8, false, true, WeaponMode::Unarmed(BUZZARD_WEAPONS)),
    sp("buzzard", "Police Buzzard 1 (Weaponized)", 0xfb55_78d8, true, true, WeaponMode::Weaponized(BUZZARD_WEAPONS)),
    sp("buzzard", "Police Buzzard 2", 0xe168_1937, false, true, WeaponMode::Unarmed(BUZZARD_WEAPONS)),
    sp("buzzard", "Police Buzzard 3", 0xa9d7_b3af, false, true, WeaponMode::Unarmed(BUZZARD_WEAPONS)),
    sp("buzzard", "Police Buzzard 4", 0xedac_b07b, false, true, WeaponMode::Unarmed(BUZZARD_WEAPONS)),
    sp("buzzard", "Police Buzzard 5", 0x5630_c72c, false, true, WeaponMode::Unarmed(BUZZARD_WEAPONS)),

    sp("seasparrow", "Sea Sparrow (Non-Weaponized)", 0, true, false, WeaponMode::Unarmed(SEASPARROW_WEAPONS)),
    sp("seasparrow", "Sea Sparrow (Weaponized)", 0, true, false, WeaponMode::Weaponized(SEASPARROW_WEAPONS)),

    sp("coastguard", "Garda (Non-Weaponized)", 0, true, true, WeaponMode::Unarmed(COASTGUARD_WEAPONS)),
    sp("coastguard", "Garda (Weaponized)", 0, true, true, WeaponMode::Weaponized(COASTGUARD_WEAPONS)),
    sp("coastguard", "Coast Guard Garda 1", 0x0047_187a, false, true, WeaponMode::Unarmed(COASTGUARD_WEAPONS)),
    sp("coastguard", "Coast Guard Garda 1 (Weaponized)", 0x0047_187a, true, true, WeaponMode::Weaponized(COASTGUARD_WEAPONS)),
    sp("coastguard", "Coast Guard Garda 2", 0x2ed3_66e5, false, true, WeaponMode::Unarmed(COASTGUARD_WEAPONS)),
    sp("coastguard", "Coast Guard Garda 3", 0xc7af_9883, false, true, WeaponMode::Unarmed(COASTGUARD_WEAPONS)),
    sp("coastguard", "Police Garda 1", 0xc219_8d73, false, true, WeaponMode::Unarmed(COASTGUARD_WEAPONS)),
    sp("coastguard", "Police Garda 1 (Weaponized)", 0xc219_8d73, true, true, WeaponMode::Weaponized(COASTGUARD_WEAPONS)),
    sp("coastguard", "Police Garda 2", 0x34f7_7311, false, true, WeaponMode::Unarmed(COASTGUARD_WEAPONS)),
    sp("coastguard", "Police Garda 3", 0x1f83_156b, false, true, WeaponMode::Unarmed(COASTGUARD_WEAPONS)),
    sp("coastguard", "Police Garda 4", 0x5ee1_9c45, false, true, WeaponMode::Unarmed(COASTGUARD_WEAPONS)),

    sp("lazer", "P-996 Lazer Variant 1", 0x36ae_7e0f, true, false, WeaponMode::Default),
    sp("lazer", "P-996 Lazer Variant 2", 0xa0ea_d6dd, true, false, WeaponMode::Default),
    sp("lazer", "P-996 Lazer Variant 3", 0x5049_b598, true, false, WeaponMode::Default),

    sp("cargobob", "Military Cargobob 1", 0xb913_df25, true, false, WeaponMode::Default),
    sp("cargobob", "Military Cargobob 2", 0x47cb_c251, true, false, WeaponMode::Default),
    sp("cargobob", "Military Cargobob 3", 0xc759_12b4, true, false, WeaponMode::Default),
    sp("cargobob", "Military Cargobob 4", 0xb545_9413, true, false, WeaponMode::Default),
    sp("cargobob", "Military Cargobob 5", 0x5ef8_f509, true, false, WeaponMode::Default),

    sp("patriot3", "Military Patriot 1", 0x17f1_455e, true, false, WeaponMode::Default),
    sp("patriot3", "Military Patriot 2", 0x72d8_a125, true, false, WeaponMode::Default),
    sp("patriot3", "Military Patriot 3", 0x97ab_04db, true, false, WeaponMode::Default),
    sp("patriot3", "Military Patriot 4", 0x177a_4c8a, true, false, WeaponMode::Default),

    // --- Police, Emergency, Coast Guard, Lifeguard & Service Kit Variants ---
    sp("ambulance2", "Ambulance (Alternate)", 0xfa35_8ec9, false, true, WeaponMode::Default),
    sp("firetruk2", "Fire Engine (Pumper)", 0xc924_537c, false, true, WeaponMode::Default),
    sp("polmav", "Police Maverick 1", 0xeec5_6aeb, false, true, WeaponMode::Default),
    sp("polmav", "Police Maverick 2", 0x78e2_871e, false, true, WeaponMode::Default),
    sp("polmav", "Police Maverick 3", 0xfe2f_bd2c, false, true, WeaponMode::Default),
    sp("polmav", "Police Maverick 4", 0x6c95_38c4, false, true, WeaponMode::Default),
    sp("riot", "Police Riot 1", 0x0948_ac66, false, true, WeaponMode::Default),
    sp("riot", "Police Riot 2", 0x1786_48e1, false, true, WeaponMode::Default),
    sp("riot", "Police Riot 3", 0x07ec_61dc, false, true, WeaponMode::Default),
    sp("riot", "Police Riot (Alternate 1)", 0x3675_f43a, false, true, WeaponMode::Default),
    sp("riot", "Police Riot (Alternate 2)", 0xc727_ee13, false, true, WeaponMode::Default),
    sp("bison1800", "Police Bison 1800 1", 0x272b_583f, false, true, WeaponMode::Default),
    sp("bison1800", "Police Bison 1800 2", 0x916e_4c03, false, true, WeaponMode::Default),
    sp("blast", "Police Blast", 0x8254_81b7, false, true, WeaponMode::Default),
    sp("buffalo6", "Police Buffalo 1", 0x845c_4327, false, true, WeaponMode::Default),
    sp("buffalo6", "Police Buffalo 2", 0x84f2_9776, false, true, WeaponMode::Default),
    sp("buffalo6", "Police Buffalo 3", 0x6fcf_c207, false, true, WeaponMode::Default),
    sp("buffalo", "Police Buffalo Classic", 0x1fd2_cc6c, false, true, WeaponMode::Default),
    sp("coquette4", "Police Coquette D10", 0x5e3e_0034, false, true, WeaponMode::Default),
    sp("gauntlet4", "Police Gauntlet 1", 0x087d_0bc4, false, true, WeaponMode::Default),
    sp("gauntlet4", "Police Gauntlet 2", 0x829d_f565, false, true, WeaponMode::Default),
    sp("granger", "Police Granger", 0xf626_3cca, false, true, WeaponMode::Default),
    sp("granger3600lx", "Coast Guard Granger 3600LX", 0x09bb_8533, false, true, WeaponMode::Default),
    sp("landstalker2", "Police Landstalker XL", 0x82d4_a58c, false, true, WeaponMode::Default),
    sp("lowline", "Police Lowline 1", 0x25a2_17e7, false, true, WeaponMode::Default),
    sp("lowline", "Police Lowline 2", 0xfeb8_ca15, false, true, WeaponMode::Default),
    sp("lowline", "Police Lowline 3", 0xf8c7_de61, false, true, WeaponMode::Default),
    sp("lowline", "Police Lowline 4", 0xa8ce_1ef9, false, true, WeaponMode::Default),
    sp("lowline", "Police Lowline 5", 0x8fad_92a8, false, true, WeaponMode::Default),
    sp("lowline", "Police Lowline 6", 0xaa18_3385, false, true, WeaponMode::Default),
    sp("lurepredator", "Cutter Predator 1", 0x40a6_f545, false, true, WeaponMode::Default),
    sp("lurepredator", "Cutter Predator 2", 0x2ef3_51de, false, true, WeaponMode::Default),
    sp("lurepredator", "Police Lurepredator", 0x283e_04d0, false, true, WeaponMode::Default),
    sp("montagne", "Police Montagne", 0xb621_3fb3, false, true, WeaponMode::Default),
    sp("stanierg2", "Police Stanier G2 1", 0x8bde_041c, false, true, WeaponMode::Default),
    sp("stanierg2", "Police Stanier G2 2", 0x2ca2_74de, false, true, WeaponMode::Default),
    sp("stanierg2", "Police Stanier G2 3", 0x7f8a_e636, false, true, WeaponMode::Default),
    sp("stanierg2", "Police Stanier G2 4", 0xd751_92a7, false, true, WeaponMode::Default),
    sp("stanierg2", "Stanier G2 Taxi 1", 0x56c5_5834, false, false, WeaponMode::Default),
    sp("stanierg2", "Stanier G2 Taxi 2", 0x9b0d_3072, false, false, WeaponMode::Default),
    sp("stanierg2", "Stanier G2 Taxi 3", 0x6a50_1e37, false, false, WeaponMode::Default),
    sp("tempesta", "Police Tempesta", 0xaa5c_6802, false, true, WeaponMode::Default),
    sp("dinghy", "Police Como", 0x1574_86c9, false, true, WeaponMode::Default),
    sp("rhode", "Police Rhode", 0xad63_973a, false, true, WeaponMode::Default),
    sp("verus", "Lifeguard Verus", 0xd724_8959, false, true, WeaponMode::Default),
    sp("verus", "Police Verus", 0xb129_588a, false, true, WeaponMode::Default),
    sp("minivan", "Minivan Taxi", 0x1e35_84ff, false, false, WeaponMode::Default),
];

pub fn variants() -> impl Iterator<Item = Variant> {
    let base = include_str!("vehicle-variants.txt").lines().filter_map(|line| {
        let (model, rest) = line.split_once('|')?;
        let (asset, name) = rest.split_once('|')?;
        Some(Variant {
            model,
            asset,
            name,
            hash: 0,
            is_military: false,
            is_emg: false,
            weapon_mode: WeaponMode::Default,
            preset_apply: false,
        })
    });
    base.chain(SPECIAL_VARIANTS.iter().copied())
}

/// Models that are emergency vehicles themselves (ambulances, the fire engine, the police riot
/// truck, the police helicopter, the coast guard boat, the Brigade and the Stockade), whatever
/// class the game files them under: they are listed under Emergency. The game's vehicle tables
/// file these as emergency vehicles; the police, fire and EMS versions of ordinary models are
/// learned from the street (see `emergency_watch`).
pub const EMERGENCY_MODELS: &[&str] = &["ambulance", "ambulance2", "brigade", "coastguard", "firetruk2", "polmav", "riot", "stockade"];

/// Models that belong under Military (in addition to any vehicle whose class is Military or
/// that carries military/weaponized variants).
pub const MILITARY_MODELS: &[&str] = &["apc", "brigade", "cargobob", "lazer", "rhino", "ridgway", "valkyrie"];

/// Words in a preset's asset name that make it an emergency version (a police, fire, rescue or
/// similar one).
const EMERGENCY_WORDS: [&str; 16] = [
    "police", "sheriff", "trooper", "highwaypatrol", "swat", "noose", "fib", "fire", "ambulance", "paramedic",
    "rescue", "lifeguard", "coastguard", "parkranger", "ranger", "emergency",
];

impl Variant {
    /// The id the game knows the configuration by (0 when spawning the base model directly).
    pub fn id(self) -> u32 {
        if self.hash != 0 {
            self.hash
        } else if !self.asset.is_empty() {
            zrox::hash::joaat(self.asset)
        } else {
            0
        }
    }

    /// Whether it is an emergency version (explicit flag, seen on the street, or by asset name).
    pub fn is_emergency(self) -> bool {
        self.is_emg || (self.hash != 0 && !self.is_military && !self.preset_apply) || {
            let asset = self.asset.to_ascii_lowercase();
            // Short words must match whole ("fire" isn't "fireworks"); longer ones may start a word
            // ("policespecial").
            asset.split('_').any(|word| EMERGENCY_WORDS.iter().any(|w| word == *w || (w.len() >= 5 && word.starts_with(w))))
        }
    }

    pub fn config(self, model: zrox::Model) -> Option<u32> {
        use zrox::__private::rt::engine::vehicle_supports_variation;
        if self.hash != 0 {
            return vehicle_supports_variation(model.hash(), self.hash).then_some(self.hash);
        }
        if self.asset.is_empty() {
            return None;
        }
        let base = self.asset.rsplit_once("_preset").map_or(self.asset, |(base, _)| base);
        [self.asset, base].into_iter().map(zrox::hash::joaat)
            .find(|&key| vehicle_supports_variation(model.hash(), key))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emergency_presets_are_told_by_their_names() {
        let v = |asset| Variant {
            model: "m",
            asset,
            name: "n",
            hash: 0,
            is_military: false,
            is_emg: false,
            weapon_mode: WeaponMode::Default,
            preset_apply: false,
        };
        assert!(v("lurepredator_unique_policespecial_preset1").is_emergency());
        assert!(v("coquette4_excon_police_capri_preset1").is_emergency());
        assert!(!v("sovereign107_amb_fireman_preset1").is_emergency());
        assert!(!v("caddy_unique_pink_preset1").is_emergency());
        assert!(Variant {
            model: "m",
            asset: "",
            name: "n",
            hash: 7,
            is_military: false,
            is_emg: false,
            weapon_mode: WeaponMode::Default,
            preset_apply: false,
        }.is_emergency());
        assert_eq!(v("x").id(), zrox::hash::joaat("x"));
    }

    #[test]
    fn emergency_data_names_known_models() {
        let models: alloc::vec::Vec<&str> = models().collect();
        for name in EMERGENCY_MODELS {
            assert!(models.contains(name), "{name} isn't a vehicle model");
        }
        for name in MILITARY_MODELS {
            assert!(models.contains(name), "{name} isn't a vehicle model");
        }
        for variant in SPECIAL_VARIANTS {
            assert!(models.contains(&variant.model), "{} isn't a vehicle model", variant.model);
        }
        for model in ["apc", "brigade", "rhino", "ridgway", "valkyrie", "buzzard", "seasparrow", "coastguard"] {
            let has_armed = SPECIAL_VARIANTS.iter().any(|v| v.model == model && matches!(v.weapon_mode, WeaponMode::Weaponized(_)));
            let has_unarmed = SPECIAL_VARIANTS.iter().any(|v| v.model == model && matches!(v.weapon_mode, WeaponMode::Unarmed(_)));
            assert!(has_armed, "{model} missing weaponized variant");
            assert!(has_unarmed, "{model} missing non-weaponized variant");
        }
    }

    #[test]
    fn archive_records_are_sorted_and_searchable() {
        let count = number(DATA) as usize;
        assert!(count > 1000);
        let rows = DATA[4..4 + count * RECORD_SIZE].as_chunks::<RECORD_SIZE>().0;
        assert!(rows.windows(2).all(|pair| number(&pair[0]) < number(&pair[1])));
        let sample = rows.iter().find(|row| number(&row[4..]) != 0).unwrap();
        assert_eq!(slot(number(sample)), Some(number(&sample[4..])));
        assert_eq!(slot(0), None);
    }
}
