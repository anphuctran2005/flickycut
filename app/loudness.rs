//! Audio loudness normalization (LUFS-lite) and automatic voice-over ducking.
//!
//! Pure Rust, zero external dependencies, edition 2024. Safe for reuse by both
//! the desktop application and Android `flickycut_core` without platform-specific
//! or `crate::*` imports.

use std::f32::consts::PI;

/// Target integrated loudness for social video (YouTube, TikTok, Reels).
pub const TARGET_SOCIAL_LUFS: f32 = -14.0;
/// Target integrated loudness for podcasts and long-form spoken content.
pub const TARGET_PODCAST_LUFS: f32 = -16.0;
/// Target integrated loudness for isolated voice-over tracks.
pub const TARGET_VOICE_LUFS: f32 = -18.0;
/// True-peak safety ceiling in dBTP.
pub const CEILING_DBTP: f32 = -1.0;

/// EBU R128 absolute silence gate threshold in LUFS.
const ABSOLUTE_GATE_LUFS: f64 = -70.0;
/// EBU R128 relative gate offset below ungated mean loudness in dB.
const RELATIVE_GATE_OFFSET_DB: f64 = -10.0;
/// EBU R128 / ITU-R BS.1770 loudness offset constant.
const LUFS_OFFSET: f64 = -0.691;
/// Approximate K-weighting low-cut frequency in Hz (single-pole high-pass).
const HIGH_PASS_HZ: f64 = 60.0;
/// Gated RMS measurement block duration in milliseconds.
const BLOCK_MS: u64 = 400;
/// Minimum / maximum recommended gain adjustment in dB.
const MAX_GAIN_DB: f32 = 24.0;
/// Finite floor used for silence in dB / LUFS reporting.
const FLOOR_DB: f32 = -120.0;

/// Result of a loudness measurement and gain recommendation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LoudnessReport {
    /// Estimated integrated loudness in LUFS-lite.
    pub lufs: f32,
    /// Peak sample magnitude in dBFS (finite samples only).
    pub peak_db: f32,
    /// Recommended gain adjustment in dB (clamped and ceiling-safe).
    pub gain_db: f32,
    /// Linear multiplier corresponding to `gain_db`.
    pub gain_lin: f32,
}

#[inline]
fn db_to_lin(db: f32) -> f32 {
    10.0_f32.powf(db / 20.0)
}

#[inline]
fn lin_to_db(lin: f32) -> f32 {
    if lin > 0.0 && lin.is_finite() {
        20.0 * lin.log10()
    } else {
        FLOOR_DB
    }
}

#[inline]
fn mean_sq_to_lufs(ms: f64) -> f64 {
    if ms > 0.0 && ms.is_finite() {
        LUFS_OFFSET + 10.0 * ms.log10()
    } else {
        FLOOR_DB as f64
    }
}

/// Measure integrated loudness (LUFS-lite) and sample peak for interleaved PCM
/// audio, and compute a peak-safe gain recommendation toward `target_lufs`.
///
/// Uses a lightweight single-pole high-pass pre-filter (~60 Hz) to approximate
/// EBU R128 K-weighting low-cut so sub-bass rumble does not skew loudness,
/// followed by 400 ms blocks with absolute (`-70` LUFS) and relative (`-10` dB)
/// gating.
///
/// Non-finite samples (`NaN`, `Inf`) are ignored safely. For silent, empty, or
/// invalid-geometry inputs, returns `lufs <= -70.0` and a neutral gain
/// (`gain_db == 0.0`, `gain_lin == 1.0`).
pub fn measure_loudness(
    samples: &[f32],
    channels: usize,
    sample_rate: u32,
    target_lufs: f32,
) -> LoudnessReport {
    let silent = LoudnessReport {
        lufs: FLOOR_DB,
        peak_db: FLOOR_DB,
        gain_db: 0.0,
        gain_lin: 1.0,
    };

    if samples.is_empty() || channels == 0 || sample_rate == 0 {
        return silent;
    }

    let total_frames = samples.len() / channels;
    if total_frames == 0 {
        return silent;
    }

    // Measure sample peak (ignoring NaN/Inf).
    let mut peak = 0.0_f32;
    for &s in &samples[..total_frames * channels] {
        let a = s.abs();
        if a.is_finite() && a > peak {
            peak = a;
        }
    }
    let peak_db = lin_to_db(peak);

    // Single-pole high-pass pre-filter (~60 Hz): y[n] = alpha * (y[n-1] + x[n] - x[n-1]).
    let sr = sample_rate as f64;
    let rc = 1.0 / (2.0 * (PI as f64) * HIGH_PASS_HZ);
    let dt = 1.0 / sr;
    let alpha = rc / (rc + dt);

    let mut prev_x = vec![0.0_f64; channels];
    let mut prev_y = vec![0.0_f64; channels];

    // 400 ms non-overlapping gated blocks (or the full clip if shorter).
    let block_frames = ((sample_rate as u64 * BLOCK_MS) / 1000)
        .max(1)
        .min(total_frames as u64) as usize;

    let mut block_means = Vec::with_capacity(total_frames.div_ceil(block_frames));
    let mut frame_idx = 0;

    while frame_idx < total_frames {
        let end_frame = (frame_idx + block_frames).min(total_frames);
        let frames_in_block = end_frame - frame_idx;
        let mut sum_sq = 0.0_f64;

        for f in frame_idx..end_frame {
            let base = f * channels;
            for c in 0..channels {
                let raw = samples[base + c];
                let x = if raw.is_finite() { raw as f64 } else { 0.0 };
                let y = alpha * (prev_y[c] + x - prev_x[c]);
                prev_x[c] = x;
                prev_y[c] = y;
                sum_sq += y * y;
            }
        }

        let mean_sq = sum_sq / (frames_in_block * channels) as f64;
        block_means.push(mean_sq);
        frame_idx = end_frame;
    }

    // Absolute gate: discard blocks below -70.0 LUFS.
    let mut abs_sum = 0.0_f64;
    let mut abs_count = 0usize;
    let mut abs_blocks = Vec::with_capacity(block_means.len());

    for ms in block_means {
        if mean_sq_to_lufs(ms) >= ABSOLUTE_GATE_LUFS {
            abs_sum += ms;
            abs_count += 1;
            abs_blocks.push(ms);
        }
    }

    if abs_count == 0 {
        return LoudnessReport {
            lufs: FLOOR_DB,
            peak_db,
            gain_db: 0.0,
            gain_lin: 1.0,
        };
    }

    // Relative gate: -10.0 dB below the ungated (above-absolute) mean.
    let ungated_mean_sq = abs_sum / abs_count as f64;
    let rel_threshold_lufs = mean_sq_to_lufs(ungated_mean_sq) + RELATIVE_GATE_OFFSET_DB;

    let mut rel_sum = 0.0_f64;
    let mut rel_count = 0usize;
    for ms in abs_blocks {
        if mean_sq_to_lufs(ms) >= rel_threshold_lufs {
            rel_sum += ms;
            rel_count += 1;
        }
    }

    let final_mean_sq = if rel_count > 0 {
        rel_sum / rel_count as f64
    } else {
        ungated_mean_sq
    };

    let lufs = mean_sq_to_lufs(final_mean_sq) as f32;
    if !lufs.is_finite() || lufs <= ABSOLUTE_GATE_LUFS as f32 {
        return LoudnessReport {
            lufs: FLOOR_DB,
            peak_db,
            gain_db: 0.0,
            gain_lin: 1.0,
        };
    }

    let desired_gain_db = if target_lufs.is_finite() {
        (target_lufs - lufs).clamp(-MAX_GAIN_DB, MAX_GAIN_DB)
    } else {
        0.0
    };

    // Cap gain so the sample peak never exceeds CEILING_DBTP (-1.0 dBTP).
    let max_safe_gain_db = CEILING_DBTP - peak_db;
    let gain_db = desired_gain_db.min(max_safe_gain_db);
    let gain_lin = db_to_lin(gain_db);

    LoudnessReport {
        lufs,
        peak_db,
        gain_db,
        gain_lin,
    }
}

/// Apply linear gain `gain_lin` to `samples` in place.
///
/// Branchless loop that multiplies finite samples and clamps any `NaN` or `Inf`
/// (whether present in input or introduced by overflow) to `0.0`.
pub fn normalize_in_place(samples: &mut [f32], gain_lin: f32) {
    let g = if gain_lin.is_finite() { gain_lin } else { 0.0 };
    for s in samples.iter_mut() {
        let v = *s * g;
        *s = if v.is_finite() { v } else { 0.0 };
    }
}

/// Compute a smooth per-block gain envelope (`duck_lin..=1.0`) for ducking
/// background music whenever a voice track exceeds `threshold_db`.
///
/// Uses exponential attack/release smoothing per block to prevent pumping and
/// clicking. `duck_db` is expected to be negative (e.g. `-12.0` dB); positive
/// values are clamped to `0.0` dB (no ducking).
pub fn duck_envelope(
    voice_samples: &[f32],
    channels: usize,
    sample_rate: u32,
    block_ms: u32,
    threshold_db: f32,
    duck_db: f32,
    attack_ms: u32,
    release_ms: u32,
) -> Vec<f32> {
    if voice_samples.is_empty() || channels == 0 || sample_rate == 0 || block_ms == 0 {
        return Vec::new();
    }

    let total_frames = voice_samples.len() / channels;
    if total_frames == 0 {
        return Vec::new();
    }

    let block_frames = ((sample_rate as u64 * block_ms as u64) / 1000).max(1) as usize;
    let num_blocks = total_frames.div_ceil(block_frames);

    let duck_lin = if duck_db.is_finite() {
        db_to_lin(duck_db.min(0.0)).clamp(0.0, 1.0)
    } else {
        1.0
    };

    let dt_ms = block_ms as f32;
    let attack_coeff = if attack_ms == 0 {
        0.0
    } else {
        (-dt_ms / attack_ms as f32).exp()
    };
    let release_coeff = if release_ms == 0 {
        0.0
    } else {
        (-dt_ms / release_ms as f32).exp()
    };

    let mut env_out = Vec::with_capacity(num_blocks);
    let mut current = 1.0_f32;
    let mut frame_idx = 0;

    while frame_idx < total_frames {
        let end_frame = (frame_idx + block_frames).min(total_frames);
        let frames_in_block = end_frame - frame_idx;
        let mut sum_sq = 0.0_f64;

        for f in frame_idx..end_frame {
            let base = f * channels;
            for c in 0..channels {
                let raw = voice_samples[base + c];
                let x = if raw.is_finite() { raw as f64 } else { 0.0 };
                sum_sq += x * x;
            }
        }

        let rms = (sum_sq / (frames_in_block * channels) as f64).sqrt() as f32;
        let level_db = lin_to_db(rms);
        let target = if level_db >= threshold_db {
            duck_lin
        } else {
            1.0
        };

        let coeff = if target < current {
            attack_coeff
        } else {
            release_coeff
        };
        current = (coeff * current + (1.0 - coeff) * target).clamp(duck_lin, 1.0);
        env_out.push(current);

        frame_idx = end_frame;
    }

    env_out
}

/// Apply a per-block gain envelope (such as from [`duck_envelope`]) to
/// interleaved background `music` samples in place.
///
/// Linearly interpolates between adjacent envelope points inside each block so
/// gain transitions remain click-free.
pub fn apply_envelope(
    music: &mut [f32],
    channels: usize,
    sample_rate: u32,
    block_ms: u32,
    env: &[f32],
) {
    if music.is_empty() || channels == 0 || sample_rate == 0 || block_ms == 0 || env.is_empty() {
        return;
    }

    let total_frames = music.len() / channels;
    if total_frames == 0 {
        return;
    }

    let block_frames = ((sample_rate as u64 * block_ms as u64) / 1000).max(1) as usize;
    let last_idx = env.len() - 1;
    let mut frame_idx = 0;
    let mut block_idx = 0usize;

    while frame_idx < total_frames {
        let end_frame = (frame_idx + block_frames).min(total_frames);
        let frames_in_block = end_frame - frame_idx;

        let raw_g0 = env[block_idx.min(last_idx)];
        let raw_g1 = env[(block_idx + 1).min(last_idx)];
        let g0 = if raw_g0.is_finite() { raw_g0 } else { 1.0 };
        let g1 = if raw_g1.is_finite() { raw_g1 } else { 1.0 };
        let inv_len = 1.0 / frames_in_block as f32;

        for local in 0..frames_in_block {
            let t = local as f32 * inv_len;
            let g = g0 + (g1 - g0) * t;
            let base = (frame_idx + local) * channels;
            for c in 0..channels {
                let v = music[base + c] * g;
                music[base + c] = if v.is_finite() { v } else { 0.0 };
            }
        }

        frame_idx = end_frame;
        block_idx += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine_wave(amp: f32, freq_hz: f32, sample_rate: u32, duration_s: f32, channels: usize) -> Vec<f32> {
        let frames = (sample_rate as f32 * duration_s) as usize;
        let mut out = Vec::with_capacity(frames * channels);
        for i in 0..frames {
            let s = amp * (2.0 * PI * freq_hz * i as f32 / sample_rate as f32).sin();
            for _ in 0..channels {
                out.push(s);
            }
        }
        out
    }

    #[test]
    fn silence_and_degenerate_inputs_are_safe() {
        let silence = vec![0.0_f32; 48_000 * 2];
        let r = measure_loudness(&silence, 2, 48_000, TARGET_SOCIAL_LUFS);
        assert!(r.lufs <= -70.0, "expected lufs <= -70, got {}", r.lufs);
        assert_eq!(r.gain_lin, 1.0);
        assert_eq!(r.gain_db, 0.0);

        let empty = measure_loudness(&[], 2, 48_000, TARGET_SOCIAL_LUFS);
        assert!(empty.lufs <= -70.0);
        assert_eq!(empty.gain_lin, 1.0);

        let zero_ch = measure_loudness(&silence, 0, 48_000, TARGET_SOCIAL_LUFS);
        assert!(zero_ch.lufs <= -70.0);
        assert_eq!(zero_ch.gain_lin, 1.0);

        let zero_sr = measure_loudness(&silence, 2, 0, TARGET_SOCIAL_LUFS);
        assert!(zero_sr.lufs <= -70.0);
        assert_eq!(zero_sr.gain_lin, 1.0);
    }

    #[test]
    fn loud_vs_quiet_sine_wave_accuracy() {
        let sr = 48_000;
        let loud = sine_wave(0.5, 1_000.0, sr, 2.0, 2);
        let quiet = sine_wave(0.05, 1_000.0, sr, 2.0, 2);

        let r_loud = measure_loudness(&loud, 2, sr, TARGET_SOCIAL_LUFS);
        let r_quiet = measure_loudness(&quiet, 2, sr, TARGET_SOCIAL_LUFS);

        // 10x amplitude ratio should be ~20 dB difference.
        let diff = r_loud.lufs - r_quiet.lufs;
        assert!(
            (diff - 20.0).abs() < 0.5,
            "expected ~20 dB diff, got {diff} (loud={}, quiet={})",
            r_loud.lufs,
            r_quiet.lufs
        );

        // Quiet signal should get positive boost; loud signal should get attenuated.
        assert!(r_quiet.gain_db > 0.0, "expected boost, got {}", r_quiet.gain_db);
        assert!(r_loud.gain_db < 0.0, "expected cut, got {}", r_loud.gain_db);

        // Verify normalized quiet signal hits near target.
        let mut norm_quiet = quiet.clone();
        normalize_in_place(&mut norm_quiet, r_quiet.gain_lin);
        let r_after = measure_loudness(&norm_quiet, 2, sr, TARGET_SOCIAL_LUFS);
        assert!(
            (r_after.lufs - TARGET_SOCIAL_LUFS).abs() < 0.5,
            "expected ~{TARGET_SOCIAL_LUFS} LUFS after normalize, got {}",
            r_after.lufs
        );
    }

    #[test]
    fn high_pass_attenuates_sub_bass_rumble() {
        let sr = 48_000;
        let rumble = sine_wave(0.5, 20.0, sr, 2.0, 1);
        let mid = sine_wave(0.5, 1_000.0, sr, 2.0, 1);

        let r_rumble = measure_loudness(&rumble, 1, sr, TARGET_SOCIAL_LUFS);
        let r_mid = measure_loudness(&mid, 1, sr, TARGET_SOCIAL_LUFS);
        assert!(
            r_mid.lufs - r_rumble.lufs > 6.0,
            "expected high-pass to attenuate 20 Hz rumble significantly: mid={}, rumble={}",
            r_mid.lufs,
            r_rumble.lufs
        );
    }

    #[test]
    fn peak_ceiling_enforcement() {
        let sr = 48_000;
        // Signal with a single full-scale spike (0 dBFS) and mostly quiet audio.
        let mut audio = sine_wave(0.02, 1_000.0, sr, 2.0, 1);
        audio[sr as usize] = 1.0;

        let r = measure_loudness(&audio, 1, sr, TARGET_SOCIAL_LUFS);
        assert!(
            r.peak_db + r.gain_db <= CEILING_DBTP + 1e-4,
            "peak {} + gain {} exceeded ceiling {}",
            r.peak_db,
            r.gain_db,
            CEILING_DBTP
        );

        normalize_in_place(&mut audio, r.gain_lin);
        let peak_after = audio
            .iter()
            .copied()
            .map(f32::abs)
            .fold(0.0_f32, f32::max);
        assert!(
            lin_to_db(peak_after) <= CEILING_DBTP + 1e-3,
            "post-normalize peak {} dB exceeded ceiling {}",
            lin_to_db(peak_after),
            CEILING_DBTP
        );
    }

    #[test]
    fn nan_and_inf_safety() {
        let sr = 48_000;
        let mut audio = sine_wave(0.1, 440.0, sr, 1.0, 1);
        audio[10] = f32::NAN;
        audio[20] = f32::INFINITY;
        audio[30] = f32::NEG_INFINITY;

        let r = measure_loudness(&audio, 1, sr, TARGET_PODCAST_LUFS);
        assert!(r.lufs.is_finite());
        assert!(r.peak_db.is_finite());
        assert!(r.gain_db.is_finite());
        assert!(r.gain_lin.is_finite());

        normalize_in_place(&mut audio, r.gain_lin);
        assert!(audio.iter().all(|s| s.is_finite()));
        assert_eq!(audio[10], 0.0);
        assert_eq!(audio[20], 0.0);
        assert_eq!(audio[30], 0.0);

        // NaN gain must not corrupt buffer.
        normalize_in_place(&mut audio, f32::NAN);
        assert!(audio.iter().all(|&s| s == 0.0));
    }

    #[test]
    fn duck_envelope_dips_on_voice_and_recovers_in_silence() {
        let sr = 16_000;
        let block_ms = 20;
        let mut voice = vec![0.0_f32; sr as usize]; // 1s silence
        let speech = sine_wave(0.4, 300.0, sr, 1.0, 1);
        voice.extend_from_slice(&speech); // 1s voice
        voice.extend(std::iter::repeat_n(0.0_f32, sr as usize * 2)); // 2s silence

        let duck_db = -12.0;
        let duck_lin = db_to_lin(duck_db);
        let env = duck_envelope(&voice, 1, sr, block_ms, -26.0, duck_db, 20, 200);

        assert!(!env.is_empty());
        assert!(env.iter().all(|&g| g >= duck_lin - 1e-5 && g <= 1.0 + 1e-5));

        // Initial silence stays at 1.0.
        assert!((env[10] - 1.0).abs() < 1e-4);

        // Middle of voice section is strongly ducked.
        let mid_voice = (1.5 * 1000.0 / block_ms as f32) as usize;
        assert!(
            env[mid_voice] < duck_lin + 0.05,
            "expected ducked gain near {duck_lin}, got {}",
            env[mid_voice]
        );

        // Late silence recovers close to 1.0.
        let last = *env.last().unwrap();
        assert!(
            last > 0.99,
            "expected recovery near 1.0, got {last}"
        );
    }

    #[test]
    fn duck_envelope_attack_faster_than_release() {
        let sr = 16_000;
        let block_ms = 10;
        // 0.1s silence, 0.5s voice, 0.5s silence
        let mut voice = vec![0.0_f32; sr as usize / 10];
        let speech = sine_wave(0.5, 400.0, sr, 0.5, 1);
        voice.extend_from_slice(&speech);
        voice.extend(std::iter::repeat_n(0.0_f32, sr as usize / 2));

        let env = duck_envelope(&voice, 1, sr, block_ms, -26.0, -12.0, 20, 250);

        let voice_start_blk = 10;
        let voice_end_blk = 60;

        // Measure drop 3 blocks (30 ms) into attack vs rise 3 blocks (30 ms) into release.
        let attack_drop = env[voice_start_blk - 1] - env[voice_start_blk + 3];
        let release_rise = env[voice_end_blk + 3] - env[voice_end_blk - 1];

        assert!(
            attack_drop > release_rise * 3.0,
            "expected attack ({attack_drop}) to be much faster than release ({release_rise})"
        );
    }

    #[test]
    fn apply_envelope_scales_music_smoothly() {
        let sr = 16_000;
        let block_ms = 10;
        let mut music = vec![1.0_f32; sr as usize / 10 * 2]; // 100 ms stereo
        let env = vec![1.0, 0.5, 0.5, 1.0, 1.0];

        apply_envelope(&mut music, 2, sr, block_ms, &env);
        assert!(music.iter().all(|s| s.is_finite()));

        // Block 1 (steady 0.5 -> 0.5) should equal 0.5 throughout.
        let block_frames = (sr as u64 * block_ms as u64 / 1000) as usize;
        let b1_start = block_frames * 2;
        assert!((music[b1_start] - 0.5).abs() < 1e-5);
        assert!((music[b1_start + block_frames] - 0.5).abs() < 1e-5);

        // Block 0 interpolates down from 1.0 to 0.5.
        assert!((music[0] - 1.0).abs() < 1e-5);
        assert!(music[block_frames] < 0.8 && music[block_frames] > 0.7);
    }
}
