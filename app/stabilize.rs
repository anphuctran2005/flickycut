//! Pure-Rust 2D video stabilization analyzer (zero external dependencies).
//!
//! Uses integer SAD (Sum of Absolute Differences) block matching on small grayscale
//! (luma) frames to estimate global frame-to-frame camera motion `(dx, dy)`,
//! then smooths the cumulative trajectory with a Gaussian-like moving window so
//! shaky handheld footage becomes steady while keeping intentional pans.

/// Estimated camera shift between two consecutive frames (in analysis pixels).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameShift {
    pub dx: f32,
    pub dy: f32,
    /// Match confidence in `0.0..=1.0` (higher means cleaner texture match).
    pub confidence: f32,
}

/// Stabilizer configuration.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StabilizeConfig {
    /// Max pixel search radius in each direction (e.g. `8` for a 160x90 luma frame).
    pub max_shift: i32,
    /// Smoothing window half-size in frames (larger = smoother tripod feel, more crop).
    pub smooth_radius: usize,
    /// Maximum correction allowed as a fraction of frame size (`0.05..=0.25`).
    pub max_crop_ratio: f32,
}

impl Default for StabilizeConfig {
    fn default() -> Self {
        Self {
            max_shift: 8,
            smooth_radius: 10,
            max_crop_ratio: 0.15,
        }
    }
}

/// Per-frame correction output (in pixels and normalized `0..=10000` pose delta).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Correction {
    pub dx: f32,
    pub dy: f32,
}

/// Converts an RGBA8 buffer to a compact grayscale luma buffer (`0..=255`).
pub fn rgba_to_luma(rgba: &[u8], w: u32, h: u32) -> Vec<u8> {
    let n = (w as usize).saturating_mul(h as usize);
    if n == 0 || rgba.len() < n.saturating_mul(4) {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let p = i * 4;
        // BT.709 integer approximation: 0.2126*R + 0.7152*G + 0.0722*B
        let y = (54 * rgba[p] as u32 + 183 * rgba[p + 1] as u32 + 19 * rgba[p + 2] as u32) >> 8;
        out.push(y as u8);
    }
    out
}

/// Estimates global translation `(dx, dy)` moving `prev` -> `curr` via SAD search.
///
/// Positive `dx` means the image content shifted right in `curr` compared to `prev`.
pub fn estimate_shift(prev: &[u8], curr: &[u8], w: u32, h: u32, max_shift: i32) -> FrameShift {
    let wu = w as usize;
    let hu = h as usize;
    let n = wu.saturating_mul(hu);
    if n == 0 || prev.len() < n || curr.len() < n {
        return FrameShift { dx: 0.0, dy: 0.0, confidence: 0.0 };
    }
    let r = max_shift.clamp(1, ((wu.min(hu) / 3) as i32).max(1));
    let margin = r as usize;
    if wu <= margin * 2 || hu <= margin * 2 {
        return FrameShift { dx: 0.0, dy: 0.0, confidence: 0.0 };
    }

    let mut best_dx = 0i32;
    let mut best_dy = 0i32;
    let mut best_sad = u64::MAX;
    let mut zero_sad = 0u64;

    // Sample interior region with stride 2 for speed on larger thumbnails.
    let step = if wu >= 120 { 2 } else { 1 };
    let mut samples = 0u64;

    for dy in -r..=r {
        for dx in -r..=r {
            let mut sad = 0u64;
            let mut count = 0u64;
            let mut y = margin;
            while y < hu - margin {
                let cy = (y as i32 + dy) as usize;
                let mut x = margin;
                while x < wu - margin {
                    let cx = (x as i32 + dx) as usize;
                    let a = prev[y * wu + x] as i32;
                    let b = curr[cy * wu + cx] as i32;
                    sad += (a - b).unsigned_abs() as u64;
                    count += 1;
                    x += step;
                }
                y += step;
            }
            if dx == 0 && dy == 0 {
                zero_sad = sad;
                samples = count;
            }
            if sad < best_sad {
                best_sad = sad;
                best_dx = dx;
                best_dy = dy;
            }
        }
    }

    let avg_err = if samples > 0 { best_sad as f32 / samples as f32 } else { 255.0 };
    let confidence = if best_dx == 0 && best_dy == 0 && zero_sad == 0 {
        1.0
    } else {
        (1.0 - avg_err / 128.0).clamp(0.0, 1.0)
    };
    FrameShift {
        dx: best_dx as f32,
        dy: best_dy as f32,
        confidence,
    }
}

/// Computes per-frame stabilization corrections from a sequence of inter-frame shifts.
///
/// `shifts.len()` is typically `frame_count - 1`. Returned vector has `shifts.len() + 1`
/// corrections (frame 0 stays anchored at `0.0, 0.0` before smoothing).
pub fn smooth_trajectory(shifts: &[FrameShift], w: u32, h: u32, cfg: &StabilizeConfig) -> Vec<Correction> {
    let n = shifts.len() + 1;
    let mut tx = vec![0.0f32; n];
    let mut ty = vec![0.0f32; n];
    for (i, s) in shifts.iter().enumerate() {
        // Ignore ultra-low-confidence shifts so sudden flashes don't pull the camera.
        let wt = if s.confidence >= 0.1 { 1.0 } else { 0.0 };
        tx[i + 1] = tx[i] + s.dx * wt;
        ty[i + 1] = ty[i] + s.dy * wt;
    }

    let rad = cfg.smooth_radius;
    let max_x = (w as f32 * cfg.max_crop_ratio.clamp(0.01, 0.4)).max(0.0);
    let max_y = (h as f32 * cfg.max_crop_ratio.clamp(0.01, 0.4)).max(0.0);

    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let lo = i.saturating_sub(rad);
        let hi = (i + rad).min(n - 1);
        let mut sx = 0.0f32;
        let mut sy = 0.0f32;
        let mut wsum = 0.0f32;
        for j in lo..=hi {
            // Triangular tent kernel: smooth, zero-allocation, fast.
            let dist = i.abs_diff(j) as f32;
            let wt = (rad as f32 + 1.0 - dist).max(0.0);
            sx += tx[j] * wt;
            sy += ty[j] * wt;
            wsum += wt;
        }
        let target_x = if wsum > 0.0 { sx / wsum } else { tx[i] };
        let target_y = if wsum > 0.0 { sy / wsum } else { ty[i] };
        out.push(Correction {
            dx: (target_x - tx[i]).clamp(-max_x, max_x),
            dy: (target_y - ty[i]).clamp(-max_y, max_y),
        });
    }
    out
}

/// Suggests a minimal uniform zoom percentage (`>= 100`) needed to hide black edges
/// produced by the largest stabilization correction.
pub fn recommended_zoom_pct(corrections: &[Correction], w: u32, h: u32) -> u32 {
    if w == 0 || h == 0 || corrections.is_empty() {
        return 100;
    }
    let mut mx = 0.0f32;
    let mut my = 0.0f32;
    for c in corrections {
        mx = mx.max(c.dx.abs());
        my = my.max(c.dy.abs());
    }
    let zx = 1.0 + (2.0 * mx) / w as f32;
    let zy = 1.0 + (2.0 * my) / h as f32;
    (zx.max(zy) * 100.0).ceil().clamp(100.0, 200.0) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn textured_frame(w: usize, h: usize, ox: i32, oy: i32) -> Vec<u8> {
        let mut buf = vec![0u8; w * h];
        for y in 0..h {
            for x in 0..w {
                let gx = x as i32 - ox;
                let gy = y as i32 - oy;
                // Deterministic checkerboard + gradient pattern for unique SAD minimum.
                let v = ((gx.wrapping_mul(17) ^ gy.wrapping_mul(31)) & 0xFF) as u8;
                buf[y * w + x] = v;
            }
        }
        buf
    }

    #[test]
    fn rgba_to_luma_handles_white_black_and_short_buffer() {
        assert!(rgba_to_luma(&[], 4, 4).is_empty());
        assert!(rgba_to_luma(&[0; 8], 4, 4).is_empty());
        let luma = rgba_to_luma(&[255, 255, 255, 255, 0, 0, 0, 255], 2, 1);
        assert_eq!(luma.len(), 2);
        assert!(luma[0] >= 254);
        assert_eq!(luma[1], 0);
    }

    #[test]
    fn estimate_shift_recovers_exact_translation() {
        let (w, h) = (64, 48);
        let f0 = textured_frame(w, h, 0, 0);
        let f1 = textured_frame(w, h, 3, -2);
        let s = estimate_shift(&f0, &f1, w as u32, h as u32, 6);
        assert_eq!(s.dx, 3.0);
        assert_eq!(s.dy, -2.0);
        assert!(s.confidence > 0.95);
    }

    #[test]
    fn smooth_trajectory_reduces_high_frequency_jitter() {
        let jitter = [
            FrameShift { dx: 4.0, dy: 0.0, confidence: 1.0 },
            FrameShift { dx: -4.0, dy: 0.0, confidence: 1.0 },
            FrameShift { dx: 4.0, dy: 0.0, confidence: 1.0 },
            FrameShift { dx: -4.0, dy: 0.0, confidence: 1.0 },
            FrameShift { dx: 4.0, dy: 0.0, confidence: 1.0 },
            FrameShift { dx: -4.0, dy: 0.0, confidence: 1.0 },
        ];
        let corr = smooth_trajectory(&jitter, 160, 90, &StabilizeConfig::default());
        assert_eq!(corr.len(), jitter.len() + 1);
        // Alternating +4/-4 jitter must be strongly countered on odd frames.
        assert!(corr[1].dx < -1.0);
        let z = recommended_zoom_pct(&corr, 160, 90);
        assert!(z > 100 && z <= 130);
    }

    #[test]
    fn degenerate_inputs_are_safe() {
        let s = estimate_shift(&[], &[], 0, 0, 4);
        assert_eq!(s.dx, 0.0);
        assert_eq!(s.confidence, 0.0);
        assert_eq!(recommended_zoom_pct(&[], 160, 90), 100);
    }
}
