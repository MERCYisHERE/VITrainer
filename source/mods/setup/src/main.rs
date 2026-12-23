#![windows_subsystem = "windows"]

mod engine;
mod gfx;
mod scene;
mod ui;
mod updater;

use std::path::{Path, PathBuf};

fn attach_parent_console() {}

fn resolve_optional_mask_env(target: &Path, removing: bool) -> Result<u32, String> {
    let previous = engine::read_optional_mod_mask(target);
    if let Ok(val) = std::env::var("VITRAINER_OPTIONAL_MODS") {
        if !val.trim().is_empty() {
            let selected = engine::parse_optional_mod_mask(&val)
                .ok_or_else(|| "VITRAINER_OPTIONAL_MODS must be all, none, or comma-separated 1-13.".to_string())?;
            return Ok(selected);
        }
    }
    if removing {
        Ok(engine::OPTIONAL_ALL)
    } else {
        Ok(previous)
    }
}

fn run_launch_gate(target_dir: &Path) -> i32 {
    let target = engine::normalize_dir(target_dir);
    let installed_ver = engine::read_package_version(&target)
        .unwrap_or_else(|| engine::APP_VERSION.to_string());

    // Fast silent GitHub check (2.5s max timeout; zero popup unless update available & unskipped)
    if let Ok(rel) = updater::fetch_latest_release(2500) {
        updater::write_update_status_cache(&installed_ver, &rel);
        let newer = updater::is_newer_version(&rel.version, &installed_ver);
        let skipped = updater::read_skipped_version()
            .map(|s| s.eq_ignore_ascii_case(&rel.version))
            .unwrap_or(false);
        if newer && !skipped {
            return ui::run_launch_update_prompt(ui::LaunchPromptConfig {
                target_dir: target,
                installed_version: installed_ver,
                release: rel,
            });
        }
    }

    // Up to date, offline, or skipped -> launch runner immediately with zero popup!
    match engine::launch_runner_exe(&target) {
        Ok(()) => 0,
        Err(e) => {
            attach_parent_console();
            eprintln!("[ERROR] {e}");
            1
        }
    }
}

fn run_background_check_only(target_dir: &Path) -> i32 {
    let target = engine::normalize_dir(target_dir);
    let installed_ver = engine::read_package_version(&target)
        .unwrap_or_else(|| engine::APP_VERSION.to_string());
    if let Ok(rel) = updater::fetch_latest_release(2500) {
        updater::write_update_status_cache(&installed_ver, &rel);
    }
    0
}

fn run_update_on_exit(target_dir: &Path) -> i32 {
    let target = engine::normalize_dir(target_dir);
    // Wait briefly for the game process to finish closing and release vise_core.dll
    for _ in 0..32 {
        if engine::running_runners_in_dir(&target).is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    let installed_ver = engine::read_package_version(&target)
        .unwrap_or_else(|| engine::APP_VERSION.to_string());
    if let Ok(rel) = updater::fetch_latest_release(4000) {
        updater::write_update_status_cache(&installed_ver, &rel);
        if updater::is_newer_version(&rel.version, &installed_ver) {
            return ui::run_launch_update_prompt(ui::LaunchPromptConfig {
                target_dir: target,
                installed_version: installed_ver,
                release: rel,
            });
        }
    }
    ui::run_gui(engine::bundle_dir(), Some(target))
}

fn print_help() {
    println!("VITrainer Setup v{}", engine::APP_VERSION);
    println!("  VITrainer-Setup.exe                           Open graphical installer");
    println!("  VITrainer-Setup.exe \"<runner_dir>\"            Open installer with folder pre-selected");
    println!("  VITrainer-Setup.exe /install \"<runner_dir>\"   Silent install / upgrade");
    println!("  VITrainer-Setup.exe /uninstall \"<runner_dir>\" Silent clean uninstall");
    println!("  VITrainer-Setup.exe /uninstall-mods \"<dir>\"   Silent remove optional mods");
    println!("  VITrainer-Setup.exe /launch \"<runner_dir>\"    Silent update check + launch runner");
    println!("  VITrainer-Setup.exe /check-only \"<dir>\"       Silent background update cache refresh");
    println!("  VITrainer-Setup.exe /help                     Show this help");
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let bundle = engine::bundle_dir();

    // When invoked as Launch-VITrainer.exe with no args, act as silent pre-launch update gate!
    if args.is_empty() {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(name) = exe.file_name().and_then(|n| n.to_str()) {
                if name.to_lowercase().starts_with("launch-vitrainer") {
                    std::process::exit(run_launch_gate(&bundle));
                }
            }
        }
    }

    if let Some(first) = args.first() {
        let lower = first.to_lowercase();
        if matches!(lower.as_str(), "/help" | "--help" | "-h" | "/?") {
            attach_parent_console();
            print_help();
            std::process::exit(0);
        }
        if lower == "--screenshot" {
            attach_parent_console();
            let out_dir = args
                .get(1)
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("."));
            let override_bundle = args.get(2).map(PathBuf::from).unwrap_or(bundle);
            match ui::render_preview_screenshots(&out_dir, override_bundle) {
                Ok(()) => {
                    println!("Rendered preview screenshots to {}", out_dir.display());
                    std::process::exit(0);
                }
                Err(e) => {
                    eprintln!("Screenshot render failed: {e}");
                    std::process::exit(1);
                }
            }
        }
        if matches!(lower.as_str(), "/launch" | "--launch") {
            let target = args.get(1).map(PathBuf::from).unwrap_or_else(|| bundle.clone());
            std::process::exit(run_launch_gate(&target));
        }
        if matches!(lower.as_str(), "/check-only" | "--check-only") {
            let target = args.get(1).map(PathBuf::from).unwrap_or_else(|| bundle.clone());
            std::process::exit(run_background_check_only(&target));
        }
        if matches!(lower.as_str(), "/update-on-exit" | "--update-on-exit") {
            let target = args.get(1).map(PathBuf::from).unwrap_or_else(|| bundle.clone());
            std::process::exit(run_update_on_exit(&target));
        }
        if matches!(lower.as_str(), "/install" | "--install" | "-install" | "--silent" | "/s") {
            attach_parent_console();
            let target = match args.get(1) {
                Some(p) => PathBuf::from(p),
                None => {
                    let found = engine::find_candidate_runners(&bundle);
                    match found.first() {
                        Some(r) => r.dir.clone(),
                        None => {
                            eprintln!("[ERROR] Missing target folder for /install.");
                            std::process::exit(1);
                        }
                    }
                }
            };
            let mask = match resolve_optional_mask_env(&target, false) {
                Ok(m) => m,
                Err(e) => {
                    eprintln!("[ERROR] {e}");
                    std::process::exit(1);
                }
            };
            let auto_update = std::env::var("VITRAINER_AUTO_UPDATE")
                .map(|v| v.trim() == "1")
                .unwrap_or_else(|_| engine::read_auto_update_setting(&target).unwrap_or(true));
            let create_shortcuts = std::env::var("VITRAINER_SHORTCUTS")
                .map(|v| v.trim() == "1")
                .unwrap_or(false);
            let outcome = engine::install_core(&bundle, &target, mask, auto_update, create_shortcuts, |_, msg| {
                println!("  [*] {msg}");
            });
            println!(
                "  [{}] {} — {}",
                if outcome.exit_code == 0 { "OK" } else { "ERROR" },
                outcome.title,
                outcome.subtitle
            );
            std::process::exit(outcome.exit_code);
        }
        if matches!(lower.as_str(), "/uninstall" | "--uninstall" | "-uninstall") {
            attach_parent_console();
            let Some(p) = args.get(1) else {
                eprintln!("[ERROR] Missing target folder for /uninstall.");
                std::process::exit(1);
            };
            let outcome = engine::uninstall_core(&bundle, &PathBuf::from(p), |_, msg| {
                println!("  [*] {msg}");
            });
            println!(
                "  [{}] {} — {}",
                if outcome.exit_code == 0 { "OK" } else { "ERROR" },
                outcome.title,
                outcome.subtitle
            );
            std::process::exit(outcome.exit_code);
        }
        if matches!(lower.as_str(), "/uninstall-mods" | "--uninstall-mods") {
            attach_parent_console();
            let Some(p) = args.get(1) else {
                eprintln!("[ERROR] Missing target folder for /uninstall-mods.");
                std::process::exit(1);
            };
            let target = PathBuf::from(p);
            let remove_mask = match resolve_optional_mask_env(&target, true) {
                Ok(m) => m,
                Err(e) => {
                    eprintln!("[ERROR] {e}");
                    std::process::exit(1);
                }
            };
            let outcome = engine::uninstall_optional_mods(&bundle, &target, remove_mask, |_, msg| {
                println!("  [*] {msg}");
            });
            println!(
                "  [{}] {} — {}",
                if outcome.exit_code == 0 { "OK" } else { "ERROR" },
                outcome.title,
                outcome.subtitle
            );
            std::process::exit(outcome.exit_code);
        }
        if first.starts_with('/') || first.starts_with('-') {
            attach_parent_console();
            eprintln!("[ERROR] Unknown argument: {first}");
            print_help();
            std::process::exit(1);
        }
        let code = ui::run_gui(bundle, Some(PathBuf::from(first)));
        std::process::exit(code);
    }

    let code = ui::run_gui(bundle, None);
    std::process::exit(code);
}
