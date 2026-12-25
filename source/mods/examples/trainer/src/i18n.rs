//! Multi-language support for VITrainer.
//!
//! Reads GTA VI's active language via `LOCALIZATION::GET_CURRENT_LANGUAGE` (`0x397CA033246E825A`)
//! and translates every visible menu title, row label, detail, description, and notification
//! automatically at render time. Users can either follow "Game's Set Language" (default) or pick
//! any of GTA VI's 13 supported languages for VITrainer only without changing the game's language.

use alloc::borrow::Cow;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicU8, Ordering};

use zrox::__private::rt::command::Args;
use zrox::menu::{Menu, Page, Row};
use zrox::{Game, Result};

/// Menu page id for `Menu Settings > Language`.
pub const PAGE: u32 = 367;
/// Store key for the user's menu language preference (`"auto"` = Game's Set Language).
const STORE_KEY: &str = "menu.language";
/// `LOCALIZATION::GET_CURRENT_LANGUAGE` (`0x03E93220` -> returns JOAAT32 hash of ISO language code).
const GET_CURRENT_LANGUAGE: u64 = 0x397C_A033_246E_825A;

/// Binary translation table built by `build_i18n.py`:
/// Header: `[magic: "I8N1", num_langs: u32 (12), num_entries: u32, pool_offset: u32]`
/// Sorted index: `num_entries` records of `[hash: u64, off_en: u32, off_lang[12]: u32 * 12]`
/// Pool: NUL-terminated UTF-8 strings.
static TABLE: &[u8] = include_bytes!("i18n-table.bin");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Lang {
    English = 0,
    Spanish = 1,
    SpanishMx = 2,
    French = 3,
    German = 4,
    Italian = 5,
    PortugueseBr = 6,
    Polish = 7,
    Russian = 8,
    Japanese = 9,
    Korean = 10,
    ChineseSimplified = 11,
    ChineseTraditional = 12,
}

impl Lang {
    pub const ALL: [Lang; 13] = [
        Lang::English,
        Lang::Spanish,
        Lang::SpanishMx,
        Lang::French,
        Lang::German,
        Lang::Italian,
        Lang::PortugueseBr,
        Lang::Polish,
        Lang::Russian,
        Lang::Japanese,
        Lang::Korean,
        Lang::ChineseSimplified,
        Lang::ChineseTraditional,
    ];

    pub fn from_u8(v: u8) -> Self {
        Self::ALL.get(v as usize).copied().unwrap_or(Lang::English)
    }

    pub const fn code(self) -> &'static str {
        match self {
            Lang::English => "en",
            Lang::Spanish => "es",
            Lang::SpanishMx => "es-mx",
            Lang::French => "fr",
            Lang::German => "de",
            Lang::Italian => "it",
            Lang::PortugueseBr => "pt-br",
            Lang::Polish => "pl",
            Lang::Russian => "ru",
            Lang::Japanese => "ja",
            Lang::Korean => "ko",
            Lang::ChineseSimplified => "zh-cn",
            Lang::ChineseTraditional => "zh-tw",
        }
    }

    pub fn from_code(s: &str) -> Option<Self> {
        let lower = s.trim().to_ascii_lowercase();
        match lower.as_str() {
            "en" | "en-us" | "en-gb" => Some(Lang::English),
            "es" | "es-es" => Some(Lang::Spanish),
            "es-mx" | "es-419" => Some(Lang::SpanishMx),
            "fr" | "fr-fr" => Some(Lang::French),
            "de" | "de-de" => Some(Lang::German),
            "it" | "it-it" => Some(Lang::Italian),
            "pt" | "pt-br" => Some(Lang::PortugueseBr),
            "pl" | "pl-pl" => Some(Lang::Polish),
            "ru" | "ru-ru" => Some(Lang::Russian),
            "ja" | "jp" | "ja-jp" => Some(Lang::Japanese),
            "ko" | "kr" | "ko-kr" => Some(Lang::Korean),
            "zh" | "zh-cn" | "zh-hans" => Some(Lang::ChineseSimplified),
            "zh-tw" | "zh-hant" => Some(Lang::ChineseTraditional),
            _ => None,
        }
    }

    /// Maps the JOAAT32 hash returned by GTA VI's `LOCALIZATION::GET_CURRENT_LANGUAGE`.
    pub fn from_game_hash(hash: u32) -> Self {
        match hash {
            0x0865_9ED8 | 0x742D_DC13 => Lang::English,            // en, en-us
            0xC15B_10C4 | 0x4500_CA9A => Lang::Spanish,            // es, es-es
            0xA394_48F0 => Lang::SpanishMx,                        // es-mx
            0xAA17_6149 => Lang::French,                           // fr
            0x64CB_58DA => Lang::German,                           // de
            0x16E0_B732 => Lang::Italian,                          // it
            0xBCC4_F740 | 0x6FCD_F60B => Lang::PortugueseBr,       // pt, pt-br
            0x0FFE_1DB5 => Lang::Polish,                           // pl
            0xCF07_9985 => Lang::Russian,                          // ru
            0x8CC4_21EB | 0x4631_14E2 => Lang::Japanese,           // ja, jp
            0x05EB_1317 | 0xB233_6BC5 => Lang::Korean,             // ko, kr
            0x137F_A7AC | 0xB451_36C5 | 0xFD3F_6CF4 => Lang::ChineseSimplified,  // zh-cn, zh-hans, zh
            0xC74B_7D3D | 0x1A5A_82DA => Lang::ChineseTraditional, // zh-tw, zh-hant
            _ => Lang::English,
        }
    }

    /// Native display name shown in the Language menu (always recognizable even if another language is active).
    pub const fn native_name(self) -> &'static str {
        match self {
            Lang::English => "English",
            Lang::Spanish => "Español",
            Lang::SpanishMx => "Español (México)",
            Lang::French => "Français",
            Lang::German => "Deutsch",
            Lang::Italian => "Italiano",
            Lang::PortugueseBr => "Português (Brasil)",
            Lang::Polish => "Polski",
            Lang::Russian => "Русский",
            Lang::Japanese => "日本語",
            Lang::Korean => "한국어",
            Lang::ChineseSimplified => "简体中文",
            Lang::ChineseTraditional => "繁體中文",
        }
    }

    /// Column index `0..12` in `i18n-table.bin` (`None` for English).
    fn table_col(self) -> Option<usize> {
        let v = self as usize;
        (v >= 1 && v <= 12).then_some(v - 1)
    }
}

/// `0xFF` = Auto ("Game's Set Language"), otherwise `Lang as u8`.
const MODE_AUTO: u8 = 0xFF;
static SELECTED_MODE: AtomicU8 = AtomicU8::new(MODE_AUTO);
static ACTIVE_LANG: AtomicU8 = AtomicU8::new(Lang::English as u8);
static GAME_LANG: AtomicU8 = AtomicU8::new(Lang::English as u8);

/// Detects the game's current active language via `LOCALIZATION::GET_CURRENT_LANGUAGE`.
pub fn detect_game_language() -> Lang {
    let hash = zrox::core_plugin::call_native_hash(GET_CURRENT_LANGUAGE, &Args::new())
        .map(|r| r.u32())
        .unwrap_or(0);
    if hash == 0 {
        return Lang::from_u8(GAME_LANG.load(Ordering::Relaxed));
    }
    let detected = Lang::from_game_hash(hash);
    GAME_LANG.store(detected as u8, Ordering::Relaxed);
    detected
}

fn apply_active(lang: Lang) {
    let prev = ACTIVE_LANG.swap(lang as u8, Ordering::AcqRel);
    zrox::menu::set_translation_active(lang != Lang::English);
    if prev != lang as u8 {
        zrox::log!("i18n: active menu language -> {} ({})", lang.native_name(), lang.code());
    }
}

/// Loads the saved language setting (defaults to Game's Set Language), detects the game language,
/// and installs the global render-time menu translator.
pub fn init(g: &Game<'_>) {
    zrox::menu::set_translator(Some(translate));
    let detected = detect_game_language();
    let saved = g.store().get(STORE_KEY).unwrap_or_default();
    if saved.is_empty() || saved.eq_ignore_ascii_case("auto") {
        SELECTED_MODE.store(MODE_AUTO, Ordering::Release);
        apply_active(detected);
    } else if let Some(lang) = Lang::from_code(&saved) {
        SELECTED_MODE.store(lang as u8, Ordering::Release);
        apply_active(lang);
    } else {
        SELECTED_MODE.store(MODE_AUTO, Ordering::Release);
        apply_active(detected);
    }
}

/// Polls GTA VI's language while "Game's Set Language" is active so changes in the game's
/// settings take effect automatically.
pub fn sync_game_language() {
    let detected = detect_game_language();
    if SELECTED_MODE.load(Ordering::Acquire) == MODE_AUTO {
        let cur = Lang::from_u8(ACTIVE_LANG.load(Ordering::Acquire));
        if cur != detected {
            apply_active(detected);
        }
    }
}

pub fn active_lang() -> Lang {
    Lang::from_u8(ACTIVE_LANG.load(Ordering::Acquire))
}

pub fn is_auto() -> bool {
    SELECTED_MODE.load(Ordering::Acquire) == MODE_AUTO
}

/// Detail text shown on `Menu Settings > Language`.
pub fn summary_detail() -> String {
    let active = active_lang();
    if is_auto() {
        format!("Game's Set Language · {}", active.native_name())
    } else {
        String::from(active.native_name())
    }
}

/// Builds the `Menu Settings > Language` page.
/// Row 0 is always "Game's Set Language" (ticked/active by default), followed by all 13 languages.
pub fn page() -> Page {
    let game_lang = detect_game_language();
    let mode = SELECTED_MODE.load(Ordering::Acquire);
    let mut rows = Vec::with_capacity(1 + Lang::ALL.len());
    let auto_detail = if mode == MODE_AUTO {
        format!("✓ {}", game_lang.native_name())
    } else {
        String::from(game_lang.native_name())
    };
    rows.push(
        Row::action("Game's Set Language")
            .detail(auto_detail)
            .description("Automatically matches whatever language the game is currently set to."),
    );
    for lang in Lang::ALL {
        let selected = mode == lang as u8;
        rows.push(
            Row::action(lang.native_name())
                .detail(if selected { "✓" } else { "" })
                .description("Only changes VITrainer's menu language; the game stays in its own language."),
        );
    }
    Page::new(PAGE, "Language", rows)
}

/// Handles a pick on the `Menu Settings > Language` page without leaving the page.
pub fn select(g: &Game<'_>, menu: &mut Menu, row: usize) -> Result<()> {
    if row == 0 {
        SELECTED_MODE.store(MODE_AUTO, Ordering::Release);
        g.store().set(STORE_KEY, "auto")?;
        let detected = detect_game_language();
        apply_active(detected);
        crate::say(g, &format!("Language: Game's Set Language · {}", detected.native_name()));
    } else if let Some(&lang) = Lang::ALL.get(row - 1) {
        SELECTED_MODE.store(lang as u8, Ordering::Release);
        g.store().set(STORE_KEY, lang.code())?;
        apply_active(lang);
        crate::say(g, &format!("Language: {}", lang.native_name()));
    }
    if let Some(p) = menu.page_mut() {
        p.set_rows(page().rows);
    }
    Ok(())
}

// -------------------------------------------------------------------------------------------------
// Fast zero-alloc binary table lookup + smart composite translation
// -------------------------------------------------------------------------------------------------

fn fnv1a_lower(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for ch in s.trim().chars() {
        for lc in ch.to_lowercase() {
            let mut buf = [0u8; 4];
            for &b in lc.encode_utf8(&mut buf).as_bytes() {
                h ^= u64::from(b);
                h = h.wrapping_mul(0x0100_0000_01b3);
            }
        }
    }
    h
}

fn read_u32(data: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]])
}

fn read_u64(data: &[u8], off: usize) -> u64 {
    u64::from_le_bytes([
        data[off], data[off + 1], data[off + 2], data[off + 3],
        data[off + 4], data[off + 5], data[off + 6], data[off + 7],
    ])
}

fn pool_str(pool: &[u8], off: u32) -> Option<&'static str> {
    let start = off as usize;
    if start == 0 || start >= pool.len() {
        return None;
    }
    let rest = &pool[start..];
    let len = rest.iter().position(|&b| b == 0)?;
    // SAFETY: `TABLE` is `'static`, and `build_i18n.py` writes valid UTF-8 strings.
    let slice = unsafe { core::slice::from_raw_parts(rest.as_ptr(), len) };
    core::str::from_utf8(slice).ok()
}

fn eq_ignore_case_trimmed(a: &str, b_lower: &str) -> bool {
    let mut ca = a.trim().chars().flat_map(|c| c.to_lowercase());
    let mut cb = b_lower.chars();
    loop {
        match (ca.next(), cb.next()) {
            (Some(x), Some(y)) if x == y => {}
            (None, None) => return true,
            _ => return false,
        }
    }
}

/// Exact case-insensitive lookup in `i18n-table.bin`.
fn lookup_exact(lang: Lang, text: &str) -> Option<&'static str> {
    let col = lang.table_col()?;
    if TABLE.len() < 16 || &TABLE[0..4] != b"I8N1" {
        return None;
    }
    let num_langs = read_u32(TABLE, 4) as usize;
    let num_entries = read_u32(TABLE, 8) as usize;
    let pool_offset = read_u32(TABLE, 12) as usize;
    if col >= num_langs || num_entries == 0 || pool_offset >= TABLE.len() {
        return None;
    }
    let entry_size = 8 + 4 * (1 + num_langs);
    if 16 + num_entries * entry_size > pool_offset {
        return None;
    }
    let pool = &TABLE[pool_offset..];
    let key = fnv1a_lower(text);
    // Binary search on sorted u64 hashes
    let mut lo = 0usize;
    let mut hi = num_entries;
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let h = read_u64(TABLE, 16 + mid * entry_size);
        if h < key {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    let mut idx = lo;
    while idx < num_entries {
        let base = 16 + idx * entry_size;
        if read_u64(TABLE, base) != key {
            break;
        }
        let en_off = read_u32(TABLE, base + 8);
        if let Some(en_key) = pool_str(pool, en_off) {
            if eq_ignore_case_trimmed(text, en_key) {
                let tr_off = read_u32(TABLE, base + 12 + col * 4);
                return pool_str(pool, tr_off);
            }
        }
        idx += 1;
    }
    None
}

/// Translates any UI string (exact match first, then smart composite splitting for ` · `, `: `,
/// ` (...)`, and `✓ ...` so dynamic labels/details/notices also localize cleanly).
pub fn translate<'a>(text: &'a str) -> Cow<'a, str> {
    let lang = active_lang();
    if lang == Lang::English || text.is_empty() {
        return Cow::Borrowed(text);
    }
    // Never overwrite native language names in the Language picker!
    if Lang::ALL.iter().any(|l| l.native_name() == text) {
        return Cow::Borrowed(text);
    }
    if let Some(exact) = lookup_exact(lang, text) {
        return Cow::Borrowed(exact);
    }
    // Handle `✓ ...` prefix
    if let Some(rest) = text.strip_prefix("✓ ") {
        let tr = translate(rest);
        if matches!(tr, Cow::Owned(_)) || tr.as_ref() != rest {
            return Cow::Owned(format!("✓ {tr}"));
        }
        return Cow::Borrowed(text);
    }
    // Handle `A · B` composite details (e.g. "Game's Set Language · Español", "Label · 3 Left")
    if text.contains(" · ") {
        let mut changed = false;
        let parts: Vec<Cow<'_, str>> = text
            .split(" · ")
            .map(|part| {
                let tr = translate(part);
                if tr.as_ref() != part {
                    changed = true;
                }
                tr
            })
            .collect();
        if changed {
            let mut out = String::new();
            for (i, p) in parts.iter().enumerate() {
                if i > 0 {
                    out.push_str(" · ");
                }
                out.push_str(p);
            }
            return Cow::Owned(out);
        }
    }
    // Handle `Prefix: Value` (e.g. "Keep Vehicle Clean: on", "Theme: Neon", "Language: ...")
    if let Some((left, right)) = text.split_once(": ") {
        let tl = translate(left);
        let tr = translate(right);
        if tl.as_ref() != left || tr.as_ref() != right {
            return Cow::Owned(format!("{tl}: {tr}"));
        }
    }
    // Handle `Value (Tag)` (e.g. "1.00x (Normal)", "2 (normal)")
    if let Some(open) = text.rfind(" (") {
        if text.ends_with(')') && open + 2 < text.len() - 1 {
            let head = &text[..open];
            let inner = &text[open + 2..text.len() - 1];
            let th = translate(head);
            let ti = translate(inner);
            if th.as_ref() != head || ti.as_ref() != inner {
                return Cow::Owned(format!("{th} ({ti})"));
            }
        }
    }
    Cow::Borrowed(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn game_hashes_map_to_expected_languages() {
        assert_eq!(Lang::from_game_hash(0x0865_9ED8), Lang::English);
        assert_eq!(Lang::from_game_hash(0xC15B_10C4), Lang::Spanish);
        assert_eq!(Lang::from_game_hash(0xA394_48F0), Lang::SpanishMx);
        assert_eq!(Lang::from_game_hash(0xAA17_6149), Lang::French);
        assert_eq!(Lang::from_game_hash(0x64CB_58DA), Lang::German);
        assert_eq!(Lang::from_game_hash(0x16E0_B732), Lang::Italian);
        assert_eq!(Lang::from_game_hash(0x6FCD_F60B), Lang::PortugueseBr);
        assert_eq!(Lang::from_game_hash(0x0FFE_1DB5), Lang::Polish);
        assert_eq!(Lang::from_game_hash(0xCF07_9985), Lang::Russian);
        assert_eq!(Lang::from_game_hash(0x8CC4_21EB), Lang::Japanese);
        assert_eq!(Lang::from_game_hash(0x05EB_1317), Lang::Korean);
        assert_eq!(Lang::from_game_hash(0x137F_A7AC), Lang::ChineseSimplified);
        assert_eq!(Lang::from_game_hash(0xC74B_7D3D), Lang::ChineseTraditional);
    }
}
