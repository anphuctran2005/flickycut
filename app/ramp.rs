//! Pure-Rust speed ramp curve and monotonic cumulative-integration lookup table.
//! Zero external crates and zero platform dependencies so Android `flickycut_core` can reuse it directly.

/// Minimum and maximum speed percentages supported by FlickyCut.
pub const MIN_RAMP_SPEED: u16 = 25;
pub const MAX_RAMP_SPEED: u16 = 400;
/// Normalized domain upper bound for `RampPoint::u`.
pub const RAMP_DOMAIN: u16 = 10_000;
/// Number of integration intervals used by `RampTable`.
pub const RAMP_SAMPLES: usize = 128;

/// A control point on a speed ramp curve: normalized source position `u` (`0..=10000`) and `speed` (`25..=400` percent).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct RampPoint {
    pub u: u16,
    pub speed: u16,
}

/// Variable-speed curve across a clip's source span.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SpeedRamp {
    pub points: Vec<RampPoint>,
    pub smooth: bool,
}

impl SpeedRamp {
    /// Validates control point count (`2..=8`), endpoints (`0` and `10000`), strictly increasing `u`, and speed bounds (`25..=400`).
    pub fn is_valid(&self) -> bool {
        if !(2..=8).contains(&self.points.len()) {
            return false;
        }
        if self.points.first().is_none_or(|p| p.u != 0) {
            return false;
        }
        if self.points.last().is_none_or(|p| p.u != RAMP_DOMAIN) {
            return false;
        }
        self.points.iter().all(|p| (MIN_RAMP_SPEED..=MAX_RAMP_SPEED).contains(&p.speed))
            && self.points.windows(2).all(|w| w[0].u < w[1].u)
    }

    /// Evaluates speed (in percent, clamped to `25.0..=400.0`) at normalized source position `u` (`0.0..=10000.0`).
    pub fn speed_at(&self, u: f64) -> f64 {
        let min_s = MIN_RAMP_SPEED as f64;
        let max_s = MAX_RAMP_SPEED as f64;
        if self.points.is_empty() {
            return 100.0;
        }
        if self.points.len() == 1 {
            return (self.points[0].speed as f64).clamp(min_s, max_s);
        }
        let u = u.clamp(0.0, RAMP_DOMAIN as f64);
        let idx = self.points.partition_point(|p| (p.u as f64) <= u);
        if idx == 0 {
            return (self.points[0].speed as f64).clamp(min_s, max_s);
        }
        if idx >= self.points.len() {
            return (self.points[self.points.len() - 1].speed as f64).clamp(min_s, max_s);
        }
        let a = self.points[idx - 1];
        let b = self.points[idx];
        let du = (b.u - a.u) as f64;
        let raw_t = if du > 0.0 { ((u - a.u as f64) / du).clamp(0.0, 1.0) } else { 0.0 };
        let t = if self.smooth {
            raw_t * raw_t * (3.0 - 2.0 * raw_t)
        } else {
            raw_t
        };
        let s0 = a.speed as f64;
        let s1 = b.speed as f64;
        (s0 + (s1 - s0) * t).clamp(min_s, max_s)
    }
}

/// Precomputed 128-sample cumulative integral mapping between timeline offset and source file offset.
#[derive(Clone, PartialEq, Debug)]
pub struct RampTable {
    src_span: i64,
    timeline_len: i64,
    src_pos: [i64; RAMP_SAMPLES + 1],
    out_pos: [i64; RAMP_SAMPLES + 1],
    speeds: [i64; RAMP_SAMPLES + 1],
}

impl RampTable {
    /// Builds the lookup table for a `SpeedRamp` over `src_span` ticks.
    pub fn build(ramp: &SpeedRamp, src_span: i64) -> Self {
        let src_span = src_span.max(0);
        let mut src_pos = [0i64; RAMP_SAMPLES + 1];
        let mut out_pos = [0i64; RAMP_SAMPLES + 1];
        let mut speeds = [100i64; RAMP_SAMPLES + 1];

        let mut acc = 0.0f64;
        let dsrc = src_span as f64 / RAMP_SAMPLES as f64;
        for k in 0..=RAMP_SAMPLES {
            let u = k as f64 / RAMP_SAMPLES as f64 * RAMP_DOMAIN as f64;
            let s = ramp.speed_at(u);
            speeds[k] = s.round().clamp(MIN_RAMP_SPEED as f64, MAX_RAMP_SPEED as f64) as i64;
            src_pos[k] = if k == RAMP_SAMPLES {
                src_span
            } else {
                (src_span as f64 * (k as f64 / RAMP_SAMPLES as f64)).round() as i64
            };
            if k > 0 {
                let u_mid = (k as f64 - 0.5) / RAMP_SAMPLES as f64 * RAMP_DOMAIN as f64;
                let s_mid = ramp.speed_at(u_mid);
                acc += dsrc * (100.0 / s_mid);
                let val = acc.round() as i64;
                out_pos[k] = val.max(out_pos[k - 1]);
            }
        }
        let timeline_len = out_pos[RAMP_SAMPLES];
        Self { src_span, timeline_len, src_pos, out_pos, speeds }
    }

    /// Total timeline duration produced by integrating the ramp across `src_span`.
    pub fn timeline_len(&self) -> i64 {
        self.timeline_len
    }

    /// Maps timeline offset `t_out` (`0..=timeline_len`) to source offset (`0..=src_span`) in O(log N).
    pub fn file_at(&self, t_out: i64) -> i64 {
        if self.timeline_len <= 0 || self.src_span <= 0 || t_out <= 0 {
            return 0;
        }
        if t_out >= self.timeline_len {
            return self.src_span;
        }
        let i = self.out_pos.partition_point(|&x| x < t_out);
        if i == 0 {
            return 0;
        }
        if i >= self.out_pos.len() {
            return self.src_span;
        }
        let x0 = self.out_pos[i - 1];
        let x1 = self.out_pos[i];
        let y0 = self.src_pos[i - 1];
        let y1 = self.src_pos[i];
        if x1 <= x0 {
            return y0;
        }
        let frac = (t_out - x0) as f64 / (x1 - x0) as f64;
        let y = (y0 as f64 + (y1 - y0) as f64 * frac).round() as i64;
        y.clamp(0, self.src_span)
    }

    /// Inverse mapping: maps source offset `t_src` (`0..=src_span`) to timeline offset (`0..=timeline_len`) in O(log N).
    pub fn time_at(&self, t_src: i64) -> i64 {
        if self.src_span <= 0 || self.timeline_len <= 0 || t_src <= 0 {
            return 0;
        }
        if t_src >= self.src_span {
            return self.timeline_len;
        }
        let i = self.src_pos.partition_point(|&x| x < t_src);
        if i == 0 {
            return 0;
        }
        if i >= self.src_pos.len() {
            return self.timeline_len;
        }
        let x0 = self.src_pos[i - 1];
        let x1 = self.src_pos[i];
        let y0 = self.out_pos[i - 1];
        let y1 = self.out_pos[i];
        if x1 <= x0 {
            return y0;
        }
        let frac = (t_src - x0) as f64 / (x1 - x0) as f64;
        let y = (y0 as f64 + (y1 - y0) as f64 * frac).round() as i64;
        y.clamp(0, self.timeline_len)
    }

    /// Instantaneous speed percentage (`25..=400`) at source offset `t_src`, for `Stretch::set_speed`.
    pub fn speed_at_file(&self, t_src: i64) -> i64 {
        if self.src_span <= 0 || t_src <= 0 {
            return self.speeds[0];
        }
        if t_src >= self.src_span {
            return self.speeds[RAMP_SAMPLES];
        }
        let i = self.src_pos.partition_point(|&x| x < t_src);
        if i == 0 {
            return self.speeds[0];
        }
        if i >= self.src_pos.len() {
            return self.speeds[RAMP_SAMPLES];
        }
        let x0 = self.src_pos[i - 1];
        let x1 = self.src_pos[i];
        let s0 = self.speeds[i - 1];
        let s1 = self.speeds[i];
        if x1 <= x0 {
            return s0;
        }
        let frac = (t_src - x0) as f64 / (x1 - x0) as f64;
        (s0 as f64 + (s1 - s0) as f64 * frac)
            .round()
            .clamp(MIN_RAMP_SPEED as f64, MAX_RAMP_SPEED as f64) as i64
    }
}
