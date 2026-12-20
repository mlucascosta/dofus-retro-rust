//! Real sound (`sound` feature): rodio. Music and ambience background loop, effects play once.

use crate::app::SoundPlayer;
use retro_game::sound::SoundCommand;
use rodio::{Decoder, OutputStream, OutputStreamBuilder, Sink};
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

pub struct RodioPlayer {
    out: OutputStream,
    music: Option<Sink>,
    ambience: Vec<Sink>,
    /// Master volume (0.0 to 1.0) applied over every sound's own volume.
    master: f32,
}

impl RodioPlayer {
    pub fn new(master: f32) -> Result<Self, String> {
        let mut out = OutputStreamBuilder::open_default_stream().map_err(|e| e.to_string())?;
        out.log_on_drop(false);
        Ok(RodioPlayer { out, music: None, ambience: Vec::new(), master: master.clamp(0.0, 1.0) })
    }

    fn looping(&self, file: &Path, volume: f32) -> Option<Sink> {
        let f = BufReader::new(File::open(file).ok()?);
        let font = Decoder::new_looped(f).ok()?;
        let s = Sink::connect_new(self.out.mixer());
        s.set_volume(volume * self.master);
        s.append(font);
        Some(s)
    }
}

impl SoundPlayer for RodioPlayer {
    fn play(&mut self, c: &SoundCommand) {
        match c {
            SoundCommand::Music { file, looped, volume, .. } => {
                if let Some(m) = self.music.take() {
                    m.stop();
                }
                self.music = if *looped {
                    self.looping(file, *volume)
                } else {
                    let s = Sink::connect_new(self.out.mixer());
                    s.set_volume(*volume * self.master);
                    if let Some(d) = File::open(file).ok().and_then(|f| Decoder::try_from(f).ok()) {
                        s.append(d);
                    }
                    Some(s)
                };
            }
            SoundCommand::AmbienceBackground { sounds } => {
                for s in self.ambience.drain(..) {
                    s.stop();
                }
                for (_, file, volume) in sounds {
                    if let Some(s) = self.looping(file, *volume) {
                        self.ambience.push(s);
                    }
                }
            }
            SoundCommand::Effect { file, volume, .. } => {
                if let Some(d) = File::open(file).ok().and_then(|f| Decoder::try_from(f).ok()) {
                    let s = Sink::connect_new(self.out.mixer());
                    s.set_volume(*volume * self.master);
                    s.append(d);
                    s.detach();
                }
            }
        }
    }
}
