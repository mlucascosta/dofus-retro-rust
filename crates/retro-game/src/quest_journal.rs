//! The quest journal as a model: quests in progress and finished, and the current step with its objectives for the
//! picked one, from the quest state the client keeps (`QL`/`QS`). No pixels: the windows draw it.

use crate::dialog::fill;
use crate::texts;
use retro_data::typed_lang::{Npcs, Quests};
use retro_protocol::inventory::{QuestEntry, QuestStatus};
use std::collections::BTreeMap;

/// Kind of objective whose first value is an NPC number ("talk to").
pub const OBJECTIVE_TALK: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestRow {
    pub id: u32,
    pub name: String,
    pub finished: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectiveRow {
    pub text: String,
    pub done: bool,
}

/// The picked quest: where it stands now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestDetail {
    pub id: u32,
    pub name: String,
    pub step_name: String,
    pub description: String,
    pub objectives: Vec<ObjectiveRow>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestJournal {
    pub in_progress: Vec<QuestRow>,
    pub finished: Vec<QuestRow>,
    /// None until the server told the status of the picked quest.
    pub detail: Option<QuestDetail>,
}

/// A line of the list: the heading of a section, or a quest under it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JournalLine {
    Header(&'static str),
    Quest(QuestRow),
}

/// Text of an objective: the text of its kind with its values in it. An objective of the "talk to" kind names the
/// NPC; the other values stay as they came.
pub fn objective_text(quests: &Quests, npcs: &Npcs, id: u32) -> String {
    let Some(o) = quests.objectives.get(&id) else { return texts::unknown_text(id) };
    let Some(template) = quests.objective_texts.get(&o.kind) else { return texts::unknown_text(id) };
    let params: Vec<String> = o
        .params
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let npc = p.parse::<u32>().ok().and_then(|n| npcs.npcs.get(&n)).map(|n| n.name.clone());
            match (o.kind, i, npc) {
                (OBJECTIVE_TALK, 0, Some(name)) if !name.is_empty() => name,
                _ => p.clone(),
            }
        })
        .collect();
    fill(template, &params)
}

impl QuestJournal {
    /// The list, in the order it is drawn: "in progress" then "finished", each with its heading when it has quests.
    pub fn lines(&self) -> Vec<JournalLine> {
        let mut v = Vec::new();
        for (title, rows) in [(texts::QUESTS_IN_PROGRESS, &self.in_progress), (texts::QUESTS_FINISHED, &self.finished)]
        {
            if !rows.is_empty() {
                v.push(JournalLine::Header(title));
                v.extend(rows.iter().cloned().map(JournalLine::Quest));
            }
        }
        v
    }

    /// The quest at line `row` of [`Self::lines`] (none on a heading).
    pub fn quest_at(&self, row: usize) -> Option<u32> {
        match self.lines().into_iter().nth(row)? {
            JournalLine::Quest(q) => Some(q.id),
            JournalLine::Header(_) => None,
        }
    }

    pub fn build(
        list: &[QuestEntry],
        status: &BTreeMap<u32, QuestStatus>,
        quests: &Quests,
        npcs: &Npcs,
        picked: Option<u32>,
    ) -> Self {
        let name = |id| quests.names.get(&id).cloned().unwrap_or_else(|| texts::unknown_text(id));
        let row = |q: &QuestEntry| QuestRow { id: q.id, name: name(q.id), finished: q.finished };
        let (finished, in_progress) = list.iter().map(row).partition(|r: &QuestRow| r.finished);
        let detail = picked.and_then(|id| status.get(&id)).map(|st| {
            let step = quests.steps.get(&st.step);
            QuestDetail {
                id: st.quest,
                name: name(st.quest),
                step_name: step.map(|s| s.name.clone()).unwrap_or_default(),
                description: step.map(|s| s.description.clone()).unwrap_or_default(),
                objectives: st
                    .objectives
                    .iter()
                    .map(|(o, done)| ObjectiveRow { text: objective_text(quests, npcs, *o), done: *done })
                    .collect(),
            }
        });
        QuestJournal { in_progress, finished, detail }
    }
}
