use super::Settings;

/// Other settings were saved.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsChanged {
    pub settings: Settings,
}

/// Other settings are to be seen, and not kept: a slider moves.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsPreviewed {
    pub settings: Settings,
}
