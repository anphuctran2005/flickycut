//! Draws titles over the picture (including text animations and word-level karaoke highlighting).
//! The preview and the export both use this, with frames of different sizes.

use crate::motion::{eval_anims, AnimKind, Delta};
use crate::platform;
use crate::platform::{Lines, Quad};
use crate::timeline::{Title, STROKE_AUTO, WHOLE};
use crate::words::Word;

/// More than are ever on at once. The one drawn longest ago goes first.
const KEPT: usize = 16;

struct Drawn { lines: Lines, tex: u64, w: f32, h: f32, used: u64 }
pub struct Titles { all: Vec<Drawn>, tick: u64 }
impl Titles {
    pub fn new() -> Titles { Titles { all: Vec::new(), tick: 0 } }
    pub fn clear(&mut self) { for d in self.all.drain(..) { platform::free_texture(d.tex); } }
    /// A texture with the text, its width and its height.
    pub fn raster(&mut self, lines: &Lines) -> Option<(u64, f32, f32)> {
        self.tick += 1;
        for d in self.all.iter_mut() { if d.lines == *lines { d.used = self.tick; return Some((d.tex, d.w, d.h)); } }
        if self.all.len() >= KEPT {
            let mut oldest = 0;
            for i in 1..self.all.len() { if self.all[i].used < self.all[oldest].used { oldest = i; } }
            platform::free_texture(self.all.swap_remove(oldest).tex);
        }
        let (tex, w, h) = lines.raster()?;
        self.all.push(Drawn { lines: lines.clone(), tex, w, h, used: self.tick });
        Some((tex, w, h))
    }
    /// Adds a title to `out` at timeline time `at` (ticks), over a frame at `x`, `y`. Returns its bounding box.
    pub fn draw(&mut self, out: &mut Vec<Quad>, t: &Title, at: i64, x: f32, y: f32, w: f32, h: f32) -> Option<(f32, f32, f32, f32)> {
        if t.text.is_empty() { return None; }
        let rel = (at - t.start).max(0);
        // Typewriter reveal slices by Unicode character count.
        let text = match t.enter {
            Some(a) if a.kind == AnimKind::Typewriter => {
                let dur = a.len.min(t.len).max(1);
                let p = (rel as f64 / dur as f64).clamp(0.0, 1.0);
                let total = t.text.chars().count();
                let keep = (total as f64 * p).ceil() as usize;
                if keep == 0 { return None; }
                let end = t.text.char_indices().nth(keep).map(|(i, _)| i).unwrap_or(t.text.len());
                String::from(&t.text[..end])
            }
            _ => t.text.clone(),
        };
        let delta = if t.enter.is_some() || t.leave.is_some() || t.loop_.is_some() {
            eval_anims(t.enter, t.leave, t.loop_, rel, t.len)
        } else { Delta::PLAIN };
        if delta.opacity <= 0.004 || delta.scale <= 0.01 { return None; }

        let abgr = |rgb: u32, a: u8| ((a as u32) << 24) | ((rgb & 255) << 16) | (rgb & 0xFF00) | ((rgb >> 16) & 255);
        let hl = match t.highlight {
            Some(hc) if !t.words.is_empty() => {
                let (a, b) = active_word_range(&text, &t.words, rel);
                if a < b { (a, b, abgr(hc, 255)) } else { (0, 0, 0) }
            }
            _ => (0, 0, 0),
        };
        let colored = hl.0 < hl.1;

        let scale = if w < h { w } else { h } / 1080.0;
        let px = t.size as f32;
        let lines = Lines {
            text, font: t.font.clone(), px, max_w: w / scale * 0.9, scale, flags: t.flags(),
            color: if colored { abgr(t.color, 255) } else { 0xFFFF_FFFF }, hl,
        };
        let (tex, tw, th) = self.raster(&lines)?;
        let sw = tw * delta.scale;
        let sh = th * delta.scale;
        let cx = x + w * (t.x as f32 + delta.dx) / WHOLE as f32;
        let cy = y + h * (t.y as f32 + delta.dy) / WHOLE as f32;
        let left = if delta == Delta::PLAIN { (cx - tw / 2.0).round() } else { cx - sw / 2.0 };
        let top = if delta == Delta::PLAIN { (cy - th / 2.0).round() } else { cy - sh / 2.0 };
        let ang = delta.angle.to_radians();
        let op = |a: u8| (a as f32 * delta.opacity).round() as u8;

        // 1. Optional rounded background pill.
        if t.bg_alpha > 0 {
            let pad_x = px * scale * 0.30 * delta.scale;
            let pad_y = px * scale * 0.14 * delta.scale;
            let a = op((t.bg_alpha as u32 * 255 / 100) as u8);
            out.push(Quad {
                x: left - pad_x, y: top - pad_y, w: sw + pad_x * 2.0, h: sh + pad_y * 2.0,
                u: 0.0, v: 0.0, uw: 1.0, vh: 1.0, color: abgr(t.bg_color, a), radius: px * scale * 0.22 * delta.scale,
                kind: 0, turns: 0, tex: 0, look: [0; 4], angle: ang, blur: [0.0; 5],
            });
        }
        let mut letters = |dx: f32, dy: f32, color: u32, kind: u32| out.push(Quad {
            x: left + dx, y: top + dy, w: sw, h: sh, u: 0.0, v: 0.0, uw: 1.0, vh: 1.0, color, radius: 0.0, kind, turns: 0, tex, look: [0; 4], angle: ang, blur: [0.0; 5],
        });
        // 2. Optional drop shadow.
        if t.shadow > 0 {
            let sh_v = t.shadow as f32 / 100.0;
            let off = px * scale * (0.04 + 0.08 * sh_v) * delta.scale;
            let a = op(((0.35 + 0.55 * sh_v) * 255.0).round() as u8);
            letters(off, off, abgr(0, a), 1);
        }
        // 3. Optional 8-direction outline (default: auto dark/light at 0.035 * px).
        if t.stroke_width > 0 {
            let edge = if t.stroke_color == STROKE_AUTO {
                let (r, g, b) = (t.color >> 16 & 255, t.color >> 8 & 255, t.color & 255);
                if r * 3 + g * 6 + b < 700 { abgr(0xFF_FFFF, op(255)) } else { abgr(0x00_0000, op(255)) }
            } else { abgr(t.stroke_color, op(255)) };
            let d = px * scale * (t.stroke_width as f32 / 1000.0) * delta.scale;
            let s = d * 0.7;
            for (dx, dy) in [(-d, 0.0), (d, 0.0), (0.0, -d), (0.0, d), (-s, -s), (s, -s), (-s, s), (s, s)] { letters(dx, dy, edge, 1); }
        }
        // 4. Main letters: premultiplied RGBA (`kind = 5`) when karaoke highlight is active, else coverage (`kind = 1`).
        if colored { letters(0.0, 0.0, abgr(0xFF_FFFF, op(255)), 5); }
        else { letters(0.0, 0.0, abgr(t.color, op(255)), 1); }
        Some((left, top, sw, sh))
    }
}
impl Drop for Titles { fn drop(&mut self) { for d in self.all.iter() { platform::free_texture(d.tex); } } }

/// Finds the UTF-8 byte range `[start..end)` of the word active at relative time `rel` inside `text`.
pub fn active_word_range(text: &str, words: &[Word], rel: i64) -> (usize, usize) {
    let mut cursor = 0usize;
    for (idx, w) in words.iter().enumerate() {
        // Match each word sequentially so repeated words highlight the exact occurrence.
        let found = if !w.text.is_empty() {
            text[cursor..].find(w.text.as_str()).map(|off| (cursor + off, cursor + off + w.text.len()))
        } else { None };
        let range = found.or_else(|| nth_token_range(text, idx));
        if let Some((a, b)) = range {
            cursor = b;
            if w.start <= rel && rel < w.end { return (a, b); }
        }
    }
    (0, 0)
}
fn nth_token_range(text: &str, target: usize) -> Option<(usize, usize)> {
    let mut count = 0usize;
    let mut start = None;
    for (i, c) in text.char_indices() {
        if c.is_whitespace() {
            if let Some(s) = start.take() { if count == target { return Some((s, i)); } count += 1; }
        } else if start.is_none() { start = Some(i); }
    }
    if let Some(s) = start { if count == target { return Some((s, text.len())); } }
    None
}

/// CapCut-inspired title style preset mapping directly onto existing `Title` fields.
/// Applying a preset never changes `.flicky v18` serialization or default render output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TitlePreset {
    pub id: &'static str,
    pub vi: &'static str,
    pub en: &'static str,
    pub font: &'static str,
    pub bold: bool,
    pub italic: bool,
    pub size: u32,
    /// `0xRRGGBB` text fill color.
    pub color: u32,
    /// `0xRRGGBB` outline color, or `STROKE_AUTO` for automatic dark/light contrast.
    pub stroke_color: u32,
    /// Outline thickness in `0..=100`.
    pub stroke_width: u8,
    /// Drop shadow strength in `0..=100` (`0` = off).
    pub shadow: u8,
    /// `0xRRGGBB` background pill color.
    pub bg_color: u32,
    /// Background pill opacity in `0..=100` (`0` = off).
    pub bg_alpha: u8,
    /// Optional karaoke word-highlight color (`0xRRGGBB`).
    pub highlight: Option<u32>,
}

impl TitlePreset {
    /// Returns `true` when `t`'s style fields match this preset.
    pub fn matches(&self, t: &Title) -> bool {
        t.font == self.font
            && t.bold == self.bold
            && t.italic == self.italic
            && t.size == self.size
            && t.color == self.color
            && t.stroke_color == self.stroke_color
            && t.stroke_width == self.stroke_width
            && t.shadow == self.shadow
            && t.bg_color == self.bg_color
            && t.bg_alpha == self.bg_alpha
            && t.highlight == self.highlight
    }
}

/// 6 built-in Vietnamese-diacritic-friendly presets using Windows 11 `QUICK` fonts.
pub const PRESETS: [TitlePreset; 6] = [
    TitlePreset {
        id: "bold_reel",
        vi: "Chữ đậm Reel",
        en: "Bold Reel",
        font: "Segoe UI",
        bold: true,
        italic: false,
        size: 78,
        color: 0xFF_FFFF,
        stroke_color: 0x00_0000,
        stroke_width: 65,
        shadow: 45,
        bg_color: 0x00_0000,
        bg_alpha: 0,
        highlight: None,
    },
    TitlePreset {
        id: "neon_glow",
        vi: "Phát sáng Neon",
        en: "Neon Glow",
        font: "Bahnschrift",
        bold: true,
        italic: false,
        size: 72,
        color: 0x00_F5FF,
        stroke_color: 0x7A_00FF,
        stroke_width: 50,
        shadow: 85,
        bg_color: 0x00_0000,
        bg_alpha: 0,
        highlight: None,
    },
    TitlePreset {
        id: "clean_sub",
        vi: "Phụ đề sạch",
        en: "Clean Sub",
        font: "Segoe UI",
        bold: false,
        italic: false,
        size: 46,
        color: 0xFF_FFFF,
        stroke_color: STROKE_AUTO,
        stroke_width: 0,
        shadow: 0,
        bg_color: 0x0D_0F12,
        bg_alpha: 72,
        highlight: None,
    },
    TitlePreset {
        id: "cinema_serif",
        vi: "Điện ảnh",
        en: "Cinema Serif",
        font: "Georgia",
        bold: false,
        italic: true,
        size: 58,
        color: 0xF7_EFE2,
        stroke_color: STROKE_AUTO,
        stroke_width: 0,
        shadow: 55,
        bg_color: 0x00_0000,
        bg_alpha: 0,
        highlight: None,
    },
    TitlePreset {
        id: "karaoke_pop",
        vi: "Karaoke nổi",
        en: "Karaoke Pop",
        font: "Bahnschrift",
        bold: true,
        italic: false,
        size: 64,
        color: 0xFF_FFFF,
        stroke_color: 0x00_0000,
        stroke_width: 55,
        shadow: 40,
        bg_color: 0x00_0000,
        bg_alpha: 0,
        highlight: Some(0xFF_D60A),
    },
    TitlePreset {
        id: "breaking_news",
        vi: "Tin nóng",
        en: "Breaking News",
        font: "Arial",
        bold: true,
        italic: false,
        size: 52,
        color: 0xFF_FFFF,
        stroke_color: STROKE_AUTO,
        stroke_width: 0,
        shadow: 30,
        bg_color: 0xD9_2626,
        bg_alpha: 95,
        highlight: None,
    },
];

/// Applies `preset`'s style fields to `t`, preserving text, timing, position, lane, id, and animations.
pub fn apply_preset(t: &mut Title, preset: &TitlePreset) {
    t.font = String::from(preset.font);
    t.bold = preset.bold;
    t.italic = preset.italic;
    t.size = preset.size;
    t.color = preset.color;
    t.stroke_color = preset.stroke_color;
    t.stroke_width = preset.stroke_width;
    t.shadow = preset.shadow;
    t.bg_color = preset.bg_color;
    t.bg_alpha = preset.bg_alpha;
    t.highlight = preset.highlight;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_metadata_and_ranges_are_valid() {
        assert_eq!(PRESETS.len(), 6);
        let mut ids = Vec::with_capacity(PRESETS.len());
        for p in &PRESETS {
            assert!(!p.id.is_empty(), "preset id must not be empty");
            assert!(!ids.contains(&p.id), "duplicate preset id: {}", p.id);
            ids.push(p.id);
            assert!(!p.vi.trim().is_empty(), "missing vi name for {}", p.id);
            assert!(!p.en.trim().is_empty(), "missing en name for {}", p.id);
            assert!(!p.font.trim().is_empty(), "missing font for {}", p.id);
            assert!((24..=120).contains(&p.size), "size out of range for {}", p.id);
            assert!(p.color <= 0xFF_FFFF, "invalid rgb color for {}", p.id);
            assert!(
                p.stroke_color == STROKE_AUTO || p.stroke_color <= 0xFF_FFFF,
                "invalid stroke_color for {}",
                p.id
            );
            assert!(p.stroke_width <= 100, "stroke_width > 100 for {}", p.id);
            assert!(p.shadow <= 100, "shadow > 100 for {}", p.id);
            assert!(p.bg_color <= 0xFF_FFFF, "invalid bg_color for {}", p.id);
            assert!(p.bg_alpha <= 100, "bg_alpha > 100 for {}", p.id);
            if let Some(h) = p.highlight {
                assert!(h <= 0xFF_FFFF, "invalid highlight color for {}", p.id);
            }
        }
        assert!(PRESETS.iter().any(|p| p.id == "karaoke_pop" && p.highlight.is_some()));
        assert!(PRESETS.iter().any(|p| p.id == "breaking_news" && p.bg_alpha > 0));
        assert!(PRESETS.iter().any(|p| p.id == "clean_sub" && p.bg_alpha > 0));
    }

    #[test]
    fn apply_preset_updates_style_and_preserves_identity_and_timing() {
        let orig = Title::plain(
            42,
            1_200,
            3_400,
            String::from("Xin chào Việt Nam"),
            40,
            0x11_2233,
            500,
            820,
            2,
            true,
        );
        for p in &PRESETS {
            let mut t = orig.clone();
            apply_preset(&mut t, p);
            assert_eq!(t.id, orig.id);
            assert_eq!(t.start, orig.start);
            assert_eq!(t.len, orig.len);
            assert_eq!(t.text, orig.text);
            assert_eq!(t.x, orig.x);
            assert_eq!(t.y, orig.y);
            assert_eq!(t.lane, orig.lane);
            assert_eq!(t.caption, orig.caption);
            assert_eq!(t.align, orig.align);
            assert!(p.matches(&t), "preset {} should match after apply_preset", p.id);
            for other in &PRESETS {
                if other.id != p.id {
                    assert!(!other.matches(&t), "preset {} must not match {}", other.id, p.id);
                }
            }
        }
    }
}

