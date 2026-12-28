//! Drawing and input for an immediate-mode interface: the program calls these for each frame, and gets quads.
//! Positions are in pixels; `k` is the display's scale.

use crate::platform;
use crate::platform::Quad;

pub const BACK: u32 = 0xFF17_1513;
pub const PANEL: u32 = 0xFF24_211F;
pub const RAISED: u32 = 0xFF3A_3532;
pub const HOVER: u32 = 0xFF50_4945;
pub const ACCENT: u32 = 0xFFE0_B43A;
pub const TEXT: u32 = 0xFFF2_F0EE;
pub const DIM: u32 = 0xFFA8_A09A;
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

pub struct Canvas {
    pub quads: Vec<Quad>,
    texts: Vec<Text>,
    tick: u64,
    pub w: f32, pub h: f32, pub k: f32,
    pub mx: f32, pub my: f32,
    /// The button went down, or up, in the event being handled.
    pub pressed: bool, pub released: bool, pub held: bool,
    pub wheel: f32, pub ctrl: bool,
    /// Off while a dialog covers what is being laid out.
    pub live: bool,
    /// No tooltips.
    pub quiet: bool,
    pub cursor: u32,
    tip: Option<(String, Rect)>,
}

impl Canvas {
    pub fn new() -> Canvas {
        Canvas { quads: Vec::new(), texts: Vec::new(), tick: 0, w: 0.0, h: 0.0, k: 1.0, mx: -1.0, my: -1.0,
            pressed: false, released: false, held: false, wheel: 0.0, ctrl: false, live: true, quiet: false, cursor: 0, tip: None }
    }
    /// Lets go of every texture. They are made again when they are needed.
    pub fn forget(&mut self) {
        while let Some(t) = self.texts.pop() { platform::free_texture(t.tex); }
        self.quads.clear();
    }
    pub fn begin(&mut self) {
        let (w, h, k) = platform::window_size();
        self.w = w; self.h = h; self.k = k;
        self.quads.clear();
        self.tip = None;
        self.cursor = 0;
        self.live = true;
    }
    pub fn over(&self, r: Rect) -> bool { self.live && r.has(self.mx, self.my) }
    pub fn click(&self, r: Rect) -> bool { self.pressed && self.over(r) }

    pub fn rect(&mut self, r: Rect, color: u32, radius: f32) {
        if r.w <= 0.0 || r.h <= 0.0 { return; }
        let radius = if radius > r.w / 2.0 { r.w / 2.0 } else { radius };
        self.quads.push(Quad { x: r.x, y: r.y, w: r.w, h: r.h, u: 0.0, v: 0.0, uw: 1.0, vh: 1.0, color, radius, kind: 0, turns: 0, tex: 0, look: [0; 4], angle: 0.0, blur: [0.0; 5] });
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

    pub fn button(&mut self, r: Rect, name: &str, tip: &str, on: bool, strong: bool) -> bool {
        let over = self.over(r);
        let back = if strong && on { ACCENT } else if over && on { HOVER } else { RAISED };
        self.rect(r, back, 6.0 * self.k);
        let color = if !on { 0xFF70_6A66 } else if strong { 0xFF17_1513 } else { TEXT };
        self.centered(name, 13.0, r, color);
        if !tip.is_empty() { self.tip(r, tip); }
        if over && on { self.cursor = 2; }
        on && self.click(r)
    }
    /// Tooltips go over everything, so they are drawn last.
    pub fn end(&mut self) {
        if let Some((s, r)) = self.tip.take() {
            let k = self.k;
            let w = self.width(&s, 12.0) + 16.0 * k;
            let x = r.x + r.w / 2.0 - w / 2.0;
            let x = if x + w > self.w - 4.0 { self.w - 4.0 - w } else { x };
            let x = if x < 4.0 { 4.0 } else { x };
            let below = r.y + r.h + 34.0 * k < self.h;
            let y = if below { r.y + r.h + 6.0 * k } else { r.y - 32.0 * k };
            let b = Rect::new(x, y, w, 26.0 * k);
            self.rect(b, 0xFF0C_0A09, 5.0 * k);
            self.centered(&s, 12.0, b, TEXT);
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
