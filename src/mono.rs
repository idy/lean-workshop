//! Monospaced code rendering with bundled JuliaMono Medium (including Lean's
//! symbols `→ ∀ ⊢ ℕ ⟨⟩`), falling back to `rayui`'s UI face for CJK characters.

use rayui::ffi::{self, Color, Vector2};
use rayui::paint::Painter;
use rayui::platform::fonts::Weight;
use rayui::theme::alpha;
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::sync::OnceLock;

/// Bundled JuliaMono Medium subset (Latin, Greek, arrows, math operators).
pub const FONT_BYTES: &[u8] = include_bytes!("../fonts/JuliaMono-Medium.ttf");

/// Codepoints from here on fall back to rayui's CJK-capable UI font.
const CJK_START: u32 = 0x2E80;
/// Lean and UI symbols always seeded in the monospace atlas.
const SEED_SYMBOLS: &str = "→←↔∀∃∧∨¬≠≤≥⊢⟨⟩ℕ✝⊥⋯⋮✓✗★·×…—–“”‘’°%•";

/// Where the middle of capitals sits, as a fraction of the pixel size from the top.
pub fn midline() -> f32 {
    static MID: OnceLock<f32> = OnceLock::new();
    *MID.get_or_init(|| cap_middle(FONT_BYTES))
}

fn cap_middle(font: &[u8]) -> f32 {
    let u16_at = |o: usize| font.get(o..o + 2).map(|b| u16::from_be_bytes([b[0], b[1]]));
    let u32_at = |o: usize| font.get(o..o + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]));
    let table = |tag: &[u8; 4]| {
        (0..u16_at(4).unwrap_or(0) as usize)
            .map(|i| 12 + i * 16)
            .find(|&e| font.get(e..e + 4) == Some(&tag[..]))
            .and_then(|e| u32_at(e + 8))
            .map(|o| o as usize)
    };
    let metrics = || {
        let hhea = table(b"hhea")?;
        let ascender = u16_at(hhea + 4)? as i16 as f32;
        let descender = u16_at(hhea + 6)? as i16 as f32;
        let os2 = table(b"OS/2")?;
        let cap = if u16_at(os2)? >= 2 { u16_at(os2 + 88)? as i16 as f32 } else { 0.0 };
        let cap = if cap > 0.0 { cap } else { ascender * 0.7 };
        (ascender - descender > 0.0).then(|| (ascender - cap / 2.0) / (ascender - descender))
    };
    metrics().unwrap_or(0.5)
}

struct MonoCache {
    codepoints: BTreeSet<i32>,
    faces: HashMap<u32, ffi::Font>,
    widths: HashMap<u32, HashMap<String, f32>>,
    widths_count: usize,
    cstr: Vec<u8>,
    scale_bits: u32,
    dpi_bits: u32,
}

impl MonoCache {
    fn new() -> Self {
        let mut codepoints: BTreeSet<i32> = (32..127).collect();
        codepoints.extend(SEED_SYMBOLS.chars().map(|c| c as i32));
        Self {
            codepoints,
            faces: HashMap::new(),
            widths: HashMap::new(),
            widths_count: 0,
            cstr: Vec::with_capacity(128),
            scale_bits: 0,
            dpi_bits: 0,
        }
    }

    fn sync_scale(&mut self, scale: f32, dpi: f32) {
        let (sb, db) = (scale.to_bits(), dpi.to_bits());
        if self.scale_bits != sb || self.dpi_bits != db {
            self.unload_faces();
            self.clear_widths();
            self.scale_bits = sb;
            self.dpi_bits = db;
        }
    }

    fn ensure(&mut self, text: &str) {
        let mut added = false;
        for c in text.chars() {
            if !c.is_control() && (c as u32) < CJK_START && self.codepoints.insert(c as i32) {
                added = true;
            }
        }
        if added {
            self.unload_faces();
            self.clear_widths();
        }
    }

    fn clear_widths(&mut self) {
        self.widths.clear();
        self.widths_count = 0;
    }

    fn unload_faces(&mut self) {
        if self.faces.is_empty() {
            return;
        }
        let ready = unsafe { ffi::IsWindowReady() };
        if ready {
            // Flush any queued quads referencing these font atlases before unloading them.
            unsafe { ffi::rlDrawRenderBatchActive() };
        }
        for (_, font) in self.faces.drain() {
            if ready {
                unsafe { ffi::UnloadFont(font) };
            }
        }
    }

    fn clear(&mut self) {
        self.unload_faces();
        self.clear_widths();
    }

    fn face(&mut self, px: u32) -> Option<ffi::Font> {
        if !unsafe { ffi::IsWindowReady() } {
            return None;
        }
        let px = px.clamp(6, 256);
        if let Some(&font) = self.faces.get(&px) {
            return Some(font);
        }
        if self.faces.len() >= 24 {
            self.unload_faces();
        }
        let cps: Vec<i32> = self.codepoints.iter().copied().collect();
        let font = unsafe {
            let font = ffi::LoadFontFromMemory(
                c".ttf".as_ptr(),
                FONT_BYTES.as_ptr(),
                FONT_BYTES.len() as i32,
                px as i32,
                cps.as_ptr(),
                cps.len() as i32,
            );
            if font.texture.id == 0 {
                return None;
            }
            ffi::SetTextureFilter(font.texture, ffi::TextureFilter::TEXTURE_FILTER_BILINEAR as i32);
            font
        };
        self.faces.insert(px, font);
        Some(font)
    }

    fn fill_cstr(&mut self, text: &str) -> *const std::ffi::c_char {
        self.cstr.clear();
        if text.as_bytes().contains(&0) {
            self.cstr.extend(text.bytes().filter(|&b| b != 0));
        } else {
            self.cstr.extend_from_slice(text.as_bytes());
        }
        self.cstr.push(0);
        self.cstr.as_ptr().cast()
    }

    fn measure_run(&mut self, text: &str, size: f32, scale: f32, dpi: f32) -> f32 {
        if text.is_empty() {
            return 0.0;
        }
        self.sync_scale(scale, dpi);
        self.ensure(text);
        let key = size.to_bits();
        if let Some(&w) = self.widths.get(&key).and_then(|m| m.get(text)) {
            return w;
        }
        let px = (size * scale * dpi).round() as u32;
        let Some(font) = self.face(px) else {
            return text.chars().count() as f32 * size * crate::views::level::ADVANCE;
        };
        let ptr = self.fill_cstr(text);
        let w = unsafe { ffi::MeasureTextEx(font, ptr, size * scale, 0.0).x / scale };
        if self.widths_count > 4096 {
            self.clear_widths();
        }
        self.widths.entry(key).or_default().insert(text.to_string(), w);
        self.widths_count += 1;
        w
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_run(&mut self, text: &str, x: f32, y: f32, size: f32, scale: f32, dpi: f32, c: Color) -> f32 {
        if text.is_empty() || c.a == 0 {
            return 0.0;
        }
        self.sync_scale(scale, dpi);
        self.ensure(text);
        let px_size = (size * scale * dpi).round() as u32;
        let Some(font) = self.face(px_size) else {
            return 0.0;
        };
        let ptr = self.fill_cstr(text);
        unsafe {
            let px = (x * scale * dpi).round() / dpi;
            let py = (y * scale * dpi).round() / dpi;
            ffi::DrawTextEx(font, ptr, Vector2 { x: px, y: py }, size * scale, 0.0, c);
        }
        self.measure_run(text, size, scale, dpi)
    }
}

impl Drop for MonoCache {
    fn drop(&mut self) {
        self.clear();
    }
}

thread_local! {
    static CACHE: RefCell<MonoCache> = RefCell::new(MonoCache::new());
}

/// Records all non-CJK characters from `texts` before the first frame so the
/// JuliaMono atlases never rebuild mid-session.
pub fn seed(texts: &[String]) {
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        for t in texts {
            cache.ensure(t);
        }
    });
}

/// Unloads all cached JuliaMono font atlases. Call before `CloseWindow()`.
pub fn clear() {
    CACHE.with(|cache| cache.borrow_mut().clear());
}

fn tint(p: &Painter, c: Color) -> Color {
    if p.opacity >= 1.0 {
        c
    } else {
        alpha(c, p.opacity)
    }
}

fn has_cjk(text: &str) -> bool {
    text.chars().any(|c| (c as u32) >= CJK_START)
}

fn split_runs(text: &str) -> Vec<(&str, bool)> {
    let mut runs = Vec::new();
    let mut start = 0;
    let mut cur_cjk: Option<bool> = None;
    for (idx, c) in text.char_indices() {
        let is_cjk = (c as u32) >= CJK_START;
        match cur_cjk {
            Some(prev) if prev != is_cjk => {
                runs.push((&text[start..idx], prev));
                start = idx;
                cur_cjk = Some(is_cjk);
            }
            None => cur_cjk = Some(is_cjk),
            _ => {}
        }
    }
    if let Some(cjk) = cur_cjk {
        runs.push((&text[start..], cjk));
    }
    runs
}

/// Width of monospaced `text` in logical units.
pub fn measure(p: &mut Painter, text: &str, size: f32) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    if !has_cjk(text) {
        return CACHE.with(|cache| cache.borrow_mut().measure_run(text, size, p.scale, p.dpi));
    }
    let mut total = 0.0;
    for (run, is_cjk) in split_runs(text) {
        total += if is_cjk {
            p.measure(run, size, Weight::Regular)
        } else {
            CACHE.with(|cache| cache.borrow_mut().measure_run(run, size, p.scale, p.dpi))
        };
    }
    total
}

/// Draws monospaced `text` with its top-left corner at `(x, y)` and returns its width.
pub fn text(p: &mut Painter, text: &str, x: f32, y: f32, size: f32, c: Color) -> f32 {
    let col = tint(p, c);
    if text.is_empty() || col.a == 0 {
        return 0.0;
    }
    if !has_cjk(text) {
        let (x, y) = (x + p.origin.0, y + p.origin.1);
        return CACHE.with(|cache| cache.borrow_mut().draw_run(text, x, y, size, p.scale, p.dpi, col));
    }
    let cjk_dy = (midline() - p.fonts.midline(Weight::Regular)) * size;
    let mut cur_x = x;
    for (run, is_cjk) in split_runs(text) {
        cur_x += if is_cjk {
            p.text(run, cur_x, y + cjk_dy, size, Weight::Regular, c)
        } else {
            let (rx, ry) = (cur_x + p.origin.0, y + p.origin.1);
            CACHE.with(|cache| cache.borrow_mut().draw_run(run, rx, ry, size, p.scale, p.dpi, col))
        };
    }
    cur_x - x
}

/// Left-aligned monospaced text centered vertically on `cy`.
pub fn text_mid(p: &mut Painter, text: &str, x: f32, cy: f32, size: f32, c: Color) -> f32 {
    self::text(p, text, x, cy - size * midline(), size, c)
}

/// Monospaced text centered on `(cx, cy)`.
pub fn text_center(p: &mut Painter, text: &str, cx: f32, cy: f32, size: f32, c: Color) -> f32 {
    let w = measure(p, text, size);
    self::text(p, text, cx - w / 2.0, cy - size * midline(), size, c)
}

/// Right-aligned monospaced text ending at `right`, centered vertically on `cy`.
pub fn text_right(p: &mut Painter, text: &str, right: f32, cy: f32, size: f32, c: Color) -> f32 {
    let w = measure(p, text, size);
    self::text(p, text, right - w, cy - size * midline(), size, c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn juliamono_midline_is_reasonable() {
        let m = midline();
        assert!((0.4..=0.6).contains(&m), "midline = {m}");
    }

    #[test]
    fn split_runs_separates_cjk_and_lean() {
        assert_eq!(split_runs("Lean 库：Nat.add_comm"), [("Lean ", false), ("库：", true), ("Nat.add_comm", false)]);
        assert_eq!(split_runs("∀ x, ⊢ x = x"), [("∀ x, ⊢ x = x", false)]);
    }
}
