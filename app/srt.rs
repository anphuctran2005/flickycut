//! SubRip (.srt) subtitle parser and formatter. Pure Rust, zero external crates.

use crate::timeline::{Title, MAX_TITLE, TICKS};
use crate::words::{even_words, Line};

/// Parses UTF-8 (with optional BOM) `.srt` text into caption `Line`s. Skips malformed cues without panicking.
pub fn parse(input: &str) -> Vec<Line> {
    let text = input.strip_prefix('\u{FEFF}').unwrap_or(input);
    let mut out = Vec::new();
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        let trimmed = line.trim();
        if trimmed.is_empty() { continue; }
        // Either this line is the cue index followed by a timestamp line, or it's the timestamp line itself.
        let timing = if trimmed.contains("-->") {
            trimmed
        } else {
            match lines.next() {
                Some(next) if next.contains("-->") => next.trim(),
                _ => continue,
            }
        };
        let Some((start, end)) = parse_span(timing) else { continue };
        let mut body = String::new();
        for l in lines.by_ref() {
            let t = l.trim();
            if t.is_empty() { break; }
            let clean = strip_tags(t);
            if clean.is_empty() { continue; }
            if !body.is_empty() { body.push('\n'); }
            body.push_str(&clean);
        }
        if body.is_empty() || end <= start { continue; }
        if body.len() > MAX_TITLE {
            let cut = body.char_indices().take_while(|(i, c)| i + c.len_utf8() <= MAX_TITLE).last().map(|(i, c)| i + c.len_utf8()).unwrap_or(0);
            body.truncate(cut);
        }
        let words = even_words(&body, end - start).into_iter().map(|mut w| { w.start += start; w.end += start; w }).collect();
        out.push(Line { start, end, text: body, words });
    }
    out
}

/// Formats titles sorted by start time into standard UTF-8 `.srt` text.
pub fn format(titles: &[Title]) -> String {
    let mut sorted: Vec<&Title> = titles.iter().filter(|t| !t.text.trim().is_empty()).collect();
    sorted.sort_by_key(|t| (t.start, t.lane, t.id));
    let mut out = String::new();
    for (i, t) in sorted.iter().enumerate() {
        if i > 0 { out.push('\n'); }
        out.push_str(&format!("{}\n{} --> {}\n{}\n", i + 1, fmt_time(t.start), fmt_time(t.end()), t.text.trim()));
    }
    out
}

fn parse_span(s: &str) -> Option<(i64, i64)> {
    let (a, b) = s.split_once("-->")?;
    let start = parse_time(a.trim())?;
    let end_tok = b.trim().split_whitespace().next()?;
    let end = parse_time(end_tok)?;
    Some((start, end))
}

fn parse_time(s: &str) -> Option<i64> {
    let mut parts = s.split(':');
    let h: i64 = parts.next()?.parse().ok()?;
    let m: i64 = parts.next()?.parse().ok()?;
    let rest = parts.next()?;
    if parts.next().is_some() { return None; }
    let (sec_s, ms_s) = rest.split_once(',').or_else(|| rest.split_once('.'))?;
    let sec: i64 = sec_s.parse().ok()?;
    let ms: i64 = match ms_s.len() {
        1 => ms_s.parse::<i64>().ok()? * 100,
        2 => ms_s.parse::<i64>().ok()? * 10,
        3 => ms_s.parse::<i64>().ok()?,
        _ => ms_s.get(..3)?.parse::<i64>().ok()?,
    };
    if h < 0 || !(0..60).contains(&m) || !(0..60).contains(&sec) || !(0..1000).contains(&ms) { return None; }
    let total_ms = ((h * 60 + m) * 60 + sec) * 1000 + ms;
    Some(total_ms * (TICKS / 1000))
}

fn fmt_time(ticks: i64) -> String {
    let ms = (ticks.max(0) + TICKS / 2000) / (TICKS / 1000);
    let h = ms / 3_600_000;
    let m = (ms / 60_000) % 60;
    let s = (ms / 1000) % 60;
    let f = ms % 1000;
    format!("{:02}:{:02}:{:02},{:03}", h, m, s, f)
}

/// Removes simple subtitle markup like `<i>`, `</b>`, `<font color="...">`, and `{...}` SSA tags.
fn strip_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_angle = false;
    let mut in_brace = false;
    for c in s.chars() {
        match c {
            '<' if !in_brace => in_angle = true,
            '>' if in_angle => in_angle = false,
            '{' if !in_angle => in_brace = true,
            '}' if in_brace => in_brace = false,
            _ if !in_angle && !in_brace => out.push(c),
            _ => {}
        }
    }
    out.trim().to_string()
}
