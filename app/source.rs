//! The pictures of a timeline, in order. Playing and exporting both read them here.

use crate::platform;
use crate::platform::{Frame, Media};
use crate::sequence::{duration, Pic, Segment};
use std::sync::Arc;

/// 0.1 ms. Times are rounded to 100 ns, so a frame may seem to reach over a cut by less than this; it is not shown.
const SLACK: i64 = 1000;
/// How long before a cut the next file is opened. A decoder takes up to 100 MB, so it isn't kept for longer than needed.
const AHEAD: i64 = 20_000_000;
/// No screen or export shows more pictures in a second.
const MOST: i64 = 60;
const SECOND: i64 = 10_000_000;

/// A picture's texture is kept, and each time it is shown it goes out with another handle.
enum File { Video(Media), Still(Frame) }
struct Reader { file: File, path: String, light: bool, turns: u32, held: Option<Frame>, reach: i64 }
impl Reader {
    /// From the light copy, unless that is gone.
    fn of(s: &Segment, cpu: bool) -> Option<Reader> {
        if s.still > 0 {
            let file = File::Still(platform::picture(&s.path, s.still)?);
            return Some(Reader { file, path: s.path.clone(), light: false, turns: 0, held: None, reach: 0 });
        }
        if let Some(l) = &s.light {
            if let Some(mut r) = Reader::open(l, cpu) { r.path = s.path.clone(); r.light = true; return Some(r); }
        }
        Reader::open(&s.path, cpu)
    }
    fn open(path: &str, cpu: bool) -> Option<Reader> {
        let media = match Media::open(path, if cpu { 3 } else { 1 }) { Ok(m) => m, Err(_) => return None };
        let turns = media.info().turns;
        Some(Reader { file: File::Video(media), path: String::from(path), light: false, turns, held: None, reach: 0 })
    }
    /// The next frame will be the one that is on at `time`.
    fn seek(&mut self, time: i64) -> bool {
        if let Some(f) = &self.held { if f.pts <= time + SLACK && time + SLACK < f.pts + f.dur { return true; } }
        self.let_go();
        self.reach = time + SLACK;
        match &self.file { File::Video(m) => m.seek(time), File::Still(_) => true }
    }
    fn read(&mut self) -> Option<Frame> {
        if let Some(f) = self.held.take() { return Some(f); }
        let media = match &self.file { File::Video(m) => m, File::Still(f) => return Some(Frame { tex: platform::again(f.tex)?, ..*f }) };
        match media.read_video(self.reach) {
            Ok(f) => { self.reach = i64::MIN / 2; Some(f) }
            Err(_) => None,
        }
    }
    /// The last frame that the file has.
    fn last(&mut self) -> Option<Frame> {
        let end = match &self.file { File::Video(m) => m.info().duration, File::Still(_) => return None };
        for back in [SECOND / 2, SECOND * 3, SECOND * 20] {
            if !self.seek((end - back).max(0)) { return None; }
            let mut last: Option<Frame> = None;
            while let Some(f) = self.read() { if let Some(old) = last { platform::release(old.tex); } last = Some(f); }
            if last.is_some() || back >= end { return last; }
        }
        None
    }
    fn let_go(&mut self) { if let Some(f) = self.held.take() { platform::release(f.tex); } }
}
impl Drop for Reader {
    fn drop(&mut self) {
        self.let_go();
        if let File::Still(f) = &self.file { platform::release(f.tex); }
    }
}

pub struct Source {
    all: Arc<Vec<Segment>>,
    index: usize,
    /// How far into the segment to begin.
    offset: i64,
    fresh: bool,
    reader: Option<Reader>,
    /// The still picture that was open last, for when the playhead goes back to it from what comes after.
    kept: Option<Reader>,
    ahead: Option<(usize, Reader)>,
    tried: usize,
    /// Whether the last picture was that close to the end of its segment.
    near: bool,
    /// Where the last picture ended.
    last: i64,
    /// The copy that was asked for last.
    light: Option<String>,
    /// Whether the processor is to decode the videos, where it is quick at that. To be set before the start.
    pub cpu: bool,
}

impl Source {
    pub fn new() -> Source {
        Source { all: Arc::new(Vec::new()), index: 0, offset: 0, fresh: true, reader: None, kept: None, ahead: None, tried: 0, near: false, last: 0, light: None, cpu: false }
    }
    /// Goes to a time. The open file is kept if it is the right one, so that scrubbing is quick.
    pub fn start(&mut self, all: Arc<Vec<Segment>>, time: i64) {
        let end = duration(&all);
        let t = if time > end - 2 * SLACK { end - 2 * SLACK } else { time }; // the end shows the last frame
        let t = if t < 0 { 0 } else { t };
        self.all = all;
        self.ahead = None;
        self.tried = 0;
        self.near = false;
        self.index = 0;
        while self.index < self.all.len() && self.all[self.index].end <= t { self.index += 1; }
        self.offset = if self.index < self.all.len() { t - self.all[self.index].start } else { 0 };
        self.fresh = true;
    }
    fn close(&mut self) { if let Some(r) = self.reader.take() { if let File::Still(_) = r.file { self.kept = Some(r); } } }
    fn enter(&mut self) -> bool {
        self.fresh = false;
        let s = &self.all[self.index].clone();
        if s.missing { self.close(); return false; }
        if let Some((i, r)) = self.ahead.take() {
            if i == self.index && self.offset == 0 { self.close(); self.reader = Some(r); return true; }
        }
        let same = match &self.reader { Some(r) => r.path == s.path && (r.light || self.light == s.light), None => false };
        self.light = s.light.clone();
        if !same {
            self.close();
            self.reader = if s.still > 0 && self.kept.as_ref().is_some_and(|r| r.path == s.path) { self.kept.take() } else { Reader::of(s, self.cpu) };
        }
        match self.reader.as_mut() { Some(r) => r.seek(s.in_file(self.offset)), None => false }
    }
    fn leave(&mut self) {
        let on = self.index + 1 < self.all.len() && self.all[self.index].continues(&self.all[self.index + 1]);
        self.index += 1;
        self.near = false;
        self.offset = 0;
        self.fresh = !on || self.reader.is_none();
    }
    /// `None` at the end. A file that turns out to be damaged stops early, and its last picture stays on.
    pub fn next(&mut self) -> Option<Pic> {
        loop {
            if self.index >= self.all.len() { return None; }
            let entering = self.fresh;
            let there = !entering || self.enter();
            if !there && self.reader.is_none() {
                let (at, until) = { let s = &self.all[self.index]; (s.start + self.offset, s.end) };
                self.leave();
                let none = Frame { tex: 0, pts: 0, dur: 0, w: 0, h: 0, tex_w: 0, tex_h: 0 };
                return Some(Pic { frame: none, since: at, at, until, turns: 0, still: false });
            }
            let (start, end, fast) = { let s = &self.all[self.index]; (s.start, s.end, s.speed > 100) };
            let got = match self.reader.as_mut() { Some(r) if there => r.read(), _ => None };
            if self.all[self.index].still > 0 {
                let at = start + self.offset;
                if got.is_none() { self.reader = None; }
                self.last = end;
                self.leave();
                if let Some(frame) = got { return Some(Pic { frame, since: start, at, until: end, turns: 0, still: true }); }
                continue;
            }
            // Past its end: a sound may be longer than its pictures, and a transition may go on for longer than both.
            if entering && got.is_none() {
                if let Some(f) = match self.reader.as_mut() { Some(r) => r.last(), None => None } {
                    let turns = match &self.reader { Some(r) => r.turns, None => 0 };
                    let at = start + self.offset;
                    self.reader = None;
                    self.leave();
                    return Some(Pic { frame: f, since: at, at, until: end, turns, still: false });
                }
            }
            let mut f = match got { Some(f) => f, None => { self.reader = None; self.leave(); continue; } };
            let mut at = self.all[self.index].on_timeline(f.pts);
            if at + SLACK > end {
                if let Some(r) = self.reader.as_mut() { r.held = Some(f); }
                self.leave();
                if self.fresh { if let Some(r) = self.reader.as_mut() { r.let_go(); } }
                continue;
            }
            let begin = start + self.offset;
            let mut until = self.all[self.index].on_timeline(f.pts + f.dur);
            if fast && !entering {
                // Of the frames that come before the next 1/60 s, only the last would be seen.
                let tick = ((at - SLACK) * MOST + SECOND - 1).div_euclid(SECOND) * SECOND / MOST + SLACK;
                while let Some(n) = match self.reader.as_mut() { Some(r) => r.read(), None => None } {
                    let next = self.all[self.index].on_timeline(n.pts);
                    if next > tick || next + SLACK > end {
                        until = next;
                        if let Some(r) = self.reader.as_mut() { r.held = Some(n); }
                        break;
                    }
                    platform::release(f.tex);
                    f = n;
                    at = next;
                    until = self.all[self.index].on_timeline(f.pts + f.dur);
                }
            }
            let until = if until < end { until } else { end };
            let turns = match &self.reader { Some(r) => r.turns, None => 0 };
            self.near = until > end - AHEAD;
            let at = if at < start || (entering && at > begin) { begin } else { at };
            let since = if fast && !entering && self.last < at { self.last } else { at };
            self.last = until;
            return Some(Pic { frame: f, since, at, until, turns, still: false });
        }
    }
    pub fn can_prepare(&self) -> bool {
        let n = self.index + 1;
        self.near && n < self.all.len() && self.tried != n && !self.fresh && !self.all[n].missing && !self.all[self.index].continues(&self.all[n])
    }
    /// Opens the next clip's file and decodes its first frame, so that the cut to it takes no time.
    pub fn prepare(&mut self) {
        let n = self.index + 1;
        self.tried = n;
        let from = self.all[n].from;
        if let Some(mut r) = Reader::of(&self.all[n], self.cpu) {
            if r.seek(from) { r.held = r.read(); self.ahead = Some((n, r)); }
        }
    }
}
