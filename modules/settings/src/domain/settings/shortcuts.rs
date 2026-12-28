use serde::{Deserialize, Serialize};

/// The keys the panel writes in the lines it gives to copy, such as `SUPER + F9`. Silmaril itself listens to no key.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Shortcuts {
    pub start: String,
    pub compare: String,
    pub next_preset: String,
    pub neural: String,
    pub screenshot: String,
}

impl Default for Shortcuts {
    fn default() -> Self {
        Self {
            start: "SUPER + F9".to_owned(),
            compare: "SUPER + F10".to_owned(),
            next_preset: "SUPER + F11".to_owned(),
            neural: "SUPER + F12".to_owned(),
            screenshot: "SUPER + F8".to_owned(),
        }
    }
}

impl Shortcuts {
    pub const LONGEST: usize = 40;

    /// Names of keys joined by `+`, and nothing that could end a line of another program's settings. Empty for none.
    pub fn is_valid(keys: &str) -> bool {
        keys.len() <= Self::LONGEST && keys.chars().all(Self::can_hold)
    }

    pub fn can_hold(letter: char) -> bool {
        letter.is_ascii_alphanumeric() || matches!(letter, '_' | '+' | ' ')
    }

    pub(crate) fn sanitize(&mut self) {
        let Self { start, compare, next_preset, neural, screenshot } = Self::default();
        let keys = [
            (&mut self.start, start),
            (&mut self.compare, compare),
            (&mut self.next_preset, next_preset),
            (&mut self.neural, neural),
            (&mut self.screenshot, screenshot),
        ];

        for (keys, default) in keys {
            if !Self::is_valid(keys) {
                *keys = default;
            }
        }
    }
}
