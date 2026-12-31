//! Plays a timeline. A request to seek, or an edit, raises `serial`; whatever a thread made for an older serial is
//! dropped. The audio device's clock is the master, and it runs over silence too.

use crate::mixer::Mixer;
use crate::platform;
use crate::platform::Quad;
use crate::sequence::{duration, Music, Pic, Plan, Segment, FX_CAP_PREVIEW, FX_CAP_PREVIEW_HI, RUNS};
use crate::source::Source;
use crate::timeline::SOUNDS;
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::thread::JoinHandle;
use std::time::Duration;

/// Media Foundation's unit, 100 ns. All times here are in it.
pub const SECOND: i64 = 10_000_000;
/// With the frame on the screen and the one being decoded, this stays within the 8 that the DLL allows for a file.
const QUEUE: usize = 5;

/// How far one step goes where the picture stands still.
const STEP: i64 = SECOND / 30;

/// The pictures of one of the plan's runs. A thread of its own decodes them.
struct Run {
    pics: VecDeque<Pic>,
    /// The picture of a seek that another one has overtaken, and where that went. It is shown until the new one is there.
    passing: Option<(Pic, i64)>,
    serial: u64,
}
struct State {
    all: Plan,
    music: [Arc<Vec<Segment>>; SOUNDS],
    serial: u64,
    target: i64,
    playing: bool,
    quit: bool,
    runs: [Run; RUNS],
    audio_serial: u64,
    /// The timeline's time at which the device's clock was last zero.
    audio_base: i64,
}
struct Shared { state: Mutex<State>, changed: Condvar }

pub struct Player {
    shared: Arc<Shared>,
    threads: Vec<JoinHandle<()>>,
    /// How many runs are read. The layers' are from when there first is one.
    reading: usize,
    /// The main thread's own copy.
    plan: Plan,
    shown: [Option<Pic>; RUNS],
    /// The time that they were chosen for.
    at: i64,
    /// Two clips dissolve at that time, but only this run's picture is there yet. The other's is of another time.
    lone: Option<usize>,
    shown_serial: u64,
    duration: i64,
    // Measurements
    drawn: u64,
    skipped: u64,
    /// Passed over while the window was minimized, so that nobody could have seen them.
    skipped_hidden: u64,
    worst_late: i64,
    late: u64,
}

impl Player {
    pub fn new() -> Player {
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                all: Plan::new(), music: std::array::from_fn(|_| Arc::new(Vec::new())), serial: 1, target: 0, playing: false, quit: false,
                runs: std::array::from_fn(|_| Run { pics: VecDeque::new(), passing: None, serial: 0 }),
                audio_serial: 0, audio_base: 0,
            }),
            changed: Condvar::new(),
        });
        let mut threads = Vec::new();
        let s = shared.clone();
        threads.push(thread::spawn(move || sound(&s)));
        let mut p = Player { shared, threads, reading: 0, plan: Plan::new(), shown: [None; RUNS], at: 0, lone: None, shown_serial: 0, duration: 0, drawn: 0, skipped: 0, skipped_hidden: 0, worst_late: 0, late: 0 };
        p.read(2);
        p
    }
    fn read(&mut self, runs: usize) {
        while self.reading < runs {
            let (s, run) = (self.shared.clone(), self.reading);
            self.threads.push(thread::spawn(move || decode(&s, run)));
            self.reading += 1;
        }
    }
    /// Plays another timeline from `time` on, still playing if it was.
    pub fn load(&mut self, all: Plan, music: Music, time: i64) {
        self.duration = duration(&all.runs[0]);
        if let Some(last) = (2..RUNS).rev().find(|r| !all.runs[*r].is_empty()) { self.read(last + 1); }
        {
            let mut s = self.shared.state.lock().unwrap();
            s.all = all;
            s.music = music.map(Arc::new);
        }
        self.seek(time);
    }
    /// The same timeline with other colors, or with its pictures lying in another way: nothing is read again.
    pub fn recolor(&mut self, all: Plan) {
        self.shared.state.lock().unwrap().all = all.clone();
        if self.settled() { self.plan = all; }
    }
    pub fn duration(&self) -> i64 { self.duration }
    /// The runs whose pictures are on the screen, the one that is under the other first.
    fn order(&self) -> (Option<usize>, Option<usize>) { if self.lone.is_some() { (self.lone, None) } else { self.plan.order(self.at) } }
    /// The one that is on top.
    pub fn pic(&self) -> Option<Pic> {
        let (a, b) = self.order();
        self.shown[match (a, b) { (_, Some(b)) => b, (Some(a), _) => a, _ => 0 }]
    }
    /// Adds what is on the screen to `out`. Returns false if its file is missing.
    /// Caps intermediate FX render targets to `FX_CAP_PREVIEW` during playback and `FX_CAP_PREVIEW_HI` when paused.
    pub fn draw(&self, out: &mut Vec<Quad>, temps: &mut Vec<u64>, x: f32, y: f32, w: f32, h: f32) -> bool {
        let cap = if self.playing() { FX_CAP_PREVIEW } else { FX_CAP_PREVIEW_HI };
        if let Some(r) = self.lone {
            let q = match self.shown[r] { Some(p) => self.plan.placed_fx_capped(r, self.at, &p, x, y, w, h, cap, temps), None => None };
            let whole = q.is_some();
            if let Some(q) = q { out.push(q); }
            self.plan.over_capped(out, temps, self.at, &self.shown, x, y, w, h, cap);
            return whole;
        }
        self.plan.draw_capped(out, temps, self.at, &self.shown, x, y, w, h, cap)
    }
    pub fn playing(&self) -> bool { self.shared.state.lock().unwrap().playing }
    pub fn set_playing(&mut self, on: bool) {
        let at_end = self.now() >= self.duration;
        let mut s = self.shared.state.lock().unwrap();
        s.playing = on && self.duration > 0;
        if s.playing && at_end { s.serial += 1; s.target = 0; }
        self.shared.changed.notify_all();
    }
    pub fn toggle(&mut self) { let p = self.playing(); self.set_playing(!p); }
    pub fn seek(&mut self, time: i64) {
        let t = if time > self.duration { self.duration } else { time };
        let t = if t < 0 { 0 } else { t };
        let mut s = self.shared.state.lock().unwrap();
        s.serial += 1;
        s.target = t;
        self.shared.changed.notify_all();
    }
    /// Moves by one frame of what is on the screen.
    pub fn step(&mut self, forward: bool) {
        self.set_playing(false);
        let now = self.now();
        let (a, c) = self.order();
        let mut to: Option<i64> = None;
        let layers = (2..RUNS).filter(|r| self.plan.on(*r, self.at).is_some_and(|s| !s.missing)).map(Some);
        for r in [a, c].into_iter().chain(layers) {
            let p = match r { Some(r) => match self.shown[r] { Some(p) => p, None => continue }, None => continue };
            let half = (p.until - p.at) / 2;
            let t = if p.still { if forward { (now + STEP).min(p.until + 1000) } else { (now - STEP).max(p.since - 1000) } }
                else if forward { p.until + if half < 1000 { half } else { 1000 } } else { p.at.min(p.until - SECOND / 60) - 1000 };
            if forward && t <= now { continue; } // it stands still, or a step before this one isn't there yet
            to = Some(match to { Some(o) => if forward { o.min(t) } else { o.max(t) }, None => t });
        }
        if a.is_none() { return; }
        self.seek(match to { Some(t) => t, None => now + SECOND / 60 });
    }
    pub fn now(&self) -> i64 {
        let s = self.shared.state.lock().unwrap();
        let t = clock(&s);
        if t > self.duration { self.duration } else { t }
    }
    /// Whether the picture for the last seek is the one on the screen.
    pub fn settled(&self) -> bool { self.shown_serial == self.shared.state.lock().unwrap().serial }

    /// Chooses the pictures for the present time. Returns whether there is another one.
    pub fn advance(&mut self, hidden: bool) -> bool {
        let mut changed = false;
        let mut s = self.shared.state.lock().unwrap();
        let serial = s.serial;
        let mut came = [None; RUNS]; // when each run's passing picture is of
        for r in 0..RUNS {
            if let Some((p, t)) = s.runs[r].passing.take() {
                if self.shown_serial == serial || s.runs[r].serial == serial || self.plan.on(r, t).is_none() { drop_pic(p); continue; }
                if let Some(old) = self.shown[r] { drop_pic(old); }
                self.shown[r] = Some(p);
                came[r] = Some(t);
            }
        }
        if let Some((r, t)) = match (came[0], came[1]) { (Some(t), _) => Some((0, t)), (_, Some(t)) => Some((1, t)), _ => None } {
            let both = came[0] == came[1] || (self.at == t && self.lone == Some(1 - r)); // the other one came just before
            self.at = t;
            self.lone = match self.plan.order(t) { (Some(_), Some(_)) if !both => Some(r), _ => None };
            return true;
        }
        if came[2..].iter().any(|t| t.is_some()) { return true; }
        if s.runs.iter().take(self.reading).any(|r| r.serial != serial) { return false; } // keep the old picture until the new one is there
        let fresh = self.shown_serial != serial;
        if fresh { self.plan = s.all.clone(); self.lone = None; }
        let now = clock(&s);
        let mut passed = 0u64;
        for r in 0..RUNS {
            let mut took = false;
            loop {
                let take = match s.runs[r].pics.front() { Some(p) => (fresh && !took) || p.at <= now, None => false };
                if !take { break; }
                if let Some(p) = s.runs[r].pics.pop_front() {
                    if let Some(old) = self.shown[r] { drop_pic(old); }
                    if took { passed += 1; }
                    self.shown[r] = Some(p);
                    took = true;
                }
            }
            if fresh && !took { if let Some(old) = self.shown[r].take() { drop_pic(old); } } // there is nothing in this run
            if took { changed = true; }
        }
        let last = self.duration - 1; // the end shows the last frame
        let at = if now > last { last.max(0) } else { now };
        // While they mix or move, every frame is another picture (keeps stills and 30 fps video smooth at 60 fps).
        let animates = (0..RUNS).any(|r| self.plan.on(r, at).is_some_and(|s| s.view.animates()));
        if (at - self.at).abs() >= SECOND / 60 && (animates || self.plan.crosses.iter().any(|c| c.start <= at && at < c.end)) { self.at = at; if !changed && !fresh { return true; } }
        self.at = at;
        if changed || fresh {
            self.shown_serial = serial;
            self.shared.changed.notify_all();
            if s.playing && !fresh && s.audio_serial == serial {
                self.drawn += 1;
                if hidden { self.skipped_hidden += passed; } else { self.skipped += passed; }
                if let Some(p) = self.pic() {
                    let late = now - p.at;
                    if p.until > now && late > self.worst_late { self.worst_late = late; }
                    if p.until > now && late > SECOND * 40 / 1000 { self.late += 1; }
                }
            }
            changed = true;
        }
        if s.playing && now >= self.duration && (self.duration == 0 || s.audio_serial == serial) {
            s.playing = false;
            self.shared.changed.notify_all();
            changed = true;
        }
        changed
    }
    pub fn skipped(&self) -> u64 { self.skipped }
    pub fn report(&self) {
        println!("frames: {} drawn, {} skipped of {} ({} more while minimized); picture behind the sound: at most {} us, {} over 40 ms",
            self.drawn, self.skipped, self.drawn + self.skipped, self.skipped_hidden, self.worst_late / 10, self.late);
    }
}
impl Drop for Player {
    fn drop(&mut self) {
        self.shared.state.lock().unwrap().quit = true;
        self.shared.changed.notify_all();
        while let Some(t) = self.threads.pop() { let _ = t.join(); }
        let mut s = self.shared.state.lock().unwrap();
        for r in 0..RUNS {
            while let Some(p) = s.runs[r].pics.pop_front() { drop_pic(p); }
            if let Some((p, _)) = s.runs[r].passing.take() { drop_pic(p); }
            if let Some(p) = self.shown[r].take() { drop_pic(p); }
        }
    }
}

pub fn drop_pic(p: Pic) { if p.frame.tex != 0 { platform::release(p.frame.tex); } }
fn clock(s: &State) -> i64 {
    if s.audio_serial == s.serial { s.audio_base + platform::audio_position() } else { s.target }
}

fn decode(shared: &Arc<Shared>, run: usize) {
    let mut source = Source::new();
    let mut serial = 0u64;
    let mut end = false;
    let mut all: Arc<Vec<Segment>> = Arc::new(Vec::new());
    let mut went = 0i64;
    // The end of a gap or a still picture that was given out last. The file after it isn't opened long before it is needed.
    let mut gap = 0i64;
    loop {
        let mut prepare = false;
        {
            let mut s = shared.state.lock().unwrap();
            while !s.quit && s.serial == serial {
                let far = gap > 0 && gap - clock(&s) > SECOND * 2;
                if !end && !far && s.runs[run].pics.len() < QUEUE { break; }
                if !end && source.can_prepare() { prepare = true; break; }
                s = if far && s.playing { shared.changed.wait_timeout(s, Duration::from_millis(200)).unwrap().0 } else { shared.changed.wait(s).unwrap() };
            }
            if s.quit { return; }
            if s.serial != serial {
                serial = s.serial;
                prepare = false;
                let same = Arc::ptr_eq(&all, &s.all.runs[run]);
                let target = s.target;
                went = target;
                let r = &mut s.runs[run];
                // A little further on: the pictures are here already.
                if same && r.pics.iter().any(|p| p.since <= target && target < p.until) {
                    while let Some(p) = r.pics.front() { if target < p.until { break; } if let Some(p) = r.pics.pop_front() { drop_pic(p); } }
                    r.serial = serial;
                    drop(s);
                    platform::wake();
                    continue;
                }
                if !same { if let Some((p, _)) = r.passing.take() { drop_pic(p); } }
                end = false;
                gap = 0;
                while let Some(p) = r.pics.pop_front() { drop_pic(p); }
                all = s.all.runs[run].clone();
                source.start(all.clone(), target);
            }
        }
        if prepare { source.prepare(); continue; }
        let got = source.next();
        let mut s = shared.state.lock().unwrap();
        if s.serial != serial {
            if let Some(p) = got {
                let target = s.target;
                let same = Arc::ptr_eq(&all, &s.all.runs[run]);
                let r = &mut s.runs[run];
                // If it is the one that is wanted now, or comes after one here that is, no seek is needed.
                let here = |q: &Pic| q.since <= target && target < q.until;
                if same && (here(&p) || r.pics.iter().any(here)) { r.pics.push_back(p); }
                else if r.serial != serial && same {
                    if let Some((old, _)) = r.passing.take() { drop_pic(old); }
                    r.passing = Some((p, went));
                    drop(s);
                    platform::wake();
                } else { drop_pic(p); }
            }
            continue;
        }
        let r = &mut s.runs[run];
        match got { Some(p) => { gap = if p.frame.tex == 0 || p.still { p.until } else { 0 }; r.pics.push_back(p); } None => end = true }
        let first = r.serial != serial;
        r.serial = serial;
        drop(s);
        if first { platform::wake(); }
    }
}

fn sound(shared: &Arc<Shared>) {
    const BLOCK: usize = 960;
    let mut mixer = Mixer::new();
    let mut buffer = vec![0.0f32; BLOCK * 2];
    let mut at = BLOCK;
    let mut serial = 0u64;
    let mut open = false; // the device is opened on the first play
    loop {
        {
            let mut s = shared.state.lock().unwrap();
            // While paused a seek is left alone, so that scrubbing doesn't restart the device.
            if !s.quit && !s.playing {
                if open { platform::audio_pause(true); }
                while !s.quit && !s.playing { s = shared.changed.wait(s).unwrap(); }
            }
            if s.quit { break; }
            if open && s.serial != serial {
                serial = s.serial;
                let target = s.target;
                let (all, music) = (s.all.clone(), s.music.clone());
                drop(s);
                platform::audio_reset();
                mixer.start(&all, music, (target * 48 + 5_000) / 10_000);
                // Have the first sound ready before the clock starts.
                mixer.fill(&mut buffer, BLOCK);
                at = 0;
                let mut s = shared.state.lock().unwrap();
                if s.serial != serial { continue; }
                s.audio_base = target;
                s.audio_serial = serial;
            }
        }
        if !open {
            open = platform::audio_open();
            serial = 0;
            if !open { println!("error: {}", platform::last_error()); thread::sleep(Duration::from_millis(300)); }
            continue;
        }
        if at == BLOCK { mixer.fill(&mut buffer, BLOCK); at = 0; }
        match platform::audio_write(&buffer, at, BLOCK) {
            Some(n) => { at += n; platform::audio_pause(false); }
            None => { // the device went away: open the new default one, and go on from here
                let mut s = shared.state.lock().unwrap();
                s.target = clock(&s);
                s.serial += 1;
                shared.changed.notify_all(); // the pictures begin again too
                open = false;
            }
        }
    }
    if open { platform::audio_close(); }
}
