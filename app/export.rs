//! Writes the timeline to MP4, M4A, WAV, or MP3 on a thread of its own, from the same pictures and sound that playing uses.

use crate::mixer::Mixer;
use crate::lang::tr;
use crate::platform;
use crate::platform::{ExportSpec, Quad};
use crate::player::{drop_pic, SECOND};
use crate::sequence::{duration, Caption, Music, Pic, Plan, Segment, RUNS};
use crate::source::Source;
use crate::timeline::{from_100ns, SOUNDS};
use crate::title::Titles;
use std::fs::File;
use std::io::{Seek, SeekFrom, Write};
use std::sync::{Arc, Mutex};
use std::thread;
use std::thread::JoinHandle;
use std::time::Instant;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum VideoCodec { H264, Hevc }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AudioFormat { M4a, Wav, Mp3 }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ExportMode { Video(VideoCodec), AudioOnly(AudioFormat) }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ExportOpts {
    /// Custom video bitrate in bps. `0` = automatic default for resolution, fps, and codec.
    pub bitrate: u32,
    pub mode: ExportMode,
}
impl ExportOpts {
    pub const DEFAULT: ExportOpts = ExportOpts { bitrate: 0, mode: ExportMode::Video(VideoCodec::H264) };
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Size { pub w: u32, pub h: u32, pub fps: u32 }
impl Size {
    pub fn effective_bitrate(self, opts: ExportOpts) -> u32 {
        let codec = match opts.mode {
            ExportMode::AudioOnly(_) => return 0,
            ExportMode::Video(c) => c,
        };
        if opts.bitrate > 0 { return opts.bitrate; }
        let short = self.w.min(self.h);
        let high_fps = self.fps > 30;
        if short >= 2160 {
            match codec {
                VideoCodec::Hevc => if high_fps { 50_000_000 } else { 35_000_000 },
                VideoCodec::H264 => if high_fps { 60_000_000 } else { 40_000_000 },
            }
        } else if short >= 1080 {
            if high_fps { 18_000_000 } else { 12_000_000 }
        } else {
            if high_fps { 9_000_000 } else { 6_000_000 }
        }
    }
    pub fn audio_bitrate(self, opts: ExportOpts) -> u32 {
        match opts.mode {
            ExportMode::AudioOnly(AudioFormat::Wav) => 1_536_000,
            _ => 192_000,
        }
    }
    pub fn estimated_bytes(self, opts: ExportOpts, dur_100ns: i64) -> u64 {
        if dur_100ns <= 0 { return 0; }
        let total_bps = self.effective_bitrate(opts) as u128 + self.audio_bitrate(opts) as u128;
        (total_bps * dur_100ns as u128 / (8 * SECOND as u128)) as u64
    }
}

/// Builds a 44-byte RIFF/WAVE header for 48 kHz stereo signed 16-bit PCM (`pcm_s16le`).
pub fn wav_header(data_bytes: u32) -> [u8; 44] {
    let sample_rate: u32 = 48_000;
    let channels: u16 = 2;
    let bits_per_sample: u16 = 16;
    let block_align: u16 = channels * (bits_per_sample / 8);
    let byte_rate: u32 = sample_rate * block_align as u32;
    let mut h = [0u8; 44];
    h[0..4].copy_from_slice(b"RIFF");
    h[4..8].copy_from_slice(&36u32.saturating_add(data_bytes).to_le_bytes());
    h[8..12].copy_from_slice(b"WAVE");
    h[12..16].copy_from_slice(b"fmt ");
    h[16..20].copy_from_slice(&16u32.to_le_bytes());
    h[20..22].copy_from_slice(&1u16.to_le_bytes());
    h[22..24].copy_from_slice(&channels.to_le_bytes());
    h[24..28].copy_from_slice(&sample_rate.to_le_bytes());
    h[28..32].copy_from_slice(&byte_rate.to_le_bytes());
    h[32..34].copy_from_slice(&block_align.to_le_bytes());
    h[34..36].copy_from_slice(&bits_per_sample.to_le_bytes());
    h[36..40].copy_from_slice(b"data");
    h[40..44].copy_from_slice(&data_bytes.to_le_bytes());
    h
}

#[derive(Clone, PartialEq)]
pub enum Outcome { Running, Done, Cancelled, Failed(String) }
struct Progress {
    done: i64,
    total: i64,
    cancel: bool,
    hardware: bool,
    outcome: Outcome,
    started: Instant,
    elapsed_ms: u64,
    eta_ms: Option<u64>,
    codec_fallback: bool,
    out_path: String,
}

pub struct Export { progress: Arc<Mutex<Progress>>, thread: Option<JoinHandle<()>> }
impl Export {
    pub fn start(all: Plan, music: Music, captions: Vec<Caption>, path: &str, size: Size) -> Export {
        Export::start_pro(all, music, captions, path, size, ExportOpts::DEFAULT)
    }
    /// The same, with that many layers decoded by the processor.
    pub fn start_with(all: Plan, music: Music, captions: Vec<Caption>, path: &str, size: Size, cpu: usize) -> Export {
        Export::start_pro_with(all, music, captions, path, size, ExportOpts::DEFAULT, cpu)
    }
    /// Starts an export with explicit codec, bitrate, or audio-only format options.
    pub fn start_pro(all: Plan, music: Music, captions: Vec<Caption>, path: &str, size: Size, opts: ExportOpts) -> Export {
        let threads = match thread::available_parallelism() { Ok(n) => n.get(), Err(_) => 1 };
        Export::start_pro_with(all, music, captions, path, size, opts, helpers(threads, platform::memory().free))
    }
    /// The same, with that many layers decoded by the processor.
    pub fn start_pro_with(all: Plan, music: Music, captions: Vec<Caption>, path: &str, size: Size, opts: ExportOpts, cpu: usize) -> Export {
        let out_path = String::from(path);
        let progress = Arc::new(Mutex::new(Progress {
            done: 0,
            total: 1,
            cancel: false,
            hardware: true,
            outcome: Outcome::Running,
            started: Instant::now(),
            elapsed_ms: 0,
            eta_ms: None,
            codec_fallback: false,
            out_path: out_path.clone(),
        }));
        let p = progress.clone();
        let thread = Some(thread::spawn(move || {
            let part = format!("{}.part", out_path);
            let music = music.map(Arc::new);
            let mut outcome = match opts.mode {
                ExportMode::AudioOnly(AudioFormat::Wav) => write_wav(&all, music, &part, &p),
                ExportMode::AudioOnly(fmt) => write_audio_platform(&all, music, &part, size, opts, fmt, &p),
                ExportMode::Video(codec) => write_video(all, music, &captions, &part, size, opts, codec, cpu, &p),
            };
            if outcome == Outcome::Done {
                if let Err(e) = std::fs::rename(&part, &out_path) {
                    outcome = Outcome::Failed(format!("{}: {}", tr("Không ghi được file", "Could not write the file"), e));
                }
            }
            if outcome != Outcome::Done { let _ = std::fs::remove_file(&part); }
            let mut st = p.lock().unwrap();
            st.elapsed_ms = st.started.elapsed().as_millis() as u64;
            if outcome == Outcome::Done { st.eta_ms = Some(0); }
            st.outcome = outcome;
            drop(st);
            platform::wake();
        }));
        Export { progress, thread }
    }
    pub fn cancel(&self) { self.progress.lock().unwrap().cancel = true; }
    pub fn part(&self) -> f32 { let p = self.progress.lock().unwrap(); p.done as f32 / p.total as f32 }
    pub fn hardware(&self) -> bool { self.progress.lock().unwrap().hardware }
    pub fn outcome(&self) -> Outcome { self.progress.lock().unwrap().outcome.clone() }
    pub fn elapsed_ms(&self) -> u64 {
        let p = self.progress.lock().unwrap();
        if p.outcome == Outcome::Running { p.started.elapsed().as_millis() as u64 } else { p.elapsed_ms }
    }
    pub fn eta_ms(&self) -> Option<u64> { self.progress.lock().unwrap().eta_ms }
    pub fn codec_fallback(&self) -> bool { self.progress.lock().unwrap().codec_fallback }
    pub fn out_path(&self) -> String { self.progress.lock().unwrap().out_path.clone() }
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

fn update_eta(ema_ms: &mut Option<f64>, unit_ms: f64, done: i64, total: i64) -> Option<u64> {
    const ALPHA: f64 = 2.0 / 13.0; // EMA over ~12 recent units
    let avg = match *ema_ms {
        Some(prev) => prev * (1.0 - ALPHA) + unit_ms * ALPHA,
        None => unit_ms,
    };
    *ema_ms = Some(avg);
    let left = total - done;
    if left <= 0 { Some(0) } else { Some((avg * left as f64).round() as u64) }
}

fn write_wav(all: &Plan, music: [Arc<Vec<Segment>>; SOUNDS], part: &str, progress: &Arc<Mutex<Progress>>) -> Outcome {
    let dur = duration(&all.runs[0]);
    let total_samples = ((dur as i128 * 48_000 + SECOND as i128 - 1) / SECOND as i128).max(0) as u64;
    let total_bytes = total_samples.saturating_mul(4);
    if total_bytes > (u32::MAX - 36) as u64 {
        return Outcome::Failed(String::from(tr("File WAV vượt quá giới hạn 4 GB", "WAV file exceeds the 4 GB limit")));
    }
    let chunk_frames = 960usize; // 20 ms at 48 kHz
    let total_chunks = ((total_samples + chunk_frames as u64 - 1) / chunk_frames as u64).max(1) as i64;
    {
        let mut p = progress.lock().unwrap();
        p.total = total_chunks;
        p.hardware = false;
    }
    let mut file = match File::create(part) {
        Ok(f) => f,
        Err(e) => return Outcome::Failed(format!("{}: {}", tr("Không ghi được file", "Could not write the file"), e)),
    };
    if let Err(e) = file.write_all(&wav_header(0)) {
        return Outcome::Failed(format!("{}: {}", tr("Không ghi được file", "Could not write the file"), e));
    }
    let mut mixer = Mixer::new();
    mixer.start(all, music, 0);
    let mut sound = vec![0.0f32; chunk_frames * 2];
    let mut pcm = Vec::<u8>::with_capacity(chunk_frames * 4);
    let mut written_samples = 0u64;
    let mut chunk_idx = 0i64;
    let mut ema_ms = None;
    let mut outcome = Outcome::Done;

    while written_samples < total_samples {
        let t0 = Instant::now();
        let n = (chunk_frames as u64).min(total_samples - written_samples) as usize;
        mixer.fill(&mut sound, n);
        pcm.clear();
        for &s in &sound[..n * 2] {
            let v = (s.clamp(-1.0, 1.0) * 32767.0).round() as i16;
            pcm.extend_from_slice(&v.to_le_bytes());
        }
        if let Err(e) = file.write_all(&pcm) {
            outcome = Outcome::Failed(format!("{}: {}", tr("Không ghi được file", "Could not write the file"), e));
            break;
        }
        written_samples += n as u64;
        chunk_idx += 1;
        let unit_ms = t0.elapsed().as_secs_f64() * 1000.0;
        let mut p = progress.lock().unwrap();
        p.done = chunk_idx;
        p.elapsed_ms = p.started.elapsed().as_millis() as u64;
        p.eta_ms = update_eta(&mut ema_ms, unit_ms, chunk_idx, total_chunks);
        if p.cancel { outcome = Outcome::Cancelled; break; }
        drop(p);
        if chunk_idx % 8 == 0 { platform::wake(); }
    }

    if outcome == Outcome::Done {
        let data_bytes = (written_samples * 4) as u32;
        if let Err(e) = file.seek(SeekFrom::Start(0)).and_then(|_| file.write_all(&wav_header(data_bytes))).and_then(|_| file.sync_all()) {
            outcome = Outcome::Failed(format!("{}: {}", tr("Không ghi được file", "Could not write the file"), e));
        }
    }
    outcome
}

fn write_audio_platform(all: &Plan, music: [Arc<Vec<Segment>>; SOUNDS], part: &str, size: Size, opts: ExportOpts, fmt: AudioFormat, progress: &Arc<Mutex<Progress>>) -> Outcome {
    let dur = duration(&all.runs[0]);
    let total_samples = ((dur as i128 * 48_000 + SECOND as i128 - 1) / SECOND as i128).max(0) as u64;
    let chunk_frames = 960usize; // 20 ms at 48 kHz
    let total_chunks = ((total_samples + chunk_frames as u64 - 1) / chunk_frames as u64).max(1) as i64;
    progress.lock().unwrap().total = total_chunks;
    let spec = ExportSpec {
        w: 0,
        h: 0,
        fps: size.fps,
        bitrate: 0,
        codec: 0,
        format: match fmt {
            AudioFormat::M4a => platform::EXPORT_M4A,
            AudioFormat::Mp3 => platform::EXPORT_MP3,
            AudioFormat::Wav => platform::EXPORT_WAV,
        },
        audio_bitrate: size.audio_bitrate(opts),
        keys: 0,
    };
    let hardware = match platform::export_begin_ex(part, &spec) {
        Ok(h) => h,
        Err(e) => return Outcome::Failed(e),
    };
    progress.lock().unwrap().hardware = hardware;
    let mut mixer = Mixer::new();
    mixer.start(all, music, 0);
    let mut sound = vec![0.0f32; chunk_frames * 2];
    let mut written_samples = 0u64;
    let mut chunk_idx = 0i64;
    let mut ema_ms = None;
    let mut outcome = Outcome::Done;

    while written_samples < total_samples {
        let t0 = Instant::now();
        let n = (chunk_frames as u64).min(total_samples - written_samples) as usize;
        mixer.fill(&mut sound, n);
        let time = written_samples as i64 * 10_000 / 48;
        if !platform::export_audio(&sound, n, time) {
            outcome = Outcome::Failed(platform::last_error());
            break;
        }
        written_samples += n as u64;
        chunk_idx += 1;
        let unit_ms = t0.elapsed().as_secs_f64() * 1000.0;
        let mut p = progress.lock().unwrap();
        p.done = chunk_idx;
        p.elapsed_ms = p.started.elapsed().as_millis() as u64;
        p.eta_ms = update_eta(&mut ema_ms, unit_ms, chunk_idx, total_chunks);
        if p.cancel { outcome = Outcome::Cancelled; break; }
        drop(p);
        if chunk_idx % 8 == 0 { platform::wake(); }
    }

    if outcome == Outcome::Done {
        if !platform::export_finish() { outcome = Outcome::Failed(platform::last_error()); }
    } else { platform::export_abort(); }
    outcome
}

fn write_video(all: Plan, music: [Arc<Vec<Segment>>; SOUNDS], captions: &Vec<Caption>, part: &str, size: Size, opts: ExportOpts, requested: VideoCodec, cpu: usize, progress: &Arc<Mutex<Progress>>) -> Outcome {
    let fps = size.fps as i64;
    let total = (duration(&all.runs[0]) * fps + SECOND - 1) / SECOND;
    let total_clamped = if total > 0 { total } else { 1 };
    let (codec, fallback) = if requested == VideoCodec::Hevc {
        let caps = platform::export_caps();
        if caps & (platform::CAP_HEVC_HW | platform::CAP_HEVC_SW) != 0 {
            (VideoCodec::Hevc, false)
        } else {
            (VideoCodec::H264, true)
        }
    } else {
        (VideoCodec::H264, false)
    };
    let effective_opts = ExportOpts { bitrate: opts.bitrate, mode: ExportMode::Video(codec) };
    {
        let mut p = progress.lock().unwrap();
        p.total = total_clamped;
        p.codec_fallback = fallback;
    }
    let spec = ExportSpec {
        w: size.w,
        h: size.h,
        fps: size.fps,
        bitrate: size.effective_bitrate(effective_opts),
        codec: match codec { VideoCodec::H264 => platform::CODEC_H264, VideoCodec::Hevc => platform::CODEC_HEVC },
        format: platform::EXPORT_MP4,
        audio_bitrate: size.audio_bitrate(effective_opts),
        keys: 0,
    };
    let hardware = match platform::export_begin_ex(part, &spec) {
        Ok(h) => h,
        Err(e) => return Outcome::Failed(e),
    };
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
    let mut ema_ms = None;
    let mut outcome = Outcome::Done;
    for i in 0..total {
        let t0 = Instant::now();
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
        let unit_ms = t0.elapsed().as_secs_f64() * 1000.0;
        let mut p = progress.lock().unwrap();
        p.done = i + 1;
        p.elapsed_ms = p.started.elapsed().as_millis() as u64;
        p.eta_ms = update_eta(&mut ema_ms, unit_ms, i + 1, total_clamped);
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
