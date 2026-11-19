//! Sound (C21), only the choice: which music, which ambience and which effect to play, and when. Whoever actually
//! plays (the shell with audio) receives a [`SoundCommand`] with the file path. Rule in `ESPECIFICACOES/07-sons.md`.

use crate::resources::Resources;
use retro_data::sound::MapTrack;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq)]
pub enum SoundCommand {
    /// Changes the music (looping when the index says so).
    Music { id: String, file: PathBuf, looped: bool, volume: f32 },
    /// Changes the ambience background (looping sounds; empty list = silence).
    AmbienceBackground { sounds: Vec<(String, PathBuf, f32)> },
    /// Plays an effect once.
    Effect { id: String, file: PathBuf, volume: f32 },
}

/// Decides what to play. Deterministic: the roll of the sporadic sounds uses a seed.
#[derive(Debug, Clone)]
pub struct SoundDirector {
    pub current_music: Option<u32>,
    pub current_ambience: Option<u32>,
    next_sporadic_ms: Option<u64>,
    rng: u64,
}

impl SoundDirector {
    pub fn new(seed: u64) -> Self {
        SoundDirector { current_music: None, current_ambience: None, next_sporadic_ms: None, rng: seed | 1 }
    }

    fn roll(&mut self, n: u64) -> u64 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        self.rng % n.max(1)
    }

    fn schedule(&mut self, rec: &Resources, now_ms: u64) {
        self.next_sporadic_ms = self.current_ambience.and_then(|n| rec.sounds.ambience(n)).map(|a| {
            let (min, max) = (a.interval_s.0.max(0.5), a.interval_s.1.max(a.interval_s.0.max(0.5)));
            let ms = (min * 1000.0) as u64 + self.roll(((max - min) * 1000.0) as u64 + 1);
            now_ms + ms
        });
    }

    /// When a map finishes loading: music and ambience with number > 0 replace what is playing; 0 keeps it.
    pub fn map_loaded(&mut self, rec: &Resources, track: MapTrack, now_ms: u64) -> Vec<SoundCommand> {
        let mut out = Vec::new();
        if let Some(m) = track.music.filter(|m| Some(*m) != self.current_music) {
            if let Some(s) = rec.sounds.music(m) {
                if let Some(file) = rec.sound_file(&s.id) {
                    out.push(SoundCommand::Music {
                        id: s.id.clone(),
                        file,
                        looped: true,
                        volume: f32::from(s.volume) / 100.0,
                    });
                    self.current_music = Some(m);
                }
            }
        }
        if let Some(n) = track.ambience.filter(|n| Some(*n) != self.current_ambience) {
            if let Some(a) = rec.sounds.ambience(n) {
                let sounds = a
                    .background
                    .iter()
                    .filter_map(|id| {
                        let v = rec.sounds.sound(id).map_or(1.0, |s| f32::from(s.volume) / 100.0);
                        Some((id.clone(), rec.sound_file(id)?, v))
                    })
                    .collect();
                out.push(SoundCommand::AmbienceBackground { sounds });
                self.current_ambience = Some(n);
                self.schedule(rec, now_ms);
            }
        }
        out
    }

    /// Effect requested by an animation event (by index id; without id, by name).
    pub fn effect(&self, rec: &Resources, id: Option<&str>, name: &str) -> Option<SoundCommand> {
        let s = match id {
            Some(i) => rec.sounds.sound(i),
            None => rec.sounds.by_name(name),
        }?;
        Some(SoundCommand::Effect {
            id: s.id.clone(),
            file: rec.sound_file(&s.id)?,
            volume: f32::from(s.volume) / 100.0,
        })
    }

    /// Advances the clock: sporadic ambience sounds, rolled within the ambience interval.
    pub fn advance(&mut self, rec: &Resources, now_ms: u64) -> Vec<SoundCommand> {
        let mut out = Vec::new();
        if self.next_sporadic_ms.is_some_and(|t| now_ms >= t) {
            if let Some(a) = self.current_ambience.and_then(|n| rec.sounds.ambience(n)).cloned() {
                if !a.sporadic.is_empty() {
                    let i = self.roll(a.sporadic.len() as u64) as usize;
                    if let Some(c) = self.effect(rec, Some(&a.sporadic[i]), "") {
                        out.push(c);
                    }
                }
            }
            self.schedule(rec, now_ms);
        }
        out
    }
}
