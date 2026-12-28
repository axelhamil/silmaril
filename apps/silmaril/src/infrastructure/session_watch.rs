use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        mpsc::{Receiver, Sender, channel},
    },
    thread,
};

use anyhow::Context;
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};

use super::{paths::Paths, socket_client::SocketClient};
use crate::application::{
    messages::{Reply, Request},
    signals::{Emit, Signal},
};

/// Tells the panel what other processes do: the overlay that starts, runs and stops, and the files that a command
/// changes. The system announces everything, nothing is polled. Dropping it stops the file events.
pub struct SessionWatch {
    _watcher: RecommendedWatcher,
}

impl SessionWatch {
    pub fn start(paths: &Paths, client: Arc<SocketClient>, emit: Emit) -> anyhow::Result<Self> {
        let (socket_moved, socket_moves) = channel();
        let watcher = watch_folders(paths, emit.clone(), socket_moved)?;

        thread::Builder::new()
            .name("session-watch".to_owned())
            .spawn(move || follow_sessions(&client, &socket_moves, &emit))?;

        Ok(Self { _watcher: watcher })
    }
}

fn watch_folders(paths: &Paths, emit: Emit, socket_moved: Sender<()>) -> anyhow::Result<RecommendedWatcher> {
    let known = Known { settings: real(&paths.settings), presets: real(&paths.presets), socket: real(&paths.socket()) };
    let folders = [&known.settings, &known.presets, &known.socket].map(|path| path.parent().map(Path::to_owned));

    let mut watcher = notify::recommended_watcher(move |event: notify::Result<Event>| {
        let Ok(event) = event else { return };
        if matches!(event.kind, EventKind::Access(_)) {
            return;
        }

        for path in &event.paths {
            known.announce(path, &emit, &socket_moved);
        }
    })?;

    let mut watched = Vec::new();
    for folder in folders.into_iter().flatten() {
        if watched.contains(&folder) {
            continue;
        }
        watcher
            .watch(&folder, RecursiveMode::NonRecursive)
            .with_context(|| format!("cannot watch {}", folder.display()))?;
        watched.push(folder);
    }

    Ok(watcher)
}

struct Known {
    settings: PathBuf,
    presets: PathBuf,
    socket: PathBuf,
}

impl Known {
    fn announce(&self, path: &Path, emit: &Emit, socket_moved: &Sender<()>) {
        if path == self.settings {
            emit(Signal::SettingsChanged);
        } else if path == self.presets {
            emit(Signal::PresetsChanged);
        } else if path == self.socket {
            let _ = socket_moved.send(());
        }
    }
}

/// The path with its links followed, as the system names it in events. The folder is created if needed.
fn real(path: &Path) -> PathBuf {
    let Some((folder, name)) = path.parent().zip(path.file_name()) else {
        return path.to_owned();
    };
    let _ = std::fs::create_dir_all(folder);

    if let Ok(target) = path.canonicalize() {
        return target;
    }
    folder.canonicalize().map_or_else(|_| path.to_owned(), |folder| folder.join(name))
}

fn follow_sessions(client: &SocketClient, socket_moves: &Receiver<()>, emit: &Emit) {
    loop {
        if let Err(error) = follow_one(client, emit) {
            log::warn!("lost the running overlay: {error:#}");
        }
        emit(Signal::Session(None));

        if socket_moves.recv().is_err() {
            return;
        }
    }
}

fn follow_one(client: &SocketClient, emit: &Emit) -> anyhow::Result<()> {
    let Some(conversation) = client.connect()? else {
        return Ok(());
    };
    let mut conversation = conversation.without_timeout()?;

    conversation.send(&Request::Watch)?;
    while let Some(reply) = conversation.next()? {
        if let Reply::Status(status) = reply {
            emit(Signal::Session(Some(status)));
        }
    }

    Ok(())
}
