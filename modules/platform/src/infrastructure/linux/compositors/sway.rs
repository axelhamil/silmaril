//! Sway tells where the windows are through its i3 socket.

use std::io::{Read, Write};
use std::os::fd::{AsFd, BorrowedFd};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};

use anyhow::{Context, ensure};
use serde::Deserialize;

use super::read_all;
use crate::domain::view::{Found, Placement, Rect, View};
use crate::infrastructure::linux::contracts::{Compositor, Source};
use crate::infrastructure::linux::wayland::{Link, ToplevelSource};

const MAGIC: &[u8; 6] = b"i3-ipc";
const SUBSCRIBE: u32 = 2;
const GET_TREE: u32 = 4;

pub struct Sway {
    wayland: Link,
    socket: PathBuf,
    events: UnixStream,
}

/// An output, a workspace, a container or a window.
#[derive(Deserialize)]
struct Node {
    #[serde(rename = "type")]
    kind: String,
    name: Option<String>,
    rect: Rect,
    /// Relative to `rect`, without the borders and the title.
    window_rect: Option<Rect>,
    foreign_toplevel_identifier: Option<String>,
    #[serde(default)]
    pid: i64,
    #[serde(default)]
    focused: bool,
    /// False behind a tab, a fullscreen window or on a workspace that is not on show.
    #[serde(default)]
    visible: bool,
    #[serde(default)]
    fullscreen_mode: u8,
    #[serde(default)]
    nodes: Vec<Node>,
    #[serde(default)]
    floating_nodes: Vec<Node>,
}

/// What Sway draws from back to front. Inside a plane, the last window of the tree is in front.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Plane {
    Tiled,
    Floating,
    Fullscreen,
    /// Only the dialogs of the fullscreen window.
    AboveFullscreen,
}

struct Window<'a> {
    node: &'a Node,
    output: &'a Node,
    area: Rect,
    plane: Plane,
}

impl Sway {
    /// `None` when the compositor is not Sway, an error when it is but cannot be reached.
    pub fn connect(wayland: &Link) -> anyhow::Result<Option<Self>> {
        let Some(socket) = std::env::var_os("SWAYSOCK").map(PathBuf::from) else { return Ok(None) };

        let mut events = reach(&socket)?;
        ask(&mut events, SUBSCRIBE, r#"["window","workspace","output"]"#)?;
        events.set_nonblocking(true)?;

        Ok(Some(Self { wayland: wayland.clone(), socket, events }))
    }

    fn tree(&self) -> anyhow::Result<Node> {
        let answer = ask(&mut reach(&self.socket)?, GET_TREE, "")?;
        serde_json::from_slice(&answer).context("unexpected answer from Sway")
    }
}

impl Compositor for Sway {
    fn name(&self) -> &'static str {
        "Sway"
    }

    fn windows(&self) -> anyhow::Result<Vec<Found>> {
        Ok(self.wayland.borrow().state.windows())
    }

    fn focused(&self) -> anyhow::Result<Option<Found>> {
        let tree = self.tree()?;
        let focused = windows(&tree).into_iter().find(|window| window.node.focused);
        let identifier = focused.and_then(|window| window.node.foreign_toplevel_identifier.clone());

        Ok(self.windows()?.into_iter().find(|window| Some(&window.id) == identifier.as_ref()))
    }

    fn process(&self, window: &Found) -> Option<u32> {
        let tree = self.tree().ok()?;
        let found = windows(&tree).into_iter().find(|candidate| candidate.is(&window.id))?;
        u32::try_from(found.node.pid).ok()
    }

    fn source(&self, window: &Found) -> anyhow::Result<Box<dyn Source>> {
        Ok(Box::new(ToplevelSource::new(&self.wayland, window)?))
    }

    fn events(&self) -> Option<BorrowedFd<'_>> {
        Some(self.events.as_fd())
    }

    fn drain(&mut self) -> bool {
        !read_all(&mut self.events).is_empty()
    }

    fn view(&self, window: &Found) -> anyhow::Result<View> {
        Ok(view(&self.tree()?, &window.id))
    }
}

fn reach(socket: &Path) -> anyhow::Result<UnixStream> {
    UnixStream::connect(socket).with_context(|| format!("cannot reach Sway at {}", socket.display()))
}

fn ask(socket: &mut UnixStream, kind: u32, payload: &str) -> anyhow::Result<Vec<u8>> {
    let length = u32::try_from(payload.len())?;
    let request = [MAGIC, &length.to_ne_bytes()[..], &kind.to_ne_bytes()[..], payload.as_bytes()].concat();
    socket.write_all(&request)?;

    let mut magic = [0; MAGIC.len()];
    let mut length = [0; 4];
    let mut kind = [0; 4];
    socket.read_exact(&mut magic)?;
    ensure!(magic == *MAGIC, "unexpected answer from Sway");
    socket.read_exact(&mut length)?;
    socket.read_exact(&mut kind)?;

    let mut answer = Vec::new();
    socket.take(u32::from_ne_bytes(length).into()).read_to_end(&mut answer)?;
    Ok(answer)
}

/// Every window, with the last one in front inside a plane.
fn windows(tree: &Node) -> Vec<Window<'_>> {
    let mut found = Vec::new();

    for output in &tree.nodes {
        for workspace in &output.nodes {
            let plane = if workspace.has_fullscreen() { Plane::AboveFullscreen } else { Plane::Floating };

            workspace.nodes.iter().for_each(|node| node.collect(output, Plane::Tiled, &mut found));
            workspace.floating_nodes.iter().for_each(|node| node.collect(output, plane, &mut found));
        }
    }
    found
}

fn view(tree: &Node, identifier: &str) -> View {
    let windows = windows(tree);
    let Some(index) = windows.iter().position(|window| window.is(identifier)) else { return View::HIDDEN };
    let target = &windows[index];

    let depth = (target.plane, index);
    let mut above =
        windows.iter().enumerate().filter(|(index, window)| (window.plane, *index) > depth && window.node.visible);
    let is_alone = above.clone().next().is_none();
    let is_covered = above.any(|(_, window)| window.covers(target));

    View {
        visible: target.node.visible && !is_covered,
        placement: Some(target.placement()),
        can_change_silently: target.node.visible && (target.plane != Plane::Fullscreen || !is_alone),
    }
}

impl Node {
    fn has_fullscreen(&self) -> bool {
        let is_fullscreen = self.kind != "workspace" && self.fullscreen_mode > 0;
        is_fullscreen || self.nodes.iter().chain(&self.floating_nodes).any(Self::has_fullscreen)
    }

    fn collect<'a>(&'a self, output: &'a Self, plane: Plane, found: &mut Vec<Window<'a>>) {
        let plane = if self.fullscreen_mode > 0 { Plane::Fullscreen } else { plane };

        if let Some(inside) = self.window_rect.filter(|_| self.nodes.is_empty()) {
            let area = Rect { x: self.rect.x + inside.x, y: self.rect.y + inside.y, ..inside };
            found.push(Window { node: self, output, area, plane });
        }
        self.nodes.iter().for_each(|node| node.collect(output, plane, found));
    }
}

impl Window<'_> {
    fn is(&self, identifier: &str) -> bool {
        self.node.foreign_toplevel_identifier.as_deref() == Some(identifier)
    }

    /// For a window drawn after `target`. Tiled windows share the screen.
    fn covers(&self, target: &Self) -> bool {
        self.plane != Plane::Tiled && self.node.rect.overlaps(&target.area)
    }

    fn placement(&self) -> Placement {
        let screen = self.output.rect;
        let inside = Rect { x: self.area.x - screen.x, y: self.area.y - screen.y, ..self.area };

        Placement {
            output: self.output.name.clone().unwrap_or_default(),
            window: (self.area != screen).then_some(inside),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    const SCREEN: [i32; 4] = [2560, 0, 1920, 1080];

    fn rect([x, y, width, height]: [i32; 4]) -> Value {
        json!({ "x": x, "y": y, "width": width, "height": height })
    }

    /// With a border of 2 and a title of 20.
    fn window(id: &str, area: [i32; 4], changes: &Value) -> Value {
        let mut window = json!({
            "type": "con", "name": id, "rect": rect(area),
            "window_rect": rect([2, 20, area[2] - 4, area[3] - 22]),
            "foreign_toplevel_identifier": id, "visible": true, "fullscreen_mode": 0,
        });
        if let (Some(window), Some(changes)) = (window.as_object_mut(), changes.as_object()) {
            window.extend(changes.clone());
        }
        window
    }

    fn view_of(tiled: &Value, floating: &Value) -> View {
        let tree = json!({ "type": "root", "name": "root", "rect": rect([0, 0, 4480, 1440]), "nodes": [
            { "type": "output", "name": "DP-2", "rect": rect(SCREEN), "nodes": [
                { "type": "workspace", "name": "1", "rect": rect(SCREEN), "fullscreen_mode": 1,
                  "nodes": tiled, "floating_nodes": floating },
            ] },
        ] });
        let tree: Node = serde_json::from_value(tree).expect("a valid tree");
        view(&tree, "target")
    }

    #[test]
    fn covers_the_window_without_its_borders_from_the_corner_of_its_own_screen() {
        let nested = json!({ "type": "con", "name": null, "rect": rect(SCREEN),
                             "nodes": [window("target", [3000, 40, 800, 600], &json!({}))] });

        let placement = view_of(&json!([nested]), &json!([])).placement;

        let inside = Rect { x: 442, y: 60, width: 796, height: 578 };
        assert_eq!(placement, Some(Placement { output: "DP-2".into(), window: Some(inside) }));
    }

    #[test]
    fn covers_the_screen_when_fullscreen() {
        let whole = json!({ "fullscreen_mode": 1, "window_rect": rect([0, 0, 1920, 1080]) });

        let view = view_of(&json!([window("target", SCREEN, &whole)]), &json!([]));

        assert!(view.visible && !view.can_change_silently);
        assert_eq!(view.placement, Some(Placement { output: "DP-2".into(), window: None }));
    }

    #[test]
    fn hides_behind_a_tab_or_on_another_workspace() {
        let hidden = window("target", [3000, 40, 800, 600], &json!({ "visible": false }));

        assert!(!view_of(&json!([hidden]), &json!([])).visible);
    }

    #[test]
    fn hides_under_a_floating_window_only_where_they_overlap() {
        let target = window("target", [2560, 0, 960, 1080], &json!({}));
        let shows = |area, changes| view_of(&json!([target]), &json!([window("other", area, &changes)])).visible;

        assert!(!shows([3000, 40, 800, 600], json!({})), "over");
        assert!(shows([3520, 40, 800, 600], json!({})), "beside");
        assert!(shows([3000, 40, 800, 600], json!({ "visible": false })), "not on show");
    }

    #[test]
    fn the_last_of_two_floating_windows_is_the_one_in_front() {
        let target = window("target", [2600, 0, 960, 900], &json!({}));
        let other = window("other", [3000, 40, 800, 600], &json!({}));

        assert!(view_of(&json!([]), &json!([other, target])).visible);
        assert!(!view_of(&json!([]), &json!([target, other])).visible);
    }

    #[test]
    fn a_dialog_covers_its_fullscreen_window() {
        let whole = json!({ "fullscreen_mode": 1, "window_rect": rect([0, 0, 1920, 1080]) });
        let dialog = window("dialog", [3000, 40, 800, 600], &json!({}));

        assert!(!view_of(&json!([window("target", SCREEN, &whole)]), &json!([dialog])).visible);
    }
}
