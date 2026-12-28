use std::time::{Duration, Instant};

/// Lets through at most a number of frames per second, evenly spaced.
#[derive(Default)]
pub(crate) struct Pacer {
    next: Option<Instant>,
}

impl Pacer {
    /// Whether the frame arriving `now` is to be processed.
    pub fn accepts(&mut self, limit: Option<u32>, now: Instant) -> bool {
        let Some(limit) = limit.filter(|&limit| limit > 0) else {
            self.next = None;
            return true;
        };
        let interval = Duration::from_secs(1) / limit;
        // Frames never arrive on the dot: one that is slightly early must not wait for the following one.
        let tolerance = interval / 8;

        let next = self.next.unwrap_or(now);
        if now + tolerance < next {
            return false;
        }

        let is_late = now > next + interval;
        self.next = Some(if is_late { now } else { next } + interval);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn accepted(limit: Option<u32>, source_fps: f64, jitter: f64) -> usize {
        let start = Instant::now();
        let mut pacer = Pacer::default();
        let arrival = |frame: u32| {
            let wobble = if frame.is_multiple_of(2) { jitter } else { 0.0 };
            start + Duration::from_secs_f64(f64::from(frame) / source_fps + wobble)
        };
        (0..(source_fps * 2.0) as u32).filter(|&frame| pacer.accepts(limit, arrival(frame))).count()
    }

    #[test]
    fn a_limit_holds_over_time_whatever_the_source() {
        assert_eq!(accepted(None, 60.0, 0.0), 120);
        assert_eq!(accepted(Some(30), 60.0, 0.001), 60);
        assert_eq!(accepted(Some(60), 60.0, 0.001), 120);
        assert!((95..=97).contains(&accepted(Some(48), 60.0, 0.0)));
    }
}
