//! Drawing, input, and frame-rate-independent smooth UI animations for an immediate-mode interface.
//! Positions are in pixels; `k` is the display's scale.

use crate::platform;
use crate::platform::Quad;
use std::time::Instant;

// Obsidian Studio + Signal Vermilion (0xAABBGGRR byte order)
pub const BACK: u32 = 0xFF0E_0B09;        // #090B0E
pub const SURFACE_LO: u32 = 0xFF16_110E;  // #0E1116
pub const PANEL: u32 = 0xFF1F_1713;       // #13171F
pub const CARD: u32 = 0xFF29_1F19;        // #191F29
pub const RAISED: u32 = 0xFF38_2A22;      // #222A38
pub const HOVER: u32 = 0xFF48_362C;       // #2C3648
pub const SURFACE_HI: u32 = 0xFF52_3E32;  // #323E52
pub const BORDER: u32 = 0xFF40_3128;      // #283140
pub const BORDER_HI: u32 = 0xFF63_4B3D;   // #3D4B63
pub const TEXT: u32 = 0xFFFA_F6F4;        // #F4F6FA
pub const TEXT_SUB: u32 = 0xFFD4_C2B8;    // #B8C2D4
pub const DIM: u32 = 0xFF9F_8A7D;         // #7D8A9F
pub const INK: u32 = 0xFF12_0D0B;         // #0B0D12 (high-contrast dark text on ACCENT)
pub const ACCENT: u32 = 0xFF36_5AFF;      // #FF5A36 Signal Vermilion
pub const ACCENT_HI: u32 = 0xFF59_7AFF;   // #FF7A59
pub const ACCENT_SOFT: u32 = 0x2E36_5AFF; // rgba(255,90,54,0.18)
pub const WARN: u32 = 0xFF5C_3BFF;        // #FF3B5C Tally Crimson
// Semantic NLE track colors (0xAABBGGRR byte order)
pub const TRACK_VIDEO: u32 = 0xFFF8_BD38; // #38BDF8 Filmstrip Cyan
pub const TRACK_LAYER: u32 = 0xFFFA_8BA7; // #A78BFA Prism Violet
pub const TRACK_TITLE: u32 = 0xFF24_BFFB; // #FBBF24 Cue Amber
pub const TRACK_AUDIO: u32 = 0xFFBF_D42D; // #2DD4BF Wave Teal
/// Texts kept as textures; the one used longest ago goes first.
const TEXTS: usize = 160;

#[derive(Clone, Copy)]
pub struct Rect { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Rect { Rect { x, y, w, h } }
    pub fn has(&self, x: f32, y: f32) -> bool { x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h }
    pub fn inset(&self, d: f32) -> Rect { Rect { x: self.x + d, y: self.y + d, w: self.w - 2.0 * d, h: self.h - 2.0 * d } }
}
/// Horizontal flow layout cursor for placing toolbar controls without overlapping offsets.
#[derive(Clone, Copy)]
pub struct Row { pub x: f32, pub y: f32, pub h: f32, pub gap: f32 }
impl Row {
    pub fn new(x: f32, y: f32, h: f32, gap: f32) -> Row { Row { x, y, h, gap } }
    pub fn take(&mut self, w: f32) -> Rect {
        let r = Rect::new(self.x, self.y, w, self.h);
        self.x += w + self.gap;
        r
    }
    pub fn skip(&mut self, w: f32) { self.x += w; }
}
struct Text { s: String, px: f32, tex: u64, w: f32, h: f32, used: u64 }
struct AnimVal { id: u64, val: f32, seen: u64 }

/// Linearly blends two 0xAABBGGRR colors by `t` in 0..1.
pub fn lerp_color(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let ch = |sh: u32| {
        let ca = ((a >> sh) & 255) as f32;
        let cb = ((b >> sh) & 255) as f32;
        ((ca + (cb - ca) * t).round() as u32) << sh
    };
    ch(0) | ch(8) | ch(16) | ch(24)
}
/// Multiplies the alpha channel of a 0xAABBGGRR color by `mul` in 0..1.
pub fn with_alpha(c: u32, mul: f32) -> u32 {
    let a = (((c >> 24) & 255) as f32 * mul.clamp(0.0, 1.0)).round() as u32;
    (c & 0x00FF_FFFF) | (a << 24)
}
/// Smooth cubic ease-out in 0..1.
pub fn ease_out(t: f32) -> f32 { let u = 1.0 - t.clamp(0.0, 1.0); 1.0 - u * u * u }
/// Fast FNV-1a hash for stable immediate-mode animation IDs.
pub fn id_hash(tag: &str, x: f32, y: f32) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in tag.as_bytes() { h ^= *b as u64; h = h.wrapping_mul(0x100_0000_01b3); }
    let qx = (x / 12.0).round() as i32 as u64;
    let qy = (y / 12.0).round() as i32 as u64;
    h ^= qx.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ qy.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h
}

/// Entry in an Obsidian Studio popup context menu.
#[derive(Clone, Copy)]
pub struct MenuItem<'a> {
    pub id: u32,
    pub label: &'a str,
    pub hint: &'a str,     // e.g. "Ctrl+D", "Del"
    pub danger: bool,      // WARN crimson text tint
    pub enabled: bool,
    pub sep_before: bool,  // thin BORDER divider line above item
}

/// Result returned by [`Canvas::popup_menu`] for the current frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MenuAction { None, Pick(u32), Dismiss }

pub struct Canvas {
    pub quads: Vec<Quad>,
    texts: Vec<Text>,
    anims: Vec<AnimVal>,
    frame_id: u64,
    last_frame: Instant,
    dt: f32,
    moving: bool,
    tick: u64,
    pub w: f32, pub h: f32, pub k: f32,
    pub mx: f32, pub my: f32,
    /// The button went down, or up, in the event being handled.
    pub pressed: bool, pub released: bool, pub held: bool,
    pub wheel: f32, pub ctrl: bool, pub alt: bool, pub double_click: bool,
    /// Off while a dialog covers what is being laid out.
    pub live: bool,
    /// No tooltips.
    pub quiet: bool,
    pub cursor: u32,
    tip: Option<(String, Rect)>,
    tip_id: u64,
    tip_since: Option<Instant>,
}

impl Canvas {
    pub fn new() -> Canvas {
        Canvas { quads: Vec::new(), texts: Vec::new(), anims: Vec::new(), frame_id: 0, last_frame: Instant::now(), dt: 1.0 / 60.0, moving: false,
            tick: 0, w: 0.0, h: 0.0, k: 1.0, mx: -1.0, my: -1.0,
            pressed: false, released: false, held: false, wheel: 0.0, ctrl: false, alt: false, double_click: false, live: true, quiet: false, cursor: 0, tip: None, tip_id: 0, tip_since: None }
    }
    /// Lets go of every texture. They are made again when they are needed.
    pub fn forget(&mut self) {
        while let Some(t) = self.texts.pop() { platform::free_texture(t.tex); }
        self.quads.clear();
    }
    pub fn begin(&mut self) {
        let now = Instant::now();
        self.dt = now.duration_since(self.last_frame).as_secs_f32().clamp(0.001, 0.05);
        self.last_frame = now;
        self.frame_id += 1;
        let keep_from = self.frame_id.saturating_sub(3);
        self.anims.retain(|a| a.seen >= keep_from);
        self.moving = false;
        let (w, h, k) = platform::window_size();
        self.w = w; self.h = h; self.k = k;
        self.quads.clear();
        self.tip = None;
        self.cursor = 0;
        self.live = true;
    }
    /// Exponentially smooths a value toward `target` (frame-rate independent). Stops redrawing once settled.
    pub fn anim(&mut self, id: u64, target: f32, speed: f32) -> f32 { self.anim_from(id, target, target, speed) }
    /// Same as `anim`, starting at `start` the first frame `id` appears (for fade/slide-in transitions).
    pub fn anim_from(&mut self, id: u64, start: f32, target: f32, speed: f32) -> f32 {
        let f = 1.0 - (-speed * self.dt).exp();
        for a in self.anims.iter_mut() {
            if a.id == id {
                a.seen = self.frame_id;
                if (target - a.val).abs() > 0.004 {
                    a.val += (target - a.val) * f;
                    self.moving = true;
                } else {
                    a.val = target;
                }
                return a.val;
            }
        }
        let val = if (target - start).abs() > 0.004 { self.moving = true; start + (target - start) * f } else { target };
        self.anims.push(AnimVal { id, val, seen: self.frame_id });
        val
    }
    /// Whether any UI animation is still in motion (the main loop draws at 60 fps only while true).
    pub fn animating(&self) -> bool { self.moving }
    pub fn over(&self, r: Rect) -> bool { self.live && r.has(self.mx, self.my) }
    pub fn click(&self, r: Rect) -> bool { self.pressed && self.over(r) }

    pub fn rect(&mut self, r: Rect, color: u32, radius: f32) {
        if r.w <= 0.0 || r.h <= 0.0 { return; }
        let radius = if radius > r.w / 2.0 { r.w / 2.0 } else { radius };
        self.quads.push(Quad { x: r.x, y: r.y, w: r.w, h: r.h, u: 0.0, v: 0.0, uw: 1.0, vh: 1.0, color, radius, kind: 0, turns: 0, tex: 0, look: [0; 4], angle: 0.0, blur: [0.0; 5] });
    }
    /// Draws a rounded box with a crisp 1px outer border.
    pub fn box_border(&mut self, r: Rect, fill: u32, border: u32, radius: f32) {
        let b = if self.k > 1.5 { 1.5 } else { 1.0 };
        self.rect(r, border, radius);
        self.rect(r.inset(b), fill, (radius - b).max(0.0));
    }
    /// Layered subtle rounded dark drop shadow for floating dialogs, tooltips, toasts, and popup cards.
    pub fn shadow_soft(&mut self, r: Rect, rad: f32, spread: f32, alpha: f32) {
        if alpha <= 0.004 || spread <= 0.0 || r.w <= 0.0 || r.h <= 0.0 { return; }
        let a = alpha.clamp(0.0, 1.0);
        for (mul, dy_mul, layer_a) in [(1.0, 0.36, 0.16), (0.62, 0.24, 0.24), (0.30, 0.12, 0.32)] {
            let s = spread * mul;
            let sr = Rect::new(r.x - s, r.y - s * 0.65 + s * dy_mul, r.w + 2.0 * s, r.h + 1.65 * s + s * dy_mul);
            self.rect(sr, with_alpha(0xFF00_0000, a * layer_a), rad + s * 0.6);
        }
    }
    /// Draws a crisp outer keyboard-focus ring without painting over the control interior.
    pub fn focus_ring(&mut self, r: Rect, rad: f32) {
        if r.w <= 0.0 || r.h <= 0.0 { return; }
        let k = self.k;
        let t = (1.5 * k).max(1.0);
        let pad = 2.0 * k;
        let c = with_alpha(ACCENT, 0.88);
        let rr = rad.clamp(0.0, 4.0 * k);
        let outer = Rect::new(r.x - pad, r.y - pad, r.w + 2.0 * pad, r.h + 2.0 * pad);
        self.rect(Rect::new(outer.x, outer.y, outer.w, t), c, rr.min(t));
        self.rect(Rect::new(outer.x, outer.y + outer.h - t, outer.w, t), c, rr.min(t));
        self.rect(Rect::new(outer.x, outer.y, t, outer.h), c, rr.min(t));
        self.rect(Rect::new(outer.x + outer.w - t, outer.y, t, outer.h), c, rr.min(t));
    }
    /// Draws a sleek thin pill scrollbar thumb only when `total > view`, auto-brightening on hover or when `active`.
    pub fn scrollbar(&mut self, track: Rect, offset: f32, view: f32, total: f32, active: bool) {
        if total <= view || view <= 0.0 || track.w <= 0.0 || track.h <= 0.0 { return; }
        let k = self.k;
        let hot = active || self.over(track);
        let t = self.anim(id_hash("sb", track.x, track.y), if hot { 1.0 } else { 0.0 }, 18.0);
        let thumb_w = (4.0 * k + 2.0 * k * t).min(track.w);
        let thumb_h = (track.h * (view / total)).clamp((18.0 * k).min(track.h), track.h);
        let max_off = (total - view).max(1e-3);
        let frac = (offset / max_off).clamp(0.0, 1.0);
        let ty = track.y + frac * (track.h - thumb_h);
        let tx = track.x + (track.w - thumb_w) / 2.0;
        let col = lerp_color(with_alpha(BORDER_HI, 0.55), with_alpha(TEXT_SUB, 0.88), t);
        self.rect(Rect::new(tx, ty, thumb_w, thumb_h), col, thumb_w / 2.0);
    }
    /// Draws a premultiplied RGBA texture (`kind = 5`, e.g., vector logo) with smooth alpha.
    pub fn sprite(&mut self, tex: u64, r: Rect, alpha: f32) {
        if tex == 0 || alpha <= 0.004 || r.w <= 0.0 || r.h <= 0.0 { return; }
        self.quads.push(Quad { x: r.x, y: r.y, w: r.w, h: r.h, u: 0.0, v: 0.0, uw: 1.0, vh: 1.0,
            color: with_alpha(0xFFFF_FFFF, alpha), radius: 0.0, kind: 5, turns: 0, tex, look: [0; 4], angle: 0.0, blur: [0.0; 5] });
    }
    pub fn line(&mut self, from: (f32, f32), to: (f32, f32), thick: f32, color: u32) {
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let long = (dx * dx + dy * dy).sqrt();
        let (x, y) = ((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0);
        // Straight ones are whole pixels, which is sharper.
        if dy.abs() < 0.5 { self.rect(Rect::new((x - long / 2.0).round(), (y - thick / 2.0).round(), long.round() + thick, thick), color, 0.0); return; }
        if dx.abs() < 0.5 { self.rect(Rect::new((x - thick / 2.0).round(), (y - long / 2.0).round(), thick, long.round()), color, 0.0); return; }
        self.stroke(from, to, thick, color);
    }
    /// The same wherever it lies, for the parts of a curve.
    pub fn stroke(&mut self, from: (f32, f32), to: (f32, f32), thick: f32, color: u32) {
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let long = (dx * dx + dy * dy).sqrt() + thick / 2.0;
        self.rect(Rect::new((from.0 + to.0 - long) / 2.0, (from.1 + to.1 - thick) / 2.0, long, thick), color, 0.0);
        if let Some(q) = self.quads.last_mut() { q.angle = if dy.abs() < 1e-3 { 1e-6 } else { dy.atan2(dx) }; } // not 0, for smooth edges
    }
    /// A square on its corner, filled or only its edge, with `inside` in the middle.
    pub fn diamond(&mut self, x: f32, y: f32, size: f32, color: u32, filled: bool, inside: u32) {
        let thin = 3.0 * self.k;
        let mut one = |s: f32, color: u32| {
            self.rect(Rect::new(x - s / 2.0, y - s / 2.0, s, s), color, 0.0);
            if let Some(q) = self.quads.last_mut() { q.angle = std::f32::consts::FRAC_PI_4; }
        };
        one(size * 0.8, color);
        if !filled { one(size * 0.8 - thin, inside); }
    }
    /// The left `part` of a picture, in `r`.
    pub fn picture(&mut self, tex: u64, r: Rect, from: f32, part: f32, radius: f32, look: [i8; 4]) {
        self.quads.push(Quad { x: r.x, y: r.y, w: r.w, h: r.h, u: from, v: 0.0, uw: part, vh: 1.0, color: 0xFFFF_FFFF, radius, kind: 4, turns: 0, tex, look, angle: 0.0, blur: [0.0; 5] });
    }
    fn raster(&mut self, s: &str, px: f32) -> Option<(u64, f32, f32)> {
        self.tick += 1;
        for t in self.texts.iter_mut() {
            if t.px == px && t.s.as_str() == s { t.used = self.tick; return Some((t.tex, t.w, t.h)); }
        }
        if self.texts.len() >= TEXTS {
            let mut oldest = 0;
            for i in 1..self.texts.len() { if self.texts[i].used < self.texts[oldest].used { oldest = i; } }
            platform::free_texture(self.texts.swap_remove(oldest).tex);
        }
        let (tex, w, h) = platform::raster(s, px)?;
        self.texts.push(Text { s: String::from(s), px, tex, w, h, used: self.tick });
        Some((tex, w, h))
    }
    pub fn width(&mut self, s: &str, size: f32) -> f32 {
        let px = size * self.k;
        match self.raster(s, px) { Some((_, w, _)) => w, None => 0.0 }
    }
    /// Text with its middle at the height `y`, cut off after `room` pixels.
    pub fn label(&mut self, s: &str, size: f32, x: f32, y: f32, room: f32, color: u32) {
        if s.is_empty() || room < 4.0 { return; }
        let px = size * self.k;
        if let Some((tex, w, h)) = self.raster(s, px) {
            let shown = if w > room { room } else { w };
            self.quads.push(Quad { x: x.floor(), y: (y - h / 2.0).floor(), w: shown, h, u: 0.0, v: 0.0, uw: shown / w, vh: 1.0,
                color, radius: 0.0, kind: 1, turns: 0, tex, look: [0; 4], angle: 0.0, blur: [0.0; 5] });
        }
    }
    pub fn centered(&mut self, s: &str, size: f32, r: Rect, color: u32) {
        let w = self.width(s, size);
        let x = if w < r.w { r.x + (r.w - w) / 2.0 } else { r.x };
        self.label(s, size, x, r.y + r.h / 2.0, r.w, color);
    }
    pub fn tip(&mut self, r: Rect, s: &str) { if self.over(r) && !self.held && !self.quiet { self.tip = Some((String::from(s), r)); } }

    /// Interactive elevated card with smooth hover glow and subtle lift; returns `(clicked, hover_t)`.
    pub fn card(&mut self, tag: &str, r: Rect, radius: f32, highlight: bool) -> (bool, f32) {
        let over = self.over(r);
        let id = id_hash(tag, r.x, r.y);
        let hv = self.anim(id, if over { 1.0 } else { 0.0 }, 16.0);
        let pr = self.anim(id ^ 0x55AA, if over && self.held { 1.0 } else { 0.0 }, 24.0);
        let draw_r = Rect::new(r.x, r.y - hv * 2.0 * self.k + pr * 1.0 * self.k, r.w, r.h);
        let fill = lerp_color(CARD, RAISED, hv * 0.65);
        let border = if highlight { lerp_color(with_alpha(ACCENT, 0.55), ACCENT, hv) } else { lerp_color(BORDER, ACCENT, hv * 0.85) };
        self.box_border(draw_r, fill, border, radius);
        if over { self.cursor = 2; }
        (self.click(r), hv)
    }

    pub fn button(&mut self, r: Rect, name: &str, tip: &str, on: bool, strong: bool) -> bool {
        let over = self.over(r);
        let id = id_hash(name, r.x, r.y);
        let hv = self.anim(id, if over && on { 1.0 } else { 0.0 }, 18.0);
        let pr = self.anim(id ^ 0x33CC, if over && on && self.held { 1.0 } else { 0.0 }, 26.0);
        let draw_r = if pr > 0.01 { r.inset(pr * 0.8 * self.k) } else { r };
        let back = if !on { PANEL }
            else if strong { lerp_color(lerp_color(ACCENT, ACCENT_HI, hv), 0xFF1E_3DD9, pr * 0.25) }
            else { lerp_color(lerp_color(RAISED, HOVER, hv), SURFACE_LO, pr * 0.35) };
        let border = if !on { 0xFF2B_211B }
            else if strong { lerp_color(lerp_color(ACCENT, ACCENT_HI, hv), ACCENT_HI, pr * 0.5) }
            else { lerp_color(lerp_color(BORDER, BORDER_HI, hv), with_alpha(ACCENT, 0.85), pr * 0.55) };
        self.box_border(draw_r, back, border, 6.0 * self.k);
        if on {
            let b = if self.k > 1.5 { 1.5 } else { 1.0 };
            let rim_pad = (5.0 * self.k).min(draw_r.w * 0.25);
            self.rect(Rect::new(draw_r.x + rim_pad, draw_r.y + b, (draw_r.w - 2.0 * rim_pad).max(0.0), 1.0), 0x14FF_FFFF, 0.0);
        }
        let color = if !on { 0xFF6B_5C52 } else if strong { INK } else { TEXT };
        self.centered(name, 13.0, draw_r, color);
        if !tip.is_empty() { self.tip(r, tip); }
        if over && on { self.cursor = 2; }
        on && self.click(r)
    }
    /// Clean floating toast card with soft drop shadow, crisp border, and left accent bar.
    pub fn toast_card(&mut self, r: Rect, text: &str, size: f32, alpha: f32, warn: bool) {
        if alpha <= 0.004 || r.w <= 0.0 || r.h <= 0.0 { return; }
        let k = self.k;
        let accent = if warn { WARN } else { ACCENT };
        self.shadow_soft(r, 8.0 * k, 12.0 * k, alpha * 0.72);
        self.box_border(r, with_alpha(SURFACE_LO, 0.96 * alpha), with_alpha(if warn { WARN } else { BORDER_HI }, alpha), 8.0 * k);
        let bar_w = (3.0 * k).max(2.0);
        let bar_pad_y = (6.0 * k).min(r.h * 0.25);
        self.rect(Rect::new(r.x + 1.0, r.y + bar_pad_y, bar_w, (r.h - 2.0 * bar_pad_y).max(0.0)), with_alpha(accent, alpha), bar_w / 2.0);
        let pad_l = 12.0 * k;
        let pad_r = 10.0 * k;
        self.label(text, size, r.x + pad_l, r.y + r.h / 2.0, (r.w - pad_l - pad_r).max(0.0), with_alpha(TEXT, alpha));
    }
    /// Draws a sleek Obsidian Studio popup context menu clamped inside `[8, view_w - w - 8]` x `[8, view_h - h - 8]`.
    pub fn popup_menu(&mut self, x: f32, y: f32, items: &[MenuItem<'_>], view_w: f32, view_h: f32) -> MenuAction {
        if items.is_empty() {
            return if self.pressed { MenuAction::Dismiss } else { MenuAction::None };
        }
        let k = self.k;
        let pad_x = 5.0 * k;
        let pad_y = 6.0 * k;
        let inner_pad = 10.0 * k;
        let row_h = 28.0 * k;
        let sep_h = 9.0 * k;
        let font = 12.5;
        let hint_font = 11.0;

        let mut max_content = 0.0_f32;
        let mut h = pad_y * 2.0;
        for (i, item) in items.iter().enumerate() {
            if i > 0 && item.sep_before { h += sep_h; }
            h += row_h;
            let lw = self.width(item.label, font);
            let hw = if !item.hint.is_empty() { self.width(item.hint, hint_font) + 20.0 * k } else { 0.0 };
            max_content = max_content.max(lw + hw);
        }
        let w = (max_content + 2.0 * (pad_x + inner_pad)).clamp(196.0 * k, 220.0 * k);

        let margin = 8.0 * k;
        let max_x = (view_w - w - margin).max(margin);
        let max_y = (view_h - h - margin).max(margin);
        let menu = Rect::new(x.clamp(margin, max_x), y.clamp(margin, max_y), w, h);

        let rad = 8.0 * k;
        self.shadow_soft(menu, rad, 14.0 * k, 0.85);
        self.box_border(menu, PANEL, BORDER_HI, rad);
        let b = if k > 1.5 { 1.5 } else { 1.0 };
        let rim_pad = (6.0 * k).min(menu.w * 0.25);
        self.rect(Rect::new(menu.x + rim_pad, menu.y + b, (menu.w - 2.0 * rim_pad).max(0.0), 1.0), 0x16FF_FFFF, 0.0);

        let mut action = MenuAction::None;
        let mut cy = menu.y + pad_y;
        for (i, item) in items.iter().enumerate() {
            if i > 0 && item.sep_before {
                let sep_y = (cy + sep_h * 0.5).floor();
                self.rect(Rect::new(menu.x + 10.0 * k, sep_y, (menu.w - 20.0 * k).max(0.0), 1.0), BORDER, 0.0);
                cy += sep_h;
            }
            let row = Rect::new(menu.x + pad_x, cy, menu.w - 2.0 * pad_x, row_h);
            let hovered = item.enabled && row.has(self.mx, self.my);
            if hovered {
                let hi = if item.danger { with_alpha(WARN, 0.16) } else { HOVER };
                self.rect(row, hi, 5.0 * k);
                self.cursor = 2;
                if self.pressed {
                    action = MenuAction::Pick(item.id);
                }
            }
            let (label_col, hint_col) = if !item.enabled {
                (with_alpha(DIM, 0.55), with_alpha(DIM, 0.40))
            } else if item.danger {
                (WARN, if hovered { with_alpha(WARN, 0.80) } else { DIM })
            } else {
                (TEXT, DIM)
            };
            let ty = row.y + row.h * 0.5;
            let left_x = row.x + inner_pad;
            let right_x = row.x + row.w - inner_pad;
            let hint_w = if !item.hint.is_empty() { self.width(item.hint, hint_font) } else { 0.0 };
            let label_room = if hint_w > 0.0 {
                (right_x - hint_w - 12.0 * k - left_x).max(0.0)
            } else {
                (right_x - left_x).max(0.0)
            };
            self.label(item.label, font, left_x, ty, label_room, label_col);
            if hint_w > 0.0 {
                self.label(item.hint, hint_font, right_x - hint_w, ty, hint_w + 1.0, hint_col);
            }
            cy += row_h;
        }

        if self.pressed && !menu.has(self.mx, self.my) {
            action = MenuAction::Dismiss;
        }
        action
    }
    /// Tooltips go over everything, so they are drawn last, after a ~300 ms delay with smooth fade-in.
    pub fn end(&mut self) {
        if let Some((s, r)) = self.tip.take() {
            let id = id_hash(&s, r.x, r.y);
            if self.tip_id != id {
                self.tip_id = id;
                self.tip_since = Some(self.last_frame);
            }
            let elapsed = self.tip_since.map_or(0.0, |t| self.last_frame.saturating_duration_since(t).as_secs_f32());
            if elapsed < 0.30 {
                self.moving = true;
            } else {
                let k = self.k;
                let a = self.anim_from(id ^ 0x7777, 0.0, 1.0, 18.0);
                let w = self.width(&s, 12.0) + 16.0 * k;
                let x = r.x + r.w / 2.0 - w / 2.0;
                let x = if x + w > self.w - 4.0 { self.w - 4.0 - w } else { x };
                let x = if x < 4.0 { 4.0 } else { x };
                let below = r.y + r.h + 34.0 * k < self.h;
                let slide = (1.0 - a) * 4.0 * k;
                let y = if below { r.y + r.h + 6.0 * k - slide } else { r.y - 32.0 * k + slide };
                let b = Rect::new(x, y, w, 26.0 * k);
                self.shadow_soft(b, 5.0 * k, 8.0 * k, a * 0.65);
                self.box_border(b, with_alpha(BACK, a), with_alpha(BORDER_HI, a), 5.0 * k);
                self.centered(&s, 12.0, b, with_alpha(TEXT, a));
            }
        } else {
            self.tip_id = 0;
            self.tip_since = None;
        }
        platform::set_cursor(self.cursor);
    }
}

/// `mm:ss.d` or `h:mm:ss.d`, from ticks.
pub fn time(t: i64) -> String {
    let tenths = t / (crate::timeline::TICKS / 10);
    let (m, s, d) = (tenths / 600, tenths / 10 % 60, tenths % 10);
    if m >= 60 { format!("{}:{:02}:{:02}.{}", m / 60, m % 60, s, d) } else { format!("{:02}:{:02}.{}", m, s, d) }
}
