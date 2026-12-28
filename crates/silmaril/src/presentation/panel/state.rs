use std::collections::HashSet;

use silmaril_settings::Settings;

use crate::{
    application::{package_offer::PackageOffer, signals::Signal},
    domain::{
        history::History,
        machine::{Machine, NeuralStanding, RtxVideoPackage},
        preset_book::PresetBook,
        session::SessionStatus,
        setting_catalog::SettingKey,
        step::Step,
        update::Version,
        window::Window,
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
    /// What the user must know before starting on this desktop.
    pub desktop_limit: Option<String>,
    pub window: Option<Window>,
    pub machine: Machine,
    pub is_importing: bool,
    /// What NVIDIA offers, on a system where RTX Video can run.
    pub rtx_video_offer: Option<PackageOffer>,
    pub rtx_video_install: Installation,
    /// The first steps are shown until the first video is enhanced.
    pub is_guided: bool,
    pub notice: Option<Notice>,
    /// A newer release, until it is dismissed.
    pub update: Option<Version>,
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
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Installation {
    #[default]
    Idle,
    /// The licence is shown, for the user to agree or not.
    Asking,
    /// Holds the bytes received.
    Downloading(u64),
    /// Holds the reason.
    Failed(String),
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
    /// Opens the window that chooses a look.
    ChooseLook,
    /// The user agreed to the licence of NVIDIA.
    InstallRtxVideo,
    FinishGuide,
    /// Saves what is seen into a file.
    TakeScreenshot,
    /// This release is not announced again.
    DismissUpdate(Version),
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
        self.session.as_ref()?.upscaler_problem(self.settings.upscaler)
    }

    /// Why the chosen look is not applied, when it is not.
    pub fn look_problem(&self) -> Option<&str> {
        self.session.as_ref()?.look_off.as_deref()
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
        self.preset = self.presets.recognize(&self.settings, self.preset.as_deref());
    }

    /// The settings of the picture that are no longer those of the preset.
    pub fn changes_to_preset(&self) -> Vec<SettingKey> {
        let preset = self.preset.as_deref();

        preset.map(|name| self.presets.changes_to(name, &self.settings)).unwrap_or_default()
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
            Signal::Windows(windows) => self.show_windows(windows),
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
            Signal::RtxVideoFailed(problem) => self.rtx_video_install = Installation::Failed(problem),
            Signal::PictureSaved(path) => self.notice = Some(Notice::Info(format!("Saved as {path}"))),
            Signal::GraphicsCards(cards) => self.machine.graphics_cards = cards,
            Signal::UpdateFound(version) => self.update = Some(version),
            Signal::NeuralUnsupported(reason) => self.machine.neural_obstacle = Some(reason),
            Signal::NoOpticalFlow => self.machine.lacks_optical_flow = true,
            Signal::SettingsChanged | Signal::PresetsChanged | Signal::LookChosen(_) => {}
        }
    }

    /// Keeps the chosen window while it is open. Otherwise takes the first of the list.
    pub fn show_windows(&mut self, windows: Vec<Window>) {
        let still_open = self.window.as_ref().and_then(|chosen| windows.iter().find(|window| window.is_same(chosen)));

        self.window = still_open.or(windows.first()).cloned();
        self.windows = windows;
    }
}
