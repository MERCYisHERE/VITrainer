use alloc::{format, string::String, vec, vec::Vec};
use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use zrox::__private::rt::layout::{game as cmd, Command};
use zrox::commands::Args;
use zrox::menu::{Event, Menu, Page, Row};
use zrox::{Blip, BlipType, Date, Error, Flow, Game, Result, ScriptHandle, Seat, TaskId, Vec3};

pub const WORLD: u32 = 310;
pub const VEHICLE: u32 = 311;
pub const POPULATION: u32 = 313;
pub const REGEN: u32 = 314;
pub const TOOLS: u32 = 315;
pub const GITHUB_UPDATE: u32 = 316;
pub const GITHUB_CHANGELOG: u32 = 317;

static AMBIENT: AtomicU32 = AtomicU32::new(0);
static RECHARGE: zrox::host::Mutex<Option<ScriptHandle>> = zrox::host::Mutex::new(None);
static VEHICLE_MARK: zrox::host::Mutex<Option<Blip>> = zrox::host::Mutex::new(None);
static AUTO_SKIP: AtomicBool = AtomicBool::new(false);
static DATE_BEFORE_EDIT: zrox::host::Mutex<Option<Date>> = zrox::host::Mutex::new(None);
static UPDATE_CHECK_SPAWNED: AtomicBool = AtomicBool::new(false);
static RUN_UPDATER_ON_EXIT: AtomicBool = AtomicBool::new(false);
static PENDING_BROWSER_URL: zrox::host::Mutex<String> = zrox::host::Mutex::new(String::new());

const GITHUB_URL: &str = "https://github.com/MERCYisHERE/VITrainer";
const GITHUB_RELEASES_URL: &str = "https://github.com/MERCYisHERE/VITrainer/releases/latest";

struct UpdateCache {
    update_available: bool,
    latest_version: String,
    release_url: String,
    changelog: String,
}

fn utf16_nul(s: &str) -> Vec<u16> {
    let mut w: Vec<u16> = s.encode_utf16().collect();
    w.push(0);
    w
}

fn update_status_path() -> Option<String> {
    if let Some(dir) = zrox::host::data_dir() {
        return Some(format!("{dir}update_status.json"));
    }
    zrox::host::env_var("LOCALAPPDATA").map(|base| {
        format!("{}\\VITrainer\\data\\update_status.json", base.trim_end_matches(['\\', '/']))
    })
}

fn json_update_available(json: &str) -> bool {
    let Some(pos) = json.find("\"update_available\"") else {
        return false;
    };
    let rest = &json[pos + "\"update_available\"".len()..];
    let Some(colon) = rest.find(':') else {
        return false;
    };
    rest[colon + 1..].trim_start().starts_with("true")
}

fn json_string_field(json: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let pos = json.find(&needle)?;
    let rest = &json[pos + needle.len()..];
    let colon = rest.find(':')?;
    let after = rest[colon + 1..].trim_start();
    if !after.starts_with('"') {
        return None;
    }
    let mut out = String::new();
    let mut chars = after[1..].chars();
    while let Some(c) = chars.next() {
        if c == '"' {
            return Some(out);
        }
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('r') => {}
                Some('t') => out.push(' '),
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some('/') => out.push('/'),
                Some(other) => out.push(other),
                None => break,
            }
        } else {
            out.push(c);
        }
    }
    Some(out)
}

fn read_update_cache() -> UpdateCache {
    let raw = update_status_path()
        .and_then(|path| zrox::host::read_host_file(&path, 65_536))
        .and_then(|bytes| String::from_utf8(bytes).ok());
    let Some(text) = raw else {
        return UpdateCache {
            update_available: false,
            latest_version: String::new(),
            release_url: String::from(GITHUB_RELEASES_URL),
            changelog: String::new(),
        };
    };
    UpdateCache {
        update_available: json_update_available(&text),
        latest_version: json_string_field(&text, "latest_version").unwrap_or_default(),
        release_url: json_string_field(&text, "release_url")
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| String::from(GITHUB_RELEASES_URL)),
        changelog: json_string_field(&text, "changelog").unwrap_or_default(),
    }
}

/// Returns the rainbow-prefixed right-hand status string for the `GitHub` row in More Features.
pub fn github_status_detail() -> &'static str {
    if read_update_cache().update_available {
        "\x01RUpdate Available"
    } else {
        "\x01RUp to Date"
    }
}

unsafe extern "system" fn open_browser_thread(_: *mut c_void) -> u32 {
    type LoadLibraryW = unsafe extern "system" fn(*const u16) -> *const u8;
    type ShellExecuteW = unsafe extern "system" fn(
        *mut c_void,
        *const u16,
        *const u16,
        *const u16,
        *const u16,
        i32,
    ) -> isize;
    let url_str = {
        let g = PENDING_BROWSER_URL.lock();
        if g.is_empty() { String::from(GITHUB_URL) } else { g.clone() }
    };
    let shell_proc = unsafe {
        zrox::host::resolve_proc("shell32.dll", "ShellExecuteW").or_else(|| {
            let load_ptr = zrox::host::resolve_proc("kernel32.dll", "LoadLibraryW")?;
            let load: LoadLibraryW = core::mem::transmute(load_ptr);
            let dll = utf16_nul("shell32.dll");
            let base = load(dll.as_ptr());
            if base.is_null() {
                return None;
            }
            zrox::host::find_export(base, "ShellExecuteW")
        })
    };
    let Some(proc_ptr) = shell_proc else {
        return 1;
    };
    let shell_exec: ShellExecuteW = unsafe { core::mem::transmute(proc_ptr) };
    let verb = utf16_nul("open");
    let url = utf16_nul(&url_str);
    // SW_SHOWNORMAL = 1
    let res = unsafe {
        shell_exec(
            core::ptr::null_mut(),
            verb.as_ptr(),
            url.as_ptr(),
            core::ptr::null(),
            core::ptr::null(),
            1,
        )
    };
    if res > 32 { 0 } else { 1 }
}

fn open_url_in_browser(g: &Game<'_>, url: &str, notice: &str) {
    {
        let mut slot = PENDING_BROWSER_URL.lock();
        slot.clear();
        slot.push_str(url);
    }
    let ok = unsafe { zrox::host::spawn_host_thread(open_browser_thread) }.is_ok();
    if ok {
        crate::say(g, notice);
    } else {
        crate::say(g, "Could not launch browser");
    }
}

fn spawn_updater_with_arg(arg: &str, hidden: bool) {
    type CreateProcessW = unsafe extern "system" fn(
        *const u16,
        *mut u16,
        *mut c_void,
        *mut c_void,
        i32,
        u32,
        *mut c_void,
        *const u16,
        *const u8,
        *mut [usize; 3],
    ) -> i32;
    type CloseHandle = unsafe extern "system" fn(*mut c_void) -> i32;

    let Some(core_dir) = zrox::core_plugin::core_dir() else {
        return;
    };
    let runner_dir = core_dir.trim_end_matches(['\\', '/']);
    let updater_exe = format!("{runner_dir}\\tools\\VITrainer-Update.exe");
    let (Some(cp_ptr), Some(ch_ptr)) = (unsafe {
        (
            zrox::host::resolve_proc("kernel32.dll", "CreateProcessW"),
            zrox::host::resolve_proc("kernel32.dll", "CloseHandle"),
        )
    }) else {
        return;
    };
    let create_proc: CreateProcessW = unsafe { core::mem::transmute(cp_ptr) };
    let close_handle: CloseHandle = unsafe { core::mem::transmute(ch_ptr) };

    let app_w = utf16_nul(&updater_exe);
    let mut cmd_w = utf16_nul(&format!("\"{updater_exe}\" {arg} \"{runner_dir}\""));
    let dir_w = utf16_nul(runner_dir);
    let mut si = [0u8; 104]; // sizeof(STARTUPINFOW) on x64
    si[0..4].copy_from_slice(&104u32.to_le_bytes());
    let mut pi = [0usize; 3]; // PROCESS_INFORMATION (24 bytes)
    let flags: u32 = if hidden { 0x0800_0000 } else { 0 };
    let ok = unsafe {
        create_proc(
            app_w.as_ptr(),
            cmd_w.as_mut_ptr(),
            core::ptr::null_mut(),
            core::ptr::null_mut(),
            0,
            flags,
            core::ptr::null_mut(),
            dir_w.as_ptr(),
            si.as_ptr(),
            &mut pi,
        )
    };
    if ok != 0 {
        if pi[0] != 0 {
            unsafe { close_handle(pi[0] as *mut c_void) };
        }
        if pi[1] != 0 {
            unsafe { close_handle(pi[1] as *mut c_void) };
        }
    }
}

unsafe extern "system" fn bg_update_check_thread(_: *mut c_void) -> u32 {
    spawn_updater_with_arg("/check-only", true);
    0
}

/// Silently refreshes `update_status.json` in the background once per session so the GitHub row stays accurate.
pub fn trigger_background_update_check() {
    if !UPDATE_CHECK_SPAWNED.swap(true, Relaxed) {
        let _ = unsafe { zrox::host::spawn_host_thread(bg_update_check_thread) };
    }
}

fn github_update_page() -> Page {
    let cache = read_update_cache();
    let ver_detail = if cache.latest_version.is_empty() {
        String::from("\x01RUpdate Available")
    } else {
        format!("\x01Rv{}", cache.latest_version)
    };
    Page::new(
        GITHUB_UPDATE,
        "VITrainer Update",
        vec![
            Row::action("Open GitHub Release")
                .detail(ver_detail)
                .description("Open the newest VITrainer release page in your default browser."),
            Row::submenu("View Changelog")
                .description("Read the release notes for the new VITrainer version right inside the menu."),
            Row::toggle("Run Updater on Exit", RUN_UPDATER_ON_EXIT.load(Relaxed))
                .description("Automatically open the VITrainer Update window as soon as you close the game."),
        ],
    )
}

fn clean_md_line(line: &str) -> String {
    let mut s = line.trim();
    while let Some(rest) = s.strip_prefix('#') {
        s = rest.trim_start();
    }
    if let Some(rest) = s.strip_prefix("- ").or_else(|| s.strip_prefix("* ")) {
        s = rest.trim_start();
    }
    s.replace("**", "").replace('`', "")
}

fn truncate_label(text: &str, max_chars: usize) -> String {
    let mut out = String::new();
    for (i, ch) in text.chars().enumerate() {
        if i >= max_chars {
            out.push_str("...");
            break;
        }
        out.push(ch);
    }
    out
}

fn github_changelog_page() -> Page {
    let cache = read_update_cache();
    let title = if cache.latest_version.is_empty() {
        String::from("Release Changelog")
    } else {
        format!("Changelog v{}", cache.latest_version)
    };
    let mut rows: Vec<Row> = Vec::new();
    for raw in cache.changelog.lines() {
        let clean = clean_md_line(raw);
        if clean.is_empty() {
            continue;
        }
        let label = truncate_label(&clean, 40);
        rows.push(Row::action(label).description(clean));
        if rows.len() >= 40 {
            break;
        }
    }
    if rows.is_empty() {
        rows.push(
            Row::action("No cached changelog yet")
                .description("Select Open Release in Browser below to view the full release notes on GitHub."),
        );
    }
    rows.push(
        Row::action("Open Release in Browser")
            .detail("\x01RGitHub")
            .description("Open this VITrainer release page in your default browser."),
    );
    Page::new(GITHUB_CHANGELOG, title, rows)
}

/// Handles selecting the `GitHub` row in More Features:
/// opens the Update submenu when an update is available, or opens GitHub directly when up to date.
pub fn handle_github_select(g: &Game<'_>, menu: &mut Menu) {
    if read_update_cache().update_available {
        menu.push(github_update_page());
    } else {
        open_url_in_browser(g, GITHUB_URL, "Opened VITrainer GitHub in your browser");
    }
}

const AMBIENT_OPTIONS: [(&str, Command); 3] = [
    ("Disable Ambient Trains", cmd::SET_RANDOM_TRAINS),
    ("Disable Ambient Boats", cmd::SET_RANDOM_BOATS),
    ("Disable Random Police Patrols", cmd::SET_CREATE_RANDOM_COPS),
];
const DENSITIES: [(&str, f32); 5] = [
    ("Game Default", 1.0),
    ("Empty", 0.0),
    ("Sparse", 0.25),
    ("Light", 0.5),
    ("Busy", 2.0),
];
const RECHARGE_LEVELS: [(&str, f32); 4] = [("Normal", 1.0), ("Double", 2.0), ("Five Times", 5.0), ("Ten Times", 10.0)];

#[derive(Default)]
pub struct City {
    density: Option<TaskId>,
    density_choice: usize,
    recharge: Option<TaskId>,
    recharge_choice: usize,
    skip_task: Option<TaskId>,
    last_vehicle: Option<ScriptHandle>,
    send_vehicle: Option<TaskId>,
}

fn set_bool(g: &Game<'_>, command: &Command, enabled: bool) {
    let mut args = Args::new();
    args.bool(enabled);
    // These ambient generation commands take one Boolean cell.
    unsafe {
        g.call(command, &args, 0);
    }
}

fn set_scalar(g: &Game<'_>, command: &Command, value: f32) {
    let mut args = Args::new();
    args.f32(value);
    // The wind and density handlers each take one f32 cell.
    unsafe {
        g.call(command, &args, 0);
    }
}

fn recharge(g: &Game<'_>, handle: ScriptHandle, multiplier: f32) {
    let mut args = Args::new();
    args.handle(handle).f32(multiplier);
    unsafe {
        g.call(&cmd::SET_HEALTH_RECHARGE_MULTIPLIER, &args, 0);
    }
}

fn reset_recharge(g: &Game<'_>) {
    if let Some(handle) = RECHARGE.lock().take() {
        if g.ped_from_handle(handle).is_some() {
            recharge(g, handle, 1.0);
        }
    }
}

pub fn unload(g: &Game<'_>) {
    let changed = AMBIENT.swap(0, Relaxed);
    for (i, (_, command)) in AMBIENT_OPTIONS.iter().enumerate() {
        if changed & (1 << i) != 0 {
            set_bool(g, command, true);
        }
    }
    reset_recharge(g);
    remove_marker(g);
    AUTO_SKIP.store(false, Relaxed);
    if RUN_UPDATER_ON_EXIT.swap(false, Relaxed) {
        spawn_updater_with_arg("/update-on-exit", false);
    }
}

fn remove_marker(g: &Game<'_>) {
    if let Some(blip) = VEHICLE_MARK.lock().take() {
        let _ = g.remove_blip(blip);
    }
}

fn parse_date(text: &str) -> Option<Date> {
    let mut fields = text.split('-');
    let year = fields.next()?.trim().parse().ok()?;
    let month = fields.next()?.trim().parse().ok()?;
    let day = fields.next()?.trim().parse().ok()?;
    fields.next().is_none().then_some(Date { year, month, day })
}

fn edit_date(g: &Game<'_>, menu: &mut Menu) -> Result<()> {
    let d = g.date();
    g.ask_text(
        "Set Date (YYYY-MM-DD)",
        &format!("{:04}-{:02}-{:02}", d.year, d.month, d.day),
        |g, value| {
            if let Some(text) = value {
                let before = g.date();
                let msg = match parse_date(&text).map(|date| g.set_date(date)) {
                    Some(Ok(())) => {
                        DATE_BEFORE_EDIT.lock().get_or_insert(before);
                        "Game date updated".into()
                    }
                    Some(Err(e)) => format!("{e}"),
                    None => "Enter the date as YYYY-MM-DD".into(),
                };
                crate::say(g, &msg);
            }
            Ok(())
        },
    )?;
    menu.close();
    Ok(())
}

fn enter_train(g: &Game<'_>) -> Result<()> {
    let me = g.player()?;
    let mut trains = g.nearby_vehicles(600.0)?;
    let pos = me.position()?;
    let rail_models: Vec<_> = g
        .vehicle_kinds()
        .into_iter()
        .filter_map(|(model, kind, class)| (matches!(kind, 12 | 13) || class == 21).then_some(model))
        .collect();
    trains.retain(|v| v.model().is_ok_and(|m| rail_models.contains(&m)));
    trains.sort_by(|a, b| {
        let distance = |v: &zrox::Vehicle<'_>| v.position().map(|p| p.distance(pos)).unwrap_or(f32::INFINITY);
        distance(a).total_cmp(&distance(b))
    });
    for vehicle in trains {
        let passenger_seats = vehicle.passenger_seats().unwrap_or(0).min(15) as u8;
        for seat in core::iter::once(Seat::Driver).chain((0..passenger_seats).map(Seat::Passenger)) {
            if vehicle.is_seat_free(seat)? {
                return me.put_in_vehicle(&vehicle, seat);
            }
        }
    }
    Err(Error::Refused("no free train seat nearby"))
}

pub fn auto_skip_row() -> Row {
    Row::toggle("Auto-Skip Cutscenes", AUTO_SKIP.load(Relaxed))
        .description("Automatically skips scenes once the game allows them to be skipped.")
}

pub fn playing_cutscenes(g: &Game<'_>) {
    let scenes = g.cutscenes();
    let skippable = scenes.iter().filter(|scene| scene.skippable).count();
    let message = match scenes.len() {
        0 => "No cutscene playing".into(),
        1 if skippable == 1 => "One cutscene is playing and can be skipped".into(),
        1 => "One cutscene is playing".into(),
        count => format!("{count} cutscenes playing, {skippable} can be skipped"),
    };
    crate::say(g, &message);
}

impl City {
    pub fn world_page() -> Page {
        let ambient = AMBIENT.load(Relaxed);
        let mut rows = vec![
            Row::submenu("Pedestrian Density"),
            Row::action("Set Game Date"),
            Row::action("Board Nearest Train"),
        ];
        rows.extend(
            AMBIENT_OPTIONS
                .iter()
                .enumerate()
                .map(|(i, (label, _))| Row::toggle(*label, ambient & (1 << i) != 0)),
        );
        rows.push(Row::action("Restore Original Date"));
        Page::new(WORLD, "City Controls", rows)
    }

    pub fn vehicles_page() -> Page {
        Page::new(
            VEHICLE,
            "Vehicle Utilities",
            vec![
                Row::action("Remember This Vehicle"),
                Row::action("Bring Remembered Vehicle"),
                Row::action("Mark My Vehicle On The Map"),
                Row::action("Remove Vehicle Marker"),
                Row::action("Clear This Vehicle's Stolen Status"),
                Row::action("Extinguish Vehicle Fire"),
                Row::action("Send Remembered Vehicle To Waypoint"),
            ],
        )
    }

    pub fn tools_page() -> Page {
        let has_update = read_update_cache().update_available;
        let github_row = if has_update {
            Row::submenu("GitHub")
                .detail("\x01RUpdate Available")
                .description("A newer VITrainer release is available — view changelog, open GitHub, or run the updater on exit.")
        } else {
            Row::action("GitHub")
                .detail("\x01RUp to Date")
                .description("Open the official VITrainer GitHub page in your browser.")
        };
        Page::new(
            TOOLS,
            "More Features",
            vec![
                Row::submenu("Prop Browser"),
                Row::submenu("HUD Readout"),
                Row::submenu("Entity Overlay"),
                crate::scripts_mods::ScriptsMods::main_row(),
                github_row,
            ],
        )
    }

    pub fn set_auto_skip(&mut self, g: &Game<'_>, on: bool) {
        if let Some(task) = self.skip_task.take() {
            g.cancel(task);
        }
        AUTO_SKIP.store(on, Relaxed);
        if on {
            self.skip_task = Some(g.every(250, |g| {
                let _ = g.skip_cutscene();
                Ok(Flow::Continue)
            }));
        }
    }

    fn vehicle<'g>(&self, g: &'g Game<'_>) -> Option<zrox::Vehicle<'g>> {
        let handle = self
            .last_vehicle
            .filter(|h| g.vehicle_from_handle(*h).is_some())
            .unwrap_or_else(|| zrox::commands::player_vehicle(g));
        g.vehicle_from_handle(handle)
    }

    fn send_vehicle(&mut self, g: &Game<'_>) -> Result<()> {
        use zrox::__private::rt::engine;
        let (x, y) = g.waypoint().ok_or(Error::Refused("place a map waypoint first"))?;
        let vehicle = self.vehicle(g).ok_or(Error::Refused("no vehicle to send"))?;
        let me = g.player()?;
        if me.vehicle()?.is_some_and(|current| current.address() == vehicle.address()) {
            return Err(Error::Refused("exit the vehicle before sending it"));
        }
        let handle = vehicle.handle()?;
        let height = engine::terrain_height(x, y).unwrap_or(300.0);
        let probe = Vec3::new(x, y, height + 80.0);
        let _ = g.request_collision_at(probe);
        if let Some(old) = self.send_vehicle.take() {
            g.cancel(old);
        }
        let deadline = g.now_ms().saturating_add(5_000);
        self.send_vehicle = Some(g.every(150, move |g| {
            let Some(vehicle) = g.vehicle_from_handle(handle) else {
                crate::say(g, "The vehicle is no longer nearby");
                return Ok(Flow::Stop);
            };
            if g.player().ok().and_then(|me| me.vehicle().ok().flatten().map(|v| v.address())) == Some(vehicle.address()) {
                crate::say(g, "The vehicle is now occupied by you");
                return Ok(Flow::Stop);
            }
            if let Some(z) = engine::ground_z(probe) {
                vehicle.entity().set_position(Vec3::new(x, y, z + 0.7))?;
                let _ = vehicle.entity().set_velocity(Vec3::ZERO);
                crate::say(g, "Vehicle sent to the waypoint");
                return Ok(Flow::Stop);
            }
            if g.now_ms() >= deadline {
                crate::say(g, "Ground at the waypoint is outside the loaded area");
                return Ok(Flow::Stop);
            }
            let _ = g.request_collision_at(probe);
            Ok(Flow::Continue)
        }));
        Ok(())
    }

    fn density_page(&self) -> Page {
        Page::new(
            POPULATION,
            "Pedestrian Density",
            DENSITIES
                .iter()
                .enumerate()
                .map(|(i, (label, _))| Row::action(*label).detail(if self.density_choice == i { "Current" } else { "" }))
                .collect(),
        )
    }

    pub fn regen_page(&self) -> Page {
        Page::new(
            REGEN,
            "Health Regeneration",
            RECHARGE_LEVELS
                .iter()
                .enumerate()
                .map(|(i, (label, _))| Row::action(*label).detail(if self.recharge_choice == i { "Current" } else { "" }))
                .collect(),
        )
    }

    pub fn event(&mut self, g: &Game<'_>, menu: &mut Menu, event: &Event) -> Result<bool> {
        match *event {
            Event::Selected { page: crate::extras::P_ABILITIES, row: crate::extras::ABILITIES_REGEN } => menu.push(self.regen_page()),
            Event::Selected { page: WORLD, row: 0 } => menu.push(self.density_page()),
            Event::Selected { page: WORLD, row: 1 } => edit_date(g, menu)?,
            Event::Selected { page: WORLD, row: 2 } => enter_train(g)?,
            Event::Selected { page: WORLD, row: 6 } => {
                let mut before = DATE_BEFORE_EDIT.lock();
                let date = before.ok_or(Error::Refused("there is no previous date for this session"))?;
                g.set_date(date)?;
                *before = None;
                crate::say(g, "Original date restored");
            }
            Event::Toggled { page: WORLD, row, on } if (3..6).contains(&row) => {
                let i = row - 3;
                set_bool(g, &AMBIENT_OPTIONS[i].1, !on);
                if on {
                    AMBIENT.fetch_or(1 << i, Relaxed);
                } else {
                    AMBIENT.fetch_and(!(1 << i), Relaxed);
                }
            }
            Event::Selected { page: POPULATION, row } if row < DENSITIES.len() => {
                if let Some(id) = self.density.take() {
                    g.cancel(id);
                }
                self.density_choice = row;
                if row != 0 {
                    let density = DENSITIES[row].1;
                    self.density = Some(g.every(0, move |g| {
                        set_scalar(g, &cmd::SET_PED_DENSITY_MULTIPLIER_THIS_FRAME, density);
                        set_scalar(g, &cmd::SET_SCENARIO_PED_DENSITY_MULTIPLIER_THIS_FRAME, density);
                        Ok(Flow::Continue)
                    }));
                }
                if let Some(page) = menu.page_mut() {
                    page.set_rows(self.density_page().rows);
                }
            }
            Event::Selected { page: REGEN, row } if row < RECHARGE_LEVELS.len() => {
                if let Some(id) = self.recharge.take() {
                    g.cancel(id);
                }
                reset_recharge(g);
                self.recharge_choice = row;
                if row != 0 {
                    let rate = RECHARGE_LEVELS[row].1;
                    self.recharge = Some(g.every(300, move |g| {
                        if let Ok(handle) = g.player().and_then(|p| p.handle()) {
                            let previous = *RECHARGE.lock();
                            if previous != Some(handle) {
                                reset_recharge(g);
                            }
                            recharge(g, handle, rate);
                            *RECHARGE.lock() = Some(handle);
                        }
                        Ok(Flow::Continue)
                    }));
                }
                if let Some(page) = menu.page_mut() {
                    page.set_rows(self.regen_page().rows);
                }
            }
            Event::Selected { page: VEHICLE, row: 0 } => {
                let player = g.player()?;
                let vehicle = player.vehicle()?.ok_or(Error::Refused("get in the vehicle first"))?;
                self.last_vehicle = Some(vehicle.handle()?);
                crate::say(g, "Vehicle remembered for this session");
            }
            Event::Selected { page: VEHICLE, row: 1 } => {
                let vehicle = self.vehicle(g).ok_or(Error::Refused("no vehicle to bring"))?;
                let player = g.player()?;
                if player.vehicle()?.is_some_and(|v| v.address() == vehicle.address()) {
                    return Err(Error::Refused("you are already in that vehicle"));
                }
                let position = player.ahead(9.0)?;
                let _ = g.request_collision_at(position);
                vehicle.entity().set_position(position)?;
                vehicle.entity().set_heading(player.heading()?)?;
                crate::say(g, "Vehicle brought nearby");
            }
            Event::Selected { page: VEHICLE, row: 2 } => {
                let vehicle = self.vehicle(g).ok_or(Error::Refused("no vehicle to mark"))?;
                let replacement = g.add_blip_on_vehicle(BlipType::CAR, &vehicle)?;
                remove_marker(g);
                *VEHICLE_MARK.lock() = Some(replacement);
                let _ = g.set_blip_name(replacement, "My Vehicle");
                crate::say(g, "Vehicle marked on the map");
            }
            Event::Selected { page: VEHICLE, row: 3 } => remove_marker(g),
            Event::Selected { page: VEHICLE, row: 6 } => self.send_vehicle(g)?,
            Event::Selected {
                page: VEHICLE,
                row: row @ (4 | 5),
            } => {
                let player = g.player()?;
                let vehicle = player.vehicle()?.ok_or(Error::Refused("get in the vehicle first"))?;
                let handle = vehicle.handle()?;
                let mut args = Args::new();
                args.handle(handle);
                if row == 4 {
                    args.bool(false);
                    unsafe {
                        g.call(&cmd::SET_VEHICLE_IS_STOLEN, &args, 0);
                    }
                    let mut args = Args::new();
                    args.handle(handle).bool(true);
                    unsafe {
                        g.call(&cmd::SET_VEHICLE_HAS_BEEN_OWNED_BY_PLAYER, &args, 0);
                    }
                    crate::say(g, "Vehicle marked as owned");
                } else {
                    args.bool(true).bool(true);
                    unsafe {
                        g.call(&cmd::STOP_ENTITY_FIRE, &args, 0);
                    }
                    crate::say(g, "Vehicle extinguish requested");
                }
            }
            Event::Selected { page: GITHUB_UPDATE, row: 0 } => {
                let url = read_update_cache().release_url;
                open_url_in_browser(g, &url, "Opened VITrainer release in your browser");
            }
            Event::Selected { page: GITHUB_UPDATE, row: 1 } => {
                menu.push(github_changelog_page());
            }
            Event::Toggled { page: GITHUB_UPDATE, row: 2, on } => {
                RUN_UPDATER_ON_EXIT.store(on, Relaxed);
                crate::say(
                    g,
                    if on {
                        "VITrainer updater will open when you exit the game"
                    } else {
                        "Run updater on exit disabled"
                    },
                );
            }
            Event::Selected { page: GITHUB_CHANGELOG, row } => {
                let is_last = menu
                    .page()
                    .is_some_and(|p| row + 1 == p.rows.len());
                if is_last {
                    let url = read_update_cache().release_url;
                    open_url_in_browser(g, &url, "Opened VITrainer release in your browser");
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::parse_date;

    #[test]
    fn date_input_rejects_invalid_data() {
        assert_eq!(parse_date("2026-12-06").map(|d| (d.year, d.month, d.day)), Some((2026, 12, 6)));
        assert!(parse_date("2026-12-06-01").is_none());
    }
}
