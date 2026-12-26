//! Lightweight English passthrough for embedded BBC mods (VITrainer owns full 12-language i18n).
#![allow(dead_code)]

use std::borrow::Cow;
use std::ffi::CStr;

pub fn mode() -> u8 {
    0
}

pub fn is_zh() -> bool {
    false
}

pub fn load() {}

pub fn tr(s: &str) -> Cow<'_, str> {
    Cow::Borrowed(s)
}

pub fn static_label(s: &'static CStr) -> &'static CStr {
    s
}

pub fn register_choice() {}
