#![allow(non_snake_case, dead_code)]

use std::ffi::c_void;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject,
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HDC, SRCCOPY,
};
use windows_sys::Win32::Graphics::GdiPlus::{
    GdipAddPathArc, GdipAddPathBezier, GdipAddPathEllipse, GdipClosePathFigure,
    GdipCreateBitmapFromScan0, GdipCreateFont, GdipCreateFontFamilyFromName, GdipCreateFromHDC,
    GdipCreateLineBrush, GdipCreatePath, GdipCreatePathGradientFromPath, GdipCreatePen1,
    GdipCreateSolidFill, GdipCreateStringFormat, GdipDeleteBrush, GdipDeleteFont,
    GdipDeleteFontFamily, GdipDeleteGraphics, GdipDeletePath, GdipDeletePen,
    GdipDeleteStringFormat, GdipDisposeImage, GdipDrawImageRectRectI, GdipDrawLine,
    GdipDrawPath, GdipDrawString, GdipFillEllipse, GdipFillPath, GdipFillRectangle,
    GdipSetInterpolationMode, GdipSetLinePresetBlend, GdipSetPathGradientCenterColor,
    GdipSetPathGradientCenterPoint, GdipSetPathGradientFocusScales,
    GdipSetPathGradientSurroundColorsWithCount, GdipSetPenEndCap, GdipSetPenLineJoin,
    GdipSetPenStartCap, GdipSetSmoothingMode, GdipSetStringFormatAlign,
    GdipSetStringFormatFlags, GdipSetStringFormatLineAlign, GdipSetStringFormatTrimming,
    GdipSetTextRenderingHint, GdipStartPathFigure, GdiplusShutdown, GdiplusStartup,
    GdiplusStartupInput, GpBitmap, GpBrush, GpFont, GpFontFamily, GpGraphics, GpLineGradient,
    GpPath, GpPathGradient, GpPen, GpSolidFill, GpStringFormat, PointF, RectF,
};

pub const COLOR_WHITE: u32 = 0xFFFF_FFFF;
pub const COLOR_MUTED: u32 = 0xB8E6_DCEB;
pub const COLOR_DIM: u32 = 0x80C8_BCD4;
pub const COLOR_VIOLET: u32 = 0xFF9D_14FF;
pub const COLOR_MAGENTA: u32 = 0xFFEB_168E;
pub const COLOR_CORAL: u32 = 0xFFFF_7438;
pub const COLOR_GREEN: u32 = 0xFF34_D399;
pub const COLOR_AMBER: u32 = 0xFFFB_BF24;
pub const COLOR_RED: u32 = 0xFFF8_7171;

const UNIT_PIXEL: i32 = 2;
const SMOOTHING_HIGH_QUALITY: i32 = 4;
const TEXT_HINT_ANTIALIAS_GRIDFIT: i32 = 3;
const INTERP_HIGH_QUALITY_BICUBIC: i32 = 7;
const WRAP_TILE_FLIP_XY: i32 = 3;
const LINE_CAP_ROUND: i32 = 2;
const LINE_JOIN_ROUND: i32 = 2;
const STRING_FORMAT_NO_WRAP: i32 = 0x1000;
const TRIMMING_ELLIPSIS_PATH: i32 = 5;
const TRIMMING_ELLIPSIS_CHAR: i32 = 3;
const PIXEL_FORMAT_32BPP_PARGB: i32 = 0x000E_200B;

#[derive(Clone, Copy, Debug, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    pub fn contains(self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
    pub fn inflate(self, dx: f32, dy: f32) -> Self {
        Self {
            x: self.x - dx,
            y: self.y - dy,
            w: self.w + dx * 2.0,
            h: self.h + dy * 2.0,
        }
    }
}

pub fn argb(a: u8, r: u8, g: u8, b: u8) -> u32 {
    ((a as u32) << 24) | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
}

pub fn with_alpha(c: u32, a: u8) -> u32 {
    (c & 0x00FF_FFFF) | ((a as u32) << 24)
}

pub fn lerp_color(c1: u32, c2: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let a1 = ((c1 >> 24) & 0xFF) as f32;
    let r1 = ((c1 >> 16) & 0xFF) as f32;
    let g1 = ((c1 >> 8) & 0xFF) as f32;
    let b1 = (c1 & 0xFF) as f32;
    let a2 = ((c2 >> 24) & 0xFF) as f32;
    let r2 = ((c2 >> 16) & 0xFF) as f32;
    let g2 = ((c2 >> 8) & 0xFF) as f32;
    let b2 = (c2 & 0xFF) as f32;
    argb(
        (a1 + (a2 - a1) * t) as u8,
        (r1 + (r2 - r1) * t) as u8,
        (g1 + (g2 - g1) * t) as u8,
        (b1 + (b2 - b1) * t) as u8,
    )
}

pub struct GdipGuard {
    token: usize,
}

impl GdipGuard {
    pub fn init() -> Self {
        let mut token = 0usize;
        let input = GdiplusStartupInput {
            GdiplusVersion: 1,
            DebugEventCallback: 0,
            SuppressBackgroundThread: 0,
            SuppressExternalCodecs: 0,
        };
        unsafe {
            GdiplusStartup(&mut token, &input, null_mut());
        }
        Self { token }
    }
}

impl Drop for GdipGuard {
    fn drop(&mut self) {
        if self.token != 0 {
            unsafe {
                GdiplusShutdown(self.token);
            }
        }
    }
}

pub struct Sprite {
    pub width: i32,
    pub height: i32,
    _pixels: Vec<u8>, // kept alive for GpBitmap scan0
    bitmap: *mut GpBitmap,
}

impl Sprite {
    pub fn from_png_bytes(bytes: &[u8]) -> Option<Self> {
        let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut reader = decoder.read_info().ok()?;
        let mut buf = vec![0u8; reader.output_buffer_size()?];
        let info = reader.next_frame(&mut buf).ok()?;
        let w = info.width as usize;
        let h = info.height as usize;
        let mut pargb = vec![0u8; w * h * 4];
        match info.color_type {
            png::ColorType::Rgba => {
                for i in 0..(w * h) {
                    let r = buf[i * 4] as u32;
                    let g = buf[i * 4 + 1] as u32;
                    let b = buf[i * 4 + 2] as u32;
                    let a = buf[i * 4 + 3] as u32;
                    pargb[i * 4] = ((b * a + 127) / 255) as u8;
                    pargb[i * 4 + 1] = ((g * a + 127) / 255) as u8;
                    pargb[i * 4 + 2] = ((r * a + 127) / 255) as u8;
                    pargb[i * 4 + 3] = a as u8;
                }
            }
            png::ColorType::Rgb => {
                for i in 0..(w * h) {
                    pargb[i * 4] = buf[i * 3 + 2];
                    pargb[i * 4 + 1] = buf[i * 3 + 1];
                    pargb[i * 4 + 2] = buf[i * 3];
                    pargb[i * 4 + 3] = 255;
                }
            }
            _ => return None,
        }
        let mut bitmap: *mut GpBitmap = null_mut();
        let stride = (w * 4) as i32;
        let status = unsafe {
            GdipCreateBitmapFromScan0(
                w as i32,
                h as i32,
                stride,
                PIXEL_FORMAT_32BPP_PARGB,
                pargb.as_mut_ptr(),
                &mut bitmap,
            )
        };
        if status != 0 || bitmap.is_null() {
            return None;
        }
        Some(Self {
            width: w as i32,
            height: h as i32,
            _pixels: pargb,
            bitmap,
        })
    }
}

impl Drop for Sprite {
    fn drop(&mut self) {
        if !self.bitmap.is_null() {
            unsafe {
                GdipDisposeImage(self.bitmap as *mut _);
            }
        }
    }
}

pub struct Backbuffer {
    pub width: i32,
    pub height: i32,
    pub mem_dc: HDC,
    bitmap: HBITMAP,
    old_bitmap: *mut c_void,
    bits: *mut u8,
}

impl Backbuffer {
    pub fn new(ref_dc: HDC, width: i32, height: i32) -> Self {
        unsafe {
            let mem_dc = CreateCompatibleDC(ref_dc);
            let mut bmi: BITMAPINFO = std::mem::zeroed();
            bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            bmi.bmiHeader.biWidth = width;
            bmi.bmiHeader.biHeight = -height; // top-down
            bmi.bmiHeader.biPlanes = 1;
            bmi.bmiHeader.biBitCount = 32;
            bmi.bmiHeader.biCompression = BI_RGB;
            let mut bits: *mut c_void = null_mut();
            let bitmap = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            let old_bitmap = SelectObject(mem_dc, bitmap);
            Self {
                width,
                height,
                mem_dc,
                bitmap,
                old_bitmap,
                bits: bits as *mut u8,
            }
        }
    }

    pub fn present(&self, dst_dc: HDC) {
        unsafe {
            BitBlt(dst_dc, 0, 0, self.width, self.height, self.mem_dc, 0, 0, SRCCOPY);
        }
    }

    pub fn save_png(&self, path: &std::path::Path) -> std::io::Result<()> {
        let len = (self.width as usize) * (self.height as usize) * 4;
        let bgra = unsafe { std::slice::from_raw_parts(self.bits, len) };
        let mut rgba = vec![0u8; len];
        for i in (0..len).step_by(4) {
            rgba[i] = bgra[i + 2];
            rgba[i + 1] = bgra[i + 1];
            rgba[i + 2] = bgra[i];
            rgba[i + 3] = 255;
        }
        let f = std::fs::File::create(path)?;
        let w = std::io::BufWriter::new(f);
        let mut encoder = png::Encoder::new(w, self.width as u32, self.height as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(std::io::Error::other)?;
        writer.write_image_data(&rgba).map_err(std::io::Error::other)?;
        Ok(())
    }
}

impl Drop for Backbuffer {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.mem_dc, self.old_bitmap);
            DeleteObject(self.bitmap);
            DeleteDC(self.mem_dc);
        }
    }
}

pub struct Canvas {
    g: *mut GpGraphics,
    pub scale: f32,
}

impl Canvas {
    pub fn from_hdc(hdc: HDC, scale: f32) -> Self {
        let mut g: *mut GpGraphics = null_mut();
        unsafe {
            GdipCreateFromHDC(hdc, &mut g);
            GdipSetSmoothingMode(g, SMOOTHING_HIGH_QUALITY);
            GdipSetTextRenderingHint(g, TEXT_HINT_ANTIALIAS_GRIDFIT);
            GdipSetInterpolationMode(g, INTERP_HIGH_QUALITY_BICUBIC);
        }
        Self { g, scale }
    }

    fn s(&self, v: f32) -> f32 {
        v * self.scale
    }

    fn rounded_path(&self, r: Rect, radius: f32) -> *mut GpPath {
        let x = self.s(r.x);
        let y = self.s(r.y);
        let w = self.s(r.w).max(1.0);
        let h = self.s(r.h).max(1.0);
        let rad = self.s(radius).min(w * 0.5).min(h * 0.5).max(0.5);
        let d = rad * 2.0;
        let mut path: *mut GpPath = null_mut();
        unsafe {
            GdipCreatePath(0, &mut path);
            GdipStartPathFigure(path);
            GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
            GdipAddPathArc(path, x + w - d, y, d, d, 270.0, 90.0);
            GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
            GdipAddPathArc(path, x, y + h - d, d, d, 90.0, 90.0);
            GdipClosePathFigure(path);
        }
        path
    }

    pub fn fill_rect(&self, r: Rect, color: u32) {
        unsafe {
            let mut brush: *mut GpSolidFill = null_mut();
            GdipCreateSolidFill(color, &mut brush);
            GdipFillRectangle(self.g, brush as *mut GpBrush, self.s(r.x), self.s(r.y), self.s(r.w), self.s(r.h));
            GdipDeleteBrush(brush as *mut GpBrush);
        }
    }

    pub fn fill_rect_grad_v(&self, r: Rect, colors: &[u32], positions: &[f32]) {
        unsafe {
            let p1 = PointF { X: self.s(r.x), Y: self.s(r.y) };
            let p2 = PointF { X: self.s(r.x), Y: self.s(r.y + r.h) };
            let mut brush: *mut GpLineGradient = null_mut();
            GdipCreateLineBrush(&p1, &p2, colors[0], *colors.last().unwrap(), WRAP_TILE_FLIP_XY, &mut brush);
            if colors.len() > 2 && colors.len() == positions.len() {
                GdipSetLinePresetBlend(brush, colors.as_ptr(), positions.as_ptr(), colors.len() as i32);
            }
            GdipFillRectangle(self.g, brush as *mut GpBrush, self.s(r.x), self.s(r.y), self.s(r.w), self.s(r.h));
            GdipDeleteBrush(brush as *mut GpBrush);
        }
    }

    pub fn fill_rounded_rect(&self, r: Rect, radius: f32, color: u32) {
        let path = self.rounded_path(r, radius);
        unsafe {
            let mut brush: *mut GpSolidFill = null_mut();
            GdipCreateSolidFill(color, &mut brush);
            GdipFillPath(self.g, brush as *mut GpBrush, path);
            GdipDeleteBrush(brush as *mut GpBrush);
            GdipDeletePath(path);
        }
    }

    pub fn fill_rounded_grad_h(&self, r: Rect, radius: f32, colors: &[u32], positions: &[f32]) {
        let path = self.rounded_path(r, radius);
        unsafe {
            let p1 = PointF { X: self.s(r.x), Y: self.s(r.y + r.h * 0.5) };
            let p2 = PointF { X: self.s(r.x + r.w), Y: self.s(r.y + r.h * 0.5) };
            let mut brush: *mut GpLineGradient = null_mut();
            GdipCreateLineBrush(&p1, &p2, colors[0], *colors.last().unwrap(), WRAP_TILE_FLIP_XY, &mut brush);
            if colors.len() > 2 && colors.len() == positions.len() {
                GdipSetLinePresetBlend(brush, colors.as_ptr(), positions.as_ptr(), colors.len() as i32);
            }
            GdipFillPath(self.g, brush as *mut GpBrush, path);
            GdipDeleteBrush(brush as *mut GpBrush);
            GdipDeletePath(path);
        }
    }

    pub fn stroke_rounded_rect(&self, r: Rect, radius: f32, color: u32, width: f32) {
        let path = self.rounded_path(r, radius);
        unsafe {
            let mut pen: *mut GpPen = null_mut();
            GdipCreatePen1(color, self.s(width), UNIT_PIXEL, &mut pen);
            GdipDrawPath(self.g, pen, path);
            GdipDeletePen(pen);
            GdipDeletePath(path);
        }
    }

    pub fn fill_circle(&self, cx: f32, cy: f32, radius: f32, color: u32) {
        unsafe {
            let mut brush: *mut GpSolidFill = null_mut();
            GdipCreateSolidFill(color, &mut brush);
            let r = self.s(radius);
            GdipFillEllipse(self.g, brush as *mut GpBrush, self.s(cx) - r, self.s(cy) - r, r * 2.0, r * 2.0);
            GdipDeleteBrush(brush as *mut GpBrush);
        }
    }

    pub fn fill_ellipse(&self, x: f32, y: f32, w: f32, h: f32, color: u32) {
        unsafe {
            let mut brush: *mut GpSolidFill = null_mut();
            GdipCreateSolidFill(color, &mut brush);
            GdipFillEllipse(self.g, brush as *mut GpBrush, self.s(x), self.s(y), self.s(w), self.s(h));
            GdipDeleteBrush(brush as *mut GpBrush);
        }
    }

    /// True feathered radial glow with zero hard banding edges (GDI+ PathGradientBrush).
    pub fn fill_radial_glow(&self, cx: f32, cy: f32, rx: f32, ry: f32, center_color: u32) {
        unsafe {
            let mut path: *mut GpPath = null_mut();
            GdipCreatePath(0, &mut path);
            GdipAddPathEllipse(
                path,
                self.s(cx - rx),
                self.s(cy - ry),
                self.s(rx * 2.0),
                self.s(ry * 2.0),
            );
            let mut brush: *mut GpPathGradient = null_mut();
            GdipCreatePathGradientFromPath(path, &mut brush);
            let center = PointF { X: self.s(cx), Y: self.s(cy) };
            GdipSetPathGradientCenterPoint(brush, &center);
            GdipSetPathGradientCenterColor(brush, center_color);
            let mut surround = [center_color & 0x00FF_FFFF];
            let mut count = 1i32;
            GdipSetPathGradientSurroundColorsWithCount(brush, surround.as_mut_ptr(), &mut count);
            GdipSetPathGradientFocusScales(brush, 0.05, 0.05);
            GdipFillPath(self.g, brush as *mut GpBrush, path);
            GdipDeleteBrush(brush as *mut GpBrush);
            GdipDeletePath(path);
        }
    }

    /// Seamless cubic Bézier curve path (zero segment overlap dots).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_bezier(
        &self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        x3: f32,
        y3: f32,
        color: u32,
        width: f32,
    ) {
        unsafe {
            let mut path: *mut GpPath = null_mut();
            GdipCreatePath(0, &mut path);
            GdipStartPathFigure(path);
            GdipAddPathBezier(
                path,
                self.s(x0),
                self.s(y0),
                self.s(x1),
                self.s(y1),
                self.s(x2),
                self.s(y2),
                self.s(x3),
                self.s(y3),
            );
            let mut pen: *mut GpPen = null_mut();
            GdipCreatePen1(color, self.s(width), UNIT_PIXEL, &mut pen);
            GdipSetPenStartCap(pen, LINE_CAP_ROUND);
            GdipSetPenEndCap(pen, LINE_CAP_ROUND);
            GdipSetPenLineJoin(pen, LINE_JOIN_ROUND);
            GdipDrawPath(self.g, pen, path);
            GdipDeletePen(pen);
            GdipDeletePath(path);
        }
    }

    pub fn stroke_circle(&self, cx: f32, cy: f32, radius: f32, color: u32, width: f32) {
        self.stroke_rounded_rect(
            Rect::new(cx - radius, cy - radius, radius * 2.0, radius * 2.0),
            radius,
            color,
            width,
        );
    }

    pub fn draw_line(&self, x1: f32, y1: f32, x2: f32, y2: f32, color: u32, width: f32) {
        unsafe {
            let mut pen: *mut GpPen = null_mut();
            GdipCreatePen1(color, self.s(width), UNIT_PIXEL, &mut pen);
            GdipSetPenStartCap(pen, LINE_CAP_ROUND);
            GdipSetPenEndCap(pen, LINE_CAP_ROUND);
            GdipSetPenLineJoin(pen, LINE_JOIN_ROUND);
            GdipDrawLine(self.g, pen, self.s(x1), self.s(y1), self.s(x2), self.s(y2));
            GdipDeletePen(pen);
        }
    }

    pub fn draw_polygon(&self, pts: &[(f32, f32)], color: u32) {
        if pts.len() < 3 {
            return;
        }
        unsafe {
            let mut path: *mut GpPath = null_mut();
            GdipCreatePath(0, &mut path);
            GdipStartPathFigure(path);
            for w in pts.windows(2) {
                windows_sys::Win32::Graphics::GdiPlus::GdipAddPathLine(
                    path,
                    self.s(w[0].0),
                    self.s(w[0].1),
                    self.s(w[1].0),
                    self.s(w[1].1),
                );
            }
            GdipClosePathFigure(path);
            let mut brush: *mut GpSolidFill = null_mut();
            GdipCreateSolidFill(color, &mut brush);
            GdipFillPath(self.g, brush as *mut GpBrush, path);
            GdipDeleteBrush(brush as *mut GpBrush);
            GdipDeletePath(path);
        }
    }

    pub fn draw_sprite(&self, sprite: &Sprite, dst: Rect) {
        unsafe {
            GdipDrawImageRectRectI(
                self.g,
                sprite.bitmap as *mut _,
                self.s(dst.x).round() as i32,
                self.s(dst.y).round() as i32,
                self.s(dst.w).round() as i32,
                self.s(dst.h).round() as i32,
                0,
                0,
                sprite.width,
                sprite.height,
                UNIT_PIXEL,
                null(),
                0,
                null_mut(),
            );
        }
    }

    pub fn draw_glow_pill(&self, r: Rect, radius: f32, intensity: f32) {
        let layers = [
            (10.0, 22.0, argb((22.0 * intensity) as u8, 224, 24, 152)),
            (6.0, 14.0, argb((36.0 * intensity) as u8, 244, 52, 134)),
            (3.0, 8.0, argb((48.0 * intensity) as u8, 255, 110, 68)),
        ];
        for (pad, _, col) in layers {
            self.fill_rounded_rect(r.inflate(pad, pad * 0.65), radius + pad * 0.5, col);
        }
    }

    pub fn draw_cta_button(&self, r: Rect, label: &str, hover: f32, enabled: bool) {
        let radius = r.h * 0.5;
        if enabled {
            self.draw_glow_pill(r, radius, 0.85 + hover * 0.45);
            let c0 = lerp_color(COLOR_VIOLET, 0xFFB8_38FF, hover);
            let c1 = lerp_color(COLOR_MAGENTA, 0xFFFF_2EA4, hover);
            let c2 = lerp_color(COLOR_CORAL, 0xFFFF_9258, hover);
            self.fill_rounded_grad_h(r, radius, &[c0, c1, c2], &[0.0, 0.48, 1.0]);
            // Subtle top glass specular highlight
            self.stroke_rounded_rect(r, radius, argb((55.0 + hover * 45.0) as u8, 255, 255, 255), 1.0);
            self.draw_text(label, r, 15.5, true, COLOR_WHITE, 1, 1, false);
        } else {
            self.fill_rounded_rect(r, radius, argb(70, 255, 255, 255));
            self.stroke_rounded_rect(r, radius, argb(40, 255, 255, 255), 1.0);
            self.draw_text(label, r, 15.5, true, argb(130, 255, 255, 255), 1, 1, false);
        }
    }

    pub fn draw_glass_pill(&self, r: Rect, hover: f32, active: bool) {
        let radius = r.h * 0.5;
        if active {
            self.fill_rounded_grad_h(r, radius, &[COLOR_VIOLET, COLOR_MAGENTA, COLOR_CORAL], &[0.0, 0.5, 1.0]);
            self.stroke_rounded_rect(r, radius, argb(70, 255, 255, 255), 1.0);
        } else {
            let bg_a = (118.0 + hover * 44.0) as u8;
            let brd_a = (28.0 + hover * 45.0) as u8;
            self.fill_rounded_rect(r, radius, argb(bg_a, 16, 8, 28));
            self.stroke_rounded_rect(r, radius, argb(brd_a, 255, 225, 250), 1.0);
        }
    }

    pub fn draw_checkbox(&self, x: f32, y: f32, size: f32, checked: bool) {
        let box_r = Rect::new(x, y, size, size);
        let rad = 5.5;
        if checked {
            self.fill_rounded_grad_h(box_r, rad, &[COLOR_MAGENTA, COLOR_CORAL], &[0.0, 1.0]);
            // Crisp checkmark
            let x1 = x + size * 0.25;
            let y1 = y + size * 0.52;
            let x2 = x + size * 0.44;
            let y2 = y + size * 0.72;
            let x3 = x + size * 0.76;
            let y3 = y + size * 0.31;
            self.draw_line(x1, y1, x2, y2, COLOR_WHITE, 2.0);
            self.draw_line(x2, y2, x3, y3, COLOR_WHITE, 2.0);
        } else {
            self.fill_rounded_rect(box_r, rad, argb(90, 20, 12, 34));
            self.stroke_rounded_rect(box_r, rad, argb(95, 225, 205, 240), 1.2);
        }
    }

    pub fn draw_radio(&self, cx: f32, cy: f32, r: f32, selected: bool) {
        if selected {
            self.fill_circle(cx, cy, r, COLOR_MAGENTA);
            self.fill_circle(cx, cy, r * 0.42, COLOR_WHITE);
        } else {
            self.fill_circle(cx, cy, r, argb(90, 20, 12, 34));
            self.stroke_circle(cx, cy, r, argb(100, 225, 205, 240), 1.3);
        }
    }

    pub fn draw_close_x(&self, cx: f32, cy: f32, half: f32, color: u32) {
        self.draw_line(cx - half, cy - half, cx + half, cy + half, color, 1.6);
        self.draw_line(cx + half, cy - half, cx - half, cy + half, color, 1.6);
    }

    pub fn draw_chevron_left(&self, cx: f32, cy: f32, size: f32, color: u32) {
        self.draw_line(cx + size * 0.35, cy - size * 0.6, cx - size * 0.35, cy, color, 1.7);
        self.draw_line(cx - size * 0.35, cy, cx + size * 0.35, cy + size * 0.6, color, 1.7);
    }

    pub fn draw_chevron_right(&self, cx: f32, cy: f32, size: f32, color: u32) {
        self.draw_line(cx - size * 0.35, cy - size * 0.6, cx + size * 0.35, cy, color, 1.7);
        self.draw_line(cx + size * 0.35, cy, cx - size * 0.35, cy + size * 0.6, color, 1.7);
    }

    /// align: 0=Near, 1=Center, 2=Far
    #[allow(clippy::too_many_arguments)]
    pub fn draw_text(
        &self,
        text: &str,
        rect: Rect,
        size_px: f32,
        bold: bool,
        color: u32,
        h_align: i32,
        v_align: i32,
        path_ellipsis: bool,
    ) {
        let wide: Vec<u16> = text.encode_utf16().collect();
        if wide.is_empty() {
            return;
        }
        let fam_primary: Vec<u16> = "Segoe UI Variable Display\0".encode_utf16().collect();
        let fam_fallback: Vec<u16> = "Segoe UI\0".encode_utf16().collect();
        unsafe {
            let mut family: *mut GpFontFamily = null_mut();
            if GdipCreateFontFamilyFromName(fam_primary.as_ptr(), null_mut(), &mut family) != 0 || family.is_null() {
                GdipCreateFontFamilyFromName(fam_fallback.as_ptr(), null_mut(), &mut family);
            }
            if family.is_null() {
                return;
            }
            let style = if bold { 1 } else { 0 };
            let mut font: *mut GpFont = null_mut();
            GdipCreateFont(family, self.s(size_px), style, UNIT_PIXEL, &mut font);

            let mut fmt: *mut GpStringFormat = null_mut();
            GdipCreateStringFormat(0, 0, &mut fmt);
            GdipSetStringFormatAlign(fmt, h_align);
            GdipSetStringFormatLineAlign(fmt, v_align);
            GdipSetStringFormatFlags(fmt, STRING_FORMAT_NO_WRAP);
            GdipSetStringFormatTrimming(
                fmt,
                if path_ellipsis {
                    TRIMMING_ELLIPSIS_PATH
                } else {
                    TRIMMING_ELLIPSIS_CHAR
                },
            );

            let mut brush: *mut GpSolidFill = null_mut();
            GdipCreateSolidFill(color, &mut brush);
            let layout = RectF {
                X: self.s(rect.x),
                Y: self.s(rect.y),
                Width: self.s(rect.w),
                Height: self.s(rect.h),
            };
            GdipDrawString(
                self.g,
                wide.as_ptr(),
                wide.len() as i32,
                font,
                &layout,
                fmt,
                brush as *mut GpBrush,
            );

            GdipDeleteBrush(brush as *mut GpBrush);
            GdipDeleteStringFormat(fmt);
            GdipDeleteFont(font);
            GdipDeleteFontFamily(family);
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        if !self.g.is_null() {
            unsafe {
                GdipDeleteGraphics(self.g);
            }
        }
    }
}
