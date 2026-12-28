use silmaril_settings::{Block, Detail, Settings};
use toml::{Table, Value};

use crate::domain::{setting_catalog::SettingKey, setting_key::NO_LIMIT};

const FRAME_LIMIT: &str = "frame-limit";
/// Which way the values are written. A file without it is of the first way.
const FORMAT: &str = "format";
/// Since the second way, the sharpness is what the eye sees, no longer the strength of the filter.
const CURRENT_FORMAT: i64 = 2;

/// TOML has no null, and a missing field takes its default: a frame limit that is not set is written as a word.
pub fn from_settings(settings: &Settings) -> anyhow::Result<Table> {
    let mut table = Table::try_from(settings)?;
    table.entry(FRAME_LIMIT).or_insert_with(|| Value::String(NO_LIMIT.to_owned()));
    table.insert(FORMAT.to_owned(), Value::Integer(CURRENT_FORMAT));
    shorten_numbers(&mut table);

    Ok(table)
}

pub fn into_settings(mut table: Table) -> anyhow::Result<Settings> {
    for name in unknown_names(&table) {
        log::warn!("no setting is named \"{name}\": it is left out, check its spelling");
    }
    let format = table.remove(FORMAT).and_then(|format| format.as_integer()).unwrap_or(1);
    let stated = names("", &table);
    let has_no_frame_limit = take_no_limit(&mut table, FRAME_LIMIT);

    let mut settings: Settings = table.try_into()?;
    if has_no_frame_limit {
        settings.frame_limit = None;
    }
    if format < CURRENT_FORMAT && stated.iter().any(|name| name == SettingKey::Sharpness.name()) {
        settings.detail.sharpness = Detail::sharpness_of_strength(settings.detail.sharpness);
    }

    Ok(settings.sanitized())
}

/// What a file holds that is no setting, or no longer one.
fn unknown_names(table: &Table) -> Vec<String> {
    let is_known = |name: &String| name == FORMAT || SettingKey::ALL.iter().any(|key| key.name() == name);
    let steps = table.get(SettingKey::Order.name()).and_then(Value::as_array).into_iter().flatten();
    let steps = steps.filter_map(Value::as_str).filter(|step| Block::named(step).is_none()).map(str::to_owned);

    names("", table).into_iter().filter(|name| !is_known(name)).chain(steps).collect()
}

/// The path of every value.
fn names(prefix: &str, table: &Table) -> Vec<String> {
    table
        .iter()
        .flat_map(|(name, value)| match value {
            Value::Table(child) => names(&format!("{prefix}{name}."), child),
            _ => vec![format!("{prefix}{name}")],
        })
        .collect()
}

fn take_no_limit(table: &mut Table, key: &str) -> bool {
    let is_unset = matches!(table.get(key).and_then(Value::as_str), Some(NO_LIMIT));
    if is_unset {
        table.remove(key);
    }

    is_unset
}

/// Writes 0.7 rather than 0.699999988079071, its value once widened from 32 to 64 bits.
fn shorten_numbers(table: &mut Table) {
    for (_, value) in table.iter_mut() {
        match value {
            Value::Float(number) => *number = shortest(*number),
            Value::Table(child) => shorten_numbers(child),
            _ => {}
        }
    }
}

fn shortest(number: f64) -> f64 {
    (number as f32).to_string().parse().unwrap_or(number)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Settings {
        into_settings(text.parse().expect("TOML")).expect("settings")
    }

    #[test]
    fn what_is_no_setting_is_named_and_the_rest_is_kept() {
        let text = "order = [\"uspcale\", \"denoise\"]\n[detail]\nsharpnes = 1.0\ngrain = 0.5\n[detial]\ngrain = 1.0\n";
        let mut names = unknown_names(&text.parse().expect("TOML"));
        names.sort();

        assert_eq!(names, ["detail.sharpnes", "detial.grain", "uspcale"]);
        assert_eq!(read(text).detail.grain, 0.5);
        assert!(unknown_names(&from_settings(&Settings::default()).expect("a table")).is_empty());
    }

    #[test]
    fn an_old_sharpness_gives_the_same_picture() {
        for strength in [0.0, 0.1, 0.4, 0.6, 1.0, 1.7] {
            let old = read(&format!("[detail]\nsharpness = {strength:?}\n"));
            assert!((old.detail.sharpness_strength() - strength).abs() < 1e-3, "{strength}");

            let saved = from_settings(&old).expect("a table");
            let again = into_settings(saved).expect("settings").detail.sharpness;
            assert!((again - old.detail.sharpness).abs() < 1e-6, "converted once only");
        }
        assert_eq!(read(""), Settings::default());
    }
}
