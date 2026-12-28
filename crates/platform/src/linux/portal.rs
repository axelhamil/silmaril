//! The ScreenCast portal: the desktop itself asks the user which window to record.

use std::cell::RefCell;
use std::collections::HashMap;
use std::os::fd::OwnedFd as File;
use std::sync::atomic::{AtomicU32, Ordering};

use anyhow::{Context, bail, ensure};
use futures_lite::{StreamExt, future};
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{ObjectPath, OwnedFd, OwnedObjectPath, OwnedValue, Value};

use super::pipewire::{self, Recording, RecordingSession};

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";
const SCREEN_CAST: &str = "org.freedesktop.portal.ScreenCast";
const WINDOWS: u32 = 2;
const HIDDEN_CURSOR: u32 = 1;

type Details = HashMap<String, OwnedValue>;

struct Session {
    bus: Connection,
    path: OwnedObjectPath,
    closed: RefCell<zbus::proxy::SignalStream<'static>>,
}

/// Whether the desktop can record a window that the user picks.
pub fn check() -> anyhow::Result<()> {
    pipewire::is_installed()?;
    let bus = Connection::session().context("there is no session bus")?;
    let kinds: u32 = screen_cast(&bus)?.get_property("AvailableSourceTypes").context(
        "the desktop cannot record a window: install xdg-desktop-portal and the backend made for this desktop",
    )?;

    ensure!(kinds & WINDOWS != 0, "the portal of this desktop only records whole screens, not windows");
    Ok(())
}

/// Shows the dialog of the desktop and waits for the answer.
pub fn ask() -> anyhow::Result<Recording> {
    check()?;
    let bus = Connection::session()?;
    let portal = screen_cast(&bus)?;

    let created = request(&bus, &portal, "CreateSession", |portal, mut options| {
        options.insert("session_handle_token", unique_name().into());
        portal.call("CreateSession", &(options,))
    })?;
    let path = created.get("session_handle").context("the portal opened no session")?;
    let path = OwnedObjectPath::try_from(<&str>::try_from(path)?)?;
    let session = Session::new(&bus, path)?;

    let cursors: u32 = portal.get_property("AvailableCursorModes").unwrap_or_default();
    request(&bus, &portal, "SelectSources", |portal, mut options| {
        options.insert("types", WINDOWS.into());
        if cursors & HIDDEN_CURSOR != 0 {
            options.insert("cursor_mode", HIDDEN_CURSOR.into());
        }
        portal.call("SelectSources", &(&session.path, options))
    })?;
    let mut started =
        request(&bus, &portal, "Start", |portal, options| portal.call("Start", &(&session.path, "", options)))?;

    let streams = started.remove("streams").context("the portal gave no image")?;
    let streams = Vec::<(u32, Details)>::try_from(streams)?;
    let (node, _) = streams.first().context("the portal gave no image")?;
    let options = HashMap::<&str, Value<'_>>::new();
    let remote: OwnedFd = portal.call("OpenPipeWireRemote", &(&session.path, options))?;

    Ok(Recording::new(Some(File::from(remote)), *node, Box::new(session)))
}

fn screen_cast(bus: &Connection) -> zbus::Result<Proxy<'static>> {
    Proxy::new(bus, PORTAL, PATH, SCREEN_CAST)
}

/// A call whose answer comes later, once the user decided.
fn request(
    bus: &Connection,
    portal: &Proxy<'static>,
    step: &str,
    call: impl FnOnce(&Proxy<'static>, HashMap<&str, Value<'_>>) -> zbus::Result<OwnedObjectPath>,
) -> anyhow::Result<Details> {
    let token = unique_name();
    let sender = bus.unique_name().context("the session bus gave no name")?.trim_start_matches(':').replace('.', "_");
    let path = ObjectPath::try_from(format!("{PATH}/request/{sender}/{token}"))?;
    let answer = Proxy::new(bus, PORTAL, path, "org.freedesktop.portal.Request")?;
    let mut answers = answer.receive_signal("Response")?;

    call(portal, HashMap::from([("handle_token", token.into())]))
        .with_context(|| format!("the desktop portal refused {step}"))?;

    let answer = answers.next().context("the desktop portal went away")?;
    match answer.body().deserialize::<(u32, Details)>()? {
        (0, details) => Ok(details),
        (1, _) => bail!("no window was chosen"),
        _ => bail!("the desktop portal could not record a window ({step})"),
    }
}

fn unique_name() -> String {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    format!("silmaril_{}_{}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed))
}

impl Session {
    fn new(bus: &Connection, path: OwnedObjectPath) -> anyhow::Result<Self> {
        let proxy = Proxy::new(bus, PORTAL, path.clone(), "org.freedesktop.portal.Session")?;
        let closed = RefCell::new(future::block_on(proxy.inner().receive_signal("Closed"))?);

        Ok(Self { bus: bus.clone(), path, closed })
    }
}

impl RecordingSession for Session {
    fn is_closed(&self) -> bool {
        let mut closed = self.closed.borrow_mut();
        future::block_on(future::poll_once(closed.next())).is_some()
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let closed =
            self.bus.call_method(Some(PORTAL), &self.path, Some("org.freedesktop.portal.Session"), "Close", &());
        if let Err(error) = closed {
            log::debug!("the portal session was already closed: {error}");
        }
    }
}
