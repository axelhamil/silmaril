use std::fmt;
use std::str::FromStr;

use serde::de::{Error, Unexpected, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

const AUTO: &str = "auto";
const CAPTURE: &str = "none";
/// What the first files said for [`SourceHeight::Capture`].
const FORMER_CAPTURE: &str = "capture";

const SMALLEST: u32 = 144;
const LARGEST: u32 = 4320;

/// Height the frame is brought down to before anything else: the real height of the video.
///
/// Written `auto`, `auto-1080`, `none` or a number.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SourceHeight {
    /// Follows the video.
    #[default]
    Auto,
    /// Follows the video, never below this height.
    AutoFrom(u32),
    /// The capture as it is.
    Capture,
    Lines(u32),
}

impl SourceHeight {
    /// The height of a video nothing is known about.
    pub const FALLBACK: u32 = 1080;
    /// What [`str::parse`] accepts.
    pub const EXPECTED: &str = "auto, auto-1080, none, or a whole number from 144 to 4320";

    /// The height to work at, `None` for the capture as it is. `found` is the height of the video, once known.
    pub fn lines(self, found: Option<u32>) -> Option<u32> {
        let found = found.unwrap_or(Self::FALLBACK);

        match self {
            Self::Auto => Some(found),
            Self::AutoFrom(least) => Some(found.max(least)),
            Self::Capture => None,
            Self::Lines(lines) => Some(lines),
        }
    }

    pub fn is_automatic(self) -> bool {
        matches!(self, Self::Auto | Self::AutoFrom(_))
    }

    /// The same choice, that never goes below `least`.
    pub fn at_least(self, least: u32) -> Self {
        match self {
            Self::Auto => Self::AutoFrom(least),
            Self::AutoFrom(lines) => Self::AutoFrom(lines.max(least)),
            Self::Capture => Self::Capture,
            Self::Lines(lines) => Self::Lines(lines.max(least)),
        }
    }

    pub(crate) fn sanitized(self) -> Self {
        let fix = |lines: u32| lines.clamp(SMALLEST, LARGEST);

        match self {
            Self::AutoFrom(least) => Self::AutoFrom(fix(least)),
            Self::Lines(lines) => Self::Lines(fix(lines)),
            other => other,
        }
    }
}

impl fmt::Display for SourceHeight {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Auto => formatter.write_str(AUTO),
            Self::AutoFrom(least) => write!(formatter, "{AUTO}-{least}"),
            Self::Capture => formatter.write_str(CAPTURE),
            Self::Lines(lines) => write!(formatter, "{lines}"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotASourceHeight;

impl FromStr for SourceHeight {
    type Err = NotASourceHeight;

    /// A number out of range is brought back to the nearest accepted one.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let number = |text: &str| text.parse::<u32>().map_err(|_| NotASourceHeight);

        let height = match text {
            AUTO => Self::Auto,
            CAPTURE | FORMER_CAPTURE => Self::Capture,
            _ => match text.strip_prefix(AUTO).and_then(|rest| rest.strip_prefix('-')) {
                Some(least) => Self::AutoFrom(number(least)?),
                None => Self::Lines(number(text)?),
            },
        };

        Ok(height.sanitized())
    }
}

impl Serialize for SourceHeight {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Lines(lines) => serializer.serialize_u32(*lines),
            word => serializer.collect_str(word),
        }
    }
}

impl<'de> Deserialize<'de> for SourceHeight {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(NumberOrWord)
    }
}

struct NumberOrWord;

impl Visitor<'_> for NumberOrWord {
    type Value = SourceHeight;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("\"auto\", \"none\" or a number of lines")
    }

    fn visit_u64<E: Error>(self, lines: u64) -> Result<SourceHeight, E> {
        Ok(SourceHeight::Lines(u32::try_from(lines).unwrap_or(u32::MAX)))
    }

    fn visit_i64<E: Error>(self, lines: i64) -> Result<SourceHeight, E> {
        self.visit_u64(u64::try_from(lines).unwrap_or(0))
    }

    fn visit_str<E: Error>(self, text: &str) -> Result<SourceHeight, E> {
        text.parse().map_err(|NotASourceHeight| E::invalid_value(Unexpected::Str(text), &self))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_is_read_back() {
        for height in
            [SourceHeight::Auto, SourceHeight::AutoFrom(1080), SourceHeight::Capture, SourceHeight::Lines(720)]
        {
            assert_eq!(height.to_string().parse(), Ok(height));
        }
        assert_eq!("99999".parse(), Ok(SourceHeight::Lines(4320)));
        for nonsense in ["", "auto-", "autobahn", "720p"] {
            assert_eq!(nonsense.parse::<SourceHeight>(), Err(NotASourceHeight), "{nonsense}");
        }
    }

    #[test]
    fn automatic_follows_the_video_and_a_number_does_not() {
        assert_eq!(SourceHeight::Auto.lines(Some(720)), Some(720));
        assert_eq!(SourceHeight::Auto.lines(None), Some(1080));
        assert_eq!(SourceHeight::Auto.at_least(1080).lines(Some(720)), Some(1080));
        assert_eq!(SourceHeight::Auto.at_least(1080).lines(Some(2160)), Some(2160));
        assert_eq!(SourceHeight::Lines(480).lines(Some(720)), Some(480));
        assert_eq!(SourceHeight::Capture.lines(Some(720)), None);
    }
}
