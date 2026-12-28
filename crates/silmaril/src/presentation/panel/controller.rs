use std::{
    any::Any,
    path::Path,
    sync::{
        Arc,
        mpsc::{Receiver, channel},
    },
    thread,
    time::{Duration, Instant},
};

use super::{
    shortcuts_view::KeyBindings,
    state::{Intent, Notice, PanelState, window_text},
    view,
};
use crate::{
    application::{
        error::AppResult,
        ports::{ModelRepository, PresetRepository, SettingsRepository},
        signals::{Emit, Signal},
        use_cases::{
            apply_preset::ApplyPreset, delete_preset::DeletePreset, import_model::ImportModel,
            list_windows::ListWindows, preview_settings::PreviewSettings, rename_preset::RenamePreset,
            save_preset::SavePreset, save_settings::SaveSettings, start_session::StartSession,
            stop_session::StopSession,
        },
    },
    domain::preset_book::PresetBook,
};

/// Time without a change before the settings are written: a slider moves 60 times a second.
const SAVE_DELAY: Duration = Duration::from_millis(300);

pub struct PanelUseCases {
    pub start: StartSession,
    pub stop: StopSession,
    pub windows: ListWindows,
    pub preview: PreviewSettings,
    pub save: SaveSettings,
    pub apply_preset: ApplyPreset,
    pub save_preset: SavePreset,
    pub rename_preset: RenamePreset,
    pub delete_preset: DeletePreset,
    pub import_model: ImportModel,

    pub settings: Arc<dyn SettingsRepository>,
    pub presets: Arc<dyn PresetRepository>,
    pub models: Arc<dyn ModelRepository>,
    pub is_neural_supported: bool,
    /// Whatever must live as long as the panel.
    pub _keep_alive: Box<dyn Any>,
}

pub struct PanelController {
    use_cases: PanelUseCases,
    state: PanelState,
    signals: Receiver<Signal>,
    emit: Emit,
    keys: KeyBindings,
    unsaved_since: Option<Instant>,
}

impl PanelController {
    pub fn new(
        context: &egui::Context,
        connect: impl FnOnce(Emit) -> anyhow::Result<PanelUseCases>,
        keys: KeyBindings,
    ) -> anyhow::Result<Self> {
        let (sender, signals) = channel();
        let context = context.clone();
        let emit: Emit = Arc::new(move |signal| {
            let _ = sender.send(signal);
            context.request_repaint();
        });
        let use_cases = connect(emit.clone())?;

        let state = PanelState {
            imported: use_cases.models.imported(),
            is_neural_supported: use_cases.is_neural_supported,
            ..PanelState::default()
        };
        let mut controller = Self { use_cases, state, signals, emit, keys, unsaved_since: None };
        controller.refresh_windows();
        controller.read_presets();
        controller.read_settings();

        Ok(controller)
    }

    fn receive_signals(&mut self) {
        while let Ok(signal) = self.signals.try_recv() {
            match signal {
                Signal::SettingsChanged if self.unsaved_since.is_none() => self.read_settings(),
                Signal::PresetsChanged => self.read_presets(),
                signal => self.state.receive(signal),
            }
        }
    }

    fn read_settings(&mut self) {
        if let Some(settings) = self.attempt(|use_cases| use_cases.settings.load()) {
            self.state.settings = settings;
        }
    }

    fn read_presets(&mut self) {
        if let Some(presets) = self.attempt(|use_cases| use_cases.presets.load()) {
            self.state.presets = presets;
        }
    }

    fn refresh_windows(&mut self) {
        if let Some(windows) = self.attempt(|use_cases| use_cases.windows.execute()) {
            self.state.show_windows(windows);
        }
    }

    fn on_settings_changed(&mut self) {
        self.unsaved_since = Some(Instant::now());

        if self.state.session.is_some() {
            let settings = self.state.settings.clone();
            self.attempt(|use_cases| use_cases.preview.execute(settings));
        }
    }

    fn save_when_quiet(&mut self, ui: &egui::Ui) {
        let Some(since) = self.unsaved_since else {
            return;
        };
        let is_held = ui.input(|input| input.pointer.any_down());

        if is_held || since.elapsed() < SAVE_DELAY {
            ui.ctx().request_repaint_after(SAVE_DELAY);
            return;
        }
        self.save_now();
    }

    fn save_now(&mut self) {
        if self.unsaved_since.take().is_none() {
            return;
        }

        let settings = self.state.settings.clone();
        self.attempt(|use_cases| use_cases.save.execute(settings));
    }

    fn carry_out(&mut self, intent: Intent) {
        match intent {
            Intent::Start => self.start(),
            Intent::Stop => self.stop(),
            Intent::RefreshWindows => self.refresh_windows(),
            Intent::ApplyPreset(name) => self.apply_preset(&name),
            Intent::SavePreset(name) => self.save_preset(&name),
            Intent::RenamePreset { from, to } => {
                self.change_presets(|use_cases| use_cases.rename_preset.execute(&from, &to));
            }
            Intent::DeletePreset(name) => {
                self.change_presets(|use_cases| use_cases.delete_preset.execute(&name));
            }
            Intent::ImportModel => self.import_model(),
        }
    }

    fn start(&mut self) {
        self.save_now();
        let Some(window) = self.state.window.as_ref().map(|window| window_text(window).to_owned()) else {
            return;
        };

        self.state.is_launching = true;
        self.state.notice = None;
        let start = self.use_cases.start.clone();
        self.in_background(move || start.execute(Some(&window)));
    }

    fn stop(&mut self) {
        let stop = self.use_cases.stop.clone();
        self.in_background(move || stop.execute().map(|_| ()));
    }

    /// Waiting for an overlay to leave can take seconds: not on the thread that draws.
    fn in_background(&self, work: impl FnOnce() -> AppResult<()> + Send + 'static) {
        let emit = self.emit.clone();

        thread::spawn(move || {
            if let Err(error) = work() {
                emit(Signal::Failed(error.to_string()));
            }
        });
    }

    fn apply_preset(&mut self, name: &str) {
        self.save_now();

        if let Some(settings) = self.attempt(|use_cases| use_cases.apply_preset.execute(name)) {
            self.state.settings = settings;
        }
    }

    fn save_preset(&mut self, name: &str) {
        let settings = self.state.settings.clone();
        let is_saved = self.change_presets(|use_cases| use_cases.save_preset.execute(name, settings));

        if is_saved {
            self.state.preset_draft.clear();
        }
    }

    fn change_presets(&mut self, change: impl FnOnce(&PanelUseCases) -> AppResult<PresetBook>) -> bool {
        let Some(presets) = self.attempt(change) else {
            return false;
        };
        self.state.presets = presets;
        self.state.preset_edit = None;

        true
    }

    fn import_model(&mut self) {
        self.state.is_importing = true;
        let choice = rfd::AsyncFileDialog::new()
            .set_title("Choose nvngx_dlssnr.dll")
            .add_filter("NVIDIA DLL", &["dll"])
            .pick_file();
        let import = self.use_cases.import_model.clone();
        let emit = self.emit.clone();

        thread::spawn(move || {
            let signal = match pollster::block_on(choice) {
                Some(file) => imported(&import, file.path()),
                None => Signal::ImportCancelled,
            };
            emit(signal);
        });
    }

    /// Shows what went wrong, if something did.
    fn attempt<T>(&mut self, work: impl FnOnce(&PanelUseCases) -> AppResult<T>) -> Option<T> {
        match work(&self.use_cases) {
            Ok(value) => Some(value),
            Err(error) => {
                self.state.notice = Some(Notice::Problem(error.to_string()));
                None
            }
        }
    }
}

fn imported(import: &ImportModel, dll: &Path) -> Signal {
    match import.execute(dll) {
        Ok(networks) => Signal::Imported(networks),
        Err(error) => Signal::Failed(error.to_string()),
    }
}

impl eframe::App for PanelController {
    fn logic(&mut self, _context: &egui::Context, _frame: &mut eframe::Frame) {
        self.receive_signals();
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let has_come_back =
            ui.input(|input| input.events.iter().any(|event| matches!(event, egui::Event::WindowFocused(true))));
        if has_come_back {
            self.refresh_windows();
        }

        let before = self.state.settings.clone();
        let intents = view::show(ui, &mut self.state, self.keys);
        if self.state.settings != before {
            self.on_settings_changed();
        }

        intents.into_iter().for_each(|intent| self.carry_out(intent));
        self.save_when_quiet(ui);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save_now();
    }
}
