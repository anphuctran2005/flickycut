//! Beat detection on 48 kHz stereo PCM, pure Rust with no dependencies.
//! Uses a two-band (bass + high) log-compressed onset envelope, tempo autocorrelation (60-180 BPM),
//! and Ellis-style dynamic programming beat tracking.

use crate::timeline::TICKS;

/// Onset frames per second (10 ms hop = 480 samples at 48 kHz).
pub const HOP: i64 = 480;
const RATE: i64 = 100;
const MAX_BINS: usize = 24 * 3600 * RATE as usize;

/// Accumulates two-band energy while a file's 48 kHz stereo PCM is being read.
pub struct Collector {
    low_sq: Vec<f32>,
    high_sq: Vec<f32>,
    lp: f32,
}
impl Collector {
    pub fn new() -> Collector { Collector { low_sq: Vec::new(), high_sq: Vec::new(), lp: 0.0 } }
    /// Adds `n` interleaved stereo frames starting at sample index `first` (at 48 kHz).
    pub fn push(&mut self, first: i64, chunk: &[f32], n: usize) {
        // 1-pole low-pass around 180 Hz to isolate kick/bass transients.
        const ALPHA: f32 = 0.023;
        for i in 0..n {
            let at = first + i as i64;
            if at < 0 { continue; }
            let k = (at / HOP) as usize;
            if k >= MAX_BINS { return; }
            if k >= self.low_sq.len() {
                self.low_sq.resize(k + 1, 0.0);
                self.high_sq.resize(k + 1, 0.0);
            }
            let m = 0.5 * (chunk[i * 2] + chunk[i * 2 + 1]);
            self.lp += ALPHA * (m - self.lp);
            let hp = m - self.lp;
            self.low_sq[k] += self.lp * self.lp;
            self.high_sq[k] += hp * hp;
        }
    }
    /// Returns detected beat timestamps in timeline `TICKS` (relative to the start of the audio file).
    pub fn finish(self) -> Vec<i64> { detect(&self.low_sq, &self.high_sq) }
}

/// Detects beat positions in `TICKS` from per-10ms squared energy sums of the low and high bands.
pub fn detect(low_sq: &[f32], high_sq: &[f32]) -> Vec<i64> {
    let n = low_sq.len().min(high_sq.len());
    if n < 40 { return Vec::new(); }
    let inv = 1.0 / HOP as f32;
    let mut ll = vec![0.0f32; n];
    let mut lh = vec![0.0f32; n];
    let mut peak_e = 0.0f32;
    for i in 0..n {
        let rl = (low_sq[i] * inv).sqrt();
        let rh = (high_sq[i] * inv).sqrt();
        peak_e = peak_e.max(rl).max(rh);
        ll[i] = (1.0 + 20.0 * rl).ln();
        lh[i] = (1.0 + 20.0 * rh).ln();
    }
    if peak_e < 1e-4 { return Vec::new(); }

    let mut raw = vec![0.0f32; n];
    for i in 1..n {
        raw[i] = (ll[i] - ll[i - 1]).max(0.0) * 1.4 + (lh[i] - lh[i - 1]).max(0.0) * 0.6;
    }
    // Subtract local 410 ms mean via prefix sums so sustained loudness does not trigger false beats.
    let mut pref = vec![0.0f64; n + 1];
    for i in 0..n { pref[i + 1] = pref[i] + raw[i] as f64; }
    let mut onset = vec![0.0f64; n];
    let (mut max_o, mut sum_sq) = (0.0f64, 0.0f64);
    for i in 0..n {
        let (a, b) = (i.saturating_sub(20), (i + 21).min(n));
        let mean = (pref[b] - pref[a]) / (b - a) as f64;
        let o = (raw[i] as f64 - mean).max(0.0);
        onset[i] = o;
        if o > max_o { max_o = o; }
        sum_sq += o * o;
    }
    if max_o < 0.01 || sum_sq <= 0.0 { return Vec::new(); }
    let rms = (sum_sq / n as f64).sqrt().max(1e-6);
    for o in onset.iter_mut() { *o /= rms; }

    // Autocorrelation over 60..=180 BPM (lags 33..=100 at 100 Hz) with gentle prior centered at 120 BPM.
    let max_lag = 100.min(n / 2);
    if max_lag < 33 { return Vec::new(); }
    let (mut best_lag, mut best_ac) = (50usize, -1.0f64);
    for lag in 33..=max_lag {
        let mut s = 0.0f64;
        for i in lag..n { s += onset[i] * onset[i - lag]; }
        s /= (n - lag) as f64;
        let bpm = 6000.0 / lag as f64;
        let prior = (-0.5 * ((bpm / 120.0).log2() / 0.85).powi(2)).exp();
        let val = s * prior;
        if val > best_ac { best_ac = val; best_lag = lag; }
    }
    let period = best_lag;

    // Ellis-style dynamic programming beat tracking.
    let lambda = 6.0f64;
    let mut score = vec![0.0f64; n];
    let mut prev = vec![usize::MAX; n];
    let (min_step, max_step) = ((period / 2).max(1), period * 2);
    for t in 0..n {
        let mut best_s = 0.0f64;
        let mut best_p = usize::MAX;
        if t >= min_step {
            let lo = t.saturating_sub(max_step);
            let hi = t - min_step;
            for p in lo..=hi {
                let ratio = (t - p) as f64 / period as f64;
                let cand = score[p] - lambda * ratio.ln().powi(2);
                if cand > best_s { best_s = cand; best_p = p; }
            }
        }
        score[t] = onset[t] + best_s;
        prev[t] = best_p;
    }

    // Backtrack from the highest-scoring beat in the final two periods.
    let tail = n.saturating_sub(max_step);
    let mut cur = tail;
    for i in tail + 1..n { if score[i] > score[cur] { cur = i; } }
    let mut idx = Vec::new();
    while cur != usize::MAX {
        idx.push(cur);
        cur = prev[cur];
    }
    idx.reverse();

    // Refine each beat to the nearest local onset peak within +-30 ms and drop silent frames.
    let tick_per_frame = TICKS / RATE;
    let mut out = Vec::new();
    let mut last_b: Option<usize> = None;
    for mut b in idx {
        let (lo, hi) = (b.saturating_sub(3), (b + 3).min(n - 1));
        for k in lo..=hi { if onset[k] > onset[b] { b = k; } }
        let e = ((low_sq[b] + high_sq[b]) * inv).sqrt();
        if e < peak_e * 0.03 && onset[b] < 0.25 { continue; }
        if let Some(p) = last_b { if b < p + min_step { continue; } }
        last_b = Some(b);
        out.push(b as i64 * tick_per_frame);
    }
    out
}
