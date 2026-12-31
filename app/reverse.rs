//! Freeze Frame (extracts a crisp 32-bit BGRA BMP of the current frame) and Reverse (builds a smooth reversed MP4
//! copy with reversed video frames and reversed 48 kHz stereo audio on a background thread). Zero external crates.

use crate::lang::tr;
use crate::platform;
use crate::platform::{Frame, Media, Quad};
use crate::player::SECOND;
use crate::sequence::Pic;
use crate::timeline::{from_100ns, to_100ns, Pose, WHOLE};
use crate::motion::View;
use std::collections::VecDeque;
use std::io::Write;
use std::sync::{Arc, Mutex};
use std::thread;
use std::thread::JoinHandle;

/// Writes top-down 32-bit BGRA pixels to a standard uncompressed Windows `.bmp` file (opened natively by WIC).
pub fn write_bmp(path: &str, w: u32, h: u32, bgra: &[u8]) -> Result<(), String> {
    if bgra.len() != (w as usize) * (h as usize) * 4 { return Err(String::from("bad bmp size")); }
    let img_bytes = bgra.len() as u32;
    let file_size = 54 + img_bytes;
    let mut hdr = [0u8; 54];
    hdr[0..2].copy_from_slice(b"BM");
    hdr[2..6].copy_from_slice(&file_size.to_le_bytes());
    hdr[10..14].copy_from_slice(&54u32.to_le_bytes());
    hdr[14..18].copy_from_slice(&40u32.to_le_bytes());
    hdr[18..22].copy_from_slice(&(w as i32).to_le_bytes());
    hdr[22..26].copy_from_slice(&(-(h as i32)).to_le_bytes()); // negative height = top-down BGRA
    hdr[26..28].copy_from_slice(&1u16.to_le_bytes());
    hdr[28..30].copy_from_slice(&32u16.to_le_bytes());
    hdr[34..38].copy_from_slice(&img_bytes.to_le_bytes());
    let part = format!("{}.part", path);
    {
        let mut f = std::fs::File::create(&part).map_err(|e| e.to_string())?;
        f.write_all(&hdr).map_err(|e| e.to_string())?;
        f.write_all(bgra).map_err(|e| e.to_string())?;
        f.sync_all().map_err(|e| e.to_string())?;
    }
    std::fs::rename(&part, path).map_err(|e| e.to_string())
}

/// Extracts the exact frame at `at_ticks` (in the file's time) from a video file and saves it as a `.bmp`.
/// Returns `(width, height)` of the saved picture.
pub fn freeze_frame(src_path: &str, at_ticks: i64, dst_bmp: &str) -> Result<(u32, u32), String> {
    let media = Media::open(src_path, 1).map_err(|_| String::from(tr("Không mở được video để dừng hình", "Could not open the video for freeze frame")))?;
    let info = media.info();
    let t = to_100ns(at_ticks).max(0).min((info.duration - 1000).max(0));
    if !media.seek(t) { return Err(String::from(tr("Không tua được tới khung hình", "Could not seek to the frame"))); }
    let frame = media.read_video(t).or_else(|_| { media.seek(0); media.read_video(0) })
        .map_err(|_| String::from(tr("Không đọc được khung hình", "Could not read the frame")))?;
    let (w, h) = if info.turns % 2 == 1 { (frame.h, frame.w) } else { (frame.w, frame.h) };
    let pic = Pic { frame, since: 0, at: 0, until: 1, turns: info.turns, still: false };
    let mut quads = Vec::new();
    if let Some(q) = pic.put(&Pose { x: WHOLE / 2, y: WHOLE / 2, scale: 100, ..Pose::PLAIN }, &View::PLAIN.values(0), 0.0, 0.0, w as f32, h as f32) {
        quads.push(q);
    }
    let tex = platform::render(&quads, w, h, 0xFF00_0000);
    platform::release(frame.tex);
    let tex = tex.ok_or_else(|| String::from("render failed"))?;
    let px = platform::pixels(tex, w, h);
    platform::free_texture(tex);
    let px = px.ok_or_else(|| String::from("readback failed"))?;
    write_bmp(dst_bmp, w, h, &px)?;
    Ok((w, h))
}

#[derive(Clone, PartialEq)]
pub enum Outcome { Running, Done { path: String, w: u32, h: u32, duration: i64, audio: bool }, Cancelled, Failed(String) }
struct State { part: f32, cancel: bool, outcome: Outcome }

/// Reverses a video clip `[from..from+span]` (both video frames and 48 kHz stereo audio) into a smooth MP4 copy.
pub struct Reverse { shared: Arc<Mutex<State>>, thread: Option<JoinHandle<()>> }
impl Reverse {
    pub fn start(src: String, from_ticks: i64, span_ticks: i64, dst: String) -> Reverse {
        let shared = Arc::new(Mutex::new(State { part: 0.0, cancel: false, outcome: Outcome::Running }));
        let s = shared.clone();
        let thread = Some(thread::spawn(move || {
            let part = format!("{}.part", dst);
            let out = run_reverse(&src, from_ticks, span_ticks, &part, &s);
            let out = match out {
                Outcome::Done { w, h, duration, audio, .. } => match std::fs::rename(&part, &dst) {
                    Ok(()) => Outcome::Done { path: dst, w, h, duration, audio },
                    Err(e) => Outcome::Failed(e.to_string()),
                },
                other => { let _ = std::fs::remove_file(&part); other }
            };
            s.lock().unwrap().outcome = out;
            platform::wake();
        }));
        Reverse { shared, thread }
    }
    pub fn cancel(&self) { self.shared.lock().unwrap().cancel = true; }
    pub fn part(&self) -> f32 { self.shared.lock().unwrap().part }
    pub fn outcome(&self) -> Outcome { self.shared.lock().unwrap().outcome.clone() }
}
impl Drop for Reverse {
    fn drop(&mut self) {
        self.cancel();
        if let Some(t) = self.thread.take() { let _ = t.join(); }
    }
}

fn run_reverse(src: &str, from_ticks: i64, span_ticks: i64, part_path: &str, state: &Arc<Mutex<State>>) -> Outcome {
    let video = match Media::open(src, 1) { Ok(m) => m, Err(_) => return Outcome::Failed(String::from(tr("Không mở được video", "Could not open the video"))) };
    let info = video.info();
    let (w, h) = if info.turns % 2 == 1 { (info.h, info.w) } else { (info.w, info.h) };
    if w == 0 || h == 0 { return Outcome::Failed(String::from("no video")); }
    let fps = if info.fps_num > 0 && info.fps_den > 0 { ((info.fps_num as f64 / info.fps_den as f64).round() as u32).clamp(24, 60) } else { 30 };
    let start_100ns = to_100ns(from_ticks).max(0);
    let end_100ns = to_100ns(from_ticks + span_ticks).min(info.duration);
    if end_100ns <= start_100ns { return Outcome::Failed(String::from("empty range")); }
    let dur_100ns = end_100ns - start_100ns;
    let total_frames = ((dur_100ns * fps as i64 + SECOND - 1) / SECOND).max(1);

    // 1. Read and reverse stereo audio for [start_100ns..end_100ns] if present.
    let mut rev_audio: Vec<f32> = Vec::new();
    let has_audio = if let Ok(am) = Media::open(src, 2) {
        if am.seek(start_100ns) {
            let mut chunk = vec![0.0f32; 9600];
            let want_samples = ((dur_100ns * 48 + 5_000) / 10_000) as usize;
            let mut raw = Vec::with_capacity(want_samples * 2);
            while let Ok((n, pts)) = am.read_audio(&mut chunk) {
                if state.lock().unwrap().cancel { return Outcome::Cancelled; }
                let mut skipped = 0usize;
                if pts < start_100ns {
                    skipped = (((start_100ns - pts) * 48 + 5_000) / 10_000) as usize;
                }
                for i in skipped..n {
                    if raw.len() >= want_samples * 2 { break; }
                    raw.push(chunk[i * 2]);
                    raw.push(chunk[i * 2 + 1]);
                }
                if raw.len() >= want_samples * 2 || pts >= end_100ns { break; }
            }
            rev_audio.reserve(raw.len());
            for pair in raw.chunks_exact(2).rev() { rev_audio.push(pair[0]); rev_audio.push(pair[1]); }
            !rev_audio.is_empty()
        } else { false }
    } else { false };

    let bitrate = if w.min(h) >= 1080 { if fps > 30 { 18_000_000 } else { 12_000_000 } } else { 8_000_000 };
    if platform::export_begin(part_path, w, h, fps, bitrate).is_none() {
        return Outcome::Failed(platform::last_error());
    }

    // 2. Decode video backward in VRAM-budgeted chunks, rendering each decoded NV12 frame into a standalone BGRA
    //    texture and releasing the Media pool slot immediately (platform/media.cpp limits POOL = 8 held frames).
    //    A VecDeque tail window keeps at most `max_frames` textures and guarantees full coverage of VFR bursts.
    //    Sample by reversed source timestamp `t_src = end_100ns - t_out` so VFR videos keep exact duration & A/V sync.
    const VRAM_BUDGET: u64 = 256 * 1024 * 1024;
    let frame_bytes = (w as u64) * (h as u64) * 4;
    let max_frames = (VRAM_BUDGET / frame_bytes.max(1)).clamp(4, 90) as usize;
    let chunk_dur = (SECOND * max_frames as i64 / fps as i64).clamp(SECOND / 4, SECOND);
    let mut chunk_end = end_100ns;
    let mut out_idx = 0i64;
    let mut audio_pos = 0usize;
    let block = (48_000 / fps as i64) as usize;
    let mut audio_buf = vec![0.0f32; block * 2];
    let mut quads: Vec<Quad> = Vec::new();
    let mut failed = false;
    let mut cancelled = false;

    while chunk_end > start_100ns && out_idx < total_frames {
        if state.lock().unwrap().cancel { platform::export_abort(); return Outcome::Cancelled; }
        let chunk_start = (chunk_end - chunk_dur).max(start_100ns);
        let mut frames: VecDeque<Frame> = VecDeque::with_capacity(max_frames);
        let mut dropped = false;
        if video.seek(chunk_start) {
            while let Ok(f) = video.read_video(chunk_start) {
                if state.lock().unwrap().cancel {
                    platform::release(f.tex);
                    cancelled = true;
                    break;
                }
                if f.pts >= chunk_end { platform::release(f.tex); break; }
                quads.clear();
                let pic = Pic { frame: f, since: 0, at: 0, until: 1, turns: info.turns, still: false };
                if let Some(q) = pic.fit(0.0, 0.0, w as f32, h as f32) { quads.push(q); }
                let tex = platform::render(&quads, w, h, 0xFF00_0000);
                platform::release(f.tex);
                let Some(tex) = tex else { failed = true; break; };
                if frames.len() >= max_frames {
                    if let Some(old) = frames.pop_front() { platform::free_texture(old.tex); }
                    dropped = true;
                }
                frames.push_back(Frame { tex, pts: f.pts, dur: f.dur, w, h, tex_w: w, tex_h: h });
            }
        }
        if cancelled {
            for f in frames { platform::free_texture(f.tex); }
            platform::export_abort();
            return Outcome::Cancelled;
        }
        if failed {
            for f in frames { platform::free_texture(f.tex); }
            platform::export_abort();
            return Outcome::Failed(platform::last_error());
        }
        if frames.is_empty() && chunk_start > start_100ns {
            chunk_end = chunk_start;
            continue;
        }
        let window_start = if dropped {
            frames.front().map_or(chunk_start, |f| f.pts.max(start_100ns))
        } else {
            chunk_start
        };
        while out_idx < total_frames {
            let t = out_idx * SECOND / fps as i64;
            let t_src = end_100ns - t;
            if t_src < window_start && window_start > start_100ns { break; }
            let len = (out_idx + 1) * SECOND / fps as i64 - t;
            quads.clear();
            if let Some(f) = frames.iter().rev().find(|f| f.pts <= t_src).or_else(|| frames.front()) {
                let pic = Pic { frame: *f, since: 0, at: 0, until: 1, turns: 0, still: true };
                if let Some(q) = pic.fit(0.0, 0.0, w as f32, h as f32) { quads.push(q); }
            }
            if !platform::export_video(&quads, t, len) { failed = true; break; }
            for s in audio_buf.iter_mut() { *s = 0.0; }
            if has_audio {
                let avail = (rev_audio.len() / 2).saturating_sub(audio_pos).min(block);
                audio_buf[..avail * 2].copy_from_slice(&rev_audio[audio_pos * 2..(audio_pos + avail) * 2]);
                audio_pos += avail;
            }
            if !platform::export_audio(&audio_buf, block, t) { failed = true; break; }
            out_idx += 1;
        }
        for f in frames { platform::free_texture(f.tex); }
        if failed { platform::export_abort(); return Outcome::Failed(platform::last_error()); }
        chunk_end = window_start;
        state.lock().unwrap().part = (out_idx as f32 / total_frames as f32).clamp(0.0, 0.99);
        platform::wake();
    }
    if out_idx == 0 || !platform::export_finish() {
        platform::export_abort();
        return Outcome::Failed(platform::last_error());
    }
    Outcome::Done { path: String::new(), w, h, duration: from_100ns(out_idx * SECOND / fps as i64), audio: has_audio }
}
