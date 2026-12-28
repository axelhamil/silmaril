use std::path::PathBuf;

use clap::{Parser, Subcommand};
use silmaril_settings::Choice;

use crate::{
    application::{
        error::AppResult,
        ports::ModelRepository,
        use_cases::{
            apply_preset::ApplyPreset,
            diagnose::{Diagnose, Verdict},
            import_model::ImportModel,
            list_windows::ListWindows,
            start_session::StartSession,
            stop_session::StopSession,
            toggle_compare::ToggleCompare,
            toggle_session::ToggleSession,
            update_setting::UpdateSetting,
        },
    },
    domain::setting_key::SettingKey,
};

/// Enhances the video playing in a window. Without a command, opens the control panel.
#[derive(Parser)]
#[command(name = "silmaril", version)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Subcommand)]
pub enum Command {
    /// Enhance a window, until `stop` or until it closes
    Start(WindowArgument),
    /// Stop the overlay
    Stop,
    /// Stop the overlay, or start it when none runs
    Toggle(WindowArgument),
    /// Show the original next to the result, or stop showing it
    Compare,
    /// Change a setting, now and for the next time
    #[command(after_help = setting_names())]
    Set {
        /// Its name, from the list below
        key: String,
        /// on, off, a number, none or a name, depending on the setting
        #[arg(allow_hyphen_values = true)]
        value: String,
    },
    /// Apply a preset
    Preset { name: String },
    /// List the windows that can be enhanced
    Windows,
    /// Import the DLSS 5 model, or show what is imported
    #[command(subcommand)]
    Model(ModelCommand),
    /// Say what works on this machine and what is missing
    Doctor,
}

#[derive(clap::Args)]
pub struct WindowArgument {
    /// Part of the title or of the application name. The focused window by default
    #[arg(long, value_name = "TEXT")]
    window: Option<String>,
}

#[derive(Subcommand)]
pub enum ModelCommand {
    /// Read the networks out of your own copy of nvngx_dlssnr.dll
    Import { dll: PathBuf },
    /// Show which networks are imported
    Status,
}

/// What the commands call.
pub struct CliController {
    pub start: StartSession,
    pub stop: StopSession,
    pub toggle: ToggleSession,
    pub compare: ToggleCompare,
    pub update: UpdateSetting,
    pub apply_preset: ApplyPreset,
    pub windows: ListWindows,
    pub import_model: ImportModel,
    pub models: std::sync::Arc<dyn ModelRepository>,
    pub diagnose: Diagnose,
}

impl CliController {
    /// Whether the command found everything in order.
    pub fn run(&self, command: Command) -> AppResult<bool> {
        match command {
            Command::Start(argument) => self.start.execute(argument.window.as_deref())?,
            Command::Stop => self.stop()?,
            Command::Toggle(argument) => self.toggle.execute(argument.window.as_deref())?,
            Command::Compare => self.compare()?,
            Command::Set { key, value } => self.set(&key, &value)?,
            Command::Preset { name } => {
                self.apply_preset.execute(&name)?;
                println!("Preset {name}");
            }
            Command::Windows => self.list_windows()?,
            Command::Model(ModelCommand::Import { dll }) => {
                let networks = self.import_model.execute(&dll)?;
                networks.iter().for_each(|network| println!("Imported {}", network.selected().label));
            }
            Command::Model(ModelCommand::Status) => self.show_models(),
            Command::Doctor => return Ok(self.show_diagnosis()),
        }

        Ok(true)
    }

    fn stop(&self) -> AppResult<()> {
        let was_running = self.stop.execute()?;
        println!("{}", if was_running { "Stopped" } else { "Nothing is running" });

        Ok(())
    }

    fn compare(&self) -> AppResult<()> {
        let is_shown = self.compare.execute()?;
        println!("{}", if is_shown { "Comparison on" } else { "Comparison off" });

        Ok(())
    }

    fn set(&self, key: &str, value: &str) -> AppResult<()> {
        let updated = self.update.execute(key, value)?;
        println!("{} = {}", updated.key.name(), updated.value);

        Ok(())
    }

    fn list_windows(&self) -> AppResult<()> {
        for window in self.windows.execute()? {
            let mark = if window.focused { "*" } else { " " };
            println!("{mark} {:<24} {}", window.app, window.title);
        }

        Ok(())
    }

    fn show_models(&self) {
        let imported = self.models.imported();
        if imported.is_empty() {
            println!("No model imported. Run: silmaril model import <nvngx_dlssnr.dll>");
        }

        imported.iter().for_each(|network| println!("{} is imported", network.selected().label));
    }

    fn show_diagnosis(&self) -> bool {
        let checks = self.diagnose.execute();

        for check in &checks {
            let verdict = match check.verdict {
                Verdict::Works => "ok",
                Verdict::Optional => "optional",
                Verdict::Blocks => "missing",
            };
            println!("{verdict:<9} {:<9} {}", check.subject, check.detail);
        }

        checks.iter().all(|check| check.verdict != Verdict::Blocks)
    }
}

fn setting_names() -> String {
    let names: Vec<String> = SettingKey::ALL.iter().map(|key| format!("  {}", key.usage())).collect();

    format!("Settings:\n{}\n\nThe last part of a name is enough when it is unique: sharpness.", names.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_negative_value_is_not_taken_for_an_option() {
        let cli = Cli::try_parse_from(["silmaril", "set", "color.warmth", "-0.5"]).expect("parses");

        assert!(matches!(cli.command, Some(Command::Set { value, .. }) if value == "-0.5"));
    }
}
