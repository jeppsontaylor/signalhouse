//! [`Clock`] — abstract source of "now".
//!
//! Wrapping time behind a port lets tests run deterministically. Production
//! wires `SystemClock`; tests use `FixedClock` from `crate::fakes`.

use std::time::SystemTime;

/// Source of the current wall-clock time.
///
/// Implementations should be cheap to clone — handlers may pass them by value.
pub trait Clock: Send + Sync + 'static {
    /// Current wall-clock time as a `SystemTime`.
    fn now(&self) -> SystemTime;
}

/// Production clock backed by [`SystemTime::now`].
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> SystemTime {
        SystemTime::now()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn system_clock_is_monotonic_within_a_test() {
        let c = SystemClock;
        let t1 = c.now();
        std::thread::sleep(Duration::from_millis(1));
        let t2 = c.now();
        assert!(t2 >= t1);
    }
}
