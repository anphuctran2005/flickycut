//! Light copies of videos that are slow to seek in, for the preview only: 720 lines, a key frame every quarter of a
//! second, no sound. They are made one at a time, on a thread of its own, and kept with the small pictures.
//! There is one encoder for the whole program, so this must be gone before an export begins.

use crate::cache::Cache;
use crate::platform;
use crate::platform::{Media, Quad};
use crate::player::SECOND;
use crate::sequence::Pic;
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::thread::JoinHandle;

/// The shorter side.
const LINES: u32 = 720;
const BITRATE: u32 = 6_000_000;
/// How much a decoder does in 1 ms, in pixels, on a slow day; and for how long a seek may keep it busy.
const SPEED: i64 = 1_200_000;
const PATIENCE: i64 = 150;

struct State { jobs: VecDeque<String>, hold: bool, quit: bool, ready: Vec<(String, String)>, percent: Option<u32> }
pub struct Lights { shared: Arc<(Mutex<State>, Condvar)>, thread: Option<JoinHandle<()>> }

impl Lights {
    pub fn new(cache: Cache) -> Lights {
        let shared = Arc::new((Mutex::new(State { jobs: VecDeque::new(), hold: false, quit: false, ready: Vec::new(), percent: None }), Condvar::new()));
        let s = shared.clone();
        Lights { shared, thread: Some(thread::spawn(move || work(&s, cache))) }
    }
    /// Makes a copy if there is none yet, and the file needs one.
    pub fn want(&self, path: &str) {
        self.shared.0.lock().unwrap().jobs.push_back(String::from(path));
        self.shared.1.notify_all();
    }
    /// While something else needs the GPU more.
    pub fn hold(&self, on: bool) {
        let mut s = self.shared.0.lock().unwrap();
        if s.hold != on { s.hold = on; self.shared.1.notify_all(); }
    }
    /// The files whose copies are there now, each with its copy.
    pub fn ready(&self) -> Vec<(String, String)> { std::mem::take(&mut self.shared.0.lock().unwrap().ready) }
    /// How much of the copy that is being made is there.
    pub fn percent(&self) -> Option<u32> { self.shared.0.lock().unwrap().percent }
}
impl Drop for Lights {
    fn drop(&mut self) {
        self.shared.0.lock().unwrap().quit = true;
        self.shared.1.notify_all();
        if let Some(t) = self.thread.take() { let _ = t.join(); }
    }
}

fn work(shared: &Arc<(Mutex<State>, Condvar)>, cache: Cache) {
    cache.clear_parts();
    loop {
        let path = {
            let mut s = shared.0.lock().unwrap();
            loop {
                if s.quit { return; }
                if !s.hold { if let Some(p) = s.jobs.pop_front() { break p; } }
                s = shared.1.wait(s).unwrap();
            }
        };
        let to = match cache.light(&path) { Some(t) => t, None => continue };
        let there = std::fs::metadata(&to).is_ok() || {
            let part = format!("{}.part", to);
            let made = make(shared, &path, &part) && std::fs::rename(&part, &to).is_ok();
            if made { cache.shrink_lights(); } else { let _ = std::fs::remove_file(&part); }
            made
        };
        let mut s = shared.0.lock().unwrap();
        s.percent = None;
        if there { s.ready.push((path, to)); }
        drop(s);
        platform::wake();
    }
}
/// Waits while it should. Returns whether to go on.
fn go_on(shared: &Arc<(Mutex<State>, Condvar)>) -> bool {
    let mut s = shared.0.lock().unwrap();
    while s.hold && !s.quit { s = shared.1.wait(s).unwrap(); }
    !s.quit
}
/// Whether the last frame before a key frame takes too long to get to.
pub fn slow(file: &Media) -> bool {
    let i = file.info();
    if i.w < LINES || i.h < LINES || i.fps_den == 0 || i.duration <= 0 { return false; }
    let mut gap = 0;
    for k in 0..16 {
        let g = file.key_gap(i.duration / 16 * k + SECOND / 7);
        if g > gap { gap = g; }
    }
    // For the decoder, not every format's key frames are known. They are taken to be a second apart.
    if gap == 0 { gap = SECOND; }
    let frames = gap as f64 / SECOND as f64 * i.fps_num as f64 / i.fps_den as f64;
    frames * i.w as f64 * i.h as f64 > (SPEED * PATIENCE) as f64
}
fn make(shared: &Arc<(Mutex<State>, Condvar)>, path: &str, part: &str) -> bool {
    let file = match Media::open(path, 1) { Ok(m) => m, Err(_) => return false };
    if !slow(&file) { return false; }
    let i = file.info();
    let (w, h) = if i.turns % 2 == 1 { (i.h, i.w) } else { (i.w, i.h) };
    let short = if w < h { w } else { h };
    let (w, h) = ((w * LINES / short + 1) / 2 * 2, (h * LINES / short + 1) / 2 * 2);
    if w > 4096 || h > 4096 { return false; }
    let fps = (i.fps_num + i.fps_den / 2) / i.fps_den;
    let fps = if fps < 1 { 1 } else if fps > 240 { 240 } else { fps };
    if !platform::light_begin(part, w, h, fps, BITRATE, (fps + 3) / 4) { println!("light: {}", platform::last_error()); return false; }
    let mut quads: Vec<Quad> = Vec::new();
    let mut whole = false;
    let mut told = 101;
    loop {
        if !go_on(shared) { break; }
        let f = match file.read_video(i64::MIN / 2) { Ok(f) => f, Err(code) => { whole = code == platform::END; break; } };
        quads.clear();
        if let Some(q) = (Pic { frame: f, since: 0, at: 0, until: 1, turns: i.turns, still: false }).fit(0.0, 0.0, w as f32, h as f32) { quads.push(q); }
        let ok = f.pts < 0 || platform::export_video(&quads, f.pts, f.dur);
        platform::release(f.tex);
        if !ok { println!("light: {}", platform::last_error()); break; }
        let percent = (f.pts.max(0) * 100 / i.duration).min(99) as u32;
        if percent != told { told = percent; shared.0.lock().unwrap().percent = Some(percent); platform::wake(); }
    }
    if whole { platform::export_finish() } else { platform::export_abort(); false }
}
