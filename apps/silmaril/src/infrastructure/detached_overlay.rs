use std::{
    fs::{self, File},
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
};

use anyhow::Context;
use silmaril_settings::Settings;

use crate::{
    application::{
        error::{AppError, AppResult},
        ports::overlay_launcher::OverlayLauncher,
        signals::{Emit, Signal},
    },
    domain::session::WindowChoice,
};

/// Runs the overlay as `silmaril start` in a process of its own, with its own GPU device: the panel can redraw, freeze
/// or close without a hitch in the video. It reads the settings from the file.
pub struct DetachedOverlay {
    log: PathBuf,
    emit: Emit,
}

impl DetachedOverlay {
    pub fn new(log: PathBuf, emit: Emit) -> Self {
        Self { log, emit }
    }

    fn spawn(&self, window: &WindowChoice) -> anyhow::Result<()> {
        if let Some(folder) = self.log.parent() {
            fs::create_dir_all(folder)?;
        }
        let log = File::create(&self.log).with_context(|| format!("cannot write {}", self.log.display()))?;

        let mut command = Command::new(std::env::current_exe()?);
        command.arg("start").stdin(Stdio::null()).stdout(Stdio::null()).stderr(log).process_group(0);
        if let WindowChoice::Matching(text) = window {
            command.arg(format!("--window={text}"));
        }
        let child = command.spawn().context("cannot start the overlay")?;

        let (log, emit) = (self.log.clone(), self.emit.clone());
        thread::spawn(move || report_end(child, &log, &emit));

        Ok(())
    }
}

impl OverlayLauncher for DetachedOverlay {
    fn launch(&self, window: &WindowChoice, _settings: Settings) -> AppResult<()> {
        self.spawn(window).map_err(AppError::Session)
    }
}

fn report_end(mut child: Child, log: &Path, emit: &Emit) {
    let ended_well = child.wait().is_ok_and(|status| status.success());
    if ended_well {
        return emit(Signal::OverlayEnded(None));
    }

    let text = fs::read_to_string(log).unwrap_or_default();
    let reason = text.lines().rev().find_map(|line| line.strip_prefix("error: "));
    let message = reason.map_or_else(|| format!("The overlay stopped. See {}", log.display()), str::to_owned);

    emit(Signal::OverlayEnded(Some(message)));
}
