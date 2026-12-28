use silmaril_settings::Settings;

use super::preset::{BuiltIn, Preset, PresetError, PresetName};

/// Every preset the user can pick. Built-in ones cannot be changed, and a name is never used twice.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PresetBook {
    user: Vec<Preset>,
}

impl PresetBook {
    /// Rebuilds the book from what was stored. An entry that breaks a rule is refused, so a file edited by hand cannot
    /// shadow a built-in preset.
    pub fn from_stored(presets: Vec<Preset>) -> Result<Self, PresetError> {
        let mut book = Self::default();

        for preset in presets {
            book.refuse_taken(&preset.name)?;
            book.user.push(preset);
        }

        Ok(book)
    }

    pub fn user(&self) -> &[Preset] {
        &self.user
    }

    /// Adds a preset, or replaces the user preset of that name.
    pub fn save(&mut self, name: PresetName, settings: Settings) -> Result<(), PresetError> {
        refuse_built_in(&name)?;

        let preset = Preset { name, settings };
        match self.position(&preset.name) {
            Some(index) => self.user[index] = preset,
            None => self.user.push(preset),
        }

        Ok(())
    }

    pub fn rename(&mut self, from: &PresetName, to: PresetName) -> Result<(), PresetError> {
        refuse_built_in(from)?;
        let index = self.position(from).ok_or_else(|| PresetError::NotFound(from.clone()))?;

        if *from != to {
            self.refuse_taken(&to)?;
        }
        self.user[index].name = to;

        Ok(())
    }

    pub fn delete(&mut self, name: &PresetName) -> Result<(), PresetError> {
        refuse_built_in(name)?;
        let index = self.position(name).ok_or_else(|| PresetError::NotFound(name.clone()))?;

        self.user.remove(index);

        Ok(())
    }

    /// The current settings once the named preset is applied.
    pub fn apply(&self, name: &PresetName, current: &Settings) -> Result<Settings, PresetError> {
        if let Some(built_in) = built_in(name) {
            return Ok(built_in.applied_to(current));
        }

        let index = self.position(name).ok_or_else(|| PresetError::NotFound(name.clone()))?;
        Ok(self.user[index].applied_to(current))
    }

    fn position(&self, name: &PresetName) -> Option<usize> {
        self.user.iter().position(|preset| preset.name == *name)
    }

    fn refuse_taken(&self, name: &PresetName) -> Result<(), PresetError> {
        refuse_built_in(name)?;
        if self.position(name).is_some() {
            return Err(PresetError::NameTaken(name.clone()));
        }

        Ok(())
    }
}

fn built_in(name: &PresetName) -> Option<BuiltIn> {
    BuiltIn::ALL.into_iter().find(|preset| preset.words().name == name.as_str().to_lowercase())
}

fn refuse_built_in(name: &PresetName) -> Result<(), PresetError> {
    match built_in(name) {
        Some(_) => Err(PresetError::BuiltIn(name.clone())),
        None => Ok(()),
    }
}
