//! Connected storage is one tree. Never overlay chunks from different versions.
use crate::models::{env_value, EnvMap, RunnerInstall, ViseError, ViseResult};
use crate::{mods, runners, updater};
use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use tempfile::{NamedTempFile, TempDir};
use walkdir::WalkDir;
use zip::{write::SimpleFileOptions, ZipArchive, ZipWriter};

const TITLE: &str = "7952987A";
const TREE: &str = "7952987A/saves";
const MAX_FILES: usize = 20_000;
const SCHEMA: &str = "vise.save_snapshot.v1";

pub(crate) fn check_path(path: &Path) -> ViseResult<()> {
    // Check parents first, including junctions above the configured data directory.
    for part in path
        .ancestors()
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .filter(|p| p.has_root())
    {
        if updater::is_reparse_path(part) {
            return Err(ViseError::runner(format!(
                "Refusing reparse point or inaccessible path: {}",
                part.display()
            )));
        }
    }
    if !path.is_absolute() {
        return Err(ViseError::runner("An absolute path is required."));
    }
    Ok(())
}

pub(crate) fn guard(i: &RunnerInstall) -> ViseResult<()> {
    check_path(&i.runner_dir)?;
    if let Some(name) = updater::find_running_runner_processes(&i.runner_dir)
        .into_iter()
        .find(|n| {
            let n = n.to_ascii_lowercase();
            (n.starts_with("victory") && n.ends_with(".exe"))
                || matches!(
                    n.as_str(),
                    "larp.exe"
                        | "hustler.exe"
                        | "darner.exe"
                        | "darner-native.exe"
                        | "vesper.exe"
                        | "revictory.exe"
                        | "game_scarlett_master.exe"
                )
                || i.runner_exe
                    .as_deref()
                    .and_then(Path::file_name)
                    .is_some_and(|p| p.to_string_lossy().eq_ignore_ascii_case(&n))
        })
    {
        return Err(ViseError::runner(format!(
            "Close {name} before managing saves or profiles."
        )));
    }
    Ok(())
}

pub(crate) fn resolve_save_root(
    i: &RunnerInstall,
    env: Option<&EnvMap>,
) -> ViseResult<Option<PathBuf>> {
    let dir = &i.runner_dir;
    check_path(dir)?;
    if let Some(p) = &i.launcher_dir {
        check_path(p)?;
    }
    let local = env_value(env, "LOCALAPPDATA").map(PathBuf::from);
    if let Some(p) = &local {
        check_path(p)?;
    }
    if i.detected_by == "standalone-saves" {
        let root = dir.join("data");
        check_path(&root.join(TREE))?;
        return Ok(Some(root));
    }
    let family = format!(
        "{} {} {} {}",
        i.launcher,
        i.label,
        dir.file_name().unwrap_or_default().to_string_lossy(),
        i.runner_exe
            .as_deref()
            .and_then(Path::file_name)
            .unwrap_or_default()
            .to_string_lossy()
    )
    .to_lowercase();
    let mut candidates = Vec::new();
    let configured = runners::configured_data_dir(i, env);
    if let Some(p) = &configured {
        candidates.push(p.clone());
    }
    let mut fresh = None;
    let mut fallback = configured.clone();
    let probe_only = family.contains("kelvaroq") || family.contains("coroq");
    if configured.is_none() || family.contains("larpslop") {
        candidates.push(dir.join("data"));
        fallback.get_or_insert_with(|| dir.join("data"));
        if let Some(p) = dir.parent() {
            candidates.push(p.join("data"));
        }
        if let Some(base) = local {
            if family.contains("coroq") {
                let root = base.join("Coroq");
                check_path(&root)?;
                if root.is_dir() {
                    for entry in WalkDir::new(root)
                        .max_depth(6)
                        .follow_links(false)
                        .into_iter()
                        .take(2000)
                    {
                        let entry = entry.map_err(io::Error::from)?;
                        if updater::is_reparse_path(entry.path()) {
                            return Err(ViseError::runner("Reparse point in Coroq data."));
                        }
                        if entry.file_name() == TITLE {
                            candidates.push(entry.path().parent().unwrap().to_owned());
                        }
                    }
                }
            } else if family.contains("kelvaroq") {
                candidates.extend([base.join("Kelvaroq"), base.join("Kelvaroq/data")]);
            } else if family.contains("darner") {
                fallback = Some(base.join("darner/data"));
                candidates.push(base.join("darner/data"));
            } else if family.contains("hustler") || family.contains("anachronic") {
                fallback = Some(base.join("Hustler/data"));
                candidates.push(base.join("Hustler/data"));
            } else if family.contains("larp") || family.contains("lmb") {
                if family.contains("larpslop") {
                    candidates.push(base.join("larpslop/data"));
                }
                fallback = Some(base.join("larp/data"));
                candidates.push(base.join("larp/data"));
            }
        }
    }
    for p in candidates {
        check_path(&p.join(TREE))?;
        if p.join(TITLE).is_dir() {
            return Ok(Some(p));
        }
        if p.is_dir() && !probe_only {
            fresh.get_or_insert(p);
        }
    }
    Ok(fresh.or(fallback.filter(|_| !probe_only)))
}

pub(crate) fn slug(name: &str) -> String {
    let raw: String = name
        .to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-")
        .chars()
        .take(40)
        .collect();
    let s = raw.trim_matches('-');
    if s.is_empty() || mods::validate_archive_parts(s).is_err() {
        "untitled".into()
    } else {
        s.into()
    }
}

pub(crate) fn unique_id(root: &Path, base: &str, ext: &str) -> ViseResult<String> {
    check_path(root)?;
    for n in 1..=10000 {
        let suffix = if n == 1 {
            String::new()
        } else {
            format!("-{n}")
        };
        let limit = if ext.is_empty() { 57 } else { 40 };
        let id = format!("{}{suffix}", &base[..base.len().min(limit - suffix.len())]);
        let path = root.join(format!("{id}{ext}"));
        check_path(&path)?;
        if !path.try_exists()? {
            return Ok(id);
        }
    }
    Err(ViseError::runner("Too many items with this name."))
}

pub(crate) fn atomic_write(
    path: &Path,
    write: impl FnOnce(&mut File) -> ViseResult<()>,
) -> ViseResult<()> {
    check_path(path)?;
    let parent = path
        .parent()
        .ok_or_else(|| ViseError::runner("Invalid destination."))?;
    let mut tmp = NamedTempFile::new_in(parent)?;
    write(tmp.as_file_mut())?;
    tmp.as_file().sync_all()?;
    tmp.persist(path).map_err(|e| e.error)?;
    Ok(())
}

#[derive(Serialize)]
struct Slot {
    id: String,
    container: String,
    is_story_slot: bool,
    size: u64,
    name: String,
    label: String,
    modified: String,
    bytes: u64,
    file_count: usize,
}

#[derive(Default)]
struct Tree {
    root: PathBuf,
    files: BTreeMap<PathBuf, u64>,
    directories: Vec<PathBuf>,
    scids: BTreeSet<String>,
    accounts: BTreeSet<String>,
    slots: BTreeMap<String, Slot>,
}

fn label(name: &str) -> String {
    match name {
        "SettingsProfileSettings" => "Settings".into(),
        "SARC0015" => "Autosave".into(),
        _ => match name
            .strip_prefix("SARC")
            .filter(|n| n.len() == 4)
            .and_then(|s| s.parse::<u8>().ok())
        {
            Some(n @ 0..=14) => format!("Slot {}", n + 1),
            _ => name.into(),
        },
    }
}

fn invalid() -> ViseError {
    ViseError::runner("Expected saves/<SCID>/<XUID>/<container>~<hash>/vN/<chunk>.")
}

impl Tree {
    fn read(root: PathBuf) -> ViseResult<Self> {
        check_path(&root)?;
        let mut tree = Self {
            root,
            ..Default::default()
        };
        if !tree.root.try_exists()? {
            return Ok(tree);
        }
        if !tree.root.is_dir() {
            return Err(invalid());
        }
        for entry in WalkDir::new(&tree.root).min_depth(1).follow_links(false) {
            let entry = entry.map_err(io::Error::from)?;
            let path = entry.path();
            if updater::is_reparse_path(path) {
                return Err(ViseError::runner(format!(
                    "Reparse point in saves: {}",
                    path.display()
                )));
            }
            let rel = path.strip_prefix(&tree.root).map_err(|_| invalid())?;
            let parts: Vec<_> = rel
                .iter()
                .map(|p| p.to_str().ok_or_else(invalid))
                .collect::<ViseResult<_>>()?;
            let depth = parts.len();
            if !(entry.file_type().is_dir() && depth <= 4
                || entry.file_type().is_file() && depth == 5)
            {
                return Err(invalid());
            }
            if depth < 5 {
                tree.directories.push(rel.to_owned());
            }
            if depth == 1 {
                tree.scids.insert(parts[0].into());
            } else if depth == 2 {
                tree.accounts.insert(format!("{}/{}", parts[0], parts[1]));
            }
            if depth < 3 {
                continue;
            }
            let (name, hash) = parts[2].split_once('~').ok_or_else(invalid)?;
            if name.is_empty() || hash.is_empty() {
                return Err(invalid());
            }
            // The same container can occur under several accounts.
            let id = parts[..3].join("/");
            let slot = tree.slots.entry(id.clone()).or_insert_with(|| Slot {
                id,
                container: parts[2].into(),
                is_story_slot: name
                    .strip_prefix("SARC")
                    .is_some_and(|n| n.len() == 4 && n.parse::<u8>().is_ok_and(|n| n <= 15)),
                size: 0,
                name: name.into(),
                label: label(name),
                modified: String::new(),
                bytes: 0,
                file_count: 0,
            });
            if depth == 4
                && parts[3]
                    .strip_prefix('v')
                    .and_then(|s| s.parse::<u64>().ok())
                    .is_none()
            {
                return Err(invalid());
            }
            if depth == 5 {
                if tree.files.len() >= MAX_FILES {
                    return Err(ViseError::runner("Save tree exceeds 20,000 files."));
                }
                // Directory timestamps change when we stage a transfer or deletion.
                // Use the newest chunk so untouched slots retain their save time.
                let meta = entry.metadata().map_err(io::Error::from)?;
                let date: DateTime<Utc> = meta.modified()?.into();
                let modified = date.to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
                if modified > slot.modified {
                    slot.modified = modified;
                }
                let bytes = meta.len();
                slot.size += bytes;
                slot.bytes += bytes;
                slot.file_count += 1;
                tree.files.insert(rel.into(), bytes);
            }
        }
        Ok(tree)
    }

    fn slot_count(&self) -> usize {
        self.slots
            .values()
            .filter(|s| s.is_story_slot && s.file_count > 0)
            .count()
    }

    fn summary(&self) -> Vec<&str> {
        self.slots.values().map(|s| s.label.as_str()).collect()
    }

    fn compatible(&self, target: &Tree) -> ViseResult<()> {
        if !target.scids.is_empty() && self.scids != target.scids {
            return Err(ViseError::runner(format!(
                "SCID mismatch. Source {:?}, destination {:?}.",
                self.scids, target.scids
            )));
        }
        if !target.accounts.is_empty() && self.accounts != target.accounts {
            return Err(ViseError::runner(format!(
                "SCID/XUID mismatch. Source {:?}, destination {:?}.",
                self.accounts, target.accounts
            )));
        }
        Ok(())
    }

    fn digest(&self) -> String {
        let mut hash = Sha256::new();
        for (p, size) in &self.files {
            hash.update(p.to_string_lossy().replace('\\', "/"));
            hash.update([0]);
            hash.update(size.to_le_bytes());
        }
        hex::encode(hash.finalize())
    }

    // v1 snapshots only hashed paths and lengths. Also verify the actual
    // chunks for new backups, without invalidating old profile links.
    fn content_digest(&self, root: &Path) -> ViseResult<String> {
        let mut hash = Sha256::new();
        hash.update(self.digest());
        for (rel, size) in &self.files {
            let path = root.join(rel);
            check_path(&path)?;
            if io::copy(&mut File::open(path)?, &mut hash)? != *size {
                return Err(ViseError::runner("Save changed while verifying backup."));
            }
        }
        Ok(hex::encode(hash.finalize()))
    }

    fn copy_into(&self, dst: &Path) -> ViseResult<()> {
        fs::create_dir_all(dst)?;
        for dir in &self.directories {
            fs::create_dir_all(dst.join(dir))?;
        }
        for (rel, size) in &self.files {
            let src = self.root.join(rel);
            check_path(&src)?;
            let out = dst.join(rel);
            if fs::copy(src, out)? != *size {
                return Err(ViseError::runner("Save changed during copy."));
            }
        }
        Ok(())
    }
}

fn validate_snapshot_id(id: &str) -> ViseResult<()> {
    if id.len() < 18
        || id.len() > 57
        || !id.is_ascii()
        || !id[17..]
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        || !id[..17].bytes().enumerate().all(|(n, c)| match n {
            8 => c == b'T',
            15 => c == b'Z',
            16 => c == b'-',
            _ => c.is_ascii_digit(),
        })
    {
        return Err(ViseError::runner("Invalid snapshot id."));
    }
    Ok(())
}

// Standalone entries are local to save operations. They can never become launch targets.
pub fn add_standalone(installs: &mut Vec<RunnerInstall>, env: Option<&EnvMap>) {
    let Some(local) = env_value(env, "LOCALAPPDATA") else {
        return;
    };
    for (folder, label) in [
        ("VIctoryBogdy", "VIctory/Bogdy"),
        ("Hustler", "Hustler"),
        ("HustlerAMD", "Hustler AMD"),
        ("larp", "Larp"),
        ("darner", "Darner"),
        ("ReVIctory", "ReVIctory"),
        ("Vesper", "Vesper"),
    ] {
        let runner_dir = Path::new(&local).join(folder);
        let tree = runner_dir.join("data").join(TREE);
        if check_path(&tree).is_ok() && tree.is_dir() {
            installs.push(RunnerInstall {
                id: format!("standalone-{}", folder.to_ascii_lowercase()),
                label: label.into(),
                launcher: folder.into(),
                runner_dir,
                detected_by: "standalone-saves".into(),
                ..Default::default()
            });
        }
    }
}

pub struct Vault {
    pub base: PathBuf,
}

fn valid_name(name: &str) -> ViseResult<&str> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 120 || name.chars().any(char::is_control) {
        return Err(ViseError::runner(
            "Enter a backup name of 1–120 characters.",
        ));
    }
    Ok(name)
}

fn directories(dir: &Path) -> ViseResult<Vec<String>> {
    check_path(dir)?;
    let mut names = Vec::new();
    if dir.try_exists()? {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.starts_with('.') && entry.file_type()?.is_dir() {
                names.push(name);
            }
        }
    }
    Ok(names)
}

impl Vault {
    fn root(&self) -> PathBuf {
        self.base.join("save-vault")
    }

    fn legacy(&self) -> PathBuf {
        self.base.join("save-snapshots")
    }

    // Old snapshot ids were unique only within a runner. Qualify them in the
    // shared index, leaving old profiles and the original on-disk ids intact.
    fn locate(&self, key: &str, owner: Option<&str>) -> ViseResult<(PathBuf, Value)> {
        let (legacy, id) = match key.strip_prefix("legacy:") {
            Some(rest) => {
                let (source, id) = rest.split_once(':').ok_or_else(invalid)?;
                (Some(source), id)
            }
            None => (None, key),
        };
        validate_snapshot_id(id)?;
        let mut dir = self.root().join(id);
        if let Some(source) = legacy {
            dir = self.legacy_path(source, id)?;
        } else {
            check_path(&dir)?;
            if !dir.try_exists()? {
                if let Some(source) = owner {
                    let candidate = self.legacy_path(source, id)?;
                    if candidate.try_exists()? {
                        return self.locate(&format!("legacy:{source}:{id}"), None);
                    }
                }
                let mut found = None;
                for source in directories(&self.legacy())? {
                    let path = self.legacy_path(&source, id)?;
                    if path.try_exists()? && found.replace(source).is_some() {
                        return Err(ViseError::runner(
                            "Ambiguous legacy backup. Choose it from the vault.",
                        ));
                    }
                }
                let source =
                    found.ok_or_else(|| ViseError::runner("Save backup no longer exists."))?;
                return self.locate(&format!("legacy:{source}:{id}"), None);
            }
        }
        let path = dir.join("manifest.json");
        check_path(&path)?;
        if fs::metadata(&path)?.len() > crate::library::MAX_JSON {
            return Err(invalid());
        }
        let m: Value = serde_json::from_slice(&fs::read(path)?)?;
        if m["schema"] != SCHEMA || m["id"] != id || legacy.is_some_and(|v| m["install_id"] != v) {
            return Err(ViseError::runner("Invalid snapshot manifest."));
        }
        Ok((dir, m))
    }

    fn legacy_path(&self, source: &str, id: &str) -> ViseResult<PathBuf> {
        if source.contains(['/', '\\']) || mods::validate_archive_parts(source)?.len() != 1 {
            return Err(invalid());
        }
        let path = self.legacy().join(source).join(id);
        check_path(&path)?;
        Ok(path)
    }

    fn snapshot(&self, key: &str, owner: Option<&str>) -> ViseResult<Tree> {
        let (dir, m) = self.locate(key, owner)?;
        let tree = Tree::read(dir.join(TREE))?;
        if !tree.root.is_dir()
            || m["sha256"] != tree.digest()
            || (!m["content_sha256"].is_null()
                && m["content_sha256"] != tree.content_digest(&tree.root)?)
        {
            return Err(ViseError::runner("Incomplete or modified save snapshot."));
        }
        Ok(tree)
    }

    fn entry(&self, key: &str) -> ViseResult<Value> {
        let (dir, mut m) = self.locate(key, None)?;
        if key.starts_with("legacy:") {
            let tree = Tree::read(dir.join(TREE))?;
            m["id"] = json!(key);
            m["source_install_id"] = m["install_id"].clone();
            m["source_label"] = m["launcher"].clone();
            m["slot_count"] = json!(tree.slot_count());
            m["slots_summary"] = json!(tree.summary());
            m["total_bytes"] = m["bytes"].clone();
            m["is_safety_backup"] = json!(key
                .rsplit_once(':')
                .is_some_and(|(_, id)| id[17..].starts_with("pre-restore-")
                    || id[17..].starts_with("pre-copy-")));
        }
        Ok(m)
    }

    fn list(&self, warnings: &mut Vec<String>) -> Vec<Value> {
        let mut folders = |path: &Path| {
            directories(path).unwrap_or_else(|err| {
                warnings.push(err.to_string());
                vec![]
            })
        };
        let mut keys = folders(&self.root());
        for source in folders(&self.legacy()) {
            for id in folders(&self.legacy().join(&source)) {
                keys.push(format!("legacy:{source}:{id}"));
            }
        }
        let mut entries = Vec::new();
        for key in keys {
            match self.entry(&key) {
                Ok(entry) => entries.push(entry),
                Err(err) => warnings.push(format!("{key} — {err}")),
            }
        }
        entries.sort_by(|a, b| b["created_at"].as_str().cmp(&a["created_at"].as_str()));
        entries
    }

    pub fn all_saves(
        &self,
        installs: &[RunnerInstall],
        active: Option<&str>,
        env: Option<&EnvMap>,
    ) -> Value {
        let mut seen = BTreeSet::new();
        let mut builds = Vec::new();
        let mut warnings = Vec::new();
        let mut ordered: Vec<_> = installs.iter().collect();
        ordered.sort_by_key(|i| Some(i.id.as_str()) != active);
        for i in ordered {
            let mut build = json!({
                "install_id": i.id,"label":i.label,"launcher":i.launcher,
                "is_active":Some(i.id.as_str()) == active, "root":null, "open_path":null,
                "has_saves":false,"slot_count":0,"total_bytes":0,"newest_mtime":null,"slots":[]
            });
            let root = match resolve_save_root(i, env) {
                Ok(Some(root)) => root,
                result => {
                    build["error"] =
                        json!(result.err().map(|e| e.to_string()).unwrap_or_else(|| {
                            "Launch this build once to locate its save folder.".into()
                        }));
                    builds.push(build);
                    continue;
                }
            };
            if !seen.insert(runners::norm_path_key(&root)) {
                continue;
            }
            build["root"] = json!(root);
            let path = root.join(TREE);
            if path.is_dir() {
                build["open_path"] = json!(path);
            } else if root.is_dir() {
                build["open_path"] = json!(root);
            }
            match Tree::read(path) {
                Ok(tree) => {
                    build["has_saves"] = json!(!tree.files.is_empty());
                    build["slot_count"] = json!(tree.slot_count());
                    build["total_bytes"] = json!(tree.files.values().sum::<u64>());
                    build["newest_mtime"] = json!(tree
                        .slots
                        .values()
                        .map(|s| &s.modified)
                        .filter(|s| !s.is_empty())
                        .max());
                    build["slots"] = json!(tree.slots.values().collect::<Vec<_>>());
                }
                Err(err) => build["error"] = json!(err.to_string()),
            }
            builds.push(build);
        }
        builds.sort_by_key(|b| (b["is_active"] != true, b["has_saves"] != true));
        let vault = self.list(&mut warnings);
        json!({"builds":builds,"vault":vault,"warnings":warnings})
    }

    fn save_tree(
        &self,
        tree: &Tree,
        name: &str,
        source: Option<&RunnerInstall>,
        safety: bool,
    ) -> ViseResult<String> {
        let now = Utc::now();
        let stamp = now.format("%Y%m%dT%H%M%SZ").to_string();
        let name = if name.trim().is_empty() {
            &stamp
        } else {
            valid_name(name)?
        };
        let dir = self.root();
        let id = unique_id(
            &dir,
            &format!("{stamp}-{:09}-{}", now.timestamp_subsec_nanos(), slug(name)),
            "",
        )?;
        fs::create_dir_all(&dir)?;
        let tmp = tempfile::tempdir_in(&dir)?;
        tree.copy_into(&tmp.path().join(TREE))?;
        let content_digest = tree.content_digest(&tmp.path().join(TREE))?;
        let (install, label) = source
            .map(|i| (i.id.as_str(), i.label.as_str()))
            .unwrap_or(("zip", "Imported ZIP"));
        let bytes = tree.files.values().sum::<u64>();
        let manifest = json!({
            "schema":SCHEMA, "id":id, "name":name, "created_at":now.to_rfc3339_opts(chrono::SecondsFormat::Millis,true),
            "install_id":install, "source_install_id":install, "launcher":label, "source_label":label,
            "file_count":tree.files.len(),"bytes":bytes,"total_bytes":bytes,"sha256":tree.digest(), "content_sha256":content_digest,
            "is_safety_backup":safety,"slot_count":tree.slot_count(),"slots_summary":tree.summary()
        });
        fs::write(
            tmp.path().join("manifest.json"),
            serde_json::to_vec_pretty(&manifest)?,
        )?;
        fs::rename(tmp.path(), dir.join(&id))?;
        Ok(id)
    }

    pub fn import_zip(&self, path: &Path, name: &str) -> ViseResult<String> {
        let (_tmp, tree, _) = unpack(path, false)?;
        self.save_tree(&tree, name, None, false)
    }

    pub fn rename(&self, id: &str, name: &str) -> ViseResult<()> {
        let (dir, mut m) = self.locate(id, None)?;
        m["name"] = json!(valid_name(name)?);
        atomic_write(&dir.join("manifest.json"), |f| {
            Ok(serde_json::to_writer_pretty(f, &m)?)
        })
    }

    pub fn delete(&self, id: &str, owner: Option<&str>) -> ViseResult<()> {
        let (path, _) = self.locate(id, owner)?;
        self.snapshot(id, owner)?;
        for entry in WalkDir::new(&path) {
            if updater::is_reparse_path(entry.map_err(io::Error::from)?.path()) {
                return Err(invalid());
            }
        }
        fs::remove_dir_all(path)?;
        Ok(())
    }

    pub fn export(&self, id: &str, dest: &Path) -> ViseResult<()> {
        export_zip(&self.snapshot(id, None)?, dest, None)
    }
}

fn export_zip(tree: &Tree, dest: &Path, profile: Option<&[u8]>) -> ViseResult<()> {
    if tree.files.is_empty() {
        return Err(ViseError::runner("There are no saves to export."));
    }
    atomic_write(dest, |file| {
        let mut zip = ZipWriter::new(file);
        let options =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        let prefix = if let Some(bytes) = profile {
            zip.start_file("profile.json", options)
                .map_err(io::Error::from)?;
            zip.write_all(bytes)?;
            TREE
        } else {
            "saves"
        };
        for rel in tree.files.keys() {
            let path = tree.root.join(rel);
            check_path(&path)?;
            zip.start_file(
                format!("{prefix}/{}", rel.to_string_lossy().replace('\\', "/")),
                options,
            )
            .map_err(io::Error::from)?;
            io::copy(&mut File::open(path)?, &mut zip)?;
        }
        zip.finish().map_err(io::Error::from)?;
        Ok(())
    })
}

pub(crate) struct Saves<'a> {
    pub install: &'a RunnerInstall,
    pub installs: &'a [RunnerInstall],
    pub vault: &'a Vault,
    pub env: Option<&'a EnvMap>,
}

impl Saves<'_> {
    pub fn directory(&self, kind: &str) -> ViseResult<PathBuf> {
        if mods::validate_archive_parts(&self.install.id)?.len() != 1
            || self.install.id.contains(['/', '\\'])
        {
            return Err(invalid());
        }
        let dir = self.vault.base.join(kind).join(&self.install.id);
        check_path(&dir)?;
        Ok(dir)
    }

    fn guard_root(&self, root: &Path) -> ViseResult<()> {
        guard(self.install)?;
        for other in self.installs.iter().filter(|i| i.id != self.install.id) {
            if let Ok(Some(path)) = resolve_save_root(other, self.env) {
                if runners::same_path(&path.join(TREE), root) {
                    guard(other)?;
                }
            }
        }
        Ok(())
    }

    fn live(&self) -> ViseResult<Tree> {
        let root = resolve_save_root(self.install, self.env)?
            .ok_or_else(|| ViseError::runner("No save folder for this runner."))?
            .join(TREE);
        self.guard_root(&root)?;
        Tree::read(root)
    }

    pub fn list_slots(&self) -> ViseResult<Value> {
        let root = resolve_save_root(self.install, self.env)?;
        let mut slots = Vec::new();
        let mut open = root.clone();
        if let Some(dir) = &root {
            let tree = Tree::read(dir.join(TREE))?;
            if tree.root.is_dir() {
                open = Some(tree.root);
            }
            slots = tree.slots.into_values().collect();
        }
        let mut warnings = Vec::new();
        let mut snapshots = self.vault.list(&mut warnings);
        snapshots.retain(|m| m["install_id"] == self.install.id);
        for m in &mut snapshots {
            if let Some(id) = m["id"]
                .as_str()
                .and_then(|s| s.strip_prefix(&format!("legacy:{}:", self.install.id)))
            {
                m["id"] = json!(id);
            }
        }
        Ok(
            json!({"root":root,"open_path":open,"slots":slots,"snapshots":snapshots,"warnings":warnings}),
        )
    }

    pub fn backup(&self, name: &str) -> ViseResult<String> {
        let tree = self.live()?;
        if tree.files.is_empty() {
            return Err(ViseError::runner("There are no saves to back up yet."));
        }
        self.vault.save_tree(&tree, name, Some(self.install), false)
    }

    fn safety(&self, dst: &Tree, action: &str) -> ViseResult<String> {
        let name = format!("pre-{action}-{}", Utc::now().format("%Y%m%dT%H%M%SZ"));
        self.vault.save_tree(dst, &name, Some(self.install), true)
    }

    pub fn delete_live(&self, container: Option<&str>) -> ViseResult<String> {
        let mut tree = self.live()?;
        if tree.files.is_empty() {
            return Err(ViseError::runner("No live saves to delete."));
        }
        // Only use a path from the validated inventory, never one supplied by IPC.
        let selected = if let Some(key) = container {
            let mut matches = tree
                .slots
                .values()
                .filter(|s| s.id == key || s.container == key);
            let slot = matches
                .next()
                .ok_or_else(|| ViseError::runner("Save container no longer exists."))?;
            if matches.next().is_some() {
                return Err(ViseError::runner(
                    "Choose a specific account's save container.",
                ));
            }
            Some(PathBuf::from(&slot.id))
        } else {
            None
        };
        let id = self.safety(&tree, "delete")?;
        if let Some(path) = selected {
            tree.files.retain(|p, _| !p.starts_with(&path));
            tree.directories.retain(|p| !p.starts_with(&path));
        } else {
            tree.files.clear();
            tree.directories.retain(|p| p.components().count() <= 2);
        }
        self.swap(&tree, &tree.root, Some(&id), None)?;
        Ok(id)
    }

    fn replace(
        &self,
        src: &Tree,
        action: &str,
        source: Option<&Saves>,
    ) -> ViseResult<Option<String>> {
        let dst = self.live()?;
        if src.files.is_empty() {
            return Err(ViseError::runner("No save files to transfer."));
        }
        src.compatible(&dst)?;
        if runners::same_path(&src.root, &dst.root) {
            return Err(ViseError::runner(
                "These runners share the same save folder.",
            ));
        }
        let id = if dst.files.is_empty() {
            None
        } else {
            Some(self.safety(&dst, action)?)
        };
        self.swap(src, &dst.root, id.as_deref(), source)?;
        Ok(id)
    }

    fn swap(
        &self,
        src: &Tree,
        root: &Path,
        safety: Option<&str>,
        source: Option<&Saves>,
    ) -> ViseResult<()> {
        let swap = || -> ViseResult<()> {
            let parent = root.parent().ok_or_else(invalid)?;
            fs::create_dir_all(parent)?;
            let stage = tempfile::tempdir_in(parent)?;
            let new = stage.path().join("new");
            let old = stage.path().join("old");
            src.copy_into(&new)?;
            if let Some(store) = source {
                store.guard_root(&src.root)?;
            }
            self.guard_root(root)?;
            // A newly created container (or game start during staging) must
            // never silently replace data that did not make it into the backup.
            let current = Tree::read(root.to_owned())?;
            if let Some(id) = safety {
                let (_, manifest) = self.vault.locate(id, None)?;
                if manifest["content_sha256"] != current.content_digest(root)? {
                    return Err(ViseError::runner(
                        "Live saves changed during transfer. Rescan and try again.",
                    ));
                }
            } else if !current.files.is_empty() {
                return Err(ViseError::runner(
                    "New saves appeared during transfer. Rescan and try again.",
                ));
            }
            let existed = root.try_exists()?;
            if existed {
                fs::rename(root, &old)?;
            }
            if let Err(err) = fs::rename(new, root) {
                if existed && fs::rename(&old, root).is_err() {
                    return Err(ViseError::runner(format!(
                        "{err}. Original retained at {}",
                        stage.keep().display()
                    )));
                }
                return Err(err.into());
            }
            Ok(())
        };
        swap().map_err(|err| match safety {
            Some(id) => ViseError::runner(format!("{err} Safety snapshot: {id}")),
            None => err,
        })
    }

    fn snapshot(&self, id: &str) -> ViseResult<Tree> {
        self.vault.snapshot(id, Some(&self.install.id))
    }

    pub fn check_snapshot(&self, id: &str) -> ViseResult<()> {
        if self.snapshot(id)?.files.is_empty() {
            return Err(invalid());
        }
        Ok(())
    }

    pub fn check_restore(&self, id: &str) -> ViseResult<()> {
        let src = self.snapshot(id)?;
        if src.files.is_empty() {
            return Err(invalid());
        }
        src.compatible(&self.live()?)
    }

    pub fn restore(&self, id: &str) -> ViseResult<Option<String>> {
        self.replace(&self.snapshot(id)?, "restore", None)
    }

    pub fn copy_to(&self, dst: &Saves) -> ViseResult<Option<String>> {
        dst.replace(&self.live()?, "copy", Some(self))
    }

    pub fn export_zip(&self, id: &str, dest: &Path, profile: Option<&[u8]>) -> ViseResult<()> {
        let tree = if id == "live" || id.is_empty() {
            self.live()?
        } else {
            self.snapshot(id)?
        };
        export_zip(&tree, dest, profile)
    }

    pub fn import_zip(&self, path: &Path) -> ViseResult<Option<String>> {
        guard(self.install)?;
        let (_tmp, tree, _) = unpack(path, false)?;
        self.replace(&tree, "restore", None)
    }

    pub fn import_linked(
        &self,
        path: &Path,
        validate: impl FnOnce(&[u8]) -> ViseResult<String>,
    ) -> ViseResult<String> {
        let (_tmp, tree, bytes) = unpack(path, true)?;
        let name = validate(&bytes)?;
        self.vault
            .save_tree(&tree, &name, Some(self.install), false)
    }
}

// Normalize only the two accepted prefixes. A profile archive is staged and
// linked to a new local snapshot, never restored merely by importing it.
fn unpack(path: &Path, profile: bool) -> ViseResult<(TempDir, Tree, Vec<u8>)> {
    check_path(path)?;
    let mut zip = ZipArchive::new(File::open(path)?).map_err(io::Error::from)?;
    if zip.len() > mods::MAX_MOD_ARCHIVE_ENTRIES {
        return Err(invalid());
    }
    let tmp = tempfile::tempdir()?;
    let root = tmp.path().join("saves");
    let mut total = 0u64;
    let mut json = Vec::new();
    for n in 0..zip.len() {
        let file = zip.by_index(n).map_err(io::Error::from)?;
        let len = file.size();
        total = total.checked_add(len).ok_or_else(invalid)?;
        if total > mods::MAX_MOD_ARCHIVE_BYTES
            || mods::exceeds_compression_ratio(len, file.compressed_size())
            || file.unix_mode().is_some_and(|m| m & 0o170000 == 0o120000)
        {
            return Err(invalid());
        }
        let name = file.name();
        // The validator rejects '~' for mods. Saves require it between name and hash.
        mods::validate_archive_parts(&name.replace('~', "_"))?;
        if file.is_dir() {
            continue;
        }
        if profile && name == "profile.json" && json.is_empty() && len <= crate::library::MAX_JSON {
            file.take(len + 1).read_to_end(&mut json)?;
            if json.len() as u64 != len {
                return Err(invalid());
            }
            continue;
        }
        let rel = name
            .strip_prefix("7952987A/saves/")
            .or_else(|| name.strip_prefix("saves/"))
            .ok_or_else(invalid)?;
        let parts: Vec<_> = rel.split('/').collect();
        if parts.len() != 5 || parts.iter().any(|s| s.is_empty() || *s == ".") {
            return Err(invalid());
        }
        if !matches!(parts[4], "manifest" | "blobs")
            && !parts[4].bytes().all(|b| b.is_ascii_digit())
        {
            return Err(invalid());
        }
        let out = root.join(rel);
        fs::create_dir_all(out.parent().unwrap())?;
        if io::copy(&mut file.take(len + 1), &mut File::create_new(out)?)? != len {
            return Err(invalid());
        }
    }
    let tree = Tree::read(root)?;
    if tree.files.is_empty() || profile && json.is_empty() {
        return Err(invalid());
    }
    Ok((tmp, tree, json))
}
