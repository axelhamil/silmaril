//! The way in for the other processes: one JSON request per line, one reply per request.

use std::{
    fs::{self, DirBuilder, File, Permissions, TryLockError},
    io::{BufRead, BufReader, Read, Write},
    os::unix::{
        fs::{DirBuilderExt, PermissionsExt},
        net::{UnixListener, UnixStream},
    },
    path::{Path, PathBuf},
    sync::{Arc, mpsc::channel},
    thread,
    time::{Duration, Instant},
};

use anyhow::Context;

use crate::application::{
    messages::{Reply, Request},
    services::live_session::{Command, LiveSession},
};

const LONGEST_REQUEST: u64 = 64 * 1024;
const LOCK_TIMEOUT: Duration = Duration::from_secs(5);
/// A reader that stopped reading must not hold a thread for ever.
const WRITE_TIMEOUT: Duration = Duration::from_secs(5);

/// The open socket. The lock makes sure there is only one overlay; both go away with this value.
pub struct SocketServer {
    path: PathBuf,
    _lock: File,
}

impl SocketServer {
    pub fn open(path: &Path, live: Arc<LiveSession>) -> anyhow::Result<Self> {
        let folder = path.parent().context("the socket path has no folder")?;
        create_private_folder(folder)?;
        let lock = lock(&folder.join("overlay.lock"))?;
        let listener = listen(path)?;

        thread::Builder::new().name("socket".to_owned()).spawn(move || accept(&listener, &live))?;

        Ok(Self { path: path.to_owned(), _lock: lock })
    }
}

impl Drop for SocketServer {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

fn create_private_folder(folder: &Path) -> anyhow::Result<()> {
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(folder)
        .and_then(|()| fs::set_permissions(folder, Permissions::from_mode(0o700)))
        .with_context(|| format!("cannot create {}", folder.display()))
}

/// The system releases the lock with the process, however it ends. The previous overlay may still be leaving.
fn lock(path: &Path) -> anyhow::Result<File> {
    let file = File::create(path).with_context(|| format!("cannot create {}", path.display()))?;
    let deadline = Instant::now() + LOCK_TIMEOUT;

    loop {
        match file.try_lock() {
            Ok(()) => return Ok(file),
            Err(TryLockError::WouldBlock) if Instant::now() < deadline => thread::sleep(Duration::from_millis(20)),
            Err(TryLockError::WouldBlock) => anyhow::bail!("another overlay is already running"),
            Err(TryLockError::Error(error)) => return Err(error).context("cannot lock the overlay"),
        }
    }
}

/// Binds aside then renames, so the socket appears private and ready, over the one a killed process may have left.
fn listen(path: &Path) -> anyhow::Result<UnixListener> {
    let aside = path.with_extension("new");
    let _ = fs::remove_file(&aside);

    let listener = UnixListener::bind(&aside).with_context(|| format!("cannot listen on {}", path.display()))?;
    fs::set_permissions(&aside, Permissions::from_mode(0o600))?;
    fs::rename(&aside, path)?;

    Ok(listener)
}

fn accept(listener: &UnixListener, live: &Arc<LiveSession>) {
    for stream in listener.incoming() {
        let Ok(stream) = stream else {
            thread::sleep(Duration::from_millis(50));
            continue;
        };
        let live = live.clone();

        thread::spawn(move || {
            if let Err(error) = converse(stream, &live) {
                log::debug!("a client left: {error:#}");
            }
        });
    }
}

fn converse(mut stream: UnixStream, live: &LiveSession) -> anyhow::Result<()> {
    stream.set_write_timeout(Some(WRITE_TIMEOUT))?;
    let mut reader = BufReader::new(stream.try_clone()?);

    while let Some(line) = read_request(&mut reader)? {
        let reply = match serde_json::from_str(&line) {
            Ok(Request::Watch) => return watch(&mut stream, live),
            Ok(request) => answer(request, live),
            Err(error) => Reply::Refused(format!("not a request: {error}")),
        };

        write_reply(&mut stream, &reply)?;
    }

    Ok(())
}

fn answer(request: Request, live: &LiveSession) -> Reply {
    match request {
        Request::Apply(settings) => live.send(Command::Apply(Box::new(settings.sanitized()))),
        Request::ReloadModels => live.send(Command::ReloadModels),
        Request::SavePicture(path) => return save_picture(path, live),
        Request::Stop => live.send(Command::Stop),
        Request::Status | Request::Watch => return Reply::Status(live.status()),
    }

    Reply::Done
}

/// The loop drops the way back when it leaves first.
fn save_picture(path: PathBuf, live: &LiveSession) -> Reply {
    if !path.is_absolute() {
        return Reply::Refused("the path of a picture must be a full one".to_owned());
    }

    let (done, outcome) = channel();
    live.send(Command::SavePicture { path, done });

    match outcome.recv() {
        Ok(Ok(())) => Reply::Done,
        Ok(Err(reason)) => Reply::Refused(reason),
        Err(_) => Reply::Refused("the overlay is leaving".to_owned()),
    }
}

fn watch(stream: &mut UnixStream, live: &LiveSession) -> anyhow::Result<()> {
    let mut seen = 0;

    loop {
        let (version, status) = live.next_status(seen);
        write_reply(stream, &Reply::Status(status))?;
        seen = version;
    }
}

fn read_request(reader: &mut BufReader<UnixStream>) -> anyhow::Result<Option<String>> {
    let mut line = String::new();
    let length = reader.take(LONGEST_REQUEST).read_line(&mut line)?;
    anyhow::ensure!((length as u64) < LONGEST_REQUEST, "the request is too long");

    Ok((length > 0).then_some(line))
}

fn write_reply(stream: &mut UnixStream, reply: &Reply) -> anyhow::Result<()> {
    let mut line = serde_json::to_string(reply)?;
    line.push('\n');

    Ok(stream.write_all(line.as_bytes())?)
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::Receiver;

    use silmaril_settings::{Settings, SourceHeight};
    use tempfile::TempDir;

    use super::*;
    use crate::{
        application::ports::session_control::SessionControl,
        domain::session::{Phase, SessionStatus},
        infrastructure::socket_client::SocketClient,
    };

    struct Running {
        server: SocketServer,
        client: SocketClient,
        live: Arc<LiveSession>,
        commands: Receiver<Command>,
        folder: TempDir,
    }

    fn running() -> Running {
        let folder = tempfile::tempdir().expect("a folder");
        let path = folder.path().join("run/overlay.sock");
        let (live, commands) = LiveSession::new(SessionStatus { window: "Twitch".to_owned(), ..Default::default() });
        let live = Arc::new(live);
        let server = SocketServer::open(&path, live.clone()).expect("opens");

        Running { server, client: SocketClient::new(path), live, commands, folder }
    }

    #[test]
    fn a_command_crosses_the_socket_and_a_watcher_hears_every_change() {
        let running = running();
        let mut settings = Settings { source_height: SourceHeight::Capture, ..Settings::default() };
        settings.color.warmth = -0.35;

        running.client.apply(settings.clone()).expect("delivered");
        let received = running.commands.recv_timeout(Duration::from_secs(1)).expect("received");
        assert!(matches!(received, Command::Apply(received) if *received == settings));
        assert_eq!(running.client.status().expect("answers").map(|status| status.window), Some("Twitch".to_owned()));

        let mut watcher = running.client.connect().expect("connects").expect("listens");
        watcher.send(&Request::Watch).expect("sent");
        let first = watcher.next().expect("answers");
        running.live.publish(SessionStatus { phase: Phase::Hidden, ..running.live.status() });
        let second = watcher.next().expect("answers");
        assert!(matches!(first, Some(Reply::Status(status)) if status.phase == Phase::Starting));
        assert!(matches!(second, Some(Reply::Status(status)) if status.phase == Phase::Hidden));
    }

    #[test]
    fn a_picture_that_cannot_be_written_says_why() {
        let running = running();
        let commands = running.commands;
        let overlay = thread::spawn(move || match commands.recv_timeout(Duration::from_secs(1)) {
            Ok(Command::SavePicture { path, done }) => done.send(Err(format!("no room for {}", path.display()))),
            _ => Ok(()),
        });

        let refusal = running.client.save_picture(Path::new("/full/disk.png")).expect_err("refused");

        assert_eq!(refusal.to_string(), "no room for /full/disk.png");
        overlay.join().expect("ends").expect("heard");
        let relative = running.client.save_picture(Path::new("here.png")).expect_err("whose folder would it be?");
        assert!(relative.to_string().contains("full"));
    }

    #[test]
    fn without_an_overlay_nothing_fails() {
        let folder = tempfile::tempdir().expect("a folder");
        let client = SocketClient::new(folder.path().join("overlay.sock"));

        client.apply(Settings::default()).expect("nothing to tell");

        assert_eq!(client.status().expect("no overlay"), None);
        assert!(!client.stop().expect("nothing to stop"));
    }

    #[test]
    fn nonsense_is_refused_without_ending_the_conversation() {
        let running = running();
        let mut stream = UnixStream::connect(&running.server.path).expect("connects");
        stream.write_all(b"hello\n\"status\"\n").expect("sent");

        let mut lines = BufReader::new(stream).lines();
        let mut next = || lines.next().and_then(Result::ok).unwrap_or_default();

        assert!(next().contains("refused"));
        assert!(next().contains("Twitch"));
    }

    #[test]
    fn only_the_owner_can_reach_the_socket() {
        let running = running();
        let mode = |path: &Path| fs::metadata(path).expect("exists").permissions().mode() & 0o777;

        assert_eq!(mode(&running.server.path), 0o600);
        assert_eq!(mode(&running.folder.path().join("run")), 0o700);
    }

    /// It waits for an overlay that is leaving, never for one that stays.
    #[test]
    fn there_is_one_overlay_at_a_time() {
        let running = running();
        let path = running.server.path.clone();
        let open = || {
            let (live, _commands) = LiveSession::new(SessionStatus::default());
            SocketServer::open(&path, Arc::new(live))
        };

        let refusal = open().err().expect("the first one stays");
        assert_eq!(refusal.to_string(), "another overlay is already running");
        assert!(running.client.status().expect("answers").is_some(), "the first one is still reached");

        let server = running.server;
        let leaving = thread::spawn(move || {
            thread::sleep(Duration::from_millis(200));
            drop(server);
        });
        open().expect("the place is free");
        leaving.join().expect("left");
    }

    #[test]
    fn a_new_overlay_takes_over_the_socket_a_killed_one_left() {
        let folder = tempfile::tempdir().expect("a folder");
        let path = folder.path().join("overlay.sock");
        drop(UnixListener::bind(&path).expect("binds"));
        let client = SocketClient::new(path.clone());
        assert_eq!(client.status().expect("a dead socket is no overlay"), None);

        let (live, _commands) = LiveSession::new(SessionStatus::default());
        let server = SocketServer::open(&path, Arc::new(live)).expect("takes over");
        assert!(client.status().expect("answers").is_some());

        drop(server);
        assert!(!path.exists());
    }
}
