//! The fight interface as a model (C19): what the panel shows, in logical terms, from the fight state the client
//! already keeps (`fight::FightState`, fed by the server messages). No pixels: the shell draws it.

use crate::fight::{FightPhase, FightState};
use crate::grid::Grid;
use crate::texts;
use retro_data::typed_lang::SpellLevel;

/// One fighter on the timeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineEntry {
    pub id: i64,
    pub life: i64,
    pub max_life: i64,
    pub current: bool,
}

/// One character line of the end panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndRow {
    pub id: i64,
    pub name: String,
    pub level: i64,
    pub xp_won: i64,
    pub kamas_won: i64,
    /// Items won: model and quantity.
    pub items: Vec<(u32, u32)>,
}

/// The end of the fight: winners (alive at the end) and losers (dead), from the server's end text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndPanel {
    /// Whether I am among the winners.
    pub won: bool,
    pub winners: Vec<EndRow>,
    pub losers: Vec<EndRow>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FightPanel {
    pub phase: FightPhase,
    /// Placement: the cells of my team still free for me to stand on (mine included).
    pub placement_cells: Vec<i32>,
    /// Placement: the cells of the other team.
    pub enemy_placement_cells: Vec<i32>,
    /// Placement: whether I pressed ready.
    pub ready: bool,
    /// Whose turn it is.
    pub current: Option<i64>,
    pub my_turn: bool,
    pub seconds_left: Option<u64>,
    pub ap: i64,
    pub mp: i64,
    /// The spell chosen in the bar, and where it can be cast now.
    pub selected_spell: Option<u32>,
    pub range_cells: Vec<i32>,
    pub timeline: Vec<TimelineEntry>,
    pub end: Option<EndPanel>,
}

impl FightPanel {
    /// `level` is the chosen spell's current level (when the language data knows it); `grid` is the map's.
    pub fn build(f: &FightState, grid: Option<&Grid>, level: Option<&SpellLevel>, now_ms: u64) -> Self {
        let placement_cells = if f.phase == FightPhase::Placement {
            let taken = f.occupied(f.me);
            f.places[usize::from(f.my_team.min(1))].iter().copied().filter(|c| !taken.contains(c)).collect()
        } else {
            Vec::new()
        };
        let enemy_placement_cells = if f.phase == FightPhase::Placement {
            f.places[usize::from(1 - f.my_team.min(1))].clone()
        } else {
            Vec::new()
        };
        let range_cells = match (grid, level, f.selected_spell) {
            (Some(g), Some(l), Some(_)) if f.my_turn() => f.castable(g, l),
            _ => Vec::new(),
        };
        let order: Vec<i64> = if f.order.is_empty() { f.fighters.keys().copied().collect() } else { f.order.clone() };
        let timeline = order
            .into_iter()
            .filter_map(|id| f.fighters.get(&id).filter(|x| !x.dead))
            .map(|x| TimelineEntry { id: x.id, life: x.life, max_life: x.max_life, current: f.current == Some(x.id) })
            .collect();
        let me = f.my_fighter();
        FightPanel {
            phase: f.phase,
            placement_cells,
            enemy_placement_cells,
            ready: me.is_some_and(|x| x.ready),
            current: f.current,
            my_turn: f.my_turn(),
            seconds_left: f.turn_ends_ms.map(|e| e.saturating_sub(now_ms) / 1000),
            ap: me.map_or(0, |x| x.ap),
            mp: me.map_or(0, |x| x.mp),
            selected_spell: f.selected_spell.filter(|_| f.my_turn()),
            range_cells,
            timeline,
            end: Self::end_panel(f),
        }
    }

    fn end_panel(f: &FightState) -> Option<EndPanel> {
        let end = f.end.as_ref()?;
        let row = |e: &retro_protocol::fight::FightEndEntry| EndRow {
            id: e.id,
            name: e.name.clone(),
            level: e.level,
            xp_won: e.xp_won,
            kamas_won: e.kamas_won,
            items: retro_protocol::fight::read_items(&e.items),
        };
        let winners: Vec<EndRow> = end.entries.iter().filter(|e| !e.dead).map(row).collect();
        let losers: Vec<EndRow> = end.entries.iter().filter(|e| e.dead).map(row).collect();
        Some(EndPanel { won: winners.iter().any(|r| r.id == f.me), winners, losers })
    }
}

impl EndPanel {
    /// The panel as lines of text; `item_name` gives the name of an item model.
    pub fn lines(&self, item_name: impl Fn(u32) -> String) -> Vec<String> {
        let mut out = vec![texts::fight_end_title(self.won).to_owned()];
        for (title, rows) in [(texts::FIGHT_END_WINNERS, &self.winners), (texts::FIGHT_END_LOSERS, &self.losers)] {
            if rows.is_empty() {
                continue;
            }
            out.push(title.to_owned());
            for r in rows {
                out.push(texts::fight_end_row(&r.name, r.level, r.xp_won, r.kamas_won));
                if !r.items.is_empty() {
                    let names: Vec<String> = r.items.iter().map(|(m, q)| format!("{} x{q}", item_name(*m))).collect();
                    out.push(texts::fight_items_won(&names));
                }
            }
        }
        out
    }
}
