//! The private ScreenCast service of GNOME, which niri offers too: it records a window without asking the user.

use std::collections::HashMap;

use anyhow::Context;
use futures_lite::future;
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{OwnedObjectPath, Value};

use super::pipewire::{self, Recording};
use super::recording::BusSession;

const SERVICE: &str = "org.gnome.Mutter.ScreenCast";
const PATH: &str = "/org/gnome/Mutter/ScreenCast";

pub fn check() -> anyhow::Result<()> {
    pipewire::is_installed()?;
    let bus = Connection::session().context("there is no session bus")?;
    let _version: i32 = Proxy::new(&bus, SERVICE, PATH, SERVICE)?
        .get_property("Version")
        .context("the compositor does not offer its ScreenCast service on the session bus")?;
    Ok(())
}

pub fn record(window: u64) -> anyhow::Result<Recording> {
    check()?;
    let bus = Connection::session()?;

    let nothing = HashMap::<&str, Value<'_>>::new();
    let path: OwnedObjectPath = Proxy::new(&bus, SERVICE, PATH, SERVICE)?.call("CreateSession", &(nothing,))?;
    let session = BusSession::new(&bus, SERVICE, path, "org.gnome.Mutter.ScreenCast.Session", "Stop")?;

    let options = HashMap::from([("window-id", Value::from(window)), ("cursor-mode", Value::from(0_u32))]);
    let stream: OwnedObjectPath = session.proxy().call("RecordWindow", &(options,))?;
    let stream = Proxy::new(&bus, SERVICE, stream, "org.gnome.Mutter.ScreenCast.Stream")?;
    let mut added = future::block_on(stream.inner().receive_signal("PipeWireStreamAdded"))?;
    session.proxy().call::<_, _, ()>("Start", &())?;

    let node: u32 =
        session.first(&mut added).context("the compositor refused to record the window")?.body().deserialize()?;
    Ok(Recording::new(None, node, Box::new(session)))
}
