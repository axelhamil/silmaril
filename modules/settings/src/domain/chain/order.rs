use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A step of the picture that can change place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Step {
    /// Smoothing of the stairs of slanted edges.
    EdgeSmoothing,
    /// The lines of animation.
    Restore,
    /// DLSS 5.
    Neural,
    Deband,
    /// Takes the picture from the size of the source to that of the output.
    Upscale,
    Sharpness,
    Color,
}

impl Step {
    /// In the default order.
    pub const ALL: [Self; 7] =
        [Self::EdgeSmoothing, Self::Restore, Self::Neural, Self::Deband, Self::Upscale, Self::Sharpness, Self::Color];

    /// As written in the settings file and on the command line.
    pub fn name(self) -> &'static str {
        match self {
            Self::EdgeSmoothing => "edge-smoothing",
            Self::Restore => "restore",
            Self::Neural => "neural",
            Self::Deband => "deband",
            Self::Upscale => "upscale",
            Self::Sharpness => "sharpness",
            Self::Color => "color",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|step| step.name() == name)
    }
}

/// Every [`Step`], once each, in the order they run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Order([Step; Step::ALL.len()]);

impl Default for Order {
    fn default() -> Self {
        Self(Step::ALL)
    }
}

impl Order {
    /// Keeps the order of `steps`. A repeated one counts once, and a missing one goes back after all those it follows
    /// by default: a short list is enough, and sharpness never slips before DLSS 5.
    pub fn repaired(steps: impl IntoIterator<Item = Step>) -> Self {
        let mut order: Vec<Step> = Vec::with_capacity(Step::ALL.len());
        for step in steps {
            if !order.contains(&step) {
                order.push(step);
            }
        }

        for (index, step) in Step::ALL.into_iter().enumerate() {
            if order.contains(&step) {
                continue;
            }
            let last_before = order.iter().rposition(|other| Step::ALL[..index].contains(other));
            order.insert(last_before.map_or(0, |last| last + 1), step);
        }

        order.try_into().map(Self).unwrap_or_default()
    }

    pub fn steps(self) -> impl DoubleEndedIterator<Item = Step> + ExactSizeIterator {
        self.0.into_iter()
    }

    pub fn position(self, step: Step) -> usize {
        self.0.iter().position(|other| *other == step).unwrap_or(0)
    }

    pub fn is_before(self, first: Step, second: Step) -> bool {
        self.position(first) < self.position(second)
    }

    /// Takes `step` out and puts it back so that it ends at `position`. Past the end, it goes last.
    pub fn move_to(&mut self, step: Step, position: usize) {
        let (from, to) = (self.position(step), position.min(self.0.len() - 1));

        if from < to {
            self.0[from..=to].rotate_left(1);
        } else {
            self.0[to..=from].rotate_right(1);
        }
    }
}

impl Serialize for Order {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Order {
    /// An unknown name is dropped, not refused: one bad value must not refuse the whole file.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let names = Vec::<String>::deserialize(deserializer)?;
        Ok(Self::repaired(names.iter().filter_map(|name| Step::named(name))))
    }
}

#[cfg(test)]
mod tests {
    use serde::de::value::{Error, SeqDeserializer};

    use super::*;

    fn read(names: &[&str]) -> Vec<&'static str> {
        let names = SeqDeserializer::<_, Error>::new(names.iter().copied());
        Order::deserialize(names).expect("a list of names always loads").steps().map(Step::name).collect()
    }

    #[test]
    fn an_order_is_read_back_as_it_was_written() {
        let backwards = Order::repaired(Step::ALL.into_iter().rev());

        let written = toml::Value::try_from(backwards).expect("a list of names");

        assert_eq!(written[0].as_str(), Some("color"));
        assert_eq!(written.try_into(), Ok(backwards));
    }

    #[test]
    fn an_order_with_missing_unknown_or_repeated_steps_is_repaired() {
        assert_eq!(read(&[]), Step::ALL.map(Step::name));
        assert_eq!(
            read(&["upscale", "neural", "color"]),
            ["edge-smoothing", "restore", "upscale", "neural", "deband", "sharpness", "color"]
        );
        assert_eq!(
            read(&["edge-smoothing", "deband", "upscale", "neural"]),
            ["edge-smoothing", "restore", "deband", "upscale", "neural", "sharpness", "color"]
        );
        assert_eq!(
            read(&["edge-smoothing", "upscale", "sepia", "neural", "upscale", "deband", "sharpness", "color"]),
            ["edge-smoothing", "restore", "upscale", "neural", "deband", "sharpness", "color"]
        );
    }

    #[test]
    fn a_moved_step_ends_where_it_is_dropped() {
        let moved = |step, position| {
            let mut order = Order::default();
            order.move_to(step, position);
            order.steps().map(Step::name).collect::<Vec<_>>()
        };

        assert_eq!(
            moved(Step::Color, 0),
            ["color", "edge-smoothing", "restore", "neural", "deband", "upscale", "sharpness"]
        );
        assert_eq!(
            moved(Step::EdgeSmoothing, 99),
            ["restore", "neural", "deband", "upscale", "sharpness", "color", "edge-smoothing"]
        );
    }
}
