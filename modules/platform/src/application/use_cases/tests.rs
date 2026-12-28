use std::sync::Arc;

use super::list_windows::ListWindows;
use crate::{
    application::{error::PlatformResult, ports::window_catalog::WindowCatalog},
    domain::window::{Mechanism, Target, WindowInfo},
};

struct Windows(Vec<WindowInfo>);

impl WindowCatalog for Windows {
    fn windows(&self) -> PlatformResult<Vec<WindowInfo>> {
        Ok(self.0.clone())
    }

    fn check(&self, _target: &Target) -> PlatformResult<()> {
        Ok(())
    }

    fn mechanism(&self) -> PlatformResult<Mechanism> {
        Ok(Mechanism { name: "Test desktop", limit: None })
    }
}

#[test]
fn the_window_list_starts_with_the_focused_one_and_skips_the_panel() {
    let window = |app: &str, focused| WindowInfo { app: app.to_owned(), focused, ..WindowInfo::default() };
    let windows = Windows(vec![window("mpv", false), window("Silmaril", false), window("brave-browser", true)]);

    let listed = ListWindows::new(Arc::new(windows), "silmaril").execute().expect("listed");

    let apps: Vec<&str> = listed.iter().map(|window| window.app.as_str()).collect();
    assert_eq!(apps, ["brave-browser", "mpv"]);
}
