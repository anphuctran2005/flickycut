//! Sound faster or slower at the same pitch: short pieces of the file laid over each other, each taken from about where
//! it should be, and exactly where it goes on best from the one before.

/// Where the file's samples come from, in order, silence past its ends.
pub trait Input {
    fn seek(&mut self, sample: i64);
    /// Fills `n` stereo samples of `out` from the stereo sample `at` on.
    fn read(&mut self, out: &mut Vec<f32>, at: usize, n: usize);
}

/// Only every 4th place and sample is compared at first. That is enough to find the best place to within 4.
const COARSE: usize = 4;

pub struct Stretch {
    /// The file's samples from `base` on, as far as they are needed.
    input: Vec<f32>,
    base: i64,
    /// The file's sample where this began, and how many pieces there were since.
    origin: i64,
    pieces: i64,
    speed: i64,
    /// Half of a piece: each fades in over the second half of the one before.
    half: usize,
    /// What would come next if the last piece went on.
    tail: Vec<f32>,
    /// What is made, and how much of it was given out.
    made: Vec<f32>,
    given: usize,
}

impl Stretch {
    pub fn new() -> Stretch {
        Stretch { input: Vec::new(), base: 0, origin: 0, pieces: 0, speed: 100, half: 0, tail: Vec::new(), made: Vec::new(), given: 0 }
    }
    /// Begins at a sample of the file. `speed` is in percent.
    pub fn start<I: Input>(&mut self, from: &mut I, sample: i64, speed: i64) {
        from.seek(sample);
        self.origin = sample;
        self.base = sample;
        self.input.clear();
        self.pieces = 0;
        self.speed = speed;
        // A sound inside a piece is off by up to half of it times the slowing, so slow ones are shorter: 10 ms, or 20.
        self.half = if speed < 50 { 480 } else { 960 };
        self.need(from, sample + self.half as i64);
        self.tail = self.input[..self.half * 2].to_vec();
        self.made = vec![0.0; self.half * 2];
        self.given = self.half;
    }
    /// Updates playback speed (percent, clamped to `25..=400`) without clearing `tail` or seeking `from`,
    /// preserving continuity across grains during speed ramps.
    pub fn set_speed(&mut self, speed: i64) {
        let clamped = speed.clamp(25, 400);
        let new_half = if clamped < 50 { 480 } else { 960 };
        if clamped == self.speed && new_half == self.half { return; }
        let cur_pos = self.origin + self.pieces * self.half as i64 * self.speed / 100;
        self.speed = clamped;
        if new_half != self.half {
            self.half = new_half;
            if self.tail.len() != new_half * 2 { self.tail.resize(new_half * 2, 0.0); }
            if self.made.len() != new_half * 2 { self.made.resize(new_half * 2, 0.0); }
            if self.given > new_half { self.given = new_half; }
        }
        self.origin = cur_pos - self.pieces * self.half as i64 * self.speed / 100;
    }
    pub fn read<I: Input>(&mut self, from: &mut I, out: &mut Vec<f32>, at: usize, n: usize) {
        let mut done = 0;
        while done < n {
            if self.given == self.half { self.piece(from); }
            let left = self.half - self.given;
            let k = if left < n - done { left } else { n - done };
            out[(at + done) * 2..(at + done + k) * 2].copy_from_slice(&self.made[self.given * 2..(self.given + k) * 2]);
            self.given += k;
            done += k;
        }
    }
    /// Has the input up to a sample of the file.
    fn need<I: Input>(&mut self, from: &mut I, end: i64) {
        let have = self.input.len() / 2;
        let want = (end - self.base) as usize;
        if want > have {
            self.input.resize(want * 2, 0.0);
            from.read(&mut self.input, have, want - have);
        }
    }
    fn piece<I: Input>(&mut self, from: &mut I) {
        let half = self.half;
        self.pieces += 1;
        // Its middle, where it is loudest, should be on time.
        let right = self.origin + self.pieces * half as i64 * self.speed / 100 - half as i64;
        let reach = half as i64 / 2;
        let low = if right - reach > self.base { right - reach } else { self.base };
        let high = if right + reach > low { right + reach } else { low };
        self.need(from, high + 2 * half as i64);
        let gone = (low - self.base) as usize * 2;
        let left = self.input.len() - gone;
        self.input.copy_within(gone.., 0);
        self.input.truncate(left);
        self.base = low;

        let last = (high - low) as usize;
        let mut best = if right > low { (right - low) as usize } else { 0 };
        let mut most = self.alike(best, COARSE); // in silence every place is as good, and this one is on time
        let mut p = 0;
        while p <= last {
            let a = self.alike(p, COARSE);
            if a > most { most = a; best = p; }
            p += COARSE;
        }
        let first = if best >= COARSE { best - COARSE + 1 } else { 0 };
        let end = if best + COARSE <= last { best + COARSE } else { last + 1 };
        most = self.alike(best, 1);
        for p in first..end {
            let a = self.alike(p, 1);
            if a > most { most = a; best = p; }
        }

        for i in 0..half {
            let x = (i as f32 + 0.5) / half as f32;
            let g = x * x * (3.0 - 2.0 * x);
            for c in 0..2 { self.made[i * 2 + c] = self.tail[i * 2 + c] * (1.0 - g) + self.input[(best + i) * 2 + c] * g; }
        }
        self.tail.copy_from_slice(&self.input[(best + half) * 2..(best + half * 2) * 2]);
        self.given = 0;
    }
    /// How much the input from `p` on is like the tail, whatever its volume.
    fn alike(&self, p: usize, step: usize) -> f32 {
        let a = &self.tail[..self.half * 2];
        let b = &self.input[p * 2..(p + self.half) * 2];
        let (mut both, mut power) = (0.0f32, 1e-9f32);
        let mut i = 0;
        while i < a.len() {
            both += a[i] * b[i] + a[i + 1] * b[i + 1];
            power += b[i] * b[i] + b[i + 1] * b[i + 1];
            i += step * 2;
        }
        both / power.sqrt()
    }
}
