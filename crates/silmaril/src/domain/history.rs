use silmaril_settings::Settings;

use super::{preset::with_moment_of, setting_catalog::SettingKey};

const LONGEST: usize = 50;

/// The past states of the picture settings. What belongs to the moment or to
/// the computer, such as the comparison or the keys, is not part of them.
#[derive(Debug, Clone, Default)]
pub struct History {
    /// The state after the last change that is over.
    settled: Settings,
    past: Vec<Settings>,
}

impl History {
    pub fn starting_at(settings: &Settings) -> Self {
        Self { settled: settings.clone(), past: Vec::new() }
    }

    /// Ends the change going on, so that a slider dragged across is undone in one go.
    pub fn settle(&mut self, current: &Settings) {
        if picture_changes(&self.settled, current).is_empty() {
            return;
        }

        self.past.push(std::mem::replace(&mut self.settled, current.clone()));
        if self.past.len() > LONGEST {
            self.past.remove(0);
        }
    }

    /// The settings that `undo` would bring back, none when there is nothing to undo.
    pub fn last_change(&self, current: &Settings) -> Vec<SettingKey> {
        let ongoing = picture_changes(&self.settled, current);
        if !ongoing.is_empty() {
            return ongoing;
        }

        self.past.last().map(|before| picture_changes(before, &self.settled)).unwrap_or_default()
    }

    pub fn undo(&mut self, current: &mut Settings) {
        self.settle(current);
        let Some(before) = self.past.pop() else {
            return;
        };

        *current = with_moment_of(before, current);
        self.settled = current.clone();
    }
}

/// The settings of the picture that differ, in the order of the chain.
pub fn picture_changes(before: &Settings, after: &Settings) -> Vec<SettingKey> {
    let differs = |key: &SettingKey| key.value_text(before) != key.value_text(after);
    let kept = [SettingKey::ShowStats, SettingKey::GraphicsCard, SettingKey::CheckUpdates];
    let is_of_the_moment = |key: &SettingKey| !key.definition().step.is_of_the_chain() || kept.contains(key);

    SettingKey::ALL.iter().copied().filter(|key| !is_of_the_moment(key) && differs(key)).collect()
}

#[cfg(test)]
mod tests {
    use silmaril_settings::Block;

    use super::*;

    fn sharpened(sharpness: f32) -> Settings {
        let mut settings = Settings::default();
        settings.detail.sharpness = sharpness;
        settings
    }

    #[test]
    fn a_drag_is_undone_in_one_go_then_the_change_before_it() {
        let mut history = History::starting_at(&sharpened(0.1));
        history.settle(&sharpened(0.2));
        let mut current = sharpened(0.3);
        current.detail.sharpness = 0.9;

        assert_eq!(history.last_change(&current), [SettingKey::Sharpness]);
        history.undo(&mut current);
        assert_eq!(current, sharpened(0.2));
        history.undo(&mut current);
        assert_eq!(current, sharpened(0.1));

        assert!(history.last_change(&current).is_empty());
        history.undo(&mut current);
        assert_eq!(current, sharpened(0.1));
    }

    #[test]
    fn a_new_order_is_a_change_that_undo_takes_back() {
        let mut history = History::starting_at(&sharpened(0.1));
        let mut current = sharpened(0.1);
        current.order.move_to(Block::Neural, 3);

        assert_eq!(history.last_change(&current), [SettingKey::Order]);
        history.undo(&mut current);

        assert_eq!(current, sharpened(0.1));
    }

    #[test]
    fn undo_leaves_the_comparison_as_it_is() {
        let mut history = History::starting_at(&sharpened(0.1));
        let mut current = sharpened(0.9);
        current.compare.enabled = true;

        history.undo(&mut current);

        assert_eq!(current.detail.sharpness, 0.1);
        assert!(current.compare.enabled);
        assert!(history.last_change(&current).is_empty());
    }
}
