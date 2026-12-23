//! Keyboard sound packs and settings.
//!
//! Playback is delegated to a [`SoundPlayer`] implementation so the model can
//! be tested without audio hardware. The shell can plug in a real backend
//! (rodio, or the embedded servoshell's audio) later.

/// A bundled sound pack, mirroring the packs shipped by the Gecko frontend.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SoundPack {
    pub id: String,
    pub name: String,
    pub description: String,
}

impl SoundPack {
    fn new(id: &str, name: &str, description: &str) -> Self {
        Self {
            id: id.to_string(),
            name: name.to_string(),
            description: description.to_string(),
        }
    }
}

pub fn builtin_packs() -> Vec<SoundPack> {
    vec![
        SoundPack::new(
            "cherrymx-blue-abs",
            "Cherry MX Blue",
            "Clicky mechanical switches",
        ),
        SoundPack::new(
            "cherrymx-brown-pbt",
            "Cherry MX Brown",
            "Tactile mechanical switches",
        ),
        SoundPack::new(
            "cherrymx-red-abs",
            "Cherry MX Red",
            "Linear mechanical switches",
        ),
        SoundPack::new(
            "topre-purple-hybrid-pbt",
            "Topre Purple Hybrid",
            "Thocky dome switches",
        ),
        SoundPack::new("model-fxt", "Model F XT", "Vintage buckling spring"),
        SoundPack::new("typewriter", "Typewriter", "Classic typewriter clacks"),
        SoundPack::new("eg-oreo", "EG Oreo", "Crisp custom switches"),
        SoundPack::new(
            "eg-crystal-purple",
            "EG Crystal Purple",
            "Glassy custom switches",
        ),
        SoundPack::new("nk-creams", "NK Creams", "Smooth creamy linears"),
        SoundPack::new("glorious-panda", "Glorious Panda", "Sharp tactile switches"),
        SoundPack::new("pop", "Pop", "Soft bubble pops"),
        SoundPack::new("click", "Click", "Minimal mouse clicks"),
    ]
}

pub fn find_pack(id: &str) -> Option<SoundPack> {
    builtin_packs().into_iter().find(|pack| pack.id == id)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundSample {
    Press,
    Release,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyPhase {
    Down,
    Up,
}

impl KeyPhase {
    pub fn sample(self) -> SoundSample {
        match self {
            Self::Down => SoundSample::Press,
            Self::Up => SoundSample::Release,
        }
    }
}

/// Anything that can actually make noise.
pub trait SoundPlayer {
    fn play(&self, pack_id: &str, sample: SoundSample, volume: f32);
}

/// Silent player used when audio is unavailable or disabled.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoopSoundPlayer;

impl SoundPlayer for NoopSoundPlayer {
    fn play(&self, _pack_id: &str, _sample: SoundSample, _volume: f32) {}
}

#[derive(Clone, Debug, PartialEq)]
pub struct KeyboardSoundSettings {
    pub enabled: bool,
    pub pack: String,
    /// 0-100.
    pub volume: u8,
}

impl Default for KeyboardSoundSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            pack: "cherrymx-blue-abs".to_string(),
            volume: 60,
        }
    }
}

impl KeyboardSoundSettings {
    pub fn set_pack(&mut self, id: &str) -> bool {
        if find_pack(id).is_some() {
            self.pack = id.to_string();
            true
        } else {
            false
        }
    }

    pub fn set_volume(&mut self, volume: u8) {
        self.volume = volume.min(100);
    }

    pub fn normalized_volume(&self) -> f32 {
        f32::from(self.volume) / 100.0
    }

    /// Plays the sound for a key event, if enabled.
    pub fn play(&self, player: &dyn SoundPlayer, phase: KeyPhase) {
        if self.enabled && self.volume > 0 {
            player.play(&self.pack, phase.sample(), self.normalized_volume());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    struct RecordingPlayer {
        events: RefCell<Vec<(String, SoundSample, f32)>>,
    }

    impl SoundPlayer for RecordingPlayer {
        fn play(&self, pack_id: &str, sample: SoundSample, volume: f32) {
            self.events
                .borrow_mut()
                .push((pack_id.to_string(), sample, volume));
        }
    }

    #[test]
    fn settings_validate_packs_and_clamp_volume() {
        let mut settings = KeyboardSoundSettings::default();
        assert!(settings.set_pack("typewriter"));
        assert!(!settings.set_pack("does-not-exist"));
        settings.set_volume(250);
        assert_eq!(settings.volume, 100);
        assert_eq!(settings.normalized_volume(), 1.0);
    }

    #[test]
    fn disabled_settings_play_nothing() {
        let player = RecordingPlayer::default();
        let settings = KeyboardSoundSettings::default();
        settings.play(&player, KeyPhase::Down);
        assert!(player.events.borrow().is_empty());
    }

    #[test]
    fn enabled_settings_forward_press_and_release() {
        let player = RecordingPlayer::default();
        let mut settings = KeyboardSoundSettings::default();
        settings.enabled = true;
        settings.set_pack("pop");
        settings.set_volume(50);

        settings.play(&player, KeyPhase::Down);
        settings.play(&player, KeyPhase::Up);

        let events = player.events.borrow();
        assert_eq!(events.len(), 2);
        assert_eq!(events[0], ("pop".to_string(), SoundSample::Press, 0.5));
        assert_eq!(events[1], ("pop".to_string(), SoundSample::Release, 0.5));
    }

    #[test]
    fn every_builtin_pack_has_a_unique_id() {
        let packs = builtin_packs();
        let mut ids: Vec<&str> = packs.iter().map(|pack| pack.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), packs.len());
        assert!(find_pack("model-fxt").is_some());
    }
}
