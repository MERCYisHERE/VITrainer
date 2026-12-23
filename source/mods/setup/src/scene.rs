use crate::gfx::{argb, Canvas, Rect, Sprite};

/// Draws the full-bleed Madify-inspired Vice City midnight atmospheric canvas:
/// starry violet sky, warm magenta-coral dusk horizon, distant coastal ridges &
/// glowing Vice City skyline silhouette, dark bay reflection, VITrainer's dual
/// neon horizon laser beams, and gently rising glowing embers.
pub fn draw_vice_backdrop(c: &Canvas, w: f32, h: f32, time_s: f32) {
    // 1. Deep Vice midnight sky -> sunset dusk horizon -> dark reflective bay
    let horizon_y = h * 0.72;
    c.fill_rect_grad_v(
        Rect::new(0.0, 0.0, w, horizon_y + 12.0),
        &[
            argb(255, 7, 3, 18),
            argb(255, 19, 6, 36),
            argb(255, 45, 11, 56),
            argb(255, 96, 22, 66),
        ],
        &[0.0, 0.44, 0.78, 1.0],
    );
    // Dark bay water below horizon
    c.fill_rect_grad_v(
        Rect::new(0.0, horizon_y, w, h - horizon_y + 2.0),
        &[
            argb(255, 42, 11, 46),
            argb(255, 16, 5, 28),
            argb(255, 7, 3, 14),
        ],
        &[0.0, 0.40, 1.0],
    );

    // 2. Smooth feathered atmospheric dusk glows (true radial gradient, zero hard rings!)
    let glow_pulse = 0.90 + 0.10 * (time_s * 1.1).sin();
    let gx = w * 0.78;
    let gy = horizon_y - 16.0;
    c.fill_radial_glow(gx, gy, 340.0, 180.0, argb((92.0 * glow_pulse) as u8, 210, 26, 138));
    c.fill_radial_glow(gx + 14.0, gy + 8.0, 200.0, 110.0, argb((115.0 * glow_pulse) as u8, 255, 96, 62));
    c.fill_radial_glow(gx + 18.0, gy + 12.0, 96.0, 56.0, argb((85.0 * glow_pulse) as u8, 255, 168, 92));

    // Left soft violet nebula glow
    c.fill_radial_glow(w * 0.10, horizon_y - 10.0, 280.0, 155.0, argb(76, 157, 20, 255));

    // 3. Deterministic twinkling starfield across upper sky
    for i in 0..88u32 {
        let sx = hash01(i.wrapping_mul(2654435761)) * w;
        let sy = hash01(i.wrapping_mul(2246822519) ^ 0x55AA) * (horizon_y * 0.80);
        let phase = hash01(i.wrapping_mul(3266489917)) * 6.28318;
        let twinkle = 0.45 + 0.55 * (time_s * (1.1 + (i % 5) as f32 * 0.3) + phase).sin();
        let rad = if i % 9 == 0 { 1.35 } else if i % 3 == 0 { 0.95 } else { 0.65 };
        let alpha = ((45.0 + 135.0 * twinkle) * (1.0 - sy / (horizon_y * 1.05))).clamp(10.0, 190.0) as u8;
        let col = if i % 11 == 0 {
            argb(alpha, 255, 190, 235)
        } else if i % 13 == 0 {
            argb(alpha, 255, 205, 165)
        } else {
            argb(alpha, 235, 225, 255)
        };
        c.fill_circle(sx, sy, rad, col);
    }

    // 4. Far distant ridge silhouette (left to center-right)
    let ridge_pts = [
        (0.0, horizon_y + 6.0),
        (0.0, horizon_y - 26.0),
        (w * 0.12, horizon_y - 44.0),
        (w * 0.25, horizon_y - 34.0),
        (w * 0.39, horizon_y - 20.0),
        (w * 0.54, horizon_y - 12.0),
        (w * 0.68, horizon_y - 28.0),
        (w * 0.84, horizon_y - 54.0),
        (w, horizon_y - 68.0),
        (w, horizon_y + 6.0),
    ];
    c.draw_polygon(&ridge_pts, argb(205, 31, 10, 44));

    // 5. Right-side Vice City Art-Deco Coastal Skyline Silhouette
    let skyline_col = argb(245, 16, 6, 26);
    let bldgs: &[(f32, f32, f32)] = &[
        (0.67, 16.0, 26.0),
        (0.695, 22.0, 46.0),
        (0.725, 18.0, 34.0),
        (0.750, 28.0, 74.0),
        (0.788, 22.0, 56.0),
        (0.818, 30.0, 92.0),
        (0.858, 20.0, 62.0),
        (0.885, 26.0, 80.0),
        (0.922, 24.0, 48.0),
        (0.955, 36.0, 58.0),
    ];
    for &(xf, bw, bh) in bldgs {
        let bx = w * xf;
        let by = horizon_y - bh + 2.0;
        c.fill_rect(Rect::new(bx, by, bw, bh + 4.0), skyline_col);
        // Spire on tallest towers
        if bh >= 74.0 {
            c.draw_line(bx + bw * 0.5, by, bx + bw * 0.5, by - 14.0, skyline_col, 2.0);
        }
        // Warm distant city window dots + water shimmer
        let cols = (bw / 7.0).max(2.0) as i32;
        let rows = (bh / 10.0).max(2.0) as i32;
        for r in 1..rows {
            for col_i in 0..cols {
                let hval = hash01(((xf * 1000.0) as u32).wrapping_mul(31) ^ (r as u32 * 97 + col_i as u32 * 17));
                if hval > 0.64 {
                    let wx = bx + 3.5 + col_i as f32 * 6.0;
                    let wy = by + 4.0 + r as f32 * 8.5;
                    let wc = if hval > 0.86 {
                        argb(175, 255, 120, 185)
                    } else {
                        argb(190, 255, 185, 115)
                    };
                    c.fill_rect(Rect::new(wx, wy, 2.2, 2.2), wc);
                }
            }
        }
    }

    // Subtle coastline city lights right along the waterline + water reflections
    for i in 0..28u32 {
        let lx = w * 0.64 + hash01(i * 199 + 7) * (w * 0.35);
        let ly = horizon_y + 1.0;
        let shimmer = 0.6 + 0.4 * (time_s * 2.2 + i as f32).sin();
        let col = if i % 3 == 0 {
            argb((180.0 * shimmer) as u8, 255, 90, 175)
        } else {
            argb((195.0 * shimmer) as u8, 255, 175, 95)
        };
        c.fill_circle(lx, ly, 1.6, col);
        // Vertical water reflection streak
        let ref_h = 12.0 + hash01(i * 313) * 34.0;
        c.draw_line(lx, ly + 4.0, lx, ly + ref_h, argb((42.0 * shimmer) as u8, 255, 120, 155), 1.4);
    }

    // 6. VITrainer's signature dual sweeping neon horizon beams (coral top, magenta bottom)
    draw_neon_beam(
        c,
        w,
        horizon_y - 18.0,
        horizon_y + 4.0,
        horizon_y + 1.0,
        argb(225, 255, 118, 68),
        argb(58, 255, 100, 60),
    );
    draw_neon_beam(
        c,
        w,
        horizon_y + 42.0,
        horizon_y + 12.0,
        horizon_y + 1.0,
        argb(215, 255, 36, 172),
        argb(54, 210, 24, 255),
    );

    // 7. Foreground dark shoreline framing at very bottom (like Madify's dark bottom ridge)
    let fore_pts = [
        (0.0, h),
        (0.0, h - 18.0),
        (w * 0.08, h - 24.0),
        (w * 0.18, h - 14.0),
        (w * 0.31, h - 20.0),
        (w * 0.45, h - 12.0),
        (w * 0.62, h - 18.0),
        (w * 0.78, h - 25.0),
        (w * 0.90, h - 16.0),
        (w, h - 22.0),
        (w, h),
    ];
    c.draw_polygon(&fore_pts, argb(235, 8, 3, 14));

    // 8. Soft floating neon embers/sparks rising gently (Madify touch!)
    for i in 0..16u32 {
        let seed = hash01(i * 997 + 13);
        let speed = 0.04 + hash01(i * 443) * 0.05;
        let life = (time_s * speed + seed).fract();
        let ex = w * (0.58 + hash01(i * 773) * 0.38) + (time_s * 0.7 + i as f32).sin() * 14.0;
        let ey = horizon_y + 20.0 - life * (h * 0.52);
        let fade = (life * 4.0).min(1.0) * ((1.0 - life) * 2.5).min(1.0);
        let a = (155.0 * fade) as u8;
        let rad = 1.2 + hash01(i * 613) * 1.4;
        let col = if i % 2 == 0 {
            argb(a, 255, 132, 78)
        } else {
            argb(a, 255, 64, 178)
        };
        c.fill_circle(ex, ey, rad, col);
    }
}

fn draw_neon_beam(
    c: &Canvas,
    w: f32,
    y_start: f32,
    y_mid: f32,
    y_end: f32,
    core_col: u32,
    glow_col: u32,
) {
    let x_end = w * 0.85;
    let x1 = x_end * 0.33;
    let x2 = x_end * 0.68;
    let cy1 = y_start + (y_mid - y_start) * 0.72;
    let cy2 = y_mid + (y_end - y_mid) * 0.62;
    // Soft outer glow + tight inner glow + crisp luminous core (all single seamless Bézier curves!)
    let ga_soft = (((glow_col >> 24) & 0xFF) as f32 * 0.50) as u8;
    let soft = (glow_col & 0x00FF_FFFF) | ((ga_soft as u32) << 24);
    c.draw_bezier(-6.0, y_start, x1, cy1, x2, cy2, x_end, y_end, soft, 9.5);
    c.draw_bezier(-6.0, y_start, x1, cy1, x2, cy2, x_end, y_end, glow_col, 4.2);
    c.draw_bezier(-6.0, y_start, x1, cy1, x2, cy2, x_end, y_end, core_col, 1.5);
}

/// Concentric translucent glowing halo rings + user's crisp VI emblem (exact Madify hero centerpiece!)
pub fn draw_hero_emblem(c: &Canvas, cx: f32, cy: f32, emblem: Option<&Sprite>, time_s: f32, pulsing: bool) {
    let pulse = if pulsing {
        1.0 + 0.045 * (time_s * 3.2).sin()
    } else {
        1.0 + 0.015 * (time_s * 1.4).sin()
    };
    let rings: &[(f32, u8, u8, u8, u8)] = &[
        (78.0, 14, 175, 32, 195),
        (64.0, 22, 198, 28, 172),
        (50.0, 32, 224, 34, 150),
        (36.0, 44, 245, 52, 134),
    ];
    for &(r, a, rr, gg, bb) in rings {
        c.fill_circle(cx, cy, r * pulse, argb(a, rr, gg, bb));
    }
    if let Some(sp) = emblem {
        let size = 94.0;
        c.draw_sprite(sp, Rect::new(cx - size * 0.5, cy - size * 0.5, size, size));
    }
}

/// Success checkmark ring inside glowing green/violet halo (Madify finish screen!)
pub fn draw_status_emblem(c: &Canvas, cx: f32, cy: f32, success: bool, time_s: f32) {
    let pulse = 1.0 + 0.02 * (time_s * 2.0).sin();
    let (r, g, b) = if success { (52, 211, 153) } else { (248, 113, 113) };
    for &(rad, a) in &[(72.0, 14u8), (56.0, 24), (42.0, 38)] {
        c.fill_circle(cx, cy, rad * pulse, argb(a, r, g, b));
    }
    c.stroke_circle(cx, cy, 34.0, argb(230, r, g, b), 2.5);
    if success {
        c.draw_line(cx - 14.0, cy + 1.0, cx - 3.0, cy + 12.0, argb(255, 255, 255, 255), 3.4);
        c.draw_line(cx - 3.0, cy + 12.0, cx + 16.0, cy - 10.0, argb(255, 255, 255, 255), 3.4);
    } else {
        c.draw_line(cx, cy - 12.0, cx, cy + 4.0, argb(255, 255, 255, 255), 3.4);
        c.fill_circle(cx, cy + 12.5, 2.2, argb(255, 255, 255, 255));
    }
}

fn hash01(mut x: u32) -> f32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846C_A68B);
    x ^= x >> 16;
    (x & 0x00FF_FFFF) as f32 / 16_777_215.0
}
