//! Captions from what is said: fetches what that takes the first time, then gives the sound of the timeline to a
//! process that listens (`listen`), and collects the words. All of it is on a thread of its own.

use crate::lang::tr;
use crate::mixer::Mixer;
use crate::platform;
use crate::sequence::{Plan, Segment};
use crate::timeline::{to_samples, TICKS};
use crate::words::Word;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::thread::JoinHandle;
use std::time::Duration;

/// What is fetched: an archive, its size, its SHA-256, how many folders to leave out, and the files that are needed.
/// Both are Apache-2.0. `listen` relies on these very versions.
const PARTS: [(&str, u64, &str, &str, &[&str]); 2] = [
    ("https://github.com/k2-fsa/sherpa-onnx/releases/download/v2.0.4/sherpa-onnx-v2.0.4-win-x64-shared-MT-MinSizeRel-lib.tar.bz2", 7_360_023,
        "dc8e8538f9687a0339898f9221c7d38c75d30295ca338bdc7ce3eec0225b55e5", "2", &["*/onnxruntime.dll", "*/sherpa-onnx-c-api.dll"]),
    ("https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-zipformer-vi-int8-2025-04-20.tar.bz2", 60_181_038,
        "48d0fdc9b3515eb9b00c4dfec2883207ee5ebe5c95b1959e7afce87fc3391938", "1", &["*.onnx", "*/tokens.txt"]),
];
/// In MB.
pub const SIZE: u32 = 68;
const NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, PartialEq)]
pub enum Outcome { Running, Done(Vec<Word>), Cancelled, Failed(String) }
struct State { fetching: bool, part: f32, cancel: bool, child: Option<Child>, outcome: Outcome }
type Shared = Arc<Mutex<State>>;

pub struct Captions { shared: Shared, thread: Option<JoinHandle<()>> }
impl Captions {
    /// `folder` is RattleEdit's own; `length` is that of the timeline, in ticks.
    pub fn start(folder: &str, all: Plan, music: Vec<Segment>, length: i64) -> Captions {
        let shared = Arc::new(Mutex::new(State { fetching: !there(folder), part: 0.0, cancel: false, child: None, outcome: Outcome::Running }));
        let (s, folder) = (shared.clone(), String::from(folder));
        let thread = Some(thread::spawn(move || {
            let r = if there(&folder) { Ok(()) } else { fetch(&s, &folder) };
            let r = match r { Ok(()) => listen(&s, &folder, all, music, length), Err(e) => Err(e) };
            let mut s = s.lock().unwrap();
            s.outcome = match r { _ if s.cancel => Outcome::Cancelled, Ok(words) => Outcome::Done(words), Err(e) => Outcome::Failed(e) };
            drop(s);
            platform::wake();
        }));
        Captions { shared, thread }
    }
    pub fn cancel(&self) {
        let mut s = self.shared.lock().unwrap();
        s.cancel = true;
        if let Some(c) = &mut s.child { let _ = c.kill(); }
    }
    /// Whether it is still fetching, and how much is done.
    pub fn part(&self) -> (bool, f32) { let s = self.shared.lock().unwrap(); (s.fetching, s.part) }
    pub fn outcome(&self) -> Outcome { self.shared.lock().unwrap().outcome.clone() }
}
impl Drop for Captions {
    fn drop(&mut self) {
        self.cancel();
        if let Some(t) = self.thread.take() { let _ = t.join(); }
    }
}

fn home(folder: &str) -> String { format!("{}\\captions\\vi-1", folder) }
/// Whether it was fetched before.
pub fn there(folder: &str) -> bool { std::fs::metadata(home(folder)).is_ok() }

fn told(shared: &Shared, part: f32) { shared.lock().unwrap().part = part; platform::wake(); }

/// Runs one of Windows' own programs in `folder`, with names from there only, since not all of them understand every
/// letter that a folder may have. Returns what it wrote.
fn tool(shared: &Shared, folder: &str, name: &str, args: &[&str], mut each: impl FnMut()) -> Result<String, String> {
    let root = std::env::var("SystemRoot").unwrap_or(String::from("C:\\Windows"));
    let failed = |e: String| format!("{}: {}", name, e.trim());
    let mut child = Command::new(format!("{}\\System32\\{}", root, name)).args(args).current_dir(folder).creation_flags(NO_WINDOW)
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| failed(e.to_string()))?;
    loop {
        if shared.lock().unwrap().cancel { let _ = child.kill(); let _ = child.wait(); return Err(String::new()); }
        match child.try_wait() { Ok(Some(_)) => break, Ok(None) => {} Err(e) => return Err(failed(e.to_string())) }
        each();
        thread::sleep(Duration::from_millis(100));
    }
    let out = child.wait_with_output().map_err(|e| failed(e.to_string()))?;
    if out.status.success() { Ok(String::from_utf8_lossy(&out.stdout).into_owned()) } else { Err(failed(String::from_utf8_lossy(&out.stderr).into_owned())) }
}
/// Everything goes into a folder on the side, which gets its name when all of it is there and is what it should be.
fn fetch(shared: &Shared, folder: &str) -> Result<(), String> {
    let new = format!("{}\\captions\\new", folder);
    let _ = std::fs::remove_dir_all(&new);
    std::fs::create_dir_all(&new).map_err(|e| e.to_string())?;
    let r = fetch_into(shared, &new).and_then(|_| std::fs::rename(&new, home(folder)).map_err(|e| e.to_string()));
    if r.is_err() { let _ = std::fs::remove_dir_all(&new); }
    r
}
fn fetch_into(shared: &Shared, new: &str) -> Result<(), String> {
    let total: u64 = PARTS.iter().map(|p| p.1).sum();
    let mut before = 0;
    let file = format!("{}\\part.tar.bz2", new);
    for (url, size, sum, leave, names) in PARTS {
        tool(shared, new, "curl.exe", &["-sSfL", "--proto", "=https", "--retry", "3", "--connect-timeout", "20", "-o", "part.tar.bz2", url], || {
            let have = match std::fs::metadata(&file) { Ok(m) => m.len(), Err(_) => 0 };
            told(shared, (before + have) as f32 / total as f32);
        })?;
        let said = tool(shared, new, "certutil.exe", &["-hashfile", "part.tar.bz2", "SHA256"], || {})?;
        if !said.lines().any(|l| l.trim() == sum) { return Err(String::from(tr("File tải về không đúng. Hãy thử lại", "What was downloaded is not what it should be. Please try again"))); }
        let leave = format!("--strip-components={}", leave);
        let mut args = vec!["-xf", "part.tar.bz2", leave.as_str()];
        args.extend(names);
        tool(shared, new, "tar.exe", &args, || {})?;
        std::fs::remove_file(&file).map_err(|e| e.to_string())?;
        before += size;
    }
    Ok(())
}

fn listen(shared: &Shared, folder: &str, all: Plan, music: Vec<Segment>, length: i64) -> Result<Vec<Word>, String> {
    { let mut s = shared.lock().unwrap(); s.fetching = false; s.part = 0.0; }
    let broken = || String::from(tr("Phần nhận dạng giọng nói không chạy được", "The speech recognition did not run"));
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut child = Command::new(me).arg("--listen").current_dir(home(folder)).creation_flags(NO_WINDOW)
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
    let (input, output) = (child.stdin.take(), child.stdout.take());
    {
        let mut s = shared.lock().unwrap();
        if s.cancel { let _ = child.kill(); }
        s.child = Some(child);
    }
    let (mut input, output) = match (input, output) { (Some(i), Some(o)) => (i, o), _ => return Err(broken()) };
    let s = shared.clone();
    let reader = thread::spawn(move || read(&s, output, length));
    let mut mixer = Mixer::new();
    mixer.start(&all, Arc::new(music), 0);
    let total = to_samples(length);
    let (mut sound, mut bytes, mut done) = (vec![0.0f32; 9600], Vec::new(), 0i64);
    while done < total {
        mixer.fill(&mut sound, 4800);
        bytes.clear();
        for i in 0..4800.min((total - done) as usize) { bytes.extend_from_slice(&((sound[i * 2] + sound[i * 2 + 1]) / 2.0).to_le_bytes()); }
        // It fails if the other process is gone, which its exit code tells.
        if input.write_all(&bytes).is_err() { break; }
        done += 4800;
    }
    drop(input);
    let words = reader.join().unwrap_or(Vec::new());
    let child = shared.lock().unwrap().child.take();
    match child { Some(mut c) => match c.wait() { Ok(code) if code.success() => Ok(words), _ => Err(broken()) }, None => Err(broken()) }
}
fn read(shared: &Shared, output: impl Read, length: i64) -> Vec<Word> {
    let mut words = Vec::new();
    for line in BufReader::new(output).lines() {
        let line = match line { Ok(l) => l, Err(_) => break };
        let mut parts = line.splitn(4, ' ');
        let kind = parts.next();
        let mut time = || match parts.next() { Some(t) => (t.parse::<i64>().unwrap_or(0) * (TICKS / 1000)).min(length), None => 0 };
        if kind == Some("P") { told(shared, time() as f32 / length as f32); }
        if kind == Some("W") {
            let (start, end) = (time(), time());
            if let Some(t) = parts.next() { words.push(Word { start, end, text: String::from(t) }); }
        }
    }
    words
}
