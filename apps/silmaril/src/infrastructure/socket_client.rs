use std::{
    io::{BufRead, BufReader, ErrorKind, Write},
    os::unix::net::UnixStream,
    path::{Path, PathBuf},
    time::Duration,
};

use anyhow::Context;
use silmaril_settings::Settings;

use crate::{
    application::{
        error::{AppError, AppResult},
        messages::{Reply, Request},
        ports::{running_overlay::RunningOverlay, session_control::SessionControl},
        settings_error::{SettingsError, SettingsResult},
    },
    domain::session::SessionStatus,
};

const REPLY_TIMEOUT: Duration = Duration::from_secs(2);
/// A 4K picture is read back, compressed and written.
const PICTURE_TIMEOUT: Duration = Duration::from_secs(15);
/// The GPU may be busy building a neural pass, which takes seconds.
const EXIT_TIMEOUT: Duration = Duration::from_secs(20);

/// The overlay of another process, through its socket.
#[derive(Clone)]
pub struct SocketClient {
    path: PathBuf,
}

/// A conversation with the overlay. It ends when the overlay does.
pub struct Conversation {
    stream: BufReader<UnixStream>,
}

impl SocketClient {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// `None` when no overlay listens. A socket file can outlive a killed process: it refuses the connection.
    pub fn connect(&self) -> anyhow::Result<Option<Conversation>> {
        let stream = match UnixStream::connect(&self.path) {
            Ok(stream) => stream,
            Err(error) if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::ConnectionRefused) => {
                return Ok(None);
            }
            Err(error) => return Err(error).context("cannot reach the running overlay"),
        };
        stream.set_write_timeout(Some(REPLY_TIMEOUT))?;
        stream.set_read_timeout(Some(REPLY_TIMEOUT))?;

        Ok(Some(Conversation { stream: BufReader::new(stream) }))
    }

    fn ask(&self, request: &Request) -> anyhow::Result<Option<Reply>> {
        match self.connect()? {
            Some(mut conversation) => conversation.ask(request),
            None => Ok(None),
        }
    }

    fn tell(&self, request: &Request) -> anyhow::Result<()> {
        match self.ask(request)? {
            Some(Reply::Refused(reason)) => Err(anyhow::Error::msg(reason)),
            _ => Ok(()),
        }
    }

    fn save_and_wait(&self, path: &Path) -> anyhow::Result<()> {
        let mut conversation = self.connect()?.context("the overlay has left")?;
        conversation.stream.get_ref().set_read_timeout(Some(PICTURE_TIMEOUT))?;

        match conversation.ask(&Request::SavePicture(path.to_owned()))? {
            Some(Reply::Done) => Ok(()),
            Some(Reply::Refused(reason)) => Err(anyhow::Error::msg(reason)),
            Some(Reply::Status(_)) | None => anyhow::bail!("the overlay left before the picture was written"),
        }
    }

    fn stop_and_wait(&self) -> anyhow::Result<bool> {
        let Some(mut conversation) = self.connect()? else {
            return Ok(false);
        };

        conversation.ask(&Request::Stop)?;
        conversation.wait_for_the_end()?;

        Ok(true)
    }
}

impl Conversation {
    /// `None` when the overlay left without answering.
    fn ask(&mut self, request: &Request) -> anyhow::Result<Option<Reply>> {
        self.send(request)?;
        self.next()
    }

    pub fn send(&mut self, request: &Request) -> anyhow::Result<()> {
        let mut line = serde_json::to_string(request)?;
        line.push('\n');

        match self.stream.get_mut().write_all(line.as_bytes()) {
            Err(error) if !has_left(&error) => Err(error).context("the running overlay does not listen"),
            _ => Ok(()),
        }
    }

    pub fn next(&mut self) -> anyhow::Result<Option<Reply>> {
        let mut line = String::new();

        match self.stream.read_line(&mut line) {
            Ok(0) => Ok(None),
            Ok(_) => Ok(Some(serde_json::from_str(&line).context("the running overlay is another version")?)),
            Err(error) if has_left(&error) => Ok(None),
            Err(error) => Err(error).context("the running overlay does not answer"),
        }
    }

    /// Waits as long as it takes for each reply.
    pub fn without_timeout(self) -> anyhow::Result<Self> {
        self.stream.get_ref().set_read_timeout(None)?;
        Ok(self)
    }

    fn wait_for_the_end(&mut self) -> anyhow::Result<()> {
        self.stream.get_ref().set_read_timeout(Some(EXIT_TIMEOUT))?;

        while self.next().context("the running overlay does not stop")?.is_some() {}

        Ok(())
    }
}

impl RunningOverlay for SocketClient {
    fn apply(&self, settings: &Settings) -> SettingsResult<()> {
        self.tell(&Request::Apply(Box::new(settings.clone()))).map_err(SettingsError::Overlay)
    }
}

impl SessionControl for SocketClient {
    fn status(&self) -> AppResult<Option<SessionStatus>> {
        match self.ask(&Request::Status).map_err(AppError::Session)? {
            Some(Reply::Status(status)) => Ok(Some(status)),
            Some(Reply::Refused(reason)) => Err(AppError::Session(anyhow::Error::msg(reason))),
            Some(Reply::Done) | None => Ok(None),
        }
    }

    fn reload_models(&self) -> AppResult<()> {
        self.tell(&Request::ReloadModels).map_err(AppError::Session)
    }

    fn save_picture(&self, path: &Path) -> AppResult<()> {
        self.save_and_wait(path).map_err(AppError::Session)
    }

    fn stop(&self) -> AppResult<bool> {
        self.stop_and_wait().map_err(AppError::Session)
    }
}

fn has_left(error: &std::io::Error) -> bool {
    matches!(error.kind(), ErrorKind::BrokenPipe | ErrorKind::ConnectionReset | ErrorKind::UnexpectedEof)
}
