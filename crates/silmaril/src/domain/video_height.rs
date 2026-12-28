//! What the height of the video is, from what the browser and the picture tell.

type Size = (u32, u32);

/// The sizes video sites offer, as the box each video is fitted in.
const QUALITIES: [Size; 9] = [
    (256, 144),
    (426, 240),
    (640, 360),
    (854, 480),
    (1280, 720),
    (1920, 1080),
    (2560, 1440),
    (3840, 2160),
    (7680, 4320),
];
/// Largest misfit of a picture with its own size, in levels out of 255. Measured: 0.2, up to 0.3 on grey pictures.
const FITS: f32 = 0.3;
/// Over it nothing in the picture is a video that fills the window.
const FITS_NOTHING: f32 = 2.0 * FITS;
/// The right size fits about as well as any larger one, which can only follow the same picture.
const AS_GOOD: f32 = 1.2;
/// And clearly better than any smaller one. A soft picture fits them all: it tells nothing.
const CLEARLY_BETTER: f32 = 1.5;

/// Verdicts in a row that change the height.
const AGREEING: u32 = 3;
/// More to leave a known height for none: a menu open over the video hides it for a moment.
const AGREEING_ON_NONE: u32 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VideoHeight {
    /// As the player names it: 1080 for a film of 1920 by 800.
    pub quality: u32,
    /// Height of the whole capture at the scale of the video, black bars included.
    pub lines: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Found(VideoHeight),
    /// No video fills the window.
    NoneFills,
    Unsure,
}

/// Decides on one picture of the size `capture`.
///
/// `playing` holds the videos the browser plays, each with the sizes it may have. One of them may be in another tab, so
/// the picture has the last word: when several fit, none is taken unless it stands out. `misfit` tells how far the
/// picture is from a video of that size enlarged to fill it, `None` when that cannot be measured.
pub fn judge(capture: Size, playing: &[Vec<Size>], misfit: impl Fn(Size) -> Option<f32>) -> Verdict {
    let candidate = |size: Size| Candidate { height: VideoHeight::shown(size, capture), misfit: misfit(size) };
    let alone = judge_alone(capture, candidate);

    let sizes = playing.iter().flatten();
    let mut known: Vec<Candidate> = sizes.map(|size| candidate(*size)).filter(Candidate::fits).collect();
    known.sort_by_key(|candidate| candidate.height.lines);
    known.dedup_by_key(|candidate| candidate.height.lines);

    match (known.as_slice(), alone) {
        // The picture and the browser contradict each other.
        ([], Verdict::Found(_)) if !playing.is_empty() => Verdict::Unsure,
        ([], alone) => alone,
        // The browser plays another video, larger than the one on the screen.
        ([only], Verdict::Found(seen)) if seen.lines < only.height.lines => alone,
        // Nothing in the picture speaks for it, and any of the videos could be the one on the screen.
        ([only], alone) if only.misfit.is_none() && playing.len() > 1 => alone,
        ([only], _) => Verdict::Found(only.height),
        (several, alone) => smallest_that_fits(several).map_or(alone, Verdict::Found),
    }
}

struct Candidate {
    height: VideoHeight,
    misfit: Option<f32>,
}

impl Candidate {
    fn fits(&self) -> bool {
        self.misfit.is_none_or(|misfit| misfit <= FITS)
    }
}

/// With the picture only, against every usual size.
fn judge_alone(capture: Size, candidate: impl Fn(Size) -> Candidate) -> Verdict {
    let boxed = QUALITIES.map(&candidate);
    // On a screen wider than 16:9, a film can take the whole width.
    let is_wide = capture.0 * 9 > capture.1 * 17;
    let filling = QUALITIES.into_iter().filter(|_| is_wide);
    let filling: Vec<Candidate> =
        filling.map(|(width, _)| candidate((width, width * capture.1 / capture.0.max(1)))).collect();

    if let Some(height) = smallest_that_fits(&boxed).or_else(|| smallest_that_fits(&filling)) {
        return Verdict::Found(height);
    }

    let mut misfits = boxed.iter().chain(&filling).filter_map(|candidate| candidate.misfit).peekable();
    let is_measured = misfits.peek().is_some();
    if is_measured && misfits.all(|misfit| misfit > FITS_NOTHING) { Verdict::NoneFills } else { Verdict::Unsure }
}

/// The smallest height as good as all the larger ones, when it is clearly better than the smaller ones. The very first
/// has none to beat, so it is never the answer.
fn smallest_that_fits(candidates: &[Candidate]) -> Option<VideoHeight> {
    let measured: Vec<(VideoHeight, f32)> =
        candidates.iter().filter_map(|candidate| Some((candidate.height, candidate.misfit?))).collect();
    let index = (0..measured.len()).find(|index| {
        let (_, misfit) = measured[*index];
        misfit <= FITS && measured[*index..].iter().all(|(_, larger)| misfit <= AS_GOOD * larger)
    })?;

    let (smaller, rest) = measured.split_at(index);
    let (height, misfit) = *rest.first()?;
    let is_clear = !smaller.is_empty() && smaller.iter().all(|(_, smaller)| *smaller >= CLEARLY_BETTER * misfit);
    is_clear.then_some(height)
}

impl VideoHeight {
    /// Of a video of this size enlarged to fill the capture.
    fn shown(video: Size, capture: Size) -> Self {
        let (width, height) = (video.0.max(1), video.1.max(1));
        let by_width = capture.1 as f32 * width as f32 / capture.0.max(1) as f32;
        let lines = by_width.max(height as f32).round() as u32;

        Self { quality: quality(video), lines: lines.min(capture.1) }
    }
}

fn quality((width, height): Size) -> u32 {
    let (long, short) = (width.max(height), width.min(height));
    let of_box = QUALITIES.into_iter().find(|(width, height)| *width == long && *height >= short);

    of_box.map_or(short, |(_, height)| height)
}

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

    const SCREEN: Size = (3840, 2160);

    /// A picture whose misfit is `floor` from the height `lines` up, and `under` below it.
    fn picture(lines: u32, floor: f32, under: f32) -> impl Fn(Size) -> Option<f32> {
        move |(width, height)| {
            let shown = VideoHeight::shown((width, height), SCREEN).lines;
            (shown < SCREEN.1).then_some(if shown == lines {
                floor
            } else if shown < lines {
                under
            } else {
                floor * 1.5
            })
        }
    }

    fn found(quality: u32) -> Verdict {
        Verdict::Found(VideoHeight { quality, lines: quality })
    }

    #[test]
    fn a_sharp_picture_tells_its_height_alone() {
        for lines in [240, 360, 480, 720, 1080, 1440] {
            assert_eq!(judge(SCREEN, &[], picture(lines, 0.2, 2.0)), found(lines), "{lines}");
        }
    }

    #[test]
    fn a_soft_or_black_picture_leaves_the_answer_to_the_browser() {
        for soft in [|_| Some(0.15), |_| Some(0.0)] {
            assert_eq!(judge(SCREEN, &[], soft), Verdict::Unsure);
            assert_eq!(judge(SCREEN, &[vec![(1280, 720)]], soft), found(720));
            assert_eq!(judge(SCREEN, &[vec![(1280, 720)], vec![(1920, 1080)]], soft), Verdict::Unsure, "2 videos");
            assert_eq!(judge(SCREEN, &[vec![(1920, 812), (1664, 936)]], soft), Verdict::Unsure, "2 sizes for one");
        }
    }

    #[test]
    fn the_picture_chooses_among_the_videos_the_browser_plays() {
        let playing = [vec![(640, 360)], vec![(1920, 1080)]];

        assert_eq!(judge(SCREEN, &playing, picture(1080, 0.2, 2.0)), found(1080));
        assert_eq!(judge(SCREEN, &playing, picture(360, 0.2, 2.0)), found(360));
        assert_eq!(judge(SCREEN, &playing[1..], picture(360, 0.2, 2.0)), found(360), "1080 plays in another tab");
    }

    #[test]
    fn a_video_of_the_size_of_the_screen_is_only_known_by_the_browser() {
        let sharp = |size| picture(9999, 0.2, 4.0)(size);

        assert_eq!(judge(SCREEN, &[vec![(3840, 1608)]], sharp), found(2160));
        assert_eq!(judge(SCREEN, &[], sharp), Verdict::NoneFills);

        let playing = [vec![(1280, 720)], vec![(3840, 2160)]];
        assert_eq!(judge(SCREEN, &playing, sharp), Verdict::NoneFills, "or a page, with a video in another tab");
        assert_eq!(judge(SCREEN, &playing, picture(720, 0.2, 2.0)), found(720));
        assert_eq!(judge(SCREEN, &playing[1..], picture(720, 0.2, 2.0)), found(720), "2160 plays in another tab");
    }

    #[test]
    fn a_video_in_the_middle_of_a_page_does_not_count() {
        assert_eq!(judge(SCREEN, &[vec![(640, 360)]], |_| Some(4.0)), Verdict::NoneFills);
        assert_eq!(judge(SCREEN, &[vec![(640, 360)]], picture(1440, 0.2, 2.0)), Verdict::Unsure);
    }

    #[test]
    fn the_height_is_that_of_the_whole_capture_at_the_scale_of_the_video() {
        let film = VideoHeight { quality: 1080, lines: 1080 };
        assert_eq!(VideoHeight::shown((1920, 800), SCREEN), film);
        assert_eq!(VideoHeight::shown((1440, 1080), SCREEN), film);
        assert_eq!(VideoHeight::shown((1920, 800), (3440, 1440)), VideoHeight { quality: 1080, lines: 804 });
        assert_eq!(VideoHeight::shown((1920, 1080), (2560, 1600)), VideoHeight { quality: 1080, lines: 1200 });
        assert_eq!(VideoHeight::shown((3840, 2160), (1920, 1080)), VideoHeight { quality: 2160, lines: 1080 });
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
