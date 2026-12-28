//! Per-install profiles store choices, never mod payloads.
use crate::ini_edit::IniDocument;
use crate::models::{ViseError, ViseResult};
use crate::saves::{self, atomic_write, check_path, Saves};
use crate::{hub, mods, presets};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

const SCHEMA: &str = "vise.mod_profile.v1";
pub const MAX_JSON: u64 = 8 * 1024 * 1024;
type Choices = BTreeMap<String, bool>;

#[derive(Serialize, Deserialize)]
struct Asset {
    kind: String,
    rel: String,
    enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    package: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct Profile {
    schema: String,
    id: String,
    name: String,
    created_at: String,
    #[serde(default)]
    plugins: Choices,
    #[serde(default)]
    scripts: Choices,
    #[serde(default)]
    assets: Vec<Asset>,
    #[serde(default)]
    packages: Choices,
    #[serde(default)]
    presets: Choices,
    #[serde(default)]
    ini: BTreeMap<String, String>,
    save_snapshot_id: Option<String>,
    #[serde(default)]
    hub_slugs: Vec<String>,
}

fn name(s: &str) -> ViseResult<String> {
    if s.trim().is_empty() || s.chars().count() > 120 || s.chars().any(char::is_control) {
        return Err(ViseError::runner(
            "Enter a profile name of 1–120 characters.",
        ));
    }
    Ok(s.trim().into())
}

fn read(path: &Path) -> ViseResult<Vec<u8>> {
    check_path(path)?;
    if fs::metadata(path)?.len() > MAX_JSON {
        return Err(ViseError::runner("Profile is too large."));
    }
    Ok(fs::read(path)?)
}

pub fn collection(path: &Path) -> ViseResult<Vec<String>> {
    #[derive(Deserialize)]
    struct Collection {
        schema: String,
        slugs: Vec<String>,
    }
    let c: Collection = serde_json::from_slice(&read(path)?)?;
    if c.schema != "vise.hub_collection.v1" || c.slugs.is_empty() {
        return Err(ViseError::runner(
            "Expected a Hub collection with a list of slugs.",
        ));
    }
    c.slugs.iter().map(|s| hub::validate_slug(s)).collect()
}

impl Profile {
    fn parse(bytes: &[u8]) -> ViseResult<Self> {
        let p: Self = serde_json::from_slice(bytes)?;
        if p.schema != SCHEMA {
            return Err(ViseError::runner("Unsupported profile schema."));
        }
        name(&p.name)?;
        Ok(p)
    }

    fn summary(&self) -> Value {
        json!({"id":self.id,"name":self.name,"save_snapshot_id":self.save_snapshot_id,"has_save":self.save_snapshot_id.is_some(),"has_ini":!self.ini.is_empty(),
            "counts":[self.plugins.len(),self.scripts.len(),self.assets.len()+self.packages.len(),self.presets.len()],"hub_slugs":self.hub_slugs})
    }

    fn capture(dir: &Path, title: &str, include_ini: bool) -> ViseResult<Self> {
        let mut p = Self {
            schema: SCHEMA.into(),
            id: String::new(),
            name: name(title)?,
            created_at: Utc::now().to_rfc3339(),
            plugins: mods::list_plugins(dir)
                .into_iter()
                .map(|v| (v.name, v.enabled))
                .collect(),
            scripts: mods::list_scripts(dir)
                .into_iter()
                .filter(|v| !v.is_module)
                .map(|v| (v.name, v.enabled))
                .collect(),
            assets: vec![],
            packages: Choices::new(),
            presets: presets::list_presets(dir)?
                .into_iter()
                .map(|v| (v.id, v.enabled))
                .collect(),
            ini: BTreeMap::new(),
            save_snapshot_id: None,
            hub_slugs: hub::load_installed_hub_mods(dir).into_keys().collect(),
        };
        for a in mods::list_assets(dir).into_iter().filter(|v| v.toggleable) {
            if a.category == "package" {
                p.packages.insert(a.relative.clone(), a.enabled);
                let info = mods::inspect_package_contents(&a.path, a.enabled);
                for child in info["children"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|c| c["toggleable"] == true)
                {
                    p.assets.push(Asset {
                        package: Some(a.relative.clone()),
                        kind: child["sub_category"].as_str().unwrap_or_default().into(),
                        rel: child["relative"].as_str().unwrap_or_default().into(),
                        enabled: child["enabled"] == true,
                    });
                }
            } else {
                p.assets.push(Asset {
                    kind: if a.detail == "mods/stream" {
                        "stream".into()
                    } else {
                        a.category
                    },
                    rel: a.relative,
                    enabled: a.enabled,
                    package: None,
                });
            }
        }
        if include_ini {
            let path = dir.join("vise.ini");
            check_path(&path)?;
            if path.try_exists()? {
                for e in IniDocument::load(&path)?.entries() {
                    p.ini.insert(format!("{}.{}", e.section, e.key), e.value);
                }
            }
        }
        Ok(p)
    }

    fn apply(&self, store: &Saves) -> ViseResult<()> {
        let dir = &store.install.runner_dir;
        saves::guard(store.install)?;
        if let Some(id) = &self.save_snapshot_id {
            store.check_restore(id)?;
        }
        let ini_path = dir.join("vise.ini");
        let mut overlay = None;
        if !self.ini.is_empty() {
            check_path(&ini_path)?;
            let mut doc = if ini_path.try_exists()? {
                IniDocument::load(&ini_path)?
            } else {
                IniDocument::parse("")
            };
            for (field, value) in &self.ini {
                let (section, key) = field
                    .split_once('.')
                    .ok_or_else(|| ViseError::ini("Invalid profile INI key."))?;
                doc.set(section, key, value)?;
            }
            overlay = Some(doc);
        }

        // Match against the current inventory. Missing and unlisted items are left alone.
        for item in mods::list_plugins(dir) {
            if let Some(&on) = self
                .plugins
                .get(&item.name)
                .filter(|&&on| on != item.enabled)
            {
                mods::toggle_plugin(dir, &item.name, on)?;
            }
        }
        for item in mods::list_scripts(dir) {
            if let Some(&on) = self
                .scripts
                .get(&item.name)
                .filter(|&&on| on != item.enabled)
            {
                mods::toggle_script(dir, &item.name, on)?;
            }
        }
        let assets: BTreeMap<_, _> = self
            .assets
            .iter()
            .map(|a| {
                (
                    (a.package.as_deref(), a.kind.as_str(), a.rel.as_str()),
                    a.enabled,
                )
            })
            .collect();
        for a in mods::list_assets(dir).into_iter().filter(|v| v.toggleable) {
            if a.category == "package" {
                let info = mods::inspect_package_contents(&a.path, a.enabled);
                for child in info["children"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|c| c["toggleable"] == true)
                {
                    let (Some(kind), Some(rel)) =
                        (child["sub_category"].as_str(), child["relative"].as_str())
                    else {
                        continue;
                    };
                    if let Some(&on) = assets
                        .get(&(Some(a.relative.as_str()), kind, rel))
                        .filter(|&&v| child["enabled"] != v)
                    {
                        mods::toggle_package_subitem(dir, &a.relative, kind, rel, on)?;
                    }
                }
                if let Some(&on) = self
                    .packages
                    .get(&a.relative)
                    .filter(|&&on| on != a.enabled)
                {
                    mods::toggle_asset(dir, "package", &a.relative, on)?;
                }
            } else {
                let choice = assets
                    .get(&(None, a.category.as_str(), a.relative.as_str()))
                    .or_else(|| {
                        if a.detail == "mods/stream" {
                            assets.get(&(None, "stream", a.relative.as_str()))
                        } else {
                            None
                        }
                    });
                if let Some(&on) = choice.filter(|&&on| on != a.enabled) {
                    mods::toggle_asset(dir, &a.category, &a.relative, on)?;
                }
            }
        }
        for item in presets::list_presets(dir)? {
            if let Some(&on) = self.presets.get(&item.id).filter(|&&on| on != item.enabled) {
                presets::set_preset_enabled(
                    &dir.join("mods"),
                    &item.id,
                    on,
                    Some(&dir.join("packages")),
                )?;
            }
        }
        if let Some(id) = &self.save_snapshot_id {
            store.restore(id)?;
        }
        if let Some(doc) = overlay {
            doc.save(&ini_path)?;
        }
        Ok(())
    }
}

pub struct Library<'a> {
    store: &'a Saves<'a>,
    dir: PathBuf,
    active: PathBuf,
}

impl<'a> Library<'a> {
    pub fn new(store: &'a Saves) -> ViseResult<Self> {
        let dir = store.directory("profiles")?;
        let active = dir.join("active.txt");
        check_path(&active)?;
        check_path(&store.install.runner_dir)?;
        Ok(Self { store, dir, active })
    }

    fn path(&self, id: &str) -> ViseResult<PathBuf> {
        if id.len() > 40
            || id.is_empty()
            || !id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        {
            return Err(ViseError::runner("Invalid profile id."));
        }
        mods::validate_archive_parts(id)?;
        let path = self.dir.join(format!("{id}.json"));
        check_path(&path)?;
        Ok(path)
    }

    fn get(&self, id: &str) -> ViseResult<Profile> {
        let p = Profile::parse(&read(&self.path(id)?)?)?;
        if p.id != id {
            return Err(ViseError::runner("Profile id differs from its filename."));
        }
        Ok(p)
    }

    fn save(&self, mut profile: Profile, new: bool) -> ViseResult<Value> {
        fs::create_dir_all(&self.dir)?;
        if new {
            profile.id = saves::unique_id(&self.dir, &saves::slug(&profile.name), ".json")?;
        }
        let bytes = serde_json::to_vec_pretty(&profile)?;
        if bytes.len() as u64 > MAX_JSON {
            return Err(ViseError::runner("Profile is too large."));
        }
        atomic_write(&self.path(&profile.id)?, |f| Ok(f.write_all(&bytes)?))?;
        Ok(profile.summary())
    }

    fn active(&self) -> ViseResult<String> {
        if self.active.try_exists()? {
            Ok(fs::read_to_string(&self.active)?.trim().into())
        } else {
            Ok(String::new())
        }
    }

    pub fn list(&self) -> ViseResult<Value> {
        let mut profiles = vec![];
        if self.dir.try_exists()? {
            for entry in fs::read_dir(&self.dir)? {
                let path = entry?.path();
                if path.extension().is_some_and(|e| e == "json") {
                    let id = path.file_stem().unwrap().to_string_lossy();
                    profiles.push(self.get(&id)?.summary());
                }
            }
        }
        profiles.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
        Ok(json!({"profiles":profiles,"active":self.active()?}))
    }

    pub fn capture(
        &self,
        title: &str,
        include_save: bool,
        include_ini: bool,
        replace_id: &str,
        linked_id: &str,
    ) -> ViseResult<Value> {
        let mut p = Profile::capture(&self.store.install.runner_dir, title, include_ini)?;
        if !replace_id.is_empty() {
            let original = self.get(replace_id)?;
            p.id = original.id;
            p.created_at = original.created_at;
        }
        if !linked_id.is_empty() {
            self.store.check_snapshot(linked_id)?;
            p.save_snapshot_id = Some(linked_id.into());
        } else if include_save {
            p.save_snapshot_id = Some(self.store.backup(title)?);
        }
        self.save(p, replace_id.is_empty())
    }

    pub fn rename(&self, id: &str, title: &str, duplicate: bool) -> ViseResult<Value> {
        let mut p = self.get(id)?;
        p.name = name(title)?;
        self.save(p, duplicate)
    }

    pub fn delete(&self, id: &str) -> ViseResult<Value> {
        let path = self.path(id)?;
        if self.active()? == id {
            atomic_write(&self.active, |_| Ok(()))?;
        }
        fs::remove_file(path)?;
        Ok(json!({}))
    }

    pub fn apply(&self, id: &str) -> ViseResult<Value> {
        let p = self.get(id)?;
        p.apply(self.store)?;
        atomic_write(&self.active, |f| Ok(f.write_all(id.as_bytes())?))?;
        Ok(p.summary())
    }

    pub fn export(&self, id: &str, dest: &Path) -> ViseResult<Value> {
        let p = self.get(id)?;
        let bytes = serde_json::to_vec_pretty(&p)?;
        if let Some(id) = &p.save_snapshot_id {
            self.store.export_zip(id, dest, Some(&bytes))?;
        } else {
            atomic_write(dest, |f| Ok(f.write_all(&bytes)?))?;
        }
        Ok(json!({}))
    }

    pub fn import(&self, path: &Path) -> ViseResult<Value> {
        saves::guard(self.store.install)?;
        let profile = if path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("zip"))
        {
            let mut profile = None;
            let id = self.store.import_linked(path, |bytes| {
                let p = Profile::parse(bytes)?;
                let title = p.name.clone();
                profile = Some(p);
                Ok(title)
            })?;
            let mut p = profile.unwrap();
            p.save_snapshot_id = Some(id);
            p
        } else {
            let p = Profile::parse(&read(path)?)?;
            if p.save_snapshot_id.is_some() {
                return Err(ViseError::runner(
                    "Import a linked profile as a zip with its saves.",
                ));
            }
            p
        };
        self.save(profile, true)
    }
}
