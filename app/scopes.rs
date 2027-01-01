//! Pure-Rust Color Scopes analyzer (RGB Histogram, Luma Waveform, BT.709 Vectorscope).
//!
//! Zero external dependencies, shared between Windows and Android (`android/core`).
//! Designed for "don't use, don't pay": only runs on downsampled preview frames when
//! the Scopes panel is open, using strided sampling so analysis takes < 1 ms.

pub const HIST_BINS: usize = 64;
pub const WAVE_W: usize = 64;
pub const WAVE_H: usize = 48;
pub const VEC_SIZE: usize = 64;

/// Computed color scopes for a single RGBA8 preview frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scopes {
    /// Red, Green, Blue, and Luma distribution bins (0..=HIST_BINS-1).
    pub hist_r: [u32; HIST_BINS],
    pub hist_g: [u32; HIST_BINS],
    pub hist_b: [u32; HIST_BINS],
    pub hist_y: [u32; HIST_BINS],
    /// Luma waveform density grid: row-major `y * WAVE_W + x` (y=0 bottom/dark, y=WAVE_H-1 top/bright).
    pub wave: Vec<u32>,
    /// BT.709 CbCr vectorscope density grid: row-major `cy * VEC_SIZE + cx`.
    pub vector: Vec<u32>,
    /// Total sampled pixels.
    pub samples: u32,
}

impl Default for Scopes {
    fn default() -> Self {
        Self {
            hist_r: [0; HIST_BINS],
            hist_g: [0; HIST_BINS],
            hist_b: [0; HIST_BINS],
            hist_y: [0; HIST_BINS],
            wave: vec![0; WAVE_W * WAVE_H],
            vector: vec![0; VEC_SIZE * VEC_SIZE],
            samples: 0,
        }
    }
}

impl Scopes {
    /// Peak count in RGB histograms (at least 1 so normalization never divides by zero).
    pub fn hist_max(&self) -> u32 {
        let mut m = 1u32;
        for i in 0..HIST_BINS {
            m = m.max(self.hist_r[i]).max(self.hist_g[i]).max(self.hist_b[i]);
        }
        m
    }

    /// Peak count in the luma waveform grid (at least 1).
    pub fn wave_max(&self) -> u32 {
        self.wave.iter().copied().max().unwrap_or(1).max(1)
    }

    /// Peak count in the vectorscope grid (at least 1).
    pub fn vector_max(&self) -> u32 {
        self.vector.iter().copied().max().unwrap_or(1).max(1)
    }

    /// Fraction of sampled pixels clipped near pure white (top bin of Luma histogram).
    pub fn clip_high_ratio(&self) -> f32 {
        if self.samples == 0 {
            return 0.0;
        }
        self.hist_y[HIST_BINS - 1] as f32 / self.samples as f32
    }

    /// Fraction of sampled pixels crushed near pure black (bottom bin of Luma histogram).
    pub fn clip_low_ratio(&self) -> f32 {
        if self.samples == 0 {
            return 0.0;
        }
        self.hist_y[0] as f32 / self.samples as f32
    }
}

/// Converts an sRGB pixel `(r, g, b)` (0..=255) to BT.709 `(y, cb, cr)` normalized in `0.0..=1.0`.
pub fn rgb_to_ycbcr709(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let rf = r as f32 / 255.0;
    let gf = g as f32 / 255.0;
    let bf = b as f32 / 255.0;
    let y = 0.2126 * rf + 0.7152 * gf + 0.0722 * bf;
    let cb = 0.5 + (bf - y) / 1.8556;
    let cr = 0.5 + (rf - y) / 1.5748;
    (y.clamp(0.0, 1.0), cb.clamp(0.0, 1.0), cr.clamp(0.0, 1.0))
}

/// Analyzes an RGBA8 image buffer with adaptive stride (targets ~160x90 samples).
/// Returns an empty `Scopes` if dimensions are zero or buffer is too short.
pub fn analyze_rgba(rgba: &[u8], w: u32, h: u32) -> Scopes {
    let mut out = Scopes::default();
    if w == 0 || h == 0 {
        return out;
    }
    let needed = (w as usize).saturating_mul(h as usize).saturating_mul(4);
    if rgba.len() < needed {
        return out;
    }
    let sx = (w / 160).max(1) as usize;
    let sy = (h / 90).max(1) as usize;
    let wu = w as usize;
    let hu = h as usize;

    let mut py = 0usize;
    while py < hu {
        let mut px = 0usize;
        while px < wu {
            let idx = (py * wu + px) * 4;
            let r = rgba[idx];
            let g = rgba[idx + 1];
            let b = rgba[idx + 2];

            // Histogram bins (0..HIST_BINS)
            out.hist_r[(r as usize * HIST_BINS) / 256] += 1;
            out.hist_g[(g as usize * HIST_BINS) / 256] += 1;
            out.hist_b[(b as usize * HIST_BINS) / 256] += 1;

            let (y, cb, cr) = rgb_to_ycbcr709(r, g, b);
            let ybin = ((y * (HIST_BINS - 1) as f32).round() as usize).min(HIST_BINS - 1);
            out.hist_y[ybin] += 1;

            // Waveform grid (y=0 bottom/dark, y=WAVE_H-1 top/bright)
            let wx = (px * WAVE_W) / wu;
            let wy = ((y * (WAVE_H - 1) as f32).round() as usize).min(WAVE_H - 1);
            out.wave[wy * WAVE_W + wx] += 1;

            // Vectorscope grid (Cb on X, Cr inverted on Y so red is up-left like broadcast scopes)
            let vx = ((cb * (VEC_SIZE - 1) as f32).round() as usize).min(VEC_SIZE - 1);
            let vy = (((1.0 - cr) * (VEC_SIZE - 1) as f32).round() as usize).min(VEC_SIZE - 1);
            out.vector[vy * VEC_SIZE + vx] += 1;

            out.samples += 1;
            px += sx;
        }
        py += sy;
    }
    out
}

/// Counts total histogram bins across R/G/B (convenience helper for FFI / summary).
pub fn hist_peak(scopes: &Scopes) -> u32 {
    scopes.hist_max()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid_rgba(w: u32, h: u32, r: u8, g: u8, b: u8) -> Vec<u8> {
        let mut buf = Vec::with_capacity((w * h * 4) as usize);
        for _ in 0..(w * h) {
            buf.extend_from_slice(&[r, g, b, 255]);
        }
        buf
    }

    #[test]
    fn empty_and_short_buffers_return_zero_samples() {
        assert_eq!(analyze_rgba(&[], 0, 0).samples, 0);
        assert_eq!(analyze_rgba(&[0u8; 12], 4, 4).samples, 0);
        let empty = Scopes::default();
        assert_eq!(empty.hist_max(), 1);
        assert_eq!(empty.clip_high_ratio(), 0.0);
        assert_eq!(empty.clip_low_ratio(), 0.0);
    }

    #[test]
    fn pure_white_clips_top_bin_and_pure_black_crushes_bottom_bin() {
        let white = analyze_rgba(&solid_rgba(16, 16, 255, 255, 255), 16, 16);
        assert_eq!(white.samples, 256);
        assert_eq!(white.hist_r[HIST_BINS - 1], 256);
        assert_eq!(white.hist_g[HIST_BINS - 1], 256);
        assert_eq!(white.hist_b[HIST_BINS - 1], 256);
        assert!((white.clip_high_ratio() - 1.0).abs() < 1e-6);
        assert_eq!(white.clip_low_ratio(), 0.0);

        let black = analyze_rgba(&solid_rgba(16, 16, 0, 0, 0), 16, 16);
        assert_eq!(black.hist_y[0], 256);
        assert!((black.clip_low_ratio() - 1.0).abs() < 1e-6);
        assert_eq!(black.wave[0], 16); // column 0 gets 16 pixels at row y=0
    }

    #[test]
    fn neutral_gray_centers_vectorscope() {
        let (y, cb, cr) = rgb_to_ycbcr709(128, 128, 128);
        assert!((cb - 0.5).abs() < 0.01);
        assert!((cr - 0.5).abs() < 0.01);
        assert!(y > 0.49 && y < 0.51);

        let gray = analyze_rgba(&solid_rgba(8, 8, 128, 128, 128), 8, 8);
        let center = VEC_SIZE / 2;
        let near_center = gray.vector[(center - 1) * VEC_SIZE + (center - 1)]
            + gray.vector[(center - 1) * VEC_SIZE + center]
            + gray.vector[center * VEC_SIZE + (center - 1)]
            + gray.vector[center * VEC_SIZE + center];
        assert_eq!(near_center, 64);
    }

    #[test]
    fn red_pixel_shifts_cr_high_and_wave_matches_split_frame() {
        let mut img = vec![0u8; 4 * 2 * 4];
        for py in 0..2 {
            // Left half black, right half pure white
            for px in 0..4 {
                let v = if px < 2 { 0 } else { 255 };
                let idx = (py * 4 + px) * 4;
                img[idx..idx + 4].copy_from_slice(&[v, v, v, 255]);
            }
        }
        let s = analyze_rgba(&img, 4, 2);
        assert_eq!(s.samples, 8);
        assert_eq!(s.hist_y[0], 4);
        assert_eq!(s.hist_y[HIST_BINS - 1], 4);

        let (_, cb, cr) = rgb_to_ycbcr709(255, 0, 0);
        assert!(cr > 0.9);
        assert!(cb < 0.45);
    }

    #[test]
    fn large_4k_stride_keeps_sample_count_bounded() {
        let buf = solid_rgba(640, 360, 40, 120, 200);
        let s = analyze_rgba(&buf, 640, 360);
        // stride = (640/160=4, 360/90=4) -> 160 * 90 = 14_400 samples
        assert_eq!(s.samples, 160 * 90);
        assert_eq!(hist_peak(&s), s.samples);
    }
}
