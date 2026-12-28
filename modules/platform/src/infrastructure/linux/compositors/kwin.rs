//! KDE: a script inside KWin tells where the windows are, and the portal records the one the user picks.
//!
//! KWin has a protocol to record a window without a dialog, but reserves it to the parts of the desktop.

mod script;

use std::cell::{OnceCell, RefCell};
use std::os::fd::BorrowedFd;
use std::rc::Rc;

use serde::Deserialize;

use self::script::Script;
use crate::domain::view::{Found, Placement, Rect, View};
use crate::infrastructure::linux::contracts::{Compositor, Source};
use crate::infrastructure::linux::pipewire::{Live, Region};
use crate::infrastructure::linux::portal;
use crate::infrastructure::linux::wayland::Link;

pub struct Kwin {
    /// Loaded once a window is followed.
    script: OnceCell<Script>,
    recording: RefCell<Option<Recorded>>,
}

/// The portal does not tell which window the user picked.
struct Recorded {
    live: Rc<Live>,
    /// The one that was looked for.
    wanted: String,
    window: Option<String>,
}

#[derive(Default, Deserialize)]
struct Desk {
    /// From back to front.
    windows: Vec<Window>,
    screens: Vec<Output>,
}

#[derive(Deserialize)]
struct Window {
    id: String,
    parent: Option<String>,
    app: String,
    title: String,
    pid: i64,
    /// With its title bar.
    frame: Area,
    content: Area,
    screen: Option<String>,
    is_shown: bool,
    is_active: bool,
    is_popup: bool,
    is_normal: bool,
    /// The background, or something small that does not stay: hiding for it would only make the effect blink.
    is_negligible: bool,
}

#[derive(Deserialize)]
struct Output {
    name: String,
    x: f64,
    y: f64,
    scale: f64,
}

/// Logical pixels, from the corner of the whole desk.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
struct Area {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl Kwin {
    /// `None` when the compositor is not KWin, an error when it is but cannot be used.
    pub fn connect(wayland: &Link) -> anyhow::Result<Option<Self>> {
        if !wayland.borrow().offers_named("org_kde_plasma_shell") {
            return Ok(None);
        }

        portal::check()?;
        script::once()?;
        Ok(Some(Self { script: OnceCell::new(), recording: RefCell::default() }))
    }

    fn desk() -> anyhow::Result<Desk> {
        Ok(serde_json::from_str(&script::once()?)?)
    }
}

impl Compositor for Kwin {
    fn name(&self) -> &'static str {
        "KDE Plasma"
    }

    fn limit(&self) -> Option<&'static str> {
        Some("KDE asks at each start which window to share: pick the one with the video.")
    }

    fn windows(&self) -> anyhow::Result<Vec<Found>> {
        Ok(Self::desk()?.normal_windows().map(Window::found).collect())
    }

    fn focused(&self) -> anyhow::Result<Option<Found>> {
        Ok(Self::desk()?.normal_windows().find(|window| window.is_active).map(Window::found))
    }

    fn process(&self, window: &Found) -> Option<u32> {
        let recording = self.recording.borrow();
        let id = recording.as_ref().and_then(|recorded| recorded.window.as_ref()).unwrap_or(&window.id);
        let pid = Self::desk().ok()?.window(id)?.pid;
        u32::try_from(pid).ok()
    }

    fn source(&self, window: &Found) -> anyhow::Result<Box<dyn Source>> {
        let recording = portal::ask()?;
        *self.recording.borrow_mut() =
            Some(Recorded { live: recording.live(), wanted: window.id.clone(), window: None });
        anyhow::ensure!(self.script.set(Script::follow()?).is_ok(), "a window is already followed");
        Ok(Box::new(recording))
    }

    fn events(&self) -> Option<BorrowedFd<'_>> {
        self.script.get().map(Script::events)
    }

    fn drain(&mut self) -> bool {
        self.script.get().is_some_and(Script::has_news)
    }

    fn view(&self, _window: &Found) -> anyhow::Result<View> {
        let mut recording = self.recording.borrow_mut();
        let (Some(script), Some(recorded)) = (self.script.get(), recording.as_mut()) else { return Ok(View::HIDDEN) };
        let desk: Desk = serde_json::from_str(&script.latest())?;

        if recorded.window.is_none()
            && let Some((name, size)) = recorded.live.recorded()
        {
            recorded.window = desk.recorded(&name, size, &recorded.wanted).map(|window| window.id.clone());
            log::debug!("KWin records {name} in {size:?}: {:?}", recorded.window);
        }
        let Some(window) = &recorded.window else {
            let placement = desk.placement(&recorded.wanted);
            return Ok(View { placement, can_change_silently: true, ..View::HIDDEN });
        };

        if let Some(part) = desk.part(window) {
            recorded.live.show_only(part);
        }
        Ok(View { visible: desk.is_clear(window), placement: desk.placement(window), can_change_silently: false })
    }
}

impl Desk {
    fn window(&self, id: &str) -> Option<&Window> {
        self.windows.iter().find(|window| window.id == id)
    }

    fn output(&self, window: &Window) -> Option<&Output> {
        self.screens.iter().find(|screen| Some(&screen.name) == window.screen.as_ref())
    }

    fn normal_windows(&self) -> impl Iterator<Item = &Window> {
        let ours = i64::from(std::process::id());
        self.windows.iter().filter(move |window| window.is_normal && !window.is_popup && window.pid != ours)
    }

    /// The window that KWin records under this name, with images of this size: the wanted one first, then the one in front.
    fn recorded(&self, name: &str, size: (u32, u32), wanted: &str) -> Option<&Window> {
        let is_recorded = |window: &&Window| {
            name.strip_prefix("kwin-screencast-") == Some(&window.app)
                && self.output(window).is_some_and(|output| self.recorded_area(window).has_size(size, output.scale))
        };

        let candidates: Vec<_> = self.normal_windows().filter(is_recorded).collect();
        candidates.iter().find(|window| window.id == wanted).or(candidates.last()).copied()
    }

    /// KWin records the window with its title bar and its menus.
    fn recorded_area(&self, window: &Window) -> Area {
        let menus = self.windows.iter().filter(|menu| menu.is_popup && self.belongs_to(menu, window));
        menus.fold(window.frame, |area, menu| area.with(&menu.frame))
    }

    fn belongs_to(&self, menu: &Window, window: &Window) -> bool {
        let mut parent = menu.parent.as_deref();
        while let Some(id) = parent {
            if id == window.id {
                return true;
            }
            parent = self.window(id).filter(|parent| parent.is_popup).and_then(|parent| parent.parent.as_deref());
        }
        false
    }

    /// Where the content of the window is in the images.
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "the size of a window")]
    fn part(&self, id: &str) -> Option<Region> {
        let window = self.window(id)?;
        let scale = self.output(window)?.scale;
        let (content, whole) = (window.content, self.recorded_area(window));

        Some(Region {
            x: ((content.x - whole.x) * scale).round() as i32,
            y: ((content.y - whole.y) * scale).round() as i32,
            width: (content.width * scale).round() as u32,
            height: (content.height * scale).round() as u32,
        })
    }

    fn placement(&self, id: &str) -> Option<Placement> {
        let window = self.window(id)?;
        let output = self.output(window)?;

        Some(Placement { output: output.name.clone(), window: Some(window.content.on_screen(output)) })
    }

    /// Its own menus are part of the images.
    fn is_clear(&self, id: &str) -> bool {
        let Some(position) = self.windows.iter().position(|window| window.id == id) else { return false };
        let window = &self.windows[position];
        let ours = i64::from(std::process::id());

        window.is_shown
            && !self.windows[position + 1..]
                .iter()
                .filter(|above| above.is_shown && !above.is_negligible && above.pid != ours)
                .filter(|above| !(above.is_popup && self.belongs_to(above, window)))
                .any(|above| above.frame.overlaps(&window.content))
    }
}

impl Window {
    fn found(&self) -> Found {
        Found { id: self.id.clone(), app: self.app.clone(), title: self.title.clone() }
    }
}

impl Area {
    fn with(self, other: &Self) -> Self {
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        let right = (self.x + self.width).max(other.x + other.width);
        let bottom = (self.y + self.height).max(other.y + other.height);
        Self { x, y, width: right - x, height: bottom - y }
    }

    /// KWin rounds the size of its images.
    fn has_size(&self, (width, height): (u32, u32), scale: f64) -> bool {
        let is_close = |logical: f64, physical: u32| (logical * scale - f64::from(physical)).abs() <= 1.0;
        is_close(self.width, width) && is_close(self.height, height)
    }

    /// Two areas that only touch do not overlap.
    fn overlaps(&self, other: &Self) -> bool {
        self.x < other.x + other.width
            && other.x < self.x + self.width
            && self.y < other.y + other.height
            && other.y < self.y + self.height
    }

    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "the place of a window on a screen")]
    fn on_screen(&self, output: &Output) -> Rect {
        let (left, top) = ((self.x - output.x).round(), (self.y - output.y).round());
        let right = (self.x + self.width - output.x).round();
        let bottom = (self.y + self.height - output.y).round();
        Rect { x: left as i32, y: top as i32, width: (right - left) as u32, height: (bottom - top) as u32 }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn window(id: &str, (x, y): (i32, i32), (width, height): (i32, i32)) -> Value {
        json!({
            "id": id, "parent": null, "app": "brave", "title": "video", "pid": 1,
            "frame": { "x": x, "y": y, "width": width, "height": height },
            "content": { "x": x, "y": y + 30, "width": width, "height": height - 30 },
            "screen": "DP-2", "is_shown": true, "is_active": false, "is_popup": false, "is_normal": true,
            "is_negligible": false,
        })
    }

    fn menu_of(parent: &str, place: (i32, i32), size: (i32, i32)) -> Value {
        let mut menu = window("menu", place, size);
        menu["parent"] = json!(parent);
        menu["is_popup"] = json!(true);
        menu
    }

    fn desk(windows: &[Value]) -> Desk {
        let screens = json!([{ "name": "DP-2", "x": 1920, "y": 0, "scale": 1.5 }]);
        serde_json::from_value(json!({ "windows": windows, "screens": screens })).expect("a desk")
    }

    #[test]
    fn covers_the_content_and_not_the_title_bar() {
        let desk = desk(&[window("a", (2000, 100), (800, 630))]);

        let window = Rect { x: 80, y: 130, width: 800, height: 600 };
        assert_eq!(desk.placement("a"), Some(Placement { output: "DP-2".into(), window: Some(window) }));
        assert_eq!(desk.part("a"), Some(Region { x: 0, y: 45, width: 1200, height: 900 }));
    }

    #[test]
    fn a_menu_that_sticks_out_moves_the_content_inside_the_images() {
        let desk = desk(&[window("a", (2000, 100), (800, 630)), menu_of("a", (1980, 60), (100, 200))]);

        assert_eq!(desk.part("a"), Some(Region { x: 30, y: 105, width: 1200, height: 900 }));
        assert!(desk.is_clear("a"));
    }

    #[test]
    fn hides_under_another_window_but_not_beside_it() {
        let covered = desk(&[window("a", (2000, 100), (800, 630)), window("b", (2500, 200), (800, 630))]);
        assert!(!covered.is_clear("a"));
        assert!(covered.is_clear("b"));

        let beside = desk(&[window("a", (2000, 100), (800, 630)), window("b", (2800, 100), (800, 630))]);
        assert!(beside.is_clear("a"));
    }

    #[test]
    fn hides_with_its_window() {
        let mut minimised = window("a", (2000, 100), (800, 630));
        minimised["is_shown"] = json!(false);

        assert!(!desk(&[minimised]).is_clear("a"));
    }

    #[test]
    fn recognises_the_window_that_was_picked() {
        let twins = [window("a", (2000, 100), (800, 630)), window("b", (2100, 100), (800, 630))];
        let picked = |name, size, wanted| {
            let desk = desk(&twins);
            desk.recorded(name, size, wanted).map(|window| window.id.clone())
        };

        assert_eq!(picked("kwin-screencast-brave", (1200, 945), "a").as_deref(), Some("a"), "the wanted one");
        assert_eq!(picked("kwin-screencast-brave", (1200, 945), "c").as_deref(), Some("b"), "the one in front");
        assert_eq!(picked("kwin-screencast-brave", (900, 945), "a"), None);
        assert_eq!(picked("kwin-screencast-kitty", (1200, 945), "a"), None);
    }
}
