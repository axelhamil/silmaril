//! What Wayland does not tell: where the target is and whether it is the one on show, asked to Hyprland's own socket.

use std::io::{ErrorKind, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;

use anyhow::Context;
use serde::Deserialize;

use super::overlay::{Placement, Rect};
use super::tracker::View;
use super::wayland::Toplevel;

pub struct Hyprland {
    directory: PathBuf,
    pub events: UnixStream,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Client {
    address: String,
    at: (i32, i32),
    size: (i32, i32),
    workspace: Workspace,
    monitor: i64,
    class: String,
    title: String,
    fullscreen: u8,
    #[serde(rename = "focusHistoryID")]
    focus_history: i64,
    stable_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Monitor {
    id: i64,
    name: String,
    x: i32,
    y: i32,
    active_workspace: Workspace,
    special_workspace: Workspace,
}

#[derive(Deserialize, PartialEq, Eq)]
struct Workspace {
    name: String,
}

#[derive(Deserialize)]
struct WorkspaceContent {
    name: String,
    lastwindow: String,
}

const FULLSCREEN: u8 = 2;

impl Hyprland {
    /// `None` when the compositor is not Hyprland, an error when it is but cannot be reached.
    pub fn connect() -> anyhow::Result<Option<Self>> {
        let Some(signature) = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE") else { return Ok(None) };
        let runtime = std::env::var_os("XDG_RUNTIME_DIR").context("XDG_RUNTIME_DIR is not set")?;

        Self::open(PathBuf::from(runtime).join("hypr").join(signature)).map(Some)
    }

    fn open(directory: PathBuf) -> anyhow::Result<Self> {
        let path = directory.join(".socket2.sock");
        let events =
            UnixStream::connect(&path).with_context(|| format!("cannot reach Hyprland at {}", path.display()))?;
        events.set_nonblocking(true)?;

        Ok(Self { directory, events })
    }

    /// Empties the event socket and tells whether something other than a title or a capture changed.
    pub fn drain(&mut self) -> bool {
        let mut received = Vec::new();
        let mut chunk = [0; 4096];

        loop {
            match self.events.read(&mut chunk) {
                Ok(0) => break,
                Ok(length) => received.extend_from_slice(&chunk[..length]),
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(_) => break,
            }
        }

        String::from_utf8_lossy(&received).lines().any(matters)
    }

    pub fn focused(&self) -> anyhow::Result<Option<String>> {
        let clients: Vec<Client> = serde_json::from_str(&self.ask("j/clients")?)?;
        let focused = clients.into_iter().find(|client| client.focus_history == 0);
        Ok(focused.and_then(|client| client.stable_id))
    }

    pub fn view(&self, target: &Toplevel) -> anyhow::Result<View> {
        let answer = self.ask("[[BATCH]]j/clients;j/monitors;j/workspaces")?;
        view(&answer, |client| client.is(target)).context("unexpected answer from Hyprland")
    }

    fn ask(&self, request: &str) -> anyhow::Result<String> {
        let mut socket =
            UnixStream::connect(self.directory.join(".socket.sock")).context("Hyprland does not answer")?;
        socket.write_all(request.as_bytes())?;

        let mut answer = String::new();
        socket.read_to_string(&mut answer)?;
        Ok(answer)
    }
}

fn matters(event: &str) -> bool {
    !event.starts_with("windowtitle") && !event.starts_with("screencast")
}

fn view(answer: &str, is_target: impl Fn(&Client) -> bool) -> anyhow::Result<View> {
    let mut values = serde_json::Deserializer::from_str(answer).into_iter::<serde_json::Value>();
    let mut next = || values.next().context("missing part")?.map_err(anyhow::Error::from);

    let clients: Vec<Client> = serde_json::from_value(next()?)?;
    let monitors: Vec<Monitor> = serde_json::from_value(next()?)?;
    let workspaces: Vec<WorkspaceContent> = serde_json::from_value(next()?)?;

    let Some(client) = clients.iter().find(|client| is_target(client)) else { return Ok(View::HIDDEN) };
    let Some(monitor) = monitors.iter().find(|monitor| monitor.id == client.monitor) else { return Ok(View::HIDDEN) };

    let workspace = workspaces.iter().find(|workspace| workspace.name == client.workspace.name);
    let is_active = workspace.is_some_and(|workspace| workspace.lastwindow == client.address);

    Ok(View { visible: is_active && monitor.shows(&client.workspace), placement: Some(client.placement(monitor)) })
}

impl Client {
    fn is(&self, target: &Toplevel) -> bool {
        match &self.stable_id {
            Some(id) => *id == target.identifier,
            None => self.class == target.app && self.title == target.title,
        }
    }

    fn placement(&self, monitor: &Monitor) -> Placement {
        let rect = Rect {
            x: self.at.0 - monitor.x,
            y: self.at.1 - monitor.y,
            width: self.size.0.max(1).unsigned_abs(),
            height: self.size.1.max(1).unsigned_abs(),
        };

        Placement { output: monitor.name.clone(), window: (self.fullscreen != FULLSCREEN).then_some(rect) }
    }
}

impl Monitor {
    fn shows(&self, workspace: &Workspace) -> bool {
        let front =
            if self.special_workspace.name.is_empty() { &self.active_workspace } else { &self.special_workspace };
        front == workspace
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn window(address: &str, monitor: i64, workspace: &str, fullscreen: u8) -> Value {
        json!({
            "address": address, "at": [2570, 40], "size": [1200, 700], "workspace": { "name": workspace },
            "monitor": monitor, "class": "brave", "title": "video", "fullscreen": fullscreen,
            "focusHistoryID": 0, "stableId": address,
        })
    }

    /// The target is the window `a`, on the workspace `1` of the second screen.
    fn target_view(fullscreen: u8, front: &str, special: &str, last: &str) -> View {
        let clients = json!([window("b", 1, "1", 0), window("a", 1, "1", fullscreen)]);
        let monitors = json!([
            { "id": 0, "name": "DP-1", "x": 0, "y": 0,
              "activeWorkspace": { "name": "2" }, "specialWorkspace": { "name": "" } },
            { "id": 1, "name": "DP-2", "x": 2560, "y": 0,
              "activeWorkspace": { "name": front }, "specialWorkspace": { "name": special } },
        ]);
        let workspaces = json!([{ "name": "2", "lastwindow": "c" }, { "name": "1", "lastwindow": last }]);
        let answer = format!("{clients}\n\n{monitors}\n\n{workspaces}");
        view(&answer, |client| client.address == "a").unwrap_or(View::HIDDEN)
    }

    #[test]
    fn a_socket_path_that_is_too_long_is_named_as_the_cause() {
        let directory = PathBuf::from("/run").join("x".repeat(120));

        let error = Hyprland::open(directory).err().map(|error| format!("{error:#}")).unwrap_or_default();

        assert!(error.contains("cannot reach Hyprland at /run/xxx") && error.contains("SUN_LEN"), "{error}");
    }

    #[test]
    fn covers_the_window_from_the_corner_of_its_own_screen() {
        let view = target_view(0, "1", "", "a");
        let window = Rect { x: 10, y: 40, width: 1200, height: 700 };

        assert!(view.visible);
        assert_eq!(view.placement, Some(Placement { output: "DP-2".into(), window: Some(window) }));
    }

    #[test]
    fn covers_the_screen_when_fullscreen() {
        assert_eq!(target_view(2, "1", "", "a").placement, Some(Placement { output: "DP-2".into(), window: None }));
    }

    #[test]
    fn hides_behind_another_window_or_workspace() {
        assert!(!target_view(2, "1", "", "b").visible, "another window of the workspace is active");
        assert!(!target_view(2, "3", "", "a").visible, "another workspace is on show");
        assert!(!target_view(2, "1", "special:notes", "a").visible, "a special workspace is open above");
    }
}
