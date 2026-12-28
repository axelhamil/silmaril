//! The extension of COSMIC that tells where the windows are, and the workspaces they are on.

use std::time::{Duration, Instant};

use wayland_client::protocol::wl_output::WlOutput;
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, delegate_noop, event_created_child};
use wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1;
use wayland_protocols::ext::workspace::v1::client::{
    ext_workspace_group_handle_v1::ExtWorkspaceGroupHandleV1,
    ext_workspace_handle_v1::{self, ExtWorkspaceHandleV1},
    ext_workspace_manager_v1::{self, ExtWorkspaceManagerV1},
};

use self::protocol::zcosmic_toplevel_handle_v1::{self, ZcosmicToplevelHandleV1};
use self::protocol::zcosmic_toplevel_info_v1::ZcosmicToplevelInfoV1;
use super::{State, Wayland, words};
use crate::infrastructure::linux::ports::Rect;

/// Where the geometry comes with the workspaces of `ext-workspace-v1`.
const VERSION: u32 = 3;

const PATIENCE: Duration = Duration::from_millis(500);

mod protocol {
    use wayland_client::{self, protocol::*};
    use wayland_protocols::ext::foreign_toplevel_list::v1::client::*;
    use wayland_protocols::ext::workspace::v1::client::*;

    mod interfaces {
        use wayland_client::backend as wayland_backend;
        use wayland_client::protocol::__interfaces::*;
        use wayland_protocols::ext::foreign_toplevel_list::v1::client::__interfaces::*;
        use wayland_protocols::ext::workspace::v1::client::__interfaces::*;
        wayland_scanner::generate_interfaces!("protocols/cosmic-toplevel-info-unstable-v1.xml");
    }
    use self::interfaces::*;

    wayland_scanner::generate_client_code!("protocols/cosmic-toplevel-info-unstable-v1.xml");
}

#[derive(Default)]
pub struct CosmicState {
    info: Option<ZcosmicToplevelInfoV1>,
    pub windows: Vec<CosmicWindow>,
    workspaces: Vec<Workspace>,
    activations: u64,
}

pub struct CosmicWindow {
    handle: ZcosmicToplevelHandleV1,
    listed: ExtForeignToplevelHandleV1,
    /// On each screen it touches, from the top left corner of that screen.
    pub places: Vec<(WlOutput, Rect)>,
    pub is_minimized: bool,
    pub is_activated: bool,
    is_sticky: bool,
    /// The last one to take the focus has the highest.
    pub activated_at: u64,
    workspaces: Vec<ExtWorkspaceHandleV1>,
}

struct Workspace {
    handle: ExtWorkspaceHandleV1,
    is_active: bool,
}

impl Wayland {
    /// Starts following the windows. False when the compositor does not tell their place.
    pub fn follow_with_cosmic(&mut self) -> anyhow::Result<bool> {
        let info: Result<ZcosmicToplevelInfoV1, _> = self.bind(VERSION);
        let Ok(info) = info else { return Ok(false) };
        if info.version() < VERSION {
            return Ok(false);
        }
        let _workspaces: ExtWorkspaceManagerV1 = self.require(1)?;

        for toplevel in &self.state.toplevels {
            info.get_cosmic_toplevel(&toplevel.handle, &self.handle, toplevel.handle.clone());
        }
        self.state.cosmic.info = Some(info);
        self.roundtrip()?;
        self.wait_for_the_places()?;
        Ok(true)
    }

    /// COSMIC tells them on its own time, after it has answered the requests.
    fn wait_for_the_places(&mut self) -> anyhow::Result<()> {
        let deadline = Instant::now() + PATIENCE;

        while self.state.cosmic.windows.len() < self.state.toplevels.len() && Instant::now() < deadline {
            self.wait(&[], PATIENCE / 10)?;
        }
        Ok(())
    }
}

impl CosmicState {
    pub fn window(&self, listed: &ExtForeignToplevelHandleV1) -> Option<&CosmicWindow> {
        self.windows.iter().find(|window| window.listed == *listed)
    }

    pub fn is_on_show(&self, window: &CosmicWindow) -> bool {
        let is_active = |handle: &ExtWorkspaceHandleV1| {
            self.workspaces.iter().any(|workspace| workspace.handle == *handle && workspace.is_active)
        };
        let is_on_workspace =
            window.is_sticky || window.workspaces.is_empty() || window.workspaces.iter().any(is_active);

        is_on_workspace && !window.is_minimized
    }

    pub(super) fn listed(&self, listed: &ExtForeignToplevelHandleV1, handle: &QueueHandle<State>) {
        if let Some(info) = &self.info {
            info.get_cosmic_toplevel(listed, handle, listed.clone());
        }
    }

    pub(super) fn unlisted(&mut self, listed: &ExtForeignToplevelHandleV1) {
        self.windows.retain(|window| {
            let is_gone = window.listed == *listed;
            if is_gone {
                window.handle.destroy();
            }
            !is_gone
        });
    }
}

delegate_noop!(State: ignore ZcosmicToplevelInfoV1);
delegate_noop!(State: ignore ExtWorkspaceGroupHandleV1);

impl Dispatch<ZcosmicToplevelHandleV1, ExtForeignToplevelHandleV1> for State {
    fn event(
        state: &mut Self,
        handle: &ZcosmicToplevelHandleV1,
        event: zcosmic_toplevel_handle_v1::Event,
        listed: &ExtForeignToplevelHandleV1,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use zcosmic_toplevel_handle_v1::{Event, State as Flag};

        let CosmicState { windows, activations, .. } = &mut state.cosmic;
        let index = windows.iter().position(|window| window.handle == *handle).unwrap_or_else(|| {
            windows.push(CosmicWindow {
                handle: handle.clone(),
                listed: listed.clone(),
                places: Vec::new(),
                is_minimized: false,
                is_activated: false,
                is_sticky: false,
                activated_at: 0,
                workspaces: Vec::new(),
            });
            windows.len() - 1
        });
        let window = &mut windows[index];

        match event {
            Event::OutputLeave { output } => window.places.retain(|(place, _)| *place != output),
            Event::Geometry { output, x, y, width, height } => {
                let rect = Rect { x, y, width: width.max(1).unsigned_abs(), height: height.max(1).unsigned_abs() };
                window.places.retain(|(place, _)| *place != output);
                window.places.push((output, rect));
            }
            Event::ExtWorkspaceEnter { workspace } => window.workspaces.push(workspace),
            Event::ExtWorkspaceLeave { workspace } => window.workspaces.retain(|other| *other != workspace),
            Event::State { state: flags } => {
                let has = |flag: Flag| words(&flags).any(|word| word == flag as u32);
                let takes_the_focus = has(Flag::Activated) && !window.is_activated;

                window.is_activated = has(Flag::Activated);
                window.is_minimized = has(Flag::Minimized);
                window.is_sticky = has(Flag::Sticky);
                if takes_the_focus {
                    *activations += 1;
                    window.activated_at = *activations;
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<ExtWorkspaceManagerV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &ExtWorkspaceManagerV1,
        event: ext_workspace_manager_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let ext_workspace_manager_v1::Event::Workspace { workspace } = event {
            state.cosmic.workspaces.push(Workspace { handle: workspace, is_active: false });
        }
    }

    event_created_child!(State, ExtWorkspaceManagerV1, [
        ext_workspace_manager_v1::EVT_WORKSPACE_GROUP_OPCODE => (ExtWorkspaceGroupHandleV1, ()),
        ext_workspace_manager_v1::EVT_WORKSPACE_OPCODE => (ExtWorkspaceHandleV1, ()),
    ]);
}

impl Dispatch<ExtWorkspaceHandleV1, ()> for State {
    fn event(
        state: &mut Self,
        handle: &ExtWorkspaceHandleV1,
        event: ext_workspace_handle_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use ext_workspace_handle_v1::{Event, State as Flag};

        let workspaces = &mut state.cosmic.workspaces;
        match event {
            Event::State { state: flags } => {
                let is_active = flags.into_result().is_ok_and(|flags| flags.contains(Flag::Active));
                if let Some(workspace) = workspaces.iter_mut().find(|workspace| workspace.handle == *handle) {
                    workspace.is_active = is_active;
                }
            }
            Event::Removed => {
                workspaces.retain(|workspace| workspace.handle != *handle);
                handle.destroy();
            }
            _ => {}
        }
    }
}
