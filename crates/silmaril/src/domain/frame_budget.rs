use super::session::SessionStatus;

/// The rate most videos stay under, when no limit says otherwise.
const USUAL_RATE: u32 = 60;
/// Above that share of the budget, a busier scene can go over it.
const COMFORTABLE: f32 = 0.8;

/// The time a frame takes, against the time it has before the next one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameBudget {
    pub rate: u32,
    pub allowed_ms: f32,
    pub neural_ms: f32,
    pub other_ms: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Comfortable,
    Tight,
    Over,
}

impl FrameBudget {
    pub fn new(session: &SessionStatus, frame_limit: Option<u32>) -> Self {
        let rate = frame_limit.unwrap_or(USUAL_RATE).max(1);

        Self {
            rate,
            allowed_ms: 1000.0 / rate as f32,
            neural_ms: session.neural_ms,
            other_ms: (session.total_ms - session.neural_ms).max(0.0),
        }
    }

    pub fn spent_ms(&self) -> f32 {
        self.neural_ms + self.other_ms
    }

    pub fn free_ms(&self) -> f32 {
        (self.allowed_ms - self.spent_ms()).max(0.0)
    }

    pub fn verdict(&self) -> Verdict {
        match self.spent_ms() / self.allowed_ms {
            share if share > 1.0 => Verdict::Over,
            share if share > COMFORTABLE => Verdict::Tight,
            _ => Verdict::Comfortable,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_frame_fits_at_30_and_not_at_60() {
        let session = SessionStatus { neural_ms: 16.0, total_ms: 18.0, ..SessionStatus::default() };

        assert_eq!(FrameBudget::new(&session, None).verdict(), Verdict::Over);
        assert_eq!(FrameBudget::new(&session, Some(30)).verdict(), Verdict::Comfortable);
    }
}
