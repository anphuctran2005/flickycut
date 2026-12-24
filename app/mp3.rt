//! Finds the frames of an MP3. Media Foundation goes to a time in one by estimate, up to seconds away if the bit rate
//! varies, and plays the encoder's delay in front as if it were music. With the frames known, it can be given just the
//! part of the file that is wanted, whose time is then exact.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};

pub struct Index {
    /// Where each frame begins in the file, and where the last one ends.
    pub offsets: Vec<u32>,
    /// In a frame, and in a second.
    pub samples: i64,
    pub rate: i64,
    /// How many samples there are before the music.
    pub skip: i64,
}
impl Index {
    pub fn count(&self) -> usize { self.offsets.len() - 1 }
    /// In 100 ns.
    pub fn duration(&self) -> i64 { self.time(self.count()) }
    /// When a frame begins, in 100 ns; below 0 for the first.
    pub fn time(&self, frame: usize) -> i64 { (frame as i64 * self.samples - self.skip) * 10_000_000 / self.rate }
    pub fn at(&self, time: i64) -> usize {
        let n = (time * self.rate / 10_000_000 + self.skip) / self.samples;
        let last = self.count() as i64 - 1;
        (if n < 0 { 0 } else if n > last { last } else { n }) as usize
    }
}

/// `None` if the file isn't an MP3.
pub fn open(path: &str) -> Option<Index> {
    let mut f = File::open(path).ok()?;
    let mut head = [0u8; 10];
    f.read_exact(&mut head).ok()?;
    let start = tag_size(&head);
    if start == 0 && header(&head).is_none() { return None; }
    if f.metadata().ok()?.len() > 1 << 30 { return None; }
    // An ID3 tag may come before other kinds of files too.
    f.seek(SeekFrom::Start(start as u64)).ok()?;
    let mut near = Vec::new();
    std::io::Read::by_ref(&mut f).take(8192).read_to_end(&mut near).ok()?;
    if first(&near, 0).is_none() { return None; }
    let mut all = Vec::new();
    f.seek(SeekFrom::Start(0)).ok()?;
    f.read_to_end(&mut all).ok()?;
    index(&all)
}
/// The bytes of some frames.
pub fn part(path: &str, from: u32, to: u32) -> Option<Vec<u8>> {
    let mut f = File::open(path).ok()?;
    f.seek(SeekFrom::Start(from as u64)).ok()?;
    let mut b = vec![0u8; (to - from) as usize];
    f.read_exact(&mut b).ok()?;
    Some(b)
}

fn tag_size(b: &[u8]) -> usize {
    if b.len() < 10 || &b[..3] != b"ID3" { return 0; }
    let mut n = 0usize;
    for i in 6..10 { n = n * 128 + (b[i] & 127) as usize; }
    n + if b[5] & 16 != 0 { 20 } else { 10 }
}
#[derive(Clone, Copy)]
struct Header { size: usize, samples: i64, rate: i64, info: usize }
fn header(b: &[u8]) -> Option<Header> {
    if b.len() < 4 || b[0] != 0xFF || b[1] & 0xE6 != 0xE2 { return None; } // layer 3 only
    let version = b[1] >> 3 & 3; // 3 is MPEG 1, 2 is MPEG 2, 0 is MPEG 2.5
    let rate = match b[2] >> 2 & 3 { 0 => 44_100i64, 1 => 48_000, 2 => 32_000, _ => return None };
    let one = version == 3;
    let rate = match version { 3 => rate, 2 => rate / 2, 0 => rate / 4, _ => return None };
    let kbit = if one { [0i64, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 0] }
        else { [0i64, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160, 0] };
    let kbit = kbit[(b[2] >> 4) as usize];
    if kbit == 0 { return None; }
    let samples = if one { 1152 } else { 576 };
    let mono = b[3] >> 6 == 3;
    let side = match (one, mono) { (true, false) => 32, (true, true) | (false, false) => 17, (false, true) => 9 };
    Some(Header { size: (samples / 8 * kbit * 1000 / rate) as usize + (b[2] >> 1 & 1) as usize, samples, rate, info: 4 + side })
}
/// The first frame from `at` on that another one follows.
fn first(b: &[u8], at: usize) -> Option<(usize, Header)> {
    let mut p = at;
    while p + 4 <= b.len() {
        if let Some(h) = header(&b[p..]) {
            if let Some(next) = b.get(p + h.size..) {
                if let Some(n) = header(next) { if n.rate == h.rate && n.samples == h.samples { return Some((p, h)); } }
            }
        }
        p += 1;
    }
    None
}

pub fn index(b: &[u8]) -> Option<Index> {
    if b.len() > 1 << 30 { return None; }
    let (mut p, h) = first(b, tag_size(b))?;
    let mut skip = 0;
    if let Some(delay) = b.get(p + h.info..).and_then(|x| information(x)) { skip = delay; p += h.size; }
    let mut offsets = Vec::new();
    let mut end = p;
    while p + 4 <= b.len() {
        match header(&b[p..]) {
            Some(n) if n.rate == h.rate && n.samples == h.samples => {
                if p + n.size > b.len() { break; }
                offsets.push(p as u32);
                p += n.size;
                end = p;
            }
            _ => match first(b, p + 1) { Some((q, n)) if n.rate == h.rate && n.samples == h.samples => p = q, _ => break },
        }
    }
    if offsets.is_empty() { return None; }
    offsets.push(end as u32);
    Some(Index { offsets, samples: h.samples, rate: h.rate, skip })
}
/// The encoder's delay, if this is a frame that holds only information.
fn information(b: &[u8]) -> Option<i64> {
    let tag = b.get(..8)?;
    if &tag[..4] != b"Xing" && &tag[..4] != b"Info" { return None; }
    let mut p = 8;
    for (bit, size) in [(1u8, 4usize), (2, 4), (4, 100), (8, 4)] { if tag[7] & bit != 0 { p += size; } }
    match b.get(p..p + 24) {
        Some(x) if x[0] != 0 => { let d = (x[21] as i64) << 4 | (x[22] >> 4) as i64; Some(if d < 3000 { d } else { 0 }) }
        _ => Some(0),
    }
}
