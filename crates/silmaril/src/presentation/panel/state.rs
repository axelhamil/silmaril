use silmaril_settings::{Network, Settings};

use crate::{
    application::{ports::Window, signals::Signal},
    domain::{preset_book::PresetBook, session::SessionStatus},
};

/// Everything the panel shows.
#[derive(Default)]
pub struct PanelState {
    pub settings: Settings,
    pub presets: PresetBook,
    pub session: Option<SessionStatus>,
    /// Between the click on start and the first news of the overlay.
    pub is_launching: bool,
    pub windows: Vec<Window>,
    pub window: Option<Window>,
    pub imported: Vec<Network>,
    pub is_neural_supported: bool,
    pub is_importing: bool,
    pub notice: Option<Notice>,
    pub preset_draft: String,
    pub preset_edit: Option<PresetEdit>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    Info(String),
    Problem(String),
}

/// The user preset being changed, if any.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PresetEdit {
    Renaming { name: String, draft: String },
    Deleting { name: String },
}

/// What the user asked for, apart from the settings, which change in place.
#[derive(Debug, Clone, PartialEq)]
pub enum Intent {
    Start,
    Stop,
    RefreshWindows,
    ApplyPreset(String),
    SavePreset(String),
    RenamePreset { from: String, to: String },
    DeletePreset(String),
    ImportModel,
}

impl PanelState {
    pub fn is_active(&self) -> bool {
        self.session.is_some() || self.is_launching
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
                self.imported = networks;
                self.notice = Some(Notice::Info("The model is imported.".to_owned()));
            }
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
