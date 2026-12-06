//! Frame-time and resource statistics, and the reports written from them.

use std::time::Instant;

/// Frame budget at 60 Hz, in milliseconds.
pub const BUDGET_60_HZ_MS: f64 = 1000.0 / 60.0;

/// How far past the budget a frame may run before it counts as a spike. Frame callbacks arrive paced by the display's
/// vertical sync, whose clock jitters by a fraction of a millisecond; without this a steady 60 Hz would fail at random.
pub const JITTER_MS: f64 = 1.0;

const MEBIBYTE: f64 = 1024.0 * 1024.0;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Frame {
    at_secs: f64,
    ms: f64,
}

/// One reading of the process's memory and CPU use.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Resource {
    pub at_secs: f64,
    pub rss_mb: f64,
    /// CPU time over wall time since the previous reading, where 100 is one fully busy core.
    pub cpu_percent: f64,
}

/// A named reading in mebibytes, such as the bytes one cache holds.
#[derive(Clone, Debug, PartialEq)]
struct Probe {
    at_secs: f64,
    name: String,
    mb: f64,
}

/// Collects the frames and resource readings of one run.
#[derive(Debug)]
pub struct Recorder {
    budget_ms: f64,
    cpu_limit: Option<f64>,
    started: Instant,
    last_frame: Option<Instant>,
    frames: Vec<Frame>,
    resources: Vec<Resource>,
    probes: Vec<Probe>,
    notes: Vec<(String, String)>,
}

impl Recorder {
    /// A recorder whose frames fail past `budget_ms` plus [`JITTER_MS`], timing from `started`.
    pub fn new(budget_ms: f64, started: Instant) -> Self {
        Self {
            budget_ms,
            cpu_limit: None,
            started,
            last_frame: None,
            frames: Vec::new(),
            resources: Vec::new(),
            probes: Vec::new(),
            notes: Vec::new(),
        }
    }

    /// Makes the run fail when its average CPU use goes above `limit` percent of one core.
    pub fn set_cpu_limit(&mut self, limit: f64) {
        self.cpu_limit = Some(limit);
    }

    /// Records a frame delivered at `at` and returns the time since the previous one, in milliseconds. The first frame
    /// has nothing to be measured against.
    pub fn frame(&mut self, at: Instant) -> Option<f64> {
        let previous = self.last_frame.replace(at)?;
        let ms = at.saturating_duration_since(previous).as_secs_f64() * 1000.0;
        self.frames.push(Frame {
            at_secs: self.since_start(at),
            ms,
        });
        Some(ms)
    }

    pub fn resource(&mut self, at: Instant, rss_bytes: u64, cpu_percent: f64) {
        self.resources.push(Resource {
            at_secs: self.since_start(at),
            rss_mb: rss_bytes as f64 / MEBIBYTE,
            cpu_percent,
        });
    }

    /// Records `bytes` under `name` at `at`; the summary reports each name's average, peak and last value.
    pub fn probe(&mut self, at: Instant, name: &str, bytes: u64) {
        self.probes.push(Probe {
            at_secs: self.since_start(at),
            name: name.to_string(),
            mb: bytes as f64 / MEBIBYTE,
        });
    }

    /// Adds a line the scenario wants in the summary, such as how long opening a project took.
    pub fn note(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.notes.push((key.into(), value.into()));
    }

    fn since_start(&self, at: Instant) -> f64 {
        at.saturating_duration_since(self.started).as_secs_f64()
    }

    pub fn summary(&self) -> Summary {
        let frame_ms: Vec<f64> = self.frames.iter().map(|frame| frame.ms).collect();
        let rss: Vec<f64> = self.resources.iter().map(|r| r.rss_mb).collect();
        let cpu: Vec<f64> = self.resources.iter().map(|r| r.cpu_percent).collect();
        let last = self
            .frames
            .last()
            .map(|f| f.at_secs)
            .into_iter()
            .chain(self.resources.last().map(|r| r.at_secs))
            .fold(0.0, f64::max);
        Summary {
            seconds: last,
            budget_ms: self.budget_ms,
            frames: frame_stats(&frame_ms, self.budget_ms + JITTER_MS),
            memory: memory_stats(&rss),
            cpu_avg: mean(&cpu),
            cpu_max: cpu.iter().copied().fold(0.0, f64::max),
            cpu_limit: self.cpu_limit,
            probes: self.probe_stats(),
            notes: self.notes.clone(),
        }
    }

    fn probe_stats(&self) -> Vec<(String, MemoryStats)> {
        let mut names: Vec<&str> = Vec::new();
        for probe in &self.probes {
            if !names.contains(&probe.name.as_str()) {
                names.push(&probe.name);
            }
        }
        names
            .into_iter()
            .map(|name| {
                let values: Vec<f64> = self
                    .probes
                    .iter()
                    .filter(|probe| probe.name == name)
                    .map(|probe| probe.mb)
                    .collect();
                (name.to_string(), memory_stats(&values))
            })
            .collect()
    }

    /// Every frame, reading and probe in time order, as CSV; a probe's row is kind `probe:<name>` with its value in
    /// the `rss_mb` column.
    pub fn csv(&self) -> String {
        let mut rows: Vec<(f64, String)> = Vec::new();
        for frame in &self.frames {
            rows.push((
                frame.at_secs,
                format!("frame,{:.3},{:.3},,", frame.at_secs, frame.ms),
            ));
        }
        for r in &self.resources {
            rows.push((
                r.at_secs,
                format!(
                    "sample,{:.3},,{:.2},{:.2}",
                    r.at_secs, r.rss_mb, r.cpu_percent
                ),
            ));
        }
        for probe in &self.probes {
            rows.push((
                probe.at_secs,
                format!(
                    "probe:{},{:.3},,{:.2},",
                    probe.name, probe.at_secs, probe.mb
                ),
            ));
        }
        rows.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut out = String::from("kind,at_s,frame_ms,rss_mb,cpu_percent\n");
        for (_, row) in rows {
            out.push_str(&row);
            out.push('\n');
        }
        out
    }
}

/// How the frames of a run were spread.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameStats {
    pub count: usize,
    pub avg_ms: f64,
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
    pub max_ms: f64,
    /// Frames that took longer than the threshold the stats were made with.
    pub over: usize,
}

impl FrameStats {
    pub fn avg_fps(&self) -> f64 {
        if self.avg_ms > 0.0 {
            1000.0 / self.avg_ms
        } else {
            0.0
        }
    }
}

/// Statistics of `frame_ms`, counting as spikes the frames above `threshold_ms`.
pub fn frame_stats(frame_ms: &[f64], threshold_ms: f64) -> FrameStats {
    if frame_ms.is_empty() {
        return FrameStats::default();
    }
    let mut sorted = frame_ms.to_vec();
    sorted.sort_by(f64::total_cmp);
    FrameStats {
        count: sorted.len(),
        avg_ms: mean(&sorted),
        p50_ms: percentile(&sorted, 50.0),
        p95_ms: percentile(&sorted, 95.0),
        p99_ms: percentile(&sorted, 99.0),
        max_ms: sorted.last().copied().unwrap_or_default(),
        over: sorted.iter().filter(|ms| **ms > threshold_ms).count(),
    }
}

/// The value below which `percent` of the sorted values fall, by the nearest-rank method.
pub fn percentile(sorted: &[f64], percent: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let rank = (percent / 100.0 * sorted.len() as f64).ceil() as usize;
    let index = rank.clamp(1, sorted.len()) - 1;
    sorted.get(index).copied().unwrap_or_default()
}

pub fn mean(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.iter().sum::<f64>() / values.len() as f64
}

/// Resident memory over a run, in mebibytes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MemoryStats {
    pub first: f64,
    pub last: f64,
    pub avg: f64,
    pub max: f64,
    /// The last quarter's average minus the first quarter's: what a leak looks like in a long run.
    pub trend: f64,
}

pub fn memory_stats(rss_mb: &[f64]) -> MemoryStats {
    let (Some(first), Some(last)) = (rss_mb.first(), rss_mb.last()) else {
        return MemoryStats::default();
    };
    let quarter = (rss_mb.len() / 4).max(1);
    let head = rss_mb.get(..quarter).unwrap_or_default();
    let tail = rss_mb.get(rss_mb.len() - quarter..).unwrap_or_default();
    MemoryStats {
        first: *first,
        last: *last,
        avg: mean(rss_mb),
        max: rss_mb.iter().copied().fold(0.0, f64::max),
        trend: mean(tail) - mean(head),
    }
}

/// The numbers of one run, ready to print.
#[derive(Clone, Debug, PartialEq)]
pub struct Summary {
    pub seconds: f64,
    pub budget_ms: f64,
    pub frames: FrameStats,
    pub memory: MemoryStats,
    pub cpu_avg: f64,
    pub cpu_max: f64,
    pub cpu_limit: Option<f64>,
    pub probes: Vec<(String, MemoryStats)>,
    pub notes: Vec<(String, String)>,
}

impl Summary {
    /// What made the run fail, empty when it passed.
    pub fn failures(&self) -> Vec<String> {
        let mut failures = Vec::new();
        if self.frames.over > 0 {
            failures.push(format!(
                "{} frames took more than {:.1} ms",
                self.frames.over,
                self.budget_ms + JITTER_MS
            ));
        }
        if let Some(limit) = self.cpu_limit.filter(|limit| self.cpu_avg > *limit) {
            failures.push(format!(
                "CPU averaged {:.2}% against a limit of {limit:.2}%",
                self.cpu_avg
            ));
        }
        failures
    }

    pub fn text(&self, scenario: &str) -> String {
        let frames = &self.frames;
        let share = if frames.count > 0 {
            frames.over as f64 * 100.0 / frames.count as f64
        } else {
            0.0
        };
        let mut out = String::new();
        let mut line = |text: String| {
            out.push_str(&text);
            out.push('\n');
        };
        line(format!("scenario: {scenario}"));
        line(format!("seconds: {:.1}", self.seconds));
        line(format!(
            "frames: {} ({:.1} fps on average)",
            frames.count,
            frames.avg_fps()
        ));
        line(format!(
            "frame_ms: p50 {:.2}  p95 {:.2}  p99 {:.2}  max {:.2}",
            frames.p50_ms, frames.p95_ms, frames.p99_ms, frames.max_ms
        ));
        line(format!(
            "budget_ms: {:.2} (+{JITTER_MS:.1} of tolerance)",
            self.budget_ms
        ));
        line(format!("frames_over_budget: {} ({share:.2}%)", frames.over));
        let memory = &self.memory;
        line(format!(
            "rss_mb: avg {:.1}  max {:.1}  first {:.1}  last {:.1}  trend {:+.1}",
            memory.avg, memory.max, memory.first, memory.last, memory.trend
        ));
        line(format!(
            "cpu_percent: avg {:.2}  max {:.2}",
            self.cpu_avg, self.cpu_max
        ));
        for (name, stats) in &self.probes {
            line(format!(
                "{name}_mb: avg {:.1}  max {:.1}  last {:.1}",
                stats.avg, stats.max, stats.last
            ));
        }
        for (key, value) in &self.notes {
            line(format!("{key}: {value}"));
        }
        let failures = self.failures();
        if failures.is_empty() {
            line("verdict: PASS".into());
        } else {
            line(format!("verdict: FAIL ({})", failures.join("; ")));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn percentiles_use_the_nearest_rank() {
        let sorted: Vec<f64> = (1..=100).map(f64::from).collect();
        assert_eq!(percentile(&sorted, 50.0), 50.0);
        assert_eq!(percentile(&sorted, 95.0), 95.0);
        assert_eq!(percentile(&sorted, 99.0), 99.0);
        assert_eq!(percentile(&sorted, 100.0), 100.0);
        assert_eq!(percentile(&[], 50.0), 0.0);
    }

    #[test]
    fn a_frame_over_the_budget_is_counted_and_a_steady_one_is_not() {
        let stats = frame_stats(&[16.6, 16.7, 17.0, 33.4, 16.7], 17.7);
        assert_eq!(stats.count, 5);
        assert_eq!(stats.over, 1);
        assert_eq!(stats.max_ms, 33.4);
        assert_eq!(stats.p50_ms, 16.7);
    }

    #[test]
    fn no_frames_give_empty_statistics() {
        assert_eq!(frame_stats(&[], 17.0), FrameStats::default());
        assert_eq!(FrameStats::default().avg_fps(), 0.0);
    }

    #[test]
    fn the_recorder_measures_each_frame_against_the_one_before() {
        let start = Instant::now();
        let mut recorder = Recorder::new(BUDGET_60_HZ_MS, start);
        assert_eq!(recorder.frame(start), None);
        let second = recorder.frame(start + Duration::from_millis(16));
        assert_eq!(second.map(|ms| ms.round()), Some(16.0));
        recorder.frame(start + Duration::from_millis(50));
        let summary = recorder.summary();
        assert_eq!(summary.frames.count, 2);
        assert_eq!(summary.frames.over, 1);
        assert!(!summary.failures().is_empty());
    }

    #[test]
    fn memory_trend_compares_the_last_quarter_with_the_first() {
        let rss = [100.0, 100.0, 110.0, 110.0, 120.0, 120.0, 130.0, 130.0];
        let stats = memory_stats(&rss);
        assert_eq!(stats.first, 100.0);
        assert_eq!(stats.last, 130.0);
        assert_eq!(stats.max, 130.0);
        assert_eq!(stats.trend, 30.0);
        assert_eq!(memory_stats(&[]), MemoryStats::default());
    }

    #[test]
    fn idle_cpu_above_its_limit_fails_the_run() {
        let start = Instant::now();
        let mut recorder = Recorder::new(BUDGET_60_HZ_MS, start);
        recorder.set_cpu_limit(1.0);
        recorder.resource(start + Duration::from_secs(1), 50 * 1024 * 1024, 0.4);
        assert!(recorder.summary().failures().is_empty());
        recorder.resource(start + Duration::from_secs(2), 50 * 1024 * 1024, 5.0);
        assert_eq!(recorder.summary().failures().len(), 1);
    }

    #[test]
    fn the_csv_lists_frames_and_samples_in_time_order() {
        let start = Instant::now();
        let mut recorder = Recorder::new(BUDGET_60_HZ_MS, start);
        recorder.frame(start);
        recorder.resource(start + Duration::from_millis(500), 2 * 1024 * 1024, 3.0);
        recorder.frame(start + Duration::from_millis(16));
        let csv = recorder.csv();
        let kinds: Vec<&str> = csv
            .lines()
            .skip(1)
            .filter_map(|row| row.split(',').next())
            .collect();
        assert_eq!(kinds, ["frame", "sample"]);
        assert!(csv.starts_with("kind,at_s,frame_ms,rss_mb,cpu_percent\n"));
    }

    #[test]
    fn probes_are_summarized_by_name_and_listed_in_the_csv() {
        let start = Instant::now();
        let mut recorder = Recorder::new(BUDGET_60_HZ_MS, start);
        recorder.probe(start, "heap", 10 * 1024 * 1024);
        recorder.probe(start + Duration::from_secs(1), "heap", 30 * 1024 * 1024);
        let text = recorder.summary().text("tabs");
        assert!(text.contains("heap_mb: avg 20.0  max 30.0  last 30.0"));
        assert!(recorder.csv().contains("probe:heap,1.000,,30.00,"));
    }

    #[test]
    fn the_text_report_names_the_verdict_and_the_notes() {
        let start = Instant::now();
        let mut recorder = Recorder::new(BUDGET_60_HZ_MS, start);
        recorder.note("open_ms", "812");
        let text = recorder.summary().text("big-load");
        assert!(text.contains("scenario: big-load"));
        assert!(text.contains("open_ms: 812"));
        assert!(text.contains("verdict: PASS"));
    }
}
