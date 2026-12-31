//! How a clip looks, and how that changes while it is on: keys, and the curves between them. Pure, like the timeline.
//! A key's time is that of the clip's file, so it stays with what is seen then when the clip is cut, split or made faster.

use crate::timeline::{Look, Pose, GRID, MAX_SCALE, MIN_SCALE, PLAIN, TICKS, WHOLE};

/// What can move, by its place in `Values`: where the middle is, the size, the angle, the opacity, the four of a look, and the six of a mask.
pub const PROPS: usize = 15;
/// Each in the unit that a pose, look, or mask has it in. Between two keys it isn't a whole number.
pub type Values = [f32; PROPS];
pub const PLACE: [usize; 2] = [0, 1];
pub const POSE: [usize; 5] = [0, 1, 2, 3, 4];
pub const COLORS: [usize; 4] = [5, 6, 7, 8];
pub const MASK: [usize; 6] = [9, 10, 11, 12, 13, 14];
/// A key has its value in this many parts of a unit.
pub const PARTS: i32 = 100;
pub const MOST_KEYS: usize = 5_000;
/// Ten turns, so that a picture can go round more than once.
pub const TURNS: i32 = 3_600;
/// Shortest and longest clip animation duration (or loop cycle), in ticks.
pub const MIN_ANIM: i64 = GRID * 6;
pub const MAX_ANIM: i64 = TICKS * 5;
pub const DEFAULT_ANIM: i64 = TICKS / 2;
pub const DEFAULT_LOOP: i64 = TICKS;
/// Maximum stacked effects per clip.
pub const MAX_EFFECTS: usize = 3;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum FxGroup { Light, Lens, Style }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum FxKind {
    Bloom, Vignette, Grain, Sharpen,
    Blur, ZoomBlur, Chromatic, Fisheye,
    Glitch, Vhs, Shake, Flash,
}
impl FxKind {
    pub const LIGHT: [FxKind; 4] = [Self::Bloom, Self::Vignette, Self::Grain, Self::Sharpen];
    pub const LENS: [FxKind; 4] = [Self::Blur, Self::ZoomBlur, Self::Chromatic, Self::Fisheye];
    pub const STYLE: [FxKind; 4] = [Self::Glitch, Self::Vhs, Self::Shake, Self::Flash];
    pub const ALL: [FxKind; 12] = [Self::Bloom, Self::Vignette, Self::Grain, Self::Sharpen, Self::Blur, Self::ZoomBlur, Self::Chromatic, Self::Fisheye, Self::Glitch, Self::Vhs, Self::Shake, Self::Flash];
    pub fn group(self) -> FxGroup {
        match self { Self::Bloom | Self::Vignette | Self::Grain | Self::Sharpen => FxGroup::Light, Self::Blur | Self::ZoomBlur | Self::Chromatic | Self::Fisheye => FxGroup::Lens, _ => FxGroup::Style }
    }
    /// Shader kind id matching `FcEffect.kind` in `fc_platform.h`.
    pub fn code(self) -> u32 {
        match self {
            Self::Bloom => 1, Self::Vignette => 2, Self::Grain => 3, Self::Sharpen => 4,
            Self::Blur => 5, Self::ZoomBlur => 6, Self::Chromatic => 7, Self::Fisheye => 8,
            Self::Glitch => 9, Self::Vhs => 10, Self::Shake => 11, Self::Flash => 12,
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            Self::Bloom => "bloom", Self::Vignette => "vignette", Self::Grain => "grain", Self::Sharpen => "sharpen",
            Self::Blur => "blur", Self::ZoomBlur => "zoom_blur", Self::Chromatic => "chromatic", Self::Fisheye => "fisheye",
            Self::Glitch => "glitch", Self::Vhs => "vhs", Self::Shake => "shake", Self::Flash => "flash",
        }
    }
    pub fn from_id(s: &str) -> Option<FxKind> { Self::ALL.into_iter().find(|k| k.id() == s) }
    pub fn label(self) -> (&'static str, &'static str) {
        match self {
            Self::Bloom => ("Phát sáng", "Bloom"), Self::Vignette => ("Tối viền", "Vignette"), Self::Grain => ("Nhiễu phim", "Film grain"), Self::Sharpen => ("Sắc nét", "Sharpen"),
            Self::Blur => ("Mờ Gaussian", "Gaussian blur"), Self::ZoomBlur => ("Mờ phóng", "Zoom blur"), Self::Chromatic => ("Lệch sắc", "Chromatic"), Self::Fisheye => ("Mắt cá", "Fisheye"),
            Self::Glitch => ("Glitch", "Glitch"), Self::Vhs => ("VHS", "VHS"), Self::Shake => ("Rung máy", "Shake"), Self::Flash => ("Ánh chớp", "Flash"),
        }
    }
    pub fn varies(self) -> bool { matches!(self, Self::Grain | Self::Glitch | Self::Vhs | Self::Shake | Self::Flash) }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Effect { pub kind: FxKind, pub strength: u8 }
impl Effect { pub fn valid(&self) -> bool { self.strength >= 1 && self.strength <= 100 } }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum AnimGroup { Enter, Leave, Loop }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum AnimKind {
    FadeIn, SlideLeft, SlideRight, SlideUp, SlideDown, ZoomIn, SpinIn, SpringIn, BounceIn, Typewriter,
    FadeOut, SlideOutLeft, SlideOutRight, SlideOutUp, SlideOutDown, ZoomOut, SpinOut, BounceOut,
    Pulse, Sway, Shake, Rock, Float,
}
impl AnimKind {
    pub const ENTER: [AnimKind; 9] = [Self::FadeIn, Self::SlideLeft, Self::SlideRight, Self::SlideUp, Self::SlideDown, Self::ZoomIn, Self::SpinIn, Self::SpringIn, Self::BounceIn];
    pub const TEXT_ENTER: [AnimKind; 9] = [Self::FadeIn, Self::Typewriter, Self::SlideUp, Self::SlideDown, Self::SlideLeft, Self::SlideRight, Self::ZoomIn, Self::SpringIn, Self::BounceIn];
    pub const LEAVE: [AnimKind; 8] = [Self::FadeOut, Self::SlideOutLeft, Self::SlideOutRight, Self::SlideOutUp, Self::SlideOutDown, Self::ZoomOut, Self::SpinOut, Self::BounceOut];
    pub const TEXT_LEAVE: [AnimKind; 6] = [Self::FadeOut, Self::SlideOutUp, Self::SlideOutDown, Self::SlideOutLeft, Self::SlideOutRight, Self::ZoomOut];
    pub const LOOP: [AnimKind; 5] = [Self::Pulse, Self::Sway, Self::Shake, Self::Rock, Self::Float];
    pub fn group(self) -> AnimGroup {
        match self {
            Self::FadeIn | Self::SlideLeft | Self::SlideRight | Self::SlideUp | Self::SlideDown | Self::ZoomIn | Self::SpinIn | Self::SpringIn | Self::BounceIn | Self::Typewriter => AnimGroup::Enter,
            Self::FadeOut | Self::SlideOutLeft | Self::SlideOutRight | Self::SlideOutUp | Self::SlideOutDown | Self::ZoomOut | Self::SpinOut | Self::BounceOut => AnimGroup::Leave,
            _ => AnimGroup::Loop,
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            Self::FadeIn => "fade_in", Self::SlideLeft => "slide_left", Self::SlideRight => "slide_right", Self::SlideUp => "slide_up", Self::SlideDown => "slide_down",
            Self::ZoomIn => "zoom_in", Self::SpinIn => "spin_in", Self::SpringIn => "spring_in", Self::BounceIn => "bounce_in", Self::Typewriter => "typewriter",
            Self::FadeOut => "fade_out", Self::SlideOutLeft => "slide_out_left", Self::SlideOutRight => "slide_out_right", Self::SlideOutUp => "slide_out_up", Self::SlideOutDown => "slide_out_down",
            Self::ZoomOut => "zoom_out", Self::SpinOut => "spin_out", Self::BounceOut => "bounce_out",
            Self::Pulse => "pulse", Self::Sway => "sway", Self::Shake => "shake", Self::Rock => "rock", Self::Float => "float",
        }
    }
    pub fn from_id(s: &str) -> Option<AnimKind> {
        Self::ENTER.into_iter().chain([Self::Typewriter]).chain(Self::LEAVE).chain(Self::LOOP).find(|k| k.id() == s)
    }
    pub fn label(self) -> (&'static str, &'static str) {
        match self {
            Self::FadeIn => ("Mờ dần", "Fade in"), Self::SlideLeft => ("Trượt trái", "Slide left"), Self::SlideRight => ("Trượt phải", "Slide right"),
            Self::SlideUp => ("Trượt lên", "Slide up"), Self::SlideDown => ("Trượt xuống", "Slide down"), Self::ZoomIn => ("Phóng vào", "Zoom in"),
            Self::SpinIn => ("Xoay vào", "Spin in"), Self::SpringIn => ("Lò xo", "Spring"), Self::BounceIn => ("Nảy vào", "Bounce in"), Self::Typewriter => ("Đánh máy", "Typewriter"),
            Self::FadeOut => ("Mờ dần", "Fade out"), Self::SlideOutLeft => ("Trượt trái", "Slide left"), Self::SlideOutRight => ("Trượt phải", "Slide right"),
            Self::SlideOutUp => ("Trượt lên", "Slide up"), Self::SlideOutDown => ("Trượt xuống", "Slide down"), Self::ZoomOut => ("Thu nhỏ", "Zoom out"),
            Self::SpinOut => ("Xoay ra", "Spin out"), Self::BounceOut => ("Nảy ra", "Bounce out"),
            Self::Pulse => ("Nhịp thở", "Pulse"), Self::Sway => ("Đung đưa", "Sway"), Self::Shake => ("Rung", "Shake"), Self::Rock => ("Lắc", "Rock"), Self::Float => ("Bồng bềnh", "Float"),
        }
    }
    /// Offset from the clip's base pose at normalized progress `p` (0..=1 for enter/leave, cycles for loop).
    pub fn at(self, p: f64) -> Delta {
        let w = WHOLE as f32;
        let p = if self.group() == AnimGroup::Loop { p } else { p.max(0.0).min(1.0) };
        let out3 = |t: f64| (1.0 - (1.0 - t).powi(3)) as f32;
        let in3 = |t: f64| t.powi(3) as f32;
        let smooth = |t: f64| (t * t * (3.0 - 2.0 * t)) as f32;
        let tau = p * std::f64::consts::TAU;
        match self {
            Self::FadeIn => Delta { opacity: smooth(p), ..Delta::PLAIN },
            Self::SlideLeft => Delta { dx: w * (1.0 - out3(p)), ..Delta::PLAIN },
            Self::SlideRight => Delta { dx: -w * (1.0 - out3(p)), ..Delta::PLAIN },
            Self::SlideUp => Delta { dy: w * (1.0 - out3(p)), ..Delta::PLAIN },
            Self::SlideDown => Delta { dy: -w * (1.0 - out3(p)), ..Delta::PLAIN },
            Self::ZoomIn => Delta { scale: 0.2 + 0.8 * out3(p), opacity: (p * 3.0).min(1.0) as f32, ..Delta::PLAIN },
            Self::SpinIn => { let e = out3(p); Delta { scale: 0.3 + 0.7 * e, angle: -180.0 * (1.0 - e), opacity: (p * 3.0).min(1.0) as f32, ..Delta::PLAIN } }
            Self::SpringIn => { let e = Ease::Spring.at(p) as f32; Delta { scale: (0.2 + 0.8 * e).max(0.05), opacity: (p * 4.0).min(1.0) as f32, ..Delta::PLAIN } }
            Self::BounceIn => { let e = Ease::Bounce.at(p) as f32; Delta { dy: -w * (1.0 - e), opacity: (p * 5.0).min(1.0) as f32, ..Delta::PLAIN } }
            Self::Typewriter => Delta::PLAIN,
            Self::FadeOut => Delta { opacity: 1.0 - smooth(p), ..Delta::PLAIN },
            Self::SlideOutLeft => Delta { dx: -w * in3(p), ..Delta::PLAIN },
            Self::SlideOutRight => Delta { dx: w * in3(p), ..Delta::PLAIN },
            Self::SlideOutUp => Delta { dy: -w * in3(p), ..Delta::PLAIN },
            Self::SlideOutDown => Delta { dy: w * in3(p), ..Delta::PLAIN },
            Self::ZoomOut => Delta { scale: 1.0 - 0.8 * in3(p), opacity: (1.0 - (p - 0.5).max(0.0) * 2.0).max(0.0) as f32, ..Delta::PLAIN },
            Self::SpinOut => { let e = in3(p); Delta { scale: 1.0 - 0.7 * e, angle: 180.0 * e, opacity: (1.0 - (p - 0.5).max(0.0) * 2.0).max(0.0) as f32, ..Delta::PLAIN } }
            Self::BounceOut => { let e = 1.0 - Ease::Bounce.at(1.0 - p) as f32; Delta { scale: (1.0 - e).max(0.0), opacity: (1.0 - (p - 0.7).max(0.0) / 0.3).max(0.0) as f32, ..Delta::PLAIN } }
            Self::Pulse => Delta { scale: 1.0 + 0.08 * (0.5 - 0.5 * tau.cos()) as f32, ..Delta::PLAIN },
            Self::Sway => Delta { angle: 6.0 * tau.sin() as f32, ..Delta::PLAIN },
            Self::Shake => Delta { dx: 150.0 * (tau * 4.0).sin() as f32, dy: 120.0 * (tau * 6.0).sin() as f32, angle: 2.0 * (tau * 5.0).sin() as f32, ..Delta::PLAIN },
            Self::Rock => Delta { dx: 300.0 * tau.sin() as f32, angle: 3.0 * tau.sin() as f32, ..Delta::PLAIN },
            Self::Float => Delta { dy: -250.0 * tau.sin() as f32, ..Delta::PLAIN },
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Anim {
    pub kind: AnimKind,
    /// Duration (or cycle period for loops) in timeline ticks.
    pub len: i64,
}
impl Anim {
    pub fn valid(&self, group: AnimGroup) -> bool { self.kind.group() == group && self.len >= MIN_ANIM && self.len <= MAX_ANIM }
}

/// How an animation modifies a clip's base pose: position and angle add, scale and opacity multiply.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Delta { pub dx: f32, pub dy: f32, pub scale: f32, pub angle: f32, pub opacity: f32 }
impl Delta {
    pub const PLAIN: Delta = Delta { dx: 0.0, dy: 0.0, scale: 1.0, angle: 0.0, opacity: 1.0 };
    pub fn then(self, o: Delta) -> Delta {
        Delta { dx: self.dx + o.dx, dy: self.dy + o.dy, scale: self.scale * o.scale, angle: self.angle + o.angle, opacity: self.opacity * o.opacity }
    }
}

/// Evaluates combined enter / leave / loop animations at relative time `rel` within a span of `len` ticks.
pub fn eval_anims(enter: Option<Anim>, leave: Option<Anim>, loop_: Option<Anim>, rel: i64, len: i64) -> Delta {
    let mut d = Delta::PLAIN;
    if let Some(a) = enter {
        let dur = a.len.min(len).max(1);
        if rel < dur { d = d.then(a.kind.at(rel as f64 / dur as f64)); }
    }
    if let Some(a) = leave {
        let dur = a.len.min(len).max(1);
        if rel > len - dur { d = d.then(a.kind.at((rel - (len - dur)) as f64 / dur as f64)); }
    }
    if let Some(a) = loop_ {
        d = d.then(a.kind.at(rel as f64 / a.len.max(1) as f64));
    }
    d
}

/// How a value goes from one key to the next.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ease {
    /// A Bézier curve from 0, 0 to 100, 100, by its two handles: x, y, x, y. Above 100 and below 0 it goes too far, and comes back.
    Curve([i32; 4]),
    /// Stays, and jumps at the next key.
    Hold,
    /// Swings around the next key's value, less and less.
    Spring,
    /// Falls onto it, and bounces.
    Bounce,
}
impl Ease {
    pub const STRAIGHT: Ease = Ease::Curve([33, 33, 67, 67]);
    /// How low and how high a handle may be.
    pub const REACH: (i32, i32) = (-100, 200);
    fn valid(&self) -> bool {
        match self { Ease::Curve(c) => [c[0], c[2]].iter().all(|x| *x >= 0 && *x <= 100) && [c[1], c[3]].iter().all(|y| *y >= Ease::REACH.0 && *y <= Ease::REACH.1), _ => true }
    }
    /// How much of the way is done after the part `t` of the time, from 0 to 1 each.
    pub fn at(&self, t: f64) -> f64 {
        if t <= 0.0 { return 0.0; }
        if t >= 1.0 { return 1.0; }
        match self {
            Ease::Curve(c) => {
                let c = c.map(|x| x as f64 / 100.0);
                if c[0] == c[1] && c[2] == c[3] { return t; }
                let bend = |s: f64, a: f64, b: f64| { let r = 1.0 - s; 3.0 * r * r * s * a + 3.0 * r * s * s * b + s * s * s };
                // Its x never goes back, so halving finds the place.
                let (mut low, mut high) = (0.0, 1.0);
                for _ in 0..30 { let s = (low + high) / 2.0; if bend(s, c[0], c[2]) < t { low = s; } else { high = s; } }
                bend((low + high) / 2.0, c[1], c[3])
            }
            Ease::Hold => 0.0,
            Ease::Spring => 1.0 - (-5.0 * t).exp() * (4.5 * std::f64::consts::PI * t).cos(),
            Ease::Bounce => {
                // Four arcs, each a quarter as high as the one before.
                let (much, wide) = (7.5625, 2.75);
                let (at, low) = if t < 1.0 / wide { (0.0, 0.0) } else if t < 2.0 / wide { (1.5, 0.75) } else if t < 2.5 / wide { (2.25, 0.9375) } else { (2.625, 0.984375) };
                much * (t - at / wide) * (t - at / wide) + low
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Key {
    /// What it is of: see `PROPS`.
    pub prop: usize,
    pub at: i64,
    /// In `PARTS` of its unit.
    pub value: i32,
    /// From here to the next one.
    pub ease: Ease,
}

/// All that says how a clip looks. What has keys goes by them alone, and else stays as `pose` and `look` have it.
#[derive(Clone, PartialEq, Debug)]
pub struct View {
    pub look: Look,
    pub pose: Pose,
    /// By what they are of, then by time.
    pub keys: Vec<Key>,
    pub enter: Option<Anim>,
    pub leave: Option<Anim>,
    pub loop_: Option<Anim>,
    /// Motion blur strength, 0 (off) to 100.
    pub blur: u8,
    /// Stacked visual effects, applied in order (up to `MAX_EFFECTS`).
    pub effects: Vec<Effect>,
}
impl View {
    pub const PLAIN: View = View { look: PLAIN, pose: Pose::PLAIN, keys: Vec::new(), enter: None, leave: None, loop_: None, blur: 0, effects: Vec::new() };
    pub fn valid(&self) -> bool {
        self.look.iter().all(|x| *x >= -100 && *x <= 100) && self.pose.valid() && self.keys.len() <= MOST_KEYS && self.blur <= 100
            && self.effects.len() <= MAX_EFFECTS && self.effects.iter().all(|e| e.valid())
            && self.effects.iter().enumerate().all(|(i, e)| !self.effects[..i].iter().any(|o| o.kind == e.kind))
            && self.enter.is_none_or(|a| a.valid(AnimGroup::Enter)) && self.leave.is_none_or(|a| a.valid(AnimGroup::Leave)) && self.loop_.is_none_or(|a| a.valid(AnimGroup::Loop))
            && self.keys.iter().all(|k| k.prop < PROPS && k.at >= 0 && k.ease.valid() && { let (low, high) = limits(k.prop); k.value >= low * PARTS && k.value <= high * PARTS })
            && self.keys.windows(2).all(|w| (w[0].prop, w[0].at) < (w[1].prop, w[1].at))
    }
    pub fn has_anim(&self) -> bool { self.enter.is_some() || self.leave.is_some() || self.loop_.is_some() }
    pub fn has_fx(&self) -> bool { !self.effects.is_empty() }
    pub fn animates(&self) -> bool { !self.keys.is_empty() || self.has_anim() || self.effects.iter().any(|e| e.kind.varies()) }
    pub fn effect(&self, kind: FxKind) -> Option<Effect> { self.effects.iter().copied().find(|e| e.kind == kind) }
    pub fn with_effect(&self, kind: FxKind, strength: Option<u8>) -> Option<View> {
        let mut v = self.clone();
        match (v.effects.iter().position(|e| e.kind == kind), strength) {
            (Some(i), Some(s)) => v.effects[i].strength = s.max(1).min(100),
            (Some(i), None) => { v.effects.remove(i); }
            (None, Some(s)) => { if v.effects.len() >= MAX_EFFECTS { return None; } v.effects.push(Effect { kind, strength: s.max(1).min(100) }); }
            (None, None) => {}
        }
        Some(v)
    }
    pub fn anim(&self, g: AnimGroup) -> Option<Anim> { match g { AnimGroup::Enter => self.enter, AnimGroup::Leave => self.leave, AnimGroup::Loop => self.loop_ } }
    pub fn with_anim(&self, g: AnimGroup, a: Option<Anim>) -> View {
        let mut v = self.clone();
        match g { AnimGroup::Enter => v.enter = a, AnimGroup::Leave => v.leave = a, AnimGroup::Loop => v.loop_ = a }
        v
    }
    /// Combined animation delta at `at` ticks into a clip of length `len` on the timeline.
    pub fn delta(&self, at: i64, len: i64) -> Delta {
        if !self.has_anim() || len <= 0 { return Delta::PLAIN; }
        let at = at.max(0).min(len);
        let (mut e_len, mut l_len) = (self.enter.map_or(0, |a| a.len), self.leave.map_or(0, |a| a.len));
        if e_len + l_len > len {
            let sum = e_len + l_len;
            e_len = (e_len as i128 * len as i128 / sum as i128) as i64;
            l_len = len - e_len;
        }
        let mut d = Delta::PLAIN;
        if let Some(a) = self.enter { if e_len > 0 && at < e_len { d = d.then(a.kind.at(at as f64 / e_len as f64)); } }
        if let Some(a) = self.leave { if l_len > 0 && at > len - l_len { d = d.then(a.kind.at((at - (len - l_len)) as f64 / l_len as f64)); } }
        if let Some(a) = self.loop_ { if a.len > 0 { d = d.then(a.kind.at(at as f64 / a.len as f64)); } }
        d
    }
    /// What is seen at file time `file_at` and timeline offset `clip_at` of a clip of length `clip_len`.
    pub fn shown(&self, file_at: i64, clip_at: i64, clip_len: i64) -> Values {
        let mut v = self.values(file_at);
        if self.has_anim() {
            let d = self.delta(clip_at, clip_len);
            v[0] += d.dx;
            v[1] += d.dy;
            v[2] = (v[2] * d.scale).max(0.0).min(MAX_SCALE as f32 * 2.0);
            v[3] += d.angle;
            v[4] = (v[4] * d.opacity).max(0.0).min(100.0);
        }
        v
    }
    /// The keys of one thing, in order of time.
    pub fn of(&self, prop: usize) -> &[Key] { &self.keys[self.keys.partition_point(|k| k.prop < prop)..self.keys.partition_point(|k| k.prop <= prop)] }
    pub fn moves(&self, props: &[usize]) -> bool { self.keys.iter().any(|k| props.contains(&k.prop)) }
    fn value(&self, prop: usize, at: i64) -> f32 {
        let all = self.of(prop);
        if all.is_empty() { return base(&self.look, &self.pose, prop) as f32; }
        let next = all.partition_point(|k| k.at <= at);
        if next == 0 { return all[0].value as f32 / PARTS as f32; }
        let a = all[next - 1];
        if next == all.len() { return a.value as f32 / PARTS as f32; }
        let b = all[next];
        let part = a.ease.at((at - a.at) as f64 / (b.at - a.at) as f64);
        let (low, high) = limits(prop); // a curve may go too far
        ((a.value as f64 + (b.value - a.value) as f64 * part) / PARTS as f64).max(low as f64).min(high as f64) as f32
    }
    pub fn values(&self, at: i64) -> Values { std::array::from_fn(|i| self.value(i, at)) }
    /// The nearest whole numbers, for the panels. The angle may be more than a turn.
    pub fn pose_at(&self, at: i64) -> Pose {
        let v = |i: usize| self.value(i, at).round() as i32;
        Pose { x: v(0), y: v(1), scale: v(2), angle: v(3), opacity: v(4), ..self.pose }
    }
    pub fn look_at(&self, at: i64) -> Look { std::array::from_fn(|i| self.value(COLORS[i], at).round() as i32) }
    /// When there are keys, in order.
    pub fn moments(&self) -> Vec<i64> {
        let mut all: Vec<i64> = self.keys.iter().map(|k| k.at).collect();
        all.sort();
        all.dedup();
        all
    }
    pub fn has(&self, prop: usize, at: i64) -> bool { self.keys.iter().any(|k| k.prop == prop && k.at == at) }

    /// Changes from `old` to `new` as one sees them at `at`: what moves gets a key then, and the rest is changed for good.
    pub fn posed(&self, at: i64, old: &Pose, new: &Pose) -> View {
        let mut v = self.clone();
        v.pose.crop = new.crop;
        v.pose.flip = new.flip;
        for i in POSE {
            let differs = |i: usize| base(&PLAIN, old, i) != base(&PLAIN, new, i);
            if differs(i) || i < 2 && (differs(0) || differs(1)) { v.give(i, at, base(&PLAIN, new, i)); }
        }
        v
    }
    pub fn colored(&self, at: i64, old: &Look, new: &Look) -> View {
        let mut v = self.clone();
        for i in 0..4 { if old[i] != new[i] { v.give(COLORS[i], at, new[i]); } }
        v
    }
    fn give(&mut self, prop: usize, at: i64, value: i32) {
        if self.of(prop).is_empty() { set_base(&mut self.look, &mut self.pose, prop, value); } else { self.key(prop, at, value * PARTS); }
    }
    fn key(&mut self, prop: usize, at: i64, value: i32) {
        let i = self.keys.partition_point(|k| (k.prop, k.at) < (prop, at));
        if i < self.keys.len() && self.keys[i].prop == prop && self.keys[i].at == at { self.keys[i].value = value; return; }
        // Between two it goes on along the same kind of curve.
        let ease = if i > 0 && self.keys[i - 1].prop == prop { self.keys[i - 1].ease } else { Ease::STRAIGHT };
        self.keys.insert(i, Key { prop, at, value, ease });
    }
    /// Gives these a key, with the values that they have then.
    pub fn keyed(&self, at: i64, props: &[usize]) -> View {
        let mut v = self.clone();
        for p in props { if !self.has(*p, at) { v.key(*p, at, (self.value(*p, at) * PARTS as f32).round() as i32); } }
        v
    }
    /// Without their keys at `at`. What has none left stays as it was then.
    pub fn unkeyed(&self, at: i64, props: &[usize]) -> View {
        let mut v = self.clone();
        v.keys.retain(|k| k.at != at || !props.contains(&k.prop));
        for p in props {
            if self.of(*p).is_empty() || !v.of(*p).is_empty() { continue; }
            let value = self.value(*p, at).round() as i32;
            set_base(&mut v.look, &mut v.pose, *p, value);
        }
        v
    }
    /// As if they had never been changed.
    pub fn reset(&self, props: &[usize]) -> View {
        let mut v = self.clone();
        v.keys.retain(|k| !props.contains(&k.prop));
        for p in props { set_base(&mut v.look, &mut v.pose, *p, base(&PLAIN, &Pose::PLAIN, *p)); }
        v
    }
    /// All keys of one moment at another one, before the next and after the last.
    pub fn moved(&self, from: i64, to: i64) -> View {
        let mut v = self.clone();
        for k in v.keys.iter_mut() { if k.at == from { k.at = to; } }
        v
    }
    /// With this curve after the keys at `at`, or after all of them.
    pub fn eased(&self, at: Option<i64>, ease: Ease) -> View {
        let mut v = self.clone();
        for k in v.keys.iter_mut() { if at.is_none_or(|t| k.at == t) { k.ease = ease; } }
        v
    }
}
fn limits(prop: usize) -> (i32, i32) {
    match prop {
        0 | 1 | 9 | 10 => (-WHOLE, WHOLE * 2),
        2 => (MIN_SCALE, MAX_SCALE),
        3 => (-TURNS, TURNS),
        4 | 14 => (0, 100),
        11 | 12 => (0, WHOLE),
        13 => (-180, 180),
        _ => (-100, 100),
    }
}
fn base(l: &Look, p: &Pose, prop: usize) -> i32 {
    match prop {
        0 => p.x,
        1 => p.y,
        2 => p.scale,
        3 => p.angle,
        4 => p.opacity,
        5..=8 => l[prop - 5],
        9 | 10 => WHOLE / 2,
        11 | 12 => 3000,
        13 => 0,
        14 => 10,
        _ => 0,
    }
}
fn set_base(l: &mut Look, p: &mut Pose, prop: usize, value: i32) {
    match prop {
        0 => p.x = value,
        1 => p.y = value,
        2 => p.scale = value,
        3 => p.angle = (value + 180).rem_euclid(360) - 180,
        4 => p.opacity = value,
        5..=8 => l[prop - 5] = value,
        _ => {}
    }
}
