//! Drawing in logical units, which is what makes one layout fit every screen.
//!
//! The screen's short side is 720 units and its long side at least 960:
//! `scale` maps units to window points, so a 640×480 handheld, a 1280×720
//! window and a 4K monitor all see 720 units of height, a portrait 480×640
//! panel sees 720 units of width, and wider screens get more units. `dpi`
//! maps points to pixels on high-density displays.

use crate::platform::fonts::{Fonts, Weight};
use crate::theme::{alpha, ColorScheme, Theme};
use raylib_sys::{self as ffi, Color, Rectangle, Vector2};
use std::ffi::CString;

/// Logical units along the screen's short side.
pub const SHORT_SIDE: f32 = 720.0;
/// The fewest logical units along the long side.
pub const MIN_LONG_SIDE: f32 = 960.0;

/// The scale and logical size for a window of `sw`×`sh` points.
pub fn logical_size(sw: f32, sh: f32) -> (f32, f32, f32) {
    let (short, long) = if sh <= sw { (sh, sw) } else { (sw, sh) };
    let scale = (short / SHORT_SIDE).min(long / MIN_LONG_SIDE).max(0.05);
    (scale, sw / scale, sh / scale)
}

/// Measures text, so layout can wrap and fit it without a window in tests.
pub trait Measure {
    /// The width of `text` in logical units.
    fn text_width(&mut self, text: &str, size: f32, weight: Weight) -> f32;
}

/// `text` shortened with an ellipsis to fit `max_w`.
pub fn fit(m: &mut dyn Measure, text: &str, max_w: f32, size: f32, weight: Weight) -> String {
    if m.text_width(text, size, weight) <= max_w {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let candidate: String = chars[..mid].iter().collect::<String>() + "…";
        if m.text_width(&candidate, size, weight) <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    chars[..lo].iter().collect::<String>().trim_end().to_string() + "…"
}

/// Splits `text` into lines no wider than `max_w`, between words or CJK characters.
pub fn wrap(m: &mut dyn Measure, text: &str, max_w: f32, size: f32, weight: Weight) -> Vec<String> {
    let mut lines = Vec::new();
    for para in text.split('\n') {
        let mut tokens: Vec<String> = Vec::new();
        let mut word = String::new();
        for c in para.chars() {
            if c.is_ascii_alphanumeric() || "'-./<>_@:,;!?)]}\"".contains(c) {
                word.push(c);
            } else if "，。！？、；：）」』》".contains(c) && (!word.is_empty() || !tokens.is_empty()) {
                // Lean Workshop: CJK closing punctuation never starts a line.
                if !word.is_empty() {
                    tokens.push(std::mem::take(&mut word));
                }
                tokens.last_mut().unwrap().push(c);
            } else {
                if !word.is_empty() {
                    tokens.push(std::mem::take(&mut word));
                }
                tokens.push(c.to_string());
            }
        }
        if !word.is_empty() {
            tokens.push(word);
        }
        // A word wider than the line (a URL, a file name) breaks between characters.
        let tokens: Vec<String> = tokens
            .into_iter()
            .flat_map(|tok| {
                if m.text_width(&tok, size, weight) <= max_w {
                    return vec![tok];
                }
                let mut parts = vec![String::new()];
                for c in tok.chars() {
                    let last = parts.last_mut().unwrap();
                    let mut next = last.clone();
                    next.push(c);
                    if !last.is_empty() && m.text_width(&next, size, weight) > max_w {
                        parts.push(c.to_string());
                    } else {
                        *last = next;
                    }
                }
                parts
            })
            .collect();
        let mut line = String::new();
        for tok in tokens {
            let candidate = format!("{line}{tok}");
            if !line.is_empty() && m.text_width(candidate.trim_end(), size, weight) > max_w {
                lines.push(line.trim_end().to_string());
                line = tok.trim_start().to_string();
            } else {
                line = candidate;
            }
        }
        lines.push(line.trim_end().to_string());
    }
    lines
}

// Lean Workshop: shared 128x128 procedural shape atlas (antialiased disc + white
// center texel, soft shadow disc, radial glow disc) so circles, rounded rects,
// drop shadows, lines and glows draw in 4-36 vertices in one batched texture.
const ATLAS_SIZE: usize = 128;
const ATLAS_F: f32 = ATLAS_SIZE as f32;
const DISC_R: f32 = 29.0;
const DISC_SPAN: f32 = 30.5;
const STAR_R: f32 = 28.0;
const STAR_SPAN: f32 = 30.0;
const WHITE_UV: f32 = 32.0 / ATLAS_F;

struct ShapeAtlas {
    tex: ffi::Texture2D,
}

fn star_polygon(cx: f32, cy: f32, radius: f32) -> Vec<(f32, f32)> {
    use std::f32::consts::{FRAC_PI_2, PI, TAU};
    let inner = radius * 0.5;
    let round = radius * 0.16;
    let step = TAU / 10.0;
    let tip = (radius, 0.0);
    let valley = (inner * step.cos(), inner * step.sin());
    let (ex, ey) = (valley.0 - tip.0, valley.1 - tip.1);
    let half = (ey.abs() / (ex * ex + ey * ey).sqrt()).asin();
    let center = radius - round / half.sin();
    let sweep = FRAC_PI_2 - half;
    let arc = 4;
    let mut points = Vec::with_capacity(5 * (arc + 2));
    for index in 0..5 {
        let angle = index as f32 * TAU / 5.0 - FRAC_PI_2;
        let (ox, oy) = (cx + angle.cos() * center, cy + angle.sin() * center);
        for k in 0..=arc {
            let theta = angle - sweep + 2.0 * sweep * k as f32 / arc as f32;
            points.push((ox + theta.cos() * round, oy + theta.sin() * round));
        }
        let between = angle + PI / 5.0;
        points.push((cx + between.cos() * inner, cy + between.sin() * inner));
    }
    points
}

fn polygon_sdf(x: f32, y: f32, pts: &[(f32, f32)]) -> f32 {
    let mut inside = false;
    let mut min_sq = f32::INFINITY;
    let n = pts.len();
    for i in 0..n {
        let (ax, ay) = pts[i];
        let (bx, by) = pts[(i + 1) % n];
        if (ay > y) != (by > y) {
            let ix = ax + (y - ay) * (bx - ax) / (by - ay);
            if x < ix {
                inside = !inside;
            }
        }
        let (dx, dy) = (bx - ax, by - ay);
        let len_sq = dx * dx + dy * dy;
        let t = if len_sq > 1e-12 { (((x - ax) * dx + (y - ay) * dy) / len_sq).clamp(0.0, 1.0) } else { 0.0 };
        let d_sq = (x - (ax + dx * t)).powi(2) + (y - (ay + dy * t)).powi(2);
        if d_sq < min_sq {
            min_sq = d_sq;
        }
    }
    let dist = min_sq.sqrt();
    if inside { -dist } else { dist }
}

fn shape_atlas_pixels() -> Vec<Color> {
    let star_pts = star_polygon(96.0, 96.0, STAR_R);
    let mut pixels = vec![Color { r: 255, g: 255, b: 255, a: 0 }; ATLAS_SIZE * ATLAS_SIZE];
    for py in 0..ATLAS_SIZE {
        let row = py * ATLAS_SIZE;
        let fy = py as f32 + 0.5;
        for px in 0..ATLAS_SIZE {
            let fx = px as f32 + 0.5;
            let cov = if px < 64 && py < 64 {
                // Tile (0, 0): crisp antialiased disc centered at (32, 32), R = 29.
                let d = (fx - 32.0).hypot(fy - 32.0) - DISC_R;
                (0.5 - d).clamp(0.0, 1.0)
            } else if px >= 64 && py < 64 {
                // Tile (1, 0): soft drop shadow disc centered at (96, 32), fade 14..30.
                let d = (fx - 96.0).hypot(fy - 32.0);
                let t = ((d - 14.0) / 16.0).clamp(0.0, 1.0);
                (1.0 - t) * (1.0 - t)
            } else if px < 64 && py >= 64 {
                // Tile (0, 1): linear radial glow centered at (32, 96), fade 0..30.
                let t = ((fx - 32.0).hypot(fy - 96.0) / 30.0).clamp(0.0, 1.0);
                1.0 - t
            } else {
                // Tile (1, 1): antialiased 5-pointed rounded star centered at (96, 96), R = 28.
                (0.5 - polygon_sdf(fx, fy, &star_pts)).clamp(0.0, 1.0)
            };
            pixels[row + px].a = (cov * 255.0).round() as u8;
        }
    }
    pixels
}

impl ShapeAtlas {
    fn new() -> Self {
        if !unsafe { ffi::IsWindowReady() } {
            return Self { tex: ffi::Texture2D { id: 0, width: 0, height: 0, mipmaps: 0, format: 0 } };
        }
        let mut pixels = shape_atlas_pixels();
        let image = ffi::Image {
            data: pixels.as_mut_ptr().cast(),
            width: ATLAS_SIZE as i32,
            height: ATLAS_SIZE as i32,
            mipmaps: 1,
            format: ffi::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8 as i32,
        };
        let tex = unsafe {
            let tex = ffi::LoadTextureFromImage(image);
            if tex.id != 0 {
                ffi::SetTextureFilter(tex, ffi::TextureFilter::TEXTURE_FILTER_BILINEAR as i32);
                ffi::SetTextureWrap(tex, ffi::TextureWrap::TEXTURE_WRAP_CLAMP as i32);
            }
            tex
        };
        Self { tex }
    }

    fn emit_quad(x0: f32, y0: f32, x1: f32, y1: f32, u0: f32, v0: f32, u1: f32, v1: f32) {
        unsafe {
            ffi::rlTexCoord2f(u0, v0);
            ffi::rlVertex2f(x0, y0);
            ffi::rlTexCoord2f(u0, v1);
            ffi::rlVertex2f(x0, y1);
            ffi::rlTexCoord2f(u1, v1);
            ffi::rlVertex2f(x1, y1);
            ffi::rlTexCoord2f(u1, v0);
            ffi::rlVertex2f(x1, y0);
        }
    }

    fn draw_9slice(&self, xs: [f32; 4], ys: [f32; 4], us: [f32; 4], vs: [f32; 4], c: Color, skip_center: bool) {
        unsafe {
            ffi::rlSetTexture(self.tex.id);
            ffi::rlBegin(ffi::RL_QUADS as i32);
            ffi::rlNormal3f(0.0, 0.0, 1.0);
            ffi::rlColor4ub(c.r, c.g, c.b, c.a);
            for iy in 0..3 {
                let (y0, y1) = (ys[iy], ys[iy + 1]);
                if y1 <= y0 + 0.01 {
                    continue;
                }
                for ix in 0..3 {
                    if skip_center && ix == 1 && iy == 1 {
                        continue;
                    }
                    let (x0, x1) = (xs[ix], xs[ix + 1]);
                    if x1 <= x0 + 0.01 {
                        continue;
                    }
                    Self::emit_quad(x0, y0, x1, y1, us[ix], vs[iy], us[ix + 1], vs[iy + 1]);
                }
            }
            ffi::rlEnd();
            ffi::rlSetTexture(0);
        }
    }
}

impl Drop for ShapeAtlas {
    fn drop(&mut self) {
        if self.tex.id != 0 {
            unsafe { ffi::UnloadTexture(self.tex) };
        }
    }
}

pub struct Painter {
    pub scale: f32,
    pub dpi: f32,
    /// Logical width and height.
    pub w: f32,
    pub h: f32,
    pub theme: Theme,
    pub fonts: Fonts,
    /// Seconds since start, for animations.
    pub time: f64,
    /// How strongly the focus pulses, 0–1: it settles once the user stops, so
    /// an idle screen stays still and need not be redrawn.
    pub pulse: f32,
    /// Multiplies the opacity of everything drawn, for fading elements.
    pub opacity: f32,
    /// Moves everything drawn, in logical units, for sliding elements.
    pub origin: (f32, f32),
    /// Active clip rectangles in logical units, innermost last.
    clips: Vec<crate::geom::Rect>,
    widths: std::collections::HashMap<(String, u32, Weight), f32>,
    shapes: std::cell::RefCell<Option<ShapeAtlas>>,
}

fn v2(x: f32, y: f32) -> Vector2 {
    Vector2 { x, y }
}

fn segments(radius_px: f32) -> i32 {
    // Lean Workshop: keep >= 4 because raylib treats segments < 4 in
    // DrawRectangleRoundedLinesEx as auto-tessellation (12-20+ segs/corner).
    ((radius_px * 0.25).ceil() as i32).clamp(4, 5)
}

impl Measure for Painter {
    fn text_width(&mut self, text: &str, size: f32, weight: Weight) -> f32 {
        self.measure(text, size, weight)
    }
}

impl Painter {
    pub fn new(fonts: Fonts, theme: Theme) -> Painter {
        let mut p = Painter {
            scale: 1.0,
            dpi: 1.0,
            w: MIN_LONG_SIDE,
            h: SHORT_SIDE,
            theme,
            fonts,
            time: 0.0,
            pulse: 1.0,
            opacity: 1.0,
            origin: (0.0, 0.0),
            clips: Vec::new(),
            widths: std::collections::HashMap::new(),
            shapes: std::cell::RefCell::new(None),
        };
        p.resize();
        p
    }

    fn with_atlas<R>(&self, f: impl FnOnce(&ShapeAtlas) -> R) -> Option<R> {
        let mut slot = self.shapes.borrow_mut();
        let atlas = slot.get_or_insert_with(ShapeAtlas::new);
        (atlas.tex.id != 0).then(|| f(atlas))
    }

    pub fn colors(&self) -> ColorScheme {
        self.theme.colors
    }

    /// Recomputes the scale from the window size. True when it changed.
    pub fn resize(&mut self) -> bool {
        let (sw, sh) = unsafe { (ffi::GetScreenWidth() as f32, ffi::GetScreenHeight() as f32) };
        let dpi = unsafe { ffi::GetWindowScaleDPI().x }.max(1.0);
        let (scale, w, h) = logical_size(sw.max(1.0), sh.max(1.0));
        let changed = (scale - self.scale).abs() > 1e-4
            || (dpi - self.dpi).abs() > 1e-4
            || (w - self.w).abs() > 0.5
            || (h - self.h).abs() > 0.5;
        if (scale - self.scale).abs() > 1e-4 || (dpi - self.dpi).abs() > 1e-4 {
            // Glyphs are rasterized for one pixel size; a new scale needs new atlases.
            self.fonts.clear();
            self.widths.clear();
        }
        self.scale = scale;
        self.dpi = dpi;
        self.w = w;
        self.h = h;
        changed
    }

    /// Call before each frame: rebuilds font atlases that lack characters seen since.
    pub fn begin_frame(&mut self) {
        if self.fonts.rebuild_if_needed() {
            self.widths.clear();
        }
    }

    /// Converts window points to logical units.
    pub fn to_logical(&self, x: f32, y: f32) -> (f32, f32) {
        (x / self.scale, y / self.scale)
    }

    fn rec(&self, x: f32, y: f32, w: f32, h: f32) -> Rectangle {
        let s = self.scale;
        let (x, y) = (x + self.origin.0, y + self.origin.1);
        Rectangle { x: x * s, y: y * s, width: w * s, height: h * s }
    }

    fn p(&self, x: f32, y: f32) -> Vector2 {
        v2((x + self.origin.0) * self.scale, (y + self.origin.1) * self.scale)
    }

    /// `c` faded by the current opacity.
    fn tint(&self, c: Color) -> Color {
        if self.opacity >= 1.0 {
            c
        } else {
            alpha(c, self.opacity)
        }
    }

    pub fn clear(&self, c: Color) {
        unsafe { ffi::ClearBackground(c) };
    }

    pub fn rect(&self, x: f32, y: f32, w: f32, h: f32, radius: f32, c: Color) {
        let c = self.tint(c);
        if w <= 0.0 || h <= 0.0 || c.a == 0 {
            return;
        }
        let r = self.rec(x, y, w, h);
        // Lean Workshop: batch sharp and rounded rects through the shared ShapeAtlas.
        let rad = (radius * self.scale).min(r.width * 0.5).min(r.height * 0.5);
        if rad <= 3.2 {
            if self
                .with_atlas(|atlas| unsafe {
                    ffi::rlSetTexture(atlas.tex.id);
                    ffi::rlBegin(ffi::RL_QUADS as i32);
                    ffi::rlNormal3f(0.0, 0.0, 1.0);
                    ffi::rlColor4ub(c.r, c.g, c.b, c.a);
                    ShapeAtlas::emit_quad(r.x, r.y, r.x + r.width, r.y + r.height, WHITE_UV, WHITE_UV, WHITE_UV, WHITE_UV);
                    ffi::rlEnd();
                    ffi::rlSetTexture(0);
                })
                .is_none()
            {
                unsafe { ffi::DrawRectangleRec(r, c) };
            }
            return;
        }
        if rad <= 40.0
            && self
                .with_atlas(|atlas| unsafe {
                    // 7-quad rounded rect: 3 top (corners + edge), 1 solid middle band, 3 bottom.
                    let pad = rad * ((DISC_SPAN - DISC_R) / DISC_R);
                    let u0 = (32.0 - DISC_SPAN) / ATLAS_F;
                    let u1 = (32.0 + DISC_SPAN) / ATLAS_F;
                    let (x0, x1, x2, x3) = (r.x - pad, r.x + rad, r.x + r.width - rad, r.x + r.width + pad);
                    let (y0, y1, y2, y3) = (r.y - pad, r.y + rad, r.y + r.height - rad, r.y + r.height + pad);
                    ffi::rlSetTexture(atlas.tex.id);
                    ffi::rlBegin(ffi::RL_QUADS as i32);
                    ffi::rlNormal3f(0.0, 0.0, 1.0);
                    ffi::rlColor4ub(c.r, c.g, c.b, c.a);
                    // Top band
                    ShapeAtlas::emit_quad(x0, y0, x1, y1, u0, u0, WHITE_UV, WHITE_UV);
                    if x2 > x1 + 0.01 {
                        ShapeAtlas::emit_quad(x1, y0, x2, y1, WHITE_UV, u0, WHITE_UV, WHITE_UV);
                    }
                    ShapeAtlas::emit_quad(x2, y0, x3, y1, WHITE_UV, u0, u1, WHITE_UV);
                    // Solid middle band (1 quad instead of 3)
                    if y2 > y1 + 0.01 {
                        ShapeAtlas::emit_quad(r.x, y1, r.x + r.width, y2, WHITE_UV, WHITE_UV, WHITE_UV, WHITE_UV);
                    }
                    // Bottom band
                    ShapeAtlas::emit_quad(x0, y2, x1, y3, u0, WHITE_UV, WHITE_UV, u1);
                    if x2 > x1 + 0.01 {
                        ShapeAtlas::emit_quad(x1, y2, x2, y3, WHITE_UV, WHITE_UV, WHITE_UV, u1);
                    }
                    ShapeAtlas::emit_quad(x2, y2, x3, y3, WHITE_UV, WHITE_UV, u1, u1);
                    ffi::rlEnd();
                    ffi::rlSetTexture(0);
                })
                .is_some()
        {
            return;
        }
        unsafe {
            let roundness = (2.0 * radius / w.min(h)).min(1.0);
            ffi::DrawRectangleRounded(r, roundness, segments(radius * self.scale), c);
        }
    }

    /// A texture stretched over the rectangle.
    pub fn texture(&self, tex: ffi::Texture2D, x: f32, y: f32, w: f32, h: f32, tint: Color) {
        if tex.id == 0 || w <= 0.0 || h <= 0.0 {
            return;
        }
        let src = Rectangle { x: 0.0, y: 0.0, width: tex.width as f32, height: tex.height as f32 };
        unsafe { ffi::DrawTexturePro(tex, src, self.rec(x, y, w, h), v2(0.0, 0.0), 0.0, self.tint(tint)) };
    }

    /// An outline drawn inside the rectangle's bounds.
    pub fn outline(&self, x: f32, y: f32, w: f32, h: f32, radius: f32, thick: f32, c: Color) {
        let c = self.tint(c);
        if c.a == 0 || w <= thick || h <= thick {
            return;
        }
        let t = thick;
        let (x, y, w, h, radius) = (x + t / 2.0, y + t / 2.0, w - t, h - t, (radius - t / 2.0).max(0.5));
        let roundness = (2.0 * radius / w.min(h)).min(1.0);
        unsafe {
            ffi::DrawRectangleRoundedLinesEx(
                self.rec(x, y, w, h),
                roundness,
                segments(radius * self.scale),
                t * self.scale,
                c,
            );
        }
    }

    /// A soft drop shadow from a single 9-slice blurred texture (Lean Workshop).
    pub fn shadow(&self, x: f32, y: f32, w: f32, h: f32, radius: f32, spread: f32, strength: f32) {
        if spread <= 0.0 || strength <= 0.0 || w <= 0.0 || h <= 0.0 {
            return;
        }
        let c = self.tint(alpha(self.theme.colors.shadow, (strength * 0.62).min(1.0)));
        if c.a == 0 {
            return;
        }
        let r = self.rec(x - spread, y - spread + spread * 0.35, w + spread * 2.0, h + spread * 2.0);
        let corner = ((radius + spread) * self.scale).min(r.width * 0.5).min(r.height * 0.5);
        if self
            .with_atlas(|atlas| {
                let xs = [r.x, r.x + corner, r.x + r.width - corner, r.x + r.width];
                let ys = [r.y, r.y + corner, r.y + r.height - corner, r.y + r.height];
                let us = [66.0 / ATLAS_F, 96.0 / ATLAS_F, 96.0 / ATLAS_F, 126.0 / ATLAS_F];
                let vs = [2.0 / ATLAS_F, 32.0 / ATLAS_F, 32.0 / ATLAS_F, 62.0 / ATLAS_F];
                atlas.draw_9slice(xs, ys, us, vs, c, true);
            })
            .is_some()
        {
            return;
        }
        let steps = 5;
        for i in 0..steps {
            let f = (i + 1) as f32 / steps as f32;
            let grow = spread * f;
            let a = strength * (1.0 - f) * 0.4;
            self.rect(
                x - grow,
                y - grow + spread * 0.35,
                w + grow * 2.0,
                h + grow * 2.0,
                radius + grow,
                alpha(self.theme.colors.shadow, a),
            );
        }
    }

    pub fn gradient_v(&self, x: f32, y: f32, w: f32, h: f32, top: Color, bottom: Color) {
        let s = self.scale;
        let (x, y, top, bottom) = (x + self.origin.0, y + self.origin.1, self.tint(top), self.tint(bottom));
        unsafe {
            ffi::DrawRectangleGradientV(
                (x * s) as i32,
                (y * s) as i32,
                (w * s).ceil() as i32,
                (h * s).ceil() as i32,
                top,
                bottom,
            )
        };
    }

    pub fn circle(&self, cx: f32, cy: f32, r: f32, c: Color) {
        let c = self.tint(c);
        if c.a == 0 || r <= 0.0 {
            return;
        }
        let center = self.p(cx, cy);
        let rp = r * self.scale;
        // Lean Workshop: small/medium circles draw as 1 antialiased atlas quad (4 verts vs 144).
        if rp <= 48.0
            && self
                .with_atlas(|atlas| unsafe {
                    let e = rp * (DISC_SPAN / DISC_R);
                    let u0 = (32.0 - DISC_SPAN) / ATLAS_F;
                    let u1 = (32.0 + DISC_SPAN) / ATLAS_F;
                    ffi::rlSetTexture(atlas.tex.id);
                    ffi::rlBegin(ffi::RL_QUADS as i32);
                    ffi::rlNormal3f(0.0, 0.0, 1.0);
                    ffi::rlColor4ub(c.r, c.g, c.b, c.a);
                    ShapeAtlas::emit_quad(center.x - e, center.y - e, center.x + e, center.y + e, u0, u0, u1, u1);
                    ffi::rlEnd();
                    ffi::rlSetTexture(0);
                })
                .is_some()
        {
            return;
        }
        let segs = (rp * 0.12).clamp(24.0, 48.0) as i32;
        unsafe { ffi::DrawCircleSector(center, rp, 0.0, 360.0, segs, c) };
    }

    /// A disc fading from `inner` at the center to `outer` at the rim.
    pub fn circle_gradient(&self, cx: f32, cy: f32, r: f32, inner: Color, outer: Color) {
        let center = self.p(cx, cy);
        let rp = r * self.scale;
        let inner = self.tint(inner);
        let outer = self.tint(outer);
        // Lean Workshop: small/medium radial glows draw as 1 atlas quad (4 verts); giant
        // full-screen glows (like Widget::Background) use a 16-segment untextured fan to
        // avoid sampling a texture across 650K+ screen pixels on Mali-G31.
        if outer.a == 0
            && inner.a > 0
            && rp > 0.0
            && rp <= 200.0
            && self
                .with_atlas(|atlas| unsafe {
                    ffi::rlSetTexture(atlas.tex.id);
                    ffi::rlBegin(ffi::RL_QUADS as i32);
                    ffi::rlNormal3f(0.0, 0.0, 1.0);
                    ffi::rlColor4ub(inner.r, inner.g, inner.b, inner.a);
                    ShapeAtlas::emit_quad(
                        center.x - rp,
                        center.y - rp,
                        center.x + rp,
                        center.y + rp,
                        2.0 / ATLAS_F,
                        66.0 / ATLAS_F,
                        62.0 / ATLAS_F,
                        126.0 / ATLAS_F,
                    );
                    ffi::rlEnd();
                    ffi::rlSetTexture(0);
                })
                .is_some()
        {
            return;
        }
        if rp > 200.0 && (inner.a > 0 || outer.a > 0) {
            const SEGS: usize = 16;
            unsafe {
                ffi::rlSetTexture(ffi::rlGetTextureIdDefault());
                ffi::rlBegin(ffi::RL_QUADS as i32);
                ffi::rlNormal3f(0.0, 0.0, 1.0);
                ffi::rlTexCoord2f(0.0, 0.0);
                for i in 0..SEGS {
                    let a0 = std::f32::consts::TAU * i as f32 / SEGS as f32;
                    let a1 = std::f32::consts::TAU * (i + 1) as f32 / SEGS as f32;
                    ffi::rlColor4ub(inner.r, inner.g, inner.b, inner.a);
                    ffi::rlVertex2f(center.x, center.y);
                    ffi::rlVertex2f(center.x, center.y);
                    ffi::rlColor4ub(outer.r, outer.g, outer.b, outer.a);
                    ffi::rlVertex2f(center.x + a1.cos() * rp, center.y + a1.sin() * rp);
                    ffi::rlVertex2f(center.x + a0.cos() * rp, center.y + a0.sin() * rp);
                }
                ffi::rlEnd();
                ffi::rlSetTexture(0);
            }
            return;
        }
        unsafe { ffi::DrawCircleGradient(center, rp, inner, outer) };
    }

    /// A five-pointed softly-rounded star from Tile (1, 1) of ShapeAtlas (Lean Workshop).
    pub(crate) fn star(&self, cx: f32, cy: f32, r: f32, c: Color) -> bool {
        let c = self.tint(c);
        if c.a == 0 || r <= 0.0 {
            return true;
        }
        let rp = r * self.scale;
        if rp > 42.0 {
            return false;
        }
        let center = self.p(cx, cy);
        self.with_atlas(|atlas| unsafe {
            let e = rp * (STAR_SPAN / STAR_R);
            let u0 = (96.0 - STAR_SPAN) / ATLAS_F;
            let u1 = (96.0 + STAR_SPAN) / ATLAS_F;
            ffi::rlSetTexture(atlas.tex.id);
            ffi::rlBegin(ffi::RL_QUADS as i32);
            ffi::rlNormal3f(0.0, 0.0, 1.0);
            ffi::rlColor4ub(c.r, c.g, c.b, c.a);
            ShapeAtlas::emit_quad(center.x - e, center.y - e, center.x + e, center.y + e, u0, u0, u1, u1);
            ffi::rlEnd();
            ffi::rlSetTexture(0);
        })
        .is_some()
    }

    /// An arc between angles in degrees, 0° pointing right and growing clockwise.
    pub fn ring(&self, cx: f32, cy: f32, inner: f32, outer: f32, start: f32, end: f32, c: Color) {
        let c = self.tint(c);
        if c.a == 0 {
            return;
        }
        // Lean Workshop: keep arc tessellation smooth without excessive handheld vertices.
        let segs = (((end - start).abs() / 18.0).ceil() as i32).clamp(8, 20);
        unsafe { ffi::DrawRing(self.p(cx, cy), inner * self.scale, outer * self.scale, start, end, segs, c) };
    }

    pub fn line(&self, x1: f32, y1: f32, x2: f32, y2: f32, thick: f32, c: Color) {
        let col = self.tint(c);
        if col.a == 0 || thick <= 0.0 {
            return;
        }
        let a = self.p(x1, y1);
        let b = self.p(x2, y2);
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let len = dx.hypot(dy);
        let tp = thick * self.scale;
        // Lean Workshop: emit lines as 1 RL_QUADS quad (4 verts, no RL_TRIANGLES split)
        // sharing ShapeAtlas with its round end caps (4-12 verts total vs 294).
        if len > 1e-4
            && self
                .with_atlas(|atlas| unsafe {
                    let scale = tp * 0.5 / len;
                    let (nx, ny) = (-dy * scale, dx * scale);
                    ffi::rlSetTexture(atlas.tex.id);
                    ffi::rlBegin(ffi::RL_QUADS as i32);
                    ffi::rlNormal3f(0.0, 0.0, 1.0);
                    ffi::rlTexCoord2f(WHITE_UV, WHITE_UV);
                    ffi::rlColor4ub(col.r, col.g, col.b, col.a);
                    ffi::rlVertex2f(a.x - nx, a.y - ny);
                    ffi::rlVertex2f(a.x + nx, a.y + ny);
                    ffi::rlVertex2f(b.x + nx, b.y + ny);
                    ffi::rlVertex2f(b.x - nx, b.y - ny);
                    ffi::rlEnd();
                    ffi::rlSetTexture(0);
                })
                .is_none()
        {
            unsafe { ffi::DrawLineEx(a, b, tp, col) };
        }
        // Round caps keep thick strokes from looking cut off.
        if thick >= 2.0 && tp >= 3.5 {
            self.circle(x1, y1, thick / 2.0, c);
            self.circle(x2, y2, thick / 2.0, c);
        }
    }

    /// A filled triangle; the vertex order does not matter.
    pub fn triangle(&self, a: (f32, f32), b: (f32, f32), c: (f32, f32), color: Color) {
        let cross = (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
        let (b, c) = if cross > 0.0 { (c, b) } else { (b, c) };
        unsafe { ffi::DrawTriangle(self.p(a.0, a.1), self.p(b.0, b.1), self.p(c.0, c.1), self.tint(color)) };
    }

    /// A rectangle of size (w, h) centered on (cx, cy), rotated by `deg`.
    pub fn rect_rot(&self, cx: f32, cy: f32, w: f32, h: f32, deg: f32, c: Color) {
        let col = self.tint(c);
        if col.a == 0 || w <= 0.0 || h <= 0.0 {
            return;
        }
        let s = self.scale;
        let center = self.p(cx, cy);
        // Lean Workshop: batch rotated rects (gears, dominoes, confetti) in ShapeAtlas.
        if self
            .with_atlas(|atlas| unsafe {
                let (hw, hh) = (w * s * 0.5, h * s * 0.5);
                let (sin, cos) = deg.to_radians().sin_cos();
                let (ux, uy) = (cos * hw, sin * hw);
                let (vx, vy) = (-sin * hh, cos * hh);
                ffi::rlSetTexture(atlas.tex.id);
                ffi::rlBegin(ffi::RL_QUADS as i32);
                ffi::rlNormal3f(0.0, 0.0, 1.0);
                ffi::rlTexCoord2f(WHITE_UV, WHITE_UV);
                ffi::rlColor4ub(col.r, col.g, col.b, col.a);
                ffi::rlVertex2f(center.x - ux - vx, center.y - uy - vy);
                ffi::rlVertex2f(center.x - ux + vx, center.y - uy + vy);
                ffi::rlVertex2f(center.x + ux + vx, center.y + uy + vy);
                ffi::rlVertex2f(center.x + ux - vx, center.y + uy - vy);
                ffi::rlEnd();
                ffi::rlSetTexture(0);
            })
            .is_none()
        {
            let r = Rectangle { x: center.x, y: center.y, width: w * s, height: h * s };
            unsafe { ffi::DrawRectanglePro(r, v2(w * s / 2.0, h * s / 2.0), deg, col) };
        }
    }

    /// Restricts drawing to the rectangle, within any enclosing clip, until [`Painter::pop_clip`].
    pub fn push_clip(&mut self, r: crate::geom::Rect) {
        let r = match self.clips.last() {
            Some(outer) => outer.intersect(&r),
            None => r,
        };
        self.clips.push(r);
        self.apply_clip();
    }

    pub fn pop_clip(&mut self) {
        self.clips.pop();
        unsafe { ffi::EndScissorMode() };
        if !self.clips.is_empty() {
            self.apply_clip();
        }
    }

    fn apply_clip(&self) {
        if let Some(r) = self.clips.last() {
            let s = self.scale;
            let (x, y) = ((r.x * s).floor(), (r.y * s).floor());
            let (w, h) = ((r.right() * s).ceil() - x, (r.bottom() * s).ceil() - y);
            unsafe { ffi::BeginScissorMode(x as i32, y as i32, w.max(0.0) as i32, h.max(0.0) as i32) };
        }
    }

    fn face(&mut self, size: f32, weight: Weight) -> ffi::Font {
        let px = (size * self.scale * self.dpi).round() as u32;
        self.fonts.face(weight, px)
    }

    fn cstring(text: &str) -> CString {
        CString::new(text.replace('\0', "")).unwrap_or_default()
    }

    pub fn measure(&mut self, text: &str, size: f32, weight: Weight) -> f32 {
        if text.is_empty() {
            return 0.0;
        }
        let key = (text.to_string(), size.to_bits(), weight);
        if let Some(w) = self.widths.get(&key) {
            return *w;
        }
        if self.fonts.ensure(text) {
            // New glyphs: the atlas, and every width measured with it, will be rebuilt.
            self.widths.clear();
        }
        let font = self.face(size, weight);
        let c = Self::cstring(text);
        let w = unsafe { ffi::MeasureTextEx(font, c.as_ptr(), size * self.scale, 0.0).x / self.scale };
        if self.widths.len() > 8192 {
            self.widths.clear();
        }
        self.widths.insert(key, w);
        w
    }

    /// Draws `text` with its top-left corner at (x, y) and returns its width.
    pub fn text(&mut self, text: &str, x: f32, y: f32, size: f32, weight: Weight, c: Color) -> f32 {
        let c = self.tint(c);
        if text.is_empty() || c.a == 0 {
            return 0.0;
        }
        let (x, y) = (x + self.origin.0, y + self.origin.1);
        if self.fonts.ensure(text) {
            self.widths.clear();
        }
        let font = self.face(size, weight);
        let cs = Self::cstring(text);
        let s = self.scale;
        unsafe {
            // Whole physical pixels keep glyphs sharp.
            let px = (x * s * self.dpi).round() / self.dpi;
            let py = (y * s * self.dpi).round() / self.dpi;
            ffi::DrawTextEx(font, cs.as_ptr(), v2(px, py), size * s, 0.0, c);
        }
        self.measure(text, size, weight)
    }

    /// Left-aligned text centered vertically on `cy`.
    pub fn text_mid(&mut self, text: &str, x: f32, cy: f32, size: f32, weight: Weight, c: Color) -> f32 {
        self.text(text, x, cy - size * self.fonts.midline(weight), size, weight, c)
    }

    /// Text centered on (cx, cy).
    pub fn text_center(&mut self, text: &str, cx: f32, cy: f32, size: f32, weight: Weight, c: Color) -> f32 {
        let w = self.measure(text, size, weight);
        self.text(text, cx - w / 2.0, cy - size * self.fonts.midline(weight), size, weight, c)
    }

    /// Text centered on (cx, cy) scaled from a fixed `base_size` atlas (Lean Workshop:
    /// avoids rasterizing a fresh CJK font atlas for every frame of a zoom animation).
    pub fn text_center_scaled(&mut self, text: &str, cx: f32, cy: f32, base_size: f32, scale: f32, weight: Weight, c: Color) {
        let c = self.tint(c);
        if text.is_empty() || c.a == 0 || scale <= 0.0 {
            return;
        }
        let draw_size = base_size * scale;
        let w = self.measure(text, base_size, weight) * scale;
        let x = cx - w / 2.0 + self.origin.0;
        let y = cy - draw_size * self.fonts.midline(weight) + self.origin.1;
        if self.fonts.ensure(text) {
            self.widths.clear();
        }
        let font = self.face(base_size, weight);
        let cs = Self::cstring(text);
        let s = self.scale;
        unsafe {
            let px = (x * s * self.dpi).round() / self.dpi;
            let py = (y * s * self.dpi).round() / self.dpi;
            ffi::DrawTextEx(font, cs.as_ptr(), v2(px, py), draw_size * s, 0.0, c);
        }
    }

    /// Right-aligned text ending at `right`, centered vertically on `cy`.
    pub fn text_right(&mut self, text: &str, right: f32, cy: f32, size: f32, weight: Weight, c: Color) -> f32 {
        let w = self.measure(text, size, weight);
        self.text(text, right - w, cy - size * self.fonts.midline(weight), size, weight, c)
    }

    /// `text` shortened with an ellipsis to fit `max_w`.
    pub fn fit(&mut self, text: &str, max_w: f32, size: f32, weight: Weight) -> String {
        fit(self, text, max_w, size, weight)
    }

    /// Splits `text` into lines no wider than `max_w`.
    pub fn wrap(&mut self, text: &str, max_w: f32, size: f32, weight: Weight) -> Vec<String> {
        wrap(self, text, max_w, size, weight)
    }

    /// The focus color: the primary color, pulsing toward its bright end while the user acts.
    pub fn focus_color(&self) -> Color {
        let c = self.theme.colors;
        let wave = (self.time * 3.2).sin() as f32 / 2.0;
        crate::theme::mix(c.primary, c.primary_bright, (0.5 + wave * self.pulse) * 0.75)
    }

    /// The focus ring around a rounded rectangle, with a short pop when focus arrives.
    pub fn focus_ring(&self, x: f32, y: f32, w: f32, h: f32, radius: f32, pop: f32) {
        let gap = 3.0 + pop * 4.0;
        let thick = 4.0;
        let c = self.focus_color();
        let (x, y, w, h, r) =
            (x - gap - thick, y - gap - thick, w + 2.0 * (gap + thick), h + 2.0 * (gap + thick), radius + gap + thick);
        self.outline(x - 4.0, y - 4.0, w + 8.0, h + 8.0, r + 4.0, 6.0, alpha(c, 0.18));
        self.outline(x, y, w, h, r, thick, c);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every character half as wide as it is tall.
    pub struct Mono;

    impl Measure for Mono {
        fn text_width(&mut self, text: &str, size: f32, _: Weight) -> f32 {
            text.chars().count() as f32 * size * 0.5
        }
    }

    #[test]
    fn the_short_side_is_720_units() {
        assert_eq!(logical_size(640.0, 480.0), (480.0 / 720.0, 960.0, 720.0));
        assert_eq!(logical_size(1280.0, 720.0), (1.0, 1280.0, 720.0));
        // Portrait: the width is the short side.
        let (s, w, h) = logical_size(480.0, 640.0);
        assert_eq!((s, w, h), (480.0 / 720.0, 720.0, 960.0));
        // Square-ish screens keep at least 960 units along the long side.
        let (_, w, h) = logical_size(800.0, 720.0);
        assert!(w >= 960.0 && h < w);
    }

    #[test]
    fn wraps_words_and_cjk_and_fits_with_an_ellipsis() {
        let lines = wrap(&mut Mono, "hello brave new world", 60.0, 10.0, Weight::Regular);
        assert_eq!(lines, ["hello brave", "new world"]);
        let lines = wrap(&mut Mono, "你好世界再见", 20.0, 10.0, Weight::Regular);
        assert_eq!(lines, ["你好世界", "再见"]);
        let lines = wrap(&mut Mono, "你好世界。再见", 20.0, 10.0, Weight::Regular);
        assert_eq!(lines, ["你好世", "界。再见"]);
        assert_eq!(fit(&mut Mono, "abcdefgh", 30.0, 10.0, Weight::Regular), "abcde…");
        let lines = wrap(&mut Mono, "see https://gizlet.io/x", 50.0, 10.0, Weight::Regular);
        assert!(lines.iter().all(|l| Mono.text_width(l, 10.0, Weight::Regular) <= 50.0), "{lines:?}");
        assert_eq!(lines.concat().replace(' ', ""), "seehttps://gizlet.io/x");
        assert_eq!(fit(&mut Mono, "abc", 30.0, 10.0, Weight::Regular), "abc");
    }

    #[test]
    fn shape_atlas_tiles_have_transparent_gutters_and_opaque_centers() {
        let px = shape_atlas_pixels();
        let a = |x: usize, y: usize| px[y * ATLAS_SIZE + x].a;
        // Disc tile (0,0): opaque center, transparent tile edge.
        assert_eq!(a(32, 32), 255);
        assert_eq!(a(0, 32), 0);
        assert_eq!(a(63, 32), 0);
        // Shadow tile (1,0): opaque center, soft falloff, transparent tile edge.
        assert_eq!(a(96, 32), 255);
        assert!(a(96 + 22, 32) > 0 && a(96 + 22, 32) < 255);
        assert_eq!(a(64, 32), 0);
        assert_eq!(a(127, 32), 0);
        // Glow tile (0,1): brightest center, transparent tile edge.
        assert!(a(32, 96) > 240);
        assert_eq!(a(32, 64), 0);
        assert_eq!(a(32, 127), 0);
        // Star tile (1,1): opaque center, transparent tile edges.
        assert_eq!(a(96, 96), 255);
        assert_eq!(a(64, 96), 0);
        assert_eq!(a(127, 96), 0);
        assert_eq!(a(96, 64), 0);
        assert_eq!(a(96, 127), 0);
    }
}
