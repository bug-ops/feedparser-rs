//! CPU-time measurement shared by the tests that bound how long parsing may take.

use std::time::Duration;

/// The result of `work` and the CPU time of the calling thread spent in it, so other load on the
/// host is not counted.
#[cfg(unix)]
pub fn thread_time<T>(work: impl FnOnce() -> T) -> (T, Duration) {
    use rustix::time::{ClockId, clock_gettime};

    let now = || {
        let time = clock_gettime(ClockId::ThreadCPUTime);
        let nanos = u32::try_from(time.tv_nsec).unwrap_or_default();
        Duration::new(time.tv_sec.unsigned_abs(), nanos)
    };
    let start = now();
    let result = work();
    (result, now().saturating_sub(start))
}

/// The result of `work` and the wall-clock time spent in it, where the thread CPU clock is not
/// available.
#[cfg(not(unix))]
pub fn thread_time<T>(work: impl FnOnce() -> T) -> (T, Duration) {
    let start = std::time::Instant::now();
    let result = work();
    (result, start.elapsed())
}
