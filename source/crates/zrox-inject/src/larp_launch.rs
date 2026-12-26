//! Starts the stock Larp executable with the same title arguments as its batch files.
//! VITrainer's settings are confined to the child process.
//!
//! VODKA (a Larp fork: `vodka.exe` with `vodka-launcher.exe` beside it) keeps its own settings,
//! runtimes and save and cache folders in its launcher: VITrainer opens that launcher, you press
//! Play, and VITrainer attaches to the game once `vodka.exe` runs it. Nothing of VODKA's changes.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use zrox_layout::render_profile::{FIELDS, FILE_NAME, Profile, setting};

use crate::graphics_hardware::Hardware;

const GAME_EXE: &str = "game_scarlett_master.exe";
/// VODKA's executable and its launcher, side by side in its folder.
pub const VODKA_EXE: &str = "vodka.exe";
const VODKA_LAUNCHER: &str = "vodka-launcher.exe";
/// TEQUILA's executables and GUI launcher, side by side in its folder (plus `native\tequila.exe`).
pub const TEQUILA_EXE: &str = "tequila.exe";
pub const TEQUILA_NATIVE_EXE: &str = "tequila-native.exe";
const TEQUILA_LAUNCHER: &str = "tequila-launcher.exe";

pub fn data_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir)
        .join("VITrainer")
}

pub fn profile_path() -> PathBuf {
    data_dir().join(FILE_NAME)
}

pub struct Plan {
    root: PathBuf,
    /// A VODKA installation (else Larp/TEQUILA).
    pub vodka: bool,
    /// A TEQUILA installation (classic or native).
    pub tequila: bool,
    pub title: PathBuf,
    launcher: PathBuf,
    controller_share: bool,
    dilih: bool,
    /// The edition of the translation layer ("LarpCity Neo neo-t6", "LarpCity v1.3.0"), when it says.
    edition: Option<String>,
    env: BTreeMap<&'static str, String>,
    series_s: bool,
    intro: bool,
    stream: Option<u32>,
    pub governor: crate::governor::Mode,
    pub hardware: Hardware,
    pub omissions: Vec<String>,
}

impl Plan {
    pub fn build(args: impl Iterator<Item = OsString>) -> Result<Self, String> {
        let mut choice = Locations::default();
        let mut console = None;
        let mut intro = false;
        for arg in args {
            match arg.to_str() {
                Some("--series-x") => console = Some(false),
                Some("--series-s") => console = Some(true),
                Some("--intro") => intro = true,
                Some(s) if s.starts_with("--") => return Err(format!("Unknown launch option {s}")),
                _ => choice.select(Path::new(&arg))?,
            }
        }
        let (root, title) = choice.resolve()?;
        zrox_patch::find::validate_game(&title)?;
        if is_vodka(&root) {
            // VODKA's launcher holds its settings; the console choice and the rest are its own.
            let _ = (console, intro);
            let launcher = [VODKA_LAUNCHER, VODKA_EXE].iter().map(|name| root.join(name)).find(|p| p.is_file())
                .ok_or("The selected VODKA folder has no vodka-launcher.exe or vodka.exe")?;
            return Ok(Self {
                root, vodka: true, tequila: false, title, launcher, env: BTreeMap::new(), series_s: false, intro: false, stream: None,
                hardware: Hardware::detect(), omissions: Vec::new(), controller_share: false, dilih: false,
                edition: Some(String::from("VODKA")),
                // VODKA sets its own thread priorities and core placement.
                governor: crate::governor::Mode::Off,
            });
        }
        if is_tequila(&root) {
            // TEQUILA's launcher holds its own settings, engine choice (classic / native), saves and caches.
            let _ = (console, intro);
            let launcher = [TEQUILA_LAUNCHER, TEQUILA_EXE].iter().map(|name| root.join(name)).find(|p| p.is_file())
                .ok_or("The selected TEQUILA folder has no tequila-launcher.exe or tequila.exe")?;
            return Ok(Self {
                root, vodka: false, tequila: true, title, launcher, env: BTreeMap::new(), series_s: false, intro: false, stream: None,
                hardware: Hardware::detect(), omissions: Vec::new(), controller_share: false, dilih: false,
                edition: Some(String::from("TEQUILA")),
                governor: crate::governor::Mode::Off,
            });
        }
        let launcher = root.join("bin/larp.exe");
        let image = fs::read(&launcher).map_err(|e| format!("Could not read {}: {e}", launcher.display()))?;
        if !image.starts_with(b"MZ") {
            return Err("The selected installation has an invalid bin/larp.exe".into());
        }
        let hardware = Hardware::detect();
        let profile = fs::read_to_string(profile_path()).map_or_else(|_| Profile::default(), |s| Profile::parse(&s));
        let options = read_options(&root)?;
        let larp_options = larp_options(&root)?;
        let (mut env, omissions) = switch_plan(&profile, &hardware, &image);
        let controller_share = has_switch(&image, "LARP_TRAINER");
        let dilih = has_switch(&image, "larp-dilih");
        let edition = edition(&root);
        // LarpCity Neo's own options, as its bin\launch.ps1 passes them (its defaults included).
        let neo = edition.as_deref().is_some_and(|e| e.starts_with("LarpCity Neo")).then(|| neo_options(&root)).transpose()?;
        let keep_rate = neo.as_ref().is_none_or(|(_, drop_rate)| !drop_rate);
        if let Some(rate) = options.0.filter(|_| keep_rate) {
            env.entry("LARP_FRAME_RATE").or_insert(rate);
        }
        for (key, value) in neo.map(|(env, _)| env).unwrap_or_default() {
            env.entry(key).or_insert(value);
        }
        // The rest of larp's own options.ini (larp-amd has many: wave width, the AMD crash fixes,
        // mouse and keyboard, ...), as its own start script passes them: VITrainer's settings win
        // where both set one.
        for (key, value) in larp_options {
            env.entry(key).or_insert(value);
        }
        if root.join("bin/streamline").is_dir() && has_switch(&image, "LARP_STREAMLINE_PATH") {
            env.insert("LARP_STREAMLINE_PATH", root.join("bin/streamline").to_string_lossy().into_owned());
        }
        let auto = profile.get("tuning") == "auto";
        let series_s = console.unwrap_or_else(|| match profile.get("console") {
            "series-s" => true,
            "auto" => hardware.vram_mb != 0 && hardware.vram_mb < 10_500,
            _ => false,
        });
        let stream = match profile.get("stream") {
            "" => options.1.or_else(|| auto.then(|| auto_stream(&hardware)).flatten()),
            "default" => None,
            value => value.parse().ok(),
        };
        Ok(Self {
            root, vodka: false, tequila: false, title, launcher, env, series_s, intro, stream, hardware, omissions,
            controller_share, dilih, edition,
            governor: crate::governor::Mode::parse(profile.get("governor")),
        })
    }

    pub fn print(&self) {
        println!("{}", self.hardware.label());
        if self.vodka {
            println!("VODKA: {}", self.root.display());
            println!("Game: {}", self.title.display());
            println!("VODKA's own launcher keeps its settings, runtimes, saves and caches; VITrainer changes none of them.");
            return;
        }
        if self.tequila {
            println!("TEQUILA: {}", self.root.display());
            println!("Game: {}", self.title.display());
            println!("TEQUILA's own launcher keeps its settings, engine choice, saves and caches; VITrainer changes none of them.");
            return;
        }
        match &self.edition {
            Some(edition) => println!("Larp: {} ({edition})", self.root.display()),
            None => println!("Larp: {}", self.root.display()),
        }
        if self.controller_share {
            println!("Controller sharing: {}", if self.dilih { "LARP DILIH" } else { "LarpCity" });
        }
        println!("Game: {}", self.title.display());
        println!("Larp settings: {}", self.settings_path().display());
        println!("Console: Series {}", if self.series_s { 'S' } else { 'X' });
        println!("Streaming budget: {}", self.stream.map_or_else(|| "game default".into(), |n| format!("{n} MB")));
        println!("Scheduling governor: {}", self.governor.label());
        for (key, value) in &self.env {
            println!("{key}={value}");
        }
        for note in &self.omissions {
            println!("{note}");
        }
    }


    pub fn settings_path(&self) -> PathBuf {
        self.root.join("data/7952987A/settings.ini")
    }

    pub fn save_location(&self) -> Result<(), String> {
        fs::create_dir_all(data_dir()).map_err(|e| e.to_string())?;
        for (name, path) in [("LarpPath.txt", &self.root), ("GamePath.txt", &self.title)] {
            fs::write(data_dir().join(name), path.to_string_lossy().as_bytes())
                .map_err(|e| format!("Could not save {name}: {e}"))?;
        }
        Ok(())
    }

    pub fn start(&self) -> Result<Child, String> {
        self.save_location()?;
        if self.vodka || self.tequila {
            // Its launcher, as you would open it (its working folder is its own); with no
            // launcher, vodka.exe/tequila.exe on the game with its defaults.
            let mut command = Command::new(&self.launcher);
            command.current_dir(&self.root);
            if self.launcher.file_name().is_some_and(|n| n.eq_ignore_ascii_case(VODKA_EXE) || n.eq_ignore_ascii_case(TEQUILA_EXE)) {
                command.arg("run").arg(&self.title).arg("--execute");
            }
            return command.spawn().map_err(|e| format!("Could not start {}: {e}", self.launcher.display()));
        }
        let result = (|| {
            let logs = self.root.join("logs");
            for dir in [self.root.join("cache"), self.root.join("data"), logs.clone()] {
                fs::create_dir_all(dir)?;
            }
            let log = File::create(logs.join("VITrainer-play.log"))?;
            let mut command = Command::new(&self.launcher);
            command.current_dir(&self.root)
                .stdout(Stdio::from(log.try_clone()?))
                .stderr(Stdio::from(log))
                .arg("run").arg(&self.title).arg("--execute");
            // The stock batch file also discards inherited LARP_* settings.
            for (key, _) in std::env::vars_os().filter(|(key, _)| key.to_string_lossy().to_ascii_uppercase().starts_with("LARP_")) {
                command.env_remove(key);
            }
            command.env("LARP_CACHE_DIR", self.root.join("cache"))
                .env("LARP_DATA_DIR", self.root.join("data"))
                .env("LARP_DLSS_PATH", self.root.join("bin/dlss"))
                .env("LARP_FSR_PATH", self.root.join("bin/fsr"))
                .env("LARP_DS_TRIGGERS", "1")
                .env("LARP_PROMPTS", "auto")
                .envs(&self.env);
            if self.controller_share {
                command.env("LARP_TRAINER", "1");
            }
            if self.series_s {
                command.args(["--console", "series-s"]);
            }
            if let Some(stream) = self.stream {
                command.arg("--stream-budget").arg(stream.to_string());
            }
            command.arg("--");
            if !self.intro {
                command.arg("-skipToIIS");
            }
            command.spawn()
        })();
        result.map_err(|e| format!("Could not start {}: {e}", self.launcher.display()))
    }
}

#[derive(Default)]
struct Locations {
    root: Option<PathBuf>,
    title: Option<PathBuf>,
}

impl Locations {
    fn select(&mut self, path: &Path) -> Result<(), String> {
        let path = absolute(path)?;
        let launcher = path.file_name().is_some_and(|name| {
            name.eq_ignore_ascii_case("larp.exe") || name.eq_ignore_ascii_case("larp-launcher.exe")
                || name.eq_ignore_ascii_case("LarpNeo.exe")
                || name.eq_ignore_ascii_case(VODKA_EXE) || name.eq_ignore_ascii_case(VODKA_LAUNCHER)
                || name.eq_ignore_ascii_case(TEQUILA_EXE) || name.eq_ignore_ascii_case(TEQUILA_NATIVE_EXE)
                || name.eq_ignore_ascii_case(TEQUILA_LAUNCHER)
        });
        if launcher || (path.is_dir() && larp_root(&path).is_some()) {
            let root = larp_root(&path).ok_or_else(|| format!("{} is outside a Larp, VODKA or TEQUILA installation", path.display()))?;
            if self.root.replace(root).is_some() {
                return Err("Choose one Larp, VODKA or TEQUILA installation".into());
            }
        } else {
            let title = if path.is_dir() { path.join(GAME_EXE) } else { path };
            if !title.is_file() {
                return Err(format!("No {GAME_EXE} in this folder"));
            }
            if self.title.replace(title).is_some() {
                return Err("Choose one game executable".into());
            }
        }
        Ok(())
    }

    fn resolve(self) -> Result<(PathBuf, PathBuf), String> {
        let saved_game = read_path(&data_dir().join("GamePath.txt"));
        let nearby = std::env::current_dir().ok().and_then(|p| larp_root(&p))
            .or_else(|| std::env::current_exe().ok().and_then(|p| larp_root(&p)));
        let root = self.root
            .or_else(|| self.title.as_deref().and_then(larp_root))
            .or(nearby)
            .or_else(|| read_path(&data_dir().join("LarpPath.txt")).as_deref().and_then(larp_root))
            .or_else(|| saved_game.as_deref().and_then(larp_root))
            .map_or_else(pick_larp, Ok)?;
        let title = self.title.or_else(|| configured_game(&root))
            .or_else(|| saved_game.and_then(|p| {
                if p.is_dir() { configured_game(&p) } else { p.is_file().then_some(p) }
            }))
            .map_or_else(zrox_patch::find::game, Ok)?;
        // Resolve relative paths before changing the child's working directory.
        Ok((absolute(&root)?, absolute(&title)?))
    }
}

fn read_path(path: &Path) -> Option<PathBuf> {
    let text = fs::read_to_string(path).ok()?;
    let line = text.trim_start_matches('\u{feff}').lines().next()?.trim().trim_matches('"');
    (!line.is_empty()).then(|| PathBuf::from(line))
}

/// The Larp installation (its folder holds `bin\larp.exe`), VODKA (`vodka.exe`), or TEQUILA
/// (`tequila.exe` / `tequila-launcher.exe`) folder a path is in.
pub fn larp_root(path: &Path) -> Option<PathBuf> {
    let directory = if path.is_dir() { path } else { path.parent()? };
    if is_vodka(directory) || is_tequila(directory) {
        return Some(directory.to_path_buf());
    }
    if directory.file_name().is_some_and(|name| name.eq_ignore_ascii_case("native")) {
        if let Some(parent) = directory.parent() {
            if is_tequila(parent) {
                return Some(parent.to_path_buf());
            }
        }
    }
    let root = if directory.file_name().is_some_and(|name| name.eq_ignore_ascii_case("bin")) {
        directory.parent()?
    } else {
        directory
    };
    root.join("bin/larp.exe").is_file().then(|| root.to_path_buf())
}

/// Whether `root` is a VODKA folder (`vodka.exe` in it, and no Larp `bin\larp.exe`).
pub fn is_vodka(root: &Path) -> bool {
    root.join(VODKA_EXE).is_file() && !root.join("bin/larp.exe").is_file()
}

/// Whether `root` is a TEQUILA folder (`tequila.exe` or `tequila-launcher.exe` in it, and no Larp `bin\larp.exe`).
pub fn is_tequila(root: &Path) -> bool {
    (root.join(TEQUILA_EXE).is_file() || root.join(TEQUILA_LAUNCHER).is_file())
        && !root.join("bin/larp.exe").is_file()
}

fn tequila_configured_game() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    let cfg_path = PathBuf::from(appdata).join("app.tequila.launcher").join("launcher-config.json");
    let text = fs::read_to_string(cfg_path).ok()?;
    let key = "\"gameDir\"";
    let idx = text.find(key)?;
    let rest = &text[idx + key.len()..];
    let colon = rest.find(':')?;
    let after = rest[colon + 1..].trim_start();
    if !after.starts_with('"') {
        return None;
    }
    let mut raw = String::new();
    let mut chars = after[1..].chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => break,
            '\\' => {
                if let Some(esc) = chars.next() {
                    raw.push(esc);
                }
            }
            _ => raw.push(c),
        }
    }
    let title = PathBuf::from(raw).join(GAME_EXE);
    title.is_file().then_some(title)
}

fn configured_game(root: &Path) -> Option<PathBuf> {
    read_path(&root.join("game-dir.txt"))
        .map(|dir| root.join(dir).join(GAME_EXE))
        .filter(|title| title.is_file())
        .or_else(|| {
            let title = root.join(GAME_EXE);
            title.is_file().then_some(title)
        })
        .or_else(|| is_tequila(root).then(tequila_configured_game).flatten())
}

fn pick_larp() -> Result<PathBuf, String> {
    let mut start = std::env::var_os("USERPROFILE").map(|path| PathBuf::from(path).join("Downloads"));
    loop {
        let selected = zrox_patch::find::pick_larp(start.as_deref()).ok_or("No Larp installation selected")?;
        if let Some(root) = larp_root(&selected) {
            return Ok(root);
        }
        eprintln!("{} is outside a Larp or VODKA installation", selected.display());
        start = selected.parent().map(Path::to_path_buf);
    }
}

fn absolute(path: &Path) -> Result<PathBuf, String> {
    let full = fs::canonicalize(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(full.to_str().and_then(|s| s.strip_prefix(r"\\?\")).filter(|s| s.as_bytes().get(1) == Some(&b':'))
        .map_or(full.clone(), PathBuf::from))
}

fn read_options(root: &Path) -> Result<(Option<String>, Option<u32>), String> {
    let path = root.join("options.ini");
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("Could not read {}: {e}", path.display())),
    };
    // No frame_rate line: 60, as before; `default` (larp-amd): the cap set in larp's F10 menu.
    let mut rate = Some("60");
    let mut stream = None;
    for (key, value) in text.lines().filter_map(setting) {
        match key.to_ascii_lowercase().as_str() {
            "frame_rate" if matches!(value, "30" | "40" | "60") => rate = Some(value),
            "frame_rate" if value.eq_ignore_ascii_case("default") => rate = None,
            "frame_rate" => return Err("options.ini frame_rate must be default, 30, 40 or 60".into()),
            "stream_budget" if value.eq_ignore_ascii_case("default") => stream = None,
            "stream_budget" => {
                stream = Some(value.parse::<u32>().ok().filter(|n| (1..=9_999_999).contains(n))
                    .ok_or("options.ini stream_budget must be a positive number or default")?);
            }
            _ => {}
        }
    }
    Ok((rate.map(String::from), stream))
}

/// larp's other options.ini settings as the environment its own start script (`bin\launch.ps1`)
/// gives them: each `default` (or a setting this larp doesn't have) sets nothing.
fn larp_options(root: &Path) -> Result<Vec<(&'static str, String)>, String> {
    let path = root.join("options.ini");
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("Could not read {}: {e}", path.display())),
    };
    let mut env = Vec::new();
    for (key, value) in text.lines().filter_map(setting) {
        let value = value.trim().to_ascii_lowercase();
        let mut set = |name: &'static str, v: &str| env.push((name, v.to_string()));
        match (key.to_ascii_lowercase().as_str(), value.as_str()) {
            (_, "") => {}
            ("wave_lanes", "32" | "64") => set("LARP_HOST_MAX_WAVE", &value),
            ("darner_mouse", "on") => set("LARP_MNK", "1"),
            ("fsr_fg_version", v) if v != "default" => set("LARP_FSR_FG_VERSION", v),
            ("gpu_debug", "on") => set("LARP_D3D12_DRED", "1"),
            ("pipeline_wait", v) if v != "full" => set("LARP_PIPELINE_WAIT_MS", v),
            ("cpu_cores", v) if v != "fast" => set("LARP_CORES", v),
            ("compile_threads", v) if v != "default" => set("LARP_PRELOAD_THREADS", v),
            ("leave_out", v) if v != "none" => set("LARP_LEAVE_OUT", v),
            ("fg_hudless", "off") => set("LARP_FG_HUDLESS", "0"),
            ("heap_nonuniform", v) if v != "default" => set("LARP_HEAP_NONUNIFORM", v),
            ("mesh_counts", "exact") => set("LARP_MESH_COUNTS", "exact"),
            ("no_live_quads", "off") => set("LARP_NO_LIVE_QUADS", "0"),
            ("no_live_quads", v) if v != "default" => set("LARP_NO_LIVE_QUADS", v),
            ("amd_leave_out", v) if v != "default" => set("LARP_AMD_LEAVE_OUT", v),
            ("defer_discards", "on") => set("LARP_DEFER_DISCARDS", "1"),
            ("pipeline_hold", "drawn") => set("LARP_PIPELINE_HOLD", "drawn"),
            ("fg_proxy", "on") => set("LARP_FSR_FG_PROXY", "1"),
            ("game_taa", "keep") => set("LARP_KEEP_GAME_TAA", "1"),
            ("bindings_only", "on") => set("LARP_BINDINGS_ONLY", "1"),
            ("prompts", v) if v != "auto" => set("LARP_PROMPTS", v),
            ("antilag2", "on") => set("LARP_ANTILAG2", "1"),
            ("antilag2", "off") => set("LARP_ANTILAG2", "0"),
            ("heap_first_lane", "on") => set("LARP_HEAP_FIRST_LANE", "1"),
            ("heap_first_lane", "off") => set("LARP_HEAP_FIRST_LANE", "0"),
            ("audio_gain", v) if v != "default" => set("LARP_DSP_GAIN", v),
            ("audio_reverb", "off") => set("LARP_DSP_CONVOLVE", "0"),
            ("byte_views", "off") => set("LARP_BYTE_VIEWS", "0"),
            // XeSS frame generation: only with Intel's SDK already in bin\xess (larp's own
            // launcher downloads it; VITrainer doesn't).
            ("xess_fg", v) if v != "off" && root.join("bin/xess").is_dir() => {
                set("LARP_XESS_FG", v);
                set("LARP_XESS_PATH", &root.join("bin/xess").to_string_lossy());
            }
            ("shader_replace", "off") => {
                let none = root.join("bin/shader-replace-none");
                let _ = fs::create_dir_all(&none);
                set("LARP_SHADER_REPLACE", &none.to_string_lossy());
            }
            _ => {}
        }
    }
    Ok(env)
}

/// The translation layer's edition from its BUILD.txt ("LarpCity Neo neo-t6", "LarpCity v1.3.0").
pub fn edition(root: &Path) -> Option<String> {
    let build = fs::read_to_string(root.join("BUILD.txt")).ok()?;
    let first = build.trim_start_matches('\u{feff}').lines().next()?.trim();
    if first.starts_with("LarpCity Neo") {
        let test = fs::read_to_string(root.join("bin/package.txt")).ok()
            .and_then(|s| s.trim_start_matches('\u{feff}').lines().next().map(|l| l.trim().to_string()))
            .filter(|s| !s.is_empty());
        return Some(test.map_or_else(|| String::from("LarpCity Neo"), |test| format!("LarpCity Neo {test}")));
    }
    let name = [" — ", " - ", " ("].iter().fold(first, |name, cut| name.split(cut).next().unwrap_or(name)).trim();
    (!name.is_empty() && name.chars().count() <= 48).then(|| name.to_string())
}

/// LarpCity Neo's options.ini as its launcher passes it: `pipeline_misses` (worker by default:
/// LARP_ASYNC_PIPELINES=1), `preload_threads` (high by default) and `graphics_mode` (low or
/// lowest: LARP_GRAPHICS_MODE, and then 60 frames and high count as not chosen). The second value
/// says whether the frame-rate cap is left to the graphics mode.
fn neo_options(root: &Path) -> Result<(Vec<(&'static str, String)>, bool), String> {
    let path = root.join("options.ini");
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("Could not read {}: {e}", path.display())),
    };
    let (mut misses, mut mode, mut threads, mut rate) = ("worker".to_string(), "default".to_string(), "high".to_string(), "60".to_string());
    for (key, value) in text.lines().filter_map(setting) {
        let value = value.trim().to_ascii_lowercase();
        match key.to_ascii_lowercase().as_str() {
            "pipeline_misses" => misses = value,
            "graphics_mode" => mode = value,
            "preload_threads" => threads = value,
            "frame_rate" => rate = value,
            _ => {}
        }
    }
    if !matches!(misses.as_str(), "worker" | "wait") {
        return Err(format!("{}: pipeline_misses is worker or wait, not {misses}", path.display()));
    }
    if !matches!(mode.as_str(), "default" | "low" | "lowest") {
        return Err(format!("{}: graphics_mode is default, low or lowest, not {mode}", path.display()));
    }
    if !matches!(threads.as_str(), "high" | "auto") {
        return Err(format!("{}: preload_threads is high or auto, not {threads}", path.display()));
    }
    let mut env = Vec::new();
    if misses == "worker" {
        env.push(("LARP_ASYNC_PIPELINES", String::from("1")));
    }
    let graphics_mode = mode != "default";
    if graphics_mode {
        env.push(("LARP_GRAPHICS_MODE", mode));
    }
    if threads == "high" && !graphics_mode {
        env.push(("LARP_PRELOAD_THREADS", threads));
    }
    Ok((env, graphics_mode && rate == "60"))
}

fn auto_stream(hw: &Hardware) -> Option<u32> {
    match hw.vram_mb {
        0 | 14_500.. => None,
        1..=5999 => Some(1500),
        6000..=9999 => Some(2500),
        _ => Some(3000),
    }
}

fn has_switch(image: &[u8], key: &str) -> bool {
    image.windows(key.len()).any(|candidate| candidate == key.as_bytes())
}

fn switch_plan(profile: &Profile, hw: &Hardware, image: &[u8]) -> (BTreeMap<&'static str, String>, Vec<String>) {
    let mut env = BTreeMap::new();
    if profile.get("tuning") == "auto" {
        env.insert("LARP_PIPELINE_WAIT_MS", "8".into());
        if hw.ram_mb > 0 {
            let staging = if hw.ram_mb >= 28_000 { 128 } else if hw.ram_mb >= 20_000 { 64 } else { 32 };
            env.insert("LARP_DSTORAGE_STAGING_MB", staging.to_string());
        }
        if hw.threads <= 12 {
            env.insert("LARP_SUBRENDER_WORKERS", "6".into());
        }
        if hw.threads < 16 {
            env.insert("LARP_DSTORAGE_WORKERS", if hw.threads >= 10 { "6" } else { "4" }.into());
        }
        if hw.vram_mb != 0 && hw.vram_mb < 14_500 {
            env.insert("LARP_ALIAS_SHARE", "1".into());
            env.insert("LARP_KEPT_MIPS_MB", if hw.vram_mb >= 10_500 { "768" } else { "512" }.into());
        }
    }
    for (i, field) in FIELDS.iter().enumerate() {
        let value = profile.selected(i).0;
        if !field.env.is_empty() && !value.is_empty() {
            env.insert(field.env, value.into());
        }
    }
    let is_nvidia = hw.vendor == 0x10de;
    let mut skipped = Vec::new();
    let image = String::from_utf8_lossy(image);
    env.retain(|key, value| {
        let selected = match *key {
            "LARP_DLSS_PRESET" | "LARP_REFLEX" => is_nvidia,
            "LARP_UPSCALER" | "LARP_FRAME_GENERATOR" if value == "dlss" => is_nvidia,
            _ => true,
        };
        if !selected {
            skipped.push(format!("{key} ignored on the detected adapter"));
        } else if !image.contains(key) {
            skipped.push(format!("{key} is absent from this Larp executable"));
            return false;
        }
        selected
    });
    (env, skipped)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_install_accepts_both_launcher_names_and_the_separate_title() {
        let folder = std::env::temp_dir().join(format!("vitrainer-split-install-{}", std::process::id()));
        let root = folder.join("translation layer");
        let game = folder.join("game files");
        fs::create_dir_all(root.join("bin")).unwrap();
        fs::create_dir_all(&game).unwrap();
        let host = root.join("bin/larp.exe");
        let launcher = root.join("larp-launcher.exe");
        let title = game.join(GAME_EXE);
        for path in [&host, &launcher, &title] {
            fs::write(path, []).unwrap();
        }
        let root = absolute(&root).unwrap();
        let title = absolute(&title).unwrap();
        let mut selected = Locations::default();
        selected.select(&launcher).unwrap();
        selected.select(&title).unwrap();
        assert_eq!(selected.resolve().unwrap(), (root.clone(), title.clone()));
        assert_eq!(larp_root(&absolute(&host).unwrap()), Some(root.clone()));
        assert_eq!(configured_game(&root), None);
        fs::write(root.join("game-dir.txt"), "\u{feff}\"../game files\"\r\n").unwrap();
        assert_eq!(absolute(&configured_game(&root).unwrap()).unwrap(), title);
        fs::remove_file(root.join("game-dir.txt")).unwrap();
        fs::write(root.join(GAME_EXE), []).unwrap();
        assert_eq!(configured_game(&root), Some(root.join(GAME_EXE)));
        for path in [&host, &launcher, &title, &root.join(GAME_EXE)] {
            fs::remove_file(path).unwrap();
        }
        fs::remove_dir(root.join("bin")).unwrap();
        fs::remove_dir(root).unwrap();
        fs::remove_dir(game).unwrap();
        fs::remove_dir(folder).unwrap();
    }

    #[test]
    fn a_vodka_folder_is_found_by_either_of_its_programs() {
        let folder = std::env::temp_dir().join(format!("vitrainer-vodka-{}", std::process::id()));
        let root = folder.join("VODKA");
        let game = folder.join("AMERICAS");
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(&game).unwrap();
        let (host, launcher, title) = (root.join(VODKA_EXE), root.join(VODKA_LAUNCHER), game.join(GAME_EXE));
        for path in [&host, &launcher, &title] {
            fs::write(path, []).unwrap();
        }
        let root = absolute(&root).unwrap();
        assert!(is_vodka(&root));
        for program in [&host, &launcher] {
            assert_eq!(larp_root(&absolute(program).unwrap()), Some(root.clone()));
            let mut selected = Locations::default();
            selected.select(program).unwrap();
            selected.select(&title).unwrap();
            assert_eq!(selected.resolve().unwrap(), (root.clone(), absolute(&title).unwrap()));
        }
        // A Larp installation with a vodka.exe copied in stays Larp.
        fs::create_dir_all(root.join("bin")).unwrap();
        fs::write(root.join("bin/larp.exe"), []).unwrap();
        assert!(!is_vodka(&root));
        fs::remove_file(root.join("bin/larp.exe")).unwrap();
        fs::remove_dir(root.join("bin")).unwrap();
        for path in [&host, &launcher, &title] {
            fs::remove_file(path).unwrap();
        }
        fs::remove_dir(&root).unwrap();
        fs::remove_dir(game).unwrap();
        fs::remove_dir(folder).unwrap();
    }

    #[test]
    fn neo_options_follow_its_launcher() {
        let root = std::env::temp_dir().join(format!("vitrainer-neo-{}", std::process::id()));
        fs::create_dir_all(root.join("bin")).unwrap();
        fs::write(root.join("BUILD.txt"), "\u{feff}LarpCity Neo — Test 6 (Windows NVIDIA) — EXPERIMENTAL C++ edition\r\n").unwrap();
        fs::write(root.join("bin/package.txt"), "neo-t6\r\n").unwrap();
        assert_eq!(edition(&root).as_deref(), Some("LarpCity Neo neo-t6"));
        // No options.ini: the launcher's own defaults.
        let (env, drop_rate) = neo_options(&root).unwrap();
        assert_eq!(env, vec![("LARP_ASYNC_PIPELINES", "1".into()), ("LARP_PRELOAD_THREADS", "high".into())]);
        assert!(!drop_rate);
        fs::write(root.join("options.ini"), "frame_rate = 60\npipeline_misses = wait ; comment\ngraphics_mode = low\npreload_threads = high\n").unwrap();
        let (env, drop_rate) = neo_options(&root).unwrap();
        assert_eq!(env, vec![("LARP_GRAPHICS_MODE", "low".into())]);
        assert!(drop_rate, "with a graphics mode, 60 is the file's own value and the mode caps the rate");
        fs::write(root.join("options.ini"), "graphics_mode = medium\n").unwrap();
        assert!(neo_options(&root).is_err());
        fs::write(root.join("BUILD.txt"), "LarpCity v1.2.6-rc.2 (Windows)\n").unwrap();
        assert_eq!(edition(&root).as_deref(), Some("LarpCity v1.2.6-rc.2"));
        fs::write(root.join("BUILD.txt"), "larp-amd 4.6.1 — AMD edition\n").unwrap();
        assert_eq!(edition(&root).as_deref(), Some("larp-amd 4.6.1"));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn explicit_overrides_win_and_absent_switches_are_omitted() {
        let hw = Hardware { vendor: 0x1002, vram_mb: 8192, ram_mb: 16384, threads: 12, ..Default::default() };
        let profile = Profile::parse("pipeline=12\npreset=m\nfg=3x\ncores=bogus\n");
        let image = b"LARP_PIPELINE_WAIT_MS\0LARP_DLSS_PRESET\0LARP_FRAME_GENERATION";
        let (env, skipped) = switch_plan(&profile, &hw, image);
        assert_eq!(env["LARP_PIPELINE_WAIT_MS"], "12");
        assert_eq!(env["LARP_FRAME_GENERATION"], "3x");
        assert!(!env.contains_key("LARP_DLSS_PRESET"));
        assert!(!env.contains_key("LARP_DSTORAGE_STAGING_MB"));
        assert!(skipped.iter().any(|s| s.contains("LARP_DLSS_PRESET")));
        assert_eq!(auto_stream(&hw), Some(2500));
    }
}
