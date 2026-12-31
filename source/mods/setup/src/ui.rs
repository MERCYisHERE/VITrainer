use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, EndPaint, GetDC, InvalidateRect, ReleaseDC, PAINTSTRUCT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows_sys::Win32::UI::Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, ShellExecuteW, HDROP};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect, GetMessageW,
    GetSystemMetrics, GetWindowLongPtrW, KillTimer, LoadCursorW, LoadIconW, MoveWindow,
    PostMessageW, PostQuitMessage, RegisterClassExW, SendMessageW, SetCursor,
    SetLayeredWindowAttributes, SetTimer, SetWindowLongPtrW, ShowWindow, TranslateMessage,
    GWLP_USERDATA, HTCAPTION, IDC_ARROW, IDC_HAND, LWA_ALPHA, MSG, SM_CXSCREEN, SM_CYSCREEN,
    SW_MINIMIZE, SW_SHOW, WM_APP, WM_DESTROY, WM_DROPFILES, WM_ERASEBKGND, WM_KEYDOWN,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCLBUTTONDOWN, WM_PAINT,
    WM_TIMER, WNDCLASSEXW, WS_CLIPCHILDREN, WS_EX_LAYERED, WS_POPUP,
};

use crate::engine::{
    self, LogTone, OperationOutcome, OrganizedLog, RunnerCandidate, APP_VERSION, OPTIONAL_ALL,
    OPTIONAL_MODS,
};
use crate::gfx::{
    argb, Backbuffer, Canvas, GdipGuard, Rect, Sprite, COLOR_AMBER, COLOR_CORAL, COLOR_DIM,
    COLOR_GREEN, COLOR_MAGENTA, COLOR_MUTED, COLOR_RED, COLOR_VIOLET, COLOR_WHITE,
};
use crate::scene;
use crate::updater::{self, ReleaseInfo};

const LOGICAL_W: f32 = 780.0;
const LOGICAL_H: f32 = 520.0;
const TIMER_ANIM: usize = 1;
const WM_WORKER_DONE: u32 = WM_APP + 10;
const WM_SCAN_DONE: u32 = WM_APP + 11;
const WM_UPDATE_CHECK_DONE: u32 = WM_APP + 12;
const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
const DWMWCP_ROUND: u32 = 2;
const WM_MOUSELEAVE: u32 = 0x02A3;
const MAX_VISIBLE_CHIPS: usize = 4;
/// Two columns of eight; more mods than that go on another page.
const MODS_PER_PAGE: usize = 16;

const EMBLEM_PNG: &[u8] = include_bytes!("../assets/vi_emblem.png");

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Install,
    Mods,
    Uninstall,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Main,
    UpdatePrompt,
    Changelog,
    Logs,
    Working,
    Result,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum HitId {
    None,
    TabInstall,
    TabMods,
    TabUninstall,
    BtnMin,
    BtnClose,
    RunnerChip(usize),
    RunnerRemove(usize),
    RunnerCustomChip,
    RunnerRemoveCustom,
    RunnerPagePrev,
    RunnerPageNext,
    RunnerBrowse,
    RunnerRefresh,
    OptModsToggle,
    OptModsCustomize,
    OptAutoUpdate,
    OptShortcuts,
    MainVerify,
    MainOpenLogs,
    MainChangelog,
    CtaInstall,
    ModRow(usize),
    ModsToggleAll,
    ModsDone,
    ModsPagePrev,
    ModsPageNext,
    UninstFull,
    UninstModsOnly,
    CtaUninstall,
    UpdInstallNow,
    UpdChangelog,
    UpdSkip,
    LogScrollUp,
    LogScrollDown,
    LogBack,
    LogOpenGithub,
    LogViewScrollUp,
    LogViewScrollDown,
    LogViewBack,
    LogViewCopy,
    ResOpenFolder,
    ResShowLog,
    ResLaunch,
    ResPrimary,
    ResBack,
}

struct HitBox {
    id: HitId,
    rect: Rect,
}

struct ProgressShared {
    pct: f32,
    stage: String,
    started: Instant,
    steps: Vec<(f32, String)>,
    outcome: Option<OperationOutcome>,
}

impl ProgressShared {
    fn record(&mut self, pct: f32, stage: &str) {
        self.pct = pct;
        let s = stage.to_string();
        if self.steps.last().map(|(_, last)| last.as_str()) != Some(stage) {
            self.steps.push((self.started.elapsed().as_secs_f32(), s.clone()));
        }
        self.stage = s;
    }
}

struct ScanShared {
    runners: Option<Vec<RunnerCandidate>>,
}

struct UpdateCheckShared {
    release: Option<ReleaseInfo>,
}

pub struct LaunchPromptConfig {
    pub target_dir: PathBuf,
    pub installed_version: String,
    pub release: ReleaseInfo,
}

const FADE_IN_SECS: f32 = 0.34;
const FADE_OUT_SECS: f32 = 0.24;

#[derive(Clone)]
enum CloseAction {
    CloseOnly,
    LaunchRunner(PathBuf),
}

struct AppState {
    hwnd: HWND,
    scale: f32,
    start_time: Instant,
    painted_once: bool,
    last_fade_tick: Option<Instant>,
    fade_in_progress: f32,
    fade_out_progress: Option<f32>,
    close_action: Option<CloseAction>,
    window_alpha: u8,
    bundle_dir: PathBuf,
    bundle_ready: bool,
    local_version: String,
    tab: Tab,
    screen: Screen,

    // Launch-gate mode (when popped up before a launcher due to an available update)
    launch_gate_mode: bool,
    launch_after_finish: bool,

    runners: Vec<RunnerCandidate>,
    scanning: bool,
    selected_idx: usize,
    chip_page: usize,
    mods_page: usize,
    custom_target: Option<RunnerCandidate>,

    optional_mask: u32,
    auto_update: bool,
    create_shortcuts: bool,
    uninstall_mods_only: bool,
    uninstall_remove_mask: u32,

    // GitHub update state
    available_release: Option<ReleaseInfo>,
    changelog_lines: Vec<(bool, String)>,
    changelog_scroll: usize,
    changelog_return: Screen,
    pending_remote_release: Option<ReleaseInfo>,

    // In-app log viewer state (vise.log or install/update activity log)
    active_log: Option<OrganizedLog>,
    log_scroll: usize,
    log_return: Screen,
    log_copied_until: Option<Instant>,
    last_op_log: Option<OrganizedLog>,

    last_op_was_uninstall: bool,
    working_title: String,
    progress_shared: Arc<Mutex<ProgressShared>>,
    scan_shared: Arc<Mutex<ScanShared>>,
    update_shared: Arc<Mutex<UpdateCheckShared>>,
    displayed_pct: f32,
    outcome: Option<OperationOutcome>,

    emblem: Option<Sprite>,
    backbuffer: Option<Backbuffer>,
    hitboxes: Vec<HitBox>,
    hovered: HitId,
    hover_anim: f32,
    tracking_mouse: bool,
    inline_notice: Option<String>,
}

impl AppState {
    fn new(bundle_dir: PathBuf, preselected: Option<PathBuf>) -> Self {
        let bundle_ready = engine::is_bundle_ready(&bundle_dir);
        let local_version = engine::read_package_version(&bundle_dir)
            .unwrap_or_else(|| APP_VERSION.to_string());
        let mut custom_target = None;
        let mut optional_mask = OPTIONAL_ALL;
        // Checked by default per user request
        let mut auto_update = true;
        let mut create_shortcuts = true;

        if let Some(p) = preselected {
            let dir = if p.is_file() {
                p.parent().unwrap_or(&p).to_path_buf()
            } else {
                p
            };
            let (resolved, exes, _) = engine::resolve_subfolder_redirect(&dir);
            let installed = engine::has_vitrainer_installed(&resolved);
            let ver = if installed {
                engine::read_package_version(&resolved)
            } else {
                None
            };
            optional_mask = engine::read_optional_mod_mask(&resolved);
            auto_update = engine::read_auto_update_setting(&resolved).unwrap_or(true);
            create_shortcuts = engine::read_shortcuts_setting(&resolved).unwrap_or(true);
            custom_target = Some(RunnerCandidate {
                dir: resolved.clone(),
                exe_name: exes.first().cloned().unwrap_or_else(|| "custom".to_string()),
                is_running: !engine::running_runners_in_dir(&resolved).is_empty(),
                vitrainer_installed: installed,
                installed_version: ver,
                source: "Selected".to_string(),
            });
        }

        Self {
            hwnd: null_mut(),
            scale: 1.0,
            start_time: Instant::now(),
            painted_once: false,
            last_fade_tick: None,
            fade_in_progress: 0.0,
            fade_out_progress: None,
            close_action: None,
            window_alpha: 0,
            bundle_dir,
            bundle_ready,
            local_version,
            tab: Tab::Install,
            screen: Screen::Main,
            launch_gate_mode: false,
            launch_after_finish: false,
            runners: Vec::new(),
            scanning: true,
            selected_idx: 0,
            chip_page: 0,
            mods_page: 0,
            custom_target,
            optional_mask,
            auto_update,
            create_shortcuts,
            uninstall_mods_only: false,
            uninstall_remove_mask: OPTIONAL_ALL,
            available_release: None,
            changelog_lines: Vec::new(),
            changelog_scroll: 0,
            changelog_return: Screen::Main,
            pending_remote_release: None,
            active_log: None,
            log_scroll: 0,
            log_return: Screen::Main,
            log_copied_until: None,
            last_op_log: None,
            last_op_was_uninstall: false,
            working_title: String::new(),
            progress_shared: Arc::new(Mutex::new(ProgressShared {
                pct: 0.0,
                stage: String::new(),
                started: Instant::now(),
                steps: Vec::new(),
                outcome: None,
            })),
            scan_shared: Arc::new(Mutex::new(ScanShared { runners: None })),
            update_shared: Arc::new(Mutex::new(UpdateCheckShared { release: None })),
            displayed_pct: 0.0,
            outcome: None,
            emblem: Sprite::from_png_bytes(EMBLEM_PNG),
            backbuffer: None,
            hitboxes: Vec::new(),
            hovered: HitId::None,
            hover_anim: 0.0,
            tracking_mouse: false,
            inline_notice: None,
        }
    }

    fn new_launch_prompt(cfg: LaunchPromptConfig) -> Self {
        let mut s = Self::new(cfg.target_dir.clone(), Some(cfg.target_dir.clone()));
        s.scanning = false;
        s.launch_gate_mode = true;
        s.launch_after_finish = true;
        s.local_version = cfg.installed_version;
        s.changelog_lines = updater::format_changelog_lines(&cfg.release.changelog);
        s.available_release = Some(cfg.release);
        s.screen = Screen::UpdatePrompt;
        s
    }

    fn begin_fade_out(&mut self, action: CloseAction) {
        if self.fade_out_progress.is_none() {
            self.fade_out_progress = Some(0.0);
            self.last_fade_tick = Some(Instant::now());
            self.close_action = Some(action);
        }
    }

    /// Advances smooth cubic-eased window fade-in / fade-out using clamped per-frame dt
    /// so startup work never causes a single-frame pop-in. Returns `true` when fade-out finished.
    fn tick_window_fade(&mut self) -> bool {
        if self.hwnd.is_null() || !self.painted_once {
            return false;
        }
        let now = Instant::now();
        let dt = self
            .last_fade_tick
            .map(|prev| now.duration_since(prev).as_secs_f32().clamp(0.004, 0.032))
            .unwrap_or(0.016);
        self.last_fade_tick = Some(now);

        if let Some(ref mut p) = self.fade_out_progress {
            *p = (*p + dt / FADE_OUT_SECS).min(1.0);
            let t = *p;
            let eased = t * t * (3.0 - 2.0 * t);
            let alpha = ((1.0 - eased) * 255.0).round().clamp(0.0, 255.0) as u8;
            if alpha != self.window_alpha {
                self.window_alpha = alpha;
                unsafe {
                    SetLayeredWindowAttributes(self.hwnd, 0, alpha, LWA_ALPHA);
                }
            }
            if t >= 1.0 {
                if let Some(CloseAction::LaunchRunner(dir)) = self.close_action.take() {
                    let _ = engine::launch_runner_exe(&dir);
                }
                unsafe {
                    DestroyWindow(self.hwnd);
                }
                return true;
            }
            return false;
        }
        if self.window_alpha < 255 {
            self.fade_in_progress = (self.fade_in_progress + dt / FADE_IN_SECS).min(1.0);
            let t = self.fade_in_progress;
            // Smooth cubic ease-out
            let eased = 1.0 - (1.0 - t).powi(3);
            let alpha = (eased * 255.0).round().clamp(0.0, 255.0) as u8;
            if alpha != self.window_alpha {
                self.window_alpha = alpha;
                unsafe {
                    SetLayeredWindowAttributes(self.hwnd, 0, alpha, LWA_ALPHA);
                }
            }
        }
        false
    }

    fn active_runner(&self) -> Option<&RunnerCandidate> {
        if let Some(ref c) = self.custom_target {
            return Some(c);
        }
        self.runners.get(self.selected_idx)
    }

    fn sync_settings_from_active(&mut self) {
        if let Some(r) = self.active_runner().cloned() {
            if r.vitrainer_installed {
                self.optional_mask = engine::read_optional_mod_mask(&r.dir);
                self.auto_update = engine::read_auto_update_setting(&r.dir).unwrap_or(true);
                self.create_shortcuts = engine::read_shortcuts_setting(&r.dir).unwrap_or(true);
            } else {
                self.auto_update = true;
                self.create_shortcuts = true;
            }
        }
    }

    fn open_changelog(&mut self, return_to: Screen) {
        self.changelog_return = return_to;
        self.changelog_scroll = 0;
        if self.changelog_lines.is_empty() {
            // Try cached update_status.json first, then local CHANGELOG.md, then fallback
            let cached_text = std::fs::read_to_string(
                updater::vitrainer_data_dir().join("update_status.json"),
            )
            .ok()
            .and_then(|raw| serde_json::from_str::<updater::CachedUpdateStatus>(&raw).ok())
            .map(|c| c.changelog)
            .filter(|s| !s.trim().is_empty());
            if let Some(text) = cached_text.or_else(|| engine::read_local_changelog_text(&self.bundle_dir)) {
                self.changelog_lines = updater::format_changelog_lines(&text);
            } else {
                self.changelog_lines = vec![
                    (true, format!("VITrainer v{}", self.local_version)),
                    (false, "Fetching latest release notes from GitHub...".to_string()),
                    (false, "Click \"View on GitHub\" below to view full release history online.".to_string()),
                ];
                self.start_update_check();
            }
        }
        self.screen = Screen::Changelog;
    }

    fn open_vise_log(&mut self) {
        let Some(runner) = self.active_runner().cloned() else {
            self.inline_notice = Some("Select a runner folder first to view its vise.log.".to_string());
            return;
        };
        self.inline_notice = None;
        self.active_log = Some(engine::load_organized_vise_log(&runner.dir));
        self.log_scroll = 0;
        self.log_return = Screen::Main;
        self.log_copied_until = None;
        self.screen = Screen::Logs;
    }

    fn open_operation_log(&mut self) {
        if let Some(ref log) = self.last_op_log {
            self.active_log = Some(log.clone());
            self.log_scroll = 0;
            self.log_return = Screen::Result;
            self.log_copied_until = None;
            self.screen = Screen::Logs;
        }
    }

    fn start_verify(&mut self) {
        let Some(runner) = self.active_runner().cloned() else {
            self.inline_notice = Some("Select a runner folder first to verify its files.".to_string());
            return;
        };
        if !runner.vitrainer_installed {
            self.inline_notice = Some("VITrainer is not installed in the selected folder yet.".to_string());
            return;
        }
        self.inline_notice = None;
        self.last_op_was_uninstall = false;
        self.screen = Screen::Working;
        self.working_title = "Verifying VITrainer files...".to_string();
        self.displayed_pct = 0.05;
        if let Ok(mut g) = self.progress_shared.lock() {
            g.started = Instant::now();
            g.steps.clear();
            g.outcome = None;
            g.record(0.05, "Checking SHA-256 checksums...");
        }
        let target = runner.dir.clone();
        let shared = self.progress_shared.clone();
        let hwnd_raw = self.hwnd as usize;
        thread::spawn(move || {
            let out = engine::verify_install(&target, |pct, stage| {
                if let Ok(mut g) = shared.lock() {
                    g.record(pct, stage);
                }
            });
            if let Ok(mut g) = shared.lock() {
                g.pct = 1.0;
                g.outcome = Some(out);
            }
            if hwnd_raw != 0 {
                unsafe {
                    PostMessageW(hwnd_raw as HWND, WM_WORKER_DONE, 0, 0);
                }
            }
        });
    }

    fn refresh_runners_now(&mut self) {
        self.inline_notice = None;
        for r in &mut self.runners {
            r.is_running = !engine::running_runners_in_dir(&r.dir).is_empty();
            r.vitrainer_installed = engine::has_vitrainer_installed(&r.dir);
            r.installed_version = if r.vitrainer_installed {
                engine::read_package_version(&r.dir)
            } else {
                None
            };
        }
        if let Some(ref mut ct) = self.custom_target {
            ct.is_running = !engine::running_runners_in_dir(&ct.dir).is_empty();
            ct.vitrainer_installed = engine::has_vitrainer_installed(&ct.dir);
            ct.installed_version = if ct.vitrainer_installed {
                engine::read_package_version(&ct.dir)
            } else {
                None
            };
        }
        self.sync_settings_from_active();
    }

    fn select_folder(&mut self, path: PathBuf) {
        let dir = if path.is_file() {
            path.parent().unwrap_or(&path).to_path_buf()
        } else {
            path
        };
        let (resolved, exes, _) = engine::resolve_subfolder_redirect(&dir);
        if exes.is_empty() && engine::is_pure_game_data_folder(&resolved) {
            self.inline_notice = Some(
                "That's your game .rpf data folder — select your runner folder (LMB\\bin, VODKA, TEQUILA, SUSPECT, etc.)."
                    .to_string(),
            );
            return;
        }
        // Manually browsing/dropping a folder unhides it so it returns to auto-detection permanently.
        engine::unhide_runner_dir(&resolved);
        self.inline_notice = None;
        // If already in detected list, select that chip cleanly!
        let norm_lower = resolved.to_string_lossy().to_lowercase();
        if let Some(idx) = self
            .runners
            .iter()
            .position(|r| r.dir.to_string_lossy().to_lowercase() == norm_lower)
        {
            self.custom_target = None;
            self.selected_idx = idx;
            self.chip_page = idx / MAX_VISIBLE_CHIPS;
            self.sync_settings_from_active();
            return;
        }
        let installed = engine::has_vitrainer_installed(&resolved);
        let ver = if installed {
            engine::read_package_version(&resolved)
        } else {
            None
        };
        let candidate = RunnerCandidate {
            dir: resolved.clone(),
            exe_name: exes.first().cloned().unwrap_or_else(|| "custom folder".to_string()),
            is_running: !engine::running_runners_in_dir(&resolved).is_empty(),
            vitrainer_installed: installed,
            installed_version: ver,
            source: "Selected".to_string(),
        };
        if !exes.is_empty() {
            self.runners.push(candidate);
            let idx = self.runners.len() - 1;
            self.custom_target = None;
            self.selected_idx = idx;
            self.chip_page = idx / MAX_VISIBLE_CHIPS;
        } else {
            self.custom_target = Some(candidate);
        }
        self.sync_settings_from_active();
    }

    fn start_scan(&mut self) {
        self.scanning = true;
        let bundle = self.bundle_dir.clone();
        let shared = self.scan_shared.clone();
        let hwnd_raw = self.hwnd as usize;
        thread::spawn(move || {
            let found = engine::find_candidate_runners(&bundle);
            if let Ok(mut guard) = shared.lock() {
                guard.runners = Some(found);
            }
            if hwnd_raw != 0 {
                unsafe {
                    PostMessageW(hwnd_raw as HWND, WM_SCAN_DONE, 0, 0);
                }
            }
        });
    }

    fn start_update_check(&mut self) {
        if std::env::var("VITRAINER_SKIP_UPDATE").map(|v| v.trim() == "1").unwrap_or(false) {
            return;
        }
        let local_ver = self.local_version.clone();
        let shared = self.update_shared.clone();
        let hwnd_raw = self.hwnd as usize;
        thread::spawn(move || {
            if let Ok(rel) = updater::fetch_latest_release(2500) {
                updater::write_update_status_cache(&local_ver, &rel);
                if let Ok(mut g) = shared.lock() {
                    g.release = Some(rel);
                }
                if hwnd_raw != 0 {
                    unsafe {
                        PostMessageW(hwnd_raw as HWND, WM_UPDATE_CHECK_DONE, 0, 0);
                    }
                }
            }
        });
    }

    fn start_install(&mut self, remote_override: Option<ReleaseInfo>) {
        let Some(runner) = self.active_runner().cloned() else {
            self.inline_notice =
                Some("Select your runner folder first (click a runner pill or Browse).".to_string());
            return;
        };
        self.inline_notice = None;
        self.last_op_was_uninstall = false;
        self.screen = Screen::Working;

        let needs_download = remote_override.is_some() || !self.bundle_ready;
        self.working_title = if let Some(ref rel) = remote_override {
            format!("Updating to v{}...", rel.version)
        } else if !self.bundle_ready {
            "Downloading VITrainer...".to_string()
        } else if runner.vitrainer_installed {
            "Updating VITrainer...".to_string()
        } else {
            "Installing VITrainer...".to_string()
        };
        self.displayed_pct = 0.02;
        if let Ok(mut g) = self.progress_shared.lock() {
            g.started = Instant::now();
            g.steps.clear();
            g.outcome = None;
            g.record(
                0.02,
                if needs_download {
                    "Contacting GitHub for latest verified release..."
                } else {
                    "Preparing installation..."
                },
            );
        }

        let bundle = self.bundle_dir.clone();
        let target = runner.dir.clone();
        let mask = self.optional_mask;
        let auto_update = self.auto_update;
        let create_shortcuts = self.create_shortcuts;
        let shared = self.progress_shared.clone();
        let hwnd_raw = self.hwnd as usize;
        let fallback_rel = remote_override.or_else(|| {
            if !self.bundle_ready {
                self.available_release.clone()
            } else {
                None
            }
        });

        thread::spawn(move || {
            let outcome = if needs_download {
                let rel_res = match fallback_rel {
                    Some(r) => Ok(r),
                    None => updater::fetch_latest_release(6000),
                };
                match rel_res {
                    Err(e) => OperationOutcome {
                        exit_code: 2,
                        title: "Download unavailable".to_string(),
                        subtitle: e,
                        details: vec![
                            "Connect to the internet or extract the full VITrainer ZIP next to VITrainer-Setup.exe."
                                .to_string(),
                        ],
                        target_dir: target,
                        launch_target: None,
                        warnings: vec![],
                    },
                    Ok(rel) => {
                        match updater::download_and_extract_release(&rel, |pct, stage| {
                            if let Ok(mut g) = shared.lock() {
                                g.record(pct, stage);
                            }
                        }) {
                            Err(e) => OperationOutcome {
                                exit_code: 1,
                                title: "Download failed".to_string(),
                                subtitle: e,
                                details: vec!["No changes were made to your runner folder.".to_string()],
                                target_dir: target,
                                launch_target: None,
                                warnings: vec![],
                            },
                            Ok((temp_root, extracted_bundle)) => {
                                let res = engine::install_core(
                                    &extracted_bundle,
                                    &target,
                                    mask,
                                    auto_update,
                                    create_shortcuts,
                                    |pct, stage| {
                                        if let Ok(mut g) = shared.lock() {
                                            g.record(0.75 + pct * 0.25, stage);
                                        }
                                    },
                                );
                                if res.exit_code == 0 {
                                    updater::write_update_status_cache(&rel.version, &rel);
                                }
                                let _ = std::fs::remove_dir_all(&temp_root);
                                res
                            }
                        }
                    }
                }
            } else {
                engine::install_core(&bundle, &target, mask, auto_update, create_shortcuts, |pct, stage| {
                    if let Ok(mut g) = shared.lock() {
                        g.record(pct, stage);
                    }
                })
            };

            if let Ok(mut g) = shared.lock() {
                g.pct = 1.0;
                g.outcome = Some(outcome);
            }
            if hwnd_raw != 0 {
                unsafe {
                    PostMessageW(hwnd_raw as HWND, WM_WORKER_DONE, 0, 0);
                }
            }
        });
    }

    fn start_uninstall(&mut self) {
        let Some(runner) = self.active_runner().cloned() else {
            self.inline_notice = Some("Select the runner folder to uninstall from.".to_string());
            return;
        };
        self.inline_notice = None;
        self.last_op_was_uninstall = true;
        self.screen = Screen::Working;
        self.working_title = if self.uninstall_mods_only {
            "Removing extra mods...".to_string()
        } else {
            "Uninstalling VITrainer...".to_string()
        };
        self.displayed_pct = 0.05;
        if let Ok(mut g) = self.progress_shared.lock() {
            g.started = Instant::now();
            g.steps.clear();
            g.outcome = None;
            g.record(0.05, "Checking target folder...");
        }
        let bundle = self.bundle_dir.clone();
        let target = runner.dir.clone();
        let mods_only = self.uninstall_mods_only;
        let remove_mask = self.uninstall_remove_mask;
        let shared = self.progress_shared.clone();
        let hwnd_raw = self.hwnd as usize;
        thread::spawn(move || {
            let out = if mods_only {
                engine::uninstall_optional_mods(&bundle, &target, remove_mask, |pct, stage| {
                    if let Ok(mut g) = shared.lock() {
                        g.record(pct, stage);
                    }
                })
            } else {
                engine::uninstall_core(&bundle, &target, |pct, stage| {
                    if let Ok(mut g) = shared.lock() {
                        g.record(pct, stage);
                    }
                })
            };
            if let Ok(mut g) = shared.lock() {
                g.pct = 1.0;
                g.outcome = Some(out);
            }
            if hwnd_raw != 0 {
                unsafe {
                    PostMessageW(hwnd_raw as HWND, WM_WORKER_DONE, 0, 0);
                }
            }
        });
    }

    fn add_hit(&mut self, id: HitId, rect: Rect) {
        self.hitboxes.push(HitBox { id, rect });
    }

    fn h_amt(&self, id: HitId) -> f32 {
        if self.hovered == id {
            self.hover_anim
        } else {
            0.0
        }
    }

    fn render(&mut self, ref_dc: windows_sys::Win32::Graphics::Gdi::HDC) {
        let px_w = (LOGICAL_W * self.scale).round() as i32;
        let px_h = (LOGICAL_H * self.scale).round() as i32;
        let need_new = match &self.backbuffer {
            Some(bb) => bb.width != px_w || bb.height != px_h,
            None => true,
        };
        if need_new {
            self.backbuffer = Some(Backbuffer::new(ref_dc, px_w, px_h));
        }

        self.hitboxes.clear();
        let time_s = self.start_time.elapsed().as_secs_f32();
        let mem_dc = self.backbuffer.as_ref().unwrap().mem_dc;
        let c = Canvas::from_hdc(mem_dc, self.scale);

        // 1. Atmospheric Vice City backdrop
        scene::draw_vice_backdrop(&c, LOGICAL_W, LOGICAL_H, time_s);

        // 2. Top bar
        if self.screen == Screen::Main {
            let tabs = [
                (HitId::TabInstall, Tab::Install, "Install", 78.0),
                (HitId::TabMods, Tab::Mods, "Optional Mods", 122.0),
                (HitId::TabUninstall, Tab::Uninstall, "Uninstall", 88.0),
            ];
            let mut tx = 22.0;
            for (hid, tab, label, tw) in tabs {
                let r = Rect::new(tx, 18.0, tw, 31.0);
                let active = self.tab == tab;
                c.draw_glass_pill(r, self.h_amt(hid), active);
                c.draw_text(
                    label,
                    r,
                    12.5,
                    active,
                    if active { COLOR_WHITE } else { COLOR_MUTED },
                    1,
                    1,
                    false,
                );
                self.add_hit(hid, r);
                tx += tw + 8.0;
            }
        } else if matches!(self.screen, Screen::UpdatePrompt | Screen::Changelog) {
            let badge = Rect::new(22.0, 18.0, 148.0, 31.0);
            c.fill_rounded_rect(badge, 15.5, argb(128, 22, 10, 38));
            c.stroke_rounded_rect(badge, 15.5, argb(80, 235, 22, 142), 1.0);
            c.fill_circle(badge.x + 15.0, badge.y + 15.5, 4.0, COLOR_CORAL);
            c.draw_text(
                "GitHub Update",
                Rect::new(badge.x + 24.0, badge.y, badge.w - 30.0, badge.h),
                12.0,
                true,
                COLOR_WHITE,
                0,
                1,
                false,
            );
        }

        // Minimize & Close circles
        let min_r = Rect::new(LOGICAL_W - 22.0 - 32.0 - 8.0 - 32.0, 18.0, 32.0, 32.0);
        let close_r = Rect::new(LOGICAL_W - 22.0 - 32.0, 18.0, 32.0, 32.0);
        c.draw_glass_pill(min_r, self.h_amt(HitId::BtnMin), false);
        c.draw_line(
            min_r.x + 11.0,
            min_r.y + 16.0,
            min_r.x + 21.0,
            min_r.y + 16.0,
            COLOR_WHITE,
            1.5,
        );
        self.add_hit(HitId::BtnMin, min_r);

        let close_h = self.h_amt(HitId::BtnClose);
        c.fill_circle(
            close_r.x + 16.0,
            close_r.y + 16.0,
            16.0,
            if close_h > 0.05 {
                argb((120.0 + close_h * 90.0) as u8, 220, 38, 72)
            } else {
                argb(115, 16, 8, 28)
            },
        );
        c.stroke_circle(
            close_r.x + 16.0,
            close_r.y + 16.0,
            15.5,
            argb(40, 255, 225, 250),
            1.0,
        );
        c.draw_close_x(close_r.x + 16.0, close_r.y + 16.0, 5.0, COLOR_WHITE);
        self.add_hit(HitId::BtnClose, close_r);

        // 3. Screen body
        match self.screen {
            Screen::Main => match self.tab {
                Tab::Install => self.render_install_tab(&c, time_s),
                Tab::Mods => self.render_mods_tab(&c),
                Tab::Uninstall => self.render_uninstall_tab(&c, time_s),
            },
            Screen::UpdatePrompt => self.render_update_prompt(&c, time_s),
            Screen::Changelog => self.render_changelog(&c),
            Screen::Logs => self.render_logs_viewer(&c),
            Screen::Working => self.render_working(&c, time_s),
            Screen::Result => self.render_result(&c, time_s),
        }

        // 4. Footer + bottom utility glass pills matching top navigation style
        if self.screen == Screen::Main {
            let bot_y = LOGICAL_H - 48.0;
            let verify_r = Rect::new(22.0, bot_y, 102.0, 32.0);
            c.draw_glass_pill(verify_r, self.h_amt(HitId::MainVerify), false);
            c.draw_text("Verify Files", verify_r, 12.2, true, COLOR_WHITE, 1, 1, false);
            self.add_hit(HitId::MainVerify, verify_r);

            let logs_r = Rect::new(22.0 + 102.0 + 8.0, bot_y, 94.0, 32.0);
            c.draw_glass_pill(logs_r, self.h_amt(HitId::MainOpenLogs), false);
            c.draw_text("Open Logs", logs_r, 12.2, true, COLOR_WHITE, 1, 1, false);
            self.add_hit(HitId::MainOpenLogs, logs_r);

            let log_r = Rect::new(LOGICAL_W - 22.0 - 102.0, bot_y, 102.0, 32.0);
            c.draw_glass_pill(log_r, self.h_amt(HitId::MainChangelog), false);
            c.draw_text("Changelog", log_r, 12.2, true, COLOR_WHITE, 1, 1, false);
            self.add_hit(HitId::MainChangelog, log_r);
        }

        c.draw_text(
            &format!("VITrainer {}  ·  GTA VI 1.0.2.1", self.local_version),
            Rect::new(240.0, LOGICAL_H - 42.0, LOGICAL_W - 480.0, 20.0),
            11.8,
            false,
            COLOR_DIM,
            1,
            1,
            false,
        );
    }

    /// Sleek Vice City Runner Chip Selector:
    /// Row 1: Clickable named runner chips ([● LMB] [● VODKA] [● TEQUILA] ... [Browse...] [Refresh])
    ///        Hovering any runner chip reveals a matching circular × badge on its top-right corner to dismiss it.
    /// Row 2: Crisp subtle full-path + exe readout right below so it's 100% unmistakable.
    fn render_runner_selector(&mut self, c: &Canvas, top_y: f32) {
        let chip_h = 34.0;
        let gap = 8.0;
        let browse_w = 82.0;
        let refresh_w = 74.0;

        if self.scanning && self.runners.is_empty() && self.custom_target.is_none() {
            let pill = Rect::new(150.0, top_y, 480.0, 36.0);
            c.fill_rounded_rect(pill, 18.0, argb(140, 14, 7, 26));
            c.stroke_rounded_rect(pill, 18.0, argb(38, 255, 215, 245), 1.0);
            c.draw_text(
                "Scanning drives for LMB, VODKA, TEQUILA, SUSPECT & GTA VI runners...",
                pill,
                12.5,
                false,
                COLOR_MUTED,
                1,
                1,
                false,
            );
            return;
        }

        // Build visible chip list (either detected runners page, plus custom chip if outside list)
        let total = self.runners.len();
        let has_pages = total > MAX_VISIBLE_CHIPS;
        let start_i = (self.chip_page * MAX_VISIBLE_CHIPS).min(total);
        let end_i = (start_i + MAX_VISIBLE_CHIPS).min(total);

        let mut chip_specs: Vec<(Option<usize>, String, bool, bool, bool)> = Vec::new();
        for idx in start_i..end_i {
            let r = &self.runners[idx];
            let selected = self.custom_target.is_none() && self.selected_idx == idx;
            chip_specs.push((
                Some(idx),
                engine::runner_short_name(&r.dir),
                selected,
                r.vitrainer_installed,
                r.is_running,
            ));
        }
        if let Some(ref ct) = self.custom_target {
            chip_specs.push((
                None,
                engine::runner_short_name(&ct.dir),
                true,
                ct.vitrainer_installed,
                ct.is_running,
            ));
        }

        let estimate_text_w = |name: &str| -> f32 {
            name.chars()
                .map(|ch| {
                    if matches!(ch, 'W' | 'M') {
                        10.8
                    } else if matches!(ch, 'I' | 'i' | 'l' | '1' | '.' | '-') {
                        4.8
                    } else if ch.is_ascii_uppercase() {
                        8.8
                    } else {
                        7.2
                    }
                })
                .sum()
        };

        // Measure chip widths dynamically so uppercase names like VODKA / TEQUILA sit centered cleanly
        let chip_widths: Vec<f32> = chip_specs
            .iter()
            .map(|(_, name, _, _, _)| (estimate_text_w(name) + 40.0).clamp(76.0, 148.0))
            .collect();
        let nav_w = if has_pages { 28.0 } else { 0.0 };
        let chips_sum: f32 = chip_widths.iter().sum::<f32>()
            + if chip_widths.is_empty() {
                0.0
            } else {
                (chip_widths.len() as f32 - 1.0) * gap
            };
        let total_w = chips_sum
            + (if chip_widths.is_empty() { 0.0 } else { gap })
            + browse_w
            + gap
            + refresh_w
            + if has_pages { (nav_w + gap) * 2.0 } else { 0.0 };
        let mut x = ((LOGICAL_W - total_w) * 0.5).max(20.0);

        if has_pages {
            let prev_r = Rect::new(x, top_y + 2.0, nav_w, 30.0);
            c.draw_glass_pill(prev_r, self.h_amt(HitId::RunnerPagePrev), false);
            c.draw_chevron_left(prev_r.x + nav_w * 0.5, prev_r.y + 15.0, 6.0, COLOR_WHITE);
            self.add_hit(HitId::RunnerPagePrev, prev_r);
            x += nav_w + gap;
        }

        // Defer rendering any hovered top-right × badge until after all chips so it layers cleanly on top
        let mut hover_badge: Option<(f32, f32, HitId)> = None;

        for (k, (opt_idx, name, selected, installed, running)) in chip_specs.iter().enumerate() {
            let cw = chip_widths[k];
            let r = Rect::new(x, top_y, cw, chip_h);
            let chip_hid = opt_idx.map(HitId::RunnerChip).unwrap_or(HitId::RunnerCustomChip);
            let remove_hid = opt_idx.map(HitId::RunnerRemove).unwrap_or(HitId::RunnerRemoveCustom);
            let chip_hovered = self.hovered == chip_hid || self.hovered == remove_hid;
            let h = if chip_hovered { self.hover_anim.max(0.55) } else { 0.0 };
            if *selected {
                c.draw_glow_pill(r, 17.0, 0.35);
                c.fill_rounded_rect(r, 17.0, argb(195, 36, 12, 58));
                c.stroke_rounded_rect(r, 17.0, COLOR_MAGENTA, 1.6);
            } else {
                c.fill_rounded_rect(r, 17.0, argb((122.0 + h * 48.0) as u8, 15, 8, 28));
                c.stroke_rounded_rect(r, 17.0, argb((30.0 + h * 50.0) as u8, 255, 220, 248), 1.0);
            }
            // Status dot
            let dot_col = if *running {
                COLOR_AMBER
            } else if *installed {
                COLOR_GREEN
            } else if *selected {
                COLOR_CORAL
            } else {
                argb(120, 200, 185, 220)
            };
            let est_text_w = estimate_text_w(name).min(cw - 28.0);
            let content_w = 14.0 + est_text_w;
            let start_x = r.x + ((cw - content_w) * 0.5).max(11.0);
            c.fill_circle(start_x + 4.0, r.y + chip_h * 0.5, 4.0, dot_col);
            c.draw_text(
                name,
                Rect::new(start_x + 12.0, r.y, (r.x + cw - 6.0) - (start_x + 12.0), chip_h),
                12.4,
                *selected,
                if *selected { COLOR_WHITE } else { COLOR_MUTED },
                0,
                1,
                false,
            );
            self.add_hit(chip_hid, r);
            if chip_hovered {
                hover_badge = Some((r.x + r.w - 3.0, r.y + 3.0, remove_hid));
            }
            x += cw + gap;
        }

        if has_pages {
            let next_r = Rect::new(x, top_y + 2.0, nav_w, 30.0);
            c.draw_glass_pill(next_r, self.h_amt(HitId::RunnerPageNext), false);
            c.draw_chevron_right(next_r.x + nav_w * 0.5, next_r.y + 15.0, 6.0, COLOR_WHITE);
            self.add_hit(HitId::RunnerPageNext, next_r);
            x += nav_w + gap;
        }

        let browse_r = Rect::new(x, top_y, browse_w, chip_h);
        c.draw_glass_pill(browse_r, self.h_amt(HitId::RunnerBrowse), false);
        c.draw_text("Browse...", browse_r, 12.2, true, COLOR_WHITE, 1, 1, false);
        self.add_hit(HitId::RunnerBrowse, browse_r);
        x += browse_w + gap;

        let refresh_r = Rect::new(x, top_y, refresh_w, chip_h);
        c.draw_glass_pill(refresh_r, self.h_amt(HitId::RunnerRefresh), false);
        c.draw_text(
            if self.scanning { "..." } else { "Refresh" },
            refresh_r,
            12.2,
            true,
            if self.scanning { COLOR_MUTED } else { COLOR_WHITE },
            1,
            1,
            false,
        );
        self.add_hit(HitId::RunnerRefresh, refresh_r);

        // Top-right circular × dismiss badge (matching the window's top-right Close × button)
        if let Some((bx, by, remove_hid)) = hover_badge {
            let x_h = self.h_amt(remove_hid);
            let on_x = self.hovered == remove_hid;
            let fill_col = if on_x {
                argb((195.0 + x_h * 50.0) as u8, 220, 38, 72)
            } else {
                argb(232, 22, 10, 38)
            };
            let stroke_col = if on_x {
                argb(130, 255, 225, 250)
            } else {
                argb(95, 255, 225, 250)
            };
            c.fill_circle(bx, by, 8.5, fill_col);
            c.stroke_circle(bx, by, 8.2, stroke_col, 1.0);
            c.draw_close_x(bx, by, 3.1, COLOR_WHITE);
            self.add_hit(remove_hid, Rect::new(bx - 10.0, by - 10.0, 20.0, 20.0));
        }

        // Row 2: Crisp full-path & status line directly below the chips
        let path_y = top_y + chip_h + 7.0;
        if let Some(r) = self.active_runner().cloned() {
            let status_txt = if r.is_running {
                format!("{}  ·  {} (Running!)", r.dir.display(), r.exe_name)
            } else if r.vitrainer_installed {
                let v = r
                    .installed_version
                    .as_deref()
                    .map(|v| format!("v{v} installed"))
                    .unwrap_or_else(|| "VITrainer installed".to_string());
                format!("{}  ·  {}  ·  {}", r.dir.display(), r.exe_name, v)
            } else {
                format!("{}  ·  {}", r.dir.display(), r.exe_name)
            };
            let col = if r.is_running { COLOR_AMBER } else { COLOR_MUTED };
            c.draw_text(
                &status_txt,
                Rect::new(48.0, path_y, LOGICAL_W - 96.0, 20.0),
                11.8,
                false,
                col,
                1,
                1,
                true,
            );
        } else {
            c.draw_text(
                "No runner detected — click Browse... or drag & drop your runner folder here",
                Rect::new(48.0, path_y, LOGICAL_W - 96.0, 20.0),
                12.0,
                false,
                COLOR_AMBER,
                1,
                1,
                false,
            );
        }
    }

    fn render_install_tab(&mut self, c: &Canvas, time_s: f32) {
        let cx = LOGICAL_W * 0.5;
        scene::draw_hero_emblem(c, cx, 114.0, self.emblem.as_ref(), time_s, false);

        let active = self.active_runner().cloned();
        let is_update = active.as_ref().map(|r| r.vitrainer_installed).unwrap_or(false);
        let headline = if is_update {
            "Update VITrainer"
        } else {
            "Install VITrainer"
        };
        c.draw_text(
            headline,
            Rect::new(0.0, 184.0, LOGICAL_W, 38.0),
            30.0,
            true,
            COLOR_WHITE,
            1,
            1,
            false,
        );

        let sub = if !self.bundle_ready {
            "Standalone web installer  ·  Downloads the latest verified release from GitHub".to_string()
        } else if let Some(ref r) = active {
            let short = engine::runner_short_name(&r.dir);
            if r.vitrainer_installed {
                format!("Target: {short}  ·  Ready to update or repair VITrainer")
            } else {
                format!("Target: {short}  ·  All-in-one GTA VI trainer & script extender")
            }
        } else {
            "All-in-one GTA VI trainer, customization studio & script extender".to_string()
        };
        c.draw_text(
            &sub,
            Rect::new(40.0, 224.0, LOGICAL_W - 80.0, 22.0),
            13.2,
            false,
            COLOR_MUTED,
            1,
            1,
            false,
        );

        // Sleek runner chip selector + path line
        self.render_runner_selector(c, 258.0);

        // Three sleek Madify-style option pills centered across one clean row
        let opt_count = (0..OPTIONAL_MODS.len())
            .filter(|&i| engine::test_optional_mod(self.optional_mask, i))
            .count();
        let p1_w = 236.0;
        let p2_w = 212.0;
        let p3_w = 224.0;
        let gap = 10.0;
        let start_x = (LOGICAL_W - (p1_w + p2_w + p3_w + gap * 2.0)) * 0.5;
        let opt_y = 332.0;

        // Pill 1: Optional Mods
        let p1 = Rect::new(start_x, opt_y, p1_w, 38.0);
        c.draw_glass_pill(
            p1,
            self.h_amt(HitId::OptModsToggle).max(self.h_amt(HitId::OptModsCustomize)),
            false,
        );
        c.draw_checkbox(p1.x + 11.0, p1.y + 9.0, 20.0, opt_count > 0);
        c.draw_text(
            &format!("Optional mods ({opt_count}/{})", OPTIONAL_MODS.len()),
            Rect::new(p1.x + 37.0, p1.y, 144.0, p1.h),
            12.2,
            false,
            COLOR_WHITE,
            0,
            1,
            false,
        );
        let cust_r = Rect::new(p1.x + p1.w - 52.0, p1.y + 7.0, 44.0, 24.0);
        c.fill_rounded_rect(
            cust_r,
            12.0,
            argb((45.0 + self.h_amt(HitId::OptModsCustomize) * 55.0) as u8, 255, 110, 190),
        );
        c.draw_text("Edit", cust_r, 11.0, true, COLOR_WHITE, 1, 1, false);
        self.add_hit(HitId::OptModsToggle, Rect::new(p1.x, p1.y, p1.w - 56.0, p1.h));
        self.add_hit(HitId::OptModsCustomize, cust_r);

        // Pill 2: Check updates on launch (checked by default)
        let p2 = Rect::new(start_x + p1_w + gap, opt_y, p2_w, 38.0);
        c.draw_glass_pill(p2, self.h_amt(HitId::OptAutoUpdate), false);
        c.draw_checkbox(p2.x + 11.0, p2.y + 9.0, 20.0, self.auto_update);
        c.draw_text(
            "Check updates on launch",
            Rect::new(p2.x + 37.0, p2.y, p2.w - 43.0, p2.h),
            12.2,
            false,
            COLOR_WHITE,
            0,
            1,
            false,
        );
        self.add_hit(HitId::OptAutoUpdate, p2);

        // Pill 3: Desktop & Start Menu shortcuts (checked by default)
        let p3 = Rect::new(start_x + p1_w + gap + p2_w + gap, opt_y, p3_w, 38.0);
        c.draw_glass_pill(p3, self.h_amt(HitId::OptShortcuts), false);
        c.draw_checkbox(p3.x + 11.0, p3.y + 9.0, 20.0, self.create_shortcuts);
        c.draw_text(
            "Desktop & Start shortcut",
            Rect::new(p3.x + 37.0, p3.y, p3.w - 43.0, p3.h),
            12.2,
            false,
            COLOR_WHITE,
            0,
            1,
            false,
        );
        self.add_hit(HitId::OptShortcuts, p3);

        // Big signature gradient CTA pill button
        let cta = Rect::new(cx - 126.0, 394.0, 252.0, 50.0);
        let can_install = active.is_some();
        let cta_label = if !self.bundle_ready {
            "Download & Install"
        } else if is_update {
            "Update now"
        } else {
            "Install now"
        };
        c.draw_cta_button(cta, cta_label, self.h_amt(HitId::CtaInstall), can_install);
        if can_install {
            self.add_hit(HitId::CtaInstall, cta);
        }

        if let Some(ref note) = self.inline_notice {
            c.draw_text(
                note,
                Rect::new(40.0, 452.0, LOGICAL_W - 80.0, 22.0),
                12.0,
                false,
                COLOR_AMBER,
                1,
                1,
                false,
            );
        } else if active.as_ref().map(|r| r.is_running).unwrap_or(false) {
            c.draw_text(
                "Close the running game/runner before clicking Install so DLLs are not locked.",
                Rect::new(40.0, 452.0, LOGICAL_W - 80.0, 22.0),
                12.0,
                false,
                COLOR_AMBER,
                1,
                1,
                false,
            );
        }
    }

    fn render_mods_tab(&mut self, c: &Canvas) {
        c.draw_text(
            "Optional Mods",
            Rect::new(0.0, 62.0, LOGICAL_W, 34.0),
            24.0,
            true,
            COLOR_WHITE,
            1,
            1,
            false,
        );
        let pages = OPTIONAL_MODS.len().div_ceil(MODS_PER_PAGE);
        self.mods_page = self.mods_page.min(pages - 1);
        let mut subtitle = "Choose which integrated mods to include alongside VITrainer and VISE.".to_string();
        if pages > 1 {
            subtitle += &format!("  Page {} of {pages}", self.mods_page + 1);
        }
        c.draw_text(
            &subtitle,
            Rect::new(40.0, 96.0, LOGICAL_W - 80.0, 20.0),
            12.8,
            false,
            COLOR_MUTED,
            1,
            1,
            false,
        );

        let col_w = 342.0;
        let row_h = 30.0;
        let gap_x = 16.0;
        let gap_y = 6.0;
        let left_x = (LOGICAL_W - (col_w * 2.0 + gap_x)) * 0.5;
        let top_y = 126.0;
        let first = self.mods_page * MODS_PER_PAGE;

        for (i, name) in OPTIONAL_MODS.iter().enumerate().skip(first).take(MODS_PER_PAGE) {
            let col = (i - first) / (MODS_PER_PAGE / 2);
            let row = (i - first) % (MODS_PER_PAGE / 2);
            let x = left_x + col as f32 * (col_w + gap_x);
            let y = top_y + row as f32 * (row_h + gap_y);
            let r = Rect::new(x, y, col_w, row_h);
            let checked = engine::test_optional_mod(self.optional_mask, i);
            let hid = HitId::ModRow(i);
            let h = self.h_amt(hid);
            c.fill_rounded_rect(r, 15.0, argb((122.0 + h * 45.0) as u8, 16, 8, 28));
            c.stroke_rounded_rect(
                r,
                15.0,
                if checked {
                    argb((68.0 + h * 50.0) as u8, 245, 70, 170)
                } else {
                    argb((26.0 + h * 35.0) as u8, 255, 225, 250)
                },
                1.0,
            );
            c.draw_checkbox(r.x + 10.0, r.y + 5.5, 19.0, checked);
            c.draw_text(
                name,
                Rect::new(r.x + 38.0, r.y, r.w - 48.0, r.h),
                12.5,
                false,
                if checked { COLOR_WHITE } else { COLOR_MUTED },
                0,
                1,
                false,
            );
            self.add_hit(hid, r);
        }

        // Smart Select All / Deselect All toggle + Save & Back
        let all_selected = self.optional_mask == OPTIONAL_ALL;
        let toggle_label = if all_selected { "Deselect All" } else { "Select All" };
        let by = 424.0;
        let toggle_r = Rect::new(224.0, by + 4.0, 140.0, 38.0);
        let done_r = Rect::new(378.0, by, 178.0, 46.0);

        c.draw_glass_pill(toggle_r, self.h_amt(HitId::ModsToggleAll), false);
        c.draw_text(toggle_label, toggle_r, 12.8, true, COLOR_WHITE, 1, 1, false);
        self.add_hit(HitId::ModsToggleAll, toggle_r);

        c.draw_cta_button(done_r, "Save & Back", self.h_amt(HitId::ModsDone), true);
        self.add_hit(HitId::ModsDone, done_r);

        // More mods than fit: pages, with the arrows left and right of the buttons.
        if pages > 1 {
            for (hid, x, label, usable) in [
                (HitId::ModsPagePrev, 108.0, "< Back", self.mods_page > 0),
                (HitId::ModsPageNext, 570.0, "Next >", self.mods_page + 1 < pages),
            ] {
                let r = Rect::new(x, by + 4.0, 102.0, 38.0);
                if usable {
                    c.draw_glass_pill(r, self.h_amt(hid), false);
                    self.add_hit(hid, r);
                }
                c.draw_text(label, r, 12.8, true, if usable { COLOR_WHITE } else { COLOR_MUTED }, 1, 1, false);
            }
        }
    }

    fn render_uninstall_tab(&mut self, c: &Canvas, time_s: f32) {
        let cx = LOGICAL_W * 0.5;
        scene::draw_hero_emblem(c, cx, 114.0, self.emblem.as_ref(), time_s, false);

        c.draw_text(
            "Uninstall VITrainer",
            Rect::new(0.0, 184.0, LOGICAL_W, 38.0),
            30.0,
            true,
            COLOR_WHITE,
            1,
            1,
            false,
        );
        c.draw_text(
            "Your runner executable, game saves, and custom mods will not be touched.",
            Rect::new(40.0, 224.0, LOGICAL_W - 80.0, 22.0),
            13.2,
            false,
            COLOR_MUTED,
            1,
            1,
            false,
        );

        self.render_runner_selector(c, 258.0);

        let p1_w = 196.0;
        let p2_w = 248.0;
        let gap = 14.0;
        let sx = (LOGICAL_W - (p1_w + p2_w + gap)) * 0.5;
        let ry = 332.0;

        let p1 = Rect::new(sx, ry, p1_w, 40.0);
        c.draw_glass_pill(p1, self.h_amt(HitId::UninstFull), false);
        c.draw_radio(p1.x + 22.0, p1.y + 20.0, 8.5, !self.uninstall_mods_only);
        c.draw_text(
            "Full uninstall",
            Rect::new(p1.x + 40.0, p1.y, p1.w - 48.0, p1.h),
            12.8,
            !self.uninstall_mods_only,
            COLOR_WHITE,
            0,
            1,
            false,
        );
        self.add_hit(HitId::UninstFull, p1);

        let p2 = Rect::new(sx + p1_w + gap, ry, p2_w, 40.0);
        c.draw_glass_pill(p2, self.h_amt(HitId::UninstModsOnly), false);
        c.draw_radio(p2.x + 22.0, p2.y + 20.0, 8.5, self.uninstall_mods_only);
        c.draw_text(
            "Remove extra mods only",
            Rect::new(p2.x + 40.0, p2.y, p2.w - 48.0, p2.h),
            12.8,
            self.uninstall_mods_only,
            COLOR_WHITE,
            0,
            1,
            false,
        );
        self.add_hit(HitId::UninstModsOnly, p2);

        let cta = Rect::new(cx - 126.0, 394.0, 252.0, 50.0);
        let can_uninst = self.active_runner().is_some();
        let label = if self.uninstall_mods_only {
            "Remove extra mods"
        } else {
            "Uninstall now"
        };
        c.draw_cta_button(cta, label, self.h_amt(HitId::CtaUninstall), can_uninst);
        if can_uninst {
            self.add_hit(HitId::CtaUninstall, cta);
        }
    }

    fn render_update_prompt(&mut self, c: &Canvas, time_s: f32) {
        let cx = LOGICAL_W * 0.5;
        let Some(rel) = self.available_release.clone() else {
            self.screen = Screen::Main;
            return;
        };
        scene::draw_hero_emblem(c, cx, 126.0, self.emblem.as_ref(), time_s, true);

        c.draw_text(
            "Update Available",
            Rect::new(40.0, 200.0, LOGICAL_W - 80.0, 40.0),
            30.0,
            true,
            COLOR_WHITE,
            1,
            1,
            false,
        );
        let subtitle = if self.launch_gate_mode {
            "A newer version of VITrainer is ready on GitHub before launching your game."
        } else {
            "A newer version of VITrainer is available on GitHub than this local installer."
        };
        c.draw_text(
            subtitle,
            Rect::new(48.0, 242.0, LOGICAL_W - 96.0, 24.0),
            13.2,
            false,
            COLOR_MUTED,
            1,
            1,
            false,
        );

        // Version transition glass badge
        let ver_pill = Rect::new(cx - 178.0, 282.0, 356.0, 46.0);
        c.fill_rounded_rect(ver_pill, 23.0, argb(150, 14, 7, 26));
        c.stroke_rounded_rect(ver_pill, 23.0, argb(65, 235, 22, 142), 1.2);
        c.draw_text(
            &format!("Current  v{}", self.local_version),
            Rect::new(ver_pill.x + 14.0, ver_pill.y, 136.0, ver_pill.h),
            13.5,
            false,
            COLOR_MUTED,
            1,
            1,
            false,
        );
        c.draw_text(
            "→",
            Rect::new(cx - 18.0, ver_pill.y, 36.0, ver_pill.h),
            17.0,
            true,
            COLOR_CORAL,
            1,
            1,
            false,
        );
        c.draw_text(
            &format!("New  v{}", rel.version),
            Rect::new(cx + 22.0, ver_pill.y, 140.0, ver_pill.h),
            14.2,
            true,
            COLOR_GREEN,
            1,
            1,
            false,
        );

        let size_mb = rel.zip_size as f64 / (1024.0 * 1024.0);
        c.draw_text(
            &format!("{}  ·  {:.1} MB  ·  SHA-256 verified", rel.title, size_mb),
            Rect::new(40.0, 338.0, LOGICAL_W - 80.0, 22.0),
            12.2,
            false,
            COLOR_DIM,
            1,
            1,
            false,
        );

        // Action row: [Skip Update]  [Update Now]  [Changelog]
        let by = 388.0;
        let skip_r = Rect::new(cx - 248.0, by + 3.0, 128.0, 42.0);
        let upd_r = Rect::new(cx - 106.0, by, 212.0, 48.0);
        let log_r = Rect::new(cx + 120.0, by + 3.0, 128.0, 42.0);

        let skip_label = if self.launch_gate_mode {
            "Skip Update"
        } else {
            "Use Local"
        };
        c.draw_glass_pill(skip_r, self.h_amt(HitId::UpdSkip), false);
        c.draw_text(skip_label, skip_r, 12.8, true, COLOR_WHITE, 1, 1, false);
        self.add_hit(HitId::UpdSkip, skip_r);

        c.draw_cta_button(upd_r, &format!("Update to v{}", rel.version), self.h_amt(HitId::UpdInstallNow), true);
        self.add_hit(HitId::UpdInstallNow, upd_r);

        c.draw_glass_pill(log_r, self.h_amt(HitId::UpdChangelog), false);
        c.draw_text("Changelog", log_r, 12.8, true, COLOR_WHITE, 1, 1, false);
        self.add_hit(HitId::UpdChangelog, log_r);
    }

    fn render_changelog(&mut self, c: &Canvas) {
        let ver = self
            .available_release
            .as_ref()
            .map(|r| r.version.clone())
            .unwrap_or_else(|| self.local_version.clone());
        c.draw_text(
            &format!("What's New in v{ver}"),
            Rect::new(0.0, 58.0, LOGICAL_W, 34.0),
            24.0,
            true,
            COLOR_WHITE,
            1,
            1,
            false,
        );
        c.draw_text(
            "Fetched live from the latest GitHub release  ·  Scroll with mouse wheel or arrows",
            Rect::new(40.0, 92.0, LOGICAL_W - 80.0, 20.0),
            12.2,
            false,
            COLOR_MUTED,
            1,
            1,
            false,
        );

        let card = Rect::new(56.0, 122.0, LOGICAL_W - 112.0, 286.0);
        c.fill_rounded_rect(card, 18.0, argb(160, 13, 6, 24));
        c.stroke_rounded_rect(card, 18.0, argb(44, 255, 220, 248), 1.0);

        let visible_rows = 11usize;
        let max_scroll = self.changelog_lines.len().saturating_sub(visible_rows);
        if self.changelog_scroll > max_scroll {
            self.changelog_scroll = max_scroll;
        }

        let mut ly = card.y + 14.0;
        let text_w = card.w - 56.0;
        for (is_hdr, line) in self
            .changelog_lines
            .iter()
            .skip(self.changelog_scroll)
            .take(visible_rows)
        {
            if !line.is_empty() {
                c.draw_text(
                    line,
                    Rect::new(card.x + 20.0, ly, text_w, 22.0),
                    if *is_hdr { 13.4 } else { 12.2 },
                    *is_hdr,
                    if *is_hdr { COLOR_CORAL } else { COLOR_WHITE },
                    0,
                    1,
                    false,
                );
            }
            ly += 23.5;
        }

        // Scroll buttons on right edge of card when content overflows
        if max_scroll > 0 {
            let up_r = Rect::new(card.x + card.w - 34.0, card.y + 12.0, 24.0, 24.0);
            let dn_r = Rect::new(card.x + card.w - 34.0, card.y + card.h - 36.0, 24.0, 24.0);
            c.draw_glass_pill(up_r, self.h_amt(HitId::LogScrollUp), false);
            c.draw_text("▲", up_r, 9.5, true, COLOR_WHITE, 1, 1, false);
            self.add_hit(HitId::LogScrollUp, up_r);

            c.draw_glass_pill(dn_r, self.h_amt(HitId::LogScrollDown), false);
            c.draw_text("▼", dn_r, 9.5, true, COLOR_WHITE, 1, 1, false);
            self.add_hit(HitId::LogScrollDown, dn_r);

            // Mini scrollbar thumb
            let track_y = up_r.y + 30.0;
            let track_h = (dn_r.y - 6.0 - track_y).max(20.0);
            c.fill_rounded_rect(Rect::new(card.x + card.w - 24.0, track_y, 4.0, track_h), 2.0, argb(40, 255, 255, 255));
            let thumb_h = (track_h * (visible_rows as f32 / self.changelog_lines.len() as f32)).max(24.0);
            let thumb_y = track_y + (track_h - thumb_h) * (self.changelog_scroll as f32 / max_scroll as f32);
            c.fill_rounded_rect(Rect::new(card.x + card.w - 24.0, thumb_y, 4.0, thumb_h), 2.0, COLOR_MAGENTA);
        }

        // Bottom buttons
        let by = 424.0;
        let has_newer = self
            .available_release
            .as_ref()
            .map(|r| updater::is_newer_version(&r.version, &self.local_version))
            .unwrap_or(false);
        if has_newer {
            let back_r = Rect::new(172.0, by + 3.0, 120.0, 40.0);
            let gh_r = Rect::new(304.0, by + 3.0, 146.0, 40.0);
            let upd_r = Rect::new(462.0, by, 152.0, 46.0);

            c.draw_glass_pill(back_r, self.h_amt(HitId::LogBack), false);
            c.draw_text("Back", back_r, 12.6, true, COLOR_WHITE, 1, 1, false);
            self.add_hit(HitId::LogBack, back_r);

            c.draw_glass_pill(gh_r, self.h_amt(HitId::LogOpenGithub), false);
            c.draw_text("View on GitHub", gh_r, 12.2, true, COLOR_WHITE, 1, 1, false);
            self.add_hit(HitId::LogOpenGithub, gh_r);

            c.draw_cta_button(upd_r, "Update Now", self.h_amt(HitId::UpdInstallNow), true);
            self.add_hit(HitId::UpdInstallNow, upd_r);
        } else {
            let back_r = Rect::new(244.0, by + 3.0, 128.0, 40.0);
            let gh_r = Rect::new(386.0, by + 3.0, 150.0, 40.0);

            c.draw_glass_pill(back_r, self.h_amt(HitId::LogBack), false);
            c.draw_text("Back", back_r, 12.6, true, COLOR_WHITE, 1, 1, false);
            self.add_hit(HitId::LogBack, back_r);

            c.draw_glass_pill(gh_r, self.h_amt(HitId::LogOpenGithub), false);
            c.draw_text("View on GitHub", gh_r, 12.2, true, COLOR_WHITE, 1, 1, false);
            self.add_hit(HitId::LogOpenGithub, gh_r);
        }
    }

    fn render_logs_viewer(&mut self, c: &Canvas) {
        let Some(log) = self.active_log.clone() else {
            self.screen = self.log_return;
            return;
        };
        c.draw_text(
            &log.title,
            Rect::new(40.0, 58.0, LOGICAL_W - 80.0, 34.0),
            24.0,
            true,
            COLOR_WHITE,
            1,
            1,
            true,
        );
        c.draw_text(
            &log.subtitle,
            Rect::new(40.0, 92.0, LOGICAL_W - 80.0, 20.0),
            12.2,
            false,
            COLOR_MUTED,
            1,
            1,
            true,
        );

        let card = Rect::new(56.0, 122.0, LOGICAL_W - 112.0, 286.0);
        c.fill_rounded_rect(card, 18.0, argb(160, 13, 6, 24));
        c.stroke_rounded_rect(card, 18.0, argb(44, 255, 220, 248), 1.0);

        let visible_rows = 11usize;
        let max_scroll = log.entries.len().saturating_sub(visible_rows);
        if self.log_scroll > max_scroll {
            self.log_scroll = max_scroll;
        }

        let mut ly = card.y + 14.0;
        let text_w = card.w - 56.0;
        for entry in log.entries.iter().skip(self.log_scroll).take(visible_rows) {
            if !entry.text.is_empty() {
                let (size, bold, col) = match entry.tone {
                    LogTone::Header => (13.4, true, COLOR_CORAL),
                    LogTone::Ok => (12.0, false, COLOR_GREEN),
                    LogTone::Warn => (12.0, false, COLOR_AMBER),
                    LogTone::Error => (12.0, true, COLOR_RED),
                    LogTone::Normal => (12.0, false, COLOR_WHITE),
                    LogTone::Dim => (11.6, false, COLOR_MUTED),
                };
                c.draw_text(
                    &entry.text,
                    Rect::new(card.x + 20.0, ly, text_w, 22.0),
                    size,
                    bold,
                    col,
                    0,
                    1,
                    true,
                );
            }
            ly += 23.5;
        }

        if max_scroll > 0 {
            let up_r = Rect::new(card.x + card.w - 34.0, card.y + 12.0, 24.0, 24.0);
            let dn_r = Rect::new(card.x + card.w - 34.0, card.y + card.h - 36.0, 24.0, 24.0);
            c.draw_glass_pill(up_r, self.h_amt(HitId::LogViewScrollUp), false);
            c.draw_text("▲", up_r, 9.5, true, COLOR_WHITE, 1, 1, false);
            self.add_hit(HitId::LogViewScrollUp, up_r);

            c.draw_glass_pill(dn_r, self.h_amt(HitId::LogViewScrollDown), false);
            c.draw_text("▼", dn_r, 9.5, true, COLOR_WHITE, 1, 1, false);
            self.add_hit(HitId::LogViewScrollDown, dn_r);

            let track_y = up_r.y + 30.0;
            let track_h = (dn_r.y - 6.0 - track_y).max(20.0);
            c.fill_rounded_rect(Rect::new(card.x + card.w - 24.0, track_y, 4.0, track_h), 2.0, argb(40, 255, 255, 255));
            let thumb_h = (track_h * (visible_rows as f32 / log.entries.len() as f32)).max(24.0);
            let thumb_y = track_y + (track_h - thumb_h) * (self.log_scroll as f32 / max_scroll as f32);
            c.fill_rounded_rect(Rect::new(card.x + card.w - 24.0, thumb_y, 4.0, thumb_h), 2.0, COLOR_MAGENTA);
        }

        // Bottom buttons (matches Changelog layout cleanly)
        let by = 424.0;
        let back_r = Rect::new(248.0, by + 3.0, 128.0, 40.0);
        let copy_r = Rect::new(390.0, by + 3.0, 144.0, 40.0);

        c.draw_glass_pill(back_r, self.h_amt(HitId::LogViewBack), false);
        c.draw_text("Back", back_r, 12.6, true, COLOR_WHITE, 1, 1, false);
        self.add_hit(HitId::LogViewBack, back_r);

        let copied = self
            .log_copied_until
            .map(|t| Instant::now() < t)
            .unwrap_or(false);
        c.draw_glass_pill(copy_r, self.h_amt(HitId::LogViewCopy), copied);
        c.draw_text(
            if copied { "Copied!" } else { "Copy Log" },
            copy_r,
            12.4,
            true,
            COLOR_WHITE,
            1,
            1,
            false,
        );
        self.add_hit(HitId::LogViewCopy, copy_r);
    }

    fn render_working(&mut self, c: &Canvas, time_s: f32) {
        let cx = LOGICAL_W * 0.5;
        scene::draw_hero_emblem(c, cx, 152.0, self.emblem.as_ref(), time_s, true);

        let (target_pct, stage) = if let Ok(g) = self.progress_shared.lock() {
            (g.pct, g.stage.clone())
        } else {
            (self.displayed_pct, "Working...".to_string())
        };
        self.displayed_pct += (target_pct - self.displayed_pct) * 0.18;
        if (target_pct - self.displayed_pct).abs() < 0.002 {
            self.displayed_pct = target_pct;
        }

        c.draw_text(
            &self.working_title,
            Rect::new(0.0, 236.0, LOGICAL_W, 38.0),
            28.0,
            true,
            COLOR_WHITE,
            1,
            1,
            false,
        );
        c.draw_text(
            &stage,
            Rect::new(60.0, 278.0, LOGICAL_W - 120.0, 24.0),
            13.5,
            false,
            COLOR_MUTED,
            1,
            1,
            false,
        );

        let bar = Rect::new(cx - 210.0, 324.0, 420.0, 12.0);
        c.fill_rounded_rect(bar, 6.0, argb(135, 16, 8, 28));
        c.stroke_rounded_rect(bar, 6.0, argb(40, 255, 225, 250), 1.0);
        let fill_w = (bar.w * self.displayed_pct.clamp(0.03, 1.0)).max(12.0);
        let fill_r = Rect::new(bar.x, bar.y, fill_w, bar.h);
        c.draw_glow_pill(fill_r, 6.0, 0.55);
        c.fill_rounded_grad_h(fill_r, 6.0, &[COLOR_VIOLET, COLOR_MAGENTA, COLOR_CORAL], &[0.0, 0.5, 1.0]);

        c.draw_text(
            &format!("{}%", (self.displayed_pct * 100.0).round() as i32),
            Rect::new(0.0, 348.0, LOGICAL_W, 22.0),
            13.0,
            true,
            COLOR_WHITE,
            1,
            1,
            false,
        );
    }

    fn render_result(&mut self, c: &Canvas, time_s: f32) {
        let cx = LOGICAL_W * 0.5;
        let Some(outcome) = self.outcome.clone() else { return };
        let ok = outcome.exit_code == 0;
        scene::draw_status_emblem(c, cx, 134.0, ok, time_s);

        c.draw_text(
            &outcome.title,
            Rect::new(40.0, 204.0, LOGICAL_W - 80.0, 38.0),
            29.0,
            true,
            COLOR_WHITE,
            1,
            1,
            false,
        );
        c.draw_text(
            &outcome.subtitle,
            Rect::new(50.0, 244.0, LOGICAL_W - 100.0, 24.0),
            13.5,
            false,
            if ok { COLOR_MUTED } else { COLOR_RED },
            1,
            1,
            false,
        );

        let card = Rect::new(124.0, 280.0, 532.0, 92.0);
        c.fill_rounded_rect(card, 18.0, argb(140, 14, 7, 26));
        c.stroke_rounded_rect(card, 18.0, argb(36, 255, 220, 248), 1.0);
        let mut ly = card.y + 12.0;
        for line in outcome.details.iter().take(3) {
            c.draw_text(
                line,
                Rect::new(card.x + 18.0, ly, card.w - 36.0, 22.0),
                12.4,
                false,
                COLOR_WHITE,
                1,
                1,
                true,
            );
            ly += 24.0;
        }

        let by = 396.0;
        if ok {
            if outcome.launch_target.is_some() && !self.last_op_was_uninstall {
                // Clean 4-button centered row: [Back]  [Show Log]  [Launch Game]  [Done]
                let back_w = 94.0;
                let log_w = 112.0;
                let launch_w = 166.0;
                let done_w = 94.0;
                let gap = 10.0;
                let total = back_w + log_w + launch_w + done_w + gap * 3.0;
                let x0 = (LOGICAL_W - total) * 0.5;

                let back_r = Rect::new(x0, by + 3.0, back_w, 42.0);
                let log_r = Rect::new(back_r.x + back_w + gap, by + 3.0, log_w, 42.0);
                let launch_r = Rect::new(log_r.x + log_w + gap, by, launch_w, 48.0);
                let done_r = Rect::new(launch_r.x + launch_w + gap, by + 3.0, done_w, 42.0);

                c.draw_glass_pill(back_r, self.h_amt(HitId::ResBack), false);
                c.draw_text("Back", back_r, 12.6, true, COLOR_WHITE, 1, 1, false);
                self.add_hit(HitId::ResBack, back_r);

                c.draw_glass_pill(log_r, self.h_amt(HitId::ResShowLog), false);
                c.draw_text("Show Log", log_r, 12.6, true, COLOR_WHITE, 1, 1, false);
                self.add_hit(HitId::ResShowLog, log_r);

                c.draw_cta_button(launch_r, "Launch Game", self.h_amt(HitId::ResLaunch), true);
                self.add_hit(HitId::ResLaunch, launch_r);

                c.draw_glass_pill(done_r, self.h_amt(HitId::ResPrimary), false);
                c.draw_text("Done", done_r, 12.6, true, COLOR_WHITE, 1, 1, false);
                self.add_hit(HitId::ResPrimary, done_r);
            } else {
                // Clean 3-button centered row: [Back]  [Show Log]  [Done]
                let back_w = 108.0;
                let log_w = 118.0;
                let done_w = 152.0;
                let gap = 12.0;
                let total = back_w + log_w + done_w + gap * 2.0;
                let x0 = (LOGICAL_W - total) * 0.5;

                let back_r = Rect::new(x0, by + 3.0, back_w, 42.0);
                let log_r = Rect::new(back_r.x + back_w + gap, by + 3.0, log_w, 42.0);
                let done_r = Rect::new(log_r.x + log_w + gap, by, done_w, 48.0);

                c.draw_glass_pill(back_r, self.h_amt(HitId::ResBack), false);
                c.draw_text("Back", back_r, 12.6, true, COLOR_WHITE, 1, 1, false);
                self.add_hit(HitId::ResBack, back_r);

                c.draw_glass_pill(log_r, self.h_amt(HitId::ResShowLog), false);
                c.draw_text("Show Log", log_r, 12.6, true, COLOR_WHITE, 1, 1, false);
                self.add_hit(HitId::ResShowLog, log_r);

                c.draw_cta_button(done_r, "Done", self.h_amt(HitId::ResPrimary), true);
                self.add_hit(HitId::ResPrimary, done_r);
            }
        } else {
            let back_w = 108.0;
            let log_w = 118.0;
            let retry_w = 156.0;
            let gap = 12.0;
            let total = back_w + log_w + retry_w + gap * 2.0;
            let x0 = (LOGICAL_W - total) * 0.5;

            let back_r = Rect::new(x0, by + 3.0, back_w, 42.0);
            let log_r = Rect::new(back_r.x + back_w + gap, by + 3.0, log_w, 42.0);
            let retry_r = Rect::new(log_r.x + log_w + gap, by, retry_w, 48.0);

            c.draw_glass_pill(back_r, self.h_amt(HitId::ResBack), false);
            c.draw_text("Back", back_r, 12.6, true, COLOR_WHITE, 1, 1, false);
            self.add_hit(HitId::ResBack, back_r);

            c.draw_glass_pill(log_r, self.h_amt(HitId::ResShowLog), false);
            c.draw_text("Show Log", log_r, 12.6, true, COLOR_WHITE, 1, 1, false);
            self.add_hit(HitId::ResShowLog, log_r);

            let cta_txt = if outcome.exit_code == 10 { "Repair now" } else { "Retry" };
            c.draw_cta_button(retry_r, cta_txt, self.h_amt(HitId::ResPrimary), true);
            self.add_hit(HitId::ResPrimary, retry_r);
        }
    }

    fn hit_test(&self, lx: f32, ly: f32) -> HitId {
        for hb in self.hitboxes.iter().rev() {
            if hb.rect.contains(lx, ly) {
                return hb.id;
            }
        }
        HitId::None
    }

    fn on_click(&mut self, id: HitId) {
        if self.fade_out_progress.is_some() && id != HitId::BtnClose {
            return;
        }
        match id {
            HitId::None => {}
            HitId::BtnClose => unsafe {
                DestroyWindow(self.hwnd);
            },
            HitId::BtnMin => unsafe {
                ShowWindow(self.hwnd, SW_MINIMIZE);
            },
            HitId::TabInstall => {
                self.tab = Tab::Install;
                self.inline_notice = None;
            }
            HitId::TabMods => {
                self.tab = Tab::Mods;
                self.inline_notice = None;
            }
            HitId::TabUninstall => {
                self.tab = Tab::Uninstall;
                self.inline_notice = None;
            }
            HitId::RunnerChip(idx) => {
                if idx < self.runners.len() {
                    self.custom_target = None;
                    self.selected_idx = idx;
                    self.inline_notice = None;
                    self.sync_settings_from_active();
                }
            }
            HitId::RunnerRemove(idx) => {
                if idx < self.runners.len() {
                    let removed = self.runners.remove(idx);
                    engine::hide_runner_dir(&removed.dir);
                    if self.runners.is_empty() {
                        self.selected_idx = 0;
                        self.chip_page = 0;
                    } else {
                        if self.selected_idx > idx {
                            self.selected_idx -= 1;
                        } else if self.selected_idx >= self.runners.len() {
                            self.selected_idx = self.runners.len() - 1;
                        }
                        let max_page = self.runners.len().saturating_sub(1) / MAX_VISIBLE_CHIPS;
                        if self.chip_page > max_page {
                            self.chip_page = max_page;
                        }
                    }
                    self.hovered = HitId::None;
                    self.inline_notice = None;
                    self.sync_settings_from_active();
                }
            }
            HitId::RunnerCustomChip => {}
            HitId::RunnerRemoveCustom => {
                self.custom_target = None;
                self.hovered = HitId::None;
                self.inline_notice = None;
                self.sync_settings_from_active();
            }
            HitId::RunnerPagePrev => {
                if self.chip_page > 0 {
                    self.chip_page -= 1;
                }
            }
            HitId::RunnerPageNext => {
                let pages = self.runners.len().div_ceil(MAX_VISIBLE_CHIPS);
                if self.chip_page + 1 < pages {
                    self.chip_page += 1;
                }
            }
            HitId::RunnerBrowse => {
                let mut dlg = rfd::FileDialog::new()
                    .set_title("Select your GTA VI runner folder (LMB, VODKA, TEQUILA, SUSPECT, etc.)");
                if let Some(r) = self.active_runner() {
                    dlg = dlg.set_directory(&r.dir);
                }
                if let Some(folder) = dlg.pick_folder() {
                    self.select_folder(folder);
                }
            }
            HitId::RunnerRefresh => {
                self.refresh_runners_now();
                self.start_scan();
            }
            HitId::OptModsToggle => {
                self.optional_mask = if self.optional_mask == 0 { OPTIONAL_ALL } else { 0 };
            }
            HitId::OptModsCustomize => {
                self.tab = Tab::Mods;
            }
            HitId::OptAutoUpdate => {
                self.auto_update = !self.auto_update;
            }
            HitId::OptShortcuts => {
                self.create_shortcuts = !self.create_shortcuts;
            }
            HitId::MainVerify => {
                self.start_verify();
            }
            HitId::MainOpenLogs => {
                self.open_vise_log();
            }
            HitId::MainChangelog => {
                self.open_changelog(Screen::Main);
            }
            HitId::CtaInstall => {
                let rel = self.pending_remote_release.clone();
                self.start_install(rel);
            }
            HitId::ModRow(i) => {
                self.optional_mask ^= 1u32 << i;
            }
            HitId::ModsToggleAll => {
                self.optional_mask = if self.optional_mask == OPTIONAL_ALL {
                    0
                } else {
                    OPTIONAL_ALL
                };
            }
            HitId::ModsDone => {
                self.mods_page = 0;
                self.tab = Tab::Install;
            }
            HitId::ModsPagePrev => {
                self.mods_page = self.mods_page.saturating_sub(1);
            }
            HitId::ModsPageNext => {
                self.mods_page = (self.mods_page + 1).min(OPTIONAL_MODS.len().div_ceil(MODS_PER_PAGE) - 1);
            }
            HitId::UninstFull => {
                self.uninstall_mods_only = false;
            }
            HitId::UninstModsOnly => {
                self.uninstall_mods_only = true;
            }
            HitId::CtaUninstall => {
                self.start_uninstall();
            }
            HitId::UpdInstallNow => {
                let rel = self.available_release.clone();
                if self.active_runner().is_some() {
                    self.start_install(rel);
                } else {
                    self.pending_remote_release = rel;
                    self.screen = Screen::Main;
                    self.inline_notice = Some(
                        "Select your runner folder below, then click Install to download the update."
                            .to_string(),
                    );
                }
            }
            HitId::UpdChangelog => {
                self.open_changelog(Screen::UpdatePrompt);
            }
            HitId::UpdSkip => {
                if self.launch_gate_mode {
                    if let Some(ref rel) = self.available_release {
                        updater::write_skipped_version(&rel.version);
                    }
                    if let Some(r) = self.active_runner().cloned() {
                        self.begin_fade_out(CloseAction::LaunchRunner(r.dir));
                    } else {
                        self.begin_fade_out(CloseAction::CloseOnly);
                    }
                } else {
                    self.pending_remote_release = None;
                    self.screen = Screen::Main;
                }
            }
            HitId::LogScrollUp => {
                self.changelog_scroll = self.changelog_scroll.saturating_sub(3);
            }
            HitId::LogScrollDown => {
                self.changelog_scroll = self.changelog_scroll.saturating_add(3);
            }
            HitId::LogBack => {
                self.screen = self.changelog_return;
            }
            HitId::LogOpenGithub => {
                let url = self
                    .available_release
                    .as_ref()
                    .map(|r| r.html_url.as_str())
                    .unwrap_or(updater::GITHUB_PAGE_URL);
                open_url(url);
            }
            HitId::LogViewScrollUp => {
                self.log_scroll = self.log_scroll.saturating_sub(3);
            }
            HitId::LogViewScrollDown => {
                self.log_scroll = self.log_scroll.saturating_add(3);
            }
            HitId::LogViewBack => {
                self.screen = self.log_return;
            }
            HitId::LogViewCopy => {
                if let Some(ref log) = self.active_log {
                    let payload = if !log.raw_text.is_empty() {
                        log.raw_text.clone()
                    } else {
                        log.entries
                            .iter()
                            .map(|e| e.text.as_str())
                            .collect::<Vec<_>>()
                            .join("\r\n")
                    };
                    if engine::copy_text_to_clipboard(&payload) {
                        self.log_copied_until = Some(Instant::now() + Duration::from_secs(2));
                    }
                }
            }
            HitId::ResShowLog => {
                self.open_operation_log();
            }
            HitId::ResOpenFolder => {
                if let Some(ref out) = self.outcome {
                    open_in_explorer(&out.target_dir);
                }
            }
            HitId::ResLaunch => {
                if let Some(ref out) = self.outcome {
                    let dir = out.target_dir.clone();
                    self.begin_fade_out(CloseAction::LaunchRunner(dir));
                }
            }
            HitId::ResPrimary => {
                let ok = self.outcome.as_ref().map(|o| o.exit_code == 0).unwrap_or(true);
                if ok {
                    self.begin_fade_out(CloseAction::CloseOnly);
                } else if self.last_op_was_uninstall {
                    self.start_uninstall();
                } else {
                    let rel = self.pending_remote_release.clone();
                    self.start_install(rel);
                }
            }
            HitId::ResBack => {
                self.screen = Screen::Main;
                self.outcome = None;
                self.refresh_runners_now();
            }
        }
    }
}

fn open_in_explorer(path: &Path) {
    let verb: Vec<u16> = "open\0".encode_utf16().collect();
    let target: Vec<u16> = format!("{}\0", path.display()).encode_utf16().collect();
    unsafe {
        ShellExecuteW(null_mut(), verb.as_ptr(), target.as_ptr(), null_mut(), null_mut(), SW_SHOW);
    }
}

fn open_url(url: &str) {
    let verb: Vec<u16> = "open\0".encode_utf16().collect();
    let target: Vec<u16> = format!("{url}\0").encode_utf16().collect();
    unsafe {
        ShellExecuteW(null_mut(), verb.as_ptr(), target.as_ptr(), null_mut(), null_mut(), SW_SHOW);
    }
}

/// Offscreen preview renderer for visual QA (`--screenshot <dir> <bundle>`)
pub fn render_preview_screenshots(out_dir: &Path, bundle_dir: PathBuf) -> std::io::Result<()> {
    let _gdip = GdipGuard::init();
    std::fs::create_dir_all(out_dir)?;
    let screen_dc = unsafe { GetDC(null_mut()) };

    let mut app = AppState::new(bundle_dir.clone(), None);
    app.scale = 1.25;
    app.scanning = false;
    app.runners = engine::find_candidate_runners(&bundle_dir);
    if app.runners.is_empty() {
        app.runners.push(RunnerCandidate {
            dir: PathBuf::from(r"G:\Games\Grand Theft Auto VI\Translation Layers\LMB\bin"),
            exe_name: "larp-znver5.exe".to_string(),
            is_running: false,
            vitrainer_installed: true,
            installed_version: Some(APP_VERSION.to_string()),
            source: "Drive scan".to_string(),
        });
    }
    app.sync_settings_from_active();

    // 1. Install screen (new chip selector + checked-by-default auto-update + hover × preview)
    app.tab = Tab::Install;
    app.screen = Screen::Main;
    if app.runners.len() > 1 {
        app.hovered = HitId::RunnerChip(1);
        app.hover_anim = 1.0;
    }
    app.render(screen_dc);
    app.backbuffer.as_ref().unwrap().save_png(&out_dir.join("preview_install.png"))?;
    app.hovered = HitId::None;
    app.hover_anim = 0.0;

    // 2. Optional Mods screen (showing smart Deselect All!)
    app.tab = Tab::Mods;
    app.render(screen_dc);
    app.backbuffer.as_ref().unwrap().save_png(&out_dir.join("preview_mods.png"))?;

    // 3. Update Available prompt screen
    let sample_rel = ReleaseInfo {
        version: "1.0.6".to_string(),
        tag_name: "v1.0.6".to_string(),
        title: "VITrainer v1.0.6".to_string(),
        changelog: "## Highlights\n- Fixed Mute Combat & Wanted Music across all free-roam combat stems\n- Redesigned VITrainer-Setup.exe with native Vice City UI\n- Fast silent launch-time GitHub update checker with Changelog & Skip Update\n- Added More Features > GitHub status link in-game\n\n## Improvements\n- Auto-detects LMB, VODKA, Whiskey and custom translation layers\n- Standalone web-installer mode downloads directly from GitHub".to_string(),
        html_url: updater::GITHUB_PAGE_URL.to_string(),
        zip_name: "VITrainer-v1.0.6-Windows-x64.zip".to_string(),
        zip_url: String::new(),
        zip_size: 86 * 1024 * 1024,
        sha_url: String::new(),
    };
    app.launch_gate_mode = true;
    app.changelog_lines = updater::format_changelog_lines(&sample_rel.changelog);
    app.available_release = Some(sample_rel);
    app.screen = Screen::UpdatePrompt;
    app.render(screen_dc);
    app.backbuffer.as_ref().unwrap().save_png(&out_dir.join("preview_update.png"))?;

    // 4. Changelog viewer screen
    app.screen = Screen::Changelog;
    app.render(screen_dc);
    app.backbuffer.as_ref().unwrap().save_png(&out_dir.join("preview_changelog.png"))?;

    // 5. In-app Organized vise.log viewer screen
    let log_dir = app
        .runners
        .iter()
        .find(|r| r.dir.join("vise.log").is_file())
        .map(|r| r.dir.clone())
        .unwrap_or_else(|| app.runners[0].dir.clone());
    app.active_log = Some(engine::load_organized_vise_log(&log_dir));
    app.log_scroll = 0;
    app.screen = Screen::Logs;
    app.render(screen_dc);
    app.backbuffer.as_ref().unwrap().save_png(&out_dir.join("preview_logs.png"))?;

    // 6. Install / Update Complete Result screen (with Back + Show Log + Launch Game + Done)
    app.last_op_was_uninstall = false;
    app.outcome = Some(OperationOutcome {
        exit_code: 0,
        title: "VITrainer is ready".to_string(),
        subtitle: format!("VITrainer v{APP_VERSION} installed cleanly into your runner."),
        details: vec![
            format!("Folder: {}", log_dir.display()),
            "Plugins installed: 10  ·  Optional mods: 16/16".to_string(),
            "Shortcuts created: \"VITrainer - VODKA\" on Desktop & Start Menu.".to_string(),
        ],
        target_dir: log_dir.clone(),
        launch_target: Some(log_dir.join("vodka-launcher.exe")),
        warnings: vec![],
    });
    app.screen = Screen::Result;
    app.render(screen_dc);
    app.backbuffer.as_ref().unwrap().save_png(&out_dir.join("preview_result.png"))?;

    unsafe { ReleaseDC(null_mut(), screen_dc); }
    Ok(())
}

pub fn run_gui(bundle_dir: PathBuf, preselected: Option<PathBuf>) -> i32 {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let _gdip = GdipGuard::init();
    let state = Box::new(AppState::new(bundle_dir, preselected));
    run_window(state, true)
}

pub fn run_launch_update_prompt(cfg: LaunchPromptConfig) -> i32 {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let _gdip = GdipGuard::init();
    let state = Box::new(AppState::new_launch_prompt(cfg));
    run_window(state, false)
}

fn run_window(mut state: Box<AppState>, run_startup_scans: bool) -> i32 {
    let hinstance = unsafe { GetModuleHandleW(null_mut()) };
    let class_name: Vec<u16> = "VITrainerSetupWnd\0".encode_utf16().collect();
    let title: Vec<u16> = "VITrainer Setup\0".encode_utf16().collect();

    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: 0,
        lpfnWndProc: Some(wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinstance,
        hIcon: unsafe { LoadIconW(hinstance, 1 as *const u16) },
        hCursor: unsafe { LoadCursorW(null_mut(), IDC_ARROW) },
        hbrBackground: null_mut(),
        lpszMenuName: null_mut(),
        lpszClassName: class_name.as_ptr(),
        hIconSm: unsafe { LoadIconW(hinstance, 1 as *const u16) },
    };
    unsafe {
        RegisterClassExW(&wc);
    }

    let ptr = &mut *state as *mut AppState;
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_LAYERED,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_POPUP | WS_CLIPCHILDREN,
            0,
            0,
            LOGICAL_W as i32,
            LOGICAL_H as i32,
            null_mut(),
            null_mut(),
            hinstance,
            null_mut(),
        )
    };
    if hwnd.is_null() {
        return 1;
    }

    unsafe {
        state.hwnd = hwnd;
        let dpi = GetDpiForWindow(hwnd);
        state.scale = if dpi > 0 { dpi as f32 / 96.0 } else { 1.0 };
        let w = (LOGICAL_W * state.scale).round() as i32;
        let h = (LOGICAL_H * state.scale).round() as i32;
        let sx = (GetSystemMetrics(SM_CXSCREEN) - w) / 2;
        let sy = (GetSystemMetrics(SM_CYSCREEN) - h) / 2;
        MoveWindow(hwnd, sx, sy, w, h, 0);

        let pref = DWMWCP_ROUND;
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &pref as *const u32 as *const c_void,
            std::mem::size_of::<u32>() as u32,
        );

        // Start completely transparent before showing so there is zero pop-in flash
        state.window_alpha = 0;
        state.painted_once = false;
        state.fade_in_progress = 0.0;
        state.last_fade_tick = None;
        SetLayeredWindowAttributes(hwnd, 0, 0, LWA_ALPHA);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, ptr as isize);
        DragAcceptFiles(hwnd, 1);
        ShowWindow(hwnd, SW_SHOW);
        SetTimer(hwnd, TIMER_ANIM, 16, None);
    }

    if run_startup_scans {
        state.start_scan();
        state.start_update_check();
    }
    unsafe {
        InvalidateRect(hwnd, null_mut(), 0);
    }

    let mut msg: MSG = unsafe { std::mem::zeroed() };
    while unsafe { GetMessageW(&mut msg, null_mut(), 0, 0) } > 0 {
        unsafe {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    0
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let app = &mut *ptr;

    match msg {
        WM_ERASEBKGND => 1,
        WM_TIMER => {
            if wparam == TIMER_ANIM {
                if app.tick_window_fade() {
                    return 0;
                }
                if app.hovered != HitId::None {
                    app.hover_anim = (app.hover_anim + 0.22).min(1.0);
                } else {
                    app.hover_anim = (app.hover_anim - 0.18).max(0.0);
                }
                InvalidateRect(hwnd, null_mut(), 0);
            }
            0
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            app.render(hdc);
            if let Some(ref bb) = app.backbuffer {
                bb.present(hdc);
            }
            EndPaint(hwnd, &ps);
            if !app.painted_once {
                app.painted_once = true;
                app.last_fade_tick = Some(Instant::now());
            }
            0
        }
        WM_MOUSEMOVE => {
            let px = (lparam & 0xFFFF) as i16 as f32;
            let py = ((lparam >> 16) & 0xFFFF) as i16 as f32;
            let hit = app.hit_test(px / app.scale, py / app.scale);
            if hit != app.hovered {
                app.hovered = hit;
                app.hover_anim = 0.0;
                InvalidateRect(hwnd, null_mut(), 0);
            }
            SetCursor(LoadCursorW(
                null_mut(),
                if hit != HitId::None { IDC_HAND } else { IDC_ARROW },
            ));
            if !app.tracking_mouse {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut tme);
                app.tracking_mouse = true;
            }
            0
        }
        WM_MOUSELEAVE => {
            app.tracking_mouse = false;
            app.hovered = HitId::None;
            InvalidateRect(hwnd, null_mut(), 0);
            0
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam >> 16) & 0xFFFF) as i16;
            if app.screen == Screen::Changelog {
                if delta > 0 {
                    app.changelog_scroll = app.changelog_scroll.saturating_sub(2);
                } else if delta < 0 {
                    app.changelog_scroll = app.changelog_scroll.saturating_add(2);
                }
                InvalidateRect(hwnd, null_mut(), 0);
            } else if app.screen == Screen::Logs {
                if delta > 0 {
                    app.log_scroll = app.log_scroll.saturating_sub(2);
                } else if delta < 0 {
                    app.log_scroll = app.log_scroll.saturating_add(2);
                }
                InvalidateRect(hwnd, null_mut(), 0);
            }
            0
        }
        WM_LBUTTONDOWN => {
            let px = (lparam & 0xFFFF) as i16 as f32;
            let py = ((lparam >> 16) & 0xFFFF) as i16 as f32;
            let hit = app.hit_test(px / app.scale, py / app.scale);
            if hit == HitId::None {
                ReleaseCapture();
                SendMessageW(hwnd, WM_NCLBUTTONDOWN, HTCAPTION as WPARAM, 0);
            }
            0
        }
        WM_LBUTTONUP => {
            let px = (lparam & 0xFFFF) as i16 as f32;
            let py = ((lparam >> 16) & 0xFFFF) as i16 as f32;
            let hit = app.hit_test(px / app.scale, py / app.scale);
            if hit != HitId::None {
                app.on_click(hit);
                InvalidateRect(hwnd, null_mut(), 0);
            }
            0
        }
        WM_KEYDOWN => {
            if wparam == 0x26 {
                // Up arrow
                if app.screen == Screen::Changelog {
                    app.changelog_scroll = app.changelog_scroll.saturating_sub(2);
                    InvalidateRect(hwnd, null_mut(), 0);
                } else if app.screen == Screen::Logs {
                    app.log_scroll = app.log_scroll.saturating_sub(2);
                    InvalidateRect(hwnd, null_mut(), 0);
                }
            } else if wparam == 0x28 {
                // Down arrow
                if app.screen == Screen::Changelog {
                    app.changelog_scroll = app.changelog_scroll.saturating_add(2);
                    InvalidateRect(hwnd, null_mut(), 0);
                } else if app.screen == Screen::Logs {
                    app.log_scroll = app.log_scroll.saturating_add(2);
                    InvalidateRect(hwnd, null_mut(), 0);
                }
            } else if wparam == 0x1B && app.screen != Screen::Working {
                if app.screen == Screen::Changelog {
                    app.screen = app.changelog_return;
                } else if app.screen == Screen::Logs {
                    app.screen = app.log_return;
                } else if app.screen == Screen::Result {
                    app.screen = Screen::Main;
                    app.outcome = None;
                } else if app.screen == Screen::Main && app.tab == Tab::Mods {
                    app.tab = Tab::Install;
                } else if app.screen == Screen::UpdatePrompt && !app.launch_gate_mode {
                    app.screen = Screen::Main;
                } else {
                    app.begin_fade_out(CloseAction::CloseOnly);
                }
            }
            0
        }
        WM_DROPFILES => {
            let hdrop = wparam as HDROP;
            let mut buf = [0u16; 1024];
            let len = DragQueryFileW(hdrop, 0, buf.as_mut_ptr(), buf.len() as u32);
            if len > 0 {
                let s = String::from_utf16_lossy(&buf[..len as usize]);
                app.select_folder(PathBuf::from(s));
                InvalidateRect(hwnd, null_mut(), 0);
            }
            DragFinish(hdrop);
            0
        }
        WM_SCAN_DONE => {
            app.scanning = false;
            if let Ok(mut g) = app.scan_shared.lock() {
                if let Some(found) = g.runners.take() {
                    let prev_key = app
                        .runners
                        .get(app.selected_idx)
                        .map(|r| r.dir.to_string_lossy().to_lowercase());
                    app.runners = found;
                    if let Some(pk) = prev_key {
                        if let Some(pos) = app
                            .runners
                            .iter()
                            .position(|r| r.dir.to_string_lossy().to_lowercase() == pk)
                        {
                            app.selected_idx = pos;
                            app.chip_page = pos / MAX_VISIBLE_CHIPS;
                        } else {
                            app.selected_idx = 0;
                            app.chip_page = 0;
                        }
                    } else {
                        app.selected_idx = 0;
                        app.chip_page = 0;
                    }
                }
            }
            if let Some(ref mut ct) = app.custom_target {
                ct.is_running = !engine::running_runners_in_dir(&ct.dir).is_empty();
            }
            app.sync_settings_from_active();
            InvalidateRect(hwnd, null_mut(), 0);
            0
        }
        WM_UPDATE_CHECK_DONE => {
            if let Ok(mut g) = app.update_shared.lock() {
                if let Some(rel) = g.release.take() {
                    let newer = updater::is_newer_version(&rel.version, &app.local_version);
                    app.changelog_lines = updater::format_changelog_lines(&rel.changelog);
                    app.available_release = Some(rel);
                    // Prompt automatically if user is opening an older local installer!
                    if newer && app.bundle_ready && app.screen == Screen::Main {
                        app.screen = Screen::UpdatePrompt;
                    }
                }
            }
            InvalidateRect(hwnd, null_mut(), 0);
            0
        }
        WM_WORKER_DONE => {
            let (out, steps, elapsed) = if let Ok(mut g) = app.progress_shared.lock() {
                (g.outcome.take(), g.steps.clone(), g.started.elapsed().as_secs_f32())
            } else {
                (None, Vec::new(), 0.0)
            };
            // In launch-gate mode: if update succeeded cleanly, fade out smoothly and launch!
            if app.launch_after_finish {
                if let Some(ref o) = out {
                    if o.exit_code == 0 {
                        app.begin_fade_out(CloseAction::LaunchRunner(o.target_dir.clone()));
                        return 0;
                    }
                }
            }
            if let Some(ref o) = out {
                let op_name = app.working_title.trim_end_matches("...").trim();
                app.last_op_log = Some(engine::build_operation_log(op_name, o, &steps, elapsed));
            }
            app.outcome = out;
            app.screen = Screen::Result;
            app.start_scan();
            InvalidateRect(hwnd, null_mut(), 0);
            0
        }
        WM_DESTROY => {
            KillTimer(hwnd, TIMER_ANIM);
            PostQuitMessage(0);
            0
        }
        _ => {
            let _ = (
                POINT { x: 0, y: 0 },
                RECT { left: 0, top: 0, right: 0, bottom: 0 },
                GetClientRect,
            );
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
    }
}
