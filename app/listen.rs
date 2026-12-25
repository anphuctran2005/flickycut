//! Speech to words. This runs in a process of its own, `rattleedit.exe --listen`, so that the half gigabyte it takes is
//! given back at the end. It is started in the folder with sherpa-onnx and its model, reads sound from its input
//! (mono, 48 kHz, f32), and writes a line for each word: `W start end word`, in ms, and `P ms` for how far it is.

use std::ffi::{c_char, c_void, CStr};
use std::io::{Read, Write};

const RATE: usize = 48_000;
/// 10 ms. Loudness is looked at in steps of this.
const STEP: usize = RATE / 100;
/// The sound is cut where it is quietest between these, in steps. Longer pieces take more memory.
const SHORT: usize = 800;
const LONG: usize = 1800;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn LoadLibraryExW(path: *const u16, file: *const c_void, flags: u32) -> *const c_void;
    fn GetProcAddress(library: *const c_void, name: *const c_char) -> *const c_void;
}

/// The parts of sherpa-onnx 2.0.4 that are used. `caption` checks that it is that version and no other.
struct Ear {
    ear: *const c_void,
    stream: unsafe extern "C" fn(*const c_void) -> *const c_void,
    accept: unsafe extern "C" fn(*const c_void, i32, *const f32, i32),
    decode: unsafe extern "C" fn(*const c_void, *const c_void),
    result: unsafe extern "C" fn(*const c_void) -> *const Heard,
    drop_result: unsafe extern "C" fn(*const Heard),
    drop_stream: unsafe extern "C" fn(*const c_void),
}
#[repr(C)]
struct Heard { text: *const c_char, times: *const f32, count: i32, tokens: *const c_char, all: *const *const c_char }

impl Ear {
    fn open() -> Option<Ear> {
        let path = std::env::current_dir().ok()?.join("sherpa-onnx-c-api.dll");
        let wide: Vec<u16> = std::os::windows::ffi::OsStrExt::encode_wide(path.as_os_str()).chain([0]).collect();
        // 8: its own folder comes first for what it needs, since Windows has another onnxruntime.dll.
        let library = unsafe { LoadLibraryExW(wide.as_ptr(), std::ptr::null(), 8) };
        if library.is_null() { return None; }
        let find = |name: &CStr| { let p = unsafe { GetProcAddress(library, name.as_ptr()) }; if p.is_null() { None } else { Some(p) } };
        // Its settings are 640 bytes, nearly all for other kinds of model and 0. The names are relative, as it doesn't
        // understand every letter that a folder may have.
        let mut set = [0u64; 80];
        let text = |s: &'static CStr| s.as_ptr() as u64;
        set[0] = 16_000 | 80 << 32; // what the model hears, and its bands
        set[1] = text(c"encoder-epoch-12-avg-8.int8.onnx");
        set[2] = text(c"decoder-epoch-12-avg-8.onnx");
        set[3] = text(c"joiner-epoch-12-avg-8.int8.onnx");
        set[13] = text(c"tokens.txt");
        set[14] = 1; // threads: more only make it slower
        set[15] = text(c"cpu");
        set[68] = text(c"greedy_search");
        unsafe {
            let create: unsafe extern "C" fn(*const u64) -> *const c_void = std::mem::transmute(find(c"SherpaOnnxCreateOfflineRecognizer")?);
            let ear = create(set.as_ptr());
            if ear.is_null() { return None; }
            Some(Ear {
                ear, stream: std::mem::transmute(find(c"SherpaOnnxCreateOfflineStream")?), accept: std::mem::transmute(find(c"SherpaOnnxAcceptWaveformOffline")?),
                decode: std::mem::transmute(find(c"SherpaOnnxDecodeOfflineStream")?), result: std::mem::transmute(find(c"SherpaOnnxGetOfflineStreamResult")?),
                drop_result: std::mem::transmute(find(c"SherpaOnnxDestroyOfflineRecognizerResult")?), drop_stream: std::mem::transmute(find(c"SherpaOnnxDestroyOfflineStream")?),
            })
        }
    }
    /// The words, each with a time that is somewhere in it, in steps.
    fn hear(&self, sound: &[f32]) -> Vec<(usize, String)> {
        let mut words: Vec<(usize, String)> = Vec::new();
        unsafe {
            let stream = (self.stream)(self.ear);
            (self.accept)(stream, RATE as i32, sound.as_ptr(), sound.len() as i32);
            (self.decode)(self.ear, stream);
            let r = (self.result)(stream);
            if !r.is_null() {
                if !(*r).times.is_null() && !(*r).all.is_null() {
                    for i in 0..(*r).count as usize {
                        let part = CStr::from_ptr(*(*r).all.add(i)).to_string_lossy();
                        let word = part.trim_start_matches([' ', '\u{2581}']);
                        if word.len() < part.len() || words.is_empty() { words.push(((*(*r).times.add(i) * 100.0) as usize, String::new())); }
                        if let Some(w) = words.last_mut() { w.1.push_str(word); }
                    }
                }
                (self.drop_result)(r);
            }
            (self.drop_stream)(stream);
        }
        words.retain(|w| !w.1.is_empty());
        words
    }
}

/// How loud each step is.
fn loudness(sound: &[f32]) -> Vec<f32> { sound.chunks(STEP).map(|c| (c.iter().map(|x| x * x).sum::<f32>() / c.len() as f32).sqrt()).collect() }
fn quietest(loud: &[f32], from: usize, to: usize) -> usize {
    let mut best = from;
    for i in from..to { if loud[i] < loud[best] { best = i; } }
    best
}
/// From where to where each word is, in steps. A word's own time is near its middle, and that of the first is always 0.
fn spans(times: &Vec<usize>, loud: &Vec<f32>) -> Vec<(usize, usize)> {
    let n = loud.len();
    let mut sorted = loud.clone();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let quiet = sorted[n * 9 / 10] * 0.1;
    let first = loud.iter().position(|x| *x > quiet).unwrap_or(0);
    let mut starts: Vec<usize> = Vec::new();
    for (i, t) in times.iter().enumerate() {
        let t = (*t).min(n - 1);
        starts.push(if i > 0 {
            // After a pause of 100 ms, where the sound comes back; else where it is quietest just before.
            let from = (times[i - 1] + 5).min(t);
            let pause = (from + 10..t + 1).rev().find(|e| loud[e - 10..*e].iter().all(|x| *x <= quiet));
            match pause { Some(e) if t - e < 100 => e, _ => quietest(loud, t.saturating_sub(30).max(from), t + 1) }
        }
            // Over music nothing is quiet, and the first word would begin long before it is said.
            else if times.len() > 1 { first.max(times[1].saturating_sub(150)).min(times[1].min(n - 1)) } else { first });
    }
    let mut all = Vec::new();
    for i in 0..times.len() {
        let next = if i + 1 < times.len() { starts[i + 1].max(starts[i]) } else { n };
        let mut end = times[i].max(starts[i]).min(next);
        // It ends with the first 150 ms of quiet, or 0.8 s later.
        let limit = (end + 80).min(next);
        while end < limit && loud[end..(end + 15).min(n)].iter().any(|x| *x > quiet) { end += 1; }
        all.push((starts[i], end));
    }
    all
}

pub fn run() -> i32 {
    let ear = match Ear::open() { Some(e) => e, None => return 2 };
    let (mut input, mut out) = (std::io::stdin().lock(), std::io::stdout().lock());
    let mut bytes = vec![0u8; RATE * 4];
    let mut sound: Vec<f32> = Vec::new();
    let (mut before, mut ended) = (0usize, false);
    while !ended || !sound.is_empty() {
        while !ended && sound.len() < LONG * STEP {
            let mut n = 0;
            while n < bytes.len() { match input.read(&mut bytes[n..]) { Ok(0) => { ended = true; break; } Ok(k) => n += k, Err(_) => return 3 } }
            sound.extend(bytes[..n].chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])));
        }
        if sound.is_empty() { break; }
        let loud = loudness(&sound);
        let cut = if loud.len() <= LONG { loud.len() } else {
            // Quiet for 200 ms around it.
            let wide: Vec<f32> = (0..LONG).map(|i| loud[i.saturating_sub(10)..(i + 10).min(LONG)].iter().sum()).collect();
            quietest(&wide, SHORT, LONG)
        };
        let size = (cut * STEP).min(sound.len());
        let loud = &loud[..cut].to_vec();
        if loud.iter().any(|x| *x > 0.003) {
            let mut piece = sound[..size].to_vec();
            piece.resize(size + RATE * 3 / 10, 0.0); // or the last word may get lost
            let words = ear.hear(&piece);
            let times: Vec<usize> = words.iter().map(|w| w.0).collect();
            for (w, (a, b)) in words.iter().zip(spans(&times, loud)) {
                if writeln!(out, "W {} {} {}", (before + a) * 10, (before + b) * 10, w.1).is_err() { return 3; }
            }
        }
        before += cut;
        sound.drain(..size);
        if writeln!(out, "P {}", before * 10).is_err() || out.flush().is_err() { return 3; }
    }
    0
}
