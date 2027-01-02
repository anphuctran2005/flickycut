//! Pure-Rust Export Queue (hàng đợi xuất hàng loạt) scheduler (zero external dependencies).
//!
//! Tracks multiple render jobs (e.g. 4K YouTube + 9:16 TikTok + WAV podcast) with
//! explicit lifecycle states so jobs run sequentially without losing progress or crashing
//! on individual failures. Shared between Windows and Android (`android/core`).

/// Current lifecycle state of a single export job.
#[derive(Clone, Debug, PartialEq)]
pub enum JobStatus {
    Pending,
    Running { progress: f32 },
    Done { bytes: u64, elapsed_ms: u64 },
    Failed { reason: String },
    Cancelled,
}

impl JobStatus {
    /// Returns true once a job will no longer run.
    pub fn is_finished(&self) -> bool {
        match self {
            JobStatus::Pending | JobStatus::Running { .. } => false,
            JobStatus::Done { .. } | JobStatus::Failed { .. } | JobStatus::Cancelled => true,
        }
    }

    /// Fractional completion in `0.0..=1.0` used for overall queue progress.
    pub fn fraction(&self) -> f32 {
        match self {
            JobStatus::Pending => 0.0,
            JobStatus::Running { progress } => progress.clamp(0.0, 1.0),
            JobStatus::Done { .. } | JobStatus::Failed { .. } | JobStatus::Cancelled => 1.0,
        }
    }
}

/// Ready-to-use output preset for batch exporting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobPreset {
    YouTube4k,
    TikTokVertical,
    ReelsPortrait,
    SquareFeed,
    PodcastWav,
    Custom { w: u32, h: u32, fps: u32, bitrate_mbps: u32 },
}

impl JobPreset {
    /// Human-readable short tag for UI badges.
    pub fn tag(&self) -> &'static str {
        match self {
            JobPreset::YouTube4k => "4K 16:9",
            JobPreset::TikTokVertical => "1080p 9:16",
            JobPreset::ReelsPortrait => "1080p 4:5",
            JobPreset::SquareFeed => "1080p 1:1",
            JobPreset::PodcastWav => "WAV 48kHz",
            JobPreset::Custom { .. } => "Custom",
        }
    }

    /// Output dimensions `(w, h, fps)` or `None` for audio-only presets.
    pub fn video_dims(&self) -> Option<(u32, u32, u32)> {
        match *self {
            JobPreset::YouTube4k => Some((3840, 2160, 30)),
            JobPreset::TikTokVertical => Some((1080, 1920, 60)),
            JobPreset::ReelsPortrait => Some((1080, 1350, 30)),
            JobPreset::SquareFeed => Some((1080, 1080, 30)),
            JobPreset::PodcastWav => None,
            JobPreset::Custom { w, h, fps, .. } => Some((w, h, fps)),
        }
    }
}

/// One queued export job.
#[derive(Clone, Debug, PartialEq)]
pub struct ExportJob {
    pub id: u32,
    pub label: String,
    pub out_path: String,
    pub preset: JobPreset,
    pub status: JobStatus,
}

/// Summary counters for queue header display.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct QueueCounts {
    pub pending: usize,
    pub running: usize,
    pub done: usize,
    pub failed: usize,
    pub cancelled: usize,
}

/// Sequential batch export queue.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ExportQueue {
    next_id: u32,
    jobs: Vec<ExportJob>,
}

impl ExportQueue {
    pub fn new() -> Self {
        Self { next_id: 1, jobs: Vec::new() }
    }

    pub fn jobs(&self) -> &[ExportJob] {
        &self.jobs
    }

    pub fn enqueue(&mut self, label: &str, out_path: &str, preset: JobPreset) -> Result<u32, &'static str> {
        let clean_path = out_path.trim();
        if clean_path.is_empty() {
            return Err("output path cannot be empty");
        }
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        let clean_label = label.trim();
        let name = if clean_label.is_empty() {
            format!("{} #{id}", preset.tag())
        } else {
            clean_label.chars().take(64).collect()
        };
        self.jobs.push(ExportJob {
            id,
            label: name,
            out_path: clean_path.to_string(),
            preset,
            status: JobStatus::Pending,
        });
        Ok(id)
    }

    /// Returns the id of the next pending job and marks it `Running { progress: 0.0 }`.
    pub fn start_next(&mut self) -> Option<u32> {
        if self.jobs.iter().any(|j| matches!(j.status, JobStatus::Running { .. })) {
            return None;
        }
        let job = self.jobs.iter_mut().find(|j| matches!(j.status, JobStatus::Pending))?;
        job.status = JobStatus::Running { progress: 0.0 };
        Some(job.id)
    }

    pub fn update_progress(&mut self, id: u32, progress: f32) -> bool {
        let Some(job) = self.jobs.iter_mut().find(|j| j.id == id) else {
            return false;
        };
        if matches!(job.status, JobStatus::Running { .. }) {
            job.status = JobStatus::Running { progress: progress.clamp(0.0, 1.0) };
            return true;
        }
        false
    }

    pub fn finish_job(&mut self, id: u32, bytes: u64, elapsed_ms: u64) -> bool {
        let Some(job) = self.jobs.iter_mut().find(|j| j.id == id) else {
            return false;
        };
        job.status = JobStatus::Done { bytes, elapsed_ms };
        true
    }

    pub fn fail_job(&mut self, id: u32, reason: impl Into<String>) -> bool {
        let Some(job) = self.jobs.iter_mut().find(|j| j.id == id) else {
            return false;
        };
        job.status = JobStatus::Failed { reason: reason.into() };
        true
    }

    pub fn cancel(&mut self, id: u32) -> bool {
        let Some(job) = self.jobs.iter_mut().find(|j| j.id == id) else {
            return false;
        };
        if job.status.is_finished() {
            return false;
        }
        job.status = JobStatus::Cancelled;
        true
    }

    /// Removes all completed, failed, or cancelled jobs from the queue.
    pub fn clear_finished(&mut self) -> usize {
        let before = self.jobs.len();
        self.jobs.retain(|j| !j.status.is_finished());
        before - self.jobs.len()
    }

    /// Counts jobs by state.
    pub fn counts(&self) -> QueueCounts {
        let mut c = QueueCounts::default();
        for job in &self.jobs {
            match job.status {
                JobStatus::Pending => c.pending += 1,
                JobStatus::Running { .. } => c.running += 1,
                JobStatus::Done { .. } => c.done += 1,
                JobStatus::Failed { .. } => c.failed += 1,
                JobStatus::Cancelled => c.cancelled += 1,
            }
        }
        c
    }

    /// Overall queue progress in `0.0..=1.0`.
    pub fn overall_progress(&self) -> f32 {
        if self.jobs.is_empty() {
            return 0.0;
        }
        let sum: f32 = self.jobs.iter().map(|j| j.status.fraction()).sum();
        (sum / self.jobs.len() as f32).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queue_runs_jobs_sequentially_and_tracks_progress() {
        let mut q = ExportQueue::new();
        let a = q.enqueue("YT", "out/yt.mp4", JobPreset::YouTube4k).unwrap();
        let b = q.enqueue("", "out/pod.wav", JobPreset::PodcastWav).unwrap();
        assert_eq!(q.jobs()[1].label, "WAV 48kHz #2");
        assert_eq!(q.jobs()[0].preset.video_dims(), Some((3840, 2160, 30)));
        assert_eq!(q.jobs()[1].preset.video_dims(), None);

        assert_eq!(q.start_next(), Some(a));
        assert_eq!(q.start_next(), None); // already running one
        assert!(q.update_progress(a, 0.5));
        assert!((q.overall_progress() - 0.25).abs() < 1e-6);

        assert!(q.finish_job(a, 1024, 500));
        assert_eq!(q.start_next(), Some(b));
        assert!(q.fail_job(b, "disk full"));
        assert!((q.overall_progress() - 1.0).abs() < 1e-6);

        let c = q.counts();
        assert_eq!((c.done, c.failed, c.pending, c.running), (1, 1, 0, 0));
        assert_eq!(q.clear_finished(), 2);
        assert!(q.jobs().is_empty());
    }

    #[test]
    fn cancel_and_empty_path_guards() {
        let mut q = ExportQueue::new();
        assert!(q.enqueue("Bad", "   ", JobPreset::SquareFeed).is_err());
        let id = q.enqueue("TT", "tt.mp4", JobPreset::TikTokVertical).unwrap();
        assert!(q.cancel(id));
        assert!(!q.cancel(id)); // already finished
        assert_eq!(q.start_next(), None);
        assert_eq!(q.counts().cancelled, 1);
    }
}
