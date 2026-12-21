const CATALOG: &str = include_str!("appearance-reference.txt");

/// Lookup in a sorted text table without parsing or allocating the other rows.
pub fn find(data: &'static str, key: u32) -> Option<&'static str> {
    let (mut low, mut high) = (0, data.len());
    while low < high {
        let mid = low + (high - low) / 2;
        let bytes = data.as_bytes();
        let start = bytes[low..mid].iter().rposition(|&b| b == b'\n').map_or(low, |i| low + i + 1);
        let end = bytes[mid..high].iter().position(|&b| b == b'\n').map_or(high, |i| mid + i);
        let (hash, value) = data[start..end].split_once('|')?;
        match u32::from_str_radix(hash, 16).ok()?.cmp(&key) {
            core::cmp::Ordering::Equal => return Some(value.trim_end_matches('\r')),
            core::cmp::Ordering::Less => low = end.saturating_add(1),
            core::cmp::Ordering::Greater => high = start,
        }
    }
    None
}

#[derive(Clone, Copy)]
pub struct Appearance {
    pub category: u8,
    pub section: &'static str,
    pub name: &'static str,
    pub texture: Option<&'static str>,
    pub sex: u8,
    pub pack: u32,
}

fn parse(row: &'static str) -> Option<Appearance> {
    let mut fields = row.split('|');
    let category = fields.next()?.parse().ok()?;
    let section = fields.next()?;
    let name = fields.next()?;
    let texture = fields.next()?.trim();
    let sex = fields.next()?.parse().ok()?;
    let pack = u32::from_str_radix(fields.next()?, 16).ok()?;
    Some(Appearance { category, section, name, texture: (!texture.is_empty()).then_some(texture), sex, pack })
}

pub fn appearance(hash: u32) -> Option<Appearance> {
    parse(find(CATALOG, hash)?)
}

pub fn appearances() -> impl Iterator<Item = (u32, Appearance)> {
    CATALOG.lines().filter_map(|row| {
        let (hash, value) = row.split_once('|')?;
        Some((u32::from_str_radix(hash, 16).ok()?, parse(value)?))
    })
}

impl Appearance {
    pub fn group(self) -> usize {
        match self.category {
            0..=9 | 28..=29 => 3,
            10..=14 => 4,
            15..=16 => 5,
            17..=21 => 2,
            22..=27 => 6,
            30 => 11,
            31..=32 => 0,
            33..=34 | 41 => 8,
            38 => 7,
            _ => 1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imported_records_are_sorted_and_round_trip() {
        let mut previous = None;
        for (key, row) in appearances() {
            assert!(previous.is_none_or(|p| p < key));
            assert_eq!(appearance(key).unwrap().name, row.name);
            previous = Some(key);
        }
        assert!(appearance(0).is_none());
        assert!(appearance(u32::MAX).is_none());
    }
}
