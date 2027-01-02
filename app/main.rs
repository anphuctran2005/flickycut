#![windows_subsystem = "windows"] // no console window
//! FlickyCut. This thread handles events and draws; `player`, `loader` and `export` have threads of their own.

mod beats;
mod cache;
mod canvas;
mod caption;
mod compound;
mod editor;
mod export;
mod fonts;
mod json;
mod lang;
mod light;
mod listen;
mod loader;
mod loudness;
mod lut;
mod markers;
mod mixer;
mod motion;
mod mp3;
mod mp4;
mod platform;
mod player;
mod project;
mod queue;
mod ramp;
mod recent;
mod reverse;
mod scopes;
mod sequence;
mod silence;
mod source;
mod srt;
mod stabilize;
mod stickers;
mod stretch;
mod timeline;
mod title;
mod track;
mod words;

use editor::Editor;
use platform::{Drawn, Event, Memory};
use player::SECOND;
use std::time::{Duration, Instant};

/// For measuring: --bench SECONDS plays, --seek-bench COUNT seeks, --idle SECONDS waits, --export FILE exports, each once
/// the files are loaded, and then the program ends. --lose KIND, with --bench, is a test: after 2 s see `platform::test_lose`.
struct Options { files: Vec<String>, bench: u64, seeks: u32, adapter: u32, idle: u64, export: Option<String>, lose: u32 }

fn options() -> Options {
    let mut o = Options { files: Vec::new(), bench: 0, seeks: 0, adapter: 0, idle: 0, export: None, lose: 0 };
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        if a == "--bench" { o.bench = number(args.next()); }
        else if a == "--seek-bench" { o.seeks = number(args.next()) as u32; }
        else if a == "--adapter" { o.adapter = number(args.next()) as u32; }
        else if a == "--idle" { o.idle = number(args.next()); }
        else if a == "--lose" { o.lose = number(args.next()) as u32; }
        else if a == "--export" { o.export = args.next(); }
        else { o.files.push(a); }
    }
    o
}
fn number(text: Option<String>) -> u64 { match text { Some(t) => t.parse::<u64>().unwrap_or(0), None => 0 } }

fn install_panic_hook() {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let dir = format!("{}\\FlickyCut\\logs", local);
            if std::fs::create_dir_all(&dir).is_ok() {
                let path = format!("{}\\crash.log", dir);
                if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
                    use std::io::Write;
                    let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
                    let thread = std::thread::current();
                    let name = thread.name().unwrap_or("unnamed");
                    let loc = match info.location() {
                        Some(l) => format!("{}:{}:{}", l.file(), l.line(), l.column()),
                        None => String::from("unknown"),
                    };
                    let msg = if let Some(s) = info.payload().downcast_ref::<&str>() {
                        *s
                    } else if let Some(s) = info.payload().downcast_ref::<String>() {
                        s.as_str()
                    } else {
                        "non-string payload"
                    };
                    let _ = writeln!(f, "[{}] thread={} panic at {}: {}", ts, name, loc, msg);
                }
            }
        }
        prev(info);
    }));
}

fn main() {
    install_panic_hook();
    let started = Instant::now();
    if std::env::args().nth(1).as_deref() == Some("--listen") { std::process::exit(listen::run()); }
    let o = options();
    if !platform::version_ok() {
        println!("error: fc_platform.dll is of another version");
        std::process::exit(1);
    }
    if !platform::init(1280, 800, o.adapter, true) {
        println!("error: {}", platform::last_error());
        std::process::exit(1);
    }
    let code = run(&o, started);
    platform::shutdown();
    std::process::exit(code);
}

fn run(o: &Options, started: Instant) -> i32 {
    let measuring = o.bench > 0 || o.seeks > 0 || o.idle > 0 || o.export.is_some();
    let mut e = Editor::new();
    if measuring { e.measure(); }
    if measuring || !o.files.is_empty() { e.start_editor(); }
    e.frame();
    platform::draw(&e.canvas.quads, canvas::BACK, false);
    println!("adapter: {}", platform::adapter_name());
    println!("first frame drawn after {} ms", started.elapsed().as_millis());
    // Before any file is opened: what is done from then on is saved over what waits there.
    if !measuring { e.offer_recovery(); }
    e.add_files(o.files.clone(), None, 0);
    let mut events: Vec<Event> = Vec::new();
    if measuring {
        while e.loading() || !e.player.settled() {
            platform::wait_events(&mut events, 5);
            e.tick();
            e.player.advance(false);
            if started.elapsed().as_secs() > 30 { println!("error: loading did not end"); return 1; }
        }
        println!("loaded after {} ms", started.elapsed().as_millis());
        report_memory("loaded");
        if o.seeks > 0 { return seek_bench(&mut e, o.seeks); }
        if o.bench > 0 { e.player.toggle(); }
        if let Some(p) = &o.export { e.export_to(p); }
    }

    let begin = Instant::now();
    let mut next_report = 5u64;
    let mut dirty = true;
    let mut awake = false;
    let mut hidden = false;
    // For --bench: what the present second was like, printed only if it skipped a frame.
    let (mut second, mut skipped_before, mut draws, mut refused, mut worst_draw, mut worst_loop) = (0u64, 0u64, 0u32, 0u32, 0u64, 0u64);
    let mut loop_start = Instant::now();
    let mut lose = o.lose;
    let mut rushed = false;
    loop {
        let playing = e.player.playing();
        let anim = e.animating();
        let busy = playing || e.exporting() || e.captioning();
        if busy != awake {
            awake = busy;
            if !platform::keep_awake(awake) { println!("error: {}", platform::last_error()); }
        }
        // Idle: sleep until something happens. The other threads wake this one when they have something to show.
        let wait = if dirty { 0 } else if playing && rushed { 2 } else if anim && rushed { 16 } else if anim { 0 } else { e.wait() };
        platform::wait_events(&mut events, if o.idle > 0 && wait > 200 { 200 } else { wait });
        for x in events.iter() { dirty = true; e.event(x); if e.quit { return 0; } }
        if e.tick() { dirty = true; }
        if e.player.advance(hidden) { dirty = true; }
        if dirty || (playing && !rushed) || anim {
            let t = Instant::now();
            e.frame();
            let drawn = platform::draw(&e.canvas.quads, canvas::BACK, true);
            if drawn == Drawn::Lost {
                println!("the GPU was lost at {} ms", e.player.now() / 10_000);
                if !e.restore() { return 1; }
                println!("restored after {} ms", t.elapsed().as_millis());
                dirty = true;
                continue;
            }
            hidden = drawn == Drawn::No;
            let took = t.elapsed().as_micros() as u64;
            if took > worst_draw { worst_draw = took; }
            draws += 1;
            // No display is that fast: the window is covered, and Windows doesn't hold it back.
            rushed = took < 2_000;
            // Minimized: the sound goes on, and the picture only has to keep up.
            if hidden { refused += 1; std::thread::sleep(Duration::from_millis(33)); }
            dirty = false;
        }
        let took = loop_start.elapsed().as_micros() as u64;
        if took > worst_loop { worst_loop = took; }
        loop_start = Instant::now();
        let seconds = begin.elapsed().as_secs();
        if o.idle > 0 && seconds >= o.idle { report_memory("idle"); return 0; }
        if o.export.is_some() && !e.exporting() {
            println!("exported in {} ms", begin.elapsed().as_millis());
            report_memory("end");
            return 0;
        }
        if lose > 0 && begin.elapsed().as_millis() >= 2000 { println!("losing {} at {} ms", lose, e.player.now() / 10_000); platform::test_lose(lose); lose = 0; }
        if o.bench > 0 {
            if o.lose > 0 && seconds != second { println!("after {} ms the playhead is at {} ms", begin.elapsed().as_millis(), e.player.now() / 10_000); }
            if seconds != second {
                let skipped = e.player.skipped();
                if skipped != skipped_before {
                    println!("second {}: skipped {}, draws {}, refused {}, longest draw {} us, longest loop {} us",
                        second, skipped - skipped_before, draws, refused, worst_draw, worst_loop);
                }
                second = seconds; skipped_before = skipped; draws = 0; refused = 0; worst_draw = 0; worst_loop = 0;
            }
            if seconds >= next_report { report_memory(&format!("{} s", seconds)); e.player.report(); next_report = next_report * 2; }
            if seconds >= o.bench || !e.player.playing() { e.player.report(); report_memory("end"); return 0; }
        }
    }
}

fn report_memory(when: &str) {
    let m: Memory = platform::memory();
    println!("memory {}: private working set {} MB, private bytes {} MB, vram {} MB", when,
        m.private_ws / 1_000_000, m.private_bytes / 1_000_000, m.vram / 1_000_000);
}

/// Seeks to random times, and measures each from the request to the exact frame's being drawn.
fn seek_bench(e: &mut Editor, count: u32) -> i32 {
    let mut x: u64 = 88172645463325252;
    let mut took: Vec<u64> = Vec::new();
    let mut events: Vec<Event> = Vec::new();
    let mut wrong = 0;
    for _ in 0..count {
        x ^= x << 13; x ^= x >> 7; x ^= x << 17;
        let target = (x % (e.player.duration() - SECOND / 10) as u64) as i64;
        let start = Instant::now();
        e.player.seek(target);
        while !e.player.settled() {
            platform::wait_events(&mut events, 5);
            e.player.advance(false);
            if start.elapsed().as_secs() > 5 { println!("error: a seek to {} did not end", target); return 1; }
        }
        e.frame();
        platform::draw(&e.canvas.quads, canvas::BACK, false);
        took.push(start.elapsed().as_micros() as u64);
        let right = match e.player.pic() { Some(p) => p.at <= target + 1000 && target < p.until, None => false };
        if !right { wrong += 1; }
    }
    took.sort();
    let n = took.len();
    println!("seeks: {}, median {} us, p95 {} us, max {} us, wrong frame {}", n, took[n / 2], took[n * 95 / 100], took[n - 1], wrong);
    report_memory("end");
    if wrong == 0 { 0 } else { 1 }
}
