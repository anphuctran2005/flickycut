//! Pure-Rust Compound Clip (clip ghép) grouping model (zero external dependencies).
//!
//! Lets editors bundle multiple timeline clips/layers/titles into a single named
//! unit that can be muted, moved, renamed, or ungrouped cleanly while keeping every
//! child item's relative offset intact. Shared between Windows and Android (`android/core`).

pub const MAX_COMPOUNDS: usize = 128;
pub const MAX_ITEMS_PER_COMPOUND: usize = 256;

/// A child reference inside a `CompoundClip`, using offsets relative to the group start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompoundItem {
    pub clip_id: u32,
    pub rel_start: i64,
    pub length: i64,
    pub lane: u8,
}

/// A named group of timeline items treated as one compound unit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompoundClip {
    pub id: u32,
    pub name: String,
    pub start: i64,
    pub length: i64,
    pub items: Vec<CompoundItem>,
    pub muted: bool,
    pub opacity: u8,
}

impl CompoundClip {
    /// End timestamp on the parent timeline.
    pub fn end(&self) -> i64 {
        self.start.saturating_add(self.length)
    }

    /// Recomputes `length` from the furthest child item end.
    pub fn recompute_length(&mut self) {
        let mut max_end = 0i64;
        for item in &self.items {
            let e = item.rel_start.saturating_add(item.length.max(0));
            if e > max_end {
                max_end = e;
            }
        }
        self.length = max_end;
    }

    /// Checks whether this compound contains a specific child clip id.
    pub fn contains_clip(&self, clip_id: u32) -> bool {
        self.items.iter().any(|it| it.clip_id == clip_id)
    }
}

/// Collection of compound clips in a project.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CompoundStore {
    next_id: u32,
    groups: Vec<CompoundClip>,
}

impl CompoundStore {
    pub fn new() -> Self {
        Self { next_id: 1, groups: Vec::new() }
    }

    pub fn items(&self) -> &[CompoundClip] {
        &self.groups
    }

    pub fn find(&self, id: u32) -> Option<&CompoundClip> {
        self.groups.iter().find(|g| g.id == id)
    }

    pub fn find_mut(&mut self, id: u32) -> Option<&mut CompoundClip> {
        self.groups.iter_mut().find(|g| g.id == id)
    }

    /// Creates a new compound clip from parent-timeline items `(clip_id, abs_start, length, lane)`.
    /// Returns `Err` if input is empty, exceeds limits, or contains duplicate clip ids.
    pub fn create(
        &mut self,
        name: &str,
        raw_items: &[(u32, i64, i64, u8)],
    ) -> Result<u32, &'static str> {
        if raw_items.is_empty() {
            return Err("compound needs at least one clip");
        }
        if self.groups.len() >= MAX_COMPOUNDS {
            return Err("compound limit reached");
        }
        if raw_items.len() > MAX_ITEMS_PER_COMPOUND {
            return Err("too many clips in compound");
        }

        let mut origin = i64::MAX;
        for (idx, &(cid, start, len, _)) in raw_items.iter().enumerate() {
            if len <= 0 || start < 0 {
                return Err("invalid clip timing");
            }
            if raw_items[..idx].iter().any(|&(other, _, _, _)| other == cid) {
                return Err("duplicate clip in compound");
            }
            if start < origin {
                origin = start;
            }
        }

        let mut items = Vec::with_capacity(raw_items.len());
        let mut max_end = 0i64;
        for &(clip_id, start, length, lane) in raw_items {
            let rel_start = start - origin;
            let rel_end = rel_start.saturating_add(length);
            if rel_end > max_end {
                max_end = rel_end;
            }
            items.push(CompoundItem { clip_id, rel_start, length, lane });
        }

        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        let clean_name: String = name.trim().chars().take(64).collect();
        let label = if clean_name.is_empty() {
            format!("Compound {id}")
        } else {
            clean_name
        };

        self.groups.push(CompoundClip {
            id,
            name: label,
            start: origin,
            length: max_end,
            items,
            muted: false,
            opacity: 100,
        });
        Ok(id)
    }

    /// Renames an existing compound clip. Returns `true` if found.
    pub fn rename(&mut self, id: u32, new_name: &str) -> bool {
        let Some(g) = self.find_mut(id) else {
            return false;
        };
        let clean: String = new_name.trim().chars().take(64).collect();
        if !clean.is_empty() {
            g.name = clean;
        }
        true
    }

    /// Moves a compound clip on the parent timeline (clamped to `>= 0`).
    pub fn move_to(&mut self, id: u32, new_start: i64) -> bool {
        let Some(g) = self.find_mut(id) else {
            return false;
        };
        g.start = new_start.max(0);
        true
    }

    /// Ungroups a compound clip, returning child items flattened back to parent timestamps.
    pub fn ungroup(&mut self, id: u32) -> Option<Vec<(u32, i64, i64, u8)>> {
        let pos = self.groups.iter().position(|g| g.id == id)?;
        let g = self.groups.remove(pos);
        let out = g
            .items
            .into_iter()
            .map(|it| (it.clip_id, g.start.saturating_add(it.rel_start), it.length, it.lane))
            .collect();
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_and_ungroup_preserves_relative_offsets() {
        let mut store = CompoundStore::new();
        let id = store
            .create("Intro", &[(10, 500, 200, 0), (11, 600, 300, 1)])
            .expect("create ok");
        let g = store.find(id).expect("found");
        assert_eq!(g.name, "Intro");
        assert_eq!(g.start, 500);
        assert_eq!(g.length, 400);
        assert_eq!(g.end(), 900);
        assert!(g.contains_clip(11));
        assert!(!g.contains_clip(99));

        assert!(store.move_to(id, 1_000));
        let flat = store.ungroup(id).expect("ungroup ok");
        assert_eq!(flat, vec![(10, 1_000, 200, 0), (11, 1_100, 300, 1)]);
        assert!(store.find(id).is_none());
    }

    #[test]
    fn rejects_empty_duplicates_and_bad_timings() {
        let mut store = CompoundStore::new();
        assert!(store.create("Bad", &[]).is_err());
        assert!(store.create("Dup", &[(1, 0, 100, 0), (1, 100, 100, 0)]).is_err());
        assert!(store.create("Neg", &[(2, -5, 100, 0)]).is_err());
        assert!(store.create("Zero", &[(3, 0, 0, 0)]).is_err());
    }

    #[test]
    fn default_name_rename_and_cap() {
        let mut store = CompoundStore::new();
        let id = store.create("   ", &[(1, 0, 50, 0)]).unwrap();
        assert_eq!(store.find(id).unwrap().name, "Compound 1");
        assert!(store.rename(id, "Main Scene"));
        assert_eq!(store.find(id).unwrap().name, "Main Scene");
        assert!(!store.rename(999, "Ghost"));

        for i in 1..MAX_COMPOUNDS {
            assert!(store.create("", &[(i as u32 + 10, 0, 10, 0)]).is_ok());
        }
        assert!(store.create("Overflow", &[(999, 0, 10, 0)]).is_err());
    }
}
