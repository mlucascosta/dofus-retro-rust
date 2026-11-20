//! The character windows (C18): what each window lists and what a click on a row does.
//! Specification: `ESPECIFICACOES/17-personagem.md`.

use crate::resources::Resources;
use crate::state::GameState;
use crate::texts;
use crate::windows::{Kind, Window, WindowOutput};

/// Rows of a window (reserve drawing and clicks).
pub fn rows(kind: Kind, game: &GameState, rec: Option<&Resources>) -> Vec<String> {
    match kind {
        Kind::Spells => game
            .spells
            .iter()
            .map(|s| {
                let name =
                    rec.and_then(|r| r.lang.spells.get(&s.id)).map_or_else(|| s.id.to_string(), |x| x.name.clone());
                texts::spell_row(&name, s.level)
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// A click on row `row` (`right`: on the action column).
pub fn row_click(w: &mut Window, _game: &mut GameState, row: usize, _right: bool) -> WindowOutput {
    w.selected = Some(row);
    WindowOutput::default()
}
