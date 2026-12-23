use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::ffi::c_void;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};

use windows_sys::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpCrackUrl, WinHttpOpen, WinHttpOpenRequest,
    WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
    WinHttpSendRequest, WinHttpSetOption, WinHttpSetTimeouts, URL_COMPONENTS,
    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_OPTION_REDIRECT_POLICY,
    WINHTTP_OPTION_REDIRECT_POLICY_ALWAYS, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
};

use crate::engine;

pub const RELEASE_REPO: &str = "MERCYisHERE/VITrainer";
pub const GITHUB_PAGE_URL: &str = "https://github.com/MERCYisHERE/VITrainer";
const LATEST_API_URL: &str = "https://api.github.com/repos/MERCYisHERE/VITrainer/releases/latest";

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct ReleaseInfo {
    pub version: String,
    pub tag_name: String,
    pub title: String,
    pub changelog: String,
    pub html_url: String,
    pub zip_name: String,
    pub zip_url: String,
    pub zip_size: u64,
    pub sha_url: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CachedUpdateStatus {
    pub checked_at_utc: String,
    pub installed_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub release_url: String,
    pub changelog: String,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    size: u64,
    browser_download_url: String,
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    html_url: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

pub fn parse_semver(s: &str) -> Option<(u32, u32, u32)> {
    let clean = s.trim().trim_start_matches(['v', 'V']);
    let mut parts = clean.split('.');
    let maj = parts.next()?.parse().ok()?;
    let min = parts.next()?.parse().ok()?;
    let pat = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((maj, min, pat))
}

pub fn is_newer_version(candidate: &str, current: &str) -> bool {
    let Some(c) = parse_semver(candidate) else {
        return false;
    };
    if c == (2, 4, 45) {
        return false;
    }
    let cur = parse_semver(current).unwrap_or((0, 0, 0));
    // Legacy 2.x pre-public series compares as older than v1.0.0+ public series
    let cur_eff = if cur.0 >= 2 { (0, 0, 0) } else { cur };
    c > cur_eff
}

pub fn vitrainer_data_dir() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir());
    base.join("VITrainer").join("data")
}

pub fn read_skipped_version() -> Option<String> {
    let p = vitrainer_data_dir().join("skipped_update.txt");
    fs::read_to_string(p).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

pub fn write_skipped_version(version: &str) {
    let dir = vitrainer_data_dir();
    let _ = fs::create_dir_all(&dir);
    let _ = fs::write(dir.join("skipped_update.txt"), format!("{}\n", version.trim()));
}

pub fn write_update_status_cache(installed: &str, release: &ReleaseInfo) {
    let dir = vitrainer_data_dir();
    let _ = fs::create_dir_all(&dir);
    let status = CachedUpdateStatus {
        checked_at_utc: engine::utc_timestamp_iso(),
        installed_version: installed.to_string(),
        latest_version: release.version.clone(),
        update_available: is_newer_version(&release.version, installed),
        release_url: release.html_url.clone(),
        changelog: release.changelog.clone(),
    };
    if let Ok(json) = serde_json::to_string_pretty(&status) {
        let _ = fs::write(dir.join("update_status.json"), json);
    }
}

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn http_get(
    url: &str,
    timeout_ms: i32,
    extra_headers: Option<&str>,
    mut on_chunk: impl FnMut(&[u8]) -> Result<(), String>,
) -> Result<u32, String> {
    unsafe {
        let agent = to_wide_null("VITrainer-Setup/1.0.1");
        let session = WinHttpOpen(
            agent.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        );
        if session.is_null() {
            return Err("Could not initialize WinHTTP.".to_string());
        }
        WinHttpSetTimeouts(session, timeout_ms, timeout_ms, timeout_ms, timeout_ms);
        let redir = WINHTTP_OPTION_REDIRECT_POLICY_ALWAYS;
        WinHttpSetOption(
            session,
            WINHTTP_OPTION_REDIRECT_POLICY,
            &redir as *const u32 as *const c_void,
            std::mem::size_of::<u32>() as u32,
        );

        let url_w = to_wide_null(url);
        let mut host_buf = [0u16; 256];
        let mut path_buf = [0u16; 2048];
        let mut uc: URL_COMPONENTS = std::mem::zeroed();
        uc.dwStructSize = std::mem::size_of::<URL_COMPONENTS>() as u32;
        uc.lpszHostName = host_buf.as_mut_ptr();
        uc.dwHostNameLength = host_buf.len() as u32;
        uc.lpszUrlPath = path_buf.as_mut_ptr();
        uc.dwUrlPathLength = path_buf.len() as u32;

        if WinHttpCrackUrl(url_w.as_ptr(), 0, 0, &mut uc) == 0 {
            WinHttpCloseHandle(session);
            return Err("Invalid download URL.".to_string());
        }
        let host = String::from_utf16_lossy(&host_buf[..uc.dwHostNameLength as usize]);
        let path = String::from_utf16_lossy(&path_buf[..uc.dwUrlPathLength as usize]);
        let host_w = to_wide_null(&host);
        let path_w = to_wide_null(&path);

        let conn = WinHttpConnect(session, host_w.as_ptr(), uc.nPort, 0);
        if conn.is_null() {
            WinHttpCloseHandle(session);
            return Err("Could not connect to GitHub.".to_string());
        }

        let verb_w = to_wide_null("GET");
        let flags = if uc.nScheme == 2 { WINHTTP_FLAG_SECURE } else { 0 };
        let req = WinHttpOpenRequest(
            conn,
            verb_w.as_ptr(),
            path_w.as_ptr(),
            null(),
            null(),
            null_mut(),
            flags,
        );
        if req.is_null() {
            WinHttpCloseHandle(conn);
            WinHttpCloseHandle(session);
            return Err("Could not create HTTP request.".to_string());
        }

        let headers_w = extra_headers.map(to_wide_null);
        let (h_ptr, h_len) = match &headers_w {
            Some(w) => (w.as_ptr(), (w.len() - 1) as u32),
            None => (null(), 0),
        };

        let send_ok = WinHttpSendRequest(req, h_ptr, h_len, null(), 0, 0, 0);
        if send_ok == 0 || WinHttpReceiveResponse(req, null_mut()) == 0 {
            WinHttpCloseHandle(req);
            WinHttpCloseHandle(conn);
            WinHttpCloseHandle(session);
            return Err("GitHub request timed out or network unavailable.".to_string());
        }

        let mut status_code: u32 = 0;
        let mut status_sz = std::mem::size_of::<u32>() as u32;
        WinHttpQueryHeaders(
            req,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            &mut status_code as *mut u32 as *mut c_void,
            &mut status_sz,
            null_mut(),
        );

        let mut err_msg: Option<String> = None;
        if (200..300).contains(&status_code) {
            let mut buf = [0u8; 65536];
            loop {
                let mut avail: u32 = 0;
                if WinHttpQueryDataAvailable(req, &mut avail) == 0 || avail == 0 {
                    break;
                }
                let to_read = (avail as usize).min(buf.len()) as u32;
                let mut read: u32 = 0;
                if WinHttpReadData(req, buf.as_mut_ptr() as *mut c_void, to_read, &mut read) == 0 || read == 0 {
                    break;
                }
                if let Err(e) = on_chunk(&buf[..read as usize]) {
                    err_msg = Some(e);
                    break;
                }
            }
        }

        WinHttpCloseHandle(req);
        WinHttpCloseHandle(conn);
        WinHttpCloseHandle(session);

        if let Some(e) = err_msg {
            return Err(e);
        }
        Ok(status_code)
    }
}

/// Fast GitHub latest-release check (~200-400ms typical, 2.5s hard timeout).
pub fn fetch_latest_release(timeout_ms: i32) -> Result<ReleaseInfo, String> {
    let mut body_bytes = Vec::with_capacity(16384);
    let status = http_get(
        LATEST_API_URL,
        timeout_ms,
        Some("Accept: application/vnd.github+json\r\nX-GitHub-Api-Version: 2022-11-28"),
        |chunk| {
            if body_bytes.len() + chunk.len() > 2 * 1024 * 1024 {
                return Err("GitHub API response too large.".to_string());
            }
            body_bytes.extend_from_slice(chunk);
            Ok(())
        },
    )?;
    if status != 200 {
        return Err(format!("GitHub returned HTTP {status}."));
    }
    let rel: GhRelease =
        serde_json::from_slice(&body_bytes).map_err(|e| format!("Invalid GitHub JSON: {e}"))?;
    if rel.draft || rel.prerelease {
        return Err("Latest GitHub release is a draft or prerelease.".to_string());
    }
    let Some((maj, min, pat)) = parse_semver(&rel.tag_name) else {
        return Err(format!("Unexpected release tag: {}", rel.tag_name));
    };
    let version = format!("{maj}.{min}.{pat}");
    let expected_zip = format!("VITrainer-v{version}-Windows-x64.zip");
    let expected_sha = format!("{expected_zip}.sha256");

    let zip_asset = rel
        .assets
        .iter()
        .find(|a| a.name == expected_zip)
        .ok_or_else(|| format!("Release v{version} is missing {expected_zip}."))?;
    let sha_asset = rel
        .assets
        .iter()
        .find(|a| a.name == expected_sha)
        .ok_or_else(|| format!("Release v{version} is missing {expected_sha}."))?;

    let prefix = format!("https://github.com/{RELEASE_REPO}/releases/download/{}/", rel.tag_name);
    if zip_asset.browser_download_url != format!("{prefix}{}", zip_asset.name)
        || sha_asset.browser_download_url != format!("{prefix}{}", sha_asset.name)
        || zip_asset.size == 0
        || zip_asset.size > 4 * 1024 * 1024 * 1024
        || sha_asset.size == 0
        || sha_asset.size > 4096
    {
        return Err("Invalid GitHub release asset metadata.".to_string());
    }

    let changelog = rel
        .body
        .unwrap_or_default()
        .trim()
        .to_string();
    let title = rel
        .name
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("VITrainer v{version}"));
    let html_url = rel
        .html_url
        .filter(|s| s.starts_with("https://github.com/"))
        .unwrap_or_else(|| format!("{GITHUB_PAGE_URL}/releases/tag/{}", rel.tag_name));

    Ok(ReleaseInfo {
        version,
        tag_name: rel.tag_name,
        title,
        changelog,
        html_url,
        zip_name: zip_asset.name.clone(),
        zip_url: zip_asset.browser_download_url.clone(),
        zip_size: zip_asset.size,
        sha_url: sha_asset.browser_download_url.clone(),
    })
}

/// Downloads a verified release ZIP + .sha256 sidecar from GitHub and extracts it into a temp dir.
/// Returns `(temp_root_to_cleanup, extracted_bundle_dir)`.
pub fn download_and_extract_release(
    release: &ReleaseInfo,
    mut progress: impl FnMut(f32, &str),
) -> Result<(PathBuf, PathBuf), String> {
    let temp_root = std::env::temp_dir().join(format!("VITrainer-update-{}", engine::unique_id()));
    fs::create_dir_all(&temp_root).map_err(|e| format!("Could not create temp dir: {e}"))?;

    let cleanup = |root: &Path| {
        let _ = fs::remove_dir_all(root);
    };

    // 1. Download SHA-256 sidecar
    progress(0.03, &format!("Fetching SHA-256 checksum for v{}...", release.version));
    let mut sha_bytes = Vec::new();
    let sha_status = http_get(&release.sha_url, 15_000, None, |chunk| {
        if sha_bytes.len() + chunk.len() > 8192 {
            return Err("Checksum file too large.".to_string());
        }
        sha_bytes.extend_from_slice(chunk);
        Ok(())
    });
    if let Err(e) = sha_status {
        cleanup(&temp_root);
        return Err(e);
    }
    let sha_text = String::from_utf8_lossy(&sha_bytes).trim().to_string();
    let expected_hash = sha_text
        .split_whitespace()
        .next()
        .filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))
        .map(|h| h.to_ascii_lowercase())
        .ok_or_else(|| {
            cleanup(&temp_root);
            "Invalid release .sha256 checksum format.".to_string()
        })?;

    // 2. Download release ZIP with live MB progress
    let zip_path = temp_root.join(&release.zip_name);
    let mut out_file = File::create(&zip_path).map_err(|e| {
        cleanup(&temp_root);
        format!("Could not create download file: {e}")
    })?;
    let total_mb = release.zip_size as f64 / (1024.0 * 1024.0);
    let mut downloaded: u64 = 0;
    let mut last_reported: u64 = 0;

    let dl_res = http_get(&release.zip_url, 30_000, None, |chunk| {
        out_file
            .write_all(chunk)
            .map_err(|e| format!("Write failed while downloading: {e}"))?;
        downloaded += chunk.len() as u64;
        if downloaded - last_reported >= 256 * 1024 || downloaded >= release.zip_size {
            last_reported = downloaded;
            let frac = (downloaded as f32 / release.zip_size.max(1) as f32).clamp(0.0, 1.0);
            let cur_mb = downloaded as f64 / (1024.0 * 1024.0);
            progress(
                0.05 + frac * 0.50,
                &format!("Downloading VITrainer v{} ({cur_mb:.1} / {total_mb:.1} MB)...", release.version),
            );
        }
        Ok(())
    });
    drop(out_file);
    match dl_res {
        Ok(code) if (200..300).contains(&code) => {}
        Ok(code) => {
            cleanup(&temp_root);
            return Err(format!("Download failed with HTTP {code}."));
        }
        Err(e) => {
            cleanup(&temp_root);
            return Err(e);
        }
    }

    if downloaded != release.zip_size {
        cleanup(&temp_root);
        return Err("Downloaded archive size mismatch.".to_string());
    }

    // 3. Verify SHA-256
    progress(0.57, "Verifying release SHA-256 signature...");
    let actual_hash = engine::sha256_file(&zip_path).map_err(|e| {
        cleanup(&temp_root);
        format!("Could not hash downloaded archive: {e}")
    })?;
    if actual_hash != expected_hash {
        cleanup(&temp_root);
        return Err("Downloaded release SHA-256 mismatch!".to_string());
    }

    // 4. Safe extraction with zip-slip / symlink / size validation
    progress(0.60, "Extracting verified release archive...");
    let extracted = temp_root.join("release");
    fs::create_dir_all(&extracted).map_err(|e| {
        cleanup(&temp_root);
        format!("Could not create extract dir: {e}")
    })?;

    if let Err(e) = extract_verified_zip(&zip_path, &extracted, |frac| {
        progress(0.60 + frac * 0.14, "Extracting verified release archive...");
    }) {
        cleanup(&temp_root);
        return Err(e);
    }

    // Some ZIPs extract directly to root, others have a single top-level folder
    let bundle_dir = if engine::is_bundle_ready(&extracted) {
        extracted
    } else if let Some(sub) = find_nested_bundle(&extracted) {
        sub
    } else {
        cleanup(&temp_root);
        return Err("Downloaded archive is missing core VITrainer DLLs.".to_string());
    };

    Ok((temp_root, bundle_dir))
}

fn find_nested_bundle(dir: &Path) -> Option<PathBuf> {
    for entry in fs::read_dir(dir).ok()?.flatten() {
        let p = entry.path();
        if p.is_dir() && engine::is_bundle_ready(&p) {
            return Some(p);
        }
    }
    None
}

fn extract_verified_zip(
    zip_path: &Path,
    dest: &Path,
    mut on_progress: impl FnMut(f32),
) -> Result<(), String> {
    let f = File::open(zip_path).map_err(|e| format!("Open ZIP failed: {e}"))?;
    let mut archive = zip::ZipArchive::new(f).map_err(|e| format!("Invalid ZIP: {e}"))?;
    let total = archive.len();
    if total > 30_000 {
        return Err("Release archive contains too many entries.".to_string());
    }

    let mut seen = HashSet::new();
    let mut total_bytes: u64 = 0;

    for i in 0..total {
        let entry = archive.by_index(i).map_err(|e| format!("ZIP entry error: {e}"))?;
        let name = entry.name().replace('\\', "/");
        if name.is_empty()
            || name.starts_with('/')
            || name.contains(':')
            || name.split('/').any(|s| s == "..")
        {
            return Err(format!("Unsafe archive path: {name}"));
        }
        if let Some(mode) = entry.unix_mode() {
            if (mode & 0xF000) == 0xA000 {
                return Err("Archive contains a symbolic link.".to_string());
            }
        }
        total_bytes = total_bytes.saturating_add(entry.size());
        if total_bytes > 8 * 1024 * 1024 * 1024 {
            return Err("Archive expands beyond safety limit.".to_string());
        }
        if !seen.insert(name.to_lowercase()) {
            return Err(format!("Duplicate archive entry: {name}"));
        }
    }

    for i in 0..total {
        if i % 25 == 0 {
            on_progress(i as f32 / total.max(1) as f32);
        }
        let mut entry = archive.by_index(i).map_err(|e| format!("ZIP extract error: {e}"))?;
        let name = entry.name().replace('\\', "/");
        let out_path = dest.join(&name);
        if entry.is_dir() || name.ends_with('/') {
            fs::create_dir_all(&out_path).map_err(|e| format!("Create dir failed: {e}"))?;
        } else {
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent).map_err(|e| format!("Create dir failed: {e}"))?;
            }
            let mut out = File::create(&out_path).map_err(|e| format!("Create file failed: {e}"))?;
            io::copy(&mut entry, &mut out).map_err(|e| format!("Extract write failed: {e}"))?;
        }
    }
    Ok(())
}

/// Converts GitHub release Markdown body into crisp readable lines for the Changelog viewer.
pub fn format_changelog_lines(markdown: &str) -> Vec<(bool, String)> {
    let mut lines = Vec::new();
    for raw in markdown.lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            lines.push((false, String::new()));
            continue;
        }
        if let Some(h) = trimmed.strip_prefix("### ").or_else(|| trimmed.strip_prefix("## ")).or_else(|| trimmed.strip_prefix("# ")) {
            lines.push((true, clean_md_inline(h)));
        } else if let Some(b) = trimmed.strip_prefix("- ").or_else(|| trimmed.strip_prefix("* ")) {
            lines.push((false, format!("•  {}", clean_md_inline(b))));
        } else {
            lines.push((false, clean_md_inline(trimmed)));
        }
    }
    if lines.is_empty() {
        lines.push((false, "No release notes were published for this version.".to_string()));
    }
    lines
}

fn clean_md_inline(s: &str) -> String {
    let mut out = s.replace("**", "").replace("__", "").replace('`', "");
    // Strip markdown links [text](url) -> text
    while let Some(open) = out.find('[') {
        if let Some(mid) = out[open..].find("](") {
            let mid_idx = open + mid;
            if let Some(close) = out[mid_idx + 2..].find(')') {
                let close_idx = mid_idx + 2 + close;
                let label = out[open + 1..mid_idx].to_string();
                out.replace_range(open..=close_idx, &label);
                continue;
            }
        }
        break;
    }
    out
}
