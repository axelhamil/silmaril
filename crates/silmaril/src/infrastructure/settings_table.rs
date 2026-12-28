use silmaril_settings::{Block, Settings};
use toml::{Table, Value};

use crate::domain::{setting_catalog::SettingKey, setting_key::NO_LIMIT};

const FRAME_LIMIT: &str = "frame-limit";

/// TOML has no null, and a missing field takes its default: a frame limit that is not set is written as a word.
pub fn from_settings(settings: &Settings) -> anyhow::Result<Table> {
    let mut table = Table::try_from(settings)?;
    table.entry(FRAME_LIMIT).or_insert_with(|| Value::String(NO_LIMIT.to_owned()));
    shorten_numbers(&mut table);

    Ok(table)
}

pub fn into_settings(mut table: Table) -> anyhow::Result<Settings> {
    for name in unknown_names(&table) {
        log::warn!("no setting is named \"{name}\": it is left out, check its spelling");
    }
    let has_no_frame_limit = take_no_limit(&mut table, FRAME_LIMIT);

    let mut settings: Settings = table.try_into()?;
    if has_no_frame_limit {
        settings.frame_limit = None;
    }

    Ok(settings.sanitized())
}

/// What a file holds that is no setting.
fn unknown_names(table: &Table) -> Vec<String> {
    let is_known = |name: &String| SettingKey::ALL.iter().any(|key| key.name() == name);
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
        let text = "order = [\"uspcale\", \"color\", \"neural\"]\n[detail]\nsharpnes = 1.0\ngrain = 0.5\n[detial]\ngrain = 1.0\n";
        let mut names = unknown_names(&text.parse().expect("TOML"));
        names.sort();

        assert_eq!(names, ["detail.sharpnes", "detial.grain", "uspcale"]);

        let settings = read(text);
        assert_eq!(settings.detail.grain, 0.5);
        assert!(settings.order.is_before(Block::Color, Block::Neural));
        assert!(unknown_names(&from_settings(&Settings::default()).expect("a table")).is_empty());
    }
}
