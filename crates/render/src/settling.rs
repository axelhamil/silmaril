//! The wait before a costly load, while what it is for may still change.

use std::time::{Duration, Instant};

/// A slider being dragged, or a window being resized, asks for a new size at every step: only the one it stops on is
/// worth a load.
const SETTLE: Duration = Duration::from_millis(300);

/// What is wanted and not loaded yet, and since when.
pub(crate) struct Settling<T> {
    pending: Option<(T, Instant)>,
}

impl<T> Default for Settling<T> {
    fn default() -> Self {
        Self { pending: None }
    }
}

impl<T: PartialEq> Settling<T> {
    /// Whether `wanted` has stayed the same for long enough. To call on every frame.
    pub fn has_settled(&mut self, wanted: T, now: Instant) -> bool {
        match &self.pending {
            Some((pending, since)) if *pending == wanted => now.duration_since(*since) >= SETTLE,
            _ => {
                self.pending = Some((wanted, now));
                false
            }
        }
    }

    /// Nothing is wanted any more, or its load has started.
    pub fn stop(&mut self) {
        self.pending = None;
    }

    pub fn is_waiting(&self) -> bool {
        self.pending.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: Duration = Duration::from_millis(16);

    #[test]
    fn only_the_size_a_resize_stops_on_settles() {
        let mut settling = Settling::default();
        let mut now = Instant::now();

        for size in 0..100 {
            assert!(!settling.has_settled(size, now), "still moving");
            now += FRAME;
        }

        assert!(!settling.has_settled(99, now));
        assert!(settling.is_waiting());
        assert!(settling.has_settled(99, now + SETTLE));
    }

    #[test]
    fn a_wait_that_was_stopped_starts_over() {
        let mut settling = Settling::default();
        let start = Instant::now();
        settling.has_settled(1, start);
        settling.stop();

        assert!(!settling.is_waiting());
        assert!(!settling.has_settled(1, start + SETTLE));
        assert!(settling.has_settled(1, start + SETTLE * 2));
    }
}
