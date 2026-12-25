//! From the words that were heard to the lines of captions.

use crate::timeline::{MIN_LEN, TICKS};

/// Its times are ticks on the timeline.
#[derive(Clone, PartialEq, Debug)]
pub struct Word { pub start: i64, pub end: i64, pub text: String }

/// A line ends at a pause this long, and stays for so long after its last word if nothing follows.
const PAUSE: i64 = TICKS / 2;
const AFTER: i64 = TICKS * 3 / 10;
const LONGEST: i64 = TICKS * 4;

/// Lines of up to `room` letters. What is said without a pause becomes as many of them as it takes.
pub fn lines(words: &Vec<Word>, room: usize) -> Vec<Word> {
    let mut all: Vec<Word> = Vec::new();
    let mut from = 0;
    for i in 1..words.len() + 1 {
        if i < words.len() && words[i].start - words[i - 1].end < PAUSE { continue; }
        let new = all.len();
        cut(&words[from..i], room, &mut all);
        if let Some(l) = all.get_mut(new) { l.text = capital(&l.text); }
        from = i;
    }
    for i in 0..all.len() {
        let next = if i + 1 < all.len() { all[i + 1].start } else { i64::MAX };
        all[i].end = (all[i].end + AFTER).max(all[i].start + TICKS / 2).min(next);
        // No hole for a moment between two lines.
        if next < i64::MAX && next - all[i].end < TICKS / 5 { all[i].end = next; }
    }
    all.retain(|l| l.end - l.start >= MIN_LEN);
    all
}
/// Of all the ways to cut them into lines that fit, the best has few lines, none of them nearly empty, and pauses between.
fn cut(words: &[Word], room: usize, out: &mut Vec<Word>) {
    let n = words.len();
    // For the first `i` words: how bad their best way is, and where its last line begins.
    let mut best = vec![(f64::MAX, 0usize); n + 1];
    best[0].0 = 0.0;
    for i in 1..n + 1 {
        let mut letters = 0;
        for from in (0..i).rev() {
            letters += words[from].text.chars().count() + if from + 1 < i { 1 } else { 0 };
            let long = words[i - 1].end - words[from].start;
            if from + 1 < i && (letters > room || long > LONGEST) { break; }
            let empty = 1.0 - (letters as f64 / room as f64).max(long as f64 / LONGEST as f64).min(1.0);
            let pause = if from > 0 { ((words[from].start - words[from - 1].end) as f64 / PAUSE as f64).max(0.0) } else { 0.0 };
            let bad = best[from].0 + 1.0 + empty * empty - pause;
            if bad < best[i].0 { best[i] = (bad, from); }
        }
    }
    let (mut end, first) = (n, out.len());
    while end > 0 {
        let from = best[end].1;
        let text = words[from..end].iter().map(|w| w.text.to_lowercase()).collect::<Vec<_>>().join(" ");
        out.insert(first, Word { start: words[from].start, end: words[end - 1].end, text });
        end = from;
    }
}
fn capital(s: &str) -> String {
    let mut c = s.chars();
    match c.next() { Some(f) => f.to_uppercase().chain(c).collect(), None => String::new() }
}
