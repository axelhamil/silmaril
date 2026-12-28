use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

const WINDOW: Duration = Duration::from_secs(1);

/// Counts the frames of the last second.
#[derive(Default)]
pub struct FpsMeter {
    frames: VecDeque<Instant>,
}

impl FpsMeter {
    pub fn count(&mut self, now: Instant) {
        self.frames.push_back(now);
    }

    pub fn rate(&mut self, now: Instant) -> f32 {
        while self.frames.front().is_some_and(|frame| now.duration_since(*frame) >= WINDOW) {
            self.frames.pop_front();
        }

        self.frames.len() as f32
    }
}
