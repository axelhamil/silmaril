//! niri does not tell where its tiled windows are, and its images hold the shadow and the menus of the window without
//! telling where the window starts: only a fullscreen window can be covered to the pixel.

use std::cell::RefCell;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::os::fd::{AsFd, BorrowedFd};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;

use anyhow::Context;
use serde::Deserialize;
use serde::de::DeserializeOwned;

use super::read_all;
use crate::domain::view::{Found, Placement, View};
use crate::infrastructure::linux::contracts::{Compositor, Source};
use crate::infrastructure::linux::mutter;
use crate::infrastructure::linux::wayland::Link;

pub struct Niri {
    requests: RefCell<BufReader<UnixStream>>,
    events: UnixStream,
}

#[derive(Deserialize)]
struct Window {
    id: u64,
    title: Option<String>,
    app_id: Option<String>,
    pid: Option<i32>,
    workspace_id: Option<u64>,
    is_focused: bool,
    layout: Layout,
}

#[derive(Deserialize)]
struct Layout {
    window_size: (u32, u32),
}

#[derive(Deserialize)]
struct Workspace {
    id: u64,
    output: Option<String>,
    is_active: bool,
    active_window_id: Option<u64>,
}

#[derive(Deserialize)]
struct Output {
    logical: Option<LogicalOutput>,
}

#[derive(Deserialize)]
struct LogicalOutput {
    width: u32,
    height: u32,
}

#[derive(Deserialize)]
struct Overview {
    is_open: bool,
}

struct Desk {
    windows: Vec<Window>,
    workspaces: Vec<Workspace>,
    outputs: HashMap<String, Output>,
    overview: Overview,
}

impl Niri {
    /// `None` when the compositor is not niri, an error when it is but cannot be used.
    pub fn connect(wayland: &Link) -> anyhow::Result<Option<Self>> {
        let Some(socket) = std::env::var_os("NIRI_SOCKET").map(PathBuf::from) else { return Ok(None) };
        let reach =
            || UnixStream::connect(&socket).with_context(|| format!("cannot reach niri at {}", socket.display()));

        let mut events = reach()?;
        events.write_all(b"\"EventStream\"\n")?;
        events.set_nonblocking(true)?;
        let niri = Self { requests: RefCell::new(BufReader::new(reach()?)), events };

        if !niri.has_the_windows_of(wayland)? {
            return Ok(None);
        }
        mutter::check()?;
        Ok(Some(niri))
    }

    /// A desktop started inside niri inherits the address of its socket.
    fn has_the_windows_of(&self, wayland: &Link) -> anyhow::Result<bool> {
        let listed = wayland.borrow().state.windows();
        let known = self.windows()?;
        let is_known =
            |window: &Found| known.iter().any(|known| known.app == window.app && known.title == window.title);

        Ok(listed.is_empty() || listed.iter().any(is_known))
    }

    fn ask<T: DeserializeOwned>(&self, what: &str) -> anyhow::Result<T> {
        let mut socket = self.requests.borrow_mut();
        socket.get_mut().write_all(format!("\"{what}\"\n").as_bytes())?;

        let mut answer = String::new();
        socket.read_line(&mut answer)?;
        let mut answer: Result<HashMap<String, serde_json::Value>, String> = serde_json::from_str(&answer)?;
        let content = match &mut answer {
            Ok(content) => content.remove(what).context("unexpected answer from niri")?,
            Err(error) => anyhow::bail!("niri answers: {error}"),
        };
        Ok(serde_json::from_value(content)?)
    }
}

impl Compositor for Niri {
    fn name(&self) -> &'static str {
        "niri"
    }

    fn limit(&self) -> Option<&'static str> {
        Some("niri does not tell where its windows are: the effect only shows over a fullscreen window.")
    }

    fn windows(&self) -> anyhow::Result<Vec<Found>> {
        Ok(self.ask::<Vec<Window>>("Windows")?.iter().map(Window::found).collect())
    }

    fn focused(&self) -> anyhow::Result<Option<Found>> {
        Ok(self.ask::<Vec<Window>>("Windows")?.iter().find(|window| window.is_focused).map(Window::found))
    }

    fn process(&self, window: &Found) -> Option<u32> {
        let windows = self.ask::<Vec<Window>>("Windows").ok()?;
        let pid = windows.iter().find(|candidate| candidate.found().id == window.id)?.pid?;
        u32::try_from(pid).ok()
    }

    fn source(&self, window: &Found) -> anyhow::Result<Box<dyn Source>> {
        Ok(Box::new(mutter::record(window.id.parse()?)?))
    }

    fn events(&self) -> Option<BorrowedFd<'_>> {
        Some(self.events.as_fd())
    }

    fn drain(&mut self) -> bool {
        !read_all(&mut self.events).is_empty()
    }

    fn view(&self, window: &Found) -> anyhow::Result<View> {
        let desk = Desk {
            windows: self.ask("Windows")?,
            workspaces: self.ask("Workspaces")?,
            outputs: self.ask("Outputs")?,
            overview: self.ask("OverviewState")?,
        };
        Ok(desk.view(window.id.parse()?).unwrap_or(View::HIDDEN))
    }
}

impl Window {
    fn found(&self) -> Found {
        Found {
            id: self.id.to_string(),
            app: self.app_id.clone().unwrap_or_default(),
            title: self.title.clone().unwrap_or_default(),
        }
    }
}

impl Desk {
    /// `None` without a workspace or a screen.
    fn view(&self, target: u64) -> Option<View> {
        let target = self.windows.iter().find(|window| window.id == target)?;
        let workspace = self.workspaces.iter().find(|workspace| Some(workspace.id) == target.workspace_id)?;
        let name = workspace.output.clone()?;
        let screen = self.outputs.get(&name)?.logical.as_ref()?;

        let is_fullscreen = target.layout.window_size == (screen.width, screen.height);
        // Focusing another column scrolls it away.
        let is_in_front = workspace.active_window_id == Some(target.id);

        Some(View {
            visible: workspace.is_active && !self.overview.is_open && is_fullscreen && is_in_front,
            placement: Some(Placement { output: name, window: None }),
            can_change_silently: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A window that fills its screen, focused on the workspace on show.
    fn fullscreen() -> Desk {
        let layout = Layout { window_size: (1920, 1080) };
        let screen = LogicalOutput { width: 1920, height: 1080 };

        Desk {
            windows: vec![Window {
                id: 1,
                title: None,
                app_id: None,
                pid: None,
                workspace_id: Some(7),
                is_focused: true,
                layout,
            }],
            workspaces: vec![Workspace {
                id: 7,
                output: Some("DP-1".into()),
                is_active: true,
                active_window_id: Some(1),
            }],
            outputs: HashMap::from([("DP-1".into(), Output { logical: Some(screen) })]),
            overview: Overview { is_open: false },
        }
    }

    fn shows(change: impl Fn(&mut Desk)) -> bool {
        let mut desk = fullscreen();
        change(&mut desk);
        desk.view(1).expect("a view").visible
    }

    #[test]
    fn shows_only_over_a_fullscreen_window_that_is_in_front() {
        assert!(shows(|_| {}));

        assert!(!shows(|desk| desk.windows[0].layout.window_size = (900, 1000)));
        assert!(!shows(|desk| desk.workspaces[0].active_window_id = Some(2)), "another column");
        assert!(!shows(|desk| desk.workspaces[0].is_active = false));
        assert!(!shows(|desk| desk.overview.is_open = true));
    }
}
