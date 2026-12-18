//! Memory and CPU use of the running process.

use std::time::Instant;

/// One reading: resident memory in bytes and the process's CPU time so far.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    pub rss_bytes: u64,
    pub cpu_seconds: f64,
}

/// Reads the process's use and turns its CPU time into a percentage between readings.
#[derive(Debug, Default)]
pub struct Sampler {
    last: Option<(Instant, f64)>,
}

impl Sampler {
    pub fn new() -> Self {
        Self::default()
    }

    /// The resident memory in bytes and the CPU percentage since the previous call, where 100 is one busy core. The
    /// first call has no interval to measure and reports zero. `None` where the platform cannot be read.
    pub fn sample(&mut self, now: Instant) -> Option<(u64, f64)> {
        let reading = read()?;
        let percent = match self.last.replace((now, reading.cpu_seconds)) {
            Some((then, cpu_then)) => cpu_percent(
                reading.cpu_seconds - cpu_then,
                now.saturating_duration_since(then).as_secs_f64(),
            ),
            None => 0.0,
        };
        Some((reading.rss_bytes, percent))
    }
}

/// CPU time spent over `wall_seconds`, as a percentage of one core.
pub fn cpu_percent(cpu_seconds: f64, wall_seconds: f64) -> f64 {
    if wall_seconds <= 0.0 {
        return 0.0;
    }
    (cpu_seconds / wall_seconds * 100.0).max(0.0)
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn read() -> Option<Reading> {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::ProcessStatus::{
        GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};

    let zero = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let (mut created, mut exited, mut kernel, mut user) = (zero, zero, zero, zero);
    let mut counters = PROCESS_MEMORY_COUNTERS {
        cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        PageFaultCount: 0,
        PeakWorkingSetSize: 0,
        WorkingSetSize: 0,
        QuotaPeakPagedPoolUsage: 0,
        QuotaPagedPoolUsage: 0,
        QuotaPeakNonPagedPoolUsage: 0,
        QuotaNonPagedPoolUsage: 0,
        PagefileUsage: 0,
        PeakPagefileUsage: 0,
    };
    // SAFETY: the pseudo handle from GetCurrentProcess is always valid and needs no closing, and every pointer is
    // to a live local that the call fills in; `cb` holds the size of the structure behind `counters`.
    let (times, memory) = unsafe {
        let process = GetCurrentProcess();
        (
            GetProcessTimes(process, &mut created, &mut exited, &mut kernel, &mut user),
            GetProcessMemoryInfo(process, &mut counters, counters.cb),
        )
    };
    if times == 0 || memory == 0 {
        return None;
    }
    // A FILETIME counts 100 nanosecond ticks.
    let ticks = |time: FILETIME| {
        ((u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime)) as f64
    };
    Some(Reading {
        rss_bytes: counters.WorkingSetSize as u64,
        cpu_seconds: (ticks(kernel) + ticks(user)) / 1e7,
    })
}

/// How long ago the operating system created the process, which counts the loader's work before `main`. `None` on
/// other platforms.
#[cfg(windows)]
#[allow(unsafe_code)]
pub fn age() -> Option<std::time::Duration> {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};

    // Seconds from 1601-01-01, where FILETIME counts from, to the Unix epoch.
    const FILETIME_TO_UNIX_SECONDS: u64 = 11_644_473_600;
    let zero = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let (mut created, mut exited, mut kernel, mut user) = (zero, zero, zero, zero);
    // SAFETY: the pseudo handle from GetCurrentProcess is always valid and needs no closing, and every pointer is
    // to a live local that the call fills in.
    let ok = unsafe {
        GetProcessTimes(
            GetCurrentProcess(),
            &mut created,
            &mut exited,
            &mut kernel,
            &mut user,
        )
    };
    if ok == 0 {
        return None;
    }
    let ticks = (u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime);
    let created = std::time::Duration::from_nanos(ticks.checked_mul(100)?)
        .checked_sub(std::time::Duration::from_secs(FILETIME_TO_UNIX_SECONDS))?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?;
    now.checked_sub(created)
}

#[cfg(not(windows))]
pub fn age() -> Option<std::time::Duration> {
    None
}

/// Bytes of memory committed to the process alone (private bytes): its heap, stacks and private mappings. Cheap to
/// read, unlike [`heap_bytes`]. `None` on other platforms.
#[cfg(windows)]
#[allow(unsafe_code)]
pub fn private_bytes() -> Option<u64> {
    use windows_sys::Win32::System::ProcessStatus::{
        GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    let mut counters = PROCESS_MEMORY_COUNTERS {
        cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        PageFaultCount: 0,
        PeakWorkingSetSize: 0,
        WorkingSetSize: 0,
        QuotaPeakPagedPoolUsage: 0,
        QuotaPagedPoolUsage: 0,
        QuotaPeakNonPagedPoolUsage: 0,
        QuotaNonPagedPoolUsage: 0,
        PagefileUsage: 0,
        PeakPagefileUsage: 0,
    };
    // SAFETY: the pseudo handle from GetCurrentProcess is always valid and needs no closing, and `counters` is a live
    // local whose `cb` holds its size.
    let ok = unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, counters.cb) };
    (ok != 0).then_some(counters.PagefileUsage as u64)
}

#[cfg(not(windows))]
pub fn private_bytes() -> Option<u64> {
    None
}

/// Bytes allocated from the process's default heap, which Rust's allocator uses on Windows. What the resident memory
/// holds beyond it is code, graphics driver memory and the heap's own unused pages. `None` on other platforms.
#[cfg(windows)]
#[allow(unsafe_code)]
pub fn heap_bytes() -> Option<u64> {
    use windows_sys::Win32::System::Memory::{GetProcessHeap, HeapSummary, HEAP_SUMMARY};

    let mut summary = HEAP_SUMMARY {
        cb: std::mem::size_of::<HEAP_SUMMARY>() as u32,
        cbAllocated: 0,
        cbCommitted: 0,
        cbReserved: 0,
        cbMaxReserve: 0,
    };
    // SAFETY: GetProcessHeap returns the default heap, valid for the life of the process, and `summary` is a live
    // local whose `cb` holds its size.
    let ok = unsafe { HeapSummary(GetProcessHeap(), 0, &mut summary) };
    (ok != 0).then_some(summary.cbAllocated as u64)
}

#[cfg(not(windows))]
pub fn heap_bytes() -> Option<u64> {
    None
}

#[cfg(target_os = "linux")]
fn read() -> Option<Reading> {
    // The kernel's clock tick and page size, which /proc counts in; both are fixed on every Linux Cardinal targets.
    const TICKS_PER_SECOND: f64 = 100.0;
    const PAGE_BYTES: u64 = 4096;
    let statm = std::fs::read_to_string("/proc/self/statm").ok()?;
    let resident_pages: u64 = statm.split_whitespace().nth(1)?.parse().ok()?;
    let stat = std::fs::read_to_string("/proc/self/stat").ok()?;
    // The command name in parentheses can hold spaces, so the fields are counted from after it.
    let after_name = stat.rsplit_once(')')?.1;
    let mut fields = after_name.split_whitespace();
    let user: f64 = fields.nth(11)?.parse().ok()?;
    let system: f64 = fields.next()?.parse().ok()?;
    Some(Reading {
        rss_bytes: resident_pages * PAGE_BYTES,
        cpu_seconds: (user + system) / TICKS_PER_SECOND,
    })
}

#[cfg(not(any(windows, target_os = "linux")))]
fn read() -> Option<Reading> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_percent_is_cpu_time_over_wall_time() {
        assert_eq!(cpu_percent(0.5, 1.0), 50.0);
        assert_eq!(cpu_percent(2.0, 1.0), 200.0);
        assert_eq!(cpu_percent(1.0, 0.0), 0.0);
        assert_eq!(cpu_percent(-1.0, 1.0), 0.0);
    }

    #[cfg(any(windows, target_os = "linux"))]
    #[test]
    fn the_running_test_process_uses_some_memory() {
        let mut sampler = Sampler::new();
        let (rss, percent) = sampler.sample(Instant::now()).unwrap();
        assert!(rss > 1024 * 1024);
        assert_eq!(percent, 0.0);
    }

    #[cfg(windows)]
    #[test]
    fn the_running_test_process_was_created_before_now() {
        let age = age().unwrap();
        assert!(age < std::time::Duration::from_secs(24 * 3600));
    }

    #[cfg(windows)]
    #[test]
    fn the_running_test_process_has_private_bytes() {
        assert!(private_bytes().unwrap() > 1024 * 1024);
    }
}
