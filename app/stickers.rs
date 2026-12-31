//! Two-tier sticker system: 16 built-in procedural Direct2D vector stickers (`"sticker:<id>"`)
//! plus optional on-demand downloads of free 3D PNG stickers from github.com/microsoft/fluentui-emoji (MIT License).

use crate::lang::tr;
use crate::platform;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::thread::JoinHandle;

/// 16 built-in Direct2D vector stickers (0 KB extra assets).
pub const BUILTIN: [(&str, &str); 16] = [
    ("Mũi tên", "Arrow"), ("Mũi tên cong", "Curved"), ("Khoanh đỏ", "Circle"), ("Khung nhấn", "Highlight"),
    ("Ngôi sao", "Star"), ("Trái tim", "Heart"), ("Tia sét", "Bolt"), ("Vương miện", "Crown"),
    ("Dấu tích", "Check"), ("Dấu chéo", "Cross"), ("Cảnh báo", "Alert"), ("Bong bóng", "Bubble"),
    ("NEW", "NEW"), ("HOT", "HOT"), ("LIKE", "LIKE"), ("SUB", "SUB"),
];

/// Free 3D PNG stickers from github.com/microsoft/fluentui-emoji (MIT License), downloaded only on demand.
pub struct Extra {
    pub vn: &'static str,
    pub en: &'static str,
    pub file: &'static str,
    pub rel: &'static str,
}

const RAW: &str = "https://raw.githubusercontent.com/microsoft/fluentui-emoji/main/assets/";

pub const EXTRAS: &[Extra] = &[
    Extra { vn: "Lửa cháy", en: "Fire", file: "fire_3d.png", rel: "Fire/3D/fire_3d.png" },
    Extra { vn: "Lấp lánh", en: "Sparkles", file: "sparkles_3d.png", rel: "Sparkles/3D/sparkles_3d.png" },
    Extra { vn: "Tim đỏ 3D", en: "Red Heart", file: "red_heart_3d.png", rel: "Red%20heart/3D/red_heart_3d.png" },
    Extra { vn: "Pháo giấy", en: "Party Popper", file: "party_popper_3d.png", rel: "Party%20popper/3D/party_popper_3d.png" },
    Extra { vn: "Vương miện 3D", en: "Crown 3D", file: "crown_3d.png", rel: "Crown/3D/crown_3d.png" },
    Extra { vn: "Tên lửa", en: "Rocket", file: "rocket_3d.png", rel: "Rocket/3D/rocket_3d.png" },
    Extra { vn: "Cúp vàng", en: "Trophy", file: "trophy_3d.png", rel: "Trophy/3D/trophy_3d.png" },
    Extra { vn: "100 điểm", en: "100 Points", file: "hundred_points_3d.png", rel: "Hundred%20points/3D/hundred_points_3d.png" },
    Extra { vn: "Cười ra nước mắt", en: "Tears of Joy", file: "tears_of_joy_3d.png", rel: "Face%20with%20tears%20of%20joy/3D/face_with_tears_of_joy_3d.png" },
    Extra { vn: "Kính râm ngầu", en: "Cool Face", file: "sunglasses_3d.png", rel: "Smiling%20face%20with%20sunglasses/3D/smiling_face_with_sunglasses_3d.png" },
    Extra { vn: "Bùng nổ", en: "Mind Blown", file: "exploding_head_3d.png", rel: "Exploding%20head/3D/exploding_head_3d.png" },
    Extra { vn: "Mắt sao", en: "Star Struck", file: "star_struck_3d.png", rel: "Star-struck/3D/star-struck_3d.png" },
    Extra { vn: "Tia chớp 3D", en: "High Voltage", file: "high_voltage_3d.png", rel: "High%20voltage/3D/high_voltage_3d.png" },
    Extra { vn: "Loa thông báo", en: "Megaphone", file: "megaphone_3d.png", rel: "Megaphone/3D/megaphone_3d.png" },
];

const NO_WINDOW: u32 = 0x0800_0000;

pub fn dir(folder: &str) -> String { format!("{}\\stickers", folder) }
pub fn path(folder: &str, e: &Extra) -> String { format!("{}\\{}", dir(folder), e.file) }
pub fn has(folder: &str, e: &Extra) -> bool { std::fs::metadata(path(folder, e)).is_ok() }

#[derive(Clone, PartialEq)]
pub enum Outcome { Running, Done(String), Failed(String) }

pub struct StickerFetch {
    pub file: &'static str,
    shared: Arc<Mutex<Outcome>>,
    thread: Option<JoinHandle<()>>,
}
impl StickerFetch {
    pub fn start(folder: &str, extra: &'static Extra) -> StickerFetch {
        let shared = Arc::new(Mutex::new(Outcome::Running));
        let (s, base, dst) = (shared.clone(), dir(folder), path(folder, extra));
        let thread = Some(thread::spawn(move || {
            let r = download(&base, &dst, extra.rel);
            *s.lock().unwrap() = match r { Ok(()) => Outcome::Done(dst), Err(e) => Outcome::Failed(e) };
            platform::wake();
        }));
        StickerFetch { file: extra.file, shared, thread }
    }
    pub fn outcome(&self) -> Outcome { self.shared.lock().unwrap().clone() }
}
impl Drop for StickerFetch {
    fn drop(&mut self) { if let Some(t) = self.thread.take() { let _ = t.join(); } }
}

fn valid_png(p: &str) -> bool {
    let Ok(mut f) = std::fs::File::open(p) else { return false };
    let Ok(meta) = f.metadata() else { return false };
    if meta.len() <= 64 { return false; }
    let mut head = [0u8; 8];
    if std::io::Read::read_exact(&mut f, &mut head).is_err() { return false; }
    &head == b"\x89PNG\r\n\x1a\n"
}

fn download(base: &str, dst: &str, rel: &str) -> Result<(), String> {
    std::fs::create_dir_all(base).map_err(|e| e.to_string())?;
    if std::fs::metadata(dst).is_ok() { return Ok(()); }
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| String::from("C:\\Windows"));
    let curl = format!("{}\\System32\\curl.exe", root);
    let part = format!("{}.part", dst);
    let url = format!("{}{}", RAW, rel);
    let out = Command::new(&curl)
        .args(["-sSfL", "--proto", "=https", "--retry", "2", "--connect-timeout", "15", "-o", &part, &url])
        .creation_flags(NO_WINDOW).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped())
        .output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        let _ = std::fs::remove_file(&part);
        return Err(String::from(tr("Không tải được sticker. Kiểm tra kết nối mạng", "Could not download the sticker. Check your connection")));
    }
    if !valid_png(&part) {
        let _ = std::fs::remove_file(&part);
        return Err(String::from(tr("File sticker tải về không hợp lệ", "The downloaded sticker file is not valid")));
    }
    std::fs::rename(&part, dst).map_err(|e| e.to_string())
}
