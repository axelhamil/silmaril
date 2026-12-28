//! Reads the list of windows of the system.

use objc2_core_foundation::{CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType, CGRect, ConcreteType};
use objc2_core_graphics::{
    CGRectMakeWithDictionaryRepresentation, CGWindowListCopyWindowInfo, CGWindowListOption, kCGWindowAlpha,
    kCGWindowBounds, kCGWindowLayer, kCGWindowName, kCGWindowNumber, kCGWindowOwnerName, kCGWindowOwnerPID,
};

use crate::domain::stack::{Rect, Window};

type Entry = CFDictionary<CFString, CFType>;

/// Below this size, in points, a window is a panel or a helper rather than something to watch.
const MIN_SIZE: (f64, f64) = (160.0, 90.0);

/// Windows on the current spaces, from front to back.
pub fn on_screen() -> Vec<Window> {
    list(CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements)
}

/// Every window, those of the other spaces and the minimized ones included, in no useful order.
pub fn everywhere() -> Vec<Window> {
    list(CGWindowListOption::OptionAll | CGWindowListOption::ExcludeDesktopElements)
}

/// Whether the window can be a target: a normal one, large enough, that is not ours.
pub fn is_candidate(window: &Window) -> bool {
    window.layer == 0
        && window.alpha > 0.0
        && window.pid.cast_unsigned() != std::process::id()
        && window.bounds.width >= MIN_SIZE.0
        && window.bounds.height >= MIN_SIZE.1
}

fn list(option: CGWindowListOption) -> Vec<Window> {
    const NO_WINDOW: u32 = 0;
    let Some(entries) = CGWindowListCopyWindowInfo(option, NO_WINDOW) else { return Vec::new() };

    // SAFETY: the function is documented to return an array of dictionaries whose keys are strings.
    let entries = unsafe { CFRetained::cast_unchecked::<CFArray<Entry>>(entries) };

    entries.iter().filter_map(|entry| parse(&entry)).collect()
}

fn parse(entry: &Entry) -> Option<Window> {
    // SAFETY: these are constants that CoreGraphics initializes when it loads.
    let (id, pid, layer, alpha, bounds, app, title) = unsafe {
        (
            kCGWindowNumber,
            kCGWindowOwnerPID,
            kCGWindowLayer,
            kCGWindowAlpha,
            kCGWindowBounds,
            kCGWindowOwnerName,
            kCGWindowName,
        )
    };

    Some(Window {
        id: value::<CFNumber>(entry, id)?.as_i64()?.try_into().ok()?,
        pid: value::<CFNumber>(entry, pid)?.as_i32()?,
        layer: value::<CFNumber>(entry, layer)?.as_i32()?,
        alpha: value::<CFNumber>(entry, alpha)?.as_f64()?,
        bounds: rect(&*value::<CFDictionary>(entry, bounds)?)?,
        app: text(entry, app),
        title: text(entry, title),
    })
}

fn value<T: ConcreteType>(entry: &Entry, key: &CFString) -> Option<CFRetained<T>> {
    entry.get(key)?.downcast::<T>().ok()
}

fn text(entry: &Entry, key: &CFString) -> String {
    value::<CFString>(entry, key).map(|text| text.to_string()).unwrap_or_default()
}

fn rect(bounds: &CFDictionary) -> Option<Rect> {
    let mut rect = CGRect::default();
    // SAFETY: `rect` is valid for writes during the call.
    let parsed = unsafe { CGRectMakeWithDictionaryRepresentation(Some(bounds), &mut rect) };

    parsed.then_some(Rect { x: rect.origin.x, y: rect.origin.y, width: rect.size.width, height: rect.size.height })
}
