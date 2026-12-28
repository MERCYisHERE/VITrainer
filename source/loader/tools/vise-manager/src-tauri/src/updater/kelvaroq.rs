use super::*;
use serde_json::{json,Value};
use std::sync::Mutex;

static SETTINGS_LOCK: Mutex<()> = Mutex::new(());

fn invalid() -> ViseError {
    ViseError::update("Unexpected Kelvaroq settings or scriptHooks format. Settings left unchanged.")
}

fn edit_lists(value: &mut Value, hook: &Path, register: bool, root: bool) -> ViseResult<()> {
    let active = root || value.get("ownMods").and_then(Value::as_bool) == Some(true);
    if let Some(obj) = value.as_object_mut() {
        if active && register { obj.entry("scriptHooks").or_insert_with(||json!([])); }
        if let Some(list) = obj.get_mut("scriptHooks").filter(|_| active || !register) {
            let list = list.as_array_mut().ok_or_else(invalid)?;
            let matches = |v: &Value| v.as_str().is_some_and(|s| crate::runners::same_path(Path::new(s),hook));
            if register {
                if !list.iter().any(matches) { list.push(json!(hook)); }
            } else {
                list.retain(|v| !matches(v));
            }
        }
        for (key,child) in obj {
            if key != "scriptHooks" && key != "mods" { edit_lists(child,hook,register,false)?; }
        }
    } else if let Some(items) = value.as_array_mut() {
        for child in items { edit_lists(child,hook,register,false)?; }
    }
    Ok(())
}

fn write_settings(file: &Path, hook: &Path, register: bool) -> ViseResult<()> {
    let _lock = SETTINGS_LOCK.lock().map_err(|_| invalid())?;
    let dir = file.parent().ok_or_else(invalid)?;
    if !hook.is_absolute() || is_reparse_path(dir) || is_reparse_path(file) { return Err(invalid()); }
    let original = match fs::read(file) {
        Ok(bytes) => Some(bytes),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && !register => return Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e.into()),
    };
    let raw = original.as_deref().unwrap_or(b"{}");
    let before: Value = serde_json::from_slice(raw.strip_prefix(b"\xef\xbb\xbf").unwrap_or(raw)).map_err(|_|invalid())?;
    if !before.is_object() { return Err(invalid()); }
    let mut after = before.clone();
    edit_lists(&mut after,hook,register,true)?;
    if after == before { return Ok(()); }
    fs::create_dir_all(dir)?;
    let mut stage = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer_pretty(&mut stage,&after)?;
    stage.as_file().sync_all()?;
    if let Some(bytes) = original {
        let mut backup = tempfile::Builder::new().prefix("settings-vise-").suffix(".bak").tempfile_in(dir)?;
        backup.write_all(&bytes)?;
        backup.as_file().sync_all()?;
        backup.keep().map_err(|e|e.error)?;
        if fs::read(file)? != bytes {
            return Err(ViseError::update("Kelvaroq settings changed during the update. Close Kelvaroq and retry."));
        }
        stage.persist(file).map_err(|e|e.error)?;
    } else {
        stage.persist_noclobber(file).map_err(|e|e.error)?;
    }
    Ok(())
}

pub(super) fn sync(dir: &Path, register: bool) -> ViseResult<()> {
    let Some(parent) = dir.parent() else { return Ok(()) };
    if !dir.ends_with("VISE-Hook") || !["Kelvaroq.exe","kelvaroq-launcher.exe"].iter()
        .any(|name| parent.join(name).is_file()) { return Ok(()); }
    let appdata = std::env::var_os("APPDATA").map(PathBuf::from)
        .filter(|p|p.is_absolute()).ok_or_else(|| ViseError::update("Cannot locate Kelvaroq settings in APPDATA."))?;
    write_settings(&appdata.join("Kelvaroq/settings"),&dir.join(KELVAROQ_HOOK_NAME),register)
}

#[cfg(test)]
pub(super) fn test_sync(file: &Path, hook: &Path, register: bool) -> ViseResult<()> {
    write_settings(file,hook,register)
}
