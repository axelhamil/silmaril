//! An ordinary window for the result, on the desktops that let nobody draw over another window.
//!
//! The picture is a surface of its own inside a black one, so that it keeps its proportions whatever the size of the
//! window. The window has no frame: it is dragged from anywhere, resized from its edges, and a double click or F makes it
//! fullscreen.

use std::os::fd::AsFd;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Context;
use rustix::fs::{MemfdFlags, ftruncate, memfd_create};
use wayland_client::protocol::{
    wl_buffer::WlBuffer,
    wl_compositor::WlCompositor,
    wl_keyboard::{self, WlKeyboard},
    wl_pointer::{self, WlPointer},
    wl_seat::{self, WlSeat},
    wl_shm::{Format, WlShm},
    wl_subcompositor::WlSubcompositor,
    wl_subsurface::WlSubsurface,
    wl_surface::WlSurface,
};
use wayland_client::{Connection, Dispatch, QueueHandle, WEnum, delegate_noop};
use wayland_protocols::wp::fractional_scale::v1::client::{
    wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1, wp_fractional_scale_v1::WpFractionalScaleV1,
};
use wayland_protocols::wp::viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter};
use wayland_protocols::xdg::decoration::zv1::client::{
    zxdg_decoration_manager_v1::ZxdgDecorationManagerV1,
    zxdg_toplevel_decoration_v1::{Mode, ZxdgToplevelDecorationV1},
};
use wayland_protocols::xdg::shell::client::{
    xdg_surface::{self, XdgSurface},
    xdg_toplevel::{self, ResizeEdge, XdgToplevel},
    xdg_wm_base::{self, XdgWmBase},
};

use super::canvas::Canvas;
use super::{Link, State, Wayland, to_physical, words};
use crate::domain::view::Placement;
use crate::infrastructure::linux::contracts::Screen;

const APP: &str = "silmaril";
const TITLE: &str = "Silmaril, enhanced video";
const FIRST_SIZE: (u32, u32) = (1280, 720);
/// Logical pixels from an edge where a drag resizes.
const EDGE: f64 = 12.0;
const DOUBLE_CLICK: Duration = Duration::from_millis(400);

const LEFT_BUTTON: u32 = 0x110;
/// The place of a key on the keyboard, which no layout changes.
const ESCAPE_KEY: u32 = 1;
const F_KEY: u32 = 33;
const F11_KEY: u32 = 87;

#[derive(Default)]
pub struct WindowState {
    toplevel: Option<XdgToplevel>,
    /// The size to take, once `ready` says so.
    asked: (u32, u32),
    ready: Option<u32>,
    size: (u32, u32),
    is_fullscreen: bool,
    is_closed: bool,
    pointer: (f64, f64),
    pressed_at: Option<Instant>,
}

pub struct PictureWindow {
    wayland: Link,
    toplevel: XdgToplevel,
    decoration: Option<ZxdgToplevelDecorationV1>,
    role: XdgSurface,
    fractional: Option<WpFractionalScaleV1>,
    back_viewport: WpViewport,
    picture_viewport: WpViewport,
    subsurface: WlSubsurface,
    picture: Arc<Canvas>,
    back: WlSurface,
    black: WlBuffer,
    /// Of the captured window: only its proportions count.
    content: (u32, u32),
    /// Where the picture is in the window, in logical pixels.
    fitted: Fitted,
    physical: (u32, u32),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Fitted {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
}

impl PictureWindow {
    pub fn new(link: &Link) -> anyhow::Result<Self> {
        let mut wayland = link.borrow_mut();
        let compositor: WlCompositor = wayland.require(4)?;
        let subcompositor: WlSubcompositor = wayland.require(1)?;
        let viewporter: WpViewporter = wayland.require(1)?;
        let shell: XdgWmBase = wayland.require(1)?;
        let _: Option<WlSeat> = wayland.bind(5).ok();
        let scales: Option<WpFractionalScaleManagerV1> = wayland.bind(1).ok();
        let decorations: Option<ZxdgDecorationManagerV1> = wayland.bind(1).ok();

        let handle = wayland.handle.clone();
        let back = compositor.create_surface(&handle, ());
        let picture = Canvas::new(&wayland, &compositor);

        let subsurface = subcompositor.get_subsurface(&picture.surface, &back, &handle, ());
        subsurface.set_desync();
        let role = shell.get_xdg_surface(&back, &handle, ());
        let toplevel = role.get_toplevel(&handle, ());
        toplevel.set_app_id(APP.to_owned());
        toplevel.set_title(TITLE.to_owned());
        let decoration = decorations.map(|manager| manager.get_toplevel_decoration(&toplevel, &handle, ()));
        if let Some(decoration) = &decoration {
            decoration.set_mode(Mode::ServerSide);
        }

        wayland.state.window = WindowState { toplevel: Some(toplevel.clone()), ..WindowState::default() };
        let mut window = Self {
            wayland: link.clone(),
            toplevel,
            decoration,
            role,
            fractional: scales.map(|scales| scales.get_fractional_scale(&back, &handle, ())),
            back_viewport: viewporter.get_viewport(&back, &handle, ()),
            picture_viewport: viewporter.get_viewport(&picture.surface, &handle, ()),
            subsurface,
            picture,
            back,
            black: black(&wayland)?,
            content: FIRST_SIZE,
            fitted: Fitted::default(),
            physical: FIRST_SIZE,
        };
        window.back.commit();
        window.wait_for_size(&mut wayland)?;

        drop(wayland);
        Ok(window)
    }

    fn wait_for_size(&mut self, wayland: &mut Wayland) -> anyhow::Result<()> {
        for _ in 0..10 {
            wayland.roundtrip()?;
            if wayland.state.window.ready.is_some() {
                self.apply(wayland);
                wayland.roundtrip()?;
                self.apply(wayland);
                return Ok(());
            }
        }
        anyhow::bail!("the desktop did not open the window of the result")
    }

    /// Applies what the desktop asked for; returns the new size of the picture, in physical pixels, when it changed.
    fn apply(&mut self, wayland: &mut Wayland) -> Option<(u32, u32)> {
        let is_configured = self.acknowledge(&mut wayland.state.window);
        let size = wayland.state.window.size;
        if size == (0, 0) {
            return None;
        }

        let fitted = fit(self.content, size);
        if is_configured || fitted != self.fitted {
            self.arrange(fitted, size);
        }

        let scale = wayland.state.layer.scale_120.unwrap_or(120);
        let physical = (to_physical(fitted.width, scale), to_physical(fitted.height, scale));
        (std::mem::replace(&mut self.physical, physical) != physical).then_some(physical)
    }

    /// Takes the size the desktop asked for. Zero leaves the choice to us. Tells whether it asked for anything.
    fn acknowledge(&self, window: &mut WindowState) -> bool {
        let Some(serial) = window.ready.take() else { return false };

        self.role.ack_configure(serial);
        window.size = match window.asked {
            (0, _) | (_, 0) if window.size == (0, 0) => FIRST_SIZE,
            (0, _) | (_, 0) => window.size,
            asked => asked,
        };
        true
    }

    fn arrange(&mut self, fitted: Fitted, (width, height): (u32, u32)) {
        self.fitted = fitted;
        self.subsurface.set_position(fitted.x.cast_signed(), fitted.y.cast_signed());
        self.picture_viewport.set_destination(fitted.width.cast_signed(), fitted.height.cast_signed());
        self.back_viewport.set_destination(width.cast_signed(), height.cast_signed());

        self.back.attach(Some(&self.black), 0, 0);
        self.back.damage_buffer(0, 0, 1, 1);
        self.picture.surface.commit();
        self.back.commit();
    }
}

impl Screen for PictureWindow {
    fn surface(&self, instance: &wgpu::Instance) -> anyhow::Result<wgpu::Surface<'static>> {
        self.picture.draw_with(instance)
    }

    fn size(&self) -> (u32, u32) {
        self.physical
    }

    fn place(&mut self, _placement: Option<Placement>) -> anyhow::Result<bool> {
        Ok(false)
    }

    fn fit(&mut self, content: (u32, u32)) {
        self.content = content;
    }

    fn update(&mut self) -> Option<(u32, u32)> {
        let link = self.wayland.clone();
        self.apply(&mut link.borrow_mut())
    }

    fn is_closed(&self) -> bool {
        self.wayland.borrow().state.window.is_closed
    }
}

impl Drop for PictureWindow {
    fn drop(&mut self) {
        if let Some(fractional) = &self.fractional {
            fractional.destroy();
        }
        if let Some(decoration) = &self.decoration {
            decoration.destroy();
        }
        self.picture_viewport.destroy();
        self.back_viewport.destroy();
        self.subsurface.destroy();
        self.toplevel.destroy();
        self.role.destroy();
        self.back.destroy();
        self.black.destroy();
    }
}

/// One black pixel, stretched. It is not said to be opaque: a desktop may stop drawing what is entirely hidden, and the
/// video could stop with it.
fn black(wayland: &Wayland) -> anyhow::Result<WlBuffer> {
    let shm: WlShm = wayland.require(1)?;
    let file = memfd_create("silmaril", MemfdFlags::CLOEXEC)?;
    ftruncate(&file, 4)?;
    rustix::io::write(&file, &0xff00_0000_u32.to_ne_bytes()).context("cannot draw a pixel")?;

    let pool = shm.create_pool(file.as_fd(), 4, &wayland.handle, ());
    let buffer = pool.create_buffer(0, 1, 1, 4, Format::Argb8888, &wayland.handle, ());
    pool.destroy();
    Ok(buffer)
}

/// The largest picture of these proportions, in the middle of the window.
fn fit((width, height): (u32, u32), (across, down): (u32, u32)) -> Fitted {
    let (width, height) = (u64::from(width.max(1)), u64::from(height.max(1)));
    let by_height = u64::from(down) * width / height;
    let by_width = u64::from(across) * height / width;

    let (width, height) = match u32::try_from(by_height) {
        Ok(fitted) if fitted <= across => (fitted.max(1), down),
        _ => (across, u32::try_from(by_width).unwrap_or(down).clamp(1, down)),
    };
    Fitted { x: (across - width) / 2, y: (down - height) / 2, width, height }
}

fn edge((x, y): (f64, f64), (width, height): (u32, u32)) -> Option<ResizeEdge> {
    let (left, right) = (x < EDGE, x > f64::from(width) - EDGE);
    let (top, bottom) = (y < EDGE, y > f64::from(height) - EDGE);

    Some(match (left, right, top, bottom) {
        (true, _, true, _) => ResizeEdge::TopLeft,
        (true, _, _, true) => ResizeEdge::BottomLeft,
        (_, true, true, _) => ResizeEdge::TopRight,
        (_, true, _, true) => ResizeEdge::BottomRight,
        (true, ..) => ResizeEdge::Left,
        (_, true, ..) => ResizeEdge::Right,
        (_, _, true, _) => ResizeEdge::Top,
        (.., true) => ResizeEdge::Bottom,
        _ => return None,
    })
}

impl WindowState {
    fn press(&mut self, seat: &WlSeat, serial: u32) {
        let Some(toplevel) = self.toplevel.clone() else { return };
        let is_double = self.pressed_at.replace(Instant::now()).is_some_and(|last| last.elapsed() < DOUBLE_CLICK);

        if is_double {
            self.pressed_at = None;
            return self.toggle_fullscreen();
        }
        if self.is_fullscreen {
            return;
        }
        match edge(self.pointer, self.size) {
            Some(edge) => toplevel.resize(seat, serial, edge),
            None => toplevel._move(seat, serial),
        }
    }

    fn toggle_fullscreen(&self) {
        match &self.toplevel {
            Some(toplevel) if self.is_fullscreen => toplevel.unset_fullscreen(),
            Some(toplevel) => toplevel.set_fullscreen(None),
            None => {}
        }
    }

    fn key(&self, key: u32) {
        match key {
            F_KEY | F11_KEY => self.toggle_fullscreen(),
            ESCAPE_KEY if self.is_fullscreen => self.toggle_fullscreen(),
            _ => {}
        }
    }
}

delegate_noop!(State: ignore WlSubcompositor);
delegate_noop!(State: ignore WlSubsurface);
delegate_noop!(State: ignore ZxdgDecorationManagerV1);
delegate_noop!(State: ignore ZxdgToplevelDecorationV1);

impl Dispatch<XdgWmBase, ()> for State {
    fn event(
        _: &mut Self,
        shell: &XdgWmBase,
        event: xdg_wm_base::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_wm_base::Event::Ping { serial } = event {
            shell.pong(serial);
        }
    }
}

impl Dispatch<XdgSurface, ()> for State {
    fn event(
        state: &mut Self,
        _: &XdgSurface,
        event: xdg_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial } = event {
            state.window.ready = Some(serial);
        }
    }
}

impl Dispatch<XdgToplevel, ()> for State {
    fn event(
        state: &mut Self,
        _: &XdgToplevel,
        event: xdg_toplevel::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            xdg_toplevel::Event::Configure { width, height, states } => {
                let fullscreen = xdg_toplevel::State::Fullscreen as u32;
                state.window.asked = (width.max(0).unsigned_abs(), height.max(0).unsigned_abs());
                state.window.is_fullscreen = words(&states).any(|state| state == fullscreen);
            }
            xdg_toplevel::Event::Close => state.window.is_closed = true,
            _ => {}
        }
    }
}

impl Dispatch<WlSeat, ()> for State {
    fn event(_: &mut Self, seat: &WlSeat, event: wl_seat::Event, _: &(), _: &Connection, handle: &QueueHandle<Self>) {
        let wl_seat::Event::Capabilities { capabilities: WEnum::Value(capabilities) } = event else { return };
        if capabilities.contains(wl_seat::Capability::Pointer) {
            seat.get_pointer(handle, seat.clone());
        }
        if capabilities.contains(wl_seat::Capability::Keyboard) {
            seat.get_keyboard(handle, ());
        }
    }
}

impl Dispatch<WlPointer, WlSeat> for State {
    fn event(
        state: &mut Self,
        _: &WlPointer,
        event: wl_pointer::Event,
        seat: &WlSeat,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use wl_pointer::{ButtonState, Event};

        match event {
            Event::Enter { surface_x, surface_y, .. } | Event::Motion { surface_x, surface_y, .. } => {
                state.window.pointer = (surface_x, surface_y);
            }
            Event::Button { serial, button: LEFT_BUTTON, state: WEnum::Value(ButtonState::Pressed), .. } => {
                state.window.press(seat, serial);
            }
            _ => {}
        }
    }
}

impl Dispatch<WlKeyboard, ()> for State {
    fn event(
        state: &mut Self,
        _: &WlKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_keyboard::Event::Key { key, state: WEnum::Value(wl_keyboard::KeyState::Pressed), .. } = event {
            state.window.key(key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_keeps_its_proportions() {
        assert_eq!(fit((1920, 1080), (1280, 720)), Fitted { x: 0, y: 0, width: 1280, height: 720 });
        assert_eq!(fit((1920, 800), (1920, 1080)), Fitted { x: 0, y: 140, width: 1920, height: 800 });
        assert_eq!(fit((1000, 1000), (1920, 1080)), Fitted { x: 420, y: 0, width: 1080, height: 1080 });
        assert_eq!(fit((5000, 1), (100, 100)), Fitted { x: 0, y: 49, width: 100, height: 1 });
    }

    #[test]
    fn a_drag_resizes_near_an_edge_and_moves_elsewhere() {
        let size = (1280, 720);

        assert_eq!(edge((640.0, 360.0), size), None);
        assert_eq!(edge((2.0, 360.0), size), Some(ResizeEdge::Left));
        assert_eq!(edge((1279.0, 719.0), size), Some(ResizeEdge::BottomRight));
    }
}
