/// A window of the desktop that may play a video.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Window {
    /// Stays the same when the title changes.
    pub id: String,
    pub app: String,
    pub title: String,
    pub focused: bool,
}

impl Window {
    /// Whether both are the same window, seen at two moments.
    pub fn is_same(&self, other: &Self) -> bool {
        self.id == other.id
    }

    /// The text that finds this window again.
    pub fn text(&self) -> &str {
        if self.title.trim().is_empty() { &self.app } else { &self.title }
    }
}
