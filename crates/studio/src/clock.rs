use std::time::{Duration, Instant};

/// Where the studio gets its time from. It's a type parameter and not a trait object,
/// so the real one costs nothing.
///
/// The audio thread needs none, because it counts samples. Nothing is more exact.
pub trait Clock: Clone + Send + 'static {
    /// The time now. It never goes back.
    fn now(&self) -> Instant;

    /// Waits.
    fn sleep(&self, time: Duration);
}

/// The clock of the computer.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Instant {
        Instant::now()
    }

    fn sleep(&self, time: Duration) {
        std::thread::sleep(time);
    }
}
