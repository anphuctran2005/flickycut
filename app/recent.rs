//! Recent projects list saved in `%LOCALAPPDATA%\FlickyCut\recent.json`. Zero external crates.

use crate::json;
use crate::lang::tr;
use std::time::{SystemTime, UNIX_EPOCH};

pub const MAX_RECENT: usize = 8;

#[derive(Clone, PartialEq, Debug)]
pub struct Recent {
    pub path: String,
    pub name: String,
    pub aspect: String,
    pub duration: i64,
    pub clips: u32,
    pub opened: u64,
}

pub fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn file(folder: &str) -> String { format!("{}\\recent.json", folder) }

pub fn load(folder: &str) -> Vec<Recent> {
    let text = match std::fs::read_to_string(file(folder)) { Ok(s) => s, Err(_) => return Vec::new() };
    parse(&text)
}

pub fn parse(text: &str) -> Vec<Recent> {
    let Some(root) = json::parse(text) else { return Vec::new() };
    let Some(list) = root.list() else { return Vec::new() };
    let mut out = Vec::new();
    for item in list.iter() {
        let Some(path) = item.get("path").text() else { continue };
        let name = item.get("name").text().unwrap_or(path);
        let aspect = match item.get("aspect").text() {
            Some(a) => String::from(a),
            None => String::from(if item.get("tall").flag().unwrap_or(false) { "9:16" } else { "16:9" }),
        };
        let duration = item.get("duration").int().unwrap_or(0).max(0);
        let clips = item.get("clips").int().unwrap_or(0).max(0) as u32;
        let opened = item.get("opened").int().unwrap_or(0).max(0) as u64;
        out.push(Recent { path: String::from(path), name: String::from(name), aspect, duration, clips, opened });
        if out.len() >= MAX_RECENT { break; }
    }
    out
}

pub fn format(list: &[Recent]) -> String {
    let mut s = String::from("[\n");
    for (i, r) in list.iter().enumerate() {
        if i > 0 { s.push_str(",\n"); }
        s.push_str("  {\"path\": ");
        json::quote(&r.path, &mut s);
        s.push_str(", \"name\": ");
        json::quote(&r.name, &mut s);
        s.push_str(", \"aspect\": ");
        json::quote(&r.aspect, &mut s);
        s.push_str(&format!(", \"duration\": {}, \"clips\": {}, \"opened\": {}}}", r.duration, r.clips, r.opened));
    }
    s.push_str("\n]\n");
    s
}

pub fn save(folder: &str, list: &[Recent]) {
    let _ = std::fs::create_dir_all(folder);
    let _ = std::fs::write(file(folder), format(list));
}

pub fn push(list: &mut Vec<Recent>, item: Recent) {
    let key = item.path.to_lowercase();
    list.retain(|r| r.path.to_lowercase() != key);
    list.insert(0, item);
    list.truncate(MAX_RECENT);
}

pub fn remove(list: &mut Vec<Recent>, path: &str) {
    let key = path.to_lowercase();
    list.retain(|r| r.path.to_lowercase() != key);
}

pub fn ago(opened: u64, now: u64) -> String {
    let d = now.saturating_sub(opened);
    if d < 60 { String::from(tr("Vừa xong", "Just now")) }
    else if d < 3600 { format!("{} {}", d / 60, tr("phút trước", "m ago")) }
    else if d < 86_400 { format!("{} {}", d / 3600, tr("giờ trước", "h ago")) }
    else { format!("{} {}", d / 86_400, tr("ngày trước", "d ago")) }
}
