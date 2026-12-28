use super::{Verdict, VideoHeight};

/// Verdicts in a row that change the height.
const AGREEING: u32 = 3;
/// More to leave a known height for none: a menu open over the video hides it for a moment.
const AGREEING_ON_NONE: u32 = 8;

/// Follows the verdicts without ever flicking: only several in a row change the height, and the unsure ones count for
/// nothing.
#[derive(Debug, Default)]
pub struct VideoHeightTracker {
    current: Option<VideoHeight>,
    /// Another answer, with the verdicts that gave it in a row.
    pending: Option<(Option<VideoHeight>, u32)>,
}

impl VideoHeightTracker {
    pub fn current(&self) -> Option<VideoHeight> {
        self.current
    }

    /// Whether a change is about to be decided: the next verdict should come soon.
    pub fn is_settling(&self) -> bool {
        self.pending.is_some()
    }

    /// Whether the height changed.
    pub fn follow(&mut self, verdict: Verdict) -> bool {
        let answer = match verdict {
            Verdict::Found(height) => Some(height),
            Verdict::NoneFills => None,
            Verdict::Unsure => return false,
        };
        if answer == self.current {
            self.pending = None;
            return false;
        }

        let before = self.pending.filter(|(pending, _)| *pending == answer).map_or(0, |(_, count)| count);
        let count = before + 1;
        let needed = if answer.is_some() { AGREEING } else { AGREEING_ON_NONE };
        if count < needed {
            self.pending = Some((answer, count));
            return false;
        }

        self.current = answer;
        self.pending = None;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(quality: u32) -> Verdict {
        Verdict::Found(VideoHeight { quality, lines: quality })
    }

    #[test]
    fn the_height_changes_after_several_verdicts_that_agree() {
        let mut tracker = VideoHeightTracker::default();
        let mut follow = |verdicts: &[Verdict]| {
            for verdict in verdicts {
                tracker.follow(*verdict);
            }
            tracker.current().map(|height| height.quality)
        };

        assert_eq!(follow(&[found(720), found(720)]), None);
        assert_eq!(follow(&[Verdict::Unsure, found(720)]), Some(720), "an unsure one neither counts nor forgets");
        assert_eq!(follow(&[found(1080), found(1080), found(720), found(1080), found(1080)]), Some(720));
        assert_eq!(follow(&[Verdict::Unsure; 50]), Some(720), "the last sure height stays");
        assert_eq!(follow(&[Verdict::NoneFills; 7]), Some(720), "a menu over the video");
        assert_eq!(follow(&[Verdict::NoneFills]), None);
    }
}
