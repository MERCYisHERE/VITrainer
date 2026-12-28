use crate::models::{ViseError, ViseResult, APP_NAME};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShortcutPlace {
    StartMenu,
    Desktop,
}

impl ShortcutPlace {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "start_menu" => Some(Self::StartMenu),
            "desktop" => Some(Self::Desktop),
            _ => None,
        }
    }
}

fn shortcut_err(msg: impl Into<String>) -> ViseError {
    ViseError::new("shortcut", msg)
}

fn shortcut_path(place: ShortcutPlace) -> ViseResult<PathBuf> {
    Ok(place_dir(place)?.join(format!("{}.lnk", APP_NAME)))
}

pub fn shortcut_exists(place: ShortcutPlace) -> bool {
    shortcut_path(place).map(|p| p.is_file()).unwrap_or(false)
}

pub fn create_shortcut(place: ShortcutPlace) -> ViseResult<PathBuf> {
    let exe = std::env::current_exe()
        .map_err(|e| shortcut_err(format!("Could not find the VISE Manager exe: {}", e)))?;
    let link = shortcut_path(place)?;
    write_link(&link, &exe)
        .map_err(|e| shortcut_err(format!("Could not create the shortcut: {}", e)))?;
    Ok(link)
}

#[cfg(windows)]
use win::{place_dir, write_link};

#[cfg(windows)]
mod win {
    use super::{shortcut_err, ShortcutPlace};
    use crate::models::{ViseResult, APP_NAME};
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use std::path::{Path, PathBuf};
    use windows::core::{Interface, Result, HSTRING};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IPersistFile,
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::{
        FOLDERID_Desktop, FOLDERID_Programs, IShellLinkW, SHGetKnownFolderPath, ShellLink,
        KF_FLAG_DEFAULT,
    };

    pub(super) struct ComGuard(bool);

    impl ComGuard {
        pub(super) fn new() -> Self {
            Self(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok())
        }
    }

    impl Drop for ComGuard {
        fn drop(&mut self) {
            if self.0 {
                unsafe { CoUninitialize() };
            }
        }
    }

    pub(super) fn place_dir(place: ShortcutPlace) -> ViseResult<PathBuf> {
        let folder = match place {
            ShortcutPlace::StartMenu => &FOLDERID_Programs,
            ShortcutPlace::Desktop => &FOLDERID_Desktop,
        };
        unsafe {
            let raw = SHGetKnownFolderPath(folder, KF_FLAG_DEFAULT, None)
                .map_err(|e| shortcut_err(format!("Could not find the shortcut folder: {}", e)))?;
            let dir = PathBuf::from(OsString::from_wide(raw.as_wide()));
            CoTaskMemFree(Some(raw.0 as *const _));
            Ok(dir)
        }
    }

    pub(super) fn write_link(link: &Path, exe: &Path) -> Result<()> {
        let _com = ComGuard::new();
        unsafe {
            let shell: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            shell.SetPath(&HSTRING::from(exe))?;
            if let Some(dir) = exe.parent() {
                shell.SetWorkingDirectory(&HSTRING::from(dir))?;
            }
            shell.SetDescription(&HSTRING::from(APP_NAME))?;
            shell.cast::<IPersistFile>()?.Save(&HSTRING::from(link), true)
        }
    }
}

#[cfg(not(windows))]
fn place_dir(_place: ShortcutPlace) -> ViseResult<PathBuf> {
    Err(shortcut_err("Shortcuts are only available on Windows."))
}

#[cfg(not(windows))]
fn write_link(_link: &std::path::Path, _exe: &std::path::Path) -> ViseResult<()> {
    Err(shortcut_err("Shortcuts are only available on Windows."))
}

#[cfg(all(test, windows))]
mod tests {
    use super::win::{write_link, ComGuard};
    use std::fs;
    use std::path::{Path, PathBuf};
    use windows::core::{Interface, HSTRING};
    use windows::Win32::System::Com::{
        CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER, STGM_READ,
    };
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};

    fn link_target(link: &Path) -> PathBuf {
        let _com = ComGuard::new();
        let mut buf = [0u16; 1024];
        unsafe {
            let shell: IShellLinkW =
                CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
            shell
                .cast::<IPersistFile>()
                .unwrap()
                .Load(&HSTRING::from(link), STGM_READ)
                .unwrap();
            shell.GetPath(&mut buf, std::ptr::null_mut(), 0).unwrap();
        }
        let len = buf.iter().position(|&c| c == 0).unwrap();
        PathBuf::from(String::from_utf16(&buf[..len]).unwrap())
    }

    #[test]
    fn shortcut_points_at_exe_and_can_be_repointed() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("Vicé Tools");
        fs::create_dir(&root).unwrap();
        let old_exe = root.join("old.exe");
        let new_exe = root.join("new.exe");
        fs::write(&old_exe, b"MZ").unwrap();
        fs::write(&new_exe, b"MZ").unwrap();

        let link = root.join("VISE Manager.lnk");
        write_link(&link, &old_exe).unwrap();
        assert_eq!(link_target(&link).file_name(), old_exe.file_name());

        write_link(&link, &new_exe).unwrap();
        let target = link_target(&link);
        assert_eq!(target.file_name(), new_exe.file_name());
        assert_eq!(
            fs::canonicalize(target).unwrap(),
            fs::canonicalize(new_exe).unwrap()
        );
    }
}
