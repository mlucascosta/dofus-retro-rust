//! The menu of an interactive object as a model: the skills it offers to the jobs of the character, the state of the
//! object, the time left of the skill in use, and the request sent when one is chosen. It reads the state the client
//! keeps (`JS`/`JX`, `GDF`, `GA501`); no pixels.

use crate::state::{GameState, Output};
use crate::texts;
use retro_data::typed_lang::GameLang;
use retro_protocol::map::object_state;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillRow {
    pub skill: u32,
    pub name: String,
    pub job: u32,
    pub job_name: String,
    pub job_level: u32,
    /// Experience where the level starts, now, and where the next level starts.
    pub job_experience: (i64, i64, i64),
}

impl SkillRow {
    pub fn text(&self) -> String {
        texts::gather_skill_row(&self.name, &self.job_name, self.job_level)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectStatus {
    Ready,
    /// Taken by a skill in use.
    InUse,
    /// Cut, picked or still coming back.
    Spent,
}

impl ObjectStatus {
    pub fn text(self) -> &'static str {
        match self {
            ObjectStatus::Ready => texts::GATHER_READY,
            ObjectStatus::InUse => texts::GATHER_IN_USE,
            ObjectStatus::Spent => texts::GATHER_SPENT,
        }
    }
}

/// The skill of the character running on the object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Waiting {
    pub remaining_ms: u64,
    pub total_ms: u64,
}

impl Waiting {
    /// How much of the time went, between 0 and 1.
    pub fn fraction(&self) -> f32 {
        if self.total_ms == 0 {
            return 1.0;
        }
        (1.0 - self.remaining_ms as f32 / self.total_ms as f32).clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GatherPanel {
    pub cell: i32,
    pub object: String,
    pub status: ObjectStatus,
    /// What the object offers to the jobs of the character, in the order of the lang.
    pub skills: Vec<SkillRow>,
    pub waiting: Option<Waiting>,
}

impl GatherPanel {
    /// The menu of the object on `cell`; none when the cell has no object of the lang or none of its skills is one of
    /// the character's jobs.
    pub fn build(game: &GameState, cell: i32, lang: &GameLang) -> Option<Self> {
        let (object, offered) = game.object_at(cell)?;
        let skills: Vec<SkillRow> = offered
            .iter()
            .filter_map(|&skill| {
                let (job, j) = game.jobs.iter().find(|(_, j)| j.skills.iter().any(|k| k.skill == skill))?;
                Some(SkillRow {
                    skill,
                    name: lang.skills.get(&skill).map_or_else(|| texts::unknown_text(skill), |s| s.name.clone()),
                    job: *job,
                    job_name: lang.jobs.get(job).cloned().unwrap_or_else(|| texts::unknown_text(*job)),
                    job_level: j.level,
                    job_experience: j.experience,
                })
            })
            .collect();
        if skills.is_empty() {
            return None;
        }
        let waiting = game
            .gathering
            .as_ref()
            .filter(|g| i32::from(g.cell) == cell)
            .map(|g| Waiting { remaining_ms: g.until_ms.saturating_sub(game.now_ms), total_ms: g.duration_ms });
        let state = u16::try_from(cell).ok().and_then(|c| game.objects.get(&c));
        // the state the server gave the object wins over the wait of the client, which may end after the stump shows
        let status = match state.map(|o| o.state) {
            Some(object_state::LOCKED | object_state::IN_USE) => ObjectStatus::InUse,
            None if waiting.is_some() => ObjectStatus::InUse,
            Some(object_state::READY) | None if state.is_none_or(|o| o.interactive != Some(false)) => {
                ObjectStatus::Ready
            }
            _ => ObjectStatus::Spent,
        };
        Some(GatherPanel { cell, object: object.clone(), status, skills, waiting })
    }

    /// Choosing the skill in row `index`: the walk next to the object and, at its end, the request (what the game
    /// state sends); nothing while the object is not ready or the character is busy.
    pub fn choose(&self, game: &mut GameState, index: usize) -> Vec<Output> {
        match self.skills.get(index) {
            Some(row) => game.use_skill_on(self.cell, row.skill),
            None => vec![],
        }
    }
}
