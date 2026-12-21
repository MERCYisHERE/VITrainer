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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Variant {
    pub model: &'static str,
    /// The preset's asset name; empty for a configuration known only by its id ([`Variant::hash`]).
    pub asset: &'static str,
    pub name: &'static str,
    /// The configuration's id when it has no asset name, such as a version seen on the street
    /// (0: the joaat of [`Variant::asset`]).
    pub hash: u32,
}

pub fn variants() -> impl Iterator<Item = Variant> {
    include_str!("vehicle-variants.txt").lines().filter_map(|line| {
        let (model, rest) = line.split_once('|')?;
        let (asset, name) = rest.split_once('|')?;
        Some(Variant { model, asset, name, hash: 0 })
    })
}

/// Models that are emergency vehicles themselves (ambulances, the fire engine, the police riot
/// truck, the police helicopter, the coast guard boat, the Brigade and the Stockade), whatever
/// class the game files them under: they are listed under Emergency. The game's vehicle tables
/// file these as emergency vehicles; the police, fire and EMS versions of ordinary models are
/// learned from the street (see `emergency_watch`).
pub const EMERGENCY_MODELS: &[&str] = &["ambulance", "ambulance2", "brigade", "coastguard", "firetruk2", "polmav", "riot", "stockade"];

/// Words in a preset's asset name that make it an emergency version (a police, fire, rescue or
/// similar one).
const EMERGENCY_WORDS: [&str; 16] = [
    "police", "sheriff", "trooper", "highwaypatrol", "swat", "noose", "fib", "fire", "ambulance", "paramedic",
    "rescue", "lifeguard", "coastguard", "parkranger", "ranger", "emergency",
];

impl Variant {
    /// The id the game knows the configuration by.
    pub fn id(self) -> u32 {
        if self.hash != 0 { self.hash } else { zrox::hash::joaat(self.asset) }
    }

    /// Whether it is an emergency version (by its asset name, or seen on the street as one).
    pub fn is_emergency(self) -> bool {
        self.hash != 0 || {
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
        let v = |asset| Variant { model: "m", asset, name: "n", hash: 0 };
        assert!(v("lurepredator_unique_policespecial_preset1").is_emergency());
        assert!(v("coquette4_excon_police_capri_preset1").is_emergency());
        assert!(!v("sovereign107_amb_fireman_preset1").is_emergency());
        assert!(!v("caddy_unique_pink_preset1").is_emergency());
        assert!(Variant { model: "m", asset: "", name: "n", hash: 7 }.is_emergency());
        assert_eq!(v("x").id(), zrox::hash::joaat("x"));
    }

    #[test]
    fn emergency_data_names_known_models() {
        let models: alloc::vec::Vec<&str> = models().collect();
        for name in EMERGENCY_MODELS {
            assert!(models.contains(name), "{name} isn't a vehicle model");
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
