//! Silmaril: enhances the video playing in a window. This file only wires the layers together.

mod application;
mod domain;
mod infrastructure;
mod presentation;

use std::{
    any::Any,
    env,
    process::ExitCode,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use clap::Parser;
use silmaril_neural::{ImportModel, ModelFolder, ModelRepository};
use silmaril_platform::{ListWindows, SystemWindows, WindowCatalog};
use silmaril_settings::{
    ApplyPreset, DeletePreset, LiveSettings, PresetRepository, RenamePreset, SavePreset, SettingsRepository,
    ToggleCompare, TomlPresets, TomlSettings, UpdateSetting,
};

use crate::{
    application::{
        event_handlers::{reload_engines::ReloadEngines, show_settings::ShowSettings},
        ports::{overlay_launcher::OverlayLauncher, session_control::SessionControl, video_package::VideoPackage},
        services::live_session::{Command as LiveCommand, LiveSession},
        signals::Emit,
        use_cases::{
            diagnose::Diagnose, dismiss_update::DismissUpdate, install_rtx_video::InstallRtxVideo,
            look_for_update::LookForUpdate, remove_rtx_video::RemoveRtxVideo, start_session::StartSession,
            take_screenshot::TakeScreenshot, toggle_session::ToggleSession,
        },
    },
    infrastructure::{
        detached_overlay::DetachedOverlay, github_releases::GithubReleases, graphics_cards::GraphicsCards,
        guide_mark::GuideMark, overlay::InProcessOverlay, paths::Paths, picture_album::PictureAlbum,
        rtx_video_folder::RtxVideoFolder, session_watch::SessionWatch, socket_client::SocketClient,
        toml_update_record::TomlUpdateRecord,
    },
    presentation::{
        cli::{Cli, CliController},
        panel::{self, KeyBindings, PanelUseCases},
        socket::SocketServer,
    },
};

fn main() -> ExitCode {
    let cli = Cli::parse();
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();

    match run(cli) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("error: {error:#}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> anyhow::Result<bool> {
    let paths = Paths::locate()?;
    let adapters = Adapters::new(&paths);

    let Some(command) = cli.command else {
        panel::run(|emit| panel_use_cases(&adapters, &paths, emit), key_bindings())?;
        return Ok(true);
    };

    Ok(cli_controller(&adapters, &paths).run(command)?)
}

/// What both ways in share.
struct Adapters {
    settings: Arc<dyn SettingsRepository>,
    presets: Arc<dyn PresetRepository>,
    models: Arc<dyn ModelRepository>,
    model_folder: ModelFolder,
    rtx_video: RtxVideoFolder,
    session: Arc<dyn SessionControl>,
    show_settings: Arc<ShowSettings>,
    reload_engines: Arc<ReloadEngines>,
    socket: SocketClient,
    windows: Arc<dyn WindowCatalog>,
    graphics_cards: Arc<GraphicsCards>,
    album: Arc<PictureAlbum>,
}

impl Adapters {
    fn new(paths: &Paths) -> Self {
        let model_folder = ModelFolder::new(paths.models.clone());
        let socket = SocketClient::new(paths.socket());
        let session: Arc<dyn SessionControl> = Arc::new(socket.clone());

        Self {
            settings: Arc::new(TomlSettings::new(paths.settings.clone())),
            presets: Arc::new(TomlPresets::new(paths.presets.clone())),
            models: Arc::new(model_folder.clone()),
            model_folder,
            rtx_video: RtxVideoFolder::new(paths.rtx_video.clone()),
            show_settings: Arc::new(ShowSettings::new(session.clone())),
            reload_engines: Arc::new(ReloadEngines::new(session.clone())),
            session,
            socket,
            windows: Arc::new(SystemWindows),
            graphics_cards: Arc::new(GraphicsCards),
            album: Arc::new(PictureAlbum::new(paths.pictures.clone())),
        }
    }

    fn live_settings(&self) -> LiveSettings {
        LiveSettings::new(self.settings.clone(), self.show_settings.clone(), self.show_settings.clone())
    }

    fn start(&self, launcher: Arc<dyn OverlayLauncher>) -> StartSession {
        StartSession::new(self.session.clone(), self.settings.clone(), self.windows.clone(), launcher)
    }

    fn take_screenshot(&self) -> TakeScreenshot {
        TakeScreenshot::new(self.session.clone(), self.album.clone())
    }

    fn list_windows(&self) -> ListWindows {
        ListWindows::new(self.windows.clone(), panel::APP_ID)
    }

    fn import_model(&self) -> ImportModel {
        ImportModel::new(self.models.clone(), self.reload_engines.clone())
    }

    fn rtx_video(&self) -> Arc<dyn VideoPackage> {
        Arc::new(self.rtx_video.clone())
    }

    fn install_rtx_video(&self) -> InstallRtxVideo {
        InstallRtxVideo::new(self.rtx_video(), self.session.clone())
    }

    fn apply_preset(&self) -> ApplyPreset {
        ApplyPreset::new(self.presets.clone(), self.live_settings())
    }

    fn diagnose(&self) -> Diagnose {
        Diagnose {
            windows: self.windows.clone(),
            gpu: self.graphics_cards.clone(),
            models: self.models.clone(),
            rtx_video: self.rtx_video(),
            settings: self.settings.clone(),
            presets: self.presets.clone(),
            session: self.session.clone(),
        }
    }
}

/// From the command line, the overlay runs in this process.
fn cli_controller(adapters: &Adapters, paths: &Paths) -> CliController {
    let socket = paths.socket();
    let serve = move |live: Arc<LiveSession>| {
        stop_on_signal(live.clone())?;
        Ok(Box::new(SocketServer::open(&socket, live)?) as Box<dyn Any>)
    };
    let overlay = InProcessOverlay::new(adapters.model_folder.clone(), adapters.rtx_video.clone(), Box::new(serve));
    let start = adapters.start(Arc::new(overlay));

    CliController {
        toggle: ToggleSession::new(start.clone(), adapters.session.clone()),
        start,
        session: adapters.session.clone(),
        compare: ToggleCompare::new(adapters.live_settings()),
        update: UpdateSetting::new(adapters.live_settings()),
        apply_preset: adapters.apply_preset(),
        take_screenshot: adapters.take_screenshot(),
        list_windows: adapters.list_windows(),
        import_model: adapters.import_model(),
        models: adapters.models.clone(),
        install_rtx_video: adapters.install_rtx_video(),
        remove_rtx_video: RemoveRtxVideo::new(adapters.rtx_video(), adapters.session.clone()),
        rtx_video: adapters.rtx_video(),
        diagnose: adapters.diagnose(),
    }
}

/// From the panel, the overlay gets a process of its own.
fn panel_use_cases(adapters: &Adapters, paths: &Paths, emit: Emit) -> anyhow::Result<PanelUseCases> {
    let launcher = DetachedOverlay::new(paths.log.clone(), emit.clone());
    let guide = Arc::new(GuideMark::new(paths.guide.clone()));
    let updates = Arc::new(TomlUpdateRecord::new(paths.update.clone()));
    let running = env!("CARGO_PKG_VERSION").parse()?;
    let releases = Arc::new(GithubReleases);
    let watch = SessionWatch::start(paths, adapters.socket.clone(), emit)?;

    Ok(PanelUseCases {
        start: adapters.start(Arc::new(launcher)),
        session: adapters.session.clone(),
        take_screenshot: adapters.take_screenshot(),
        list_windows: adapters.list_windows(),
        windows: adapters.windows.clone(),
        live_settings: adapters.live_settings(),
        apply_preset: adapters.apply_preset(),
        save_preset: SavePreset::new(adapters.presets.clone()),
        rename_preset: RenamePreset::new(adapters.presets.clone()),
        delete_preset: DeletePreset::new(adapters.presets.clone()),
        import_model: adapters.import_model(),
        presets: adapters.presets.clone(),
        models: adapters.models.clone(),
        rtx_video: adapters.rtx_video(),
        install_rtx_video: adapters.install_rtx_video(),
        guide,
        look_for_update: LookForUpdate::new(adapters.settings.clone(), releases, updates.clone(), running),
        dismiss_update: DismissUpdate::new(updates),
        gpu: adapters.graphics_cards.clone(),
        _keep_alive: Box::new(watch),
    })
}

/// Ctrl-C and a request to end leave in order. A second one leaves at once.
fn stop_on_signal(live: Arc<LiveSession>) -> anyhow::Result<()> {
    let is_leaving = AtomicBool::new(false);

    ctrlc::set_handler(move || {
        if is_leaving.swap(true, Ordering::Relaxed) {
            std::process::exit(130);
        }
        live.send(LiveCommand::Stop);
    })?;

    Ok(())
}

fn key_bindings() -> KeyBindings {
    if env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_none() {
        return KeyBindings::Commands;
    }

    let has_lua = env::home_dir().is_some_and(|home| home.join(".config/hypr/hyprland.lua").exists());
    if has_lua { KeyBindings::HyprlandLua } else { KeyBindings::HyprlandConf }
}
