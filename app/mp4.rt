//! Reads where an MP4's tracks really begin. Media Foundation ignores edit lists. A file with B-frames has one to take
//! back their delay, and one with AAC to skip the encoder's first 1024 samples, so without this its picture would be up
//! to 0.1 s late and its sound 21 ms.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};

/// How much later than it should the platform says each frame or sample is, in 100 ns. 0 if the file isn't an MP4.
pub fn start_shift(path: &str, video: bool) -> i64 {
    match index(path) { Some(b) => shift(&b, if video { b"vide" } else { b"soun" }).unwrap_or(0), None => 0 }
}

/// The body of the file's `moov` box.
fn index(path: &str) -> Option<Vec<u8>> {
    let mut f = File::open(path).ok()?;
    let size = f.metadata().ok()?.len();
    let mut at = 0u64;
    for _ in 0..1000 {
        if at + 8 > size { return None; }
        f.seek(SeekFrom::Start(at)).ok()?;
        let mut head = [0u8; 16];
        let n = if at + 16 <= size { 16 } else { 8 };
        f.read_exact(&mut head[..n]).ok()?;
        let mut length = number(&head, 0, 4)?;
        let mut skip = 8;
        if length == 1 { length = number(&head, 8, 8)?; skip = 16; }
        if length == 0 { length = size - at; }
        if length < skip || length > size - at { return None; }
        if &head[4..8] == b"moov" {
            if length > 256 << 20 { return None; }
            f.seek(SeekFrom::Start(at + skip)).ok()?;
            let mut b = vec![0u8; (length - skip) as usize];
            f.read_exact(&mut b).ok()?;
            return Some(b);
        }
        at += length;
    }
    None
}

fn number(b: &[u8], at: usize, size: usize) -> Option<u64> {
    let mut n = 0u64;
    for x in b.get(at..at.checked_add(size)?)?.iter() { n = n << 8 | *x as u64; }
    Some(n)
}
/// The body of each box of a kind, one level down.
fn boxes<'a>(b: &'a [u8], kind: &[u8; 4]) -> Vec<&'a [u8]> {
    let mut all = Vec::new();
    let mut at = 0usize;
    while let Some(n) = number(b, at, 4) {
        let n = n as usize;
        if n < 8 || n > b.len() - at { break; }
        if &b[at + 4..at + 8] == kind { all.push(&b[at + 8..at + n]); }
        at += n;
    }
    all
}
fn inner<'a>(b: &'a [u8], path: &[&[u8; 4]]) -> Option<&'a [u8]> {
    let mut b = b;
    for kind in path.iter() { b = *boxes(b, kind).first()?; }
    Some(b)
}
/// The timescale of an `mvhd` or `mdhd`.
fn scale(b: &[u8]) -> Option<i64> {
    let n = number(b, if *b.first()? == 1 { 20 } else { 12 }, 4)? as i64;
    if n > 0 { Some(n) } else { None }
}

pub fn shift(moov: &[u8], wanted: &[u8; 4]) -> Option<i64> {
    let movie = scale(inner(moov, &[b"mvhd"])?)?;
    for t in boxes(moov, b"trak") {
        let kind = match inner(t, &[b"mdia", b"hdlr"]) { Some(h) => h, None => continue };
        if kind.get(8..12) != Some(&wanted[..]) { continue; }
        let media = scale(inner(t, &[b"mdia", b"mdhd"])?)?;
        let list = inner(t, &[b"edts", b"elst"])?;
        let long = *list.first()? == 1;
        let mut late = 0i64; // empty edits at the start say that the track begins later
        for i in 0..number(list, 4, 4)?.min(16) as usize {
            let (length, from) = if long {
                (number(list, 8 + i * 20, 8)? as i64, number(list, 16 + i * 20, 8)? as i64)
            } else {
                (number(list, 8 + i * 12, 4)? as i64, number(list, 12 + i * 12, 4)? as u32 as i32 as i64)
            };
            if from >= 0 { return Some(units(from, media)?.checked_sub(late)?); }
            late = late.checked_add(units(length, movie)?)?;
        }
        return None;
    }
    None
}
/// Refuses what is longer than a day: nothing real is.
fn units(n: i64, scale: i64) -> Option<i64> {
    if n < 0 || n / scale > 86_400 { return None; }
    Some((n * 10_000_000 + scale / 2) / scale)
}
