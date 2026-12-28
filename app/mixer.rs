//! The sound of a timeline, the clips' and the music's together, as one unbroken run of samples: silence wherever
//! there is none.

use crate::platform::Media;
use crate::sequence::{Plan, Segment, RUNS};
use crate::stretch::{Input, Stretch};
use crate::timeline::SOUNDS;
use std::sync::Arc;

const CHUNK: usize = 4800;
/// 50 ms. A decoder's first packet after a seek is wrong without the one before, so begin early and drop that.
const EARLY: i64 = 2400;

pub struct Mixer { runs: [Voice; RUNS], music: [Voice; SOUNDS], part: Vec<f32> }
impl Mixer {
    pub fn new() -> Mixer { Mixer { runs: std::array::from_fn(|_| Voice::new()), music: std::array::from_fn(|_| Voice::new()), part: Vec::new() } }
    pub fn start(&mut self, clips: &Plan, music: [Arc<Vec<Segment>>; SOUNDS], sample: i64) {
        for r in 0..RUNS { self.runs[r].start(clips.runs[r].clone(), sample); }
        for (v, m) in self.music.iter_mut().zip(music) { v.start(m, sample); }
    }
    /// Fills `out[..frames * 2]`, past the end too.
    pub fn fill(&mut self, out: &mut Vec<f32>, frames: usize) {
        let [first, others @ ..] = &mut self.runs;
        first.fill(out, frames);
        for v in others.iter_mut().chain(self.music.iter_mut()) {
            if v.all.is_empty() { continue; }
            if self.part.len() < frames * 2 { self.part.resize(frames * 2, 0.0); }
            v.fill(&mut self.part, frames);
            for i in 0..frames * 2 { out[i] += self.part[i]; }
        }
        for x in out[..frames * 2].iter_mut() { if *x > 1.0 { *x = 1.0; } else if *x < -1.0 { *x = -1.0; } }
    }
}

/// One run of segments, one after another.
struct Voice {
    all: Arc<Vec<Segment>>,
    index: usize,
    /// The next sample to give out, on the timeline.
    pos: i64,
    file: File,
    stretch: Stretch,
    entered: bool,
}

impl Voice {
    fn new() -> Voice {
        Voice { all: Arc::new(Vec::new()), index: 0, pos: 0, file: File::new(), stretch: Stretch::new(), entered: false }
    }
    fn start(&mut self, all: Arc<Vec<Segment>>, sample: i64) {
        self.all = all;
        self.pos = sample;
        self.index = 0;
        while self.index < self.all.len() && self.all[self.index].s_end <= sample { self.index += 1; }
        self.entered = false;
    }
    fn enter(&mut self) {
        self.entered = true;
        let s = &self.all[self.index];
        if !s.sound { return; }
        self.file.open(&s.path);
        let from = s.s_from + (self.pos - s.s_start) * s.speed / 100;
        if s.speed == 100 { self.file.seek(from); } else { self.stretch.start(&mut self.file, from, s.speed); }
    }
    fn fill(&mut self, out: &mut Vec<f32>, frames: usize) {
        let mut done = 0;
        while done < frames {
            if self.index >= self.all.len() { quiet(out, done, frames); self.pos += (frames - done) as i64; return; }
            if !self.entered { self.enter(); }
            let (start, end, sound, gain, speed) = { let s = &self.all[self.index]; (s.s_start, s.s_end, s.sound, s.gain, s.speed) };
            let (rise, fade, round, round_end) = { let s = &self.all[self.index]; (s.rise, s.fade, s.round, s.round_end) };
            let left = end - self.pos;
            if left <= 0 {
                let n = self.index + 1;
                // After a split the file goes on, and no sample is lost by seeking.
                let on = sound && n < self.all.len() && self.all[n].sound && self.all[self.index].continues(&self.all[n]);
                self.index = n;
                self.entered = on;
                continue;
            }
            let k = if left < (frames - done) as i64 { left as usize } else { frames - done };
            if !sound { quiet(out, done, done + k); }
            else if speed == 100 { self.file.read(out, done, k); }
            else { self.stretch.read(&mut self.file, out, done, k); }
            if sound {
                for i in 0..k {
                    let left = left - i as i64;
                    let into = self.pos + i as i64 - start;
                    let g = if left < fade { gain * curve(left as f32 / fade as f32, round_end) } else { gain };
                    let g = if into < rise { g * curve(into as f32 / rise as f32, round) } else { g };
                    out[(done + i) * 2] *= g;
                    out[(done + i) * 2 + 1] *= g;
                }
            }
            done += k;
            self.pos += k as i64;
        }
    }
}

fn curve(x: f32, round: bool) -> f32 { if round { (x * std::f32::consts::FRAC_PI_2).sin() } else { x } }

/// A file's samples, from wherever it was sent to.
struct File {
    media: Option<Media>,
    path: String,
    ended: bool,
    /// The next sample to give out.
    pos: i64,
    chunk: Vec<f32>,
    /// `chunk[..len]` begins at the media's sample `at`.
    len: usize,
    at: i64,
}
impl File {
    fn new() -> File { File { media: None, path: String::new(), ended: false, pos: 0, chunk: vec![0.0; CHUNK * 2], len: 0, at: 0 } }
    fn open(&mut self, path: &str) {
        if self.media.is_some() && self.path.as_str() == path { return; }
        self.media = None;
        self.media = match Media::open(path, 2) { Ok(m) => Some(m), Err(_) => None };
        self.path = String::from(path);
    }
}
impl Input for File {
    fn seek(&mut self, sample: i64) {
        self.len = 0;
        self.pos = sample;
        let t = if sample > EARLY { sample - EARLY } else { 0 };
        self.ended = match &self.media { Some(m) => !m.seek(t * 10_000 / 48), None => true };
    }
    fn read(&mut self, out: &mut Vec<f32>, at: usize, n: usize) {
        let mut done = 0;
        while done < n {
            if self.ended { quiet(out, at + done, at + n); self.pos += (n - done) as i64; return; }
            if self.len == 0 || self.at + self.len as i64 <= self.pos {
                let got = match &self.media { Some(m) => m.read_audio(&mut self.chunk), None => Err(0) };
                match got {
                    Ok((n, time)) => { self.len = n; self.at = (time * 48 + 5_000) / 10_000; }
                    Err(_) => { self.ended = true; self.len = 0; }
                }
                continue;
            }
            let room = n - done;
            if self.at > self.pos { // the file's sound begins later
                let gap = self.at - self.pos;
                let k = if gap < room as i64 { gap as usize } else { room };
                quiet(out, at + done, at + done + k);
                done += k;
                self.pos += k as i64;
                continue;
            }
            let skip = (self.pos - self.at) as usize;
            let k = if self.len - skip < room { self.len - skip } else { room };
            out[(at + done) * 2..(at + done + k) * 2].copy_from_slice(&self.chunk[skip * 2..(skip + k) * 2]);
            done += k;
            self.pos += k as i64;
        }
    }
}
fn quiet(out: &mut Vec<f32>, from: usize, to: usize) { for x in out[from * 2..to * 2].iter_mut() { *x = 0.0; } }
