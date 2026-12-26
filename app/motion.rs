//! How a clip looks, and how that changes while it is on: keys, and the curves between them. Pure, like the timeline.
//! A key's time is that of the clip's file, so it stays with what is seen then when the clip is cut, split or made faster.

use crate::timeline::{Look, Pose, MAX_SCALE, MIN_SCALE, PLAIN, WHOLE};

/// What can move, by its place in `Values`: where the middle is, the size, the angle, the opacity, and the four of a look.
pub const PROPS: usize = 9;
/// Each in the unit that a pose or a look has it in. Between two keys it isn't a whole number.
pub type Values = [f32; PROPS];
pub const PLACE: [usize; 2] = [0, 1];
pub const POSE: [usize; 5] = [0, 1, 2, 3, 4];
pub const COLORS: [usize; 4] = [5, 6, 7, 8];
/// A key has its value in this many parts of a unit.
pub const PARTS: i32 = 100;
pub const MOST_KEYS: usize = 5_000;
/// Ten turns, so that a picture can go round more than once.
pub const TURNS: i32 = 3_600;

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
}
impl View {
    pub const PLAIN: View = View { look: PLAIN, pose: Pose::PLAIN, keys: Vec::new() };
    pub fn valid(&self) -> bool {
        self.look.iter().all(|x| *x >= -100 && *x <= 100) && self.pose.valid() && self.keys.len() <= MOST_KEYS
            && self.keys.iter().all(|k| k.prop < PROPS && k.at >= 0 && k.ease.valid() && { let (low, high) = limits(k.prop); k.value >= low * PARTS && k.value <= high * PARTS })
            && self.keys.windows(2).all(|w| (w[0].prop, w[0].at) < (w[1].prop, w[1].at))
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
fn limits(prop: usize) -> (i32, i32) { match prop { 0 | 1 => (-WHOLE, WHOLE * 2), 2 => (MIN_SCALE, MAX_SCALE), 3 => (-TURNS, TURNS), 4 => (0, 100), _ => (-100, 100) } }
fn base(l: &Look, p: &Pose, prop: usize) -> i32 { match prop { 0 => p.x, 1 => p.y, 2 => p.scale, 3 => p.angle, 4 => p.opacity, i => l[i - 5] } }
fn set_base(l: &mut Look, p: &mut Pose, prop: usize, value: i32) {
    match prop { 0 => p.x = value, 1 => p.y = value, 2 => p.scale = value, 3 => p.angle = (value + 180).rem_euclid(360) - 180, 4 => p.opacity = value, i => l[i - 5] = value }
}
