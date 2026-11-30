//! The quest catalog in memory and the progress of each character (spec 41 §26). Names and sentences stay in the client
//! language.
//!
//! A quest keeps whether it belongs to the account, whether it can be done again, and its place in the list (empty when
//! the table does not set one). A step keeps its objectives, the neighbouring steps, the dialogue question when it has
//! one, and the reward. `QL` and `QS` read the progress kept here. That progress is written on the character record
//! (spec 49). A dialogue answer starts a quest on its first step (spec 41 §26). Opening the dialog with the NPC of a
//! type-1 objective marks that objective done. The other kinds, the reward and moving to the next step are later turns.

use retro_protocol::ids::CharacterId;
use retro_protocol::inventory::{QuestEntry, QuestStatus};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Mutex;

/// What a finished step gives. Empty means the step gives nothing. Granting it is a later turn (spec 19 §2).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Reward {
    pub xp: u64,
    pub kamas: u64,
    pub items: Vec<RewardItem>,
}

/// One item of a step reward: the model and how many.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RewardItem {
    pub model: u32,
    pub quantity: u32,
}

/// How an objective is met. Only talking to an NPC is met now (spec 19 §2, type 1). The other kinds wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectiveKind {
    /// Not one of the kinds this turn meets. Talking does not complete it.
    Later,
    /// Type 1: talk to the NPC of this model.
    Talk(u32),
}

/// One objective of a step. `QS` sends the id. `kind` says how it is met.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Objective {
    pub id: u32,
    pub kind: ObjectiveKind,
}

/// One step of a quest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub id: u32,
    pub objectives: Vec<Objective>,
    /// The previous step, when this one has a neighbour behind it.
    pub previous: Option<u32>,
    /// The next step, when this one has a neighbour ahead of it.
    pub next: Option<u32>,
    /// The dialogue question of the step, when it has one.
    pub question: Option<u32>,
    pub reward: Reward,
}

/// One quest in the catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quest {
    pub id: u32,
    /// The quest belongs to the account. Progress still stays on the character (spec 41 §26).
    pub account: bool,
    pub repeatable: bool,
    /// Place in the list. None leaves the `QL` order field empty.
    pub order: Option<u32>,
    pub steps: Vec<Step>,
}

/// Quests by id.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct QuestTable {
    quests: BTreeMap<u32, Quest>,
}

impl QuestTable {
    /// Puts `quest` in the table. A repeated quest, step or objective id, or a neighbour that is not another step of
    /// the same quest, refuses the whole quest and leaves the table as it was.
    pub fn insert(&mut self, quest: Quest) -> Result<(), String> {
        if self.quests.contains_key(&quest.id) {
            return Err(format!("quest {} is already in the table", quest.id));
        }
        let mut steps = BTreeSet::new();
        for step in &quest.steps {
            if !steps.insert(step.id) {
                return Err(format!("quest {} step {} is listed twice", quest.id, step.id));
            }
            let mut objectives = BTreeSet::new();
            for objective in &step.objectives {
                if !objectives.insert(objective.id) {
                    return Err(format!(
                        "quest {} step {} objective {} is listed twice",
                        quest.id, step.id, objective.id
                    ));
                }
            }
        }
        for step in &quest.steps {
            for (which, neighbour) in [("previous", step.previous), ("next", step.next)] {
                if let Some(id) = neighbour {
                    if id == step.id || !steps.contains(&id) {
                        return Err(format!(
                            "quest {} step {}: {which} {id} is not another step of this quest",
                            quest.id, step.id
                        ));
                    }
                }
            }
        }
        self.quests.insert(quest.id, quest);
        Ok(())
    }

    pub fn get(&self, id: u32) -> Option<&Quest> {
        self.quests.get(&id)
    }

    /// The step `step` of quest `quest`.
    pub fn step(&self, quest: u32, step: u32) -> Option<&Step> {
        self.get(quest)?.steps.iter().find(|s| s.id == step)
    }

    pub fn len(&self) -> usize {
        self.quests.len()
    }

    pub fn is_empty(&self) -> bool {
        self.quests.is_empty()
    }
}

/// Where one character is in one quest. The catalog stays in the table; this is only the progress.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestProgress {
    pub step: u32,
    /// Objectives of the current step that are already done.
    pub done: BTreeSet<u32>,
    pub finished: bool,
}

/// The catalog plus the progress of each character. A new character has none. Progress stays on the character even when
/// the catalog marks the quest as belonging to the account (spec 41 §26).
#[derive(Debug, Default)]
pub struct QuestBooks {
    table: QuestTable,
    progress: Mutex<HashMap<CharacterId, BTreeMap<u32, QuestProgress>>>,
}

impl QuestBooks {
    pub fn table_mut(&mut self) -> &mut QuestTable {
        &mut self.table
    }

    /// The progress of `character`, in quest id order, as the store keeps it (spec 49).
    pub fn saved(&self, character: CharacterId) -> Vec<store::QuestProgressRow> {
        let progress = self.progress.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let Some(have) = progress.get(&character) else {
            return Vec::new();
        };
        have.iter()
            .map(|(quest, prog)| store::QuestProgressRow {
                quest: *quest,
                step: prog.step,
                done: prog.done.iter().copied().collect(),
                finished: prog.finished,
            })
            .collect()
    }

    /// Puts back the progress a character record held. The catalog is left as it is. An empty list clears that character.
    pub fn restore(&self, rows: &[store::CharacterRow]) {
        let mut progress = self.progress.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        for row in rows {
            let id = CharacterId(row.number as i64);
            if row.quests.is_empty() {
                progress.remove(&id);
                continue;
            }
            let book = progress.entry(id).or_default();
            book.clear();
            for quest in &row.quests {
                book.insert(
                    quest.quest,
                    QuestProgress {
                        step: quest.step,
                        done: quest.done.iter().copied().collect(),
                        finished: quest.finished,
                    },
                );
            }
        }
    }

    /// Starts `quest` for `character` on the first step (the one with no previous neighbour). Objectives of that step
    /// start undone. A quest the catalog does not know, one with no such step, or one the character already has, does
    /// nothing. Returns the step when the quest started (spec 41 §26).
    pub fn begin(&self, character: CharacterId, quest_id: u32) -> Option<u32> {
        let step = self.table.get(quest_id)?.steps.iter().find(|step| step.previous.is_none())?.id;
        let mut progress = self.progress.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let book = progress.entry(character).or_default();
        if book.contains_key(&quest_id) {
            return None;
        }
        book.insert(quest_id, QuestProgress { step, done: BTreeSet::new(), finished: false });
        Some(step)
    }

    /// Marks every current-step objective that asks to talk to `npc` as done. Returns the quest ids that gained one,
    /// in id order, each once. A finished quest, an objective already done, another kind, another step, or a quest the
    /// catalog does not know, stays as it was. The step does not advance and the quest does not finish (spec 41 §26).
    pub fn talk(&self, character: CharacterId, npc: u32) -> Vec<u32> {
        let mut progress = self.progress.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let Some(book) = progress.get_mut(&character) else {
            return Vec::new();
        };
        let mut marked = Vec::new();
        for (quest_id, prog) in book.iter_mut() {
            if prog.finished {
                continue;
            }
            let Some(step) = self.table.step(*quest_id, prog.step) else {
                continue;
            };
            let mut gained = false;
            for objective in &step.objectives {
                if objective.kind == ObjectiveKind::Talk(npc) && prog.done.insert(objective.id) {
                    gained = true;
                }
            }
            if gained {
                marked.push(*quest_id);
            }
        }
        marked
    }

    /// Records `progress` for `quest` on `character`. A later set for the same quest replaces it.
    pub fn set(&self, character: CharacterId, quest: u32, progress: QuestProgress) {
        self.progress
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .entry(character)
            .or_default()
            .insert(quest, progress);
    }

    /// `QL` rows for `character`, in quest id order. A quest the catalog does not know is left out.
    pub fn entries(&self, character: CharacterId) -> Vec<QuestEntry> {
        let progress = self.progress.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let Some(have) = progress.get(&character) else {
            return Vec::new();
        };
        have.iter()
            .filter_map(|(id, prog)| {
                let quest = self.table.get(*id)?;
                let order = quest.order.map(|n| n.to_string()).unwrap_or_default();
                Some(QuestEntry {
                    id: *id,
                    finished: prog.finished,
                    rest: format!("{order};{};{}", u8::from(quest.account), u8::from(quest.repeatable)),
                })
            })
            .collect()
    }

    /// `QS` for `quest` when `character` has it and the step is in the catalog. None otherwise: the server stays quiet.
    pub fn status(&self, character: CharacterId, quest_id: u32) -> Option<QuestStatus> {
        let prog = {
            let progress = self.progress.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            progress.get(&character)?.get(&quest_id)?.clone()
        };
        let quest = self.table.get(quest_id)?;
        let step = self.table.step(quest_id, prog.step)?;
        let mut rest = vec![
            step.previous.map(|id| id.to_string()).unwrap_or_default(),
            step.next.map(|id| id.to_string()).unwrap_or_default(),
        ];
        if let Some(question) = step.question {
            rest.push(question.to_string());
        }
        Some(QuestStatus {
            quest: quest_id,
            flags: format!("{};{}", u8::from(quest.account), u8::from(quest.repeatable)),
            step: prog.step,
            objectives: step
                .objectives
                .iter()
                .map(|objective| (objective.id, prog.done.contains(&objective.id)))
                .collect(),
            rest,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The synthetic quest of spec 41 §26, plus an invented reward on step 11.
    fn sample() -> Quest {
        Quest {
            id: 1,
            account: false,
            repeatable: false,
            order: None,
            steps: vec![
                Step {
                    id: 10,
                    objectives: vec![
                        Objective { id: 100, kind: ObjectiveKind::Later },
                        Objective { id: 101, kind: ObjectiveKind::Later },
                    ],
                    previous: None,
                    next: Some(11),
                    question: None,
                    reward: Reward::default(),
                },
                Step {
                    id: 11,
                    objectives: vec![Objective { id: 102, kind: ObjectiveKind::Later }],
                    previous: Some(10),
                    next: None,
                    question: Some(500),
                    reward: Reward { xp: 40, kamas: 10, items: vec![RewardItem { model: 700, quantity: 1 }] },
                },
            ],
        }
    }

    #[test]
    fn the_table_keeps_the_synthetic_quest() {
        let mut table = QuestTable::default();
        assert!(table.is_empty());
        table.insert(sample()).expect("quest");
        assert_eq!(table.len(), 1);

        let quest = table.get(1).expect("quest 1");
        assert!(!quest.account);
        assert!(!quest.repeatable);
        assert_eq!(quest.order, None);

        let first = table.step(1, 10).expect("step 10");
        assert_eq!(first.objectives.iter().map(|o| o.id).collect::<Vec<_>>(), vec![100, 101]);
        assert_eq!(first.previous, None);
        assert_eq!(first.next, Some(11));
        assert_eq!(first.question, None);
        assert_eq!(first.reward, Reward::default());

        let second = table.step(1, 11).expect("step 11");
        assert_eq!(second.objectives, vec![Objective { id: 102, kind: ObjectiveKind::Later }]);
        assert_eq!(second.previous, Some(10));
        assert_eq!(second.next, None);
        assert_eq!(second.question, Some(500));
        assert_eq!(second.reward.xp, 40);
        assert_eq!(second.reward.kamas, 10);
        assert_eq!(second.reward.items, vec![RewardItem { model: 700, quantity: 1 }]);

        assert!(table.get(2).is_none());
        assert!(table.step(1, 12).is_none());
    }

    #[test]
    fn a_repeated_id_or_a_missing_neighbour_is_refused() {
        let mut table = QuestTable::default();
        table.insert(sample()).expect("quest");
        let err = table.insert(sample()).unwrap_err();
        assert!(err.contains("quest 1"), "{err}");
        assert_eq!(table.len(), 1, "a refusal leaves the table as it was");

        let mut twice = sample();
        twice.id = 2;
        twice.steps[0].objectives.push(Objective { id: 100, kind: ObjectiveKind::Later });
        let err = table.insert(twice).unwrap_err();
        assert!(err.contains("objective 100"), "{err}");

        let mut missing = sample();
        missing.id = 3;
        missing.steps[0].next = Some(99);
        let err = table.insert(missing).unwrap_err();
        assert!(err.contains("next 99"), "{err}");
        assert!(table.get(3).is_none());
    }

    #[test]
    fn begin_puts_the_character_on_the_first_step() {
        let mut books = QuestBooks::default();
        books.table_mut().insert(sample()).expect("quest");
        let who = CharacterId(1);
        assert_eq!(books.begin(who, 1), Some(10));
        let status = books.status(who, 1).expect("started");
        assert_eq!(status.step, 10);
        assert_eq!(status.objectives, vec![(100, false), (101, false)]);
        assert!(!books.entries(who)[0].finished);
        assert_eq!(books.begin(who, 1), None, "already started");
        assert_eq!(books.status(who, 1).expect("still there").step, 10);
        assert_eq!(books.begin(who, 9), None, "not in the table");

        let mut cycle = sample();
        cycle.id = 2;
        cycle.steps[0].previous = Some(11);
        books.table_mut().insert(cycle).expect("quest");
        assert_eq!(books.begin(who, 2), None, "no step without a previous neighbour");
        assert!(books.status(who, 2).is_none());
    }

    #[test]
    fn talking_to_the_npc_marks_only_that_objective() {
        let mut books = QuestBooks::default();
        let mut quest = sample();
        quest.steps[0].objectives[0].kind = ObjectiveKind::Talk(7001);
        quest.steps[1].objectives[0].kind = ObjectiveKind::Talk(7001);
        books.table_mut().insert(quest).expect("quest");
        let who = CharacterId(1);
        assert!(books.talk(who, 7001).is_empty(), "no quest yet");
        books.begin(who, 1);

        assert!(books.talk(who, 7002).is_empty(), "another npc");
        assert_eq!(books.status(who, 1).expect("step").objectives, vec![(100, false), (101, false)]);
        assert_eq!(books.talk(who, 7001), vec![1]);
        assert_eq!(books.status(who, 1).expect("step").objectives, vec![(100, true), (101, false)]);
        assert_eq!(books.saved(who)[0].done, vec![100], "the same npc on the next step stays open");
        assert!(books.talk(who, 7001).is_empty(), "already done");

        books.set(who, 1, QuestProgress { step: 10, done: BTreeSet::new(), finished: true });
        assert!(books.talk(who, 7001).is_empty(), "a finished quest stays as it was");
        assert!(books.saved(who)[0].done.is_empty());
    }
}
