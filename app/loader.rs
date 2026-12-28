//! Looks into files on a thread of its own: what they are, and small pictures of them.

use crate::beats;
use crate::cache;
use crate::cache::Cache;
use crate::lang::tr;
use crate::platform;
use crate::platform::{Media, Quad};
use crate::sequence::Pic;
use crate::timeline::{from_100ns, STILL};
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::thread::JoinHandle;

pub enum Job {
    /// `tag` comes back with the answer.
    Look { path: String, tag: u64 },
    Pictures { media: u32, path: String, duration: i64, count: usize, still: bool },
    Wave { media: u32, path: String },
}
/// How large a picture is read to look into it, and to make a small one of it.
const SMALL: u32 = 320;
/// How many of a sound's peaks there are for a second.
pub const PEAKS: i64 = 50;
pub enum Answer {
    /// `w` and `h` are 0 if there is only sound.
    Found { path: String, tag: u64, duration: i64, w: u32, h: u32, audio: bool, still: bool },
    Refused { path: String, tag: u64, why: String },
    Picture { media: u32, index: usize, count: usize, tex: u64 },
    Wave { media: u32, peaks: Vec<u8>, beats: Vec<i64> },
}
struct State { jobs: VecDeque<Job>, answers: Vec<Answer>, busy: bool, quit: bool }
pub struct Loader { shared: Arc<(Mutex<State>, Condvar)>, thread: Option<JoinHandle<()>> }

impl Loader {
    pub fn new(cache: Option<Cache>) -> Loader {
        let shared = Arc::new((Mutex::new(State { jobs: VecDeque::new(), answers: Vec::new(), busy: false, quit: false }), Condvar::new()));
        let s = shared.clone();
        Loader { shared, thread: Some(thread::spawn(move || work(&s, cache))) }
    }
    /// Looking goes before drawing, so that a file that was dropped shows up at once.
    pub fn ask(&self, job: Job) {
        let mut s = self.shared.0.lock().unwrap();
        match job {
            Job::Look { .. } => {
                let at = s.jobs.iter().take_while(|j| matches!(j, Job::Look { .. })).count();
                s.jobs.insert(at, job);
            }
            _ => s.jobs.push_back(job),
        }
        self.shared.1.notify_all();
    }
    pub fn answers(&self) -> Vec<Answer> { std::mem::take(&mut self.shared.0.lock().unwrap().answers) }
    pub fn busy(&self) -> bool { let s = self.shared.0.lock().unwrap(); s.busy || !s.jobs.is_empty() || !s.answers.is_empty() }
}
impl Drop for Loader {
    fn drop(&mut self) {
        self.shared.0.lock().unwrap().quit = true;
        self.shared.1.notify_all();
        if let Some(t) = self.thread.take() { let _ = t.join(); }
        for a in self.answers() { if let Answer::Picture { tex, .. } = a { platform::free_texture(tex); } }
    }
}

fn work(shared: &Arc<(Mutex<State>, Condvar)>, cache: Option<Cache>) {
    loop {
        let job = {
            let mut s = shared.0.lock().unwrap();
            s.busy = false;
            loop {
                if s.quit { return; }
                if let Some(j) = s.jobs.pop_front() { s.busy = true; break j; }
                s = shared.1.wait(s).unwrap();
            }
        };
        match job {
            Job::Look { path, tag } => { let a = look(path, tag); give(shared, a); }
            Job::Wave { media, path } => { if let Some((peaks, beats)) = wave(shared, &path) { give(shared, Answer::Wave { media, peaks, beats }); } }
            Job::Pictures { media, path, duration, count, still } => {
                if let Some(all) = match &cache { Some(c) => c.load(&path, count), None => None } {
                    for (index, p) in all.iter().enumerate() {
                        if let Some(tex) = platform::texture(p, cache::W, cache::H) { give(shared, Answer::Picture { media, index, count, tex }); }
                    }
                    continue;
                }
                let mut made: Vec<Vec<u8>> = Vec::new();
                if still {
                    if let Some(frame) = platform::picture(&path, SMALL) { draw(shared, media, 0, 1, Pic { frame, since: 0, at: 0, until: 1, turns: 0, still }, cache.is_some(), &mut made); }
                    if made.len() == 1 { if let Some(c) = &cache { c.save(&path, &made); } }
                    continue;
                }
                let file = match Media::open(&path, 1) { Ok(m) => m, Err(_) => continue };
                let turns = file.info().turns;
                for index in 0..count {
                    { let s = shared.0.lock().unwrap(); if s.quit { return; } }
                    let time = crate::timeline::to_100ns(duration / count as i64 * index as i64);
                    if !file.seek(time) { break; }
                    if let Ok(frame) = file.read_video(time + 1000) {
                        draw(shared, media, index, count, Pic { frame, since: 0, at: 0, until: 1, turns, still }, cache.is_some(), &mut made);
                    }
                }
                if made.len() == count { if let Some(c) = &cache { c.save(&path, &made); } }
            }
        }
    }
}
/// Gives a small one of a picture, which is let go of. If it is to be `kept`, its pixels go to `made`.
fn draw(shared: &Arc<(Mutex<State>, Condvar)>, media: u32, index: usize, count: usize, p: Pic, kept: bool, made: &mut Vec<Vec<u8>>) {
    let mut quads: Vec<Quad> = Vec::new();
    if let Some(q) = p.fit(0.0, 0.0, cache::W as f32, cache::H as f32) { quads.push(q); }
    let tex = platform::render(&quads, cache::W, cache::H, 0xFF00_0000);
    platform::release(p.frame.tex);
    if let Some(tex) = tex {
        if kept { if let Some(p) = platform::pixels(tex, cache::W, cache::H) { made.push(p); } }
        give(shared, Answer::Picture { media, index, count, tex });
    }
}
fn give(shared: &Arc<(Mutex<State>, Condvar)>, a: Answer) {
    shared.0.lock().unwrap().answers.push(a);
    platform::wake();
}
/// The loudest sample in each 1/50 s, and detected beat positions in ticks. `None` if the program is closing.
fn wave(shared: &Arc<(Mutex<State>, Condvar)>, path: &str) -> Option<(Vec<u8>, Vec<i64>)> {
    let mut peaks: Vec<u8> = Vec::new();
    let mut beat_col = beats::Collector::new();
    let file = match Media::open(path, 2) { Ok(m) => m, Err(_) => return Some((peaks, Vec::new())) };
    let mut chunk = vec![0.0f32; 9600];
    while let Ok((n, time)) = file.read_audio(&mut chunk) {
        if shared.0.lock().unwrap().quit { return None; }
        let first = (time * 48 + 5_000) / 10_000;
        beat_col.push(first, &chunk, n);
        for i in 0..n {
            let at = first + i as i64;
            if at < 0 { continue; }
            let k = (at * PEAKS / 48_000) as usize;
            if k >= 24 * 3600 * PEAKS as usize { return Some((peaks, beat_col.finish())); }
            while peaks.len() <= k { peaks.push(0); }
            let x = chunk[i * 2].abs() * 255.0;
            let x = if x > 255.0 { 255 } else { x as u8 };
            if x > peaks[k] { peaks[k] = x; }
        }
    }
    Some((peaks, beat_col.finish()))
}
fn look(path: String, tag: u64) -> Answer {
    let info = match Media::open(&path, 1) {
        Ok(m) => m.info(),
        Err(code) => {
            if let Ok(m) = Media::open(&path, 2) {
                let duration = from_100ns(m.info().duration);
                if duration >= crate::timeline::MIN_LEN { return Answer::Found { path, tag, duration, w: 0, h: 0, audio: true, still: false }; }
            }
            let error = platform::last_error(); // the video's
            if let Some(f) = platform::picture(&path, SMALL) {
                platform::release(f.tex);
                return Answer::Found { path, tag, duration: STILL, w: f.w, h: f.h, audio: false, still: true };
            }
            let why = if std::fs::metadata(&path).is_err() { String::from(tr("không tìm thấy file", "the file was not found")) }
                else if code == platform::NO_STREAM { String::from(tr("file không có hình hay tiếng mà Windows đọc được", "the file has no picture or sound that Windows can read")) }
                else { format!("{} ({})", tr("Windows không giải mã được định dạng này. Nếu là HEVC, hãy cài \"HEVC Video Extensions\" từ Microsoft Store",
                    "Windows cannot decode this format. If it is HEVC, install \"HEVC Video Extensions\" from the Microsoft Store"), error) };
            return Answer::Refused { path, tag, why };
        }
    };
    let duration = from_100ns(info.duration);
    if duration < crate::timeline::MIN_LEN { return Answer::Refused { path, tag, why: String::from(tr("video quá ngắn", "the video is too short")) }; }
    let audio = Media::open(&path, 2).is_ok();
    // As it is seen: a phone writes a tall video as a wide one with a note to turn it.
    let (w, h) = if info.turns % 2 == 1 { (info.h, info.w) } else { (info.w, info.h) };
    Answer::Found { path, tag, duration, w, h, audio, still: false }
}
