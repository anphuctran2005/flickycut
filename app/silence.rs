//! Pure-Rust, zero-dependency silence detection for Smart Auto Cut.
//!
//! Computes frame RMS energy with dual-threshold hysteresis to identify
//! speech spans worth keeping, merges brief pauses, drops isolated transient
//! bursts, and applies configurable padding around each kept segment.

const FLOOR_DB: f32 = -120.0;
const TICKS_PER_SECOND_100NS: u128 = 10_000_000;

/// Configuration for silence detection and span post-processing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SilenceConfig {
    /// Speech starts when frame RMS rises above this level (dBFS).
    pub open_db: f32,
    /// Speech continues until frame RMS falls below this level (dBFS).
    pub close_db: f32,
    /// Silent gaps shorter than this duration are merged into surrounding speech (ms).
    pub min_silence_ms: u32,
    /// Breathing room added before and after each kept span (ms).
    pub pad_ms: u32,
    /// Isolated speech bursts shorter than this duration are dropped (ms).
    pub min_keep_ms: u32,
    /// RMS analysis window size (ms).
    pub window_ms: u32,
}

impl Default for SilenceConfig {
    fn default() -> Self {
        Self {
            open_db: -34.0,
            close_db: -40.0,
            min_silence_ms: 400,
            pad_ms: 80,
            min_keep_ms: 200,
            window_ms: 20,
        }
    }
}

/// Half-open sample frame interval `[start, end)` in mono-frame indices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

/// Converts a level in decibels (dBFS) to a linear amplitude ratio.
///
/// NaN, non-finite values, and levels at or below `-120.0` dB map to `0.0`.
pub fn db_to_lin(db: f32) -> f32 {
    if !db.is_finite() || db <= FLOOR_DB {
        return 0.0;
    }
    10.0_f32.powf(db / 20.0)
}

/// Converts a linear amplitude ratio to decibels (dBFS), floored at `-120.0` dB.
///
/// NaN, non-finite values, zero, and negative values map to `-120.0`.
pub fn lin_to_db(lin: f32) -> f32 {
    if !lin.is_finite() || lin <= 0.0 {
        return FLOOR_DB;
    }
    (20.0 * lin.log10()).max(FLOOR_DB)
}

fn ms_to_frames(ms: u32, sample_rate: u32) -> usize {
    ((sample_rate as u64 * ms as u64 + 500) / 1000) as usize
}

/// Detects non-silent spans worth keeping from interleaved PCM `f32` samples.
///
/// Returns half-open mono frame spans `[start, end)` clamped to `[0, total_frames]`.
/// Returns an empty `Vec` if `samples` is empty, or if `channels` or `sample_rate` is zero.
pub fn detect_keep_spans(
    samples: &[f32],
    channels: usize,
    sample_rate: u32,
    cfg: &SilenceConfig,
) -> Vec<Span> {
    if samples.is_empty() || channels == 0 || sample_rate == 0 {
        return Vec::new();
    }

    let total_frames = samples.len() / channels;
    if total_frames == 0 {
        return Vec::new();
    }

    let window_frames = ms_to_frames(cfg.window_ms, sample_rate).max(1);
    let min_silence_frames = ms_to_frames(cfg.min_silence_ms, sample_rate);
    let pad_frames = ms_to_frames(cfg.pad_ms, sample_rate);
    let min_keep_frames = ms_to_frames(cfg.min_keep_ms, sample_rate);

    let open_lin = db_to_lin(cfg.open_db);
    let close_lin = db_to_lin(cfg.close_db.min(cfg.open_db));

    // Dual-threshold hysteresis pass over RMS windows.
    let mut raw_spans: Vec<Span> = Vec::new();
    let mut active = false;
    let mut active_start = 0usize;

    let mut frame_start = 0usize;
    while frame_start < total_frames {
        let frame_end = (frame_start + window_frames).min(total_frames);
        let mut sum_sq = 0.0_f64;
        let mut sample_count = 0usize;

        for f in frame_start..frame_end {
            let base = f * channels;
            for c in 0..channels {
                let s = samples[base + c];
                let v = if s.is_finite() { s as f64 } else { 0.0 };
                sum_sq += v * v;
                sample_count += 1;
            }
        }

        let rms = if sample_count > 0 {
            (sum_sq / sample_count as f64).sqrt() as f32
        } else {
            0.0
        };

        if !active {
            if rms > open_lin {
                active = true;
                active_start = frame_start;
            }
        } else if rms < close_lin {
            raw_spans.push(Span {
                start: active_start,
                end: frame_start,
            });
            active = false;
        }

        frame_start = frame_end;
    }

    if active {
        raw_spans.push(Span {
            start: active_start,
            end: total_frames,
        });
    }

    if raw_spans.is_empty() {
        return Vec::new();
    }

    // Merge gaps shorter than min_silence_ms.
    let mut merged: Vec<Span> = Vec::with_capacity(raw_spans.len());
    for span in raw_spans {
        if let Some(last) = merged.last_mut()
            && span.start.saturating_sub(last.end) < min_silence_frames
        {
            last.end = span.end;
        } else {
            merged.push(span);
        }
    }

    // Drop isolated bursts shorter than min_keep_ms.
    let kept: Vec<Span> = merged
        .into_iter()
        .filter(|s| s.end.saturating_sub(s.start) >= min_keep_frames)
        .collect();

    if kept.is_empty() {
        return Vec::new();
    }

    // Pad each kept span and merge overlapping or touching padded spans.
    let mut padded: Vec<Span> = Vec::with_capacity(kept.len());
    for span in kept {
        let start = span.start.saturating_sub(pad_frames);
        let end = span.end.saturating_add(pad_frames).min(total_frames);
        if start >= end {
            continue;
        }
        if let Some(last) = padded.last_mut()
            && start <= last.end
        {
            last.end = last.end.max(end);
        } else {
            padded.push(Span { start, end });
        }
    }

    padded
}

/// Converts sample frame spans into `(start, end)` ranges in 100 ns units.
pub fn keep_ranges_100ns(spans: &[Span], sample_rate: u32) -> Vec<(i64, i64)> {
    if sample_rate == 0 {
        return Vec::new();
    }
    let sr = sample_rate as u128;
    spans
        .iter()
        .map(|s| {
            let start = ((s.start as u128 * TICKS_PER_SECOND_100NS) / sr)
                .min(i64::MAX as u128) as i64;
            let end =
                ((s.end as u128 * TICKS_PER_SECOND_100NS) / sr).min(i64::MAX as u128) as i64;
            (start, end)
        })
        .collect()
}

/// Returns the fraction (`0.0..=1.0`) of total frames removed as dead air.
pub fn saved_ratio(spans: &[Span], total_frames: usize) -> f32 {
    if total_frames == 0 {
        return 0.0;
    }
    let kept_frames: usize = spans
        .iter()
        .map(|s| s.end.min(total_frames).saturating_sub(s.start.min(total_frames)))
        .sum();
    let kept = kept_frames.min(total_frames) as f64;
    let total = total_frames as f64;
    ((total - kept) / total).clamp(0.0, 1.0) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: u32 = 1000; // 1 frame == 1 ms for crystal-clear test math

    fn push_level(buf: &mut Vec<f32>, frames: usize, amp: f32) {
        buf.extend(std::iter::repeat_n(amp, frames));
    }

    #[test]
    fn db_lin_conversions_and_nan_safety() {
        assert!((db_to_lin(0.0) - 1.0).abs() < 1e-6);
        assert!((db_to_lin(-20.0) - 0.1).abs() < 1e-6);
        assert_eq!(db_to_lin(-120.0), 0.0);
        assert_eq!(db_to_lin(-150.0), 0.0);
        assert_eq!(db_to_lin(f32::NAN), 0.0);
        assert_eq!(db_to_lin(f32::NEG_INFINITY), 0.0);
        assert_eq!(db_to_lin(f32::INFINITY), 0.0);

        assert!((lin_to_db(1.0) - 0.0).abs() < 1e-5);
        assert!((lin_to_db(0.1) - (-20.0)).abs() < 1e-4);
        assert_eq!(lin_to_db(0.0), -120.0);
        assert_eq!(lin_to_db(-0.5), -120.0);
        assert_eq!(lin_to_db(1e-10), -120.0);
        assert_eq!(lin_to_db(f32::NAN), -120.0);
        assert_eq!(lin_to_db(f32::INFINITY), -120.0);
        assert_eq!(lin_to_db(f32::NEG_INFINITY), -120.0);
    }

    #[test]
    fn invalid_and_empty_inputs_return_empty() {
        let cfg = SilenceConfig::default();
        assert!(detect_keep_spans(&[], 1, SR, &cfg).is_empty());
        assert!(detect_keep_spans(&[0.5; 100], 0, SR, &cfg).is_empty());
        assert!(detect_keep_spans(&[0.5; 100], 1, 0, &cfg).is_empty());
        assert!(detect_keep_spans(&[0.5], 2, SR, &cfg).is_empty());
    }

    #[test]
    fn all_silence_returns_empty() {
        let cfg = SilenceConfig::default();
        let samples = vec![0.0_f32; 2000];
        assert!(detect_keep_spans(&samples, 1, SR, &cfg).is_empty());
        assert_eq!(saved_ratio(&[], 2000), 1.0);
    }

    #[test]
    fn all_speech_keeps_full_range() {
        let cfg = SilenceConfig::default();
        let samples = vec![0.5_f32; 2000];
        let spans = detect_keep_spans(&samples, 1, SR, &cfg);
        assert_eq!(spans, vec![Span { start: 0, end: 2000 }]);
        assert_eq!(saved_ratio(&spans, 2000), 0.0);
    }

    #[test]
    fn alternating_speech_silence_speech_with_hysteresis() {
        let cfg = SilenceConfig::default();
        let mut samples = Vec::new();
        // -37 dB sits strictly between close_db (-40 dB) and open_db (-34 dB).
        let mid_amp = db_to_lin(-37.0);
        let loud_amp = db_to_lin(-20.0);
        let quiet_amp = 0.0;

        // 500 ms silence, 300 ms loud, 200 ms mid (stays open!), 600 ms silence, 200 ms mid (stays closed!), 400 ms loud, 500 ms silence
        push_level(&mut samples, 500, quiet_amp);
        push_level(&mut samples, 300, loud_amp); // 500..800
        push_level(&mut samples, 200, mid_amp); // 800..1000 (kept active by hysteresis)
        push_level(&mut samples, 600, quiet_amp); // 1000..1600 (gap > 400 ms)
        push_level(&mut samples, 200, mid_amp); // 1600..1800 (does NOT open gate)
        push_level(&mut samples, 400, loud_amp); // 1800..2200
        push_level(&mut samples, 500, quiet_amp); // 2200..2700

        let spans = detect_keep_spans(&samples, 1, SR, &cfg);
        assert_eq!(
            spans,
            vec![
                Span {
                    start: 500 - 80,
                    end: 1000 + 80
                },
                Span {
                    start: 1800 - 80,
                    end: 2200 + 80
                },
            ]
        );
    }

    #[test]
    fn padding_merges_overlapping_spans() {
        let cfg = SilenceConfig {
            min_silence_ms: 100, // don't merge raw 120 ms gap
            pad_ms: 80,          // 80 + 80 = 160 ms >= 120 ms -> padded spans overlap & merge
            min_keep_ms: 200,
            ..SilenceConfig::default()
        };
        let mut samples = Vec::new();
        push_level(&mut samples, 200, 0.0);
        push_level(&mut samples, 400, 0.5); // 200..600
        push_level(&mut samples, 120, 0.0); // 600..720
        push_level(&mut samples, 400, 0.5); // 720..1120
        push_level(&mut samples, 200, 0.0); // 1120..1320

        let spans = detect_keep_spans(&samples, 1, SR, &cfg);
        assert_eq!(
            spans,
            vec![Span {
                start: 120,
                end: 1200
            }]
        );
    }

    #[test]
    fn short_cough_rejected_and_clamped_padding() {
        let cfg = SilenceConfig::default();
        let mut samples = Vec::new();
        push_level(&mut samples, 500, 0.0);
        push_level(&mut samples, 120, 0.8); // isolated 120 ms cough < 200 ms min_keep_ms
        push_level(&mut samples, 600, 0.0);
        push_level(&mut samples, 300, 0.5); // 1220..1520, padded end clamped to 1540

        push_level(&mut samples, 20, 0.0); // total 1540

        let spans = detect_keep_spans(&samples, 1, SR, &cfg);
        assert_eq!(
            spans,
            vec![Span {
                start: 1140,
                end: 1540
            }]
        );
    }

    #[test]
    fn brief_pause_merged_into_speech() {
        let cfg = SilenceConfig::default();
        let mut samples = Vec::new();
        push_level(&mut samples, 300, 0.0);
        push_level(&mut samples, 140, 0.5); // 300..440
        push_level(&mut samples, 200, 0.0); // 440..640 (< 400 ms min_silence_ms)
        push_level(&mut samples, 140, 0.5); // 640..780
        push_level(&mut samples, 300, 0.0);

        let spans = detect_keep_spans(&samples, 1, SR, &cfg);
        assert_eq!(
            spans,
            vec![Span {
                start: 220,
                end: 860
            }]
        );
    }

    #[test]
    fn stereo_and_nan_inf_safety() {
        let cfg = SilenceConfig::default();
        let mut samples = Vec::new();
        // Stereo: 2 samples per frame.
        for _ in 0..400 {
            samples.push(f32::NAN);
            samples.push(f32::INFINITY);
        }
        // Speech only on right channel.
        for _ in 0..300 {
            samples.push(0.0);
            samples.push(0.5);
        }
        for _ in 0..400 {
            samples.push(f32::NEG_INFINITY);
            samples.push(f32::NAN);
        }

        let spans = detect_keep_spans(&samples, 2, SR, &cfg);
        assert_eq!(spans, vec![Span { start: 320, end: 780 }]);
    }

    #[test]
    fn keep_ranges_100ns_conversion() {
        let spans = vec![
            Span {
                start: 0,
                end: 48_000,
            },
            Span {
                start: 72_000,
                end: 96_000,
            },
        ];
        assert_eq!(
            keep_ranges_100ns(&spans, 48_000),
            vec![(0, 10_000_000), (15_000_000, 20_000_000)]
        );
        assert!(keep_ranges_100ns(&spans, 0).is_empty());
    }

    #[test]
    fn saved_ratio_bounds_and_accuracy() {
        assert_eq!(saved_ratio(&[], 0), 0.0);
        assert_eq!(saved_ratio(&[], 100), 1.0);
        let spans = vec![
            Span { start: 10, end: 35 },
            Span { start: 60, end: 85 },
        ];
        assert!((saved_ratio(&spans, 100) - 0.5).abs() < 1e-6);
        assert_eq!(
            saved_ratio(&[Span { start: 0, end: 150 }], 100),
            0.0
        );
    }
}
