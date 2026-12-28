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

use crate::{
    application::{
        live_session::{Command as LiveCommand, LiveSession},
        ports::{
            model_repository::ModelRepository, overlay_launcher::OverlayLauncher, preset_repository::PresetRepository,
            session_control::SessionControl, settings_repository::SettingsRepository, video_package::VideoPackage,
        },
        services::live_settings::LiveSettings,
        signals::Emit,
        use_cases::{
            apply_preset::ApplyPreset, delete_preset::DeletePreset, diagnose::Diagnose, dismiss_update::DismissUpdate,
            finish_guide::FinishGuide, import_model::ImportModel, install_rtx_video::InstallRtxVideo,
            list_windows::ListWindows, look_for_update::LookForUpdate, preview_settings::PreviewSettings,
            remove_rtx_video::RemoveRtxVideo, rename_preset::RenamePreset, save_preset::SavePreset,
            save_settings::SaveSettings, start_session::StartSession, stop_session::StopSession,
            take_screenshot::TakeScreenshot, toggle_compare::ToggleCompare, toggle_session::ToggleSession,
            update_setting::UpdateSetting,
        },
    },
    infrastructure::{
        desktop::Desktop, detached_overlay::DetachedOverlay, github_releases::GithubReleases, guide_mark::GuideMark,
        model_folder::ModelFolder, overlay::InProcessOverlay, paths::Paths, picture_album::PictureAlbum,
        rtx_video_folder::RtxVideoFolder, session_watch::SessionWatch, socket_client::SocketClient,
        toml_presets::TomlPresets, toml_settings::TomlSettings, toml_update_record::TomlUpdateRecord,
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
    socket: SocketClient,
    desktop: Arc<Desktop>,
    album: Arc<PictureAlbum>,
}

impl Adapters {
    fn new(paths: &Paths) -> Self {
        let model_folder = ModelFolder::new(paths.models.clone());
        let socket = SocketClient::new(paths.socket());

        Self {
            settings: Arc::new(TomlSettings::new(paths.settings.clone())),
            presets: Arc::new(TomlPresets::new(paths.presets.clone())),
            models: Arc::new(model_folder.clone()),
            model_folder,
            rtx_video: RtxVideoFolder::new(paths.rtx_video.clone()),
            session: Arc::new(socket.clone()),
            socket,
            desktop: Arc::new(Desktop),
            album: Arc::new(PictureAlbum::new(paths.pictures.clone())),
        }
    }

    fn live_settings(&self) -> LiveSettings {
        LiveSettings::new(self.settings.clone(), self.session.clone())
    }

    fn start(&self, launcher: Arc<dyn OverlayLauncher>) -> StartSession {
        StartSession::new(self.session.clone(), self.settings.clone(), self.desktop.clone(), launcher)
    }

    fn stop(&self) -> StopSession {
        StopSession::new(self.session.clone())
    }

    fn take_screenshot(&self) -> TakeScreenshot {
        TakeScreenshot::new(self.session.clone(), self.album.clone())
    }

    fn list_windows(&self) -> ListWindows {
        ListWindows::new(self.desktop.clone(), panel::APP_ID)
    }

    fn import_model(&self) -> ImportModel {
        ImportModel::new(self.models.clone(), self.session.clone())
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
            windows: self.desktop.clone(),
            gpu: self.desktop.clone(),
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
        toggle: ToggleSession::new(start.clone(), adapters.stop()),
        start,
        stop: adapters.stop(),
        compare: ToggleCompare::new(adapters.live_settings()),
        update: UpdateSetting::new(adapters.live_settings()),
        apply_preset: adapters.apply_preset(),
        take_screenshot: adapters.take_screenshot(),
        windows: adapters.list_windows(),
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
        stop: adapters.stop(),
        take_screenshot: adapters.take_screenshot(),
        windows: adapters.list_windows(),
        preview: PreviewSettings::new(adapters.session.clone()),
        save: SaveSettings::new(adapters.live_settings()),
        apply_preset: adapters.apply_preset(),
        save_preset: SavePreset::new(adapters.presets.clone()),
        rename_preset: RenamePreset::new(adapters.presets.clone()),
        delete_preset: DeletePreset::new(adapters.presets.clone()),
        import_model: adapters.import_model(),
        settings: adapters.settings.clone(),
        presets: adapters.presets.clone(),
        models: adapters.models.clone(),
        rtx_video: adapters.rtx_video(),
        install_rtx_video: adapters.install_rtx_video(),
        finish_guide: FinishGuide::new(guide.clone()),
        guide,
        look_for_update: LookForUpdate::new(adapters.settings.clone(), releases, updates.clone(), running),
        dismiss_update: DismissUpdate::new(updates),
        gpu: adapters.desktop.clone(),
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
