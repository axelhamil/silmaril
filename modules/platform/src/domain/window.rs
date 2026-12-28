//! The windows of the desktop, and which one to enhance.

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WindowInfo {
    /// Stays the same when the title changes.
    pub id: String,
    pub app: String,
    pub title: String,
    pub focused: bool,
}

impl WindowInfo {
    /// Whether both are the same window, seen at two moments.
    pub fn is_same(&self, other: &Self) -> bool {
        self.id == other.id
    }

    pub fn belongs_to(&self, app: &str) -> bool {
        self.app.eq_ignore_ascii_case(app)
    }

    /// The text that finds this window again.
    pub fn text(&self) -> &str {
        if self.title.trim().is_empty() { &self.app } else { &self.title }
    }
}

/// The window to enhance.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Target {
    #[default]
    Focused,
    /// First window whose application or title contains the text, case ignored.
    Matching(String),
}

impl Target {
    /// Without a text, or with a blank one, the focused window.
    pub fn from_text(text: Option<&str>) -> Self {
        match text.map(str::trim) {
            None | Some("") => Self::Focused,
            Some(text) => Self::Matching(text.to_owned()),
        }
    }
}

/// How this desktop lets a window be captured and the result shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mechanism {
    pub name: &'static str,
    /// What the user must know because the result cannot always follow the video, in full sentences.
    pub limit: Option<String>,
}

/// The rule of [`Target::Matching`].
pub(crate) fn matches(app: &str, title: &str, text: &str) -> bool {
    let text = text.to_lowercase();
    app.to_lowercase().contains(&text) || title.to_lowercase().contains(&text)
}

/// What to call a window: some have no title.
pub(crate) fn title_or_app<'a>(title: &'a str, app: &'a str) -> &'a str {
    if title.is_empty() { app } else { title }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_looked_for_in_the_application_and_the_title_case_ignored() {
        assert!(matches("Firefox", "A film", "fireFox"));
        assert!(matches("Firefox", "A Film", "a film"));
        assert!(!matches("Firefox", "A film", "mpv"));
    }
}
