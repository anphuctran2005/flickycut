//! Draws titles over the picture. The preview and the export both use this, with frames of different sizes.

use crate::platform;
use crate::platform::{Lines, Quad};
use crate::timeline::{Title, WHOLE};

/// More than are ever on at once. The one drawn longest ago goes first.
const KEPT: usize = 8;

struct Drawn { lines: Lines, tex: u64, w: f32, h: f32, used: u64 }
pub struct Titles { all: Vec<Drawn>, tick: u64 }
impl Titles {
    pub fn new() -> Titles { Titles { all: Vec::new(), tick: 0 } }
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
    /// Adds a title to `out`, over a frame that is at `x`, `y`. Returns its place: x, y, width, height.
    pub fn draw(&mut self, out: &mut Vec<Quad>, t: &Title, x: f32, y: f32, w: f32, h: f32) -> Option<(f32, f32, f32, f32)> {
        if t.text.is_empty() { return None; }
        let scale = if w < h { w } else { h } / 1080.0;
        let px = t.size as f32;
        let (tex, tw, th) = self.raster(&Lines { text: t.text.clone(), px, max_w: w / scale * 0.9, scale, title: true })?;
        let left = (x + w * t.x as f32 / WHOLE as f32 - tw / 2.0).round();
        let top = (y + h * t.y as f32 / WHOLE as f32 - th / 2.0).round();
        let mut letters = |dx: f32, dy: f32, color: u32| out.push(Quad {
            x: left + dx, y: top + dy, w: tw, h: th, u: 0.0, v: 0.0, uw: 1.0, vh: 1.0, color, radius: 0.0, kind: 1, turns: 0, tex, look: [0; 4], angle: 0.0, blur: [0.0; 5],
        });
        // An outline, so that it can be read on any picture: dark, or light around dark letters.
        let (r, g, b) = (t.color >> 16 & 255, t.color >> 8 & 255, t.color & 255);
        let edge = if r * 3 + g * 6 + b < 700 { 0xFFFF_FFFF } else { 0xFF00_0000 };
        let d = px * scale * 0.035;
        let s = d * 0.7;
        for (dx, dy) in [(-d, 0.0), (d, 0.0), (0.0, -d), (0.0, d), (-s, -s), (s, -s), (-s, s), (s, s)] { letters(dx, dy, edge); }
        letters(0.0, 0.0, 0xFF00_0000 | b << 16 | g << 8 | r);
        Some((left, top, tw, th))
    }
}
impl Drop for Titles { fn drop(&mut self) { for d in self.all.iter() { platform::free_texture(d.tex); } } }
