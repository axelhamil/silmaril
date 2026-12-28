use silmaril_settings::Settings;
use toml::{Table, Value};

use crate::domain::setting_key::NO_LIMIT;

const SOURCE_HEIGHT: &str = "source-height";
const FRAME_LIMIT: &str = "frame-limit";
/// What the first files said for a video height that is not set.
const CAPTURE: &str = "capture";

/// TOML has no null, and a missing field takes its default: a limit that is not set is written as a word.
pub fn from_settings(settings: &Settings) -> anyhow::Result<Table> {
    let mut table = Table::try_from(settings)?;
    for limit in [SOURCE_HEIGHT, FRAME_LIMIT] {
        table.entry(limit).or_insert_with(|| Value::String(NO_LIMIT.to_owned()));
    }
    shorten_numbers(&mut table);

    Ok(table)
}

pub fn into_settings(mut table: Table) -> anyhow::Result<Settings> {
    let has_no_height = take_no_limit(&mut table, SOURCE_HEIGHT);
    let has_no_frame_limit = take_no_limit(&mut table, FRAME_LIMIT);

    let mut settings: Settings = table.try_into()?;
    if has_no_height {
        settings.source_height = None;
    }
    if has_no_frame_limit {
        settings.frame_limit = None;
    }

    Ok(settings.sanitized())
}

fn take_no_limit(table: &mut Table, key: &str) -> bool {
    let is_unset = matches!(table.get(key).and_then(Value::as_str), Some(NO_LIMIT | CAPTURE));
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
