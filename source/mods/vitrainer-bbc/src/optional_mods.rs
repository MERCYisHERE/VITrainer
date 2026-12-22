//! Installer-controlled optional component availability. Stable row order matches the Mods menu.
use std::sync::OnceLock;

const ALL: u32 = (1 << 13) - 1;
static SELECTION: OnceLock<u32> = OnceLock::new();

fn parse_mask(text: &str) -> Option<u32> {
    text.lines().find_map(|line| {
        let (key, value) = line.trim().split_once('=')?;
        if !key.trim().eq_ignore_ascii_case("mask") { return None; }
        value.trim().parse::<u32>().ok().filter(|mask| *mask <= ALL)
    })
}

pub fn enabled(row: usize) -> bool {
    let mask = *SELECTION.get_or_init(|| {
        let Some(root) = super::rpc::root() else { return ALL; };
        match std::fs::read_to_string(root.join("plugins/VITrainer-OptionalMods.ini")) {
            Ok(text) => parse_mask(&text).unwrap_or_else(|| {
                tracing::warn!("Optional mod selection is invalid; optional modules are disabled");
                0
            }),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => ALL,
            Err(error) => { tracing::warn!("Optional mod selection unreadable: {error}"); 0 }
        }
    });
    row < 13 && mask & (1 << row) != 0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn checkbox_masks() {
        assert_eq!(parse_mask("[VITrainer]\nmask=8191\n"), Some(ALL));
        assert_eq!(parse_mask("mask=0"), Some(0));
        assert_eq!(parse_mask("mask=256"), Some(256));
        assert_eq!(parse_mask("mask=8192"), None);
        assert_eq!(parse_mask("mask=bad"), None);
    }
}
