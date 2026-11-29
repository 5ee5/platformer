//! Playing the synthesized sounds (synth.rs) through macroquad's audio. This is the only
//! module that touches `macroquad::audio`.
//!
//! If the sound device can't be opened, macroquad's audio thread stops and every sound
//! simply doesn't play: the game keeps running, silently.

use std::collections::HashMap;

use macroquad::audio::{load_sound_from_bytes, play_sound, set_sound_volume, stop_sound, PlaySoundParams, Sound};

use crate::game::GameEvent;
use crate::synth::{self, Sfx};
use crate::theme::Scene;
use crate::tuning::{MUSIC_VOLUME, SFX_VOLUME};

pub struct Audio {
    effects: HashMap<Sfx, Sound>,
    /// One looping tune per scene, in `Scene` order.
    music: Vec<Sound>,
    /// Which scene's music is playing, if any.
    playing: Option<Scene>,
    muted: bool,
}

fn scene_index(scene: Scene) -> usize {
    match scene {
        Scene::DuskRuins => 0,
        Scene::Beach => 1,
        Scene::LavaCaves => 2,
        Scene::SkyCity => 3,
    }
}

impl Audio {
    /// Synthesize every sound and hand it to macroquad. Returns None (and the game runs
    /// silently) if loading fails.
    pub async fn load(muted: bool) -> Option<Audio> {
        let mut effects = HashMap::new();
        for effect in synth::ALL_SFX {
            effects.insert(effect, load(&synth::sfx(effect)).await?);
        }
        let mut music = Vec::new();
        for tune in synth::music() {
            music.push(load(&tune).await?);
        }
        Some(Audio { effects, music, playing: None, muted })
    }

    pub fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
        if let Some(scene) = self.playing {
            set_sound_volume(&self.music[scene_index(scene)], self.music_volume());
        }
    }

    fn music_volume(&self) -> f32 {
        if self.muted {
            0.0
        } else {
            MUSIC_VOLUME
        }
    }

    /// Make sure `scene`'s tune is the one playing. Call every frame; it only does
    /// anything when the scene changes.
    pub fn set_scene(&mut self, scene: Scene) {
        if self.playing == Some(scene) {
            return;
        }
        if let Some(old) = self.playing {
            stop_sound(&self.music[scene_index(old)]);
        }
        // The music keeps playing at zero volume while muted, so unmuting picks up
        // where it would have been.
        play_sound(&self.music[scene_index(scene)], PlaySoundParams { looped: true, volume: self.music_volume() });
        self.playing = Some(scene);
    }

    pub fn play_event(&self, event: &GameEvent) {
        let effect = match event {
            GameEvent::Jump => Sfx::Jump,
            GameEvent::Land => Sfx::Land,
            GameEvent::Coin => Sfx::Coin,
            GameEvent::Stomp => Sfx::Stomp,
            GameEvent::Death => Sfx::Death,
            GameEvent::Checkpoint => Sfx::Checkpoint,
            GameEvent::LevelComplete { .. } => Sfx::LevelComplete,
            GameEvent::Won => Sfx::Won,
            GameEvent::MenuMove => Sfx::MenuMove,
            GameEvent::MenuStart => Sfx::MenuStart,
        };
        if !self.muted {
            play_sound(&self.effects[&effect], PlaySoundParams { looped: false, volume: SFX_VOLUME });
        }
    }
}

async fn load(samples: &[f32]) -> Option<Sound> {
    match load_sound_from_bytes(&synth::wav(samples)).await {
        Ok(sound) => Some(sound),
        Err(e) => {
            eprintln!("warning: couldn't load a sound ({e:?}); playing without sound");
            None
        }
    }
}
