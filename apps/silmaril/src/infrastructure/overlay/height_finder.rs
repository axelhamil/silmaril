use std::{
    sync::mpsc::{Receiver, Sender, channel},
    thread,
    time::{Duration, Instant},
};

use silmaril_platform::Browser;
use silmaril_render::{Gpu, PictureRows, RowReader};

use crate::domain::video_height::{Verdict, VideoHeight, judge, tracker::VideoHeightTracker};

const CALM: Duration = Duration::from_secs(1);
/// While a change is being confirmed.
const SETTLING: Duration = Duration::from_millis(250);
/// The browser is not asked more often, even then.
const ASKING: Duration = Duration::from_secs(1);

/// The videos a browser plays, each with the sizes it may have.
type Playing = Vec<Vec<(u32, u32)>>;

/// Finds the height of the video while it plays. The frame loop only copies a few rows now and then: the reading and the
/// arithmetic, about 10 ms, run on a thread that ends with this. It only exists while the settings follow the video: with
/// a height of their own, nothing is sampled and nothing is asked about the browser.
pub struct HeightFinder {
    reader: RowReader,
    tracker: VideoHeightTracker,
    pictures: Sender<PictureRows>,
    verdicts: Receiver<Verdict>,
    due: Instant,
}

impl HeightFinder {
    /// `process` is the one of the window, when the system tells.
    pub fn new(process: Option<u32>) -> Self {
        let mut browser = process.map(Browser::new);
        let mut judging = Judging::asking(move || browser.as_mut().map(Browser::playing).unwrap_or_default());

        let (pictures, inbox) = channel::<PictureRows>();
        let (outbox, verdicts) = channel();
        thread::spawn(move || {
            for picture in inbox {
                if outbox.send(judging.verdict(&picture, Instant::now())).is_err() {
                    return;
                }
            }
        });

        Self {
            reader: RowReader::default(),
            tracker: VideoHeightTracker::default(),
            pictures,
            verdicts,
            due: Instant::now(),
        }
    }

    pub fn found(&self) -> Option<VideoHeight> {
        self.tracker.current()
    }

    /// Takes a sample of the picture when one is due.
    pub fn sample(&mut self, gpu: &Gpu, picture: &wgpu::Texture) {
        let now = Instant::now();
        if now < self.due {
            return;
        }

        self.due = now + if self.tracker.is_settling() { SETTLING } else { CALM };
        self.reader.request(gpu, picture);
    }

    /// Moves the samples along. Whether the height changed.
    pub fn advance(&mut self, gpu: &Gpu) -> bool {
        if let Some(picture) = self.reader.take(gpu) {
            let _ = self.pictures.send(picture);
        }

        let mut has_changed = false;
        for verdict in self.verdicts.try_iter() {
            has_changed |= self.tracker.follow(verdict);
            if self.tracker.is_settling() {
                self.due = self.due.min(Instant::now() + SETTLING);
            }
        }
        if has_changed {
            log::info!("height of the video: {:?}", self.tracker.current());
        }

        has_changed
    }
}

/// Judges the pictures with what the browser last said.
struct Judging<Ask> {
    ask: Ask,
    playing: Playing,
    asked_at: Option<Instant>,
}

impl<Ask: FnMut() -> Playing> Judging<Ask> {
    fn asking(ask: Ask) -> Self {
        Self { ask, playing: Playing::new(), asked_at: None }
    }

    fn verdict(&mut self, picture: &PictureRows, now: Instant) -> Verdict {
        if self.asked_at.is_none_or(|asked_at| now.duration_since(asked_at) >= ASKING) {
            self.playing = (self.ask)();
            self.asked_at = Some(now);
        }

        judge(picture.size(), &self.playing, |size| picture.misfit(size))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_browser_is_asked_once_a_second_at_most() {
        let picture = PictureRows::new((640, 360), vec![vec![0.0; 640]; 4]);
        let start = Instant::now();
        let mut asked = 0;
        let mut judging = Judging::asking(|| {
            asked += 1;
            Playing::new()
        });

        for milliseconds in [0, 250, 999, 1000, 1500, 2000] {
            judging.verdict(&picture, start + Duration::from_millis(milliseconds));
        }

        assert_eq!(asked, 3);
    }
}
