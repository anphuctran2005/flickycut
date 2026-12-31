//! Three-tier font support: 8 built-in Windows 11 Vietnamese-ready fonts, any font installed on the PC
//! (via DirectWrite), and optional on-demand downloads of free Vietnamese-ready Google Fonts (SIL OFL 1.1).

use crate::lang::tr;
use crate::platform;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::thread::JoinHandle;

/// Built-in Windows 11 fonts with full Vietnamese diacritic support (0 KB extra size).
pub const QUICK: [&str; 8] = [
    "Segoe UI", "Arial", "Bahnschrift", "Georgia", "Impact", "Consolas", "Times New Roman", "Comic Sans MS",
];

/// Curated free Vietnamese-ready fonts from github.com/google/fonts (SIL OFL 1.1), downloaded only on demand.
pub struct Extra {
    pub name: &'static str,
    pub files: &'static [(&'static str, &'static str)],
}

const RAW: &str = "https://raw.githubusercontent.com/google/fonts/main/ofl/";

pub const EXTRAS: &[Extra] = &[
    Extra { name: "Be Vietnam Pro", files: &[("BeVietnamPro-Regular.ttf", "bevietnampro/BeVietnamPro-Regular.ttf"), ("BeVietnamPro-Bold.ttf", "bevietnampro/BeVietnamPro-Bold.ttf")] },
    Extra { name: "Montserrat", files: &[("Montserrat-Var.ttf", "montserrat/Montserrat%5Bwght%5D.ttf")] },
    Extra { name: "Baloo 2", files: &[("Baloo2-Var.ttf", "baloo2/Baloo2%5Bwght%5D.ttf")] },
    Extra { name: "Oswald", files: &[("Oswald-Var.ttf", "oswald/Oswald%5Bwght%5D.ttf")] },
    Extra { name: "Anton", files: &[("Anton-Regular.ttf", "anton/Anton-Regular.ttf")] },
    Extra { name: "Nunito", files: &[("Nunito-Var.ttf", "nunito/Nunito%5Bwght%5D.ttf")] },
    Extra { name: "Playfair Display", files: &[("PlayfairDisplay-Var.ttf", "playfairdisplay/PlayfairDisplay%5Bwght%5D.ttf")] },
    Extra { name: "Dancing Script", files: &[("DancingScript-Var.ttf", "dancingscript/DancingScript%5Bwght%5D.ttf")] },
    Extra { name: "Pacifico", files: &[("Pacifico-Regular.ttf", "pacifico/Pacifico-Regular.ttf")] },
    Extra { name: "Lora", files: &[("Lora-Var.ttf", "lora/Lora%5Bwght%5D.ttf")] },
];

const NO_WINDOW: u32 = 0x0800_0000;

pub fn dir(folder: &str) -> String { format!("{}\\fonts", folder) }

/// Whether all files for an extra font are already downloaded locally.
pub fn has(folder: &str, e: &Extra) -> bool {
    let base = dir(folder);
    e.files.iter().all(|(f, _)| std::fs::metadata(format!("{}\\{}", base, f)).is_ok())
}

/// Loads any previously downloaded fonts from `%LOCALAPPDATA%\FlickyCut\fonts\` into DirectWrite.
pub fn load_local(folder: &str) {
    let d = dir(folder);
    if std::fs::metadata(&d).is_ok() { let _ = platform::fonts_load(&d); }
}

#[derive(Clone, PartialEq)]
pub enum Outcome { Running, Done(String), Failed(String) }

pub struct FontFetch {
    pub name: &'static str,
    shared: Arc<Mutex<Outcome>>,
    thread: Option<JoinHandle<()>>,
}
impl FontFetch {
    pub fn start(folder: &str, extra: &'static Extra) -> FontFetch {
        let shared = Arc::new(Mutex::new(Outcome::Running));
        let (s, base) = (shared.clone(), dir(folder));
        let thread = Some(thread::spawn(move || {
            let r = download(&base, extra);
            *s.lock().unwrap() = match r { Ok(()) => Outcome::Done(String::from(extra.name)), Err(e) => Outcome::Failed(e) };
            platform::wake();
        }));
        FontFetch { name: extra.name, shared, thread }
    }
    pub fn outcome(&self) -> Outcome { self.shared.lock().unwrap().clone() }
}
impl Drop for FontFetch {
    fn drop(&mut self) { if let Some(t) = self.thread.take() { let _ = t.join(); } }
}

fn valid_font(path: &str) -> bool {
    let Ok(mut f) = std::fs::File::open(path) else { return false };
    let Ok(meta) = f.metadata() else { return false };
    if meta.len() < 128 { return false; }
    let mut head = [0u8; 8];
    if std::io::Read::read_exact(&mut f, &mut head).is_err() { return false; }
    matches!(&head[..4], [0, 1, 0, 0] | b"OTTO" | b"true" | b"ttcf")
}

fn download(base: &str, extra: &Extra) -> Result<(), String> {
    std::fs::create_dir_all(base).map_err(|e| e.to_string())?;
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| String::from("C:\\Windows"));
    let curl = format!("{}\\System32\\curl.exe", root);
    for (file, rel) in extra.files {
        let dst = format!("{}\\{}", base, file);
        if std::fs::metadata(&dst).is_ok() { continue; }
        let part = format!("{}.part", dst);
        let url = format!("{}{}", RAW, rel);
        let out = Command::new(&curl)
            .args(["-sSfL", "--proto", "=https", "--retry", "2", "--connect-timeout", "15", "-o", &part, &url])
            .creation_flags(NO_WINDOW).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped())
            .output().map_err(|e| e.to_string())?;
        if !out.status.success() {
            let _ = std::fs::remove_file(&part);
            return Err(String::from(tr("Không tải được phông chữ. Kiểm tra kết nối mạng", "Could not download the font. Check your connection")));
        }
        if !valid_font(&part) {
            let _ = std::fs::remove_file(&part);
            return Err(String::from(tr("File phông chữ tải về không hợp lệ", "The downloaded font file is not valid")));
        }
        std::fs::rename(&part, &dst).map_err(|e| e.to_string())?;
    }
    Ok(())
}
