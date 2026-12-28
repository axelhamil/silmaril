use std::{
    io::{self, Write},
    path::PathBuf,
};

use clap::{Parser, Subcommand};

use crate::{
    application::{
        error::AppResult,
        package_offer::{LICENSE_NOTICE, PackageOffer, megabytes},
        ports::{ModelRepository, VideoPackage},
        use_cases::{
            apply_preset::ApplyPreset,
            diagnose::{Diagnose, Finding},
            import_model::ImportModel,
            install_rtx_video::{InstallOutcome, InstallRtxVideo},
            list_windows::ListWindows,
            remove_rtx_video::RemoveRtxVideo,
            start_session::StartSession,
            stop_session::StopSession,
            take_screenshot::TakeScreenshot,
            toggle_compare::ToggleCompare,
            toggle_session::ToggleSession,
            update_setting::UpdateSetting,
        },
    },
    domain::{choice::Choice, preset::Neighbor, setting_catalog::SettingKey},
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
        /// on, off, a number, none, a name or names, depending on the setting
        #[arg(allow_hyphen_values = true)]
        value: String,
    },
    /// Apply a preset, or go to the one beside it
    Preset {
        /// Its name, or next, or previous
        name: String,
    },
    /// Save what the overlay shows as a PNG file, and print where
    Screenshot {
        /// A file that does not exist yet. A new one in the Pictures folder by default
        path: Option<PathBuf>,
    },
    /// List the windows that can be enhanced
    Windows,
    /// Import the DLSS 5 model, or show what is imported
    #[command(subcommand)]
    Model(ModelCommand),
    /// Install NVIDIA's RTX Video upscaler, or remove it
    #[command(subcommand)]
    RtxVideo(RtxVideoCommand),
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

#[derive(Subcommand)]
pub enum RtxVideoCommand {
    /// Download NVIDIA's package from NVIDIA, once you agree to its licence
    Install {
        /// Agree to NVIDIA's licence without being asked
        #[arg(long)]
        accept_license: bool,
    },
    /// Delete the package from this machine
    Remove,
    /// Show whether the package is installed
    Status,
}

const STOPPED: &str = "Stopped";

/// What the commands call.
pub struct CliController {
    pub start: StartSession,
    pub stop: StopSession,
    pub toggle: ToggleSession,
    pub compare: ToggleCompare,
    pub update: UpdateSetting,
    pub apply_preset: ApplyPreset,
    pub take_screenshot: TakeScreenshot,
    pub windows: ListWindows,
    pub import_model: ImportModel,
    pub models: std::sync::Arc<dyn ModelRepository>,
    pub install_rtx_video: InstallRtxVideo,
    pub remove_rtx_video: RemoveRtxVideo,
    pub rtx_video: std::sync::Arc<dyn VideoPackage>,
    pub diagnose: Diagnose,
}

impl CliController {
    /// Whether the command found everything in order.
    pub fn run(&self, command: Command) -> AppResult<bool> {
        match command {
            Command::Start(argument) => self.start.execute(argument.window.as_deref())?,
            Command::Stop => self.stop()?,
            Command::Toggle(argument) => {
                if self.toggle.execute(argument.window.as_deref())? {
                    println!("{STOPPED}");
                }
            }
            Command::Compare => self.compare()?,
            Command::Set { key, value } => self.set(&key, &value)?,
            Command::Preset { name } => self.preset(&name)?,
            Command::Screenshot { path } => {
                println!("{}", self.take_screenshot.execute(path.as_deref())?.display());
            }
            Command::Windows => self.list_windows()?,
            Command::Model(ModelCommand::Import { dll }) => {
                let networks = self.import_model.execute(&dll)?;
                networks.iter().for_each(|network| println!("Imported {}", network.selected().label));
            }
            Command::Model(ModelCommand::Status) => return Ok(self.show_models()),
            Command::RtxVideo(command) => return self.rtx_video(&command),
            Command::Doctor => return Ok(self.show_diagnosis()),
        }

        Ok(true)
    }

    fn stop(&self) -> AppResult<()> {
        let was_running = self.stop.execute()?;
        println!("{}", if was_running { STOPPED } else { "Nothing is running" });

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

    fn preset(&self, name: &str) -> AppResult<()> {
        let applied = match Neighbor::named(name) {
            Some(side) => self.apply_preset.go_to(side)?.to_string(),
            None => {
                self.apply_preset.execute(name)?;
                name.to_owned()
            }
        };
        println!("Preset {applied}");

        Ok(())
    }

    fn list_windows(&self) -> AppResult<()> {
        for window in self.windows.execute()? {
            let mark = if window.focused { "*" } else { " " };
            println!("{mark} {:<24} {}", window.app, window.title);
        }

        Ok(())
    }

    /// Whether each network that is imported can be used.
    fn show_models(&self) -> bool {
        let imported = self.models.imported();
        if imported.is_empty() {
            println!("No model imported. Run: silmaril model import <nvngx_dlssnr.dll>");
        }

        let mut is_sound = true;
        for network in imported {
            let label = network.selected().label;
            match self.models.check(network) {
                Ok(()) => println!("{label} is imported"),
                Err(error) => {
                    println!("{label}: {error}");
                    is_sound = false;
                }
            }
        }

        is_sound
    }

    fn rtx_video(&self, command: &RtxVideoCommand) -> AppResult<bool> {
        let text = match command {
            RtxVideoCommand::Install { accept_license } => return self.install_rtx_video(*accept_license),
            RtxVideoCommand::Remove if self.remove_rtx_video.execute()? => "RTX Video is removed",
            RtxVideoCommand::Remove => "RTX Video was not installed",
            RtxVideoCommand::Status if self.rtx_video.is_installed() => {
                self.rtx_video.check()?;
                "RTX Video is installed"
            }
            RtxVideoCommand::Status => "RTX Video is not installed. Run: silmaril rtx-video install",
        };
        println!("{text}");

        Ok(true)
    }

    fn install_rtx_video(&self, is_license_accepted: bool) -> AppResult<bool> {
        let agrees = |offer: &PackageOffer| {
            println!("{}", terms(offer));
            is_license_accepted || asks_to_agree()
        };
        let mut progress = Progress::default();
        let outcome = self.install_rtx_video.execute(agrees, &mut |received| progress.show(received))?;

        println!(
            "{}",
            match outcome {
                InstallOutcome::Done => "\nRTX Video is installed. Use it with: silmaril set upscaler rtx-video",
                InstallOutcome::AlreadyThere => "RTX Video is already installed",
                InstallOutcome::Declined => "Nothing was downloaded",
            }
        );
        Ok(outcome != InstallOutcome::Declined)
    }

    fn show_diagnosis(&self) -> bool {
        let checks = self.diagnose.execute();

        for check in &checks {
            let finding = match check.finding {
                Finding::Works => "ok",
                Finding::Optional => "optional",
                Finding::Blocks => "missing",
            };
            println!("{finding:<9} {:<9} {}", check.subject, check.detail);
        }

        checks.iter().all(|check| check.finding != Finding::Blocks)
    }
}

fn terms(offer: &PackageOffer) -> String {
    format!(
        "{LICENSE_NOTICE}\n\n\
         Package   nvidia-vfx {}\n\
         From      {}\n\
         Size      {} MB to download, {} MB on disk\n\
         Licence   {}\n",
        offer.version,
        offer.url,
        megabytes(offer.download_bytes),
        megabytes(offer.disk_bytes),
        offer.license_urls.join("\n          "),
    )
}

/// Anything but a plain yes is a no, an input that is closed included.
fn asks_to_agree() -> bool {
    print!("Do you agree to NVIDIA's licence? Type yes to download: ");
    let _ = io::stdout().flush();

    let mut answer = String::new();
    io::stdin().read_line(&mut answer).is_ok() && answer.trim().eq_ignore_ascii_case("yes")
}

/// One line, written again every few megabytes.
#[derive(Default)]
struct Progress {
    shown: u64,
}

impl Progress {
    fn show(&mut self, received: u64) {
        let megabytes = megabytes(received);
        if megabytes < self.shown + 5 {
            return;
        }

        self.shown = megabytes;
        print!("\rDownloaded {megabytes} MB");
        let _ = io::stdout().flush();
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
