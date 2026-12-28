use std::sync::Arc;

use crate::{
    application::{error::PlatformResult, ports::window_catalog::WindowCatalog},
    domain::window::WindowInfo,
};

#[derive(Clone)]
pub struct ListWindows {
    catalog: Arc<dyn WindowCatalog>,
    own_app: &'static str,
}

impl ListWindows {
    /// `own_app` is the application that asks: its windows are never listed.
    pub fn new(catalog: Arc<dyn WindowCatalog>, own_app: &'static str) -> Self {
        Self { catalog, own_app }
    }

    /// The windows worth enhancing, the focused one first.
    pub fn execute(&self) -> PlatformResult<Vec<WindowInfo>> {
        let mut windows = self.catalog.windows()?;

        windows.retain(|window| !window.belongs_to(self.own_app));
        windows.sort_by_key(|window| !window.focused);

        Ok(windows)
    }
}
