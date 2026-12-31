//! The track as the decoder and the mixer need it: files, and times in the platform's units.

use crate::motion::{Values, View, COLORS};
use crate::platform::{self, Frame, Fx, Quad};
use crate::project::{BlendMode, ClipPro, Media, Project};
use crate::timeline::{from_100ns, to_100ns, to_samples, Clip, Kind, Pose, Title, LAYERS, SOUNDS, WHOLE};
use std::sync::Arc;

/// `start..end` on the timeline shows the file from `from` on, in 100 ns. The `s_` ones are the same in samples.
#[derive(Clone)]
pub struct Segment {
    /// The id of its clip, or 0.
    pub clip: u32,
    pub path: String,
    /// A light copy, for the pictures of the preview.
    pub light: Option<String>,
    pub missing: bool,
    pub sound: bool,
    pub start: i64, pub end: i64, pub from: i64,
    /// The real clip's start and end on the timeline, without dissolve extensions.
    pub clip_start: i64, pub clip_end: i64,
    pub s_start: i64, pub s_end: i64, pub s_from: i64,
    pub gain: f32,
    /// In percent. The file goes by that much faster than the timeline.
    pub speed: i64,
    /// How many of the first samples get louder, and how many of the last fade out.
    pub rise: i64,
    pub fade: i64,
    /// Whether they do so along a quarter of a circle, which keeps two sounds that dissolve as loud as one.
    pub round: bool,
    pub round_end: bool,
    pub view: View,
    /// Of a picture, how many pixels its longer side may have; 0 for a video.
    pub still: u32,
}
/// As large as a picture can be. The preview does with less.
pub const FULL: u32 = 4096;
impl Segment {
    /// Whether `next` goes on in the file where this one stops, as after a split.
    pub fn continues(&self, next: &Segment) -> bool {
        let gap = next.from - self.in_file(self.end - self.start);
        self.path == next.path && self.speed == next.speed && gap.abs() <= 1 + self.speed / 100 // of rounding
    }
    /// The file's time at `offset` into this, and back.
    pub fn in_file(&self, offset: i64) -> i64 { self.from + offset * self.speed / 100 }
    pub fn on_timeline(&self, time: i64) -> i64 { self.start + ((time - self.from) * 100).div_euclid(self.speed) }
}

/// Two clips that dissolve into each other are on at the same time, so there are two runs of clips. The next clip is in
/// the other run after a dissolve, and else in the same one. Without any the second is empty. A segment with no path is
/// a gap, while the other run has the picture. Each lane of layers has a run of its own after those two, with gaps too, or
/// an empty one.
#[derive(Clone)]
pub struct Plan { pub runs: [Arc<Vec<Segment>>; RUNS], pub crosses: Arc<Vec<Cross>>, pub fx_cap: u32 }
/// The clips' two, and the layers'.
pub const RUNS: usize = 2 + LAYERS as usize;
#[derive(Clone, Copy)]
pub struct Cross { pub start: i64, pub end: i64, pub kind: Kind }
impl Plan {
    pub fn new() -> Plan { Plan { runs: std::array::from_fn(|_| Arc::new(Vec::new())), crosses: Arc::new(Vec::new()), fx_cap: 0 } }
    /// Caps intermediate FX render targets to `cap` pixels on the longest side (`0` = full output resolution).
    pub fn set_fx_cap(&mut self, cap: u32) { self.fx_cap = cap; }
    /// The segment that a run shows at a time.
    pub fn on(&self, run: usize, t: i64) -> Option<&Segment> {
        let all = &self.runs[run];
        let s = all.get(all.partition_point(|s| s.end <= t))?;
        if s.start <= t && !s.path.is_empty() { Some(s) } else { None }
    }
    /// A run's picture where its clip has it at a time, in its colors.
    pub fn place(&self, run: usize, t: i64, pic: &Pic, x: f32, y: f32, w: f32, h: f32) -> Option<Quad> {
        let s = match self.on(run, t) { Some(s) => s, None => return pic.fit(x, y, w, h) };
        let clip_len = from_100ns(s.clip_end - s.clip_start);
        let eval = |at: i64| s.view.shown(from_100ns(s.in_file(at - s.start)), from_100ns(at - s.clip_start), clip_len);
        let v = eval(t);
        let mut q = pic.put(&s.view.pose, &v, x, y, w, h)?;
        if s.view.blur > 0 && s.view.animates() {
            // Shutter half-window in 100 ns: up to 1/60 s each side (1/30 s total) at 100%.
            let half = (10_000_000 / 60) * s.view.blur as i64 / 100;
            if half > 0 {
                let (t0, t1) = ((t - half).max(s.clip_start), (t + half).min(s.clip_end));
                if t1 > t0 {
                    let (v0, v1) = (eval(t0), eval(t1));
                    let size = if pic.turns % 2 == 1 { (pic.frame.h as f32, pic.frame.w as f32) } else { (pic.frame.w as f32, pic.frame.h as f32) };
                    let (x0, y0, w0, h0) = placed(&s.view.pose, &v0, size, x, y, w, h);
                    let (x1, y1, w1, h1) = placed(&s.view.pose, &v1, size, x, y, w, h);
                    let (cx0, cy0, cx1, cy1) = (x0 + w0 * 0.5, y0 + h0 * 0.5, x1 + w1 * 0.5, y1 + h1 * 0.5);
                    let (mw, mh) = ((w0 + w1) * 0.5, (h0 + h1) * 0.5);
                    let (a0, a1) = (v0[3].to_radians(), v1[3].to_radians());
                    q.x = (cx0 + cx1) * 0.5 - mw * 0.5;
                    q.y = (cy0 + cy1) * 0.5 - mh * 0.5;
                    q.w = mw;
                    q.h = mh;
                    q.angle = (a0 + a1) * 0.5;
                    q.blur = [cx1 - cx0, cy1 - cy0, w1 - w0, h1 - h0, a1 - a0];
                }
            }
        }
        // One that moves is seldom on whole pixels, where its edges would jump from one to the next.
        Some(Quad { look: look(&v), kind: if !s.view.keys.is_empty() || s.view.has_anim() { q.kind | SOFT } else { q.kind }, ..q })
    }
    /// Like `place`, but applies the clip's stacked GPU effects into a temporary texture when any are set.
    /// Renders at full output resolution (`fx_cap = 0`) for backwards compatibility and export.
    pub fn placed_fx(&self, run: usize, t: i64, pic: &Pic, x: f32, y: f32, w: f32, h: f32, temps: &mut Vec<u64>) -> Option<Quad> {
        self.placed_fx_capped(run, t, pic, x, y, w, h, 0, temps)
    }
    /// Like `placed_fx`, but caps the intermediate FX render target's longest side to `fx_cap` pixels
    /// (preserving aspect ratio) when `fx_cap > 0`. Pass `0` to render at full output resolution (export).
    /// The returned `Quad` always spans the requested `(x, y, w, h)`.
    pub fn placed_fx_capped(&self, run: usize, t: i64, pic: &Pic, x: f32, y: f32, w: f32, h: f32, fx_cap: u32, temps: &mut Vec<u64>) -> Option<Quad> {
        let s = match self.on(run, t) { Some(s) => s, None => return pic.fit(x, y, w, h) };
        if s.view.effects.is_empty() { return self.place(run, t, pic, x, y, w, h); }
        let (rt_w, rt_h) = fx_preview_dims(w, h, fx_cap);
        let q = self.place(run, t, pic, 0.0, 0.0, rt_w as f32, rt_h as f32)?;
        let time = (t as f64 / 10_000_000.0) as f32;
        let fx: Vec<Fx> = s.view.effects.iter().map(|e| Fx { kind: e.kind.code(), strength: e.strength as f32 / 100.0, time }).collect();
        let tex = platform::fx_apply(&[q], rt_w, rt_h, &fx)?;
        temps.push(tex);
        Some(Quad { x, y, w, h, u: 0.0, v: 0.0, uw: 1.0, vh: 1.0, color: 0xFFFF_FFFF, radius: 0.0, kind: 5, turns: 0, tex, look: [0; 4], angle: 0.0, blur: [0.0; 5] })
    }
    /// The clips' runs with a picture at a time, the one that goes under the other first.
    pub fn order(&self, t: i64) -> (Option<usize>, Option<usize>) {
        match (self.on(0, t), self.on(1, t)) {
            (Some(a), Some(b)) => if a.start <= b.start { (Some(0), Some(1)) } else { (Some(1), Some(0)) },
            (Some(_), None) => (Some(0), None),
            (None, Some(_)) => (Some(1), None),
            _ => (None, None),
        }
    }
    /// Adds what is seen at a time in a frame, from the picture that each run has then. Returns false if the file of a clip is missing; a layer
    /// without one isn't seen. Uses `self.fx_cap` (`0` = full output resolution).
    pub fn draw(&self, out: &mut Vec<Quad>, temps: &mut Vec<u64>, t: i64, pics: &[Option<Pic>; RUNS], x: f32, y: f32, w: f32, h: f32) -> bool {
        self.draw_capped(out, temps, t, pics, x, y, w, h, self.fx_cap)
    }
    /// Like `draw`, but caps intermediate FX render targets to `fx_cap` pixels on the longest side (`0` = full resolution).
    pub fn draw_capped(&self, out: &mut Vec<Quad>, temps: &mut Vec<u64>, t: i64, pics: &[Option<Pic>; RUNS], x: f32, y: f32, w: f32, h: f32, fx_cap: u32) -> bool {
        let (under, over) = self.order(t);
        let mut whole = true;
        let cross = self.crosses.iter().find(|c| c.start <= t && t < c.end);
        let part = match cross { Some(c) => (t - c.start) as f32 / (c.end - c.start) as f32, None => 1.0 };
        let kind = cross.map(|c| c.kind);
        let plain = kind.is_none() || matches!(kind, Some(Kind::Dissolve | Kind::Black | Kind::Flash));
        if plain {
            if let Some(r) = under { if let Some(p) = pics[r] { match self.placed_fx_capped(r, t, &p, x, y, w, h, fx_cap, temps) { Some(q) => out.push(q), None => whole = false } } }
            if let Some(r) = over {
                let q = match pics[r] { Some(p) => match self.placed_fx_capped(r, t, &p, x, y, w, h, fx_cap, temps) { Some(q) => Some(q), None => { whole = false; None } }, None => None };
                if let Some(q) = q {
                    // The black around it dissolves as well: first the frame gets darker, then the picture's light is added.
                    out.push(Quad { x, y, w, h, u: 0.0, v: 0.0, uw: 1.0, vh: 1.0, color: alpha(part), radius: 0.0, kind: 0, turns: 0, tex: 0, look: [0; 4], angle: 0.0, blur: [0.0; 5] });
                    out.push(Quad { color: 0xFF_FFFF | alpha(part * (q.color >> 24) as f32 / 255.0), kind: q.kind | ADDS, ..q });
                }
            }
            if let Some(c) = cross {
                if c.kind == Kind::Black || c.kind == Kind::Flash {
                    let level = 1.0 - (part * 2.0 - 1.0).abs();
                    let rgb = if c.kind == Kind::Flash { 0xFF_FFFF } else { 0 };
                    out.push(Quad { x, y, w, h, u: 0.0, v: 0.0, uw: 1.0, vh: 1.0, color: rgb | alpha(level), radius: 0.0, kind: 0, turns: 0, tex: 0, look: [0; 4], angle: 0.0, blur: [0.0; 5] });
                }
            }
        } else if let Some(c) = cross {
            let e = if part < 0.5 { 4.0 * part * part * part } else { 1.0 - (-2.0 * part + 2.0).powi(3) / 2.0 };
            let de = if part < 0.5 { 12.0 * part * part } else { 12.0 * (1.0 - part) * (1.0 - part) };
            let dur = ((c.end - c.start) as f32 / 10_000_000.0).max(0.01);
            let dp = (1.0 / 60.0) / dur;
            let peak = 1.0 - (2.0 * part - 1.0).abs();
            let mut get = |r: Option<usize>| -> Option<Quad> {
                let r = r?;
                let p = pics[r]?;
                match self.placed_fx_capped(r, t, &p, x, y, w, h, fx_cap, temps) { Some(q) => Some(q), None => { whole = false; None } }
            };
            let (qa, qb) = (get(under), get(over));
            let scale_frame = |mut q: Quad, s: f32| -> Quad {
                let (cx, cy) = (x + w * 0.5, y + h * 0.5);
                q.x = cx + (q.x - cx) * s; q.y = cy + (q.y - cy) * s; q.w *= s; q.h *= s; q.kind |= SOFT; q
            };
            let mut wrap_fx = |q: Quad, fx: Fx| -> Quad {
                let (rw, rh) = fx_preview_dims(w, h, fx_cap);
                let (sx, sy) = (rw as f32 / w.max(1.0), rh as f32 / h.max(1.0));
                let local = Quad { x: (q.x - x) * sx, y: (q.y - y) * sy, w: q.w * sx, h: q.h * sy, ..q };
                match platform::fx_apply(&[local], rw, rh, &[fx]) {
                    Some(tex) => { temps.push(tex); Quad { x, y, w, h, u: 0.0, v: 0.0, uw: 1.0, vh: 1.0, color: 0xFFFF_FFFF, radius: 0.0, kind: 5, turns: 0, tex, look: [0; 4], angle: 0.0, blur: [0.0; 5] } }
                    None => q,
                }
            };
            match c.kind {
                Kind::SlideLeft | Kind::SlideRight | Kind::SlideUp | Kind::SlideDown => {
                    let (sx, sy) = match c.kind { Kind::SlideLeft => (-1.0, 0.0), Kind::SlideRight => (1.0, 0.0), Kind::SlideUp => (0.0, -1.0), _ => (0.0, 1.0) };
                    let (bx, by) = (sx * de * dp * w, sy * de * dp * h);
                    if let Some(mut q) = qa {
                        q.x += sx * e * w; q.y += sy * e * h; q.blur[0] += bx; q.blur[1] += by; q.kind |= SOFT;
                        out.push(q);
                    }
                    if let Some(mut q) = qb {
                        q.x += sx * (e - 1.0) * w; q.y += sy * (e - 1.0) * h; q.blur[0] += bx; q.blur[1] += by; q.kind |= SOFT;
                        out.push(q);
                    }
                }
                Kind::Spin => {
                    let turn = std::f32::consts::FRAC_PI_2;
                    let ba = turn * de * dp;
                    if let Some(mut q) = qa { q.angle += turn * e; q.blur[4] += ba; q.kind |= SOFT; out.push(q); }
                    if let Some(mut q) = qb {
                        q.angle -= turn * (1.0 - e); q.blur[4] += ba; q.kind |= SOFT;
                        out.push(Quad { x, y, w, h, u: 0.0, v: 0.0, uw: 1.0, vh: 1.0, color: alpha(e), radius: 0.0, kind: 0, turns: 0, tex: 0, look: [0; 4], angle: 0.0, blur: [0.0; 5] });
                        out.push(Quad { color: 0xFF_FFFF | alpha(e * (q.color >> 24) as f32 / 255.0), kind: q.kind | ADDS, ..q });
                    }
                }
                Kind::ZoomIn | Kind::ZoomOut => {
                    let (sa, sb) = if c.kind == Kind::ZoomIn { (1.0 + 0.55 * e, 0.65 + 0.35 * e) } else { (1.0 - 0.35 * e, 1.55 - 0.55 * e) };
                    let fx = Fx { kind: 6, strength: peak * 0.75, time: 0.0 };
                    if let Some(q) = qa { let q = scale_frame(q, sa); out.push(if peak > 0.02 { wrap_fx(q, fx) } else { q }); }
                    if let Some(q) = qb {
                        let q = scale_frame(q, sb);
                        let q = if peak > 0.02 { wrap_fx(q, fx) } else { q };
                        out.push(Quad { x, y, w, h, u: 0.0, v: 0.0, uw: 1.0, vh: 1.0, color: alpha(e), radius: 0.0, kind: 0, turns: 0, tex: 0, look: [0; 4], angle: 0.0, blur: [0.0; 5] });
                        out.push(Quad { color: 0xFF_FFFF | alpha(e * (q.color >> 24) as f32 / 255.0), kind: q.kind | ADDS, ..q });
                    }
                }
                Kind::Blur | Kind::Glitch => {
                    let (mix, fx) = if c.kind == Kind::Blur { (e, Fx { kind: 5, strength: peak * 0.85, time: 0.0 }) }
                        else { (((part - 0.35) / 0.30).max(0.0).min(1.0), Fx { kind: 9, strength: peak * 0.90, time: (t as f64 / 10_000_000.0) as f32 }) };
                    if let Some(q) = qa { out.push(if peak > 0.02 { wrap_fx(q, fx) } else { q }); }
                    if let Some(q) = qb {
                        let q = if peak > 0.02 { wrap_fx(q, fx) } else { q };
                        out.push(Quad { x, y, w, h, u: 0.0, v: 0.0, uw: 1.0, vh: 1.0, color: alpha(mix), radius: 0.0, kind: 0, turns: 0, tex: 0, look: [0; 4], angle: 0.0, blur: [0.0; 5] });
                        out.push(Quad { color: 0xFF_FFFF | alpha(mix * (q.color >> 24) as f32 / 255.0), kind: q.kind | ADDS, ..q });
                    }
                }
                _ => {}
            }
        }
        self.over_capped(out, temps, t, pics, x, y, w, h, fx_cap);
        whole
    }
    /// The layers alone. Uses `self.fx_cap` (`0` = full output resolution).
    pub fn over(&self, out: &mut Vec<Quad>, temps: &mut Vec<u64>, t: i64, pics: &[Option<Pic>; RUNS], x: f32, y: f32, w: f32, h: f32) {
        self.over_capped(out, temps, t, pics, x, y, w, h, self.fx_cap);
    }
    /// Like `over`, but caps intermediate FX render targets to `fx_cap` pixels on the longest side (`0` = full resolution).
    pub fn over_capped(&self, out: &mut Vec<Quad>, temps: &mut Vec<u64>, t: i64, pics: &[Option<Pic>; RUNS], x: f32, y: f32, w: f32, h: f32, fx_cap: u32) {
        for r in 2..RUNS {
            // While one drags the playhead, the picture may still be that of another layer, for which this place isn't meant.
            if let (Some(s), Some(p)) = (self.on(r, t), pics[r]) { if p.at + 1000 >= s.start && p.at < s.end { if let Some(q) = self.placed_fx_capped(r, t, &p, x, y, w, h, fx_cap, temps) { out.push(q); } } }
        }
    }
}
/// The colors as a quad has them.
pub fn look(v: &Values) -> [i8; 4] { COLORS.map(|i| (v[i] * 127.0 / 100.0) as i8) }
/// Of a quad's kind: its light is added to what is there.
const ADDS: u32 = 8;
/// The same: its edges are as sharp as they can be between pixels.
const SOFT: u32 = 16;
fn alpha(part: f32) -> u32 { ((part * 255.0 + 0.5) as u32) << 24 }

pub fn plan(p: &Project) -> Plan {
    let mut runs: [Vec<Segment>; 2] = [Vec::new(), Vec::new()];
    let mut crosses = Vec::new();
    let (mut t, mut run) = (0, 0);
    let n = p.track.clips.len();
    for i in 0..n {
        let c = &p.track.clips[i];
        let end = t + c.len;
        let (before, after) = (p.track.joined(i), p.track.joined(i + 1));
        // How far it reaches into the clips beside it, and how long its sound takes to come and to go.
        let reach = |j: Option<(Kind, i64)>| match j { Some((k, half)) if k.overlaps() => (half, half * 2), Some((_, half)) => (0, half), None => (0, 0) };
        let ((early, rise), (late, fade)) = (reach(before), reach(after));
        if early > 0 { run = 1 - run; }
        if let Some((kind, half)) = before { if half > 0 { crosses.push(Cross { start: to_100ns(t - half), end: to_100ns(t + half), kind }); } }
        if let Some(m) = p.find(c.media) {
            let (from, to) = (t - early, end + late);
            let was = match runs[run].last() { Some(s) => s.end, None => 0 };
            if to_100ns(from) > was { let s = match runs[run].last() { Some(s) => s.s_end, None => 0 }; runs[run].push(gap(was, to_100ns(from), s, to_samples(from))); }
            // Before the file's beginning, and after its end, a picture stands still.
            runs[run].push(Segment { rise: to_samples(rise), fade: to_samples(fade), round: early > 0, round_end: late > 0, ..segment(c, m, t, from, to) });
        }
        t = end;
    }
    let [mut a, mut b] = runs;
    if !b.is_empty() {
        for r in [&mut a, &mut b] {
            let (was, s) = match r.last() { Some(l) => (l.end, l.s_end), None => (0, 0) };
            if was < to_100ns(t) { r.push(gap(was, to_100ns(t), s, to_samples(t))); }
        }
    }
    let mut all = Plan { crosses: Arc::new(crosses), ..Plan::new() };
    all.runs[0] = Arc::new(a);
    all.runs[1] = Arc::new(b);
    for lane in 0..LAYERS {
        let mut run: Vec<Segment> = Vec::new();
        let mut was = 0;
        for l in p.track.layers.iter() {
            if l.lane != lane || l.start >= t { continue; } // after the last clip nothing is seen
            let m = match p.find(l.clip.media) { Some(m) => m, None => continue };
            if l.start > was { run.push(gap(to_100ns(was), to_100ns(l.start), to_samples(was), to_samples(l.start))); }
            was = l.end().min(t);
            run.push(segment(&l.clip, m, l.start, l.start, was));
        }
        if was > 0 && was < t { run.push(gap(to_100ns(was), to_100ns(t), to_samples(was), to_samples(t))); }
        all.runs[2 + lane as usize] = Arc::new(run);
    }
    all
}
/// A clip that begins at `t` and is on from `from`, which may be earlier, to `to`.
fn segment(c: &Clip, m: &Media, t: i64, from: i64, to: i64) -> Segment {
    let speed = c.speed as i64;
    Segment {
        clip: c.id, path: m.path.clone(), missing: m.missing, sound: m.audio && !c.muted && !m.missing,
        clip_start: to_100ns(t), clip_end: to_100ns(t + c.len),
        from: to_100ns(c.from) - (to_100ns(t) - to_100ns(from)) * speed / 100, s_from: to_samples(c.from) - (to_samples(t) - to_samples(from)) * speed / 100,
        gain: c.volume as f32 / 100.0, speed, view: c.view.clone(), still: if m.still { FULL } else { 0 },
        ..gap(to_100ns(from), to_100ns(to), to_samples(from), to_samples(to))
    }
}
fn gap(start: i64, end: i64, s_start: i64, s_end: i64) -> Segment {
    Segment { clip: 0, path: String::new(), light: None, missing: true, sound: false, start, end, clip_start: start, clip_end: end, from: 0, s_start, s_end, s_from: 0, gain: 0.0, speed: 100,
        rise: 0, fade: 0, round: false, round_end: false, view: View::PLAIN, still: 0 }
}
/// Up to `SOUNDS` simultaneous audio/music lanes.
pub type Music = [Vec<Segment>; SOUNDS];
pub fn empty_music() -> Music { std::array::from_fn(|_| Vec::new()) }

/// Each audio lane as a run without gaps, silence between sounds, up to the end of the clips.
pub fn music(p: &Project) -> Music {
    let total = p.track.duration();
    let quiet = |from: i64, to: i64| Segment { missing: false, ..gap(to_100ns(from), to_100ns(to), to_samples(from), to_samples(to)) };
    std::array::from_fn(|lane| {
        let mut all = Vec::new();
        let mut t = 0;
        for c in p.track.music.iter().filter(|c| c.lane as usize == lane) {
            if c.start >= total { break; }
            if c.start > t { all.push(quiet(t, c.start)); }
            t = if c.end() < total { c.end() } else { total };
            if let Some(m) = p.find(c.media) {
                let dur = t - c.start;
                all.push(Segment {
                    path: m.path.clone(), sound: m.audio && !c.muted && !m.missing, from: to_100ns(c.from), s_from: to_samples(c.from),
                    gain: c.volume as f32 / 100.0,
                    rise: to_samples(c.rise.min(dur)),
                    fade: to_samples(c.fade.min(dur)), ..quiet(c.start, t)
                });
            }
        }
        all
    })
}
/// A title, and when it is on.
pub struct Caption { pub start: i64, pub end: i64, pub title: Title }
pub fn captions(p: &Project) -> Vec<Caption> {
    p.track.titles.iter().map(|t| Caption { start: to_100ns(t.start), end: to_100ns(t.end()), title: t.clone() }).collect()
}
pub fn duration(s: &Vec<Segment>) -> i64 { match s.last() { Some(l) => l.end, None => 0 } }

/// A frame and when it is on. `frame.tex` is 0 for a clip whose file can't be read.
#[derive(Clone, Copy)]
pub struct Pic {
    pub frame: Frame,
    /// Earlier than `at` if frames before this one were left out, as nobody would have seen them. A picture that stands
    /// still has been on since then.
    pub since: i64,
    pub at: i64, pub until: i64, pub turns: u32,
    pub still: bool,
}
/// Where a picture of `size` lies in a frame, before it is turned around its middle: x, y, width and height. What moves is
/// as `v` has it.
pub fn placed(p: &Pose, v: &Values, size: (f32, f32), x: f32, y: f32, w: f32, h: f32) -> (f32, f32, f32, f32) {
    let part = |a: i32, b: i32| (WHOLE - a - b) as f32 / WHOLE as f32;
    let (vw, vh) = (size.0 * part(p.crop[0], p.crop[2]), size.1 * part(p.crop[1], p.crop[3]));
    let k = if w / vw < h / vh { w / vw } else { h / vh } * (v[2] / 100.0);
    let (dw, dh) = (vw * k, vh * k);
    let off = |at: f32, size: f32| (at - (WHOLE / 2) as f32) / WHOLE as f32 * size;
    (x + (w - dw) / 2.0 + off(v[0], w), y + (h - dh) / 2.0 + off(v[1], h), dw, dh)
}
impl Pic {
    /// The picture, as large as it can be in the middle of a rectangle.
    pub fn fit(&self, x: f32, y: f32, w: f32, h: f32) -> Option<Quad> { self.put(&Pose::PLAIN, &View::PLAIN.values(0), x, y, w, h) }
    /// The picture as a clip has it in a frame.
    pub fn put(&self, p: &Pose, seen: &Values, x: f32, y: f32, w: f32, h: f32) -> Option<Quad> {
        let f = self.frame;
        if f.tex == 0 || f.w == 0 || f.h == 0 { return None; }
        let size = if self.turns % 2 == 1 { (f.h as f32, f.w as f32) } else { (f.w as f32, f.h as f32) };
        let (x, y, w, h) = placed(p, seen, size, x, y, w, h);
        // The texture may be turned in its place: what is cut off, and what is mirrored, are other sides of it.
        let c = p.crop.map(|c| c as f32 / WHOLE as f32);
        let [left, top, right, bottom] = match self.turns { 1 => [c[1], c[2], c[3], c[0]], 2 => [c[2], c[3], c[0], c[1]], 3 => [c[3], c[0], c[1], c[2]], _ => c };
        let [across, down] = if self.turns % 2 == 1 { [p.flip[1], p.flip[0]] } else { p.flip };
        // A picture's texture has all of it, whatever size it has.
        let (tw, th) = if self.still { (1.0, 1.0) } else { (f.w as f32 / f.tex_w as f32, f.h as f32 / f.tex_h as f32) };
        let (u, uw) = (left * tw, (1.0 - left - right) * tw);
        let (v, vh) = (top * th, (1.0 - top - bottom) * th);
        Some(Quad {
            x, y, w, h, u: if across { u + uw } else { u }, v: if down { v + vh } else { v }, uw: if across { -uw } else { uw }, vh: if down { -vh } else { vh },
            color: 0xFF_FFFF | alpha(seen[4] / 100.0), radius: 0.0, kind: if self.still { 5 } else if f.h >= 720 || f.w >= 1280 { 2 } else { 3 },
            turns: self.turns, tex: f.tex, look: [0; 4], angle: seen[3].to_radians(), blur: [0.0; 5],
        })
    }
}

/// Default interactive preview cap for intermediate FX render targets (longest side, px).
pub const FX_CAP_PREVIEW: u32 = 1280;
/// High-detail preview cap for discrete GPUs or paused frames (longest side, px).
pub const FX_CAP_PREVIEW_HI: u32 = 1920;

/// Computes intermediate FX render target dimensions for a requested `(w, h)`.
/// When `fx_cap == 0` (export), returns the full rounded output size (minimum `1×1`).
/// When `fx_cap > 0`, scales down proportionally if `max(w, h) > fx_cap` so the longest side
/// equals `fx_cap` while preserving aspect ratio (minimum `1×1`).
pub fn fx_preview_dims(w: f32, h: f32, fx_cap: u32) -> (u32, u32) {
    let rw = w.round().max(1.0) as u32;
    let rh = h.round().max(1.0) as u32;
    let max_side = rw.max(rh);
    if fx_cap == 0 || max_side <= fx_cap {
        return (rw, rh);
    }
    let scale = fx_cap as f64 / max_side as f64;
    let cw = ((rw as f64 * scale).round() as u32).max(1);
    let ch = ((rh as f64 * scale).round() as u32).max(1);
    (cw, ch)
}

/// Returns `true` when `pro` enables any GPU compositing or color-grading feature
/// (non-normal blend mode, mask, chroma key, 3D LUT, or non-default grade).
/// Plain clips and speed-ramp-only clips stay on the fast path.
pub fn needs_comp_path(pro: &ClipPro) -> bool {
    pro.blend != BlendMode::Normal
        || pro.mask.is_some()
        || pro.chroma.is_some()
        || pro.lut.is_some()
        || pro.grade.as_ref().is_some_and(|g| !g.is_default())
}

/// Converts a `ClipPro` configuration into the ABI `platform::CompParams` struct.
/// Mask coordinates are normalized from `0..=WHOLE` to `0..1`, angles to radians,
/// feather/chroma/LUT strengths from `0..=100` to `0..1`, and grade wheels/HSL
/// from `-100..=100` to `-1..1`.
pub fn comp_params_from_pro(pro: &ClipPro, opacity: f32, lut_tex: u64, curve_tex: u64) -> platform::CompParams {
    let mut wheels = [0.0f32; 12];
    let mut hsl = [0.0f32; 24];
    if let Some(g) = &pro.grade {
        for (i, w) in g.wheels.iter().enumerate() {
            for (j, &v) in w.iter().enumerate() {
                wheels[i * 4 + j] = (v as f32 / 100.0).clamp(-1.0, 1.0);
            }
        }
        for (i, b) in g.hsl.iter().enumerate() {
            for (j, &v) in b.iter().enumerate() {
                hsl[i * 3 + j] = (v as f32 / 100.0).clamp(-1.0, 1.0);
            }
        }
    }
    let (mask_kind, mask_invert, mask_x, mask_y, mask_w, mask_h, mask_angle, mask_feather) = match pro.mask {
        Some(m) => (
            m.kind.code(),
            if m.invert { 1 } else { 0 },
            m.x as f32 / WHOLE as f32,
            m.y as f32 / WHOLE as f32,
            m.w as f32 / WHOLE as f32,
            m.h as f32 / WHOLE as f32,
            (m.angle as f32).to_radians(),
            (m.feather as f32 / 100.0).clamp(0.0, 1.0),
        ),
        None => (0, 0, 0.5, 0.5, 0.0, 0.0, 0.0, 0.0),
    };
    let (chroma_on, chroma_color, chroma_sim, chroma_smooth, chroma_spill) = match pro.chroma {
        Some(c) => (
            1,
            c.color & 0xFF_FFFF,
            (c.similarity as f32 / 100.0).clamp(0.0, 1.0),
            (c.smoothness as f32 / 100.0).clamp(0.0, 1.0),
            (c.spill as f32 / 100.0).clamp(0.0, 1.0),
        ),
        None => (0, 0, 0.0, 0.0, 0.0),
    };
    let (lut_tex, lut_strength) = match &pro.lut {
        Some(l) => (lut_tex, (l.strength as f32 / 100.0).clamp(0.0, 1.0)),
        None => (0, 0.0),
    };
    platform::CompParams {
        blend: pro.blend.code(),
        opacity: opacity.clamp(0.0, 1.0),
        mask_kind,
        mask_invert,
        mask_x,
        mask_y,
        mask_w,
        mask_h,
        mask_angle,
        mask_feather,
        chroma_on,
        chroma_color,
        chroma_sim,
        chroma_smooth,
        chroma_spill,
        lut_tex,
        lut_strength,
        curve_tex,
        wheels,
        hsl,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lut::Grade;
    use crate::project::{ChromaKey, LutRef, Mask, MaskKind};
    use crate::ramp::SpeedRamp;

    #[test]
    fn fx_preview_dims_export_uncapped() {
        assert_eq!(fx_preview_dims(3840.0, 2160.0, 0), (3840, 2160));
        assert_eq!(fx_preview_dims(2160.0, 3840.0, 0), (2160, 3840));
    }

    #[test]
    fn fx_preview_dims_caps_preserving_aspect() {
        assert_eq!(fx_preview_dims(3840.0, 2160.0, FX_CAP_PREVIEW), (1280, 720));
        assert_eq!(fx_preview_dims(3840.0, 2160.0, FX_CAP_PREVIEW_HI), (1920, 1080));
        assert_eq!(fx_preview_dims(2160.0, 3840.0, FX_CAP_PREVIEW), (720, 1280));
        assert_eq!(fx_preview_dims(2560.0, 2560.0, FX_CAP_PREVIEW), (1280, 1280));
    }

    #[test]
    fn fx_preview_dims_no_upscale_and_min_one() {
        assert_eq!(fx_preview_dims(1280.0, 720.0, FX_CAP_PREVIEW), (1280, 720));
        assert_eq!(fx_preview_dims(800.0, 450.0, FX_CAP_PREVIEW), (800, 450));
        assert_eq!(fx_preview_dims(0.0, 0.0, FX_CAP_PREVIEW), (1, 1));
        assert_eq!(fx_preview_dims(10000.0, 1.0, FX_CAP_PREVIEW), (1280, 1));
    }

    #[test]
    fn plan_fx_cap_defaults_to_export_full_res() {
        let mut p = Plan::new();
        assert_eq!(p.fx_cap, 0);
        p.set_fx_cap(FX_CAP_PREVIEW);
        assert_eq!(p.fx_cap, FX_CAP_PREVIEW);
    }

    #[test]
    fn needs_comp_path_checks_each_pro_feature() {
        assert!(!needs_comp_path(&ClipPro::default()));

        // Default grade and speed_ramp alone stay on the fast path.
        assert!(!needs_comp_path(&ClipPro { grade: Some(Grade::default()), ..ClipPro::default() }));
        assert!(!needs_comp_path(&ClipPro {
            speed_ramp: Some(SpeedRamp {
                points: vec![crate::ramp::RampPoint { u: 0, speed: 100 }, crate::ramp::RampPoint { u: 10_000, speed: 200 }],
                smooth: true,
            }),
            ..ClipPro::default()
        }));

        assert!(needs_comp_path(&ClipPro { blend: BlendMode::Multiply, ..ClipPro::default() }));
        assert!(needs_comp_path(&ClipPro { mask: Some(Mask::default()), ..ClipPro::default() }));
        assert!(needs_comp_path(&ClipPro { chroma: Some(ChromaKey::default()), ..ClipPro::default() }));
        assert!(needs_comp_path(&ClipPro {
            lut: Some(LutRef { path: "film.cube".into(), relative: None, strength: 80 }),
            ..ClipPro::default()
        }));
        let mut g = Grade::default();
        g.wheels[0][0] = 25;
        assert!(needs_comp_path(&ClipPro { grade: Some(g), ..ClipPro::default() }));
    }

    #[test]
    fn comp_params_from_pro_maps_all_fields() {
        let mut grade = Grade::default();
        grade.wheels[0] = [-100, 50, 0, 25];
        grade.wheels[2] = [100, -50, 10, -10];
        grade.hsl[0] = [100, -50, 25];
        grade.hsl[7] = [-100, 0, 50];

        let pro = ClipPro {
            blend: BlendMode::Screen,
            mask: Some(Mask {
                kind: MaskKind::Circle,
                x: 2500,
                y: 7500,
                w: 4000,
                h: 3000,
                angle: 90,
                feather: 20,
                invert: true,
            }),
            chroma: Some(ChromaKey { color: 0x01_00FF00, similarity: 40, smoothness: 15, spill: 60 }),
            lut: Some(LutRef { path: "look.cube".into(), relative: None, strength: 75 }),
            grade: Some(grade),
            speed_ramp: None,
        };

        let p = comp_params_from_pro(&pro, 1.5, 42, 99);
        assert_eq!(p.blend, BlendMode::Screen.code());
        assert!((p.opacity - 1.0).abs() < 1e-6);
        assert_eq!(p.mask_kind, MaskKind::Circle.code());
        assert_eq!(p.mask_invert, 1);
        assert!((p.mask_x - 0.25).abs() < 1e-6);
        assert!((p.mask_y - 0.75).abs() < 1e-6);
        assert!((p.mask_w - 0.40).abs() < 1e-6);
        assert!((p.mask_h - 0.30).abs() < 1e-6);
        assert!((p.mask_angle - std::f32::consts::FRAC_PI_2).abs() < 1e-5);
        assert!((p.mask_feather - 0.20).abs() < 1e-6);
        assert_eq!(p.chroma_on, 1);
        assert_eq!(p.chroma_color, 0x00FF00);
        assert!((p.chroma_sim - 0.40).abs() < 1e-6);
        assert!((p.chroma_smooth - 0.15).abs() < 1e-6);
        assert!((p.chroma_spill - 0.60).abs() < 1e-6);
        assert_eq!(p.lut_tex, 42);
        assert!((p.lut_strength - 0.75).abs() < 1e-6);
        assert_eq!(p.curve_tex, 99);
        assert!((p.wheels[0] - (-1.0)).abs() < 1e-6);
        assert!((p.wheels[1] - 0.5).abs() < 1e-6);
        assert!((p.wheels[3] - 0.25).abs() < 1e-6);
        assert!((p.wheels[8] - 1.0).abs() < 1e-6);
        assert!((p.wheels[9] - (-0.5)).abs() < 1e-6);
        assert!((p.hsl[0] - 1.0).abs() < 1e-6);
        assert!((p.hsl[1] - (-0.5)).abs() < 1e-6);
        assert!((p.hsl[2] - 0.25).abs() < 1e-6);
        assert!((p.hsl[21] - (-1.0)).abs() < 1e-6);
        assert!((p.hsl[23] - 0.5).abs() < 1e-6);

        let plain = comp_params_from_pro(&ClipPro::default(), 0.8, 42, 0);
        assert_eq!(plain.blend, 0);
        assert!((plain.opacity - 0.8).abs() < 1e-6);
        assert_eq!(plain.mask_kind, 0);
        assert_eq!(plain.chroma_on, 0);
        assert_eq!(plain.lut_tex, 0);
        assert_eq!(plain.lut_strength, 0.0);
        assert_eq!(plain.curve_tex, 0);
    }
}

