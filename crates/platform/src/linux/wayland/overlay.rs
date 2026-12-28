//! Layer-shell surface that covers the target and lets every input through.

use anyhow::Context;
use wayland_client::protocol::{wl_compositor::WlCompositor, wl_surface::WlSurface};
use wayland_protocols::wp::fractional_scale::v1::client::{
    wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1, wp_fractional_scale_v1::WpFractionalScaleV1,
};
use wayland_protocols::wp::viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter};
use wayland_protocols_wlr::layer_shell::v1::client::{
    zwlr_layer_shell_v1::{Layer, ZwlrLayerShellV1},
    zwlr_layer_surface_v1::{Anchor, KeyboardInteractivity, ZwlrLayerSurfaceV1},
};

use super::{LayerState, Link, Wayland, create_surface, to_physical};
use crate::linux::ports::{Placement, Screen};

const NAMESPACE: &str = "silmaril";

/// The overlay on wlr-layer-shell, with the connection it lives on.
pub struct LayerOverlay {
    overlay: Overlay,
    wayland: Link,
}

impl LayerOverlay {
    pub fn is_offered(wayland: &Link) -> bool {
        let wayland = wayland.borrow();
        wayland.offers::<ZwlrLayerShellV1>() && wayland.offers::<WpViewporter>()
    }

    pub fn new(wayland: &Link, placement: Option<Placement>) -> anyhow::Result<Self> {
        let overlay = Overlay::new(&mut wayland.borrow_mut(), placement)?;
        Ok(Self { overlay, wayland: wayland.clone() })
    }
}

impl Screen for LayerOverlay {
    fn surface(&self, instance: &wgpu::Instance) -> anyhow::Result<wgpu::Surface<'static>> {
        create_surface(instance, &self.wayland.borrow().connection, &self.overlay.surface)
    }

    fn size(&self) -> (u32, u32) {
        self.overlay.physical
    }

    fn place(&mut self, placement: Option<Placement>) -> anyhow::Result<bool> {
        self.overlay.place(&mut self.wayland.borrow_mut(), placement)
    }

    fn update(&mut self) -> Option<(u32, u32)> {
        self.overlay.update(&mut self.wayland.borrow_mut())
    }
}

struct Overlay {
    layer: ZwlrLayerSurfaceV1,
    fractional: Option<WpFractionalScaleV1>,
    viewport: WpViewport,
    surface: WlSurface,
    shell: ZwlrLayerShellV1,
    placement: Placement,
    logical: (u32, u32),
    physical: (u32, u32),
}

impl Overlay {
    fn new(wayland: &mut Wayland, placement: Option<Placement>) -> anyhow::Result<Self> {
        let placement = placement.context("the screen of the window is unknown")?;
        let compositor: WlCompositor = wayland.require(4)?;
        let viewporter: WpViewporter = wayland.require(1)?;
        let shell: ZwlrLayerShellV1 = wayland.require(4)?;
        let scales: Option<WpFractionalScaleManagerV1> = wayland.bind(1).ok();

        let handle = &wayland.handle;
        let surface = compositor.create_surface(handle, ());
        let nothing = compositor.create_region(handle, ());
        surface.set_input_region(Some(&nothing));
        nothing.destroy();

        let viewport = viewporter.get_viewport(&surface, handle, ());
        let fractional = scales.map(|scales| scales.get_fractional_scale(&surface, handle, ()));
        let layer = create_layer(wayland, &shell, &surface, &placement)?;

        let mut overlay =
            Self { layer, fractional, viewport, surface, shell, placement, logical: (0, 0), physical: (0, 0) };
        overlay.arrange();
        overlay.wait_for_size(wayland)?;
        Ok(overlay)
    }

    /// Follows the window; tells whether the overlay lost its image on the way.
    fn place(&mut self, wayland: &mut Wayland, placement: Option<Placement>) -> anyhow::Result<bool> {
        let Some(placement) = placement else { return Ok(false) };
        let is_closed = wayland.state.layer.closed;
        let is_settled = placement == self.placement && !is_closed;
        if is_settled || wayland.state.output(&placement.output).is_none() {
            return Ok(false);
        }

        let changes_screen = placement.output != self.placement.output || is_closed;
        self.placement = placement;
        if changes_screen {
            self.change_screen(wayland)?;
        } else {
            self.arrange();
        }
        Ok(changes_screen)
    }

    /// Applies what the compositor asked for; returns the new size in physical pixels when it changed.
    fn update(&mut self, wayland: &mut Wayland) -> Option<(u32, u32)> {
        self.acknowledge(wayland);

        let scale = self.scale_120(wayland);
        let physical = (to_physical(self.logical.0, scale), to_physical(self.logical.1, scale));
        if physical == self.physical {
            return None;
        }

        self.physical = physical;
        Some(physical)
    }

    fn acknowledge(&mut self, wayland: &mut Wayland) {
        let Some((serial, width, height)) = wayland.state.layer.configure.take() else { return };
        self.layer.ack_configure(serial);

        // Without an image, each commit is answered by a configure: committing them all would never end.
        if width > 0 && height > 0 && self.logical != (width, height) {
            self.logical = (width, height);
            self.viewport.set_destination(width.cast_signed(), height.cast_signed());
            self.surface.commit();
        }
    }

    /// A layer surface is bound to its screen: the role is given again, on the same `wl_surface`. It is acknowledged
    /// before anything else runs, since the compositor cuts off who shows a picture on a role that is not.
    fn change_screen(&mut self, wayland: &mut Wayland) -> anyhow::Result<()> {
        self.layer.destroy();
        self.surface.attach(None, 0, 0);
        self.surface.commit();

        wayland.state.layer = LayerState::default();
        self.layer = create_layer(wayland, &self.shell, &self.surface, &self.placement)?;
        self.arrange();
        self.wait_for_role(wayland)
    }

    fn arrange(&self) {
        match self.placement.window {
            Some(rect) => {
                self.layer.set_anchor(Anchor::Top | Anchor::Left);
                self.layer.set_margin(rect.y, 0, 0, rect.x);
                self.layer.set_size(rect.width, rect.height);
            }
            None => {
                self.layer.set_anchor(Anchor::all());
                self.layer.set_margin(0, 0, 0, 0);
                self.layer.set_size(0, 0);
            }
        }
        self.surface.commit();
    }

    fn wait_for_size(&mut self, wayland: &mut Wayland) -> anyhow::Result<()> {
        self.wait_for_role(wayland)?;
        self.update(wayland);
        wayland.roundtrip()?;
        self.update(wayland);
        Ok(())
    }

    fn wait_for_role(&mut self, wayland: &mut Wayland) -> anyhow::Result<()> {
        for _ in 0..10 {
            wayland.roundtrip()?;
            if wayland.state.layer.configure.is_some() {
                self.acknowledge(wayland);
                return Ok(());
            }
        }
        anyhow::bail!("the compositor did not accept the overlay")
    }

    fn scale_120(&self, wayland: &Wayland) -> u32 {
        let whole = wayland.state.output(&self.placement.output).map_or(1, |output| output.scale) * 120;
        wayland.state.layer.scale_120.unwrap_or(whole)
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        self.layer.destroy();
        if let Some(fractional) = &self.fractional {
            fractional.destroy();
        }
        self.viewport.destroy();
        self.surface.destroy();
    }
}

fn create_layer(
    wayland: &Wayland,
    shell: &ZwlrLayerShellV1,
    surface: &WlSurface,
    placement: &Placement,
) -> anyhow::Result<ZwlrLayerSurfaceV1> {
    let output = wayland.state.output(&placement.output).context("the screen of the window is gone")?;
    let layer =
        shell.get_layer_surface(surface, Some(&output.proxy), Layer::Overlay, NAMESPACE.into(), &wayland.handle, ());

    layer.set_keyboard_interactivity(KeyboardInteractivity::None);
    layer.set_exclusive_zone(-1);
    Ok(layer)
}
