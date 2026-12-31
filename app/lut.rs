//! Pure-Rust color grading types, Adobe/Resolve `.cube` 3D LUT parser, and 1D curve baker.
//! Zero external crates and zero platform dependencies so Android `flickycut_core` can reuse it directly.

/// Maximum accepted `.cube` file size (4 MiB).
pub const MAX_CUBE_BYTES: usize = 4 * 1024 * 1024;
/// Allowed 3D LUT edge size range (N for an N×N×N cube).
pub const MIN_LUT_SIZE: u32 = 2;
pub const MAX_LUT_SIZE: u32 = 65;
/// Maximum control points per curve channel.
pub const MAX_CURVE_POINTS: usize = 8;

/// Advanced color grading state (Curves, 8-band HSL, Lift/Gamma/Gain color wheels).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Grade {
    /// Master, R, G, B curves — up to 8 points each as `(x, y)` in `0..=1000`.
    pub curves: [Vec<(u16, u16)>; 4],
    /// 8 HSL bands (Red, Orange, Yellow, Green, Aqua, Blue, Purple, Magenta): `[hue, sat, lum]` in `-100..=100`.
    pub hsl: [[i8; 3]; 8],
    /// Color wheels (Lift, Gamma, Gain): `[r, g, b, luma]` in `-100..=100`.
    pub wheels: [[i8; 4]; 3],
}

impl Default for Grade {
    fn default() -> Self {
        Self {
            curves: [Vec::new(), Vec::new(), Vec::new(), Vec::new()],
            hsl: [[0; 3]; 8],
            wheels: [[0; 4]; 3],
        }
    }
}

impl Grade {
    /// Returns `true` when all curves, HSL adjustments, and color wheels are at neutral defaults.
    pub fn is_default(&self) -> bool {
        self.curves.iter().all(|c| c.is_empty())
            && self.hsl.iter().all(|b| *b == [0; 3])
            && self.wheels.iter().all(|w| *w == [0; 4])
    }

    /// Validates control point counts, coordinate bounds, and strictly increasing curve `x` values.
    pub fn is_valid(&self) -> bool {
        let curves_ok = self.curves.iter().all(|c| {
            c.len() <= MAX_CURVE_POINTS
                && c.iter().all(|&(x, y)| x <= 1000 && y <= 1000)
                && c.windows(2).all(|w| w[0].0 < w[1].0)
        });
        let hsl_ok = self.hsl.iter().all(|b| b.iter().all(|&v| (-100..=100).contains(&v)));
        let wheels_ok = self.wheels.iter().all(|w| w.iter().all(|&v| (-100..=100).contains(&v)));
        curves_ok && hsl_ok && wheels_ok
    }
}

/// Parsed 3D LUT ready to upload as an RGBA8 3D texture.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Lut3d {
    pub size: u32,
    /// Tightly packed RGBA8 data (`size^3 * 4` bytes, alpha = 255).
    pub rgba: Vec<u8>,
    pub title: String,
}

/// Parses an Adobe/Resolve `.cube` 3D LUT into RGBA8 bytes.
pub fn parse_cube(text: &str) -> Result<Lut3d, String> {
    if text.len() > MAX_CUBE_BYTES {
        return Err(format!("LUT file too large ({} bytes, max {})", text.len(), MAX_CUBE_BYTES));
    }

    let mut title = String::new();
    let mut size: Option<u32> = None;
    let mut domain_min = [0.0f64; 3];
    let mut domain_max = [1.0f64; 3];
    let mut rgba: Vec<u8> = Vec::new();
    let mut entries: usize = 0;

    for (line_no, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(head) = parts.next() else {
            continue;
        };

        if head.eq_ignore_ascii_case("TITLE") {
            let rest = line[head.len()..].trim();
            title = if rest.len() >= 2 && rest.starts_with('"') && rest.ends_with('"') {
                rest[1..rest.len() - 1].to_string()
            } else {
                rest.to_string()
            };
            continue;
        }

        if head.eq_ignore_ascii_case("LUT_3D_SIZE") {
            if size.is_some() {
                return Err(format!("line {}: duplicate LUT_3D_SIZE", line_no + 1));
            }
            let Some(val) = parts.next() else {
                return Err(format!("line {}: missing LUT_3D_SIZE value", line_no + 1));
            };
            if parts.next().is_some() {
                return Err(format!("line {}: unexpected trailing tokens in LUT_3D_SIZE", line_no + 1));
            }
            let n: u32 = val.parse().map_err(|_| format!("line {}: invalid LUT_3D_SIZE '{}'", line_no + 1, val))?;
            if !(MIN_LUT_SIZE..=MAX_LUT_SIZE).contains(&n) {
                return Err(format!("line {}: LUT_3D_SIZE {} out of range {}..={}", line_no + 1, n, MIN_LUT_SIZE, MAX_LUT_SIZE));
            }
            size = Some(n);
            let total = (n as usize) * (n as usize) * (n as usize);
            rgba.reserve(total * 4);
            continue;
        }

        if head.eq_ignore_ascii_case("DOMAIN_MIN") || head.eq_ignore_ascii_case("DOMAIN_MAX") {
            let is_min = head.eq_ignore_ascii_case("DOMAIN_MIN");
            let mut vals = [0.0f64; 3];
            for (c, slot) in vals.iter_mut().enumerate() {
                let Some(tok) = parts.next() else {
                    return Err(format!("line {}: missing component {} for {}", line_no + 1, c, head));
                };
                *slot = parse_finite_f64(tok, line_no + 1)?;
            }
            if parts.next().is_some() {
                return Err(format!("line {}: too many values for {}", line_no + 1, head));
            }
            if is_min {
                domain_min = vals;
            } else {
                domain_max = vals;
            }
            continue;
        }

        if head.eq_ignore_ascii_case("LUT_1D_SIZE") {
            return Err(format!("line {}: 1D LUTs are not supported", line_no + 1));
        }

        // Data line: 3 finite floats (R G B).
        let r = parse_finite_f64(head, line_no + 1)?;
        let Some(g_tok) = parts.next() else {
            return Err(format!("line {}: expected 3 RGB floats", line_no + 1));
        };
        let Some(b_tok) = parts.next() else {
            return Err(format!("line {}: expected 3 RGB floats", line_no + 1));
        };
        if parts.next().is_some() {
            return Err(format!("line {}: expected exactly 3 RGB floats", line_no + 1));
        }
        let g = parse_finite_f64(g_tok, line_no + 1)?;
        let b = parse_finite_f64(b_tok, line_no + 1)?;

        let Some(n) = size else {
            return Err(format!("line {}: RGB entry before LUT_3D_SIZE", line_no + 1));
        };
        let expected = (n as usize) * (n as usize) * (n as usize);
        if entries >= expected {
            return Err(format!("line {}: too many RGB entries (expected {})", line_no + 1, expected));
        }

        let range_r = domain_max[0] - domain_min[0];
        let range_g = domain_max[1] - domain_min[1];
        let range_b = domain_max[2] - domain_min[2];
        if !range_r.is_finite() || !range_g.is_finite() || !range_b.is_finite() || range_r <= 0.0 || range_g <= 0.0 || range_b <= 0.0 {
            return Err(format!("line {}: invalid domain bounds", line_no + 1));
        }

        rgba.push(norm_u8(r, domain_min[0], range_r));
        rgba.push(norm_u8(g, domain_min[1], range_g));
        rgba.push(norm_u8(b, domain_min[2], range_b));
        rgba.push(255);
        entries += 1;
    }

    let Some(n) = size else {
        return Err("missing LUT_3D_SIZE".to_string());
    };
    let expected = (n as usize) * (n as usize) * (n as usize);
    if entries != expected {
        return Err(format!("wrong LUT entry count: got {}, expected {}", entries, expected));
    }

    Ok(Lut3d { size: n, rgba, title })
}

fn parse_finite_f64(tok: &str, line_no: usize) -> Result<f64, String> {
    let v: f64 = tok.parse().map_err(|_| format!("line {}: invalid float '{}'", line_no, tok))?;
    if !v.is_finite() {
        return Err(format!("line {}: non-finite float '{}'", line_no, tok));
    }
    Ok(v)
}

fn norm_u8(val: f64, min: f64, range: f64) -> u8 {
    let t = ((val - min) / range).clamp(0.0, 1.0);
    (t * 255.0 + 0.5).clamp(0.0, 255.0) as u8
}

/// Bakes `Grade::curves` (`[Master, R, G, B]`) into a 256×1 RGBA8 lookup table (1024 bytes).
/// Output channel order per texel is `[R, G, B, Master]` for direct GPU shader sampling.
/// Uses Fritsch–Carlson monotone cubic Hermite interpolation to prevent overshoot.
pub fn bake_curves_rgba(grade: &Grade) -> Vec<u8> {
    let master = eval_curve_lut(&grade.curves[0]);
    let r = eval_curve_lut(&grade.curves[1]);
    let g = eval_curve_lut(&grade.curves[2]);
    let b = eval_curve_lut(&grade.curves[3]);

    let mut out = Vec::with_capacity(256 * 4);
    for i in 0..256 {
        out.push(r[i]);
        out.push(g[i]);
        out.push(b[i]);
        out.push(master[i]);
    }
    out
}

fn eval_curve_lut(raw_pts: &[(u16, u16)]) -> [u8; 256] {
    let mut lut = [0u8; 256];
    for (i, slot) in lut.iter_mut().enumerate() {
        *slot = i as u8;
    }
    if raw_pts.is_empty() {
        return lut;
    }

    // Normalize, sort by x, deduplicate identical x (keeping last), and add implicit endpoints.
    let mut pts: Vec<(f64, f64)> = raw_pts
        .iter()
        .map(|&(x, y)| ((x.min(1000) as f64) / 1000.0, (y.min(1000) as f64) / 1000.0))
        .collect();
    pts.sort_by(|a, b| a.0.total_cmp(&b.0));

    let mut dedup: Vec<(f64, f64)> = Vec::with_capacity(pts.len() + 2);
    for p in pts {
        if let Some(last) = dedup.last_mut() {
            if (p.0 - last.0).abs() <= 1e-9 {
                *last = p;
                continue;
            }
        }
        dedup.push(p);
    }

    if dedup.first().is_none_or(|p| p.0 > 0.0) {
        dedup.insert(0, (0.0, 0.0));
    }
    if dedup.last().is_none_or(|p| p.0 < 1.0) {
        dedup.push((1.0, 1.0));
    }

    let n = dedup.len();
    if n < 2 {
        return lut;
    }

    // Compute secants and Fritsch–Carlson monotone tangents.
    let mut h = vec![0.0f64; n - 1];
    let mut d = vec![0.0f64; n - 1];
    for k in 0..n - 1 {
        h[k] = dedup[k + 1].0 - dedup[k].0;
        d[k] = (dedup[k + 1].1 - dedup[k].1) / h[k];
    }

    let mut m = vec![0.0f64; n];
    m[0] = d[0];
    m[n - 1] = d[n - 2];
    for k in 1..n - 1 {
        if d[k - 1] * d[k] > 0.0 {
            m[k] = 0.5 * (d[k - 1] + d[k]);
        } else {
            m[k] = 0.0;
        }
    }

    for k in 0..n - 1 {
        if d[k].abs() <= 1e-12 {
            m[k] = 0.0;
            m[k + 1] = 0.0;
        } else {
            let a = m[k] / d[k];
            let b = m[k + 1] / d[k];
            let s2 = a * a + b * b;
            if s2 > 9.0 {
                let tau = 3.0 / s2.sqrt();
                m[k] = tau * a * d[k];
                m[k + 1] = tau * b * d[k];
            }
        }
    }

    let mut seg = 0usize;
    for (i, slot) in lut.iter_mut().enumerate() {
        let x = i as f64 / 255.0;
        while seg + 1 < n - 1 && x > dedup[seg + 1].0 {
            seg += 1;
        }
        let x0 = dedup[seg].0;
        let hk = h[seg];
        let t = ((x - x0) / hk).clamp(0.0, 1.0);
        let t2 = t * t;
        let t3 = t2 * t;
        let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
        let h10 = t3 - 2.0 * t2 + t;
        let h01 = -2.0 * t3 + 3.0 * t2;
        let h11 = t3 - t2;
        let y = h00 * dedup[seg].1 + h10 * hk * m[seg] + h01 * dedup[seg + 1].1 + h11 * hk * m[seg + 1];
        *slot = (y.clamp(0.0, 1.0) * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
    }
    lut
}
