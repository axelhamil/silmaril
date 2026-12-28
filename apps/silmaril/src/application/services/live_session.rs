use std::{
    path::PathBuf,
    sync::{
        Condvar, Mutex, MutexGuard, PoisonError,
        mpsc::{Receiver, Sender, channel},
    },
};

use silmaril_settings::Settings;

use crate::domain::session::SessionStatus;

pub enum Command {
    Apply(Box<Settings>),
    ReloadModels,
    /// Writes what is shown into a file, then says how it went.
    SavePicture {
        path: PathBuf,
        done: Sender<Result<(), String>>,
    },
    Stop,
}

/// The meeting point of the overlay loop, which owns its thread, and of those who drive it. The loop never waits here:
/// it takes the commands that are there and leaves its status.
pub struct LiveSession {
    commands: Sender<Command>,
    status: Mutex<Versioned>,
    changed: Condvar,
}

#[derive(Default)]
struct Versioned {
    version: u64,
    status: SessionStatus,
}

impl LiveSession {
    pub fn new(status: SessionStatus) -> (Self, Receiver<Command>) {
        let (commands, inbox) = channel();
        let status = Mutex::new(Versioned { version: 1, status });

        (Self { commands, status, changed: Condvar::new() }, inbox)
    }

    /// A loop that already left has nothing to obey: the command is dropped.
    pub fn send(&self, command: Command) {
        let _ = self.commands.send(command);
    }

    pub fn publish(&self, status: SessionStatus) {
        let mut current = self.lock();
        if current.status == status {
            return;
        }

        *current = Versioned { version: current.version + 1, status };
        self.changed.notify_all();
    }

    pub fn status(&self) -> SessionStatus {
        self.lock().status.clone()
    }

    /// Waits for a status newer than `seen` and returns it with its version. Start from 0.
    pub fn next_status(&self, seen: u64) -> (u64, SessionStatus) {
        let current = self
            .changed
            .wait_while(self.lock(), |current| current.version <= seen)
            .unwrap_or_else(PoisonError::into_inner);

        (current.version, current.status.clone())
    }

    fn lock(&self) -> MutexGuard<'_, Versioned> {
        self.status.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
