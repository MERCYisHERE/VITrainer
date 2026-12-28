use super::*;

pub(super) const TITLE: &str = "game_scarlett_master.exe";

pub fn valid_game_dir(path: &Path) -> Option<PathBuf> {
    if !path.is_absolute() { return None; }
    let dir = if path_name_lower(path) == TITLE { path.parent()? } else { path };
    (safe_dir(dir) && safe_file(&dir.join(TITLE))).then(|| resolve_path(dir))
}

pub(super) fn small_text(path: &Path) -> Option<String> {
    use std::io::Read;
    if !safe_file(path) { return None; }
    let mut text = String::new();
    fs::File::open(path).ok()?.take(1024*1024 + 1).read_to_string(&mut text).ok()?;
    (text.len() <= 1024*1024).then(|| text.trim_start_matches('\u{feff}').to_owned())
}

pub(super) fn json_file(path: &Path) -> Option<serde_json::Value> {
    serde_json::from_str(&small_text(path)?).ok()
}

pub(super) fn toml_path(dir: &Path, file: &str, section: &str, key: &str) -> Option<PathBuf> {
    let config: toml::Table = toml::from_str(&small_text(&dir.join(file))?).ok()?;
    let value = config.get(section)?.get(key)?.as_str()?.trim();
    (!value.is_empty()).then(|| PathBuf::from(value))
}

fn pointer(path: &Path) -> Option<PathBuf> {
    let raw = small_text(path)?;
    valid_game_dir(Path::new(raw.lines().next()?.trim().trim_matches('"')))
}

pub(super) fn moonshot_source(dir: &Path) -> Option<PathBuf> {
    json_file(&dir.join("moonshot-setup.json"))
        .and_then(|j| valid_game_dir(Path::new(j.pointer("/source/dir")?.as_str()?)))
        .or_else(|| pointer(&dir.join("larp-game-dir.txt")))
        .or_else(|| pointer(&dir.join("native-vi-game-dir.txt")))
        .or_else(|| valid_game_dir(&toml_path(dir, "lmb.toml", "meta", "game_dir")?))
}

// Only literal assignments are hints. Never evaluate script text or expand commands.
pub(super) fn script_game(path: &Path) -> Option<PathBuf> {
    static ASSIGN: once_cell::sync::Lazy<regex::Regex> = once_cell::sync::Lazy::new(||
        regex::Regex::new(r#"(?im)^\s*@?(?:set\s+"?|\$env:)(?:DARNER|LARP|VICTORY)_GAME_DIR\s*=\s*["']?([^"'\r\n]+)"#).unwrap());
    let text = small_text(path)?;
    let value = ASSIGN.captures(&text)?.get(1)?.as_str().trim();
    let path = PathBuf::from(value);
    path.is_absolute().then_some(path)
}

fn json_game(path: &Path) -> Option<PathBuf> {
    let json = json_file(path)?;
    ["/paths/gameDir", "/paths/gameExe", "/game_dir", "/gameDir", "/exe"]
        .iter().find_map(|key| valid_game_dir(Path::new(json.pointer(key)?.as_str()?)))
}

fn local_game(dir: &Path) -> Option<PathBuf> {
    valid_game_dir(dir)
        .or_else(|| moonshot_source(dir))
        .or_else(|| ["Start-Darner.cmd","Launch-ReVIctory.bat","PLAY.cmd","START.cmd","play.ps1"]
            .iter().find_map(|name| valid_game_dir(&script_game(&dir.join(name))?)))
        .or_else(|| GAME_DIR_FILES.iter().find_map(|name| pointer(&dir.join(name))))
        .or_else(|| ["launcher-config.json","config.json","launcher.json"].iter().find_map(|name| json_game(&dir.join(name))))
        .or_else(|| valid_game_dir(&toml_path(dir, "victory.toml", "paths", "game_dir")?))
}

pub(super) fn global_game(env: Option<&EnvMap>) -> Option<PathBuf> {
    vodka_configs(env).iter().find_map(|p| json_game(p))
        .or_else(|| {
            let local = env_local_appdata(env)?;
            json_game(&local.join("VIctoryBogdy/launcher/config.json"))
                .or_else(|| json_game(&local.join("larpslop/settings.json")))
                .or_else(|| small_text(&local.join("revictory/launcher.txt"))?.lines()
                    .find_map(|line| valid_game_dir(Path::new(line.strip_prefix("exe=")?.trim()))))
        })
        .or_else(|| ["DARNER_GAME_DIR","LARP_GAME_DIR","VICTORY_GAME_DIR"].iter()
            .find_map(|key| valid_game_dir(Path::new(&env_value(env,key)?))))
}

fn siblings(parent: &Path) -> Vec<PathBuf> {
    if parent.parent().is_none() || !safe_dir(parent) { return vec![]; }
    let Ok(entries) = fs::read_dir(parent) else { return vec![] };
    let mut dirs: Vec<_> = entries.flatten().filter_map(|entry| {
        if !entry.file_type().ok()?.is_dir() { return None; }
        let path = entry.path();
        let name = path_name_lower(&path);
        if name.starts_with('.') || name.starts_with('$') || name.contains("cache")
            || matches!(name.as_str(), "data"|"tools"|"logs"|"target"|"node_modules"|"mods"|"plugins"|"scripts")
            || !safe_dir(&path) { return None; }
        #[cfg(windows)]
        if entry.metadata().ok()?.file_attributes() & 2 != 0 { return None; }
        Some(path)
    }).take(200).collect();
    dirs.sort();
    dirs
}

pub(super) fn resolve_game_folder(dir: &Path, launcher: Option<&Path>, saved: Option<&Path>, env: Option<&EnvMap>) -> Option<PathBuf> {
    saved.and_then(valid_game_dir)
        .or_else(|| local_game(dir))
        .or_else(|| launcher.and_then(local_game))
        .or_else(|| dir.parent().and_then(local_game))
        .or_else(|| global_game(env))
        .or_else(|| {
            let package = launcher.unwrap_or(dir);
            [Some(package), Some(dir), dir.parent()].into_iter().flatten()
                .filter_map(Path::parent).find_map(|parent| siblings(parent).iter().find_map(|d| valid_game_dir(d)))
        })
}

pub fn discover_installs(env: Option<&EnvMap>, custom: &[String], saved: &Path) -> (Vec<RunnerInstall>,Option<PathBuf>) {
    let mut installs = detect_base(env);
    let saved_installs = resolve_saved_custom_runners(custom,&installs);
    let mut game = valid_game_dir(saved);
    let mut parents = Vec::new();
    for item in installs.iter().chain(&saved_installs) {
        let dir = &item.runner_dir;
        let launcher = item.launcher_dir.as_deref().unwrap_or(dir);
        game = game.or_else(|| local_game(dir)).or_else(|| local_game(launcher));
        for package in [dir.as_path(),launcher] {
            if let Some(parent) = package.parent() {
                if !is_env_profile_root(parent,env) && path_name_lower(parent) != "versions" {
                    parents.push(parent.to_owned());
                }
            }
        }
    }
    game = game.or_else(|| global_game(env));
    if let Some(parent) = game.as_deref().and_then(Path::parent) { parents.push(parent.to_owned()); }
    let mut seen: HashSet<_> = installs.iter().map(|i| norm_path_key(&i.runner_dir)).collect();
    for parent in dedupe_dirs(parents) {
        for candidate in siblings(&parent) {
            game = game.or_else(|| valid_game_dir(&candidate));
            if has_raw_game_files(&candidate) || seen.contains(&norm_path_key(&candidate)) { continue; }
            let Ok(mut item) = add_custom_runner(&candidate) else { continue };
            // Manual add accepts an unknown single executable. Automatic scans must not.
            if !item.runner_exe.as_deref().is_some_and(|exe| matches_known_runner_pattern(&path_name_lower(exe)))
                && find_script_hook_exe(&candidate).is_none() && !lmb_setup(&candidate)
                && !is_dilih_sidecar_dir(&item.runner_dir)
                && !(has_native_markers(&item.runner_dir) && find_native_launcher(&item.runner_dir).is_some()) {
                continue;
            }
            item.is_custom = false;
            item.detected_by = "sibling-scan".into();
            game = game.or_else(|| local_game(&item.runner_dir)).or_else(|| local_game(&candidate));
            add_install(&mut installs,&mut seen,item);
        }
    }
    for item in saved_installs { add_install(&mut installs,&mut seen,item); }
    (installs, game)
}
