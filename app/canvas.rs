//! Drawing, input, and frame-rate-independent smooth UI animations for an immediate-mode interface.
//! Positions are in pixels; `k` is the display's scale.

use crate::platform;
use crate::platform::Quad;
use std::time::Instant;

pub const BACK: u32 = 0xFF14_1210;
pub const PANEL: u32 = 0xFF1F_1C1A;
pub const CARD: u32 = 0xFF28_2421;
pub const RAISED: u32 = 0xFF34_302D;
pub const HOVER: u32 = 0xFF49_433F;
pub const BORDER: u32 = 0xFF3F_3A36;
pub const ACCENT: u32 = 0xFFE0_B43A;
pub const ACCENT_HI: u32 = 0xFFED_C65A;
pub const TEXT: u32 = 0xFFF4_F2F0;
pub const DIM: u32 = 0xFFA4_9C96;
pub const WARN: u32 = 0xFF5A_6BF0;
/// Texts kept as textures; the one used longest ago goes first.
const TEXTS: usize = 160;

#[derive(Clone, Copy)]
pub struct Rect { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Rect { Rect { x, y, w, h } }
    pub fn has(&self, x: f32, y: f32) -> bool { x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h }
    pub fn inset(&self, d: f32) -> Rect { Rect { x: self.x + d, y: self.y + d, w: self.w - 2.0 * d, h: self.h - 2.0 * d } }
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
}

impl Canvas {
    pub fn new() -> Canvas {
        Canvas { quads: Vec::new(), texts: Vec::new(), anims: Vec::new(), frame_id: 0, last_frame: Instant::now(), dt: 1.0 / 60.0, moving: false,
            tick: 0, w: 0.0, h: 0.0, k: 1.0, mx: -1.0, my: -1.0,
            pressed: false, released: false, held: false, wheel: 0.0, ctrl: false, alt: false, double_click: false, live: true, quiet: false, cursor: 0, tip: None }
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
        let back = if !on { 0xFF28_2523 }
            else if strong { lerp_color(ACCENT, ACCENT_HI, hv) }
            else { lerp_color(RAISED, HOVER, hv) };
        let border = if !on { 0xFF30_2C29 }
            else if strong { lerp_color(ACCENT, ACCENT_HI, hv) }
            else { lerp_color(BORDER, 0xFF60_5852, hv) };
        self.box_border(draw_r, back, border, 6.0 * self.k);
        let color = if !on { 0xFF70_6A66 } else if strong { 0xFF14_1210 } else { TEXT };
        self.centered(name, 13.0, draw_r, color);
        if !tip.is_empty() { self.tip(r, tip); }
        if over && on { self.cursor = 2; }
        on && self.click(r)
    }
    /// Tooltips go over everything, so they are drawn last, with smooth fade-in.
    pub fn end(&mut self) {
        if let Some((s, r)) = self.tip.take() {
            let k = self.k;
            let a = self.anim_from(id_hash(&s, r.x, r.y) ^ 0x7777, 0.0, 1.0, 18.0);
            let w = self.width(&s, 12.0) + 16.0 * k;
            let x = r.x + r.w / 2.0 - w / 2.0;
            let x = if x + w > self.w - 4.0 { self.w - 4.0 - w } else { x };
            let x = if x < 4.0 { 4.0 } else { x };
            let below = r.y + r.h + 34.0 * k < self.h;
            let slide = (1.0 - a) * 4.0 * k;
            let y = if below { r.y + r.h + 6.0 * k - slide } else { r.y - 32.0 * k + slide };
            let b = Rect::new(x, y, w, 26.0 * k);
            self.box_border(b, with_alpha(0xFF0C_0A09, a), with_alpha(BORDER, a), 5.0 * k);
            self.centered(&s, 12.0, b, with_alpha(TEXT, a));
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
