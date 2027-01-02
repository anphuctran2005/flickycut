//! Pure-Rust point / region motion tracking module (zero external dependencies).
//!
//! Uses Sum of Absolute Differences (SAD) template matching to follow an object across
//! grayscale (luma) frames and emit normalized `(x, y)` keyframes (`0..=10000`) ready to
//! drive `Title`, `Sticker`, or `Mask` animations inside `app/motion.rs`.

/// Result of tracking a target point in a single frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrackPoint {
    /// Center position in analysis pixels.
    pub x: f32,
    pub y: f32,
    /// Match confidence in `0.0..=1.0`.
    pub confidence: f32,
    /// Whether the match met `min_confidence`.
    pub ok: bool,
}

/// Tracker configuration.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrackConfig {
    /// Square template patch half-size in pixels (patch width = `2 * half + 1`).
    pub patch_half: i32,
    /// Search radius around the previous position in pixels.
    pub search_radius: i32,
    /// Minimum confidence required to mark a frame `ok = true`.
    pub min_confidence: f32,
}

impl Default for TrackConfig {
    fn default() -> Self {
        Self {
            patch_half: 6,
            search_radius: 14,
            min_confidence: 0.45,
        }
    }
}

/// Tracks a target template from `prev` (centered at `px, py`) into `curr`.
///
/// Uses clamped border sampling so points near frame edges remain safe without panicking.
pub fn track_step(
    prev: &[u8],
    curr: &[u8],
    w: u32,
    h: u32,
    px: i32,
    py: i32,
    cfg: &TrackConfig,
) -> TrackPoint {
    let wu = w as i32;
    let hu = h as i32;
    let total = (w as usize).saturating_mul(h as usize);
    if wu <= 2 || hu <= 2 || prev.len() < total || curr.len() < total {
        return TrackPoint { x: px as f32, y: py as f32, confidence: 0.0, ok: false };
    }

    let ph = cfg.patch_half.clamp(2, 16);
    let sr = cfg.search_radius.clamp(1, 40);
    let max_x = wu - 1;
    let max_y = hu - 1;
    let cx0 = px.clamp(0, max_x);
    let cy0 = py.clamp(0, max_y);

    let mut best_x = cx0;
    let mut best_y = cy0;
    let mut best_sad = u64::MAX;
    let side = (2 * ph + 1) as u64;
    let area = side * side;

    let x_lo = (cx0 - sr).max(0);
    let x_hi = (cx0 + sr).min(max_x);
    let y_lo = (cy0 - sr).max(0);
    let y_hi = (cy0 + sr).min(max_y);

    for sy in y_lo..=y_hi {
        for sx in x_lo..=x_hi {
            let mut sad = 0u64;
            for dy in -ph..=ph {
                let py_i = (cy0 + dy).clamp(0, max_y) as usize;
                let cy_i = (sy + dy).clamp(0, max_y) as usize;
                for dx in -ph..=ph {
                    let px_i = (cx0 + dx).clamp(0, max_x) as usize;
                    let cx_i = (sx + dx).clamp(0, max_x) as usize;
                    let a = prev[py_i * wu as usize + px_i] as i32;
                    let b = curr[cy_i * wu as usize + cx_i] as i32;
                    sad += (a - b).unsigned_abs() as u64;
                }
            }
            if sad < best_sad {
                best_sad = sad;
                best_x = sx;
                best_y = sy;
            }
        }
    }

    let avg_err = best_sad as f32 / area as f32;
    let confidence = (1.0 - avg_err / 128.0).clamp(0.0, 1.0);
    let ok = confidence >= cfg.min_confidence;
    TrackPoint {
        x: best_x as f32,
        y: best_y as f32,
        confidence,
        ok,
    }
}

/// Converts a tracked pixel point `(x, y)` into FlickyCut normalized pose coords `(0..=10000)`.
pub fn to_norm_pose(x: f32, y: f32, w: u32, h: u32) -> (i32, i32) {
    if w <= 1 || h <= 1 {
        return (5_000, 5_000);
    }
    let nx = ((x / (w - 1) as f32).clamp(0.0, 1.0) * 10_000.0).round() as i32;
    let ny = ((y / (h - 1) as f32).clamp(0.0, 1.0) * 10_000.0).round() as i32;
    (nx, ny)
}

/// Tracks a starting point `(start_x, start_y)` across a slice of luma frames.
/// Returns one `TrackPoint` per frame (length == `frames.len()`).
pub fn track_sequence(
    frames: &[&[u8]],
    w: u32,
    h: u32,
    start_x: f32,
    start_y: f32,
    cfg: &TrackConfig,
) -> Vec<TrackPoint> {
    if frames.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(frames.len());
    out.push(TrackPoint {
        x: start_x,
        y: start_y,
        confidence: 1.0,
        ok: true,
    });
    let mut cur_x = start_x.round() as i32;
    let mut cur_y = start_y.round() as i32;

    for i in 1..frames.len() {
        let p = track_step(frames[i - 1], frames[i], w, h, cur_x, cur_y, cfg);
        if p.ok {
            cur_x = p.x.round() as i32;
            cur_y = p.y.round() as i32;
        }
        out.push(p);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_target_frame(w: usize, h: usize, tx: i32, ty: i32) -> Vec<u8> {
        let mut buf = vec![20u8; w * h];
        for y in 0..h {
            for x in 0..w {
                let dx = x as i32 - tx;
                let dy = y as i32 - ty;
                if dx * dx + dy * dy <= 16 {
                    buf[y * w + x] = 240;
                }
            }
        }
        buf
    }

    #[test]
    fn track_step_follows_moving_bright_target() {
        let (w, h) = (64, 48);
        let f0 = make_target_frame(w, h, 20, 20);
        let f1 = make_target_frame(w, h, 25, 17);
        let p = track_step(&f0, &f1, w as u32, h as u32, 20, 20, &TrackConfig::default());
        assert!(p.ok);
        assert_eq!(p.x, 25.0);
        assert_eq!(p.y, 17.0);
        assert!(p.confidence > 0.99);
    }

    #[test]
    fn track_sequence_tracks_multi_frame_path() {
        let (w, h) = (64, 48);
        let f0 = make_target_frame(w, h, 16, 16);
        let f1 = make_target_frame(w, h, 20, 18);
        let f2 = make_target_frame(w, h, 24, 21);
        let frames = [f0.as_slice(), f1.as_slice(), f2.as_slice()];
        let path = track_sequence(&frames, w as u32, h as u32, 16.0, 16.0, &TrackConfig::default());
        assert_eq!(path.len(), 3);
        assert_eq!((path[0].x, path[0].y), (16.0, 16.0));
        assert_eq!((path[1].x, path[1].y), (20.0, 18.0));
        assert_eq!((path[2].x, path[2].y), (24.0, 21.0));
    }

    #[test]
    fn to_norm_pose_maps_corners_and_center() {
        assert_eq!(to_norm_pose(0.0, 0.0, 101, 51), (0, 0));
        assert_eq!(to_norm_pose(50.0, 25.0, 101, 51), (5_000, 5_000));
        assert_eq!(to_norm_pose(100.0, 50.0, 101, 51), (10_000, 10_000));
        assert_eq!(to_norm_pose(0.0, 0.0, 1, 1), (5_000, 5_000));
    }

    #[test]
    fn empty_and_edge_inputs_do_not_panic() {
        assert!(track_sequence(&[], 64, 48, 0.0, 0.0, &TrackConfig::default()).is_empty());
        let p = track_step(&[], &[], 0, 0, 5, 5, &TrackConfig::default());
        assert!(!p.ok);
        assert_eq!(p.confidence, 0.0);

        let f0 = make_target_frame(32, 32, 1, 1);
        let p2 = track_step(&f0, &f0, 32, 32, 0, 0, &TrackConfig::default());
        assert!(p2.ok);
    }
}
