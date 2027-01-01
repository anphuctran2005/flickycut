//! Timeline markers, beat-to-marker conversion, and chapter export.
//!
//! Pure Rust with zero external dependencies and no platform-specific imports
//! so both desktop and mobile targets can reuse this module directly.

/// Maximum number of markers allowed in a [`MarkerList`].
pub const MAX_MARKERS: usize = 500;

/// Default marker color palette (0xRRGGBB): gold accent, cyan, coral, mint, violet, white.
pub const MARKER_COLORS: [u32; 6] = [
    0xE0B43A, // gold accent
    0x38C6D9, // cyan
    0xE86A58, // coral
    0x4CC98A, // mint
    0x9B72E8, // violet
    0xFFFFFF, // white
];

const MAX_LABEL_CHARS: usize = 80;
const TICKS_PER_SECOND: i64 = 10_000_000;

/// A single timeline marker positioned in 100-nanosecond ticks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Marker {
    pub id: u32,
    pub time_100ns: i64,
    pub color: u32,
    pub label: String,
}

/// Ordered collection of timeline markers, kept sorted by `time_100ns`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MarkerList {
    items: Vec<Marker>,
    next_id: u32,
}

fn trim_label(label: impl Into<String>) -> String {
    let raw = label.into();
    let trimmed = raw.trim();
    if trimmed.chars().count() <= MAX_LABEL_CHARS {
        trimmed.to_owned()
    } else {
        trimmed.chars().take(MAX_LABEL_CHARS).collect()
    }
}

fn format_timestamp(total_secs: u64) -> String {
    let hours = total_secs / 3600;
    let minutes = (total_secs % 3600) / 60;
    let seconds = total_secs % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    }
}

impl MarkerList {
    /// Adds a marker sorted by `time_100ns`, clamping negative times to `0`
    /// and trimming labels to 80 characters. Returns `None` at [`MAX_MARKERS`].
    pub fn add(&mut self, time_100ns: i64, color: u32, label: impl Into<String>) -> Option<u32> {
        if self.items.len() >= MAX_MARKERS {
            return None;
        }
        let time_100ns = time_100ns.max(0);
        let label = trim_label(label);
        let id = self.next_id.max(1);
        self.next_id = id.wrapping_add(1);

        let pos = self.items.partition_point(|m| m.time_100ns <= time_100ns);
        self.items.insert(
            pos,
            Marker {
                id,
                time_100ns,
                color,
                label,
            },
        );
        Some(id)
    }

    /// Removes the marker with the given `id`. Returns `true` if removed.
    pub fn remove(&mut self, id: u32) -> bool {
        if let Some(pos) = self.items.iter().position(|m| m.id == id) {
            self.items.remove(pos);
            true
        } else {
            false
        }
    }

    /// Moves the marker with the given `id` to `new_time_100ns` (clamped to `>= 0`)
    /// and re-sorts cleanly. Returns `true` if the marker was found.
    pub fn move_to(&mut self, id: u32, new_time_100ns: i64) -> bool {
        let Some(pos) = self.items.iter().position(|m| m.id == id) else {
            return false;
        };
        let clamped = new_time_100ns.max(0);
        if self.items[pos].time_100ns == clamped {
            return true;
        }
        let mut marker = self.items.remove(pos);
        marker.time_100ns = clamped;
        let dest = self
            .items
            .partition_point(|m| m.time_100ns < clamped || (m.time_100ns == clamped && m.id < id));
        self.items.insert(dest, marker);
        true
    }

    /// Renames the marker with the given `id`, trimming the label to 80 characters.
    /// Returns `true` if the marker was found.
    pub fn rename(&mut self, id: u32, label: impl Into<String>) -> bool {
        if let Some(marker) = self.items.iter_mut().find(|m| m.id == id) {
            marker.label = trim_label(label);
            true
        } else {
            false
        }
    }

    /// Returns the timestamp of the nearest marker within `radius` (inclusive) of `t`.
    pub fn snap(&self, t: i64, radius: i64) -> Option<i64> {
        if radius < 0 || self.items.is_empty() {
            return None;
        }
        let radius = radius as u64;
        let idx = self.items.partition_point(|m| m.time_100ns < t);

        let mut best: Option<(i64, u64)> = None;
        if idx > 0 {
            let left = self.items[idx - 1].time_100ns;
            let dist = t.abs_diff(left);
            if dist <= radius {
                best = Some((left, dist));
            }
        }
        if let Some(right_marker) = self.items.get(idx) {
            let right = right_marker.time_100ns;
            let dist = t.abs_diff(right);
            if dist <= radius {
                match best {
                    None => best = Some((right, dist)),
                    Some((_, best_dist)) if dist < best_dist => best = Some((right, dist)),
                    Some(_) => {}
                }
            }
        }
        best.map(|(time, _)| time)
    }

    /// Returns the timestamp of the last marker strictly before `t` (for `[` jump navigation).
    pub fn prev(&self, t: i64) -> Option<i64> {
        let idx = self.items.partition_point(|m| m.time_100ns < t);
        if idx > 0 {
            Some(self.items[idx - 1].time_100ns)
        } else {
            None
        }
    }

    /// Returns the timestamp of the first marker strictly after `t` (for `]` jump navigation).
    pub fn next(&self, t: i64) -> Option<i64> {
        let idx = self.items.partition_point(|m| m.time_100ns <= t);
        self.items.get(idx).map(|m| m.time_100ns)
    }

    /// Returns the slice of markers sorted by `time_100ns`.
    pub fn items(&self) -> &[Marker] {
        &self.items
    }

    /// Converts detected beat timestamps into snap markers in O(n) for sorted input,
    /// taking every `every_n`-th beat and capping at [`MAX_MARKERS`].
    pub fn from_beats(beats_100ns: &[i64], every_n: usize, color: u32) -> Self {
        let mut list = Self::default();
        if every_n == 0 || beats_100ns.is_empty() {
            return list;
        }
        let mut needs_sort = false;
        let mut prev_t: Option<i64> = None;
        for (i, &raw_t) in beats_100ns.iter().step_by(every_n).take(MAX_MARKERS).enumerate() {
            let t = raw_t.max(0);
            if let Some(p) = prev_t
                && t < p
            {
                needs_sort = true;
            }
            prev_t = Some(t);
            let id = list.next_id.max(1);
            list.next_id = id.wrapping_add(1);
            list.items.push(Marker {
                id,
                time_100ns: t,
                color,
                label: format!("Beat {}", i + 1),
            });
        }
        if needs_sort {
            list.items.sort_by_key(|m| (m.time_100ns, m.id));
        }
        list
    }

    /// Exports YouTube/TikTok chapter lines (`MM:SS Label`, or `H:MM:SS Label` at >= 1 hour).
    ///
    /// Automatically prepends `00:00 Intro` if the first marker does not start at second `0`,
    /// and falls back to `Chapter N` when a marker label is empty.
    pub fn export_chapters(&self) -> String {
        if self.items.is_empty() {
            return String::new();
        }
        let mut lines = Vec::with_capacity(self.items.len() + 1);
        let first_secs = (self.items[0].time_100ns / TICKS_PER_SECOND) as u64;
        if first_secs > 0 {
            lines.push("00:00 Intro".to_owned());
        }
        for (idx, marker) in self.items.iter().enumerate() {
            let secs = (marker.time_100ns / TICKS_PER_SECOND) as u64;
            let ts = format_timestamp(secs);
            if marker.label.is_empty() {
                lines.push(format!("{ts} Chapter {}", idx + 1));
            } else {
                lines.push(format!("{ts} {}", marker.label));
            }
        }
        lines.join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEC: i64 = TICKS_PER_SECOND;

    #[test]
    fn constants_and_palette() {
        assert_eq!(MAX_MARKERS, 500);
        assert_eq!(MARKER_COLORS.len(), 6);
        assert_eq!(MARKER_COLORS[0], 0xE0B43A);
    }

    #[test]
    fn add_keeps_sorted_clamps_and_trims() {
        let mut list = MarkerList::default();
        let long_label = format!("  {}  ", "a".repeat(120));
        let id_late = list.add(10 * SEC, MARKER_COLORS[1], "Late").unwrap();
        let id_neg = list.add(-5 * SEC, MARKER_COLORS[0], long_label).unwrap();
        let id_mid = list.add(3 * SEC, MARKER_COLORS[2], "  Mid  ").unwrap();

        let items = list.items();
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].id, id_neg);
        assert_eq!(items[0].time_100ns, 0);
        assert_eq!(items[0].label.chars().count(), 80);

        assert_eq!(items[1].id, id_mid);
        assert_eq!(items[1].time_100ns, 3 * SEC);
        assert_eq!(items[1].label, "Mid");

        assert_eq!(items[2].id, id_late);
        assert_eq!(items[2].time_100ns, 10 * SEC);
    }

    #[test]
    fn add_caps_at_max_markers() {
        let mut list = MarkerList::default();
        for i in 0..MAX_MARKERS {
            assert!(list.add(i as i64 * SEC, MARKER_COLORS[0], "").is_some());
        }
        assert_eq!(list.items().len(), MAX_MARKERS);
        assert!(list.add(9999 * SEC, MARKER_COLORS[0], "Overflow").is_none());
        assert_eq!(list.items().len(), MAX_MARKERS);
    }

    #[test]
    fn remove_move_and_rename() {
        let mut list = MarkerList::default();
        let a = list.add(2 * SEC, MARKER_COLORS[0], "A").unwrap();
        let b = list.add(5 * SEC, MARKER_COLORS[1], "B").unwrap();
        let c = list.add(8 * SEC, MARKER_COLORS[2], "C").unwrap();

        assert!(list.move_to(c, 1 * SEC));
        assert_eq!(
            list.items().iter().map(|m| m.id).collect::<Vec<_>>(),
            vec![c, a, b]
        );
        assert!(list.move_to(b, -10));
        assert_eq!(list.items()[0].id, b);
        assert_eq!(list.items()[0].time_100ns, 0);
        assert!(!list.move_to(999, 4 * SEC));

        assert!(list.rename(a, "  Alpha  "));
        assert_eq!(list.items().iter().find(|m| m.id == a).unwrap().label, "Alpha");
        assert!(list.rename(a, "x".repeat(95)));
        assert_eq!(
            list.items()
                .iter()
                .find(|m| m.id == a)
                .unwrap()
                .label
                .chars()
                .count(),
            80
        );
        assert!(!list.rename(999, "Nope"));

        assert!(list.remove(c));
        assert!(!list.remove(c));
        assert_eq!(list.items().len(), 2);
    }

    #[test]
    fn snap_hits_misses_and_ties() {
        let mut list = MarkerList::default();
        assert_eq!(list.snap(5 * SEC, SEC), None);

        list.add(10 * SEC, MARKER_COLORS[0], "One");
        list.add(20 * SEC, MARKER_COLORS[1], "Two");

        assert_eq!(list.snap(9 * SEC, SEC), Some(10 * SEC));
        assert_eq!(list.snap(11 * SEC, SEC), Some(10 * SEC));
        assert_eq!(list.snap(10 * SEC, 0), Some(10 * SEC));
        assert_eq!(list.snap(10 * SEC, -1), None);
        // Miss outside radius
        assert_eq!(list.snap(15 * SEC, 4 * SEC), None);
        // Exact tie picks earlier marker
        assert_eq!(list.snap(15 * SEC, 5 * SEC), Some(10 * SEC));
        // Closer to right marker
        assert_eq!(list.snap(16 * SEC, 5 * SEC), Some(20 * SEC));
    }

    #[test]
    fn prev_and_next_navigation() {
        let mut list = MarkerList::default();
        assert_eq!(list.prev(0), None);
        assert_eq!(list.next(0), None);

        list.add(2 * SEC, MARKER_COLORS[0], "A");
        list.add(5 * SEC, MARKER_COLORS[1], "B");
        list.add(5 * SEC, MARKER_COLORS[2], "B2");
        list.add(9 * SEC, MARKER_COLORS[3], "C");

        assert_eq!(list.prev(2 * SEC), None);
        assert_eq!(list.prev(5 * SEC), Some(2 * SEC));
        assert_eq!(list.prev(6 * SEC), Some(5 * SEC));
        assert_eq!(list.prev(20 * SEC), Some(9 * SEC));

        assert_eq!(list.next(0), Some(2 * SEC));
        assert_eq!(list.next(2 * SEC), Some(5 * SEC));
        assert_eq!(list.next(5 * SEC), Some(9 * SEC));
        assert_eq!(list.next(9 * SEC), None);
    }

    #[test]
    fn from_beats_striding_and_edge_cases() {
        let empty = MarkerList::from_beats(&[], 2, MARKER_COLORS[0]);
        assert!(empty.items().is_empty());

        let zero_stride = MarkerList::from_beats(&[SEC, 2 * SEC], 0, MARKER_COLORS[0]);
        assert!(zero_stride.items().is_empty());

        let beats = [0, SEC, 2 * SEC, 3 * SEC, 4 * SEC, 5 * SEC, 6 * SEC];
        let strided = MarkerList::from_beats(&beats, 3, MARKER_COLORS[3]);
        let times: Vec<i64> = strided.items().iter().map(|m| m.time_100ns).collect();
        assert_eq!(times, vec![0, 3 * SEC, 6 * SEC]);
        assert!(strided.items().iter().all(|m| m.color == MARKER_COLORS[3]));

        // Unsorted input is still returned sorted
        let unsorted = MarkerList::from_beats(&[5 * SEC, 1 * SEC, 3 * SEC], 1, MARKER_COLORS[4]);
        let times: Vec<i64> = unsorted.items().iter().map(|m| m.time_100ns).collect();
        assert_eq!(times, vec![1 * SEC, 3 * SEC, 5 * SEC]);
    }

    #[test]
    fn export_chapters_formatting() {
        let mut list = MarkerList::default();
        assert_eq!(list.export_chapters(), "");

        // Does not start at 0 -> auto-prepends 00:00 Intro; empty label -> Chapter N
        list.add(45 * SEC, MARKER_COLORS[0], "Hook");
        list.add(125 * SEC, MARKER_COLORS[1], "");
        list.add((3600 + 5 * 60 + 7) * SEC, MARKER_COLORS[2], "Deep Dive");

        let expected = "\
00:00 Intro
00:45 Hook
02:05 Chapter 2
1:05:07 Deep Dive";
        assert_eq!(list.export_chapters(), expected);

        // Already starts at 0 -> no duplicate 00:00 Intro
        let mut at_zero = MarkerList::default();
        at_zero.add(0, MARKER_COLORS[0], "Start");
        at_zero.add(90 * SEC, MARKER_COLORS[1], "Part 2");
        assert_eq!(at_zero.export_chapters(), "00:00 Start\n01:30 Part 2");
    }
}
