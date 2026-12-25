//! Small pictures of files, kept on the disk, so that opening a project again doesn't decode its videos for them.
//! Anything wrong with a file here only means that its pictures are made again.

use std::time::UNIX_EPOCH;

pub const W: u32 = 160;
pub const H: u32 = 90;
/// Of one picture, 4 for each pixel.
pub const BYTES: usize = 57_600;
/// Of them all. The oldest go first.
const MOST: u64 = 200_000_000;
const HEAD: &[u8; 8] = b"RETHUMB1";
const KIND: &str = ".thumbs";
/// The light copies (see `light`), which are videos.
const LIGHTS: u64 = 1_800_000_000;
const LIGHT: &str = ".light";

#[derive(Clone)]
pub struct Cache { dir: String }
impl Cache {
    pub fn open(dir: &str) -> Option<Cache> {
        std::fs::create_dir_all(dir).ok()?;
        Some(Cache { dir: String::from(dir) })
    }
    /// Another file at the same path, or the same one changed, has another name here.
    fn name(&self, path: &str, count: usize, kind: &str) -> Option<String> {
        let m = std::fs::metadata(path).ok()?;
        let changed = m.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_nanos() as u64;
        let mut h = 0xCBF2_9CE4_8422_2325u64;
        for b in format!("{}|{}|{}|{}", path.to_lowercase(), m.len(), changed, count).bytes() { h = (h ^ b as u64).wrapping_mul(0x100_0000_01B3); }
        Some(format!("{}\\{:016x}{}", self.dir, h, kind))
    }
    /// The pixels of each picture.
    pub fn load(&self, path: &str, count: usize) -> Option<Vec<Vec<u8>>> {
        let b = std::fs::read(self.name(path, count, KIND)?).ok()?;
        if b.len() != HEAD.len() + count * BYTES || !b.starts_with(HEAD) { return None; }
        Some((0..count).map(|i| b[HEAD.len() + i * BYTES..HEAD.len() + (i + 1) * BYTES].to_vec()).collect())
    }
    pub fn save(&self, path: &str, all: &Vec<Vec<u8>>) {
        let name = match self.name(path, all.len(), KIND) { Some(n) => n, None => return };
        let mut b = HEAD.to_vec();
        for p in all.iter() { if p.len() != BYTES { return; } b.extend_from_slice(p); }
        let part = format!("{}.part", name);
        if std::fs::write(&part, &b).is_err() || std::fs::rename(&part, &name).is_err() { let _ = std::fs::remove_file(&part); }
        self.shrink(MOST);
    }
    /// Where the light copy of a file is, or would be.
    pub fn light(&self, path: &str) -> Option<String> { self.name(path, 0, LIGHT) }
    pub fn shrink_lights(&self) { self.shrink_kind(LIGHTS, LIGHT); }
    /// Deletes what was left when the program was ended while making one. Windows keeps those that are being written.
    pub fn clear_parts(&self) {
        let dir = match std::fs::read_dir(&self.dir) { Ok(d) => d, Err(_) => return };
        for e in dir {
            if let Ok(e) = e {
                let name = e.file_name().to_string_lossy().into_owned();
                if name.ends_with(".light.part") { let _ = std::fs::remove_file(format!("{}\\{}", self.dir, name)); }
            }
        }
    }
    /// Deletes the oldest of its own files, and no others, until what is left is small enough.
    pub fn shrink(&self, most: u64) { self.shrink_kind(most, KIND); }
    fn shrink_kind(&self, most: u64, kind: &str) {
        let dir = match std::fs::read_dir(&self.dir) { Ok(d) => d, Err(_) => return };
        let mut all = Vec::new();
        let mut total = 0u64;
        for e in dir {
            let e = match e { Ok(e) => e, Err(_) => continue };
            let name = e.file_name().to_string_lossy().into_owned();
            if !name.ends_with(kind) { continue; }
            if let Ok(m) = e.metadata() { if let Ok(t) = m.modified() { total += m.len(); all.push((t, m.len(), name)); } }
        }
        all.sort();
        for (_, len, name) in all.iter() {
            if total <= most { return; }
            if std::fs::remove_file(format!("{}\\{}", self.dir, name)).is_ok() { total -= *len; }
        }
    }
}
