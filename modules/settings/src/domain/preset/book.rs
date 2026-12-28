use crate::domain::{
    catalog::SettingKey,
    history::picture_changes,
    preset::{BuiltIn, Neighbor, Preset, PresetError, PresetName},
    values::Settings,
};

/// Every preset the user can pick. Built-in ones cannot be changed, and a name is never used twice.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PresetBook {
    user: Vec<Preset>,
}

impl PresetBook {
    /// Rebuilds the book from what was stored. An entry that breaks a rule is refused. One that has the name of a
    /// built-in preset, which a newer version may have brought, is kept under a name close to it.
    pub fn from_stored(presets: Vec<Preset>) -> Result<Self, PresetError> {
        let mut book = Self::default();
        let taken: Vec<PresetName> = presets.iter().map(|preset| preset.name.clone()).collect();

        for mut preset in presets {
            if built_in(&preset.name).is_some() {
                let mut names = (1..).map(|count| preset.name.variant(count));
                preset.name = names.find(|name| !taken.contains(name)).unwrap_or(preset.name);
            }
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

    /// The preset beside the one these settings are, the first or the last when they are none. Of several that give the
    /// same settings, only the first counts: the others would be taken for it, and what follows them never reached.
    pub fn neighbor(&self, settings: &Settings, side: Neighbor) -> Option<PresetName> {
        let mut presets: Vec<(PresetName, Settings)> = Vec::new();
        for name in self.names() {
            let applied = self.apply(&name, settings).ok()?;
            if presets.iter().all(|(_, other)| *other != applied) {
                presets.push((name, applied));
            }
        }
        if side == Neighbor::Previous {
            presets.reverse();
        }

        let next = presets.iter().position(|(_, applied)| applied == settings).map_or(0, |current| current + 1);
        presets.into_iter().map(|(name, _)| name).cycle().nth(next)
    }

    fn names(&self) -> Vec<PresetName> {
        let built_in = BuiltIn::ALL.into_iter().filter_map(|preset| PresetName::parse(preset.words().label).ok());

        built_in.chain(self.user.iter().map(|preset| preset.name.clone())).collect()
    }

    /// The name of the preset these settings are, or come from: a changed one is still told from `last`, the one they
    /// were before.
    pub fn recognize(&self, settings: &Settings, last: Option<&str>) -> Option<String> {
        let origin = || last.filter(|name| self.has(name)).map(str::to_owned);

        self.matching(settings, last).or_else(origin)
    }

    /// The settings of the picture that are no longer those of the preset.
    pub fn changes_to(&self, name: &str, settings: &Settings) -> Vec<SettingKey> {
        let original = PresetName::parse(name).and_then(|name| self.apply(&name, settings));

        original.map(|original| picture_changes(&original, settings)).unwrap_or_default()
    }

    /// The name of the preset these settings are, the built-in ones first. Two presets can hold the same settings:
    /// `preferred` wins then.
    fn matching(&self, settings: &Settings, preferred: Option<&str>) -> Option<String> {
        let built_in = BuiltIn::ALL.into_iter().filter(|preset| preset.applied_to(settings) == *settings);
        let user = self.user.iter().filter(|preset| preset.applied_to(settings) == *settings);
        let mut names = built_in
            .map(|preset| preset.words().label.to_owned())
            .chain(user.map(|preset| preset.name.as_str().to_owned()));

        let first = names.next()?;
        let is_preferred = |name: &String| Some(name.as_str()) == preferred;
        Some(if is_preferred(&first) { first } else { names.find(is_preferred).unwrap_or(first) })
    }

    fn has(&self, name: &str) -> bool {
        self.has_user(name) || BuiltIn::named(name.trim()).is_some()
    }

    pub fn has_user(&self, name: &str) -> bool {
        PresetName::parse(name).is_ok_and(|name| self.position(&name).is_some())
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
    BuiltIn::named(name.as_str())
}

fn refuse_built_in(name: &PresetName) -> Result<(), PresetError> {
    if Neighbor::named(name.as_str()).is_some() {
        return Err(PresetError::Reserved(name.clone()));
    }

    match built_in(name) {
        Some(_) => Err(PresetError::BuiltIn(name.clone())),
        None => Ok(()),
    }
}
