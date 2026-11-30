//! The quest catalog in memory (spec 41 §26). Names and sentences stay in the client language.
//!
//! A quest keeps whether it belongs to the account, whether it can be done again, and its place in the list (empty when
//! the table does not set one). A step keeps its objectives, the neighbouring steps, the dialogue question when it has
//! one, and the reward. Progress, `QL` and `QS`, starting a quest and granting the reward are later turns.

use std::collections::{BTreeMap, BTreeSet};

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

/// One objective of a step. The table keeps the id; the kind is a later turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Objective {
    pub id: u32,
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
                    objectives: vec![Objective { id: 100 }, Objective { id: 101 }],
                    previous: None,
                    next: Some(11),
                    question: None,
                    reward: Reward::default(),
                },
                Step {
                    id: 11,
                    objectives: vec![Objective { id: 102 }],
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
        assert_eq!(second.objectives, vec![Objective { id: 102 }]);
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
        twice.steps[0].objectives.push(Objective { id: 100 });
        let err = table.insert(twice).unwrap_err();
        assert!(err.contains("objective 100"), "{err}");

        let mut missing = sample();
        missing.id = 3;
        missing.steps[0].next = Some(99);
        let err = table.insert(missing).unwrap_err();
        assert!(err.contains("next 99"), "{err}");
        assert!(table.get(3).is_none());
    }
}
