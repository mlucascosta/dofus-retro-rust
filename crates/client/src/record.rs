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
    /// The last turn of mine (`my_turns`) already recorded in the current fight.
    last_turn: Option<u32>,
    /// Files written so far, in order.
    pub written: Vec<PathBuf>,
}

/// What names the current step: changes when the screen, the map, the dialog question or the fight change.
pub fn step_name(app: &App) -> String {
    let screen = format!("{:?}", app.ui.screen).to_lowercase();
    let g = &app.game;
    let mut name = screen;
    if let Some(m) = &g.map {
        name.push_str(&format!("-map{}", m.id));
    }
    if let Some(d) = &g.dialog {
        match &d.question {
            Some(q) => name.push_str(&format!("-question{}", q.id)),
            None => name.push_str("-dialog"),
        }
    }
    if g.npc_menu.is_some() {
        name.push_str("-menu");
    }
    if let Some(w) = &app.ui.window {
        name.push_str(&format!("-window-{:?}", w.kind).to_lowercase());
    }
    if let Some(f) = &g.fight {
        name.push_str(&format!("-fight-{:?}", f.phase).to_lowercase());
        if let Some(c) = f.current {
            name.push_str(&format!("-turn{c}"));
        }
    }
    name
}

/// Entry screens that `--enter` confirms once each (account, server and character already chosen).
pub fn enters(screen: retro_game::ui::Screen) -> bool {
    use retro_game::ui::Screen;
    matches!(screen, Screen::Input | Screen::Servers | Screen::Characters | Screen::Creation)
}

/// True when a turn of mine has just started in the fight (one frame per turn, even if the step name did not change).
pub fn new_turn(last: &mut Option<u32>, in_fight: bool, my_turn: Option<u32>) -> bool {
    if !in_fight {
        *last = None;
        return false;
    }
    match my_turn {
        Some(n) if *last != Some(n) => {
            *last = Some(n);
            true
        }
        _ => false,
    }
}

/// How the process ends once the script is over: `None` while running, else the exit code (0 finished, 1 failed).
pub fn exit_code(outcome: &crate::script::Outcome) -> Option<u8> {
    use crate::script::Outcome;
    match outcome {
        Outcome::Running => None,
        Outcome::Finished => Some(0),
        Outcome::Failed(_) => Some(1),
    }
}

impl Recorder {
    pub fn new(folder: &Path, every_ms: u64) -> Self {
        Recorder {
            folder: folder.to_path_buf(),
            every_ms,
            next_ms: 0,
            count: 0,
            last_step: None,
            last_turn: None,
            written: Vec::new(),
        }
    }

    /// Writes a frame if the step changed or the interval passed. Returns the file written, if any.
    pub fn tick(&mut self, app: &mut App, now_ms: u64) -> std::io::Result<Option<PathBuf>> {
        let step = step_name(app);
        let changed = self.last_step.as_deref() != Some(step.as_str());
        let due = self.every_ms > 0 && now_ms >= self.next_ms;
        let mine = app.game.fight.as_ref().filter(|f| f.my_turn()).map(|f| f.my_turns);
        let turn = new_turn(&mut self.last_turn, app.game.fight.is_some(), mine);
        if !changed && !due && !turn {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::script::Outcome;

    #[test]
    fn a_frame_is_due_at_each_of_my_turns() {
        let mut last = None;
        assert!(!new_turn(&mut last, true, None));
        assert!(new_turn(&mut last, true, Some(1)));
        assert!(!new_turn(&mut last, true, Some(1)));
        assert!(new_turn(&mut last, true, Some(2)));
        assert!(!new_turn(&mut last, false, Some(2)));
        assert!(new_turn(&mut last, true, Some(1)));
    }

    #[test]
    fn the_exit_code_follows_the_outcome() {
        assert_eq!(exit_code(&Outcome::Running), None);
        assert_eq!(exit_code(&Outcome::Finished), Some(0));
        assert_eq!(exit_code(&Outcome::Failed("x".into())), Some(1));
    }
}
