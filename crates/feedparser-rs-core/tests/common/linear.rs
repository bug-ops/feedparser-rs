//! Linear-time assertion shared by the tests that guard against quadratic scans.

use std::time::Duration;

const ATTEMPTS: usize = 3;

/// How much slower the larger input may run before the time counts as quadratic.
pub struct Growth {
    /// Size of the larger input relative to the smaller one.
    pub scale: usize,
    /// Allowed ratio of the two times.
    pub max_ratio: u32,
    /// Times up to this pass regardless of the ratio.
    pub noise_floor: Duration,
}

/// CPU time of the calling thread spent in `work`, so other load on the host is not counted.
#[cfg(unix)]
pub fn thread_time(work: impl FnOnce()) -> Duration {
    use rustix::time::{ClockId, clock_gettime};

    let now = || {
        let time = clock_gettime(ClockId::ThreadCPUTime);
        let nanos = u32::try_from(time.tv_nsec).unwrap_or_default();
        Duration::new(time.tv_sec.unsigned_abs(), nanos)
    };
    let start = now();
    work();
    now().saturating_sub(start)
}

/// Wall-clock time spent in `work`, where the thread CPU clock is not available.
#[cfg(not(unix))]
pub fn thread_time(work: impl FnOnce()) -> Duration {
    let start = std::time::Instant::now();
    work();
    start.elapsed()
}

/// Asserts that `run` slows down linearly from `build(n)` to `build(n * growth.scale)`.
///
/// Passes as soon as one of a few attempts is within the bound: a quadratic `run` misses it every
/// time, a disturbed measurement does not.
pub fn assert_linear(growth: &Growth, build: impl Fn(usize) -> String, n: usize, run: fn(&str)) {
    let small_input = build(n);
    let big_input = build(n * growth.scale);
    let mut measured = Vec::with_capacity(ATTEMPTS);
    let linear = (0..ATTEMPTS).any(|_| {
        let small = (0..3)
            .map(|_| thread_time(|| run(&small_input)))
            .min()
            .unwrap_or_default();
        let big = thread_time(|| run(&big_input));
        measured.push((small, big));
        big <= (small * growth.max_ratio).max(growth.noise_floor)
    });
    assert!(
        linear,
        "not linear from n={n} to n={}: {measured:?}",
        n * growth.scale
    );
}
