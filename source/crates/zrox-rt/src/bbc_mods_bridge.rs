//! C-ABI bridge from `no_std` VITrainer (`vitrainer-menu.asi`) to the native
//! `vitrainer-bbc.asi` plugin hosting Classic Mode, Undress Wheel, Mandy & Vicki
//! Wardrobe Tab, Chainsaw Weapon (WIP), and VI CBBE Body Studio & Naked Wardrobe.

use alloc::string::String;
use alloc::vec::Vec;

#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
mod imp {
    use super::*;
    use core::cell::UnsafeCell;
    use core::mem::MaybeUninit;
    use core::sync::atomic::{AtomicU8, Ordering};

    type FnApiVersion = unsafe extern "C" fn() -> u32;
    type FnIsOverridden = unsafe extern "C" fn() -> u8;
    type FnIsReady = unsafe extern "C" fn() -> u8;
    type FnOptionalEnabled = unsafe extern "C" fn(u32) -> u8;
    type FnGetSwitch = unsafe extern "C" fn(*const u8, usize) -> i32;
    type FnSetSwitch = unsafe extern "C" fn(*const u8, usize, u8) -> i32;
    type FnGetChoice = unsafe extern "C" fn(*const u8, usize) -> i32;
    type FnSetChoice = unsafe extern "C" fn(*const u8, usize, u32) -> i32;
    type FnChoiceCount = unsafe extern "C" fn(*const u8, usize) -> u32;
    type FnChoiceLabel = unsafe extern "C" fn(*const u8, usize, u32, *mut u8, u32) -> u32;
    type FnResetKarmaNow = unsafe extern "C" fn() -> i32;
    type FnClearNakedGuard = unsafe extern "C" fn();
    type FnAllowContentTag = unsafe extern "C" fn(u32, u32);
    type FnEntry = unsafe extern "C" fn(*const u8, usize, u32, u32, *mut u8, u32) -> i32;

    pub struct BbcPluginApi {
        pub is_overridden: FnIsOverridden,
        pub is_ready: FnIsReady,
        pub optional_enabled: Option<FnOptionalEnabled>,
        pub get_switch: FnGetSwitch,
        pub set_switch: FnSetSwitch,
        pub get_choice: FnGetChoice,
        pub set_choice: FnSetChoice,
        pub choice_count: FnChoiceCount,
        pub choice_label: FnChoiceLabel,
        pub reset_karma_now: FnResetKarmaNow,
        pub clear_naked_guard: Option<FnClearNakedGuard>,
        pub allow_content_tag: Option<FnAllowContentTag>,
        pub entry: Option<FnEntry>,
    }

    struct ApiCell(UnsafeCell<MaybeUninit<BbcPluginApi>>);
    unsafe impl Sync for ApiCell {}

    // 0 = uninit, 1 = resolving, 2 = ready
    static STATE: AtomicU8 = AtomicU8::new(0);
    static CELL: ApiCell = ApiCell(UnsafeCell::new(MaybeUninit::uninit()));

    unsafe fn sym<T>(base: *const u8, name: &str) -> Option<T> {
        let p = crate::win32::find_export(base, name)?;
        Some(core::mem::transmute_copy(&p))
    }

    unsafe fn try_resolve() -> Option<BbcPluginApi> {
        let base = crate::win32::find_module_prefix("vitrainer-bbc")?;
        let ver: FnApiVersion = sym(base, "vitrainer_bbc_api_version")?;
        if ver() < 1 {
            return None;
        }
        Some(BbcPluginApi {
            is_overridden: sym(base, "vitrainer_bbc_is_overridden")?,
            is_ready: sym(base, "vitrainer_bbc_is_ready")?,
            optional_enabled: sym(base, "vitrainer_bbc_optional_enabled"),
            get_switch: sym(base, "vitrainer_bbc_get_switch")?,
            set_switch: sym(base, "vitrainer_bbc_set_switch")?,
            get_choice: sym(base, "vitrainer_bbc_get_choice")?,
            set_choice: sym(base, "vitrainer_bbc_set_choice")?,
            choice_count: sym(base, "vitrainer_bbc_choice_count")?,
            choice_label: sym(base, "vitrainer_bbc_choice_label")?,
            reset_karma_now: sym(base, "vitrainer_bbc_reset_karma_now")?,
            clear_naked_guard: sym(base, "vitrainer_bbc_clear_naked_guard"),
            allow_content_tag: sym(base, "vitrainer_bbc_allow_content_tag"),
            entry: sym(base, "vitrainer_bbc_entry"),
        })
    }

    pub fn api() -> Option<&'static BbcPluginApi> {
        match STATE.load(Ordering::Acquire) {
            2 => Some(unsafe { (*CELL.0.get()).assume_init_ref() }),
            1 => None,
            _ => {
                if STATE
                    .compare_exchange(0, 1, Ordering::AcqRel, Ordering::Acquire)
                    .is_ok()
                {
                    if let Some(resolved) = unsafe { try_resolve() } {
                        unsafe { (*CELL.0.get()).write(resolved) };
                        STATE.store(2, Ordering::Release);
                        return Some(unsafe { (*CELL.0.get()).assume_init_ref() });
                    }
                    STATE.store(0, Ordering::Release);
                }
                None
            }
        }
    }
}

/// True when external BBC Mod Manager (`bbc_mods.dll`) is loaded and taking over.
pub fn is_overridden() -> bool {
    if crate::bbc_compat::is_bbc_present() {
        return true;
    }
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        if let Some(api) = imp::api() {
            return unsafe { (api.is_overridden)() != 0 };
        }
    }
    false
}

/// True when `vitrainer-bbc.asi` is loaded (even if external BBC Mod Manager is overriding the 5 BBC mods).
pub fn is_plugin_loaded() -> bool {
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        return imp::api().is_some();
    }
    #[cfg(not(all(target_os = "windows", target_arch = "x86_64")))]
    false
}

/// True when `vitrainer-bbc.asi` is loaded, initialized standalone, and NOT overridden by BBC Mod Manager.
pub fn is_ready() -> bool {
    if is_overridden() {
        return false;
    }
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        if let Some(api) = imp::api() {
            return unsafe { (api.is_ready)() != 0 };
        }
    }
    false
}

fn allows_when_overridden(key: &str) -> bool {
    key.starts_with("photo_mode.") || key.starts_with("lucia_emotes.")
}

pub fn get_switch(key: &str) -> Option<bool> {
    if is_overridden() && !allows_when_overridden(key) {
        return None;
    }
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        let api = imp::api()?;
        let r = unsafe { (api.get_switch)(key.as_ptr(), key.len()) };
        if r >= 0 {
            return Some(r != 0);
        }
    }
    let _ = key;
    None
}

pub fn set_switch(key: &str, value: bool) -> bool {
    if is_overridden() && !allows_when_overridden(key) {
        return false;
    }
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        if let Some(api) = imp::api() {
            return unsafe { (api.set_switch)(key.as_ptr(), key.len(), u8::from(value)) == 0 };
        }
    }
    let _ = (key, value);
    false
}

pub fn get_choice(key: &str) -> Option<usize> {
    if is_overridden() && !allows_when_overridden(key) {
        return None;
    }
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        let api = imp::api()?;
        let r = unsafe { (api.get_choice)(key.as_ptr(), key.len()) };
        if r >= 0 {
            return Some(r as usize);
        }
    }
    let _ = key;
    None
}

pub fn set_choice(key: &str, index: usize) -> bool {
    if is_overridden() && !allows_when_overridden(key) {
        return false;
    }
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        if let Some(api) = imp::api() {
            return unsafe { (api.set_choice)(key.as_ptr(), key.len(), index as u32) == 0 };
        }
    }
    let _ = (key, index);
    false
}

pub fn choice_count(key: &str) -> usize {
    if is_overridden() && !allows_when_overridden(key) {
        return 0;
    }
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        if let Some(api) = imp::api() {
            return unsafe { (api.choice_count)(key.as_ptr(), key.len()) as usize };
        }
    }
    let _ = key;
    0
}

pub fn choice_label(key: &str, index: usize) -> Option<String> {
    if is_overridden() && !allows_when_overridden(key) {
        return None;
    }
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        let api = imp::api()?;
        let mut buf = [0u8; 160];
        let n = unsafe {
            (api.choice_label)(
                key.as_ptr(),
                key.len(),
                index as u32,
                buf.as_mut_ptr(),
                buf.len() as u32,
            ) as usize
        };
        if n > 0 && n <= buf.len() {
            if let Ok(s) = core::str::from_utf8(&buf[..n]) {
                return Some(String::from(s));
            }
        }
    }
    let _ = (key, index);
    None
}

pub fn choice_labels(key: &str) -> Vec<String> {
    let n = choice_count(key);
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        if let Some(label) = choice_label(key, i) {
            out.push(label);
        }
    }
    out
}

pub fn reset_karma_now() -> Option<i32> {
    if is_overridden() {
        return None;
    }
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        let api = imp::api()?;
        let r = unsafe { (api.reset_karma_now)() };
        if r >= 0 {
            return Some(r);
        }
    }
    None
}

/// Clears any active Wardrobe `Naked` keep-naked guard in `vitrainer-bbc.asi`.
pub fn clear_naked_guard() {
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        if let Some(api) = imp::api() {
            if let Some(f) = api.clear_naked_guard {
                unsafe { f() };
            }
        }
    }
}

/// Enables the content tag required by `(hash, variant)` in the game's active set so
/// cross-body garments, NPC pieces, and anatomy items are accepted by the outfit builder.
pub fn allow_content_tag(hash: u32, variant: u32) {
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        if let Some(api) = imp::api() {
            if let Some(f) = api.allow_content_tag {
                unsafe { f(hash, variant) };
            }
        }
    }
    #[cfg(not(all(target_os = "windows", target_arch = "x86_64")))]
    {
        let _ = (hash, variant);
    }
}

/// One row of a settings group in `vitrainer-bbc.asi`, in the order the mod registered it.
pub struct Entry {
    pub key: String,
    pub label: String,
    pub help: String,
    pub choice: bool,
}

/// Every row of a settings group (e.g. VISF's `Intimacy`), or none if the plugin can't list them.
pub fn entries(group: &str) -> Vec<Entry> {
    let mut out = Vec::new();
    if is_overridden() {
        return out;
    }
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        let Some(f) = imp::api().and_then(|api| api.entry) else { return out };
        let text = |index: u32, field: u32| -> Option<String> {
            let mut buf = [0u8; 512];
            let n = unsafe { f(group.as_ptr(), group.len(), index, field, buf.as_mut_ptr(), buf.len() as u32) };
            if n < 0 {
                return None;
            }
            let n = (n as usize).min(buf.len());
            core::str::from_utf8(&buf[..n]).ok().map(String::from)
        };
        for index in 0..256u32 {
            let Some(key) = text(index, 0) else { break };
            let label = text(index, 1).unwrap_or_default();
            let help = text(index, 2).unwrap_or_default();
            let choice = text(index, 3).is_some_and(|k| k == "choice");
            out.push(Entry { key, label, help, choice });
        }
    }
    let _ = group;
    out
}

/// Availability selected by the installer. Older hosts default to all optional entries.
pub fn optional_enabled(row: usize) -> bool {
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    if let Some(f) = imp::api().and_then(|api| api.optional_enabled) {
        return unsafe { f(row as u32) != 0 };
    }
    true
}
