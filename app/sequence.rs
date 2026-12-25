//! The track as the decoder and the mixer need it: files, and times in the platform's units.

use crate::platform::{Frame, Quad};
use crate::project::Project;
use crate::timeline::{to_100ns, to_samples, Kind, Look, Title};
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
    /// As a quad has it.
    pub look: [i8; 4],
}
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
/// a gap, while the other run has the picture.
#[derive(Clone)]
pub struct Plan { pub runs: [Arc<Vec<Segment>>; 2], pub crosses: Arc<Vec<Cross>> }
#[derive(Clone, Copy)]
pub struct Cross { pub start: i64, pub end: i64, pub kind: Kind }
impl Plan {
    pub fn new() -> Plan { Plan { runs: [Arc::new(Vec::new()), Arc::new(Vec::new())], crosses: Arc::new(Vec::new()) } }
    /// The segment that a run shows at a time.
    fn on(&self, run: usize, t: i64) -> Option<&Segment> {
        let all = &self.runs[run];
        let s = all.get(all.partition_point(|s| s.end <= t))?;
        if s.start <= t && !s.path.is_empty() { Some(s) } else { None }
    }
    pub fn look(&self, run: usize, t: i64) -> [i8; 4] { match self.on(run, t) { Some(s) => s.look, None => [0; 4] } }
    /// The runs with a picture at a time, the one that goes under the other first.
    pub fn order(&self, t: i64) -> (Option<usize>, Option<usize>) {
        match (self.on(0, t), self.on(1, t)) {
            (Some(a), Some(b)) => if a.start <= b.start { (Some(0), Some(1)) } else { (Some(1), Some(0)) },
            (Some(_), None) => (Some(0), None),
            (None, Some(_)) => (Some(1), None),
            _ => (None, None),
        }
    }
    /// Adds what is seen at a time in a frame, from the picture that each run has then. Returns false if a file is missing.
    pub fn draw(&self, out: &mut Vec<Quad>, t: i64, pics: &[Option<Pic>; 2], x: f32, y: f32, w: f32, h: f32) -> bool {
        let (under, over) = self.order(t);
        let mut whole = true;
        let cross = self.crosses.iter().find(|c| c.start <= t && t < c.end);
        let part = match cross { Some(c) => (t - c.start) as f32 / (c.end - c.start) as f32, None => 1.0 };
        if let Some(r) = under { if let Some(p) = pics[r] { match p.fit(x, y, w, h) { Some(q) => out.push(Quad { look: self.look(r, t), ..q }), None => whole = false } } }
        if let Some(r) = over {
            let q = match pics[r] { Some(p) => match p.fit(x, y, w, h) { Some(q) => Some(q), None => { whole = false; None } }, None => None };
            if let Some(q) = q {
                // Its black edges dissolve as well.
                let mut edge = |x: f32, y: f32, w: f32, h: f32| if w > 0.0 && h > 0.0 {
                    out.push(Quad { x, y, w, h, u: 0.0, v: 0.0, uw: 1.0, vh: 1.0, color: alpha(part), radius: 0.0, kind: 0, turns: 0, tex: 0, look: [0; 4], none: 0 });
                };
                edge(x, y, q.x - x, h);
                edge(q.x + q.w, y, x + w - q.x - q.w, h);
                edge(q.x, y, q.w, q.y - y);
                edge(q.x, q.y + q.h, q.w, y + h - q.y - q.h);
                out.push(Quad { color: 0xFF_FFFF | alpha(part), look: self.look(r, t), ..q });
            }
        }
        if let Some(c) = cross { if c.kind == Kind::Black {
            let dark = 1.0 - (part * 2.0 - 1.0).abs();
            out.push(Quad { x, y, w, h, u: 0.0, v: 0.0, uw: 1.0, vh: 1.0, color: alpha(dark), radius: 0.0, kind: 0, turns: 0, tex: 0, look: [0; 4], none: 0 });
        } }
        whole
    }
}
pub fn look(l: &Look) -> [i8; 4] { let mut q = [0i8; 4]; for i in 0..4 { q[i] = (l[i] * 127 / 100) as i8; } q }
fn alpha(part: f32) -> u32 { ((part * 255.0 + 0.5) as u32) << 24 }

pub fn plan(p: &Project) -> Plan {
    let mut runs: [Vec<Segment>; 2] = [Vec::new(), Vec::new()];
    let mut crosses = Vec::new();
    let (mut t, mut run) = (0, 0);
    let n = p.track.clips.len();
    for i in 0..n {
        let c = p.track.clips[i];
        let end = t + c.len;
        let (before, after) = (p.track.joined(i), p.track.joined(i + 1));
        // How far it reaches into the clips beside it, and how long its sound takes to come and to go.
        let reach = |j: Option<(Kind, i64)>| match j { Some((Kind::Dissolve, half)) => (half, half * 2), Some((Kind::Black, half)) => (0, half), None => (0, 0) };
        let ((early, rise), (late, fade)) = (reach(before), reach(after));
        if early > 0 { run = 1 - run; }
        if let Some((kind, half)) = before { if half > 0 { crosses.push(Cross { start: to_100ns(t - half), end: to_100ns(t + half), kind }); } }
        if let Some(m) = p.find(c.media) {
            let (from, to) = (t - early, end + late);
            let was = match runs[run].last() { Some(s) => s.end, None => 0 };
            if to_100ns(from) > was { let s = match runs[run].last() { Some(s) => s.s_end, None => 0 }; runs[run].push(gap(was, to_100ns(from), s, to_samples(from))); }
            // Before the file's beginning, and after its end, a picture stands still.
            let speed = c.speed as i64;
            runs[run].push(Segment {
                clip: c.id, path: m.path.clone(), light: None, missing: m.missing, sound: m.audio && !c.muted && !m.missing,
                start: to_100ns(from), end: to_100ns(to), from: to_100ns(c.from) - (to_100ns(t) - to_100ns(from)) * speed / 100,
                s_start: to_samples(from), s_end: to_samples(to), s_from: to_samples(c.from) - (to_samples(t) - to_samples(from)) * speed / 100,
                gain: c.volume as f32 / 100.0, speed, rise: to_samples(rise), fade: to_samples(fade), round: early > 0, round_end: late > 0, look: look(&c.look),
            });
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
    Plan { runs: [Arc::new(a), Arc::new(b)], crosses: Arc::new(crosses) }
}
fn gap(start: i64, end: i64, s_start: i64, s_end: i64) -> Segment {
    Segment { clip: 0, path: String::new(), light: None, missing: true, sound: false, start, end, from: 0, s_start, s_end, s_from: 0, gain: 0.0, speed: 100,
        rise: 0, fade: 0, round: false, round_end: false, look: [0; 4] }
}
/// The music as a run without gaps, silence between the sounds, up to the end of the clips.
pub fn music(p: &Project) -> Vec<Segment> {
    let mut all = Vec::new();
    let total = p.track.duration();
    let mut t = 0;
    let quiet = |from: i64, to: i64| Segment { missing: false, ..gap(to_100ns(from), to_100ns(to), to_samples(from), to_samples(to)) };
    for c in p.track.music.iter() {
        if c.start >= total { break; }
        if c.start > t { all.push(quiet(t, c.start)); }
        t = if c.end() < total { c.end() } else { total };
        if let Some(m) = p.find(c.media) {
            all.push(Segment {
                path: m.path.clone(), sound: m.audio && !c.muted && !m.missing, from: to_100ns(c.from), s_from: to_samples(c.from),
                gain: c.volume as f32 / 100.0,
                fade: to_samples(if c.fade < t - c.start { c.fade } else { t - c.start }), ..quiet(c.start, t)
            });
        }
    }
    all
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
    /// Earlier than `at` if frames before this one were left out, as nobody would have seen them.
    pub since: i64,
    pub at: i64, pub until: i64, pub turns: u32,
}
impl Pic {
    /// The picture, as large as it can be in the middle of a rectangle.
    pub fn fit(&self, x: f32, y: f32, w: f32, h: f32) -> Option<Quad> {
        let f = self.frame;
        if f.tex == 0 || f.w == 0 || f.h == 0 { return None; }
        let (vw, vh) = if self.turns % 2 == 1 { (f.h as f32, f.w as f32) } else { (f.w as f32, f.h as f32) };
        let k = if w / vw < h / vh { w / vw } else { h / vh };
        let (dw, dh) = (vw * k, vh * k);
        Some(Quad {
            x: x + (w - dw) / 2.0, y: y + (h - dh) / 2.0, w: dw, h: dh,
            u: 0.0, v: 0.0, uw: f.w as f32 / f.tex_w as f32, vh: f.h as f32 / f.tex_h as f32,
            color: 0xFFFF_FFFF, radius: 0.0, kind: if f.h >= 720 || f.w >= 1280 { 2 } else { 3 }, turns: self.turns, tex: f.tex, look: [0; 4], none: 0,
        })
    }
}
