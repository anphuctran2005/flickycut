//! Writes the timeline to an MP4, on a thread of its own, from the same pictures and sound that playing uses.

use crate::mixer::Mixer;
use crate::lang::tr;
use crate::platform;
use crate::platform::Quad;
use crate::player::{drop_pic, SECOND};
use crate::sequence::{duration, Caption, Music, Pic, Plan, Segment, RUNS};
use crate::source::Source;
use crate::timeline::{from_100ns, SOUNDS};
use crate::title::Titles;
use std::sync::{Arc, Mutex};
use std::thread;
use std::thread::JoinHandle;

#[derive(Clone, Copy)]
pub struct Size { pub w: u32, pub h: u32, pub fps: u32 }
impl Size {
    fn bitrate(&self) -> u32 {
        let base = if self.w.min(self.h) >= 1080 { 12_000_000 } else { 6_000_000 };
        if self.fps > 30 { base * 3 / 2 } else { base }
    }
}
#[derive(Clone, PartialEq)]
pub enum Outcome { Running, Done, Cancelled, Failed(String) }
struct Progress { done: i64, total: i64, cancel: bool, hardware: bool, outcome: Outcome }

pub struct Export { progress: Arc<Mutex<Progress>>, thread: Option<JoinHandle<()>> }
impl Export {
    pub fn start(all: Plan, music: Music, captions: Vec<Caption>, path: &str, size: Size) -> Export {
        let threads = match thread::available_parallelism() { Ok(n) => n.get(), Err(_) => 1 };
        Export::start_with(all, music, captions, path, size, helpers(threads, platform::memory().free))
    }
    /// The same, with that many layers decoded by the processor.
    pub fn start_with(all: Plan, music: Music, captions: Vec<Caption>, path: &str, size: Size, cpu: usize) -> Export {
        let progress = Arc::new(Mutex::new(Progress { done: 0, total: 1, cancel: false, hardware: true, outcome: Outcome::Running }));
        let p = progress.clone();
        let path = String::from(path);
        let thread = Some(thread::spawn(move || {
            let part = format!("{}.part", path);
            let mut outcome = write(all, music.map(Arc::new), &captions, &part, size, cpu, &p);
            if outcome == Outcome::Done {
                if let Err(e) = std::fs::rename(&part, &path) { outcome = Outcome::Failed(format!("{}: {}", tr("Không ghi được file", "Could not write the file"), e)); }
            }
            if outcome != Outcome::Done { let _ = std::fs::remove_file(&part); }
            p.lock().unwrap().outcome = outcome;
            platform::wake();
        }));
        Export { progress, thread }
    }
    pub fn cancel(&self) { self.progress.lock().unwrap().cancel = true; }
    pub fn part(&self) -> f32 { let p = self.progress.lock().unwrap(); p.done as f32 / p.total as f32 }
    pub fn hardware(&self) -> bool { self.progress.lock().unwrap().hardware }
    pub fn outcome(&self) -> Outcome { self.progress.lock().unwrap().outcome.clone() }
}
impl Drop for Export {
    fn drop(&mut self) {
        self.cancel();
        if let Some(t) = self.thread.take() { let _ = t.join(); }
    }
}

/// How many layers the processor may decode. With several videos at once an export waits for the graphics card's decoder and for
/// nothing else, while the processor has little to do. Each takes four threads and up to 100 MB, so a PC that
/// has none to spare leaves all to the card.
pub fn helpers(threads: usize, free: u64) -> usize { if free < 3_000_000_000 || threads < 12 { 0 } else if threads < 16 { 1 } else { 2 } }
/// Which runs those are. The card has a video of its own first.
pub fn on_cpu(all: &Plan, most: usize) -> [bool; RUNS] {
    let (mut on, mut left, mut card) = ([false; RUNS], most, false);
    for r in 0..RUNS {
        if !all.runs[r].iter().any(|s| !s.missing && s.still == 0) { continue; }
        if r >= 2 && card && left > 0 { on[r] = true; left -= 1; }
        card = true;
    }
    on
}
fn write(all: Plan, music: [Arc<Vec<Segment>>; SOUNDS], captions: &Vec<Caption>, part: &str, size: Size, cpu: usize, progress: &Arc<Mutex<Progress>>) -> Outcome {
    let fps = size.fps as i64;
    let total = (duration(&all.runs[0]) * fps + SECOND - 1) / SECOND;
    progress.lock().unwrap().total = if total > 0 { total } else { 1 };
    let hardware = match platform::export_begin(part, size.w, size.h, size.fps, size.bitrate()) { Some(h) => h, None => return Outcome::Failed(platform::last_error()) };
    progress.lock().unwrap().hardware = hardware;
    let mut sources: [Source; RUNS] = std::array::from_fn(|_| Source::new());
    let on = on_cpu(&all, if hardware { cpu } else { 0 }); // else the processor has the encoding to do
    for i in 0..RUNS { sources[i].cpu = on[i]; sources[i].start(all.runs[i].clone(), 0); }
    let mut mixer = Mixer::new();
    mixer.start(&all, music, 0);
    let block = (48_000 / fps) as usize;
    let mut sound = vec![0.0f32; block * 2];
    let mut quads: Vec<Quad> = Vec::new();
    let mut temps: Vec<u64> = Vec::new();
    let mut titles = Titles::new();
    let mut shown: [Option<Pic>; RUNS] = [None; RUNS];
    let mut next: [Option<Pic>; RUNS] = [None; RUNS];
    // When to read each run's next picture. A decoder takes much memory, so no file is opened long before it is needed.
    let mut due = [0i64; RUNS];
    let mut outcome = Outcome::Done;
    for i in 0..total {
        let t = i * SECOND / fps;
        for r in 0..RUNS {
            loop {
                if next[r].is_none() && t + SECOND >= due[r] {
                    next[r] = sources[r].next();
                    if next[r].is_none() { due[r] = i64::MAX; } // there are no more
                }
                let p = match next[r] { Some(p) if p.at <= t + 1000 => p, _ => break }; // 0.1 ms, as times are rounded
                if let Some(old) = shown[r] { drop_pic(old); }
                shown[r] = Some(p);
                next[r] = None;
                due[r] = if p.frame.tex == 0 || p.still { p.until } else { 0 };
            }
        }
        quads.clear();
        all.draw(&mut quads, &mut temps, t, &shown, 0.0, 0.0, size.w as f32, size.h as f32);
        for c in captions.iter() {
            if c.start <= t && t < c.end { titles.draw(&mut quads, &c.title, from_100ns(t), 0.0, 0.0, size.w as f32, size.h as f32); }
        }
        mixer.fill(&mut sound, block);
        let length = (i + 1) * SECOND / fps - t;
        let ok = platform::export_video(&quads, t, length);
        for tex in temps.drain(..) { platform::free_texture(tex); }
        if !ok || !platform::export_audio(&sound, block, i * block as i64 * 10_000 / 48) {
            outcome = Outcome::Failed(platform::last_error());
            break;
        }
        let mut p = progress.lock().unwrap();
        p.done = i + 1;
        if p.cancel { outcome = Outcome::Cancelled; break; }
        drop(p);
        if i % 6 == 0 { platform::wake(); }
    }
    for p in shown.into_iter().chain(next) { if let Some(p) = p { drop_pic(p); } }
    if outcome == Outcome::Done {
        if !platform::export_finish() { outcome = Outcome::Failed(platform::last_error()); }
    } else { platform::export_abort(); }
    outcome
}
