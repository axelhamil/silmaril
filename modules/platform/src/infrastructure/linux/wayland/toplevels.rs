//! The windows, as the two protocols that list them tell them.

use wayland_client::protocol::wl_output::WlOutput;
use wayland_client::{Connection, Dispatch, QueueHandle, event_created_child};
use wayland_protocols::ext::foreign_toplevel_list::v1::client::{
    ext_foreign_toplevel_handle_v1::{self, ExtForeignToplevelHandleV1},
    ext_foreign_toplevel_list_v1::{self, ExtForeignToplevelListV1},
};
use wayland_protocols::ext::image_capture_source::v1::client::ext_foreign_toplevel_image_capture_source_manager_v1::ExtForeignToplevelImageCaptureSourceManagerV1;
use wayland_protocols::ext::image_copy_capture::v1::client::ext_image_copy_capture_manager_v1::ExtImageCopyCaptureManagerV1;
use wayland_protocols_wlr::foreign_toplevel::v1::client::{
    zwlr_foreign_toplevel_handle_v1::{self, ZwlrForeignToplevelHandleV1},
    zwlr_foreign_toplevel_manager_v1::{self, ZwlrForeignToplevelManagerV1},
};

use super::{State, Wayland, words};
use crate::infrastructure::linux::ports::Found;

#[derive(Clone, Debug)]
pub struct Toplevel {
    pub handle: ExtForeignToplevelHandleV1,
    pub identifier: String,
    pub app: String,
    pub title: String,
}

/// A window as seen by wlr-foreign-toplevel-management, the only generic protocol that tells its state.
pub struct ManagedToplevel {
    pub handle: ZwlrForeignToplevelHandleV1,
    pub app: String,
    pub title: String,
    pub activated: bool,
    pub fullscreen: bool,
    pub minimized: bool,
    pub output: Option<WlOutput>,
}

impl Wayland {
    /// Fills the list of the windows that can be captured one by one. False when the compositor has no such thing.
    pub fn list_windows(&mut self) -> bool {
        let list: Result<ExtForeignToplevelListV1, _> = self.bind(1);
        let can_capture = self.offers::<ExtForeignToplevelImageCaptureSourceManagerV1>()
            && self.offers::<ExtImageCopyCaptureManagerV1>();

        list.is_ok() && can_capture && self.roundtrip().is_ok() && self.roundtrip().is_ok()
    }
}

impl State {
    pub fn windows(&self) -> Vec<Found> {
        self.toplevels.iter().map(Toplevel::found).collect()
    }

    fn managed(&mut self, handle: &ZwlrForeignToplevelHandleV1) -> Option<&mut ManagedToplevel> {
        self.managed.iter_mut().find(|toplevel| toplevel.handle == *handle)
    }
}

impl Toplevel {
    fn found(&self) -> Found {
        Found { id: self.identifier.clone(), app: self.app.clone(), title: self.title.clone() }
    }
}

impl Dispatch<ExtForeignToplevelListV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &ExtForeignToplevelListV1,
        event: ext_foreign_toplevel_list_v1::Event,
        _: &(),
        _: &Connection,
        queue: &QueueHandle<Self>,
    ) {
        if let ext_foreign_toplevel_list_v1::Event::Toplevel { toplevel } = event {
            state.cosmic.listed(&toplevel, queue);
            state.toplevels.push(Toplevel {
                handle: toplevel,
                identifier: String::new(),
                app: String::new(),
                title: String::new(),
            });
        }
    }

    event_created_child!(State, ExtForeignToplevelListV1, [
        ext_foreign_toplevel_list_v1::EVT_TOPLEVEL_OPCODE => (ExtForeignToplevelHandleV1, ()),
    ]);
}

impl Dispatch<ExtForeignToplevelHandleV1, ()> for State {
    fn event(
        state: &mut Self,
        handle: &ExtForeignToplevelHandleV1,
        event: ext_foreign_toplevel_handle_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use ext_foreign_toplevel_handle_v1::Event;

        let Some(index) = state.toplevels.iter().position(|toplevel| toplevel.handle == *handle) else { return };
        let toplevel = &mut state.toplevels[index];

        match event {
            Event::Identifier { identifier } => toplevel.identifier = identifier,
            Event::AppId { app_id } => toplevel.app = app_id,
            Event::Title { title } => toplevel.title = title,
            Event::Closed => {
                state.toplevels.remove(index);
                state.cosmic.unlisted(handle);
                handle.destroy();
            }
            _ => {}
        }
    }
}

impl Dispatch<ZwlrForeignToplevelManagerV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &ZwlrForeignToplevelManagerV1,
        event: zwlr_foreign_toplevel_manager_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zwlr_foreign_toplevel_manager_v1::Event::Toplevel { toplevel } = event {
            state.managed.push(ManagedToplevel {
                handle: toplevel,
                app: String::new(),
                title: String::new(),
                activated: false,
                fullscreen: false,
                minimized: false,
                output: None,
            });
        }
    }

    event_created_child!(State, ZwlrForeignToplevelManagerV1, [
        zwlr_foreign_toplevel_manager_v1::EVT_TOPLEVEL_OPCODE => (ZwlrForeignToplevelHandleV1, ()),
    ]);
}

impl Dispatch<ZwlrForeignToplevelHandleV1, ()> for State {
    fn event(
        state: &mut Self,
        handle: &ZwlrForeignToplevelHandleV1,
        event: zwlr_foreign_toplevel_handle_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use zwlr_foreign_toplevel_handle_v1::{Event, State as Flag};

        if matches!(event, Event::Closed) {
            state.managed.retain(|toplevel| toplevel.handle != *handle);
            handle.destroy();
            return;
        }
        let Some(toplevel) = state.managed(handle) else { return };

        match event {
            Event::AppId { app_id } => toplevel.app = app_id,
            Event::Title { title } => toplevel.title = title,
            Event::OutputEnter { output } => toplevel.output = Some(output),
            Event::OutputLeave { output } if toplevel.output.as_ref() == Some(&output) => toplevel.output = None,
            Event::State { state: flags } => {
                let has = |flag: Flag| words(&flags).any(|word| word == flag as u32);
                toplevel.activated = has(Flag::Activated);
                toplevel.fullscreen = has(Flag::Fullscreen);
                toplevel.minimized = has(Flag::Minimized);
            }
            _ => {}
        }
    }
}
