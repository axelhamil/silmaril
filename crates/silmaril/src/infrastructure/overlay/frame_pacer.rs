use std::time::{Duration, Instant};

/// Keeps the frame rate under a limit. Frames follow a schedule rather than a minimum gap: with a gap, the jitter of a
/// 60 Hz source under a limit of 30 would skip two frames now and then, and give 25.
pub struct FramePacer {
    interval: Option<Duration>,
    due: Option<Instant>,
}

impl FramePacer {
    pub fn new(limit: Option<u32>) -> Self {
        Self { interval: interval(limit), due: None }
    }

    pub fn set_limit(&mut self, limit: Option<u32>) {
        *self = Self { due: self.due, ..Self::new(limit) };
    }

    /// Whether a frame may be shown now. A yes counts it.
    pub fn accepts(&mut self, now: Instant) -> bool {
        let Some(interval) = self.interval else {
            return true;
        };
        let due = self.due.unwrap_or(now);
        let early = interval / 4;

        if now + early < due {
            return false;
        }

        let is_late = now > due + interval;
        self.due = Some(if is_late { now + interval } else { due + interval });
        true
    }
}

fn interval(limit: Option<u32>) -> Option<Duration> {
    limit.filter(|limit| *limit > 0).map(|limit| Duration::from_secs(1) / limit)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Frames accepted per second out of a source whose frames arrive up to 3 ms early or late.
    fn accepted_per_second(source: u32, limit: Option<u32>) -> usize {
        let start = Instant::now() + Duration::from_secs(1);
        let jitter = [0, 3, -3, 2, -1, 3, -2_i64];
        let mut pacer = FramePacer::new(limit);

        let accepted = (0..source * 10)
            .filter(|frame| {
                let time = i64::from(*frame) * 1_000_000 / i64::from(source) + jitter[*frame as usize % 7] * 1000;
                pacer.accepts(start + Duration::from_micros(time.max(0) as u64))
            })
            .count();

        accepted / 10
    }

    #[test]
    fn a_limit_holds_despite_the_jitter_of_the_source() {
        assert_eq!(accepted_per_second(60, Some(30)), 30);
        assert_eq!(accepted_per_second(60, Some(24)), 24);
        assert_eq!(accepted_per_second(144, Some(60)), 60);
    }

    #[test]
    fn a_source_under_the_limit_loses_no_frame() {
        assert_eq!(accepted_per_second(60, None), 60);
        assert_eq!(accepted_per_second(30, Some(60)), 30);
        assert_eq!(accepted_per_second(60, Some(60)), 60);
    }
}
