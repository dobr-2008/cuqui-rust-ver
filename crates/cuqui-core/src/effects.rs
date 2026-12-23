//! Browser sound effects (clicks, tab and Space switches).

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BrowserEffect {
    Click,
    Navigate,
    TabOpen,
    TabClose,
    SpaceSwitch,
}

impl BrowserEffect {
    pub const ALL: [Self; 5] = [
        Self::Click,
        Self::Navigate,
        Self::TabOpen,
        Self::TabClose,
        Self::SpaceSwitch,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Click => "Clicks",
            Self::Navigate => "Navigation",
            Self::TabOpen => "Tab opened",
            Self::TabClose => "Tab closed",
            Self::SpaceSwitch => "Space switch",
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::Click => 0,
            Self::Navigate => 1,
            Self::TabOpen => 2,
            Self::TabClose => 3,
            Self::SpaceSwitch => 4,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct EffectsSettings {
    pub enabled: bool,
    /// 0-100.
    pub volume: u8,
    enabled_effects: [bool; 5],
}

impl Default for EffectsSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            volume: 50,
            enabled_effects: [true; 5],
        }
    }
}

impl EffectsSettings {
    pub fn is_effect_enabled(&self, effect: BrowserEffect) -> bool {
        self.enabled_effects[effect.index()]
    }

    pub fn set_effect_enabled(&mut self, effect: BrowserEffect, enabled: bool) {
        self.enabled_effects[effect.index()] = enabled;
    }

    pub fn set_volume(&mut self, volume: u8) {
        self.volume = volume.min(100);
    }

    pub fn normalized_volume(&self) -> f32 {
        f32::from(self.volume) / 100.0
    }

    /// Whether a sound should be played for `effect` right now.
    pub fn should_play(&self, effect: BrowserEffect) -> bool {
        self.enabled && self.volume > 0 && self.is_effect_enabled(effect)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effects_are_off_by_default() {
        let settings = EffectsSettings::default();
        assert!(!settings.should_play(BrowserEffect::Click));
    }

    #[test]
    fn individual_effects_can_be_muted() {
        let mut settings = EffectsSettings::default();
        settings.enabled = true;
        assert!(settings.should_play(BrowserEffect::TabOpen));

        settings.set_effect_enabled(BrowserEffect::TabOpen, false);
        assert!(!settings.should_play(BrowserEffect::TabOpen));
        assert!(settings.should_play(BrowserEffect::TabClose));
    }

    #[test]
    fn volume_is_clamped() {
        let mut settings = EffectsSettings::default();
        settings.set_volume(200);
        assert_eq!(settings.volume, 100);
        assert_eq!(settings.normalized_volume(), 1.0);
    }
}
