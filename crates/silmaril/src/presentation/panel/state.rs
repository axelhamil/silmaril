use std::collections::HashSet;

use silmaril_settings::{Settings, Upscaler};

use crate::{
    application::{package_offer::PackageOffer, ports::Window, signals::Signal},
    domain::{
        history::{History, picture_changes},
        machine::{Machine, NeuralStanding, RtxVideoPackage},
        preset::PresetName,
        preset_book::PresetBook,
        session::SessionStatus,
        setting_catalog::SettingKey,
        step::Step,
    },
};

/// Everything the panel shows.
#[derive(Default)]
pub struct PanelState {
    pub settings: Settings,
    pub history: History,
    pub presets: PresetBook,
    /// The last preset the settings matched. They may have changed since.
    pub preset: Option<String>,
    pub session: Option<SessionStatus>,
    /// Between the click on start and the first news of the overlay.
    pub is_launching: bool,
    pub windows: Vec<Window>,
    pub window: Option<Window>,
    pub machine: Machine,
    pub is_importing: bool,
    /// What NVIDIA offers, on a system where RTX Video can run.
    pub rtx_video_offer: Option<PackageOffer>,
    pub rtx_video_install: Installation,
    /// The first steps are shown until the first video is enhanced.
    pub is_guided: bool,
    pub notice: Option<Notice>,
    pub search: String,
    pub open_steps: HashSet<Step>,
    pub preset_draft: String,
    pub preset_edit: Option<PresetEdit>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    Info(String),
    Problem(String),
}

/// Where the installation of RTX Video stands.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Installation {
    #[default]
    Idle,
    /// The licence is shown, for the user to agree or not.
    Asking,
    /// Holds the bytes received.
    Downloading(u64),
}

/// What needs an answer before a user preset changes, if anything.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PresetEdit {
    Renaming { name: String, draft: String },
    Deleting { name: String },
    Replacing { name: String },
}

/// What the user asked for, apart from the settings, which change in place.
#[derive(Debug, Clone, PartialEq)]
pub enum Intent {
    Start,
    Stop,
    RefreshWindows,
    ApplyPreset(String),
    SavePreset(String),
    RenamePreset {
        from: String,
        to: String,
    },
    DeletePreset(String),
    ImportModel,
    /// The user agreed to the licence of NVIDIA.
    InstallRtxVideo,
    FinishGuide,
}

impl PanelState {
    pub fn is_active(&self) -> bool {
        self.session.is_some() || self.is_launching
    }

    /// Height the overlay found for the video, when the settings let it.
    pub fn found_height(&self) -> Option<u32> {
        self.session.as_ref()?.video_height
    }

    pub fn standing(&self) -> NeuralStanding {
        self.machine.standing(&self.settings, self.session.as_ref())
    }

    /// Why FSR 1 stands in for the chosen upscaler, when it does.
    pub fn upscaler_problem(&self) -> Option<&str> {
        let can_be_replaced = matches!(self.settings.upscaler, Upscaler::RtxVideo | Upscaler::Anime4k);
        let session = self.session.as_ref().filter(|_| can_be_replaced)?;
        session.upscaler_off.as_deref()
    }

    /// Takes settings that come from elsewhere, as a change of its own.
    pub fn replace_settings(&mut self, settings: Settings) {
        self.history.settle(&self.settings);
        self.settings = settings;
        self.history.settle(&self.settings);
    }

    pub fn undo(&mut self) {
        self.history.undo(&mut self.settings);
    }

    /// Remembers which preset the settings are, so that a later change can be told from it.
    pub fn recognize_preset(&mut self) {
        let matching = self.presets.matching(&self.settings, self.preset.as_deref());
        let is_known =
            |name: &String| PresetName::parse(name).is_ok_and(|name| self.presets.apply(&name, &self.settings).is_ok());

        self.preset = matching.or_else(|| self.preset.take().filter(is_known));
    }

    /// The settings of the picture that are no longer those of the preset.
    pub fn changes_to_preset(&self) -> Vec<SettingKey> {
        let original = self
            .preset
            .as_deref()
            .and_then(|name| PresetName::parse(name).ok())
            .and_then(|name| self.presets.apply(&name, &self.settings).ok());

        original.map(|original| picture_changes(&original, &self.settings)).unwrap_or_default()
    }

    /// Takes in what concerns the state alone.
    pub fn receive(&mut self, signal: Signal) {
        match signal {
            Signal::Session(session) => {
                self.is_launching &= session.is_none();
                self.session = session;
            }
            Signal::OverlayEnded(problem) => {
                self.is_launching = false;
                if let Some(problem) = problem {
                    self.notice = Some(Notice::Problem(problem));
                }
            }
            Signal::Failed(problem) => {
                self.is_launching = false;
                self.is_importing = false;
                self.notice = Some(Notice::Problem(problem));
            }
            Signal::ImportCancelled => self.is_importing = false,
            Signal::Imported(networks) => {
                self.is_importing = false;
                self.machine.imported = networks;
                self.notice = Some(Notice::Info("The model is imported. DLSS 5 is ready.".to_owned()));
            }
            Signal::RtxVideoProgress(received) => self.rtx_video_install = Installation::Downloading(received),
            Signal::RtxVideoInstalled => {
                self.rtx_video_install = Installation::Idle;
                self.machine.rtx_video = RtxVideoPackage::Installed;
                self.notice = Some(Notice::Info(
                    "RTX Video is installed. Choose it as the method of the Upscale step.".to_owned(),
                ));
            }
            Signal::RtxVideoFailed(problem) => {
                self.rtx_video_install = Installation::Idle;
                self.notice = Some(Notice::Problem(problem));
            }
            Signal::NeuralUnsupported(reason) => self.machine.neural_obstacle = Some(reason),
            Signal::SettingsChanged | Signal::PresetsChanged => {}
        }
    }

    /// Keeps the chosen window while it is open. Otherwise takes the first of the list.
    pub fn show_windows(&mut self, windows: Vec<Window>) {
        let is_open = |chosen: &Window| windows.iter().any(|window| is_same(window, chosen));

        if !self.window.as_ref().is_some_and(is_open) {
            self.window = windows.first().cloned();
        }
        self.windows = windows;
    }
}

pub fn is_same(one: &Window, other: &Window) -> bool {
    one.app == other.app && one.title == other.title
}

/// The text that finds this window again.
pub fn window_text(window: &Window) -> &str {
    if window.title.trim().is_empty() { &window.app } else { &window.title }
}
