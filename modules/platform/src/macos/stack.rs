//! Decides from the stack of windows whether the overlay may show.

/// Rectangle in points, origin at the top left of the primary screen.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    fn area(&self) -> f64 {
        self.width * self.height
    }

    fn shared_area(&self, other: &Rect) -> f64 {
        let width = (self.x + self.width).min(other.x + other.width) - self.x.max(other.x);
        let height = (self.y + self.height).min(other.y + other.height) - self.y.max(other.y);

        width.max(0.0) * height.max(0.0)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Window {
    pub id: u32,
    pub pid: i32,
    pub layer: i32,
    pub alpha: f64,
    pub bounds: Rect,
    pub app: String,
    pub title: String,
}

/// Share of the target that a window of the same application may cover. Browsers show link previews and tooltips in
/// windows of their own: they are part of the capture, and hiding for each of them would flicker.
const TOLERATED_SHARE: f64 = 0.1;

/// Whether `target` is on screen with nothing between it and the overlay. `windows` goes from front to back; what is
/// in front of the overlay stays visible by itself and does not count.
pub fn is_in_front(windows: &[Window], target: u32, overlay: u32) -> bool {
    let Some(position) = windows.iter().position(|window| window.id == target) else { return false };

    let target = &windows[position];
    let above = &windows[..position];
    let below_overlay = above.iter().position(|window| window.id == overlay).map_or(0, |index| index + 1);

    !above[below_overlay..].iter().any(|window| covers(window, target))
}

fn covers(window: &Window, target: &Window) -> bool {
    if window.alpha <= 0.0 {
        return false;
    }

    let shared = window.bounds.shared_area(&target.bounds);
    let tolerated = if window.pid == target.pid { target.bounds.area() * TOLERATED_SHARE } else { 0.0 };

    shared > tolerated
}

#[cfg(test)]
mod tests {
    use super::*;

    const TARGET: u32 = 1;
    const OVERLAY: u32 = 2;
    const BROWSER: i32 = 10;
    const EDITOR: i32 = 20;

    fn window(id: u32, pid: i32, x: f64, width: f64) -> Window {
        let bounds = Rect { x, y: 0.0, width, height: 100.0 };
        Window { id, pid, alpha: 1.0, bounds, ..Window::default() }
    }

    fn target() -> Window {
        window(TARGET, BROWSER, 0.0, 100.0)
    }

    fn overlay() -> Window {
        window(OVERLAY, 30, 0.0, 100.0)
    }

    #[test]
    fn hides_when_another_application_covers_the_target() {
        let windows = [overlay(), window(3, EDITOR, 95.0, 100.0), target()];
        assert!(!is_in_front(&windows, TARGET, OVERLAY));
    }

    #[test]
    fn stays_when_the_other_window_is_side_by_side() {
        let windows = [overlay(), window(3, EDITOR, 100.0, 100.0), target()];
        assert!(is_in_front(&windows, TARGET, OVERLAY));
    }

    #[test]
    fn stays_when_the_other_window_is_in_front_of_the_overlay() {
        let windows = [window(3, EDITOR, 0.0, 100.0), overlay(), target()];
        assert!(is_in_front(&windows, TARGET, OVERLAY));
    }

    #[test]
    fn tolerates_only_small_windows_of_the_same_application() {
        let tooltip = [overlay(), window(3, BROWSER, 0.0, 5.0), target()];
        let second_window = [overlay(), window(3, BROWSER, 0.0, 50.0), target()];

        assert!(is_in_front(&tooltip, TARGET, OVERLAY));
        assert!(!is_in_front(&second_window, TARGET, OVERLAY));
    }

    #[test]
    fn hides_when_the_target_is_off_screen() {
        assert!(!is_in_front(&[overlay()], TARGET, OVERLAY));
    }
}
