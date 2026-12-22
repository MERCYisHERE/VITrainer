use alloc::format;
use alloc::string::String;
use core::sync::atomic::{AtomicU32, Ordering};
use zrox::menu::Preview;
use zrox::textures::{hash, image_path, RuntimeTexture};
use zrox::{Game, Model};

/// A picture the showroom can show: a vehicle's (keyed by its model) or another grid picture of
/// the game's (keyed by its name's archive hash, see `pictures`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Picture {
    pub key: u64,
    pub ui: bool,
    pub fallback: Option<u64>,
    /// A colour chip of this colour instead of a picture from the cache.
    pub swatch: Option<[u8; 3]>,
}

impl Picture {
    pub fn vehicle(model: Model) -> Self {
        Self::vehicle_key(model.hash())
    }

    pub fn weapon(key: u64) -> Self {
        Self { key, ui: true, fallback: None, swatch: None }
    }

    pub fn vehicle_key(key: u64) -> Self {
        Self { key, ui: false, fallback: None, swatch: None }
    }

    pub fn vehicle_variant(variant: Model, model: Model) -> Self {
        Self { key: variant.hash(), ui: false, fallback: Some(model.hash()), swatch: None }
    }

    pub fn configuration(id: u32, fallback: Option<Model>) -> Self {
        Self { key: 0x5649_4346_0000_0000 | u64::from(id), ui: false,
            fallback: fallback.map(Model::hash), swatch: None }
    }

    /// A chip of one colour (a paint or a garment's swatch).
    pub fn swatch(rgb: [u8; 3]) -> Self {
        let key = 0x5357_4154_0000_0000 | u64::from(rgb[0]) << 16 | u64::from(rgb[1]) << 8 | u64::from(rgb[2]);
        Self { key, ui: true, fallback: None, swatch: Some(rgb) }
    }
}

/// The pixels of a colour chip: the colour, lit a little from the top like a paint card, with a
/// thin darker edge.
fn swatch_pixels(rgb: [u8; 3]) -> alloc::vec::Vec<u8> {
    let (w, h) = (SHOWROOM_WIDTH as usize, SHOWROOM_HEIGHT as usize);
    let mut pixels = alloc::vec![0u8; PIXEL_BYTES];
    for y in 0..h {
        // +10% at the top to -10% at the bottom.
        let light = 1.10 - 0.20 * (y as f32 / (h - 1) as f32);
        for x in 0..w {
            let edge = x < 3 || y < 3 || x >= w - 3 || y >= h - 3;
            let factor = if edge { 0.70 } else { light };
            let at = (y * w + x) * 4;
            for c in 0..3 {
                pixels[at + c] = (f32::from(rgb[c]) * factor).clamp(0.0, 255.0) as u8;
            }
            pixels[at + 3] = 255;
        }
    }
    pixels
}

use zrox::__private::rt::layout::{SHOWROOM_HEIGHT, SHOWROOM_WIDTH};

const PIXEL_BYTES: usize = (SHOWROOM_WIDTH * SHOWROOM_HEIGHT * 4) as usize;
const SELECTION_SETTLE_MS: u64 = 160;
const RETRY_MS: u64 = 750;
const MISSING_RECHECK_MS: u64 = 5_000;
static UPLOAD_SEQUENCE: AtomicU32 = AtomicU32::new(0);

fn upload_name(model: Picture, now: u64) -> String {
    let sequence = UPLOAD_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    format!("vi_showroom_{:016x}_{now:x}_{sequence:x}", model.key)
}

struct Upload {
    model: Picture,
    texture: RuntimeTexture,
    image_hash: u32,
}

/// The installer writes the active cache beside the runner. Older launchers can still point
/// directly at their cache through the trainer's config.
pub fn cache_path(g: &Game<'_>) -> Option<String> {
    let marker = zrox::core_plugin::core_dir().and_then(|root| {
        let cache_root = format!("{root}tools\\showroom");
        let bytes = zrox::host::read_host_file(&format!("{cache_root}\\active.txt"), 4096)?;
        let path = core::str::from_utf8(&bytes).ok()?.trim();
        // Old installers stored an absolute path, which becomes stale if a runner is renamed.
        let name = path.rsplit(['\\', '/']).next()?;
        if !name.starts_with("v3-") || !name.bytes().all(|b| b.is_ascii_hexdigit() || matches!(b, b'v' | b'-')) {
            return None;
        }
        let local = format!("{cache_root}\\{name}");
        if zrox::host::read_host_file(&format!("{local}\\ready.txt"), 32).is_some() {
            Some(local)
        } else if path.contains(['\\', '/']) {
            Some(String::from(path))
        } else {
            Some(local)
        }
    });
    marker.or_else(|| g.settings().get("showroom_cache").filter(|path| !path.is_empty()))
}

#[derive(Default)]
pub struct Showroom {
    cache: String,
    next_cache_probe: u64,
    selected: Option<Picture>,
    selected_since: u64,
    retry_at: u64,
    upload_failed: bool,
    texture: Option<Upload>,
}

impl Showroom {
    pub fn is_active(&self) -> bool {
        self.selected.is_some() || self.texture.is_some()
    }

    pub fn stop(&mut self, g: &Game<'_>) {
        if let Some(upload) = self.texture.take() {
            upload.texture.release(g);
        }
        self.selected = None;
    }

    pub fn refresh(&mut self, g: &Game<'_>, selection: Option<(Picture, &str)>) -> Option<Preview> {
        let now = g.now_ms();
        let model = selection.map(|(model, _)| model);
        if model != self.selected {
            self.selected = model;
            self.selected_since = now;
            self.retry_at = now + SELECTION_SETTLE_MS;
            self.upload_failed = false;
        }
        if now.saturating_sub(self.selected_since) >= SELECTION_SETTLE_MS {
            let finished = self.texture.as_ref().is_some_and(|upload| {
                Some(upload.model) != model && (upload.texture.is_ready(g) || upload.texture.failed(g))
            });
            if finished {
                self.texture.take().unwrap().texture.release(g);
            }
        }
        let (model, title) = selection?;
        let mut preview = Preview {
            title: title.replace(['\n', '\r'], " "),
            image: String::new(),
            status: "Loading Preview",
        };
        if model.swatch.is_none() && now >= self.next_cache_probe {
            self.next_cache_probe = now + 5_000;
            if let Some(path) = cache_path(g).filter(|path| *path != self.cache) {
                self.cache = path;
                self.retry_at = now;
            }
        }
        let cache = &self.cache;
        if cache.is_empty() && model.swatch.is_none() {
            return None;
        }
        if let Some(upload) = &self.texture {
            if upload.model == model {
                if let Some(dict) = upload.texture.dict(g) {
                    preview.image = image_path(dict, upload.image_hash);
                } else if upload.texture.failed(g) {
                    self.texture.take().unwrap().texture.release(g);
                    self.retry_at = now + RETRY_MS;
                    self.upload_failed = true;
                }
            }
        } else if now >= self.retry_at {
            let path = format!("{cache}\\{}{:016x}.rgba", if model.ui { "p" } else { "" }, model.key);
            self.retry_at = now + RETRY_MS;
            let pixels = match model.swatch {
                Some(rgb) => Some(swatch_pixels(rgb)),
                None => zrox::host::read_host_file(&path, PIXEL_BYTES).filter(|p| p.len() == PIXEL_BYTES)
                    .or_else(|| {
                        let fallback = model.fallback.filter(|&key| key != model.key)?;
                        zrox::host::read_host_file(&format!("{cache}\\{fallback:016x}.rgba"), PIXEL_BYTES)
                            .filter(|p| p.len() == PIXEL_BYTES)
                    }),
            };
            if let Some(pixels) = pixels {
                // The engine can keep a released dictionary live until its UI image is dropped.
                // Never reuse that dictionary's name, including when reselecting the same model.
                let name = upload_name(model, now);
                match g.create_texture(&name, SHOWROOM_WIDTH, SHOWROOM_HEIGHT, &pixels) {
                    Ok(texture) => {
                        self.texture = Some(Upload { model, texture, image_hash: hash(&name) });
                        self.upload_failed = false;
                    }
                    Err(error) => {
                        if !self.upload_failed {
                            zrox::log!("showroom preview {:016x}: {error}", model.key);
                        }
                        self.upload_failed = true;
                    }
                }
            } else if zrox::host::read_host_file(&format!("{cache}\\ready.txt"), 32).is_some() {
                self.retry_at = now + MISSING_RECHECK_MS;
            } else if zrox::host::read_host_file(&format!("{cache}\\unavailable.txt"), 32).is_some() {
                self.retry_at = now + 2500;
            }
        }
        // A failed cache lookup or a pending upload does not use screen space.
        (!preview.image.is_empty()).then_some(preview)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn repeat_selection_uses_a_different_texture_dictionary() {
        let sultan = super::Picture::vehicle(super::Model::from_asset_name("sultan").unwrap());
        let first = super::upload_name(sultan, 100);
        let second = super::upload_name(sultan, 100);
        assert_ne!(first, second);
        assert_ne!(super::hash(&first), super::hash(&second));
        assert!(first.len() <= 63 && second.len() <= 63);
    }
}
