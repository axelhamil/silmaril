//! Runs `report.js` inside KWin, and receives what it reports.

use std::cell::RefCell;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use anyhow::Context;
use rustix::event::{EventfdFlags, eventfd};
use zbus::blocking::{Connection, Proxy};

const KWIN: &str = "org.kde.KWin";
const REPORT: &str = include_str!("report.js");
const PATIENCE: Duration = Duration::from_secs(3);

pub struct Script {
    bus: Connection,
    name: String,
    reports: Receiver<String>,
    /// Readable when there is a new one.
    wake: OwnedFd,
    latest: RefCell<String>,
}

struct Reports {
    sender: Sender<String>,
    wake: OwnedFd,
}

#[zbus::interface(name = "dev.silmaril.KWin")]
impl Reports {
    fn report(&self, desk: String) {
        let _ = self.sender.send(desk);
        let _ = rustix::io::write(&self.wake, &1_u64.to_ne_bytes());
    }
}

/// Where the windows are now.
pub fn once() -> anyhow::Result<String> {
    // Two scripts of the same name replace each other.
    static TURN: Mutex<()> = Mutex::new(());
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);

    Ok(Script::run(&format!("silmaril-once-{}", std::process::id()), false)?.latest())
}

impl Script {
    /// Always under the same name: a new one replaces what a crash left behind.
    pub fn follow() -> anyhow::Result<Self> {
        Self::run("silmaril", true)
    }

    fn run(name: &str, keeps_going: bool) -> anyhow::Result<Self> {
        let (sender, reports) = mpsc::channel();
        let wake = eventfd(0, EventfdFlags::CLOEXEC | EventfdFlags::NONBLOCK)?;
        let bus = Connection::session().context("there is no session bus")?;
        bus.object_server().at("/silmaril/kwin", Reports { sender, wake: wake.try_clone()? })?;
        let address = bus.unique_name().context("the session bus gave no name")?.to_string();

        let scripting = scripting(&bus)?;
        let _: bool = scripting.call("unloadScript", &(name,)).context("KWin runs no script")?;
        let script = Self { bus, name: name.to_owned(), reports, wake, latest: RefCell::default() };

        let file = folder()?.join(format!("{name}-{}.js", std::process::id()));
        std::fs::write(&file, format!("const silmaril = \"{address}\";\nconst keepsGoing = {keeps_going};\n{REPORT}"))?;
        let first = script.start(&scripting, &file.to_string_lossy());
        std::fs::remove_file(&file)?;

        *script.latest.borrow_mut() = first?;
        Ok(script)
    }

    /// Returns the first report.
    fn start(&self, scripting: &Proxy<'_>, file: &str) -> anyhow::Result<String> {
        let id: i32 = scripting.call("loadScript", &(file, &self.name))?;
        anyhow::ensure!(id >= 0, "KWin refused the script");

        // Not the script by its number: KWin may give the same one to two scripts.
        scripting.call::<_, _, ()>("start", &())?;
        self.reports.recv_timeout(PATIENCE).context("KWin did not tell where its windows are")
    }

    pub fn events(&self) -> BorrowedFd<'_> {
        self.wake.as_fd()
    }

    /// Takes what was reported meanwhile.
    pub fn has_news(&self) -> bool {
        let _ = rustix::io::read(&self.wake, &mut [0; 8]);
        let Some(newest) = self.reports.try_iter().last() else { return false };
        *self.latest.borrow_mut() = newest;
        true
    }

    pub fn latest(&self) -> String {
        self.latest.borrow().clone()
    }
}

impl Drop for Script {
    fn drop(&mut self) {
        let unloaded =
            scripting(&self.bus).and_then(|scripting| scripting.call::<_, _, bool>("unloadScript", &(&self.name,)));
        if let Err(error) = unloaded {
            log::debug!("KWin kept the script: {error}");
        }
    }
}

fn scripting(bus: &Connection) -> zbus::Result<Proxy<'static>> {
    Proxy::new(bus, KWIN, "/Scripting", "org.kde.kwin.Scripting")
}

/// Private to the user.
fn folder() -> anyhow::Result<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).context("XDG_RUNTIME_DIR is not set")
}
