use std::time::{Duration, Instant};

/// Without another frame for that long, the video is taken for paused.
const LAST_FRAME: Duration = Duration::from_millis(100);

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

    /// Whether the held picture may be shown while no frame comes, given when the frame it holds came if it was refused.
    /// Such a frame is not worth a turn while the video plays: the next one is about to come, and the turn it takes would
    /// make the motion uneven. It is only shown if it was the last.
    pub fn accepts_idle(&mut self, refused_at: Option<Instant>, now: Instant) -> bool {
        let is_playing = refused_at.is_some_and(|refused_at| now < refused_at + LAST_FRAME);

        !is_playing && self.accepts(now)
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
        let mut pacer = FramePacer::new(None);
        assert!(pacer.accepts(start));
        pacer.set_limit(limit);

        let accepted = (0..source * 10)
            .filter(|frame| {
                let time = i64::from(*frame) * 1_000_000 / i64::from(source) + jitter[*frame as usize % 7] * 1000;
                pacer.accepts(start + Duration::from_micros(time.max(0) as u64))
            })
            .count();

        accepted / 10
    }

    #[test]
    fn a_limit_set_while_running_holds_despite_the_jitter_and_loses_no_frame_under_it() {
        for (source, limit, accepted) in [
            (60, Some(30), 30),
            (60, Some(24), 24),
            (144, Some(60), 60),
            (60, None, 60),
            (30, Some(60), 30),
            (60, Some(60), 60),
        ] {
            assert_eq!(accepted_per_second(source, limit), accepted, "{source} under {limit:?}");
        }
    }

    #[test]
    fn a_refused_frame_is_only_shown_when_it_was_the_last() {
        let start = Instant::now();
        let at = |milliseconds| start + Duration::from_millis(milliseconds);
        let mut pacer = FramePacer::new(Some(10));

        assert!(pacer.accepts(at(0)));
        assert!(!pacer.accepts(at(42)));
        assert!(!pacer.accepts_idle(Some(at(42)), at(80)), "the next frame is about to come");
        assert!(pacer.accepts(at(83)), "its turn is still free");
        assert!(!pacer.accepts(at(125)));
        assert!(pacer.accepts_idle(Some(at(125)), at(225)), "the video is paused");
    }
}
