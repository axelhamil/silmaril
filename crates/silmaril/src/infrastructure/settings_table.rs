use silmaril_settings::Settings;
use toml::{Table, Value};

/// TOML has no null and a missing field takes its default, so "keep the size of the capture" needs a word of its own.
const CAPTURE: &str = "capture";
const SOURCE_HEIGHT: &str = "source-height";

pub fn from_settings(settings: &Settings) -> anyhow::Result<Table> {
    let mut table = Table::try_from(settings)?;
    if settings.source_height.is_none() {
        table.insert(SOURCE_HEIGHT.to_owned(), Value::String(CAPTURE.to_owned()));
    }
    shorten_numbers(&mut table);

    Ok(table)
}

pub fn into_settings(mut table: Table) -> anyhow::Result<Settings> {
    let keeps_capture = table.get(SOURCE_HEIGHT).and_then(Value::as_str) == Some(CAPTURE);
    if keeps_capture {
        table.remove(SOURCE_HEIGHT);
    }

    let mut settings: Settings = table.try_into()?;
    if keeps_capture {
        settings.source_height = None;
    }

    Ok(settings.sanitized())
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
