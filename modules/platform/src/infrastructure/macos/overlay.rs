//! The transparent window that shows the enhanced picture above the target.

use std::ptr::NonNull;

use anyhow::Context;
use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSColor, NSFloatingWindowLevel,
    NSRunningApplication, NSScreen, NSView, NSWindow, NSWindowAnimationBehavior, NSWindowCollectionBehavior,
    NSWindowSharingType, NSWindowStyleMask,
};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use raw_window_handle::{AppKitDisplayHandle, AppKitWindowHandle, RawDisplayHandle, RawWindowHandle};

use crate::domain::stack::Rect;

pub struct Overlay {
    window: Retained<NSWindow>,
    view: Retained<NSView>,
    bounds: Rect,
}

impl Overlay {
    pub fn new(mtm: MainThreadMarker, bounds: Rect) -> anyhow::Result<Self> {
        start_application(mtm);

        let frame = appkit_frame(mtm, bounds);
        // SAFETY: a plain window is created on the main thread, and `setReleasedWhenClosed` below leaves its lifetime
        // to `Retained`.
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                frame,
                NSWindowStyleMask::Borderless,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        // SAFETY: `Retained` holds its own reference, closing must not release it.
        unsafe { window.setReleasedWhenClosed(false) };

        let view = window.contentView().context("the overlay window has no content view")?;
        view.setWantsLayer(true);

        let_everything_through(&window);
        window.orderFrontRegardless();

        Ok(Self { window, view, bounds })
    }

    /// Identifier of the window in the list of the system, 0 when it has none yet.
    pub fn id(&self) -> u32 {
        self.window.windowNumber().try_into().unwrap_or(0)
    }

    pub fn size(&self) -> (u32, u32) {
        let scale = self.window.backingScaleFactor();
        let pixels = |points: f64| (points * scale).round().max(1.0) as u32;

        (pixels(self.bounds.width), pixels(self.bounds.height))
    }

    pub fn move_to(&mut self, bounds: Rect) {
        if bounds == self.bounds {
            return;
        }

        self.bounds = bounds;
        self.window.setFrame_display(appkit_frame(self.window.mtm(), bounds), true);
    }

    pub fn surface(&self, instance: &wgpu::Instance) -> anyhow::Result<wgpu::Surface<'static>> {
        let view = NonNull::from(&*self.view).cast();
        let target = wgpu::SurfaceTargetUnsafe::RawHandle {
            raw_display_handle: Some(RawDisplayHandle::AppKit(AppKitDisplayHandle::new())),
            raw_window_handle: RawWindowHandle::AppKit(AppKitWindowHandle::new(view)),
        };

        // SAFETY: the view is alive during the call, which is on the main thread like everything that has an `NSView`.
        // wgpu does not keep the pointer, only a layer of its own that it retains and that may outlive the view.
        let surface = unsafe { instance.create_surface_unsafe(target) }?;
        Ok(surface)
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        self.window.close();
    }
}

/// Makes the process able to show windows. A bare binary gets no Dock icon and never takes the focus; an application
/// that already has a policy keeps it.
fn start_application(mtm: MainThreadMarker) {
    let app = NSApplication::sharedApplication(mtm);
    if app.activationPolicy() == NSApplicationActivationPolicy::Prohibited {
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    }

    if !NSRunningApplication::currentApplication().isFinishedLaunching() {
        app.finishLaunching();
    }
}

fn let_everything_through(window: &NSWindow) {
    window.setOpaque(false);
    window.setBackgroundColor(Some(&NSColor::clearColor()));
    window.setHasShadow(false);
    window.setIgnoresMouseEvents(true);

    window.setLevel(NSFloatingWindowLevel);
    window.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::FullScreenAuxiliary
            | NSWindowCollectionBehavior::Transient
            | NSWindowCollectionBehavior::IgnoresCycle,
    );

    window.setCanHide(false);
    window.setAnimationBehavior(NSWindowAnimationBehavior::None);
    window.setSharingType(NSWindowSharingType::None);
}

/// AppKit counts from the bottom left of the primary screen, which is the first of the list.
fn appkit_frame(mtm: MainThreadMarker, bounds: Rect) -> NSRect {
    let primary_height = NSScreen::screens(mtm).firstObject().map_or(0.0, |screen| screen.frame().size.height);
    let bottom = primary_height - bounds.y - bounds.height;

    NSRect::new(NSPoint::new(bounds.x, bottom), NSSize::new(bounds.width, bounds.height))
}
