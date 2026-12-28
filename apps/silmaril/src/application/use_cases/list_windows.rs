use std::sync::Arc;

use crate::{
    application::{error::AppResult, ports::window_catalog::WindowCatalog},
    domain::window::Window,
};

#[derive(Clone)]
pub struct ListWindows {
    catalog: Arc<dyn WindowCatalog>,
    own_app: &'static str,
}

impl ListWindows {
    pub fn new(catalog: Arc<dyn WindowCatalog>, own_app: &'static str) -> Self {
        Self { catalog, own_app }
    }

    /// The windows worth enhancing: never our own, the focused one first.
    pub fn execute(&self) -> AppResult<Vec<Window>> {
        let mut windows = self.catalog.windows()?;

        windows.retain(|window| !window.app.eq_ignore_ascii_case(self.own_app));
        windows.sort_by_key(|window| !window.focused);

        Ok(windows)
    }

    /// What the user must know before starting, when the effect cannot follow the video everywhere.
    pub fn limit(&self) -> Option<String> {
        self.catalog.desktop().ok()?.limit
    }
}
