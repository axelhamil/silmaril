use silmaril_settings::Settings;

use super::setting_catalog::SettingKey;
use super::setting_key::Slot;

/// The settings whose words hold every word of `query`, in the order of the chain.
pub fn search(query: &str) -> Vec<SettingKey> {
    let query = query.to_lowercase();
    let wanted: Vec<&str> = query.split_whitespace().collect();
    let holds_all = |key: &SettingKey| {
        let words = words_of(*key);
        wanted.iter().all(|word| words.contains(word))
    };

    SettingKey::ALL.iter().copied().filter(holds_all).collect()
}

fn words_of(key: SettingKey) -> String {
    let setting = key.definition();
    let mut words = vec![setting.name, setting.label, setting.hint, setting.when, setting.step.words().title];
    if let Slot::Choice(choice) = key.slot(&mut Settings::default()) {
        words.extend(choice.options().iter().flat_map(|option| [option.label, option.summary]));
    }

    words.join(" ").to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_setting_is_found_by_what_is_seen_on_screen() {
        assert_eq!(search("STRIPES"), [SettingKey::Deband, SettingKey::DebandRange]);
        assert_eq!(search("stains of color"), [SettingKey::ColorNoise]);
        assert!(search("fsr").contains(&SettingKey::Upscaler), "an option is found too");
        assert!(search("color").contains(&SettingKey::Warmth), "a whole step is found by its title");
        assert!(search("cheese").is_empty());
    }
}
