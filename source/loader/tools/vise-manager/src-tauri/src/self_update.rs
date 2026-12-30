use crate::http_client;
use crate::models::{ManagerReleaseInfo, ViseError, ViseResult, APP_VERSION};
use crate::release_signature::{proof_urls, verified_checksum};
use crate::updater::{
    compare_versions, fetch_release_json, is_zip_symlink, parse_semver, validate_archive_entry_name,
    validate_release_url, MAX_ARCHIVE_ENTRIES, MAX_UNCOMPRESSED_BYTES,
};
use once_cell::sync::Lazy;
use regex::Regex;
use std::cmp::Ordering;
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use zip::ZipArchive;

pub const MANAGER_EXE_NAME: &str = "VISE-Manager.exe";
pub const MAX_MANAGER_BYTES: u64 = 128 * 1024 * 1024;

static MANAGER_ASSET_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"^VISE-Manager-(\d+(?:\.\d+){1,3}(?:-[0-9A-Za-z.]+)?)-windows-x64\.zip$")
        .expect("valid MANAGER_ASSET_RE")
});

/// Parse a GitHub or VISE Hub release JSON payload for a `VISE-Manager-*.zip` asset.
/// Returns `Ok(None)` when the release does not publish a Manager asset (e.g. older tags).
pub fn parse_manager_release_json(
    data: &serde_json::Value,
) -> ViseResult<Option<ManagerReleaseInfo>> {
    parse_manager_release_json_with_mirror(data, None)
}

fn parse_manager_release_json_with_mirror(
    data: &serde_json::Value,
    mirror_url: Option<&str>,
) -> ViseResult<Option<ManagerReleaseInfo>> {
    let obj = data
        .as_object()
        .ok_or_else(|| ViseError::update("Release response was not a JSON object"))?;

    let tag = obj
        .get("tag_name")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ViseError::update("Release is missing tag_name"))?
        .to_string();

    let version = tag
        .strip_prefix('v')
        .or_else(|| tag.strip_prefix('V'))
        .unwrap_or(&tag)
        .trim()
        .to_string();
    if version.is_empty() || parse_semver(&version).is_none() {
        return Err(ViseError::update(format!(
            "Release tag_name does not contain a valid version: {:?}",
            tag
        )));
    }

    let Some(assets) = obj.get("assets").and_then(|v| v.as_array()) else {
        return Ok(None);
    };

    let mut selected: Option<&serde_json::Map<String, serde_json::Value>> = None;
    let (sha256_url, signature_url) = proof_urls(assets, mirror_url)?;

    for asset in assets {
        let Some(aobj) = asset.as_object() else {
            continue;
        };
        let Some(name) = aobj.get("name").and_then(|v| v.as_str()).map(str::trim) else {
            continue;
        };
        if name.is_empty() {
            continue;
        }
        if selected.is_none() && MANAGER_ASSET_RE.is_match(name) {
            selected = Some(aobj);
        }
    }

    let Some(selected) = selected else {
        return Ok(None);
    };

    let asset_name = selected
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let asset_url = selected
        .get("browser_download_url")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            ViseError::update(format!(
                "Manager asset {:?} has no browser_download_url",
                asset_name
            ))
        })?
        .to_string();
    let asset_size = selected.get("size").and_then(|v| v.as_u64()).unwrap_or(0);

    if let Some(mirror) = mirror_url {
        validate_release_url(&asset_url, Some(mirror))?;
    }

    Ok(Some(ManagerReleaseInfo {
        tag,
        version,
        html_url: obj
            .get("html_url")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        published_at: obj
            .get("published_at")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        asset_name,
        asset_url,
        asset_size,
        sha256_url,
        signature_url,
    }))
}

/// Return `true` when `release` is strictly newer than `current_version`.
pub fn is_manager_update_available(current_version: &str, release: &ManagerReleaseInfo) -> bool {
    if parse_semver(current_version).is_none() || parse_semver(&release.version).is_none() {
        return false;
    }
    compare_versions(&release.version, current_version) == Ordering::Greater
}

/// Check GitHub `/releases/latest` (with `<hub_url>/api/v1/releases/latest` fallback)
/// for a newer `VISE-Manager-<ver>-windows-x64.zip` release.
/// Returns `Ok(Some(info))` ONLY when `compare_versions(&info.version, APP_VERSION) == Ordering::Greater`.
pub fn fetch_latest_manager_release(
    hub_url: Option<&str>,
) -> ViseResult<Option<ManagerReleaseInfo>> {
    let (data, mirror_used) = fetch_release_json(hub_url)?;
    let Some(info) = parse_manager_release_json_with_mirror(&data, mirror_used.as_deref())? else {
        return Ok(None);
    };
    if is_manager_update_available(APP_VERSION, &info) {
        Ok(Some(info))
    } else {
        Ok(None)
    }
}

/// Extract a verified VISE Manager ZIP safely into `stage_dir`, removing a single
/// top-level wrapper folder when present and verifying `VISE-Manager.exe` exists inside.
pub fn extract_manager_zip(zip_path: &Path, stage_dir: &Path) -> ViseResult<()> {
    let file = File::open(zip_path)
        .map_err(|e| ViseError::update(format!("Downloaded manager archive is unreadable: {}", e)))?;
    let mut archive = ZipArchive::new(file)
        .map_err(|e| ViseError::update(format!("Downloaded manager archive is invalid: {}", e)))?;

    if archive.len() > MAX_ARCHIVE_ENTRIES {
        return Err(ViseError::update(format!(
            "Manager archive exceeds maximum allowed entry count ({}).",
            MAX_ARCHIVE_ENTRIES
        )));
    }

    struct FileEntry {
        index: usize,
        name: String,
        parts: Vec<String>,
    }

    let mut file_entries = Vec::new();
    for i in 0..archive.len() {
        let entry = archive.by_index(i).map_err(|e| {
            ViseError::update(format!("Failed to read manager archive entry {}: {}", i, e))
        })?;
        let name = entry.name().to_string();
        let parts = validate_archive_entry_name(&name)?;
        if entry.is_symlink() || is_zip_symlink(entry.unix_mode()) {
            return Err(ViseError::update(format!(
                "unsafe archive entry (symlink): {:?}",
                name
            )));
        }
        if entry.is_dir() || name.ends_with('/') {
            continue;
        }
        file_entries.push(FileEntry {
            index: i,
            name,
            parts,
        });
    }

    if file_entries.is_empty() {
        return Err(ViseError::update("Downloaded manager archive is empty."));
    }

    // Strip a single common top-level directory (e.g. `VISE-Manager/`) when all entries share it.
    let tops: HashSet<&str> = file_entries
        .iter()
        .filter_map(|e| e.parts.first().map(String::as_str))
        .collect();
    let strip_prefix: usize = if tops.len() == 1 && file_entries.iter().all(|e| e.parts.len() > 1) {
        1
    } else {
        0
    };

    if stage_dir.exists() {
        fs::remove_dir_all(stage_dir)?;
    }
    fs::create_dir_all(stage_dir)?;

    let extract_res: ViseResult<()> = (|| {
        let mut seen: HashSet<String> = HashSet::new();
        let mut has_exe = false;
        let mut total_bytes: u64 = 0;

        for fe in &file_entries {
            let logical = &fe.parts[strip_prefix..];
            if logical.is_empty() {
                return Err(ViseError::update(format!(
                    "unsafe archive entry: {:?}",
                    fe.name
                )));
            }
            let rel = logical.join("/");
            if !seen.insert(rel.to_ascii_lowercase()) {
                return Err(ViseError::update(format!(
                    "Duplicate entry in manager archive: {:?}",
                    rel
                )));
            }
            if logical.len() == 1 && logical[0].eq_ignore_ascii_case(MANAGER_EXE_NAME) {
                has_exe = true;
            }

            let mut dest = stage_dir.to_path_buf();
            for seg in logical {
                dest.push(seg);
            }
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent)?;
            }

            let mut zip_entry = archive.by_index(fe.index).map_err(|e| {
                ViseError::update(format!(
                    "Failed to read manager archive entry {:?}: {}",
                    fe.name, e
                ))
            })?;
            let mut out = File::create(&dest)?;
            let mut buf = [0u8; 64 * 1024];
            loop {
                let n = zip_entry.read(&mut buf).map_err(|e| {
                    ViseError::update(format!(
                        "Failed to read manager archive entry {:?}: {}",
                        fe.name, e
                    ))
                })?;
                if n == 0 {
                    break;
                }
                total_bytes = total_bytes.saturating_add(n as u64);
                if total_bytes > MAX_UNCOMPRESSED_BYTES {
                    return Err(ViseError::update(format!(
                        "Manager archive exceeds {} byte uncompressed safety limit.",
                        MAX_UNCOMPRESSED_BYTES
                    )));
                }
                out.write_all(&buf[..n])?;
            }
            out.flush()?;
        }

        if !has_exe {
            return Err(ViseError::update(format!(
                "Manager archive does not contain {}.",
                MANAGER_EXE_NAME
            )));
        }
        Ok(())
    })();

    if extract_res.is_err() {
        let _ = fs::remove_dir_all(stage_dir);
    }
    extract_res
}

/// Authenticate the release, verify the ZIP digest and extract the VISE Manager update
/// into `work_dir/self-update/stage-<version>/`. Verifies `VISE-Manager.exe` is present.
pub fn stage_manager_update(
    release: &ManagerReleaseInfo,
    work_dir: &Path,
) -> ViseResult<PathBuf> {
    if !is_manager_update_available(APP_VERSION, release) {
        return Err(ViseError::update("Manager update must be newer than the running version."));
    }
    validate_release_url(&release.asset_url, None)?;
    let expected_sha256 = verified_checksum(
        &release.version,
        &release.asset_name,
        &format!("VISE-Manager-{}-windows-x64.zip", release.version),
        release.sha256_url.as_deref(),
        release.signature_url.as_deref(),
    )?;

    let update_root = work_dir.join("self-update");
    fs::create_dir_all(&update_root)?;

    let zip_path = update_root.join(&release.asset_name);

    http_client::download_to_file_verified(
        &release.asset_url,
        &zip_path,
        Some(&expected_sha256),
        MAX_MANAGER_BYTES,
        120,
    )
    .map_err(|e| ViseError::new(e.kind, format!("Manager update download/verify failed: {}", e)))?;

    let safe_ver = release
        .version
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect::<String>();
    let stage_dir = update_root.join(format!("stage-{}", safe_ver));
    extract_manager_zip(&zip_path, &stage_dir)?;
    File::open(stage_dir.join(MANAGER_EXE_NAME))
        .map_err(|e| ViseError::blocked_file(MANAGER_EXE_NAME, e))?;
    Ok(stage_dir)
}

/// File name prefix for the temporary updater image. Cleanup refuses every other name.
pub const UPDATER_EXE_PREFIX: &str = "VISE-Manager-updater-";

const REPLACE_TRIES: u32 = 40;
const REPLACE_BACKOFF: std::time::Duration = std::time::Duration::from_millis(150);
const PARENT_WAIT_MS: u32 = 30_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplySelfUpdateArgs {
    pub parent_pid: u32,
    pub target: PathBuf,
    pub source: PathBuf,
}

pub fn updater_exe_path_for_pid(pid: u32) -> PathBuf {
    std::env::temp_dir().join(format!("{UPDATER_EXE_PREFIX}{pid}.exe"))
}

fn flag_value(args: &[String], name: &str) -> Result<String, String> {
    let eq = format!("{name}=");
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        if arg == name {
            let value = args.get(i + 1).ok_or_else(|| format!("missing value for {name}"))?;
            if value.starts_with("--") || value.is_empty() {
                return Err(format!("missing value for {name}"));
            }
            return Ok(value.clone());
        }
        if let Some(rest) = arg.strip_prefix(&eq) {
            if rest.is_empty() {
                return Err(format!("missing value for {name}"));
            }
            return Ok(rest.to_string());
        }
        i += 1;
    }
    Err(format!("missing {name}"))
}

/// Parse `--apply-self-update --parent-pid <pid> --target <path> --source <path>`.
pub fn parse_apply_self_update_args(args: &[String]) -> Result<ApplySelfUpdateArgs, String> {
    if !args.iter().any(|a| a == "--apply-self-update") {
        return Err("missing --apply-self-update".into());
    }
    let parent_raw = flag_value(args, "--parent-pid")?;
    let parent_pid: u32 = parent_raw
        .parse()
        .map_err(|_| format!("--parent-pid must be a process id, got {parent_raw:?}"))?;
    if parent_pid == 0 {
        return Err("--parent-pid must be non-zero".into());
    }
    let target = PathBuf::from(flag_value(args, "--target")?);
    let source = PathBuf::from(flag_value(args, "--source")?);
    if target.as_os_str().is_empty() || source.as_os_str().is_empty() {
        return Err("update paths must not be empty".into());
    }
    if target.components().any(|c| matches!(c, std::path::Component::ParentDir))
        || source.components().any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err("update paths must not contain ..".into());
    }
    Ok(ApplySelfUpdateArgs {
        parent_pid,
        target,
        source,
    })
}

pub fn parse_cleanup_updater_arg(args: &[String]) -> Option<PathBuf> {
    flag_value(args, "--cleanup-updater").ok().map(PathBuf::from)
}

fn strip_verbatim(path: &Path) -> PathBuf {
    let raw = path.to_string_lossy();
    if let Some(rest) = raw.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{rest}"));
    }
    if let Some(rest) = raw.strip_prefix(r"\\?\") {
        return PathBuf::from(rest);
    }
    path.to_path_buf()
}

fn normalize_path(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in strip_verbatim(path).components() {
        match component {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn paths_equal(left: &Path, right: &Path) -> bool {
    normalize_path(left)
        .to_string_lossy()
        .eq_ignore_ascii_case(&normalize_path(right).to_string_lossy())
}

/// Accept only `<temp>\VISE-Manager-updater-*.exe`. Anything else is refused.
pub fn validate_cleanup_updater_path(path: &Path) -> Result<PathBuf, String> {
    if path.as_os_str().is_empty() {
        return Err("cleanup path is empty".into());
    }
    if path.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
        return Err("cleanup path must not contain ..".into());
    }
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| "cleanup path has no file name".to_string())?;
    if !name.starts_with(UPDATER_EXE_PREFIX) || !name.to_ascii_lowercase().ends_with(".exe") {
        return Err("cleanup path is not a VISE Manager updater image".into());
    }
    if name.contains('/') || name.contains('\\') {
        return Err("cleanup path is not a VISE Manager updater image".into());
    }
    let allowed = std::env::temp_dir().join(name);
    if !paths_equal(path, &allowed) {
        return Err("cleanup path is outside the temp directory".into());
    }
    Ok(allowed)
}

pub fn delete_updater_if_safe(path: &Path) -> Result<(), String> {
    let allowed = validate_cleanup_updater_path(path)?;
    match fs::remove_file(&allowed) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(format!("could not remove updater image: {err}")),
    }
}

fn manager_update_log_path() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("VISE").join("manager-update.log")
}

pub fn log_manager_update(message: &str) {
    let path = manager_update_log_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let stamp = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
    if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(file, "[{stamp}] {message}");
    }
}

#[cfg(windows)]
fn show_update_error(message: &str) {
    use std::os::windows::ffi::OsStrExt;
    let text: Vec<u16> = std::ffi::OsStr::new(message)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let title: Vec<u16> = std::ffi::OsStr::new("VISE Manager")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            0x0000_0010,
        );
    }
}

#[cfg(not(windows))]
fn show_update_error(message: &str) {
    eprintln!("{message}");
}

#[cfg(windows)]
#[link(name = "user32")]
extern "system" {
    fn MessageBoxW(hwnd: *mut std::ffi::c_void, text: *const u16, caption: *const u16, utype: u32) -> i32;
}

/// Wait until `pid` exits, or until 30 seconds elapse. A process that is already gone is success.
#[cfg(windows)]
pub fn wait_for_parent_exit(pid: u32) -> Result<(), String> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, WaitForSingleObject};
    const SYNCHRONIZE: u32 = 0x0010_0000;
    const WAIT_OBJECT_0: u32 = 0;
    const WAIT_TIMEOUT: u32 = 0x0000_0102;
    unsafe {
        let handle = OpenProcess(SYNCHRONIZE, 0, pid);
        if handle.is_null() {
            let err = std::io::Error::last_os_error();
            if err.raw_os_error() == Some(87) {
                return Ok(());
            }
            return Err(format!("OpenProcess({pid}) failed: {err}"));
        }
        let status = WaitForSingleObject(handle, PARENT_WAIT_MS);
        let _ = CloseHandle(handle);
        if status == WAIT_OBJECT_0 || status == WAIT_TIMEOUT {
            Ok(())
        } else {
            Err(format!("WaitForSingleObject returned {status}"))
        }
    }
}

#[cfg(not(windows))]
pub fn wait_for_parent_exit(pid: u32) -> Result<(), String> {
    let _ = pid;
    Err("waiting for the parent process is only supported on Windows".into())
}

fn staged_new_path(target: &Path) -> PathBuf {
    PathBuf::from(format!("{}.new", target.display()))
}

fn swap_staged_over_target(staged_new: &Path, target: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::{
            MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
        };
        let to_wide = |path: &Path| -> Vec<u16> {
            path.as_os_str()
                .encode_wide()
                .chain(std::iter::once(0))
                .collect()
        };
        let from = to_wide(staged_new);
        let to = to_wide(target);
        let ok = unsafe {
            MoveFileExW(
                from.as_ptr(),
                to.as_ptr(),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        };
        if ok == 0 {
            Err(std::io::Error::last_os_error().to_string())
        } else {
            Ok(())
        }
    }
    #[cfg(not(windows))]
    {
        let backup = PathBuf::from(format!("{}.bak", target.display()));
        if target.exists() {
            fs::rename(target, &backup).map_err(|e| e.to_string())?;
            if let Err(err) = fs::rename(staged_new, target) {
                let restored = fs::rename(&backup, target);
                if restored.is_err() {
                    return Err(format!(
                        "replacement failed ({err}) and the previous executable could not be restored"
                    ));
                }
                return Err(err.to_string());
            }
            let _ = fs::remove_file(&backup);
            Ok(())
        } else {
            fs::rename(staged_new, target).map_err(|e| e.to_string())
        }
    }
}

/// Copy `source` to `<target>.new`, then move it over `target`. On failure the
/// previous `target` file is left in place and the temporary sibling is removed.
pub fn replace_target_from_source(source: &Path, target: &Path) -> Result<(), String> {
    replace_target_from_source_attempts(source, target, REPLACE_TRIES)
}

pub fn replace_target_from_source_attempts(
    source: &Path,
    target: &Path,
    max_tries: u32,
) -> Result<(), String> {
    if max_tries == 0 {
        return Err("replacement needs at least one attempt".into());
    }
    if !source.is_file() {
        return Err(format!("update source is missing: {}", source.display()));
    }
    if target.as_os_str().is_empty() {
        return Err("update target is empty".into());
    }
    let had_target = target.is_file();
    let staged_new = staged_new_path(target);
    if let Some(parent) = target.parent() {
        if !parent.as_os_str().is_empty() && !parent.exists() {
            return Err(format!(
                "update target directory does not exist: {}",
                parent.display()
            ));
        }
    }
    fs::copy(source, &staged_new).map_err(|err| {
        format!(
            "failed to prepare {} from {}: {err}",
            staged_new.display(),
            source.display()
        )
    })?;

    let mut last_error = String::from("replacement did not run");
    for attempt in 0..max_tries {
        match swap_staged_over_target(&staged_new, target) {
            Ok(()) => return Ok(()),
            Err(err) => {
                last_error = err;
                if attempt + 1 < max_tries {
                    std::thread::sleep(REPLACE_BACKOFF);
                }
            }
        }
    }

    let _ = fs::remove_file(&staged_new);
    if had_target && !target.is_file() {
        return Err(format!(
            "replacement failed and {} is missing ({last_error})",
            target.display()
        ));
    }
    Err(format!(
        "could not replace {} ({last_error})",
        target.display()
    ))
}

fn spawn_detached(exe: &Path, args: &[std::ffi::OsString]) -> Result<(), String> {
    use std::process::{Command, Stdio};
    let mut command = Command::new(exe);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
        command.creation_flags(CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW | CREATE_BREAKAWAY_FROM_JOB);
    }
    command
        .spawn()
        .map(|_| ())
        .map_err(|err| format!("failed to start {}: {err}", exe.display()))
}

pub fn relaunch_updated_manager(target: &Path, updater_image: &Path) -> Result<(), String> {
    let args = [
        std::ffi::OsString::from("--cleanup-updater"),
        updater_image.as_os_str().to_owned(),
    ];
    spawn_detached(target, &args)
}

/// Apply mode for the temporary updater image. Waits for the parent, swaps the
/// executable, then starts the installed image so it can delete this copy.
pub fn run_apply_self_update(args: &[String]) -> i32 {
    let parsed = match parse_apply_self_update_args(args) {
        Ok(parsed) => parsed,
        Err(err) => {
            log_manager_update(&format!("self-update arguments rejected: {err}"));
            show_update_error(&format!("VISE Manager could not apply the update.\n\n{err}"));
            return 2;
        }
    };
    log_manager_update(&format!(
        "applying update parent={} target={} source={}",
        parsed.parent_pid,
        parsed.target.display(),
        parsed.source.display()
    ));
    if let Err(err) = wait_for_parent_exit(parsed.parent_pid) {
        log_manager_update(&format!("parent wait failed, continuing with file swap: {err}"));
    }
    if let Err(err) = replace_target_from_source(&parsed.source, &parsed.target) {
        log_manager_update(&format!("self-update failed: {err}"));
        show_update_error(&format!(
            "VISE Manager could not replace itself. The installed app was left in place.\n\n{err}"
        ));
        return 1;
    }
    if let Err(err) = relaunch_updated_manager(&parsed.target, &parsed.source) {
        log_manager_update(&format!("updated manager did not start: {err}"));
        show_update_error(&format!(
            "VISE Manager was updated but did not restart.\n\n{err}"
        ));
        return 1;
    }
    log_manager_update("self-update applied");
    0
}

/// Remove a validated updater image when startup was given `--cleanup-updater`.
pub fn cleanup_updater_from_args(args: &[String]) {
    let Some(path) = parse_cleanup_updater_arg(args) else {
        return;
    };
    if let Err(err) = delete_updater_if_safe(&path) {
        log_manager_update(&format!("updater cleanup skipped: {err}"));
    }
}

pub fn installed_exe() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.with_file_name(MANAGER_EXE_NAME))
}

/// Copy the verified staged executable into the temp directory and start it in
/// apply mode. The current process must exit afterwards so the file lock drops.
pub fn launch_self_update_helper(staged_dir: &Path) -> ViseResult<()> {
    let staged = fs::canonicalize(staged_dir).unwrap_or_else(|_| staged_dir.to_path_buf());
    if !staged.is_dir() {
        return Err(ViseError::update(format!(
            "Staged self-update directory does not exist: {}",
            staged.display()
        )));
    }
    let staged_exe = staged.join(MANAGER_EXE_NAME);
    if !staged_exe.is_file() {
        return Err(ViseError::update(format!(
            "Staged self-update directory is missing {}.",
            MANAGER_EXE_NAME
        )));
    }

    let current_exe = std::env::current_exe().map_err(|e| {
        ViseError::update(format!("Failed to resolve current executable path: {}", e))
    })?;

    #[cfg(not(windows))]
    {
        let _ = (staged_exe, current_exe);
        return Err(ViseError::update(
            "Self-update relaunch is only supported on Windows.",
        ));
    }

    #[cfg(windows)]
    {
        let pid = std::process::id();
        let updater_exe = updater_exe_path_for_pid(pid);
        fs::copy(&staged_exe, &updater_exe).map_err(|e| {
            ViseError::update(format!(
                "Failed to stage updater image {}: {}",
                updater_exe.display(),
                e
            ))
        })?;
        let args = [
            std::ffi::OsString::from("--apply-self-update"),
            std::ffi::OsString::from("--parent-pid"),
            std::ffi::OsString::from(pid.to_string()),
            std::ffi::OsString::from("--target"),
            current_exe.as_os_str().to_owned(),
            std::ffi::OsString::from("--source"),
            updater_exe.as_os_str().to_owned(),
        ];
        if let Err(err) = spawn_detached(&updater_exe, &args) {
            let _ = fs::remove_file(&updater_exe);
            return Err(ViseError::update(err));
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::updater::{find_asset_checksum, SHA256SUMS_NAME};
    use sha2::{Digest, Sha256};
    use std::io::Cursor;
    use tempfile::TempDir;
    use zip::write::SimpleFileOptions;
    use zip::ZipWriter;

    fn make_zip(dir: &Path, name: &str, entries: &[(&str, &[u8])]) -> PathBuf {
        let mut buf = Cursor::new(Vec::new());
        {
            let mut zw = ZipWriter::new(&mut buf);
            let opts = SimpleFileOptions::default();
            for (rel, data) in entries {
                zw.start_file(*rel, opts).unwrap();
                zw.write_all(data).unwrap();
            }
            zw.finish().unwrap();
        }
        let path = dir.join(name);
        fs::write(&path, buf.into_inner()).unwrap();
        path
    }

    #[test]
    fn parse_manager_release_and_version_check() {
        // Older release without VISE-Manager asset returns Ok(None).
        let older = serde_json::json!({
            "tag_name": "v0.9.10",
            "assets": [{
                "name": "VISE-Runner-Bundle-0.9.10-windows-x64.zip",
                "browser_download_url": "https://github.com/letilav0/VISE/releases/download/v0.9.10/bundle.zip",
                "size": 100
            }]
        });
        assert!(parse_manager_release_json(&older).unwrap().is_none());

        let v120 = serde_json::json!({
            "tag_name": "v1.2.0",
            "html_url": "https://github.com/letilav0/VISE/releases/tag/v1.2.0",
            "published_at": "2026-12-26T00:00:00Z",
            "assets": [
                {
                    "name": "SHA256SUMS.txt",
                    "browser_download_url": "https://github.com/letilav0/VISE/releases/download/v1.2.0/SHA256SUMS.txt"
                },
                {
                    "name": "SHA256SUMS.txt.minisig",
                    "browser_download_url": "https://github.com/letilav0/VISE/releases/download/v1.2.0/SHA256SUMS.txt.minisig"
                },
                {
                    "name": "VISE-Manager-1.2.0-windows-x64.zip",
                    "browser_download_url": "https://github.com/letilav0/VISE/releases/download/v1.2.0/VISE-Manager-1.2.0-windows-x64.zip",
                    "size": 42000
                }
            ]
        });
        let info = parse_manager_release_json(&v120).unwrap().unwrap();
        assert_eq!(info.version, "1.2.0");
        assert_eq!(info.asset_name, "VISE-Manager-1.2.0-windows-x64.zip");
        assert!(info.sha256_url.as_deref().unwrap().ends_with("SHA256SUMS.txt"));
        assert!(info.signature_url.as_deref().unwrap().ends_with("SHA256SUMS.txt.minisig"));

        assert!(is_manager_update_available("1.0.1", &info));
        assert!(!is_manager_update_available("1.2.0", &info));
        assert!(!is_manager_update_available("1.3.0", &info));
    }

    #[test]
    fn extract_manager_zip_strips_wrapper_and_validates_security() {
        let tmp = TempDir::new().unwrap();

        // Valid wrapped archive
        let zip_path = make_zip(
            tmp.path(),
            "VISE-Manager-1.2.0-windows-x64.zip",
            &[
                ("VISE-Manager/VISE-Manager.exe", b"MZ new exe"),
                ("VISE-Manager/README.txt", b"notes"),
            ],
        );
        let stage = tmp.path().join("stage-1.2.0");
        extract_manager_zip(&zip_path, &stage).unwrap();
        assert_eq!(fs::read(stage.join(MANAGER_EXE_NAME)).unwrap(), b"MZ new exe");
        assert_eq!(fs::read(stage.join("README.txt")).unwrap(), b"notes");

        // SHA-256 verification lookup matches zip digest
        let digest = hex::encode(Sha256::digest(fs::read(&zip_path).unwrap()));
        let sums = format!("{}  VISE-Manager-1.2.0-windows-x64.zip\n", digest);
        assert_eq!(
            find_asset_checksum("VISE-Manager-1.2.0-windows-x64.zip", sums.as_bytes()).unwrap(),
            digest
        );

        // Traversal rejected
        let evil = make_zip(tmp.path(), "evil.zip", &[("../escape.exe", b"bad")]);
        let err = extract_manager_zip(&evil, &tmp.path().join("stage-evil")).unwrap_err();
        assert!(err.message.to_ascii_lowercase().contains("traversal"));

        // Missing VISE-Manager.exe rejected
        let no_exe = make_zip(tmp.path(), "noexe.zip", &[("VISE-Manager/readme.txt", b"hi")]);
        let err2 = extract_manager_zip(&no_exe, &tmp.path().join("stage-noexe")).unwrap_err();
        assert!(err2.message.contains(MANAGER_EXE_NAME));

        // Symlink rejected
        let sym_zip = tmp.path().join("sym.zip");
        {
            let f = File::create(&sym_zip).unwrap();
            let mut zw = ZipWriter::new(f);
            zw.add_symlink("VISE-Manager/link", "target", SimpleFileOptions::default())
                .unwrap();
            zw.finish().unwrap();
        }
        let err3 = extract_manager_zip(&sym_zip, &tmp.path().join("stage-sym")).unwrap_err();
        assert!(err3.message.to_ascii_lowercase().contains("symlink"));
    }

    #[test]
    fn stage_manager_update_requires_signed_checksums_before_staging() {
        let tmp = TempDir::new().unwrap();
        let base = "https://github.com/letilav0/VISE/releases/download/v999.0.0";
        let mut release = ManagerReleaseInfo {
            tag: "v999.0.0".into(),
            version: "999.0.0".into(),
            asset_name: "VISE-Manager-999.0.0-windows-x64.zip".into(),
            asset_url: format!("{base}/VISE-Manager-999.0.0-windows-x64.zip"),
            ..Default::default()
        };
        let err = stage_manager_update(&release, tmp.path()).unwrap_err();
        assert!(err.message.contains(SHA256SUMS_NAME));
        release.sha256_url = Some(format!("{base}/SHA256SUMS.txt"));
        let err = stage_manager_update(&release, tmp.path()).unwrap_err();
        assert!(err.message.contains("SHA256SUMS.txt.minisig"));
        release.version = APP_VERSION.into();
        let err = stage_manager_update(&release, tmp.path()).unwrap_err();
        assert!(err.message.contains("newer"));
        assert!(!tmp.path().join("self-update").exists());
    }

    #[test]
    fn parse_apply_self_update_args_reads_pid_target_and_source() {
        let args = vec![
            "VISE-Manager.exe".into(),
            "--apply-self-update".into(),
            "--parent-pid".into(),
            "4321".into(),
            "--target".into(),
            r"C:\Apps\VISE-Manager.exe".into(),
            "--source".into(),
            r"C:\Users\x\AppData\Local\Temp\VISE-Manager-updater-4321.exe".into(),
        ];
        let parsed = parse_apply_self_update_args(&args).unwrap();
        assert_eq!(parsed.parent_pid, 4321);
        assert_eq!(parsed.target, PathBuf::from(r"C:\Apps\VISE-Manager.exe"));
        assert!(parsed
            .source
            .ends_with("VISE-Manager-updater-4321.exe"));

        let equals = vec![
            "app".into(),
            "--parent-pid=99".into(),
            "--apply-self-update".into(),
            "--target=D:\\VISE-Manager.exe".into(),
            "--source=D:\\Temp\\VISE-Manager-updater-99.exe".into(),
        ];
        let parsed = parse_apply_self_update_args(&equals).unwrap();
        assert_eq!(parsed.parent_pid, 99);

        assert!(parse_apply_self_update_args(&["--apply-self-update".into()]).is_err());
        assert!(parse_apply_self_update_args(&[
            "--apply-self-update".into(),
            "--parent-pid".into(),
            "0".into(),
            "--target".into(),
            "a.exe".into(),
            "--source".into(),
            "b.exe".into(),
        ])
        .is_err());
        assert!(parse_apply_self_update_args(&[
            "--apply-self-update".into(),
            "--parent-pid".into(),
            "4".into(),
            "--target".into(),
            r"C:\Apps\..\VISE-Manager.exe".into(),
            "--source".into(),
            "b.exe".into(),
        ])
        .is_err());
    }

    #[test]
    fn cleanup_updater_path_stays_inside_temp_and_prefix() {
        let temp = std::env::temp_dir();
        let ok = temp.join("VISE-Manager-updater-4242.exe");
        assert_eq!(validate_cleanup_updater_path(&ok).unwrap(), ok);

        fs::write(&ok, b"updater").unwrap();
        delete_updater_if_safe(&ok).unwrap();
        assert!(!ok.exists());
        delete_updater_if_safe(&ok).unwrap();

        assert!(validate_cleanup_updater_path(&PathBuf::from(
            r"C:\Windows\System32\VISE-Manager-updater-1.exe"
        ))
        .is_err());
        assert!(validate_cleanup_updater_path(&temp.join("notes.txt")).is_err());
        assert!(validate_cleanup_updater_path(&temp.join("VISE-Manager-updater-1.txt")).is_err());
        assert!(validate_cleanup_updater_path(
            &temp.join("sub").join("VISE-Manager-updater-1.exe")
        )
        .is_err());
        assert!(validate_cleanup_updater_path(
            &temp.join("..").join("VISE-Manager-updater-1.exe")
        )
        .is_err());

        let outside = temp.join("do-not-delete.txt");
        fs::write(&outside, b"keep").unwrap();
        assert!(delete_updater_if_safe(&outside).is_err());
        assert_eq!(fs::read(&outside).unwrap(), b"keep");
        fs::remove_file(&outside).unwrap();

        let args = vec![
            "VISE-Manager.exe".into(),
            "--cleanup-updater".into(),
            ok.to_string_lossy().into_owned(),
        ];
        assert_eq!(parse_cleanup_updater_arg(&args).unwrap(), ok);
        assert!(parse_cleanup_updater_arg(&["VISE-Manager.exe".into()]).is_none());
    }

    #[test]
    fn replace_target_from_source_swaps_bytes_and_keeps_target_on_failure() {
        let tmp = TempDir::new().unwrap();
        let source = tmp.path().join("source.exe");
        let target = tmp.path().join("VISE-Manager.exe");
        fs::write(&source, b"NEW-EXE").unwrap();
        fs::write(&target, b"OLD-EXE").unwrap();

        replace_target_from_source_attempts(&source, &target, 2).unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"NEW-EXE");
        assert!(source.is_file());
        assert!(!staged_new_path(&target).exists());

        fs::write(&target, b"OLD-EXE").unwrap();
        let missing = tmp.path().join("missing.exe");
        let err = replace_target_from_source_attempts(&missing, &target, 1).unwrap_err();
        assert!(err.contains("missing"));
        assert_eq!(fs::read(&target).unwrap(), b"OLD-EXE");

        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            fs::write(&source, b"BLOCKED").unwrap();
            let _lock = fs::OpenOptions::new()
                .read(true)
                .share_mode(0)
                .open(&target)
                .unwrap();
            let err = replace_target_from_source_attempts(&source, &target, 1).unwrap_err();
            assert!(err.contains("VISE-Manager.exe"));
            drop(_lock);
            assert_eq!(fs::read(&target).unwrap(), b"OLD-EXE");
            assert!(!staged_new_path(&target).exists());
        }
    }
}
