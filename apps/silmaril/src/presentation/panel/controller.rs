use std::{
    any::Any,
    fmt::Display,
    path::Path,
    sync::{
        Arc,
        mpsc::{Receiver, channel},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant, SystemTime},
};

use super::{
    shortcuts_view::KeyBindings,
    state::{Installation, Intent, Notice, PanelState},
    view,
};
use crate::{
    application::{
        error::AppResult,
        ports::{
            gpu_probe::GpuProbe, guide_repository::GuideRepository, model_repository::ModelRepository,
            preset_repository::PresetRepository, session_control::SessionControl, video_package::VideoPackage,
        },
        services::live_settings::LiveSettings,
        settings_error::SettingsResult,
        signals::{Emit, Signal},
        use_cases::{
            apply_preset::{ApplyPreset, PresetPick},
            delete_preset::DeletePreset,
            dismiss_update::DismissUpdate,
            import_model::ImportModel,
            install_rtx_video::InstallRtxVideo,
            list_windows::ListWindows,
            look_for_update::LookForUpdate,
            rename_preset::RenamePreset,
            save_preset::SavePreset,
            start_session::StartSession,
            take_screenshot::TakeScreenshot,
        },
    },
    domain::{
        history::History,
        machine::{Machine, RtxVideoPackage},
        preset::BuiltIn,
        preset_book::PresetBook,
        session::Phase,
        update::Version,
    },
};

/// Time without a change before the settings are written: a slider moves 60 times a second.
const SAVE_DELAY: Duration = Duration::from_millis(300);
/// How often the list of windows is read again while the panel is used.
const WINDOWS_PERIOD: Duration = Duration::from_secs(2);

pub struct PanelUseCases {
    pub start: StartSession,
    pub session: Arc<dyn SessionControl>,
    pub take_screenshot: TakeScreenshot,
    pub windows: ListWindows,
    pub live_settings: LiveSettings,
    pub apply_preset: ApplyPreset,
    pub save_preset: SavePreset,
    pub rename_preset: RenamePreset,
    pub delete_preset: DeletePreset,
    pub import_model: ImportModel,

    pub presets: Arc<dyn PresetRepository>,
    pub models: Arc<dyn ModelRepository>,
    pub rtx_video: Arc<dyn VideoPackage>,
    pub install_rtx_video: InstallRtxVideo,
    pub guide: Arc<dyn GuideRepository>,
    pub look_for_update: LookForUpdate,
    pub dismiss_update: DismissUpdate,
    pub gpu: Arc<dyn GpuProbe>,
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
    windows_read: WindowsRead,
}

/// The list of the windows, read again on its own.
struct WindowsRead {
    at: Instant,
    reader: Option<JoinHandle<()>>,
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
            machine: Machine { imported: use_cases.models.imported(), ..Machine::default() },
            rtx_video_offer: use_cases.rtx_video.offer().ok(),
            desktop_limit: use_cases.windows.limit(),
            is_guided: !use_cases.guide.is_done(),
            ..PanelState::default()
        };
        let windows_read = WindowsRead { at: Instant::now(), reader: None };
        let mut controller = Self { use_cases, state, signals, emit, keys, unsaved_since: None, windows_read };
        controller.refresh_windows();
        controller.look_for_rtx_video();
        controller.read_presets();
        controller.read_settings();
        controller.state.history = History::starting_at(&controller.state.settings);
        controller.probe_gpu();
        controller.look_for_update();

        Ok(controller)
    }

    fn receive_signals(&mut self) {
        while let Ok(signal) = self.signals.try_recv() {
            match signal {
                Signal::SettingsChanged if self.unsaved_since.is_none() => self.read_settings(),
                Signal::PresetsChanged => self.read_presets(),
                Signal::LookChosen(path) => {
                    self.state.settings.lut.file = path;
                    self.on_settings_changed();
                }
                signal => self.state.receive(signal),
            }
        }

        let is_running = self.state.session.as_ref().is_some_and(|session| session.phase == Phase::Running);
        if is_running && self.state.is_guided {
            self.finish_guide();
        }
    }

    fn read_settings(&mut self) {
        if let Some(settings) = self.attempt(|use_cases| use_cases.live_settings.current()) {
            self.state.replace_settings(settings);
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

    /// No desktop announces to the panel that a window opened or closed. Asking takes a while on some of them: not on
    /// the thread that draws.
    fn follow_windows(&mut self, ui: &egui::Ui) {
        let is_used = ui.input(|input| input.focused);
        if !is_used {
            return;
        }

        ui.ctx().request_repaint_after(WINDOWS_PERIOD);
        let is_reading = self.windows_read.reader.as_ref().is_some_and(|reader| !reader.is_finished());
        if is_reading || self.windows_read.at.elapsed() < WINDOWS_PERIOD {
            return;
        }

        let (windows, emit) = (self.use_cases.windows.clone(), self.emit.clone());
        let reader = thread::spawn(move || match windows.execute() {
            Ok(windows) => emit(Signal::Windows(windows)),
            // Told when the user asks for the list.
            Err(error) => log::debug!("{error}"),
        });
        self.windows_read = WindowsRead { at: Instant::now(), reader: Some(reader) };
    }

    fn look_for_rtx_video(&mut self) {
        self.state.machine.rtx_video = match &self.state.rtx_video_offer {
            None => RtxVideoPackage::Unsupported,
            Some(_) if self.use_cases.rtx_video.is_installed() => RtxVideoPackage::Installed,
            Some(_) => RtxVideoPackage::Missing,
        };
    }

    fn on_settings_changed(&mut self) {
        self.unsaved_since = Some(Instant::now());

        if self.state.session.is_some() {
            let settings = self.state.settings.clone();
            self.attempt(|use_cases| use_cases.live_settings.preview(settings));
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
        self.state.history.settle(&settings);
        self.attempt(|use_cases| use_cases.live_settings.replace(settings));
    }

    fn finish_guide(&mut self) {
        self.state.is_guided = false;
        self.attempt(|use_cases| use_cases.guide.finish());
    }

    /// GitHub may be slow or out of reach: not on the thread that draws, and never a message about it.
    fn look_for_update(&self) {
        let (look, emit) = (self.use_cases.look_for_update.clone(), self.emit.clone());

        thread::spawn(move || match look.execute(SystemTime::now()) {
            Ok(Some(version)) => emit(Signal::UpdateFound(version)),
            Ok(None) => {}
            Err(error) => log::debug!("{error}"),
        });
    }

    fn dismiss_update(&mut self, version: Version) {
        self.state.update = None;
        self.attempt(|use_cases| use_cases.dismiss_update.execute(version));
    }

    /// Opening the GPU takes a while: not on the thread that draws.
    fn probe_gpu(&self) {
        let (gpu, emit) = (self.use_cases.gpu.clone(), self.emit.clone());
        let card = self.state.settings.graphics_card.clone();

        thread::spawn(move || {
            emit(Signal::GraphicsCards(gpu.cards()));
            let Ok(report) = gpu.probe(&card) else { return };
            match report.neural_unavailable {
                Some(reason) => emit(Signal::NeuralUnsupported(reason)),
                None if !report.has_optical_flow => emit(Signal::NoOpticalFlow),
                None => {}
            }
        });
    }

    /// The overlay opens its graphics card when it starts, and another one may not run DLSS 5.
    fn change_graphics_card(&mut self) {
        self.state.machine.neural_obstacle = None;
        self.probe_gpu();
        if self.state.session.is_some() {
            self.start();
        }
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
            Intent::ChooseLook => self.choose_look(),
            Intent::InstallRtxVideo => self.install_rtx_video(),
            Intent::FinishGuide => self.finish_guide(),
            Intent::TakeScreenshot => self.take_screenshot(),
            Intent::DismissUpdate(version) => self.dismiss_update(version),
        }
    }

    fn start(&mut self) {
        self.save_now();
        let Some(window) = self.state.window.as_ref().map(|window| window.text().to_owned()) else {
            return;
        };

        self.state.is_launching = true;
        self.state.notice = None;
        let start = self.use_cases.start.clone();
        self.in_background(move || start.execute(Some(&window)));
    }

    fn take_screenshot(&mut self) {
        let take = self.use_cases.take_screenshot.clone();
        let emit = self.emit.clone();
        self.in_background(move || {
            let path = take.execute(None)?;
            emit(Signal::PictureSaved(path.display().to_string()));
            Ok(())
        });
    }

    fn stop(&mut self) {
        let session = self.use_cases.session.clone();
        self.in_background(move || session.stop().map(|_| ()));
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

        if let Some((_, settings)) = self.attempt(|use_cases| use_cases.apply_preset.execute(PresetPick::Named(name))) {
            self.state.preset = BuiltIn::named(name)
                .map_or_else(|| Some(name.to_owned()), |preset| Some(preset.words().label.to_owned()));
            self.state.replace_settings(settings);
        }
    }

    fn save_preset(&mut self, name: &str) {
        let settings = self.state.settings.clone();
        let is_saved = self.change_presets(|use_cases| use_cases.save_preset.execute(name, settings));

        if is_saved {
            self.state.preset_draft.clear();
            self.state.preset = Some(name.trim().to_owned());
        }
    }

    fn change_presets(&mut self, change: impl FnOnce(&PanelUseCases) -> SettingsResult<PresetBook>) -> bool {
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

    fn choose_look(&self) {
        let choice =
            rfd::AsyncFileDialog::new().set_title("Choose a look").add_filter("Look", &["cube", "CUBE"]).pick_file();
        let emit = self.emit.clone();

        thread::spawn(move || {
            let Some(file) = pollster::block_on(choice) else { return };
            emit(match file.path().to_str() {
                Some(path) => Signal::LookChosen(path.to_owned()),
                None => Signal::Failed("the name of this file cannot be written in the settings".to_owned()),
            });
        });
    }

    /// The view only asks for it once the user has agreed to the licence.
    fn install_rtx_video(&mut self) {
        self.state.rtx_video_install = Installation::Downloading(0);
        let install = self.use_cases.install_rtx_video.clone();
        let emit = self.emit.clone();

        thread::spawn(move || {
            let outcome = install.execute(|_| true, &mut |received| emit(Signal::RtxVideoProgress(received)));
            emit(match outcome {
                Ok(_) => Signal::RtxVideoInstalled,
                Err(error) => Signal::RtxVideoFailed(error.to_string()),
            });
        });
    }

    /// Shows what went wrong, if something did.
    fn attempt<T, E: Display>(&mut self, work: impl FnOnce(&PanelUseCases) -> Result<T, E>) -> Option<T> {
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
            self.look_for_rtx_video();
        }
        self.follow_windows(ui);

        let before = self.state.settings.clone();
        let intents = view::show(ui, &mut self.state, self.keys);
        if self.state.settings != before {
            self.on_settings_changed();
        }
        if self.state.settings.graphics_card != before.graphics_card {
            self.change_graphics_card();
        }

        intents.into_iter().for_each(|intent| self.carry_out(intent));
        self.save_when_quiet(ui);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save_now();
    }
}
