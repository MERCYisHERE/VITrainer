//! The stance categories and measurements attached to the game's vehicle shop parts.

use alloc::{format, string::String, vec, vec::Vec};

use zrox::menu::Row;
use zrox::Game;

pub const GROUP: u8 = 11;
pub const PAGE: u32 = 495;

/// Universal suspension and ride height slots available in `vehicle-stance-values.bin`
/// (supplied on motorcycles and non-shop wheeled vehicles whose mod kits omit them).
pub const SUSPENSION_SLOTS: [u32; 3] = [
    0xe6de_018f, // Suspension
    0x5dab_d1fe, // Front Ride Height
    0xd2ba_6a19, // Rear Ride Height
];

/// Returns every universal measured part hash stored for `slot` in `vehicle-stance-values.bin`.
pub fn universal_parts(slot: u32) -> Vec<u32> {
    let records = include_bytes!("vehicle-stance-values.bin").as_chunks::<16>().0;
    let key = |bytes: &[u8]| u32::from_le_bytes(bytes[..4].try_into().unwrap());
    let mut out = Vec::new();
    for row in records {
        if key(row) == slot {
            let part = key(&row[4..]);
            if part != 0 && !out.contains(&part) {
                out.push(part);
            }
        }
    }
    out
}

pub const SLOTS: &[(u32, &str)] = &[
    (0x2210_2152, "Camber"),
    (0xf75a_745a, "Front Camber"),
    (0x96c9_2330, "Rear Camber"),
    (0x2709_d15c, "Track Width"),
    (0x4533_1854, "Front Spacers"),
    (0x7c20_a488, "Rear Spacers"),
    (0x8b99_c9bc, "Wheel Spacing"),
    (0xe2cc_7268, "Front Wheel Spacing"),
    (0x7925_9ac6, "Rear Wheel Spacing"),
    (0x6132_676b, "Rim Offset"),
    (0x53c7_22e4, "Front Rim Offset"),
    (0x3db9_8196, "Rear Rim Offset"),
    (0x39d5_e253, "Rim Size"),
    (0xc603_838c, "Front Rim Size"),
    (0x8cbb_1281, "Rear Rim Size"),
    (0x70cc_453c, "Wheel Radius"),
    (0x011a_656d, "Front Wheel Radius"),
    (0xf58f_0e57, "Rear Wheel Radius"),
    (0xaff3_4718, "Wheel Width"),
    (0x5b3d_6626, "Front Wheel Width"),
    (0x3e67_c803, "Rear Wheel Width"),
    (0x5dab_d1fe, "Front Ride Height"),
    (0xd2ba_6a19, "Rear Ride Height"),
    (0xe6de_018f, "Suspension"),
    (0xe03d_fe17, "Factory Suspension"),
];

pub fn name(slot: u32) -> Option<&'static str> {
    SLOTS.iter().find(|&&(key, _)| key == slot).map(|&(_, name)| name)
}

pub fn order(slot: u32) -> usize {
    SLOTS.iter().position(|&(key, _)| key == slot).unwrap_or(SLOTS.len())
}

// Each record is (slot, part, primary value, secondary value). Values use hundredths of a
// degree, tenths of a millimeter, or tenths of a percent according to the slot.
// In GTA 6's wheel physics, positive raw camber tilts the top of the wheel inward (negative
// camber visually), so camber slots negate the raw value so Left = negative and Right = positive.
fn measurement(slot: u32, part: u32) -> Option<(i32, i32)> {
    let records = include_bytes!("vehicle-stance-values.bin").as_chunks::<16>().0;
    let key = |bytes: &[u8]| u32::from_le_bytes(bytes[..4].try_into().unwrap());
    let i = records.binary_search_by_key(&(slot, part), |row| (key(row), key(&row[4..]))).ok()?;
    let row = &records[i];
    let mut primary = key(&row[8..]) as i32;
    let secondary = key(&row[12..]) as i32;
    if matches!(slot, 0x2210_2152 | 0xf75a_745a | 0x96c9_2330) {
        primary = -primary;
    }
    Some((primary, secondary))
}

fn mm(amount: i32) -> String {
    if amount % 10 == 0 { format!("{:+}", amount / 10) }
    else { format!("{:+.1}", amount as f64 / 10.0) }
}

fn measured_label(slot: u32, primary: i32, secondary: i32) -> String {
    match slot {
        0x2210_2152 | 0xf75a_745a | 0x96c9_2330 => format!("{:+.2}°", primary as f64 / 100.0),
        0x2709_d15c | 0x4533_1854 | 0x7c20_a488 if secondary != 0 =>
            format!("{} / {} mm", mm(primary), mm(secondary)),
        0x39d5_e253 | 0xc603_838c | 0x8cbb_1281 => format!("{:.0}% ratio", primary as f64 / 10.0),
        _ => format!("{} mm", mm(primary)),
    }
}

#[derive(Clone)]
struct Choice {
    part: Option<u32>,
    label: String,
    measure: Option<(i32, i32)>,
}

pub struct Slider {
    pub slot: u32,
    name: String,
    choices: Vec<Choice>,
}

impl Slider {
    pub fn new(g: &Game<'_>, slot: u32, name: String, parts: &[u32], factory_has_part: bool) -> Self {
        let stock_sort = match slot {
            0x39d5_e253 | 0xc603_838c | 0x8cbb_1281 => None,
            _ => Some((0, 0)),
        };
        let baseline = if factory_has_part { "Original Setup" } else { "Stock" };
        let mut choices = vec![Choice { part: None, label: baseline.into(), measure: stock_sort }];
        choices.extend(parts.iter().map(|&part| {
            let value = measurement(slot, part);
            let label = value.map_or_else(
                || {
                    super::part_name(g, part)
                        .or_else(|| super::vehicle_assets::shop_name(part).map(String::from))
                        .filter(|name| name.chars().any(|ch| ch.is_alphabetic())
                            && !name.split_whitespace().last().is_some_and(|word| word.parse::<u32>().is_ok()))
                        .unwrap_or_else(|| String::from("Unmeasured Preset"))
                },
                |(primary, secondary)| measured_label(slot, primary, secondary),
            );
            Choice { part: Some(part), label, measure: value }
        }));
        choices.sort_by(|a, b| match (a.measure, b.measure) {
            (Some(a), Some(b)) => a.cmp(&b),
            (Some(_), None) if b.part.is_some() => core::cmp::Ordering::Less,
            (None, Some(_)) if a.part.is_some() => core::cmp::Ordering::Greater,
            _ => match (a.part, b.part) {
                (None, Some(_)) => core::cmp::Ordering::Less,
                (Some(_), None) => core::cmp::Ordering::Greater,
                _ => super::garage::natural_cmp(&a.label, &b.label),
            },
        });
        Self { slot, name, choices }
    }

    pub fn fitted(&self, installed: &[u32]) -> usize {
        self.choices.iter().position(|choice| choice.part.is_some_and(|part| installed.contains(&part)))
            .or_else(|| self.choices.iter().position(|choice| choice.part.is_none()))
            .unwrap_or(0)
    }

    pub fn is_stock(&self, selected: usize) -> bool {
        self.choices[selected].part.is_none()
    }

    pub fn step(&self, current: usize, right: bool) -> usize {
        if right { (current + 1).min(self.choices.len() - 1) } else { current.saturating_sub(1) }
    }

    pub fn label(&self, selected: usize) -> String {
        format!("{}: {}", self.name, self.choices[selected].label)
    }

    pub fn parts(&self, selected: usize, stock: impl FnOnce() -> Vec<u32>) -> Vec<u32> {
        self.choices[selected].part.map_or_else(stock, |part| vec![part])
    }

    pub fn row(&self, value: usize, preview: bool, failed: bool, physical_radius: Option<String>) -> Row {
        let choice = &self.choices[value];
        let selected = physical_radius.unwrap_or_else(|| choice.label.clone());
        let detail = if failed { format!("{selected} · Unavailable") }
            else if preview { format!("{selected} · Preview") }
            else { selected };
        let controls = match self.slot {
            0x2709_d15c | 0x4533_1854 | 0x7c20_a488 =>
                "Shows track and spacer offsets where the preset adjusts both.",
            0x39d5_e253 | 0xc603_838c | 0x8cbb_1281 =>
                "Shows the current rim radius once the game fits the selected size.",
            0x70cc_453c | 0x011a_656d | 0xf58f_0e57 =>
                "Shows the fitted radius. A pending preview shows its change from stock.",
            0x5dab_d1fe | 0xd2ba_6a19 | 0xe6de_018f =>
                "Ride height is shown as a change from stock.",
            _ => "",
        };
        Row::action(self.name.clone()).detail(detail)
            .with_slider((value * 100 / (self.choices.len() - 1).max(1)) as u8)
            .description(format!("D-pad Left / Right to preview. A to apply. {controls}"))
    }
}

pub fn physical_radius(
    slot: u32,
    wheels: &[Option<zrox::__private::rt::engine::WheelRadii>; 6],
) -> Option<String> {
    let (rim, axle) = match slot {
        0x39d5_e253 => (true, None),
        0xc603_838c => (true, Some(0)),
        0x8cbb_1281 => (true, Some(4)),
        0x70cc_453c => (false, None),
        0x011a_656d => (false, Some(0)),
        0xf58f_0e57 => (false, Some(4)),
        _ => return None,
    };
    let read_axle = |axle: usize| {
        wheels[axle..axle + 2].iter().flatten().next().map(|wheel| {
            let radius = if rim { wheel.rim } else { wheel.tire };
            libm::roundf(radius * 1000.0) as u32
        })
    };
    if let Some(axle) = axle {
        return read_axle(axle).map(|radius| format!("{radius} mm Radius"));
    }
    match (read_axle(0), read_axle(4)) {
        (Some(front), Some(rear)) if front != rear => Some(format!("F {front} / R {rear} mm")),
        (Some(radius), _) | (_, Some(radius)) => Some(format!("{radius} mm Radius")),
        (None, None) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn physical_sizes_show_the_correct_axle_and_units() {
        use zrox::__private::rt::engine::WheelRadii;
        let wheels = [
            Some(WheelRadii { tire: 0.31, rim: 0.2 }), None, None, None,
            Some(WheelRadii { tire: 0.33, rim: 0.23 }), None,
        ];
        assert_eq!(physical_radius(0x8cbb_1281, &wheels).as_deref(), Some("230 mm Radius"));
        assert_eq!(physical_radius(0x70cc_453c, &wheels).as_deref(), Some("F 310 / R 330 mm"));
    }

    #[test]
    fn archive_values_render_as_dimensions() {
        let value = measurement(0x011a_656d, 0x042b_5ea8).unwrap();
        assert_eq!(measured_label(0x011a_656d, value.0, value.1), "+37.5 mm");
        assert_eq!(measured_label(0x4533_1854, 1000, 1600), "+100 / +160 mm");
        assert_eq!(measured_label(0xf75a_745a, -516, 0), "-5.16°");
        assert_eq!(measured_label(0xc603_838c, 730, 0), "73% ratio");
        let front = measurement(0x5dab_d1fe, 0x8565_8fbe).unwrap();
        let rear = measurement(0xd2ba_6a19, 0xfa11_83d2).unwrap();
        assert_eq!(measured_label(0x5dab_d1fe, front.0, front.1), "-10 mm");
        assert_eq!(measured_label(0xd2ba_6a19, rear.0, rear.1), "-20 mm");
    }

    #[test]
    fn universal_suspension_parts_cover_lower_and_raise_for_bikes() {
        for slot in SUSPENSION_SLOTS {
            let parts = universal_parts(slot);
            assert!(parts.len() >= 50, "slot {slot:08x} had only {} items", parts.len());
            let values: Vec<i32> = parts.iter().filter_map(|&p| measurement(slot, p).map(|(v, _)| v)).collect();
            assert!(values.iter().any(|&v| v < 0), "slot {slot:08x} missing lowered values");
            assert!(values.iter().any(|&v| v > 0), "slot {slot:08x} missing raised values");
        }
    }
}

