//! Windowless recording (`31-tutorial.md` §6): while the application runs without a window, writes a PNG frame
//! each time the step changes (screen, map, dialog question, fight phase) and, besides that, every `every_ms`.
//! The frames are the same ones the window would present; nothing is opened on the screen.

use crate::app::App;
use std::path::{Path, PathBuf};

pub struct Recorder {
    folder: PathBuf,
    every_ms: u64,
    next_ms: u64,
    count: u32,
    last_step: Option<String>,
    /// Files written so far, in order.
    pub written: Vec<PathBuf>,
}

/// What names the current step: changes when the screen, the map, the dialog question or the fight change.
pub fn step_name(app: &App) -> String {
    let screen = format!("{:?}", app.ui.screen).to_lowercase();
    let g = &app.game;
    let mut name = screen;
    if let Some(m) = &g.map {
        name.push_str(&format!("-mapa{}", m.id));
    }
    if let Some(d) = &g.dialog {
        match &d.question {
            Some(q) => name.push_str(&format!("-pergunta{}", q.id)),
            None => name.push_str("-dialogo"),
        }
    }
    if g.npc_menu.is_some() {
        name.push_str("-menu");
    }
    if let Some(w) = &app.ui.window {
        name.push_str(&format!("-janela-{:?}", w.kind).to_lowercase());
    }
    if let Some(f) = &g.fight {
        name.push_str(&format!("-luta-{:?}", f.phase).to_lowercase());
        if let Some(c) = f.current {
            name.push_str(&format!("-vez{c}"));
        }
    }
    name
}

/// Entry screens that `--enter` confirms once each (account, server and character already chosen).
pub fn enters(screen: retro_game::ui::Screen) -> bool {
    use retro_game::ui::Screen;
    matches!(screen, Screen::Input | Screen::Servers | Screen::Characters | Screen::Creation)
}

impl Recorder {
    pub fn new(folder: &Path, every_ms: u64) -> Self {
        Recorder { folder: folder.to_path_buf(), every_ms, next_ms: 0, count: 0, last_step: None, written: Vec::new() }
    }

    /// Writes a frame if the step changed or the interval passed. Returns the file written, if any.
    pub fn tick(&mut self, app: &mut App, now_ms: u64) -> std::io::Result<Option<PathBuf>> {
        let step = step_name(app);
        let changed = self.last_step.as_deref() != Some(step.as_str());
        let due = self.every_ms > 0 && now_ms >= self.next_ms;
        if !changed && !due {
            return Ok(None);
        }
        self.last_step = Some(step.clone());
        self.next_ms = now_ms + self.every_ms;
        self.write(app, &step).map(Some)
    }

    /// Writes the frame of the moment, whatever the step (used at the end of the run).
    pub fn write(&mut self, app: &mut App, step: &str) -> std::io::Result<PathBuf> {
        std::fs::create_dir_all(&self.folder)?;
        self.count += 1;
        let file = self.folder.join(format!("{:04}-{step}.png", self.count));
        std::fs::write(&file, retro_data::png::write(app.frame()))?;
        self.written.push(file.clone());
        Ok(file)
    }
}
