//! What Wayland does not tell: where the target is and whether something covers it, asked to Hyprland's own socket.

use std::io::{Read, Write};
use std::os::fd::{AsFd, BorrowedFd};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};

use anyhow::Context;
use serde::Deserialize;

use super::read_all;
use crate::linux::ports::{Compositor, Found, Placement, Rect, Source, View};
use crate::linux::wayland::{Link, ToplevelSource};

pub struct Hyprland {
    wayland: Link,
    directory: PathBuf,
    events: UnixStream,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Client {
    at: (i32, i32),
    size: (i32, i32),
    workspace: Workspace,
    monitor: i64,
    class: String,
    title: String,
    #[serde(default)]
    pid: i64,
    fullscreen: u8,
    floating: bool,
    pinned: bool,
    mapped: bool,
    hidden: bool,
    /// False for the background tab of a group and for what a fullscreen or maximized window hides.
    #[serde(default = "yes")]
    accepts_input: bool,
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

/// What Hyprland draws from back to front. Inside a plane, the last window of `j/clients` is in front.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Plane {
    Tiled,
    Fullscreen,
    Floating,
    SpecialTiled,
    SpecialFullscreen,
    SpecialFloating,
    Pinned,
}

const FULLSCREEN: u8 = 2;

fn yes() -> bool {
    true
}

impl Hyprland {
    /// `None` when the compositor is not Hyprland, an error when it is but cannot be reached.
    pub fn connect(wayland: &Link) -> anyhow::Result<Option<Self>> {
        let Some(signature) = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE") else { return Ok(None) };
        let runtime = std::env::var_os("XDG_RUNTIME_DIR").context("XDG_RUNTIME_DIR is not set")?;
        let directory = PathBuf::from(runtime).join("hypr").join(signature);
        let events = events(&directory)?;

        Ok(Some(Self { wayland: wayland.clone(), directory, events }))
    }

    fn clients(&self) -> anyhow::Result<Vec<Client>> {
        Ok(serde_json::from_str(&self.ask("j/clients")?)?)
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

impl Compositor for Hyprland {
    fn name(&self) -> &'static str {
        "Hyprland"
    }

    fn windows(&self) -> anyhow::Result<Vec<Found>> {
        Ok(self.wayland.borrow().state.windows())
    }

    fn focused(&self) -> anyhow::Result<Option<Found>> {
        let focused = self.clients()?.into_iter().find(|client| client.focus_history == 0);
        let identifier = focused.and_then(|client| client.stable_id);

        Ok(self.windows()?.into_iter().find(|window| Some(&window.id) == identifier.as_ref()))
    }

    fn process(&self, window: &Found) -> Option<u32> {
        let client = self.clients().ok()?.into_iter().find(|client| client.is(window))?;
        u32::try_from(client.pid).ok()
    }

    fn source(&self, window: &Found) -> anyhow::Result<Box<dyn Source>> {
        Ok(Box::new(ToplevelSource::new(&self.wayland, window)?))
    }

    fn events(&self) -> Option<BorrowedFd<'_>> {
        Some(self.events.as_fd())
    }

    /// A title or a capture that changes does not count.
    fn drain(&mut self) -> bool {
        let received = read_all(&mut self.events);
        String::from_utf8_lossy(&received).lines().any(matters)
    }

    fn view(&self, window: &Found) -> anyhow::Result<View> {
        let answer = self.ask("[[BATCH]]j/clients;j/monitors")?;
        view(&answer, |client| client.is(window)).context("unexpected answer from Hyprland")
    }
}

fn events(directory: &Path) -> anyhow::Result<UnixStream> {
    let path = directory.join(".socket2.sock");
    let events = UnixStream::connect(&path).with_context(|| format!("cannot reach Hyprland at {}", path.display()))?;
    events.set_nonblocking(true)?;

    Ok(events)
}

fn matters(event: &str) -> bool {
    !event.starts_with("windowtitle") && !event.starts_with("screencast")
}

fn view(answer: &str, is_target: impl Fn(&Client) -> bool) -> anyhow::Result<View> {
    let mut values = serde_json::Deserializer::from_str(answer).into_iter::<serde_json::Value>();
    let mut next = || values.next().context("missing part")?.map_err(anyhow::Error::from);

    let clients: Vec<Client> = serde_json::from_value(next()?)?;
    let monitors: Vec<Monitor> = serde_json::from_value(next()?)?;

    let Some(index) = clients.iter().position(is_target) else { return Ok(View::HIDDEN) };
    let target = &clients[index];
    let Some(monitor) = monitors.iter().find(|monitor| monitor.id == target.monitor) else { return Ok(View::HIDDEN) };

    let is_on_show = target.is_on_show(&monitors);
    let depth = (target.plane(), index);
    let above: Vec<&Client> = clients
        .iter()
        .enumerate()
        .filter(|(index, client)| (client.plane(), *index) > depth && client.is_on_show(&monitors))
        .map(|(_, client)| client)
        .collect();
    let is_covered = above.iter().any(|client| client.covers(target));

    Ok(View {
        visible: is_on_show && !is_covered,
        placement: Some(target.placement(monitor)),
        can_change_silently: is_on_show && (target.fullscreen != FULLSCREEN || !above.is_empty()),
    })
}

impl Client {
    fn is(&self, target: &Found) -> bool {
        match &self.stable_id {
            Some(id) => *id == target.id,
            None => self.class == target.app && self.title == target.title,
        }
    }

    fn is_on_show(&self, monitors: &[Monitor]) -> bool {
        let is_drawn = self.mapped && !self.hidden && self.accepts_input;

        is_drawn && monitors.iter().any(|monitor| monitor.id == self.monitor && monitor.shows(&self.workspace))
    }

    fn plane(&self) -> Plane {
        if self.pinned {
            return Plane::Pinned;
        }

        match (self.workspace.is_special(), self.fullscreen > 0, self.floating) {
            (false, true, _) => Plane::Fullscreen,
            (false, false, true) => Plane::Floating,
            (false, false, false) => Plane::Tiled,
            (true, true, _) => Plane::SpecialFullscreen,
            (true, false, true) => Plane::SpecialFloating,
            (true, false, false) => Plane::SpecialTiled,
        }
    }

    /// For a window drawn after `target`. Tiled windows share the screen: only an animation or a rounding makes them
    /// overlap.
    fn covers(&self, target: &Self) -> bool {
        let is_neighbour = self.plane() == target.plane() && !self.floating && self.fullscreen == 0;

        !is_neighbour && self.overlaps(target)
    }

    fn overlaps(&self, other: &Self) -> bool {
        let shares = |start: i32, length: i32, other_start: i32, other_length: i32| {
            start < other_start + other_length && other_start < start + length
        };

        shares(self.at.0, self.size.0, other.at.0, other.size.0)
            && shares(self.at.1, self.size.1, other.at.1, other.size.1)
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
        self.active_workspace == *workspace || self.special_workspace == *workspace
    }
}

impl Workspace {
    fn is_special(&self) -> bool {
        self.name.starts_with("special:")
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    const BESIDE: [i32; 2] = [3800, 40];
    const OVER: [i32; 2] = [3000, 300];

    /// A tiled window of the workspace on show, on the second screen, with what `changes` says instead.
    fn window(id: &str, at: [i32; 2], changes: &Value) -> Value {
        let mut window = json!({
            "at": at, "size": [1200, 700], "workspace": { "name": "1" }, "monitor": 1,
            "class": "brave", "title": "video", "fullscreen": 0, "floating": false, "pinned": false, "mapped": true,
            "hidden": false, "acceptsInput": true, "focusHistoryID": 0, "stableId": id,
        });
        if let (Some(window), Some(changes)) = (window.as_object_mut(), changes.as_object()) {
            window.extend(changes.clone());
        }
        window
    }

    fn target(changes: &Value) -> Value {
        window("target", [2570, 40], changes)
    }

    fn view_of(clients: &[Value], special: &str) -> View {
        let monitors = json!([
            { "id": 0, "name": "DP-1", "x": 0, "y": 0,
              "activeWorkspace": { "name": "2" }, "specialWorkspace": { "name": "" } },
            { "id": 1, "name": "DP-2", "x": 2560, "y": 0,
              "activeWorkspace": { "name": "1" }, "specialWorkspace": { "name": special } },
        ]);
        let answer = format!("{}\n\n{monitors}", json!(clients));
        view(&answer, |client| client.stable_id.as_deref() == Some("target")).expect("a valid answer")
    }

    fn shows(clients: &[Value]) -> bool {
        view_of(clients, "").visible
    }

    #[test]
    fn a_socket_path_that_is_too_long_is_named_as_the_cause() {
        let directory = PathBuf::from("/run").join("x".repeat(120));

        let error = events(&directory).err().map(|error| format!("{error:#}")).unwrap_or_default();

        assert!(error.contains("cannot reach Hyprland at /run/xxx") && error.contains("SUN_LEN"), "{error}");
    }

    #[test]
    fn covers_the_window_from_the_corner_of_its_own_screen() {
        let window = Rect { x: 10, y: 40, width: 1200, height: 700 };

        let placement = view_of(&[target(&json!({}))], "").placement;

        assert_eq!(placement, Some(Placement { output: "DP-2".into(), window: Some(window) }));
    }

    #[test]
    fn covers_the_screen_when_fullscreen() {
        let placement = view_of(&[target(&json!({ "fullscreen": 2 }))], "").placement;

        assert_eq!(placement, Some(Placement { output: "DP-2".into(), window: None }));
    }

    #[test]
    fn stays_when_a_tiled_neighbour_has_the_focus() {
        let unfocused = target(&json!({ "focusHistoryID": 1 }));

        assert!(shows(&[unfocused.clone(), window("panel", BESIDE, &json!({}))]));
        assert!(shows(&[unfocused, window("panel", OVER, &json!({}))]), "tiled windows never cover each other");
    }

    #[test]
    fn hides_when_its_workspace_is_not_on_show() {
        assert!(!shows(&[target(&json!({ "workspace": { "name": "3" } }))]));
        assert!(!shows(&[target(&json!({ "workspace": { "name": "special:notes" } }))]));
    }

    #[test]
    fn hides_as_a_background_tab_or_when_unmapped() {
        assert!(!shows(&[target(&json!({ "acceptsInput": false }))]), "the background tab of a group");
        assert!(!shows(&[target(&json!({ "hidden": true }))]));
        assert!(!shows(&[target(&json!({ "mapped": false }))]));
    }

    #[test]
    fn hides_under_a_fullscreen_or_maximized_window_of_its_workspace() {
        for fullscreen in [1, 2] {
            let covering = window("other", [2560, 0], &json!({ "fullscreen": fullscreen }));

            assert!(!shows(&[covering.clone(), target(&json!({}))]), "fullscreen {fullscreen}");
            assert!(shows(&[covering, target(&json!({ "floating": true }))]), "floating above it");
        }
    }

    #[test]
    fn hides_under_a_floating_window_only_where_they_overlap() {
        for changes in [json!({ "floating": true }), json!({ "floating": true, "pinned": true })] {
            assert!(!shows(&[window("other", OVER, &changes), target(&json!({}))]), "over, {changes}");
            assert!(shows(&[target(&json!({})), window("other", BESIDE, &changes)]), "beside, {changes}");
        }
    }

    #[test]
    fn a_window_that_only_touches_the_edge_does_not_cover() {
        assert!(shows(&[target(&json!({})), window("other", [3770, 40], &json!({ "floating": true }))]));
        assert!(!shows(&[target(&json!({})), window("other", [3769, 40], &json!({ "floating": true }))]));
    }

    #[test]
    fn a_floating_window_that_is_not_on_show_does_not_cover() {
        let elsewhere = json!({ "floating": true, "workspace": { "name": "3" } });
        let below_fullscreen = json!({ "floating": true, "acceptsInput": false });

        assert!(shows(&[target(&json!({})), window("other", OVER, &elsewhere)]));
        assert!(shows(&[target(&json!({ "fullscreen": 2 })), window("other", OVER, &below_fullscreen)]));
    }

    #[test]
    fn a_floating_window_that_sticks_out_of_the_other_screen_covers() {
        let astride = json!({ "floating": true, "monitor": 0, "workspace": { "name": "2" } });

        assert!(!shows(&[target(&json!({})), window("other", [2000, 40], &astride)]));
    }

    #[test]
    fn an_open_special_workspace_covers_where_its_windows_are() {
        let special = json!({ "workspace": { "name": "special:notes" } });
        let clients = |at| [window("notes", at, &special), target(&json!({ "floating": true }))];

        assert!(!view_of(&clients(OVER), "special:notes").visible);
        assert!(view_of(&clients(BESIDE), "special:notes").visible);
        assert!(view_of(&clients(OVER), "").visible, "closed");
    }

    #[test]
    fn a_target_in_the_open_special_workspace_shows_above_the_others() {
        let clients = [
            target(&json!({ "workspace": { "name": "special:notes" } })),
            window("other", OVER, &json!({ "floating": true })),
        ];

        assert!(view_of(&clients, "special:notes").visible);
    }

    #[test]
    fn a_fullscreen_target_ignores_the_focus_elsewhere_but_not_a_window_above_it() {
        let fullscreen =
            target(&json!({ "at": [2560, 0], "size": [2560, 1440], "fullscreen": 2, "focusHistoryID": 1 }));
        let other_screen = window("other", [0, 0], &json!({ "monitor": 0, "workspace": { "name": "2" } }));
        let above = window("other", OVER, &json!({ "floating": true }));

        assert!(shows(&[fullscreen.clone(), other_screen]));
        assert!(!shows(&[above, fullscreen]));
    }

    #[test]
    fn the_last_of_two_floating_windows_is_the_one_in_front() {
        let floating = json!({ "floating": true });
        let other = window("other", OVER, &floating);

        assert!(shows(&[other.clone(), target(&floating)]));
        assert!(!shows(&[target(&floating), other]));
    }

    #[test]
    fn a_pinned_window_is_in_front_of_any_other() {
        let pinned = json!({ "floating": true, "pinned": true });

        assert!(shows(&[target(&pinned), window("other", OVER, &json!({ "floating": true }))]));
        assert!(!shows(&[window("other", OVER, &pinned), target(&json!({ "floating": true }))]));
    }

    #[test]
    fn keeps_looking_only_while_a_silent_move_can_change_the_answer() {
        let fullscreen = json!({ "fullscreen": 2 });
        let above = window("other", OVER, &json!({ "floating": true }));

        assert!(view_of(&[target(&json!({})), above.clone()], "").can_change_silently, "covered, may be uncovered");
        assert!(view_of(&[target(&fullscreen), above], "").can_change_silently);
        assert!(!view_of(&[target(&fullscreen)], "").can_change_silently);
        assert!(!view_of(&[target(&json!({ "workspace": { "name": "3" } }))], "").can_change_silently);
    }
}
