//! Where the game is, for VISE on SUSPECT.
//!
//! VISE looks for the game's own pictures (its menu's background is one) beside itself and beside the
//! runner's program. SUSPECT has both in the user's profile, away from the game, but VISE takes the folder
//! from `VISE_GAME_DIR` as well. VITrainer's setup writes it to `game-dir.txt` there.

use std::path::{Path, PathBuf};

const VAR: &str = "VISE_GAME_DIR";

fn folder_in(text: &str) -> Option<PathBuf> {
    let line = text.trim_start_matches('\u{feff}').lines().next()?.trim().trim_matches('"').trim();
    (!line.is_empty()).then(|| PathBuf::from(line))
}

fn has_game(dir: &Path) -> bool {
    dir.is_absolute() && dir.join("data").join("ttdb").join("ui").join("ttdb_ui.ttpf").is_file()
}

/// Call once, when the plugin starts: VISE looks later. What is set already stays.
#[cfg(windows)]
pub fn tell_vise() {
    if std::env::var_os(VAR).is_some() {
        return;
    }
    let Some(home) = bbc_mods::start::mods_home() else { return };
    let Some(dir) = std::fs::read_to_string(home.join("game-dir.txt")).ok().as_deref().and_then(folder_in) else { return };
    if has_game(&dir) {
        // SAFETY: on Windows the system guards these itself.
        unsafe { std::env::set_var(VAR, &dir) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_the_setup_writes() {
        assert_eq!(folder_in("G:\\Games\\GTA VI\\AMERICAS\n"), Some(PathBuf::from("G:\\Games\\GTA VI\\AMERICAS")));
        assert_eq!(folder_in("\u{feff}\"D:\\GTA 6\"\r\n"), Some(PathBuf::from("D:\\GTA 6")));
        assert_eq!(folder_in("  \r\n"), None);
        assert_eq!(folder_in(""), None);
    }
}
