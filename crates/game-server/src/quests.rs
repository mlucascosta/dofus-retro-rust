//! The quest catalog in memory and the progress of each character (spec 41 §26). Names and sentences stay in the client
//! language.
//!
//! A quest keeps whether it belongs to the account, whether it can be done again, and its place in the list (empty when
//! the table does not set one). A step keeps its objectives, the neighbouring steps, the dialogue question when it has
//! one, and the reward. `QL` and `QS` read the progress kept here. That progress is written on the character record
//! (spec 49). A dialogue answer starts a quest on its first step (spec 41 §26). Quests the reference never starts begin
//! from `missoes-inicio.txt`, a rule of this port (author 20/12/2026, spec 46 §28): one dialog starts at most one, and
//! the talk that starts an `npc` quest does not mark it. Opening the dialog with the NPC of a
//! type-1 objective marks that objective done. Opening it with the NPC of a deliver-item objective, when the bag holds
//! enough, marks that objective too. Winning a fight, with or without mates, against enough monsters of a model marks that objective
//! too. Arriving on the map an objective asks to discover marks that objective too. Completing every objective of the
//! step grants its reward, and the last step finishes the quest. A quest can name another that must be finished first.
//! A dialogue answer moves a completed step on to the next one. The other kinds are later turns.

use retro_protocol::ids::CharacterId;
use retro_protocol::inventory::{QuestEntry, QuestStatus};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Mutex;

/// What a finished step gives. Empty means the step gives nothing. It is granted once, when every objective of the
/// step is done (spec 41 §26).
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

/// How an objective is met. Talking, delivering, defeating monsters and discovering a map are met now
/// (spec 41 §26). The other kinds wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectiveKind {
    /// Not one of the kinds this turn meets. Talking, delivering, winning a fight and arriving on a map do not
    /// complete it.
    Later,
    /// Type 0 with no rule of its own and no NPC to open the dialog with (see [`resolve_generic`]).
    Generic,
    /// Type 1: talk to the NPC of this model (spec 19 §2).
    Talk(u32),
    /// Deliver `count` of `model` to the NPC of this model.
    Bring { npc: u32, model: u32, count: u32 },
    /// Type 2: show `count` of `model` to the NPC of this model. The bag keeps the items.
    Show { npc: u32, model: u32, count: u32 },
    /// Type 12: bring the souls of `count` monsters of `monster` to the NPC of this model. The game has no soul stone
    /// check yet, so only a caller that already checked the bag meets it ([`QuestBooks::deliver`]).
    BringSouls { npc: u32, monster: u32, count: u32 },
    /// Defeat `count` monsters of `model` while the character is the only one in the fight.
    Defeat { model: u32, count: u32 },
    /// Arrive on this map by a map change. Creating the game there does not meet it.
    Discover(u32),
    /// Arrive on any of these maps (a sub-area the pack names by text only, spec 41 §26 stand-in table).
    DiscoverAny(&'static [u32]),
    /// Arrive on any map at these world coordinates (the pack names no map id), in the super-area the character
    /// comes from when both are known (spec 46 §28). Needs the map positions of [`QuestBooks::set_positions`].
    DiscoverAt { x: i32, y: i32 },
    /// Arrive on any map of this area (type 5): the area of the map is the one of its sub-area in the language file
    /// (spec 41 §26). Needs the areas of [`QuestBooks::set_areas`].
    DiscoverArea(u32),
    /// Type 0, a generic objective met by opening the dialog with the NPC of this model (spec 41 §26 stand-in table).
    OnOpen(u32),
    /// Type 0, a generic objective met by choosing this dialog answer (spec 41 §26 stand-in table).
    OnAnswer(u32),
    /// A generic objective of a quest that names no NPC at all (the pack gives no NPC, item, map or monster, and the
    /// reference meets it by a script the pack does not carry): met by opening a dialog with any NPC (spec 31 §24).
    OnAnyOpen,
    /// Type 6 with more than one pair (the pack keeps only the type): a won fight must kill every pair, a model and its
    /// count (spec 31 §24).
    DefeatAll(&'static [(u32, u32)]),
    /// Type 11: win a duel against another character (the pack gives no data; spec 31 §24).
    Duel,
    /// Type 4 with a place only in words: arrive on any map of this sub-area, found by tying the words of the objective,
    /// of its step and of its quest to the sub-area names of the language file (spec 31 §24).
    DiscoverSub(u32),
    /// Type 4 (or type 10 with no coordinates) whose words name no sub-area: met by arriving on any map by a map
    /// change (spec 31 §24).
    DiscoverAnyMap,
    /// Type 10: take the escorted NPC to the map at these world coordinates. Met by arriving there with the escort
    /// following ([`QuestBooks::arrive`], and the walking NPC of `crate::escort`) (spec 31 §24).
    Escort { x: i32, y: i32 },
}

/// One deliver-item objective the current step still asks of an NPC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DueItem {
    pub quest: u32,
    pub objective: u32,
    pub model: u32,
    pub count: u32,
    /// The items are only shown: the bag keeps them.
    pub keep: bool,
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
    /// Another quest this character must already have finished. None starts freely (spec 41 §26).
    pub requires: Option<u32>,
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

/// One quest that just gained an objective (spec 41 §26).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestGain {
    pub quest: u32,
    /// The reward of the current step, when this gain completed every objective of it.
    pub reward: Option<Reward>,
    /// The quest is now finished: that step has no next neighbour.
    pub finished: bool,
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
    /// Map id -> (x, y, super-area; 0 when unknown), for the `DiscoverAt` objectives.
    positions: BTreeMap<u32, (i32, i32, u32)>,
    /// Map id -> area, for the `DiscoverArea` objectives.
    areas: BTreeMap<u32, u32>,
    /// Map id -> sub-area, for the `DiscoverSub` objectives.
    subareas: BTreeMap<u32, u32>,
    /// Quest id -> minimum character level to start it (spec 41 §26). A quest not listed has none.
    min_levels: BTreeMap<u32, u32>,
    /// How a quest with no start in the reference begins (`missoes-inicio.txt`), in file order. A rule of this port,
    /// not of the reference (author 20/12/2026, spec 46 §28). Empty means no quest starts that way.
    openings: QuestOpenings,
    /// The condition text of each `Q` line of `missoes.txt`. Empty, or a quest with no line, allows a port start.
    /// A text the condition reader cannot read does not (spec 48 §3). The dialogue answer `M` does not read this.
    conditions: BTreeMap<u32, String>,
}

impl QuestBooks {
    /// Gives the area of every map so a `DiscoverArea` objective can be met.
    pub fn set_areas(&mut self, areas: BTreeMap<u32, u32>) {
        self.areas = areas;
    }

    /// Gives the sub-area of every map so a `DiscoverSub` objective can be met.
    pub fn set_subareas(&mut self, subareas: BTreeMap<u32, u32>) {
        self.subareas = subareas;
    }

    /// Gives the world position of every map (x, y, super-area) so a `DiscoverAt` objective can be met.
    /// The super area of a map, when the positions know it.
    pub fn super_area_of(&self, map: u32) -> Option<u32> {
        self.positions.get(&map).map(|p| p.2)
    }

    pub fn set_positions(&mut self, positions: BTreeMap<u32, (i32, i32, u32)>) {
        self.positions = positions;
    }

    pub fn table_mut(&mut self) -> &mut QuestTable {
        &mut self.table
    }

    /// Gives the minimum level to start each listed quest (see `min_levels`).
    pub fn set_min_levels(&mut self, levels: BTreeMap<u32, u32>) {
        self.min_levels = levels;
    }

    /// True when a character of `level` may start `quest`: the quest has no minimum level or `level` reaches it.
    pub fn level_ok(&self, quest: u32, level: u32) -> bool {
        self.min_levels.get(&quest).is_none_or(|&need| level >= need)
    }

    /// Replaces the port start table (`missoes-inicio.txt`, spec 46 §28).
    pub fn set_openings(&mut self, openings: QuestOpenings) {
        self.openings = openings;
    }

    /// Replaces the condition text of each quest, from the `Q` lines of `missoes.txt`.
    pub fn set_conditions(&mut self, conditions: BTreeMap<u32, String>) {
        self.conditions = conditions;
    }

    /// Starts each quest of `quests`, in that order, when this character may take it from the port start table
    /// (spec 46 §28). Skips a quest below its minimum level, one whose `Q` condition does not hold, and one [`Self::begin`]
    /// refuses (unknown, already in the book, finished, or waiting on another quest). Returns the ones that started.
    pub fn open_from_table(
        &self,
        character: CharacterId,
        level: u32,
        facts: &crate::conditions::Facts,
        quests: impl IntoIterator<Item = u32>,
    ) -> Vec<u32> {
        let mut started = Vec::new();
        for quest in quests {
            if !self.may_port_start(character, quest, level, facts) {
                continue;
            }
            if self.begin(character, quest).is_some() {
                started.push(quest);
            }
        }
        started
    }

    /// The one quest a dialog with `npc` may start, in file order (spec 46 §28). `payable` says the bag holds a bring
    /// or show objective. None of an `auto` quest whose first step is met only by opening any dialog.
    pub fn dialog_port(
        &self,
        character: CharacterId,
        npc: u32,
        level: u32,
        facts: &crate::conditions::Facts,
        mut payable: impl FnMut(u32, u32) -> bool,
    ) -> Option<(u32, DialogPort)> {
        for &(quest, opening) in &self.openings.rows {
            let kind = match opening {
                QuestOpening::Npc(model) if model == npc => Some(DialogPort::Npc),
                QuestOpening::Auto => match self.auto_on_open(quest, npc) {
                    Some(DialogPort::Bring { model, count }) if payable(model, count) => {
                        Some(DialogPort::Bring { model, count })
                    }
                    Some(DialogPort::Talk) => Some(DialogPort::Talk),
                    _ => None,
                },
                _ => None,
            };
            if let Some(kind) = kind {
                if self.may_port_start(character, quest, level, facts) {
                    return Some((quest, kind));
                }
            }
        }
        None
    }

    /// `auto` quests whose first step a won fight that killed `killed` would mark, in file order. A souls objective of
    /// that monster starts the quest; [`Self::defeat`] still marks only a defeat objective.
    pub fn kill_starts(&self, killed: &[(u32, u32)]) -> Vec<u32> {
        self.autos_where(|kind| kill_meets(kind, killed))
    }

    /// `auto` quests whose first step arriving on `map` from `from` would mark, in file order. An objective met by
    /// arriving on any map does not start the quest: the first map change would start every such quest.
    pub fn arrival_starts(&self, map: u32, from: Option<u32>) -> Vec<u32> {
        self.autos_where(|kind| kind != ObjectiveKind::DiscoverAnyMap && self.arrival_meets(kind, map, from))
    }

    /// `auto` quests whose first step a won duel would mark, in file order.
    pub fn duel_starts(&self) -> Vec<u32> {
        self.autos_where(|kind| kind == ObjectiveKind::Duel)
    }

    /// `auto` quests whose first step choosing dialog answer `answer` would mark, in file order.
    pub fn answer_starts(&self, answer: u32) -> Vec<u32> {
        self.autos_where(|kind| matches!(kind, ObjectiveKind::OnAnswer(a) if a == answer))
    }

    /// When a quest this same action just started has more than one objective on its first step, drop the reward and
    /// leave the quest open. The objectives stay marked. A step with only that objective may finish (spec 46 §28).
    pub fn withhold_wide_start(&self, character: CharacterId, started: &[u32], gains: &mut [QuestGain]) {
        for quest in started {
            let Some(step) = self.first_step(*quest) else { continue };
            if step.objectives.len() <= 1 {
                continue;
            }
            let mut progress = self.progress.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            if let Some(prog) = progress.get_mut(&character).and_then(|book| book.get_mut(quest)) {
                if prog.step == step.id {
                    prog.finished = false;
                }
            }
            drop(progress);
            if let Some(gain) = gains.iter_mut().find(|gain| gain.quest == *quest) {
                gain.reward = None;
                gain.finished = false;
            }
        }
    }

    fn may_port_start(&self, character: CharacterId, quest: u32, level: u32, facts: &crate::conditions::Facts) -> bool {
        self.level_ok(quest, level) && self.condition_allows(quest, facts) && self.available(character, quest)
    }

    fn condition_allows(&self, quest: u32, facts: &crate::conditions::Facts) -> bool {
        self.conditions.get(&quest).is_none_or(|text| crate::conditions::holds(text, facts))
    }

    fn autos_where(&self, mut pred: impl FnMut(ObjectiveKind) -> bool) -> Vec<u32> {
        let mut out = Vec::new();
        for &(id, opening) in &self.openings.rows {
            if !matches!(opening, QuestOpening::Auto) {
                continue;
            }
            // Copy the kinds first: the predicate may borrow this book (an arrival checks the map tables).
            let kinds: Vec<_> =
                self.first_step(id).map(|step| step.objectives.iter().map(|o| o.kind).collect()).unwrap_or_default();
            if kinds.into_iter().any(&mut pred) {
                out.push(id);
            }
        }
        out
    }

    /// What opening the dialog with `npc` does for this `auto` quest. A generic objective met by any dialog does not
    /// count: the first talk would start every such quest and finish a one-objective step (quests 6, 63, 78, 222, 401
    /// and 492; quest 63 pays 3000 experience).
    fn auto_on_open(&self, quest: u32, npc: u32) -> Option<DialogPort> {
        let step = self.first_step(quest)?;
        if step
            .objectives
            .iter()
            .any(|o| matches!(o.kind, ObjectiveKind::Talk(m) | ObjectiveKind::OnOpen(m) if m == npc))
        {
            return Some(DialogPort::Talk);
        }
        for objective in &step.objectives {
            if let ObjectiveKind::Bring { npc: wanted, model, count }
            | ObjectiveKind::Show { npc: wanted, model, count } = objective.kind
            {
                if wanted == npc && count > 0 {
                    return Some(DialogPort::Bring { model, count });
                }
            }
        }
        None
    }

    fn first_step(&self, quest: u32) -> Option<&Step> {
        self.table.get(quest)?.steps.iter().find(|step| step.previous.is_none())
    }

    fn arrival_meets(&self, kind: ObjectiveKind, map: u32, from: Option<u32>) -> bool {
        map_meets(&self.areas, &self.subareas, &self.positions, kind, map, from)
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
    /// start undone. A quest the catalog does not know, one with no such step, one the character already has, or one
    /// that names another quest this character has not finished, does nothing. Returns the step when the quest started
    /// (spec 41 §26).
    pub fn begin(&self, character: CharacterId, quest_id: u32) -> Option<u32> {
        let quest = self.table.get(quest_id)?;
        let step = quest.steps.iter().find(|step| step.previous.is_none())?.id;
        let requires = quest.requires;
        let mut progress = self.progress.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(need) = requires {
            let ready = progress.get(&character).and_then(|book| book.get(&need)).is_some_and(|prog| prog.finished);
            if !ready {
                return None;
            }
        }
        let book = progress.entry(character).or_default();
        if book.contains_key(&quest_id) {
            return None;
        }
        book.insert(quest_id, QuestProgress { step, done: BTreeSet::new(), finished: false });
        Some(step)
    }

    /// Moves `character` from the current step of `quest` to the next one, when every objective of the current step is
    /// already done and the step has a next neighbour. The next step's objectives start undone and the quest stays
    /// unfinished. Nothing is paid again. A quest the catalog does not know, one the character does not have, an
    /// objective still open, an empty step, a step with no next neighbour, or a finished quest stays as it was
    /// (spec 41 §26). Returns the step moved to.
    pub fn advance(&self, character: CharacterId, quest_id: u32) -> Option<u32> {
        let mut progress = self.progress.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let prog = progress.get_mut(&character)?.get_mut(&quest_id)?;
        if prog.finished {
            return None;
        }
        let next = {
            let step = self.table.step(quest_id, prog.step)?;
            let next = step.next?;
            let open = step.objectives.is_empty()
                || step.objectives.iter().any(|objective| !prog.done.contains(&objective.id));
            if open {
                None
            } else {
                Some(next)
            }
        }?;
        self.table.step(quest_id, next)?;
        prog.step = next;
        prog.done.clear();
        Some(next)
    }

    /// Marks every current-step objective that asks to talk to `npc` as done. Returns one gain per quest that gained
    /// an objective, in id order. When that leaves every objective of the step done, the gain carries the reward, and
    /// a step with no next neighbour finishes the quest. The step does not advance. A finished quest, an objective
    /// already done, another kind, another step, or a quest the catalog does not know, stays as it was (spec 41 §26).
    pub fn talk(&self, character: CharacterId, npc: u32) -> Vec<QuestGain> {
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
                let met = objective.kind == ObjectiveKind::OnAnyOpen
                    || matches!(objective.kind, ObjectiveKind::Talk(m) | ObjectiveKind::OnOpen(m) if m == npc);
                if met && prog.done.insert(objective.id) {
                    gained = true;
                }
            }
            if gained {
                let (reward, finished) = reward_of(step, prog);
                marked.push(QuestGain { quest: *quest_id, reward, finished });
            }
        }
        marked
    }

    /// Deliver-item objectives of the current step that ask `npc` and are not done yet, in quest id order and then the
    /// order of the step. A finished quest, a count of zero, another NPC, another kind, or another step is left out
    /// (spec 41 §26).
    pub fn due_items(&self, character: CharacterId, npc: u32) -> Vec<DueItem> {
        let progress = self.progress.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let Some(book) = progress.get(&character) else {
            return Vec::new();
        };
        let mut due = Vec::new();
        for (quest_id, prog) in book {
            if prog.finished {
                continue;
            }
            let Some(step) = self.table.step(*quest_id, prog.step) else {
                continue;
            };
            for objective in &step.objectives {
                if prog.done.contains(&objective.id) {
                    continue;
                }
                let (wanted, model, count, keep) = match objective.kind {
                    ObjectiveKind::Bring { npc, model, count } => (npc, model, count, false),
                    ObjectiveKind::Show { npc, model, count } => (npc, model, count, true),
                    _ => continue,
                };
                if wanted == npc && count > 0 {
                    due.push(DueItem { quest: *quest_id, objective: objective.id, model, count, keep });
                }
            }
        }
        due
    }

    /// Marks the deliver-item objective `objective` of the current step of `quest` when it asks `npc`. Returns the gain
    /// when it was still open. When that leaves every objective of the step done, the gain carries the reward, and a
    /// step with no next neighbour finishes the quest. The step does not advance. A finished quest, another kind,
    /// another step, another NPC, a count of zero, or an objective already done stays as it was (spec 41 §26).
    pub fn deliver(&self, character: CharacterId, quest: u32, npc: u32, objective: u32) -> Option<QuestGain> {
        let mut progress = self.progress.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let prog = progress.get_mut(&character).and_then(|book| book.get_mut(&quest))?;
        if prog.finished {
            return None;
        }
        let step = self.table.step(quest, prog.step)?;
        let asks = step.objectives.iter().any(|o| {
            o.id == objective
                && matches!(o.kind,
                    ObjectiveKind::Bring { npc: wanted, count, .. }
                    | ObjectiveKind::Show { npc: wanted, count, .. }
                    | ObjectiveKind::BringSouls { npc: wanted, count, .. } if wanted == npc && count > 0)
        });
        if !asks || !prog.done.insert(objective) {
            return None;
        }
        let (reward, finished) = reward_of(step, prog);
        Some(QuestGain { quest, reward, finished })
    }

    /// Marks every current-step objective that asks to defeat at least as many of a model as `killed` lists, for a
    /// character on the winning side, with or without mates (the reference credits each winner of a fight against
    /// monsters). `killed` is `(model, count)` of the monsters of the won fight. Returns one gain per quest that
    /// gained an objective, in id order. When that leaves every objective of the step done, the gain carries the
    /// reward, and a step with no next neighbour finishes the quest. The step does not advance. A count of
    /// zero, a short count (nothing is kept for the next fight), another model, a finished quest,
    /// an objective already done, another kind, or another step stays as it was (spec 41 §26).
    pub fn defeat(&self, character: CharacterId, killed: &[(u32, u32)]) -> Vec<QuestGain> {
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
                let has = |model: u32, count: u32| {
                    count > 0 && killed.iter().any(|&(killed_model, n)| killed_model == model && n >= count)
                };
                let enough = match objective.kind {
                    ObjectiveKind::Defeat { model, count } => has(model, count),
                    ObjectiveKind::DefeatAll(pairs) => !pairs.is_empty() && pairs.iter().all(|&(m, n)| has(m, n)),
                    _ => continue,
                };
                if enough && prog.done.insert(objective.id) {
                    gained = true;
                }
            }
            if gained {
                let (reward, finished) = reward_of(step, prog);
                marked.push(QuestGain { quest: *quest_id, reward, finished });
            }
        }
        marked
    }

    /// Marks every current-step duel objective as done for a character that won a duel against another character.
    /// Same gains as [`Self::talk`].
    pub fn duel_won(&self, character: CharacterId) -> Vec<QuestGain> {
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
                if objective.kind == ObjectiveKind::Duel && prog.done.insert(objective.id) {
                    gained = true;
                }
            }
            if gained {
                let (reward, finished) = reward_of(step, prog);
                marked.push(QuestGain { quest: *quest_id, reward, finished });
            }
        }
        marked
    }

    /// Marks every current-step objective that asks to arrive on `map` as done. Returns one gain per quest that gained
    /// an objective, in id order. When that leaves every objective of the step done, the gain carries the reward, and
    /// a step with no next neighbour finishes the quest. The step does not advance. A finished quest, an objective
    /// already done, another kind, another map, another step, or a quest the catalog does not know, stays as it was
    /// (spec 41 §26).
    pub fn discover(&self, character: CharacterId, map: u32) -> Vec<QuestGain> {
        self.arrive(character, map, None)
    }

    /// [`Self::discover`] for a map change from `from`: a `DiscoverAt` objective is also met when `map` sits at its
    /// coordinates and, when both maps have a known super-area, in the same one as `from` (several worlds share a
    /// coordinate: 1,5 is in Incarnam and in Amakna).
    pub fn arrive(&self, character: CharacterId, map: u32, from: Option<u32>) -> Vec<QuestGain> {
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
                let met = map_meets(&self.areas, &self.subareas, &self.positions, objective.kind, map, from);
                if met && prog.done.insert(objective.id) {
                    gained = true;
                }
            }
            if gained {
                let (reward, finished) = reward_of(step, prog);
                marked.push(QuestGain { quest: *quest_id, reward, finished });
            }
        }
        marked
    }

    /// Marks every current-step generic objective that asks for the dialog answer `answer` as done (spec 41 §26
    /// stand-in table). Same gains as [`Self::talk`]: a finished quest, an objective already done, another kind or
    /// another step stays as it was.
    pub fn answer(&self, character: CharacterId, answer: u32) -> Vec<QuestGain> {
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
                if objective.kind == ObjectiveKind::OnAnswer(answer) && prog.done.insert(objective.id) {
                    gained = true;
                }
            }
            if gained {
                let (reward, finished) = reward_of(step, prog);
                marked.push(QuestGain { quest: *quest_id, reward, finished });
            }
        }
        marked
    }

    /// Completes `objective` of the current step of `quest` for `character` (a script step, spec 41 §4h2), whatever its
    /// kind. When that leaves every objective of the step done the gain carries the reward, a step with no next
    /// neighbour finishes the quest, and any other moves the quest to its next step. A quest the character does not
    /// have, a finished one, an objective that is not in the current step, or one already done changes nothing, except that a fully done step with a next one moves on.
    pub fn complete(&self, character: CharacterId, quest: u32, objective: u32) -> Option<QuestGain> {
        let mut progress = self.progress.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let prog = progress.get_mut(&character)?.get_mut(&quest)?;
        if prog.finished {
            return None;
        }
        let step = self.table.step(quest, prog.step)?;
        if !step.objectives.iter().any(|o| o.id == objective) {
            return None;
        }
        if prog.done.contains(&objective) {
            // Opening the dialog with the NPC already marked a talk objective and paid the step: confirming it in the
            // script moves a fully done step on to its next one, with nothing paid again and no gain to report.
            let all_done = step.objectives.iter().all(|o| prog.done.contains(&o.id));
            if let Some(next) = step.next.filter(|next| all_done && self.table.step(quest, *next).is_some()) {
                prog.step = next;
                prog.done.clear();
            }
            return None;
        }
        prog.done.insert(objective);
        let (reward, finished) = reward_of(step, prog);
        if reward.is_some() && !finished {
            if let Some(next) = step.next.filter(|next| self.table.step(quest, *next).is_some()) {
                prog.step = next;
                prog.done.clear();
            }
        }
        Some(QuestGain { quest, reward, finished })
    }

    /// For a quest in progress: whether `objective` is in its current step and is done (`done` true) or still open.
    pub fn objective_is(&self, character: CharacterId, quest: u32, objective: u32, done: bool) -> bool {
        let progress = self.progress.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let Some(prog) = progress.get(&character).and_then(|book| book.get(&quest)).filter(|p| !p.finished) else {
            return false;
        };
        let listed = self.table.step(quest, prog.step).is_some_and(|s| s.objectives.iter().any(|o| o.id == objective));
        listed && prog.done.contains(&objective) == done
    }

    /// The current step of `quest` when `character` has it in progress.
    pub fn step_of(&self, character: CharacterId, quest: u32) -> Option<u32> {
        let progress = self.progress.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        progress.get(&character)?.get(&quest).filter(|p| !p.finished).map(|p| p.step)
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

    /// The quests `character` has in progress and the ones it has finished, in quest id order (the facts of the
    /// dialog conditions, spec 41 §26).
    pub fn states(&self, character: CharacterId) -> (Vec<u32>, Vec<u32>) {
        let progress = self.progress.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let Some(have) = progress.get(&character) else {
            return (Vec::new(), Vec::new());
        };
        let (done, open): (Vec<_>, Vec<_>) = have.iter().partition(|(_, prog)| prog.finished);
        (open.into_iter().map(|(id, _)| *id).collect(), done.into_iter().map(|(id, _)| *id).collect())
    }

    /// True when `begin` would start `quest` for `character` now: the catalog knows it, it has a first step, the
    /// character neither has nor finished it, and the quest it requires (if any) is finished (spec 41 §4h2).
    pub fn available(&self, character: CharacterId, quest_id: u32) -> bool {
        let Some(quest) = self.table.get(quest_id) else {
            return false;
        };
        if !quest.steps.iter().any(|step| step.previous.is_none()) {
            return false;
        }
        let progress = self.progress.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let book = progress.get(&character);
        let finished = |id: u32| book.and_then(|b| b.get(&id)).is_some_and(|prog| prog.finished);
        !book.is_some_and(|b| b.contains_key(&quest_id)) && quest.requires.is_none_or(finished)
    }

    /// The current step of each quest `character` has in progress, in quest id order (the `QEt` fact).
    pub fn open_steps(&self, character: CharacterId) -> Vec<u32> {
        let progress = self.progress.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        progress
            .get(&character)
            .map_or_else(Vec::new, |have| have.values().filter(|prog| !prog.finished).map(|prog| prog.step).collect())
    }

    /// True while `character` has a quest in progress whose current step has an escort objective not met yet.
    pub fn escorting(&self, character: CharacterId) -> bool {
        let progress = self.progress.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let Some(have) = progress.get(&character) else {
            return false;
        };
        have.iter().filter(|(_, prog)| !prog.finished).any(|(quest, prog)| {
            self.table.step(*quest, prog.step).is_some_and(|step| {
                step.objectives
                    .iter()
                    .any(|o| matches!(o.kind, ObjectiveKind::Escort { .. }) && !prog.done.contains(&o.id))
            })
        })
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

/// The reward of `step` when `prog` just completed every objective of it. A step with no next neighbour finishes the
/// quest. An open objective, an empty step, or a quest already finished pays nothing (spec 41 §26).
fn reward_of(step: &Step, prog: &mut QuestProgress) -> (Option<Reward>, bool) {
    if prog.finished || step.objectives.is_empty() {
        return (None, false);
    }
    if step.objectives.iter().any(|objective| !prog.done.contains(&objective.id)) {
        return (None, false);
    }
    let finished = step.next.is_none();
    prog.finished = finished;
    (Some(step.reward.clone()), finished)
}

/// The Incarnam quest chain of spec 31 §3, as the server seeds its catalog at startup. The table keeps no text, so the
/// client language names the quests; the numbers are the ones the spec records. An objective id the spec does not
/// record is a stand-in (the client only echoes it in `QS`). The whole chain of the section is here.
pub fn incarnam() -> Vec<Quest> {
    vec![
        // 172: defeat the class monster alone, then talk to 843; 105 XP (spec 31 §3, §11). Step 329 and question 3548 are the
        // pack's. The pack lists one Defeat objective per class monster (972, 973, 974, 982); the hand catalog keeps only
        // the one of the played breed (973), as the rest belong to other breeds.
        Quest {
            id: 172,
            account: false,
            repeatable: false,
            order: None,
            requires: None,
            steps: vec![Step {
                id: 329,
                objectives: vec![
                    Objective { id: 7130, kind: ObjectiveKind::Defeat { model: 973, count: 1 } },
                    Objective { id: 713, kind: ObjectiveKind::Talk(843) },
                ],
                previous: None,
                next: None,
                question: Some(3548),
                reward: Reward { xp: 105, kamas: 0, items: vec![] },
            }],
        },
        // 173: deliver 3 of 384 to 846 (120 XP + 150 kamas), then discover 10307 (25 XP) (spec 31 §3, §13).
        Quest {
            id: 173,
            account: false,
            repeatable: false,
            order: None,
            requires: None,
            steps: vec![
                Step {
                    id: 332,
                    objectives: vec![Objective {
                        id: 1731,
                        kind: ObjectiveKind::Bring { npc: 846, model: 384, count: 3 },
                    }],
                    previous: None,
                    next: Some(346),
                    question: Some(3567),
                    reward: Reward { xp: 120, kamas: 150, items: vec![] },
                },
                Step {
                    id: 346,
                    objectives: vec![Objective { id: 1732, kind: ObjectiveKind::Discover(10307) }],
                    previous: Some(332),
                    next: None,
                    question: None,
                    reward: Reward { xp: 25, kamas: 0, items: vec![] },
                },
            ],
        },
        // 174: defeat 1 each of 976, 974, 971 and 980 alone; 370 XP + item 8536 (spec 31 §3, §14).
        Quest {
            id: 174,
            account: false,
            repeatable: false,
            order: None,
            requires: None,
            steps: vec![Step {
                id: 333,
                objectives: vec![
                    Objective { id: 1741, kind: ObjectiveKind::Defeat { model: 976, count: 1 } },
                    Objective { id: 1742, kind: ObjectiveKind::Defeat { model: 974, count: 1 } },
                    Objective { id: 1743, kind: ObjectiveKind::Defeat { model: 971, count: 1 } },
                    Objective { id: 1744, kind: ObjectiveKind::Defeat { model: 980, count: 1 } },
                ],
                previous: None,
                next: None,
                question: Some(3573),
                reward: Reward { xp: 370, kamas: 0, items: vec![RewardItem { model: 8536, quantity: 1 }] },
            }],
        },
        // 179: talk to 860, 861, 862 and back to 855; 230 XP (spec 31 §3, §14). The last Talk is Later in the pack; kept as
        // Talk(855) because the spec has the player return to 855.
        Quest {
            id: 179,
            account: false,
            repeatable: false,
            order: None,
            requires: None,
            steps: vec![Step {
                id: 345,
                objectives: vec![
                    Objective { id: 1791, kind: ObjectiveKind::Talk(860) },
                    Objective { id: 1792, kind: ObjectiveKind::Talk(861) },
                    Objective { id: 1793, kind: ObjectiveKind::Talk(862) },
                    Objective { id: 1794, kind: ObjectiveKind::Talk(855) },
                ],
                previous: None,
                next: None,
                question: Some(3636),
                reward: Reward { xp: 230, kamas: 0, items: vec![] },
            }],
        },
        // 180: talk to 858, 859 and 848, then back to 855; 150 XP + item 8535. Requires 179 (spec 31 §3, §16). The last Talk
        // is Later in the pack; kept as Talk(855) for the same reason as 179.
        Quest {
            id: 180,
            account: false,
            repeatable: false,
            order: None,
            requires: Some(179),
            steps: vec![Step {
                id: 347,
                objectives: vec![
                    Objective { id: 1801, kind: ObjectiveKind::Talk(858) },
                    Objective { id: 1802, kind: ObjectiveKind::Talk(859) },
                    Objective { id: 1803, kind: ObjectiveKind::Talk(848) },
                    Objective { id: 1804, kind: ObjectiveKind::Talk(855) },
                ],
                previous: None,
                next: None,
                question: Some(3637),
                reward: Reward { xp: 150, kamas: 0, items: vec![RewardItem { model: 8535, quantity: 1 }] },
            }],
        },
        // 181: talk to 857 (step 343, objective 745, 50 XP), then deliver 1 of 8528 to 858 (step 342, objective 744, 75
        // kamas, question 3659), as in the pack (spec 31 §3, §17). The NPC scripts tell the two apart with `step:181:342`
        // and `has:181:744`.
        Quest {
            id: 181,
            account: false,
            repeatable: false,
            order: None,
            requires: None,
            steps: vec![
                Step {
                    id: 343,
                    objectives: vec![Objective { id: 745, kind: ObjectiveKind::Talk(857) }],
                    previous: None,
                    next: Some(342),
                    question: Some(3646),
                    reward: Reward { xp: 50, kamas: 0, items: vec![] },
                },
                Step {
                    id: 342,
                    objectives: vec![Objective {
                        id: 744,
                        kind: ObjectiveKind::Bring { npc: 858, model: 8528, count: 1 },
                    }],
                    previous: Some(343),
                    next: None,
                    question: Some(3659),
                    reward: Reward { xp: 0, kamas: 75, items: vec![] },
                },
            ],
        },
        // 182: deliver 1 of 8529 to 859; 150 XP. Requires 181 (spec 31 §3, §19).
        Quest {
            id: 182,
            account: false,
            repeatable: false,
            order: None,
            requires: Some(181),
            steps: vec![Step {
                id: 344,
                objectives: vec![Objective { id: 746, kind: ObjectiveKind::Bring { npc: 859, model: 8529, count: 1 } }],
                previous: None,
                next: None,
                question: Some(3666),
                reward: Reward { xp: 150, kamas: 0, items: vec![] },
            }],
        },
        // 183: talk to 868; the script of 868 marks the talk objective after its answers; 20 XP (spec 31 §3, §18). Kept
        // against the pack (Talk(868), 0 XP): Later so the script completes it, and the 20 XP the spec pays at the end.
        Quest {
            id: 183,
            account: false,
            repeatable: false,
            order: None,
            requires: None,
            steps: vec![Step {
                id: 348,
                objectives: vec![Objective { id: 1831, kind: ObjectiveKind::Later }],
                previous: None,
                next: None,
                question: Some(3706),
                reward: Reward { xp: 20, kamas: 0, items: vec![] },
            }],
        },
        // 184: deliver 6 of 289 and 6 of 421 to 869; 250 XP + 2 of 6897 + 1 of 8537 (spec 31 §3, §19).
        Quest {
            id: 184,
            account: false,
            repeatable: false,
            order: None,
            requires: None,
            steps: vec![Step {
                id: 349,
                objectives: vec![
                    Objective { id: 1841, kind: ObjectiveKind::Bring { npc: 869, model: 289, count: 6 } },
                    Objective { id: 1842, kind: ObjectiveKind::Bring { npc: 869, model: 421, count: 6 } },
                ],
                previous: None,
                next: None,
                question: Some(3710),
                reward: Reward {
                    xp: 250,
                    kamas: 0,
                    items: vec![RewardItem { model: 6897, quantity: 2 }, RewardItem { model: 8537, quantity: 1 }],
                },
            }],
        },
        // 185: deliver 4 of 311 to 870; 75 XP + 25 kamas (spec 31 §3, §19).
        Quest {
            id: 185,
            account: false,
            repeatable: false,
            order: None,
            requires: None,
            steps: vec![Step {
                id: 350,
                objectives: vec![Objective { id: 1851, kind: ObjectiveKind::Bring { npc: 870, model: 311, count: 4 } }],
                previous: None,
                next: None,
                question: Some(3718),
                reward: Reward { xp: 75, kamas: 25, items: vec![] },
            }],
        },
        // 186: one step (351), talk to 870 (objective 759); 75 XP. The quest is started by NPC 871's script rules.
        Quest {
            id: 186,
            account: false,
            repeatable: false,
            order: None,
            requires: None,
            steps: vec![Step {
                id: 351,
                objectives: vec![Objective { id: 759, kind: ObjectiveKind::Talk(870) }],
                previous: None,
                next: None,
                question: Some(3726),
                reward: Reward { xp: 75, kamas: 0, items: vec![] },
            }],
        },
        // 188: one step (358), defeat 1 of 999 alone (objective 778, the only one of the step); 25 XP (spec 31 §3, §18).
        Quest {
            id: 188,
            account: false,
            repeatable: false,
            order: None,
            requires: None,
            steps: vec![Step {
                id: 358,
                objectives: vec![Objective { id: 778, kind: ObjectiveKind::Defeat { model: 999, count: 1 } }],
                previous: None,
                next: None,
                question: Some(3771),
                reward: Reward { xp: 25, kamas: 0, items: vec![] },
            }],
        },
        // 191: one step (363), defeat 1 of 1002 alone (the fight NPC 880 starts); 500 XP + item 8534. Minimum level 7
        // (`min_levels`).
        Quest {
            id: 191,
            account: false,
            repeatable: false,
            order: None,
            requires: None,
            steps: vec![Step {
                id: 363,
                objectives: vec![Objective { id: 786, kind: ObjectiveKind::Defeat { model: 1002, count: 1 } }],
                previous: None,
                next: None,
                question: None,
                reward: Reward { xp: 500, kamas: 0, items: vec![RewardItem { model: 8534, quantity: 1 }] },
            }],
        },
        // 196: one step (369), defeat 1 each of 976, 977 and 975 alone (objectives 801 to 803) and talk to 854 (objective
        // 804), 195 XP, no kamas or items, no question. The pack names no giver (`Q196:0`) and no dialog action starts it.
        Quest {
            id: 196,
            account: false,
            repeatable: false,
            order: None,
            requires: None,
            steps: vec![Step {
                id: 369,
                objectives: vec![
                    Objective { id: 801, kind: ObjectiveKind::Defeat { model: 976, count: 1 } },
                    Objective { id: 802, kind: ObjectiveKind::Defeat { model: 977, count: 1 } },
                    Objective { id: 803, kind: ObjectiveKind::Defeat { model: 975, count: 1 } },
                    Objective { id: 804, kind: ObjectiveKind::Talk(854) },
                ],
                previous: None,
                next: None,
                question: None,
                reward: Reward { xp: 195, kamas: 0, items: vec![] },
            }],
        },
        // 197: one step (370), defeat 996 twice (objective 805) and talk to 854 (objective 806), 195 XP, no kamas or items,
        // no question. The pack names no giver (`Q197:0`) and no dialog action starts it.
        Quest {
            id: 197,
            account: false,
            repeatable: false,
            order: None,
            requires: None,
            steps: vec![Step {
                id: 370,
                objectives: vec![
                    Objective { id: 805, kind: ObjectiveKind::Defeat { model: 996, count: 2 } },
                    Objective { id: 806, kind: ObjectiveKind::Talk(854) },
                ],
                previous: None,
                next: None,
                question: None,
                reward: Reward { xp: 195, kamas: 0, items: vec![] },
            }],
        },
        // 198: one step (371), defeat 1001 once alone (objective 808) and talk to 886 (objective 809), question 3830, no
        // reward. The pack names giver 886 (`Q198:886`), but the reference script of the quest is empty.
        Quest {
            id: 198,
            account: false,
            repeatable: false,
            order: None,
            requires: None,
            steps: vec![Step {
                id: 371,
                objectives: vec![
                    Objective { id: 808, kind: ObjectiveKind::Defeat { model: 1001, count: 1 } },
                    Objective { id: 809, kind: ObjectiveKind::Talk(886) },
                ],
                previous: None,
                next: None,
                question: Some(3830),
                reward: Reward::default(),
            }],
        },
        // 199: one step (372), deliver 2 of item 884 to NPC 887 (objective 810), 75 XP and 75 kamas, no question. NPC 887
        // starts it by its real script rules.
        Quest {
            id: 199,
            account: false,
            repeatable: false,
            order: None,
            requires: None,
            steps: vec![Step {
                id: 372,
                objectives: vec![Objective { id: 810, kind: ObjectiveKind::Bring { npc: 887, model: 884, count: 2 } }],
                previous: None,
                next: None,
                question: None,
                reward: Reward { xp: 75, kamas: 75, items: vec![] },
            }],
        },
        // 195: one step (368), defeat 1 each of 979, 980 and 981 alone (objectives 797 to 799) and talk to 854 (objective
        // 800), 195 XP, no kamas or items, no question. The pack names no giver (`Q195:0`) and no dialog action starts it.
        Quest {
            id: 195,
            account: false,
            repeatable: false,
            order: None,
            requires: None,
            steps: vec![Step {
                id: 368,
                objectives: vec![
                    Objective { id: 797, kind: ObjectiveKind::Defeat { model: 979, count: 1 } },
                    Objective { id: 798, kind: ObjectiveKind::Defeat { model: 980, count: 1 } },
                    Objective { id: 799, kind: ObjectiveKind::Defeat { model: 981, count: 1 } },
                    Objective { id: 800, kind: ObjectiveKind::Talk(854) },
                ],
                previous: None,
                next: None,
                question: None,
                reward: Reward { xp: 195, kamas: 0, items: vec![] },
            }],
        },
        // 189: one step (361), 20 XP, started by the answers of NPC 879. The objective 782 (the pack: talk to 879) is Later:
        // only the script of 879 completes it, when the account has a friend (spec 31 §20, spec 23 §4).
        Quest {
            id: 189,
            account: false,
            repeatable: false,
            order: None,
            requires: None,
            steps: vec![Step {
                id: 361,
                objectives: vec![Objective { id: 782, kind: ObjectiveKind::Later }],
                previous: None,
                next: None,
                question: None,
                reward: Reward { xp: 20, kamas: 0, items: vec![] },
            }],
        },
        // 190: one step (362, no reward, no question), discover any map at the world position 1,5 (objective 783) and talk to
        // 878 (objective 784, a type 9 objective the table writes as a talk). The pack names 878 as the giver; the answer
        // 3325 of its second question runs the dialog action `M190`, so the talk that opens the quest does not meet 784:
        // the second visit does.
        Quest {
            id: 190,
            account: false,
            repeatable: false,
            order: None,
            requires: None,
            steps: vec![Step {
                id: 362,
                objectives: vec![
                    Objective { id: 783, kind: ObjectiveKind::DiscoverAt { x: 1, y: 5 } },
                    Objective { id: 784, kind: ObjectiveKind::Talk(878) },
                ],
                previous: None,
                next: None,
                question: None,
                reward: Reward::default(),
            }],
        },
        // 192: one step (364), deliver five item stacks to NPC 874 (objectives 787 to 791), no reward. The pack names no
        // giver and no dialog starts it.
        Quest {
            id: 192,
            account: false,
            repeatable: false,
            order: None,
            requires: None,
            steps: vec![Step {
                id: 364,
                objectives: [(787, 8546, 1), (788, 421, 5), (789, 303, 10), (790, 1782, 1), (791, 289, 10)]
                    .into_iter()
                    .map(|(id, model, count)| Objective { id, kind: ObjectiveKind::Bring { npc: 874, model, count } })
                    .collect(),
                previous: None,
                next: None,
                question: None,
                reward: Reward::default(),
            }],
        },
        // 200: one step (373); the script of NPC 891 marks the talk objective after its answers; 10 XP (spec 31 §20). Later
        // is kept against the pack's Talk(891) so the script, not a plain talk, completes it.
        Quest {
            id: 200,
            account: false,
            repeatable: false,
            order: None,
            requires: None,
            steps: vec![Step {
                id: 373,
                objectives: vec![Objective { id: 811, kind: ObjectiveKind::Later }],
                previous: None,
                next: None,
                question: Some(3854),
                reward: Reward { xp: 10, kamas: 0, items: vec![] },
            }],
        },
        // 193: defeat 1 of 984 alone, then talk to 884; 55 XP + item 8545, the first dungeon key (spec 31 §3, §20; spec 50 §2).
        // Question 3815 is the pack's; Talk(884) is kept against the pack's Later (the spec has the player talk again).
        Quest {
            id: 193,
            account: false,
            repeatable: false,
            order: None,
            requires: None,
            steps: vec![Step {
                id: 365,
                objectives: vec![
                    Objective { id: 793, kind: ObjectiveKind::Defeat { model: 984, count: 1 } },
                    Objective { id: 794, kind: ObjectiveKind::Talk(884) },
                ],
                previous: None,
                next: None,
                question: Some(3815),
                reward: Reward { xp: 55, kamas: 0, items: vec![RewardItem { model: 8545, quantity: 1 }] },
            }],
        },
        // 194: talk to 872 (step 366, objective 795, 15 XP and 10 kamas, question 3814), then deliver 1 of 8543 to 878 (step
        // 367, objective 796, question 3817, no reward), as in the pack. The pack starts it by the dialog action `M194` (answer
        // 3347, reached through question 3788, the other question of 3786 of NPC 878).
        Quest {
            id: 194,
            account: false,
            repeatable: false,
            order: None,
            requires: None,
            steps: vec![
                Step {
                    id: 366,
                    objectives: vec![Objective { id: 795, kind: ObjectiveKind::Talk(872) }],
                    previous: None,
                    next: Some(367),
                    question: Some(3814),
                    reward: Reward { xp: 15, kamas: 10, items: vec![] },
                },
                Step {
                    id: 367,
                    objectives: vec![Objective {
                        id: 796,
                        kind: ObjectiveKind::Bring { npc: 878, model: 8543, count: 1 },
                    }],
                    previous: Some(366),
                    next: None,
                    question: Some(3817),
                    reward: Reward::default(),
                },
            ],
        },
    ]
}

/// The first Astrub quests that need nothing from another quest and use only what the server does (spec 41 §26): talk,
/// bring items and nothing else. The ids of quest, step and objective are the pack's (`missoes.txt`); the pack names no
/// giver for any of them. Quest 9 starts through the dialog table (NPC 448, answer 1746), 12 and 147 by stand-in rules.
pub fn astrub() -> Vec<Quest> {
    let step = |id, previous, next, objectives, reward| Step { id, objectives, previous, next, question: None, reward };
    let bring = |id, npc, model, count| Objective { id, kind: ObjectiveKind::Bring { npc, model, count } };
    let none = Reward::default;
    vec![
        // 9: bring item 151 to NPC 448 (4000 XP, 50 kamas), then items 6868 twice and 468 three times (8000 XP, 450 kamas).
        Quest {
            id: 9,
            account: false,
            repeatable: false,
            order: None,
            requires: None,
            steps: vec![
                step(23, None, Some(27), vec![bring(50, 448, 151, 1)], Reward { xp: 4000, kamas: 50, items: vec![] }),
                step(
                    27,
                    Some(23),
                    None,
                    vec![bring(57, 448, 6868, 2), bring(58, 448, 468, 3)],
                    Reward { xp: 8000, kamas: 450, items: vec![] },
                ),
            ],
        },
        // 12: three steps, each with item 6850 for NPC 449 and a talk to NPC 487; no reward.
        Quest {
            id: 12,
            account: false,
            repeatable: false,
            order: None,
            requires: None,
            steps: vec![
                step(
                    38,
                    None,
                    Some(39),
                    vec![bring(70, 449, 6850, 1), Objective { id: 278, kind: ObjectiveKind::Talk(487) }],
                    none(),
                ),
                step(
                    39,
                    Some(38),
                    Some(40),
                    vec![bring(276, 449, 6850, 1), Objective { id: 279, kind: ObjectiveKind::Talk(487) }],
                    none(),
                ),
                step(
                    40,
                    Some(39),
                    None,
                    vec![bring(277, 449, 6850, 1), Objective { id: 280, kind: ObjectiveKind::Talk(487) }],
                    none(),
                ),
            ],
        },
        // 147: twenty of item 593 for NPC 807 and a talk to 807; 7500 XP, 4000 kamas.
        Quest {
            id: 147,
            account: false,
            repeatable: false,
            order: None,
            requires: None,
            steps: vec![step(
                263,
                None,
                None,
                vec![bring(551, 807, 593, 20), Objective { id: 552, kind: ObjectiveKind::Talk(807) }],
                Reward { xp: 7500, kamas: 4000, items: vec![] },
            )],
        },
    ]
}

/// The wanted board of the guard 606 on map 7601 (spec 41 §26): eleven quests of one step and one generic objective
/// each. The reference gives the quest, step and objective ids, the reward in kamas (no experience) and the item the
/// character brings back to the guard: the trophy of the wanted, which the guard takes. The objective is met as a
/// delivery of that trophy to 606 (`Bring`), the one engine rule that takes the item. The pack's own objective of the
/// quest 32 (310) stands in for the one of the reference, which names another quest's. The minimum levels of the
/// reference are in `min_levels`.
pub fn wanted() -> Vec<Quest> {
    // quest, step, objective, trophy, kamas
    const BOARD: [(u32, u32, u32, u32, u64); 11] = [
        (34, 111, 207, 6875, 200),
        (30, 119, 213, 6871, 2000),
        (115, 201, 421, 7351, 6000),
        (33, 113, 209, 6874, 33600),
        (32, 115, 310, 6873, 19200),
        (119, 206, 431, 7350, 16000),
        (35, 109, 313, 6876, 32000),
        (117, 203, 425, 7353, 25000),
        (116, 202, 423, 7352, 64000),
        (29, 121, 215, 6870, 72500),
        (118, 204, 428, 7354, 112500),
    ];
    BOARD
        .iter()
        .map(|&(id, step, objective, trophy, kamas)| Quest {
            id,
            account: false,
            repeatable: false,
            order: None,
            requires: None,
            steps: vec![Step {
                id: step,
                objectives: vec![Objective {
                    id: objective,
                    kind: ObjectiveKind::Bring { npc: 606, model: trophy, count: 1 },
                }],
                previous: None,
                next: None,
                question: None,
                reward: Reward { xp: 0, kamas, items: vec![] },
            }],
        })
        .collect()
}

/// Minimum character level to start a quest: the board of 606 (1, 7, 20, 30, 32, 32, 41, 50, 61, 81 and 91 for the
/// quests 34, 30, 115, 33, 32, 119, 35, 117, 116, 29 and 118) and quest 191 (7). Below it the reference does not start
/// the quest and says nothing (spec 41 §26).
pub fn min_levels() -> BTreeMap<u32, u32> {
    BTreeMap::from([
        (34, 1),
        (30, 7),
        (115, 20),
        (33, 30),
        (32, 32),
        (119, 32),
        (35, 41),
        (117, 50),
        (116, 61),
        (29, 81),
        (118, 91),
        (191, 7),
    ])
}

/// Maps of sub-area 98 (the fields of Astrub), which objectives 178, 286 and 287 ask to discover by name only.
const ASTRUB_FIELDS: [u32; 27] = [
    7402, 7403, 7404, 7405, 7406, 7418, 7419, 7420, 7421, 7422, 7434, 7435, 7436, 7437, 7438, 7450, 7451, 7452, 7453,
    7454, 7455, 7468, 7469, 7471, 7485, 7613, 11996,
];

/// The maps of the castle of Amakna (sub-area 180) that have a real exit.
const AMAKNA_CASTLE: [u32; 82] = [
    220, 221, 222, 226, 9449, 9450, 9451, 9453, 9454, 9455, 9456, 9457, 9458, 9459, 9460, 9461, 9462, 9463, 9464, 9465,
    9466, 9607, 9616, 9617, 9666, 9667, 9668, 9669, 9670, 9671, 9672, 9673, 9674, 9675, 9676, 9677, 9678, 9679, 9680,
    9681, 9682, 9683, 9684, 9685, 9686, 9687, 9688, 9689, 9690, 9691, 9692, 9693, 9694, 9695, 9696, 9697, 9698, 9699,
    9700, 9701, 9702, 9703, 9704, 9705, 9706, 9707, 9708, 9709, 9710, 9711, 9712, 9713, 9714, 9715, 9862, 10222, 10251,
    10252, 10253, 10254, 10255, 10353,
];

/// The maps of the basement of that castle (sub-area 181) that have a real exit.
const AMAKNA_CASTLE_BASEMENT: [u32; 25] = [
    9620, 9621, 9622, 9623, 9624, 9625, 9626, 9627, 9628, 9629, 9630, 9631, 9632, 9633, 9634, 9636, 9637, 9638, 9639,
    9640, 9641, 9642, 9643, 9644, 9665,
];

/// The maps of the prison of sub-area 34 that have a real exit.
const PRISON_SUBAREA_34: [u32; 6] = [999, 1000, 1001, 1002, 1003, 1048];

/// The maps of the port of sub-area 1 that have a real exit.
const PORT_SUBAREA_1: [u32; 64] = [
    164, 165, 166, 167, 174, 176, 183, 184, 185, 186, 196, 761, 763, 765, 902, 908, 912, 913, 914, 926, 930, 1040,
    1041, 1042, 1561, 1562, 1583, 1584, 1586, 1589, 1590, 1591, 1594, 1595, 1596, 1599, 1600, 1602, 1603, 1606, 1607,
    1608, 1610, 1611, 1613, 1614, 1616, 1619, 1620, 1624, 1627, 1631, 1632, 1633, 1797, 1843, 2015, 2016, 6143, 6146,
    9467, 9468, 9662, 9663,
];

/// The maps of the temple of class 5 (sub-area 17) that have a real exit.
const CLASS5_TEMPLE: [u32; 7] = [50, 516, 741, 1469, 1517, 1533, 1535];

/// The maps of the mines of Astrub (sub-area 96) that have a real exit.
const ASTRUB_MINES: [u32; 11] = [7470, 7486, 7487, 7556, 7599, 7600, 7603, 7604, 7605, 8538, 8572];

/// The maps of the forest of Astrub (sub-area 97) that have a real exit: objective 127 asks for the path to the edge of
/// the forest, north of the city, by text only.
const ASTRUB_FOREST: [u32; 44] = [
    7323, 7338, 7339, 7340, 7341, 7342, 7354, 7355, 7356, 7357, 7358, 7359, 7370, 7371, 7372, 7373, 7374, 7375, 7387,
    7388, 7389, 7390, 8553, 8554, 8555, 8556, 8557, 8558, 8559, 8591, 8592, 8593, 8594, 8595, 8596, 8700, 8701, 8702,
    8703, 8704, 8705, 8706, 8707, 8708,
];

/// The maps just southeast of Astrub (sub-area 92, east of the column 4 and south of the row -15): objective 129 asks for
/// the path southeast of the city, by text only.
const ASTRUB_SOUTHEAST: [u32; 6] = [7432, 7433, 7448, 7449, 7464, 7612];

/// Stand-in for a `discover` objective the pack gives no coordinates (spec 41 §26): the map or maps of the place its
/// text names in the client language, found by the NPC's map or the sub-area name. An objective not listed stays
/// [`ObjectiveKind::Later`].
fn discover_stand_in(objective: u32) -> Option<ObjectiveKind> {
    match objective {
        // the fields of Astrub: every map of sub-area 98
        178 | 286 | 287 => Some(ObjectiveKind::DiscoverAny(&ASTRUB_FIELDS)),
        // quest 45, step 135: the reference quest script fixes the map (7571), the one real source of the kind
        264 => Some(ObjectiveKind::Discover(7571)),
        // the bandit camp: the only map (7386) of sub-area 174
        192 => Some(ObjectiveKind::Discover(7386)),
        // the lair of the creature of quest 13, step 36: the map of the only fixed group of that monster (7323)
        67 => Some(ObjectiveKind::Discover(7323)),
        // quest 24, step 71: the three paths named by text only: the forest of Astrub (97), its mines (96, the cave in the
        // northeast) and the maps southeast of the city
        127 => Some(ObjectiveKind::DiscoverAny(&ASTRUB_FOREST)),
        128 => Some(ObjectiveKind::DiscoverAny(&ASTRUB_MINES)),
        129 => Some(ObjectiveKind::DiscoverAny(&ASTRUB_SOUTHEAST)),
        // quest 3, step 2: the house of the gardener, the map of NPC 449
        2 => Some(ObjectiveKind::Discover(7396)),
        // quest 4, step 8: a walk with the cat. The park, the florist and the fish market are named by text only: the
        // three maps that touch the zaap map of Astrub (7410, 7412 and 7395); the starting place is the zaap map itself
        36 => Some(ObjectiveKind::Discover(7410)),
        37 => Some(ObjectiveKind::Discover(7412)),
        38 => Some(ObjectiveKind::Discover(7395)),
        40 => Some(ObjectiveKind::Discover(7411)),
        // the house of the baby Kry: the map of NPC 451, who ends the quest
        198 => Some(ObjectiveKind::Discover(7424)),
        // the tour of quest 131: the castle holds the tower and the militia house, its basement the prison, the port of
        // sub-area 1 the fountain and the prison of sub-area 34 its own sub-area
        460 | 462 => Some(ObjectiveKind::DiscoverAny(&AMAKNA_CASTLE)),
        463 => Some(ObjectiveKind::DiscoverAny(&AMAKNA_CASTLE_BASEMENT)),
        465 => Some(ObjectiveKind::DiscoverAny(&PRISON_SUBAREA_34)),
        466 => Some(ObjectiveKind::DiscoverAny(&PORT_SUBAREA_1)),
        // the statue of class 5 of quest 128: the maps of the temple of class 5
        454 => Some(ObjectiveKind::DiscoverAny(&CLASS5_TEMPLE)),
        // quest 6, step 15 (the house of the grandfather of the NPC 450 and its attic): both named by text only, so the map
        // of NPC 450, whom the objective texts name
        189 | 190 => Some(ObjectiveKind::Discover(7573)),
        // the bottom of the mine of quest 27: the maps of the mines of Astrub
        159 => Some(ObjectiveKind::DiscoverAny(&ASTRUB_MINES)),
        _ => None,
    }
}

/// Stand-in for a generic objective (type 0, `later:0` in the pack): the pack gives it only a free text, so what meets it
/// is a rule per objective (spec 41 §26): opening the dialog with an NPC or choosing one answer. An objective not listed
/// stays [`ObjectiveKind::Later`].
fn generic_stand_in(objective: u32) -> Option<ObjectiveKind> {
    match objective {
        // quest 8, step 21 (learn about the life of the master): the answer that asks the butcher 472 about his trade
        48 => Some(ObjectiveKind::OnAnswer(1973)),
        // quest 8, step 25 (accept the mission): the answer that asks 486 to become an alchemist
        204 => Some(ObjectiveKind::OnAnswer(1953)),
        // quest 25, step 73 (accept to guard the girl 483): the only answer of the girl 483, who asks to play with her
        155 => Some(ObjectiveKind::OnAnswer(176)),
        // quest 24, step 72 (find the chest of the thief, near the mines): arriving on a map of the mines of Astrub
        132 => Some(ObjectiveKind::DiscoverAny(&ASTRUB_MINES)),
        // quest 3, step 2 (water the plants of the gardener 449): the dialog with 449, who asks it
        32 => Some(ObjectiveKind::OnOpen(449)),
        // quest 3, step 32 (sow the seeds and wait for the plant to grow): the talk with 449 that follows the delivery of
        // step 5, as the plant is the one the character beats next (no seed or growth exists in the server)
        148 | 315 => Some(ObjectiveKind::OnOpen(449)),
        // quest 4: step 7 (get information and bring food) talks to 502, a seller of the item of step 6; step 8 (go and
        // see the owner) talks to 457 again; step 9 (find what makes the cat a hero) talks to 464, the other seller
        35 => Some(ObjectiveKind::OnOpen(502)),
        41 => Some(ObjectiveKind::OnOpen(457)),
        39 => Some(ObjectiveKind::OnOpen(464)),
        // quest 271, step 486 (take care of the strategy): the strategist the step text names, NPC 969
        1086 => Some(ObjectiveKind::OnOpen(969)),
        // quest 44, step 134 (bring back eleven locks of hair): talking again to the hairdresser 470
        263 => Some(ObjectiveKind::OnOpen(470)),
        _ => None,
    }
}

/// Stand-in for a discover-area objective (type 5, `later:5` in the pack, which keeps no area): the area is in the
/// text of the objective in the client language (spec 41 §26).
fn area_stand_in(objective: u32) -> Option<ObjectiveKind> {
    match objective {
        // quest 3, step 5: the area 3 of the language file, whose only sub-area is the prison of sub-area 34
        284 => Some(ObjectiveKind::DiscoverArea(3)),
        _ => None,
    }
}

/// How a quest with no start in the reference begins. A rule of this port, not of the reference (author 20/12/2026,
/// spec 46 §28).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuestOpening {
    /// Opening the dialog with an NPC of this model.
    Npc(u32),
    /// Doing something that counts for an objective of the first step.
    Auto,
}

/// What opening one dialog does for the one quest it may start (spec 46 §28).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogPort {
    /// An `npc` row. The talk that starts the quest marks nothing of it.
    Npc,
    /// An `auto` row whose first step this talk marks. The talk counts.
    Talk,
    /// An `auto` row whose first step asks this NPC for items the bag already holds. The delivery counts.
    Bring { model: u32, count: u32 },
}

/// `missoes-inicio.txt`: one way to begin each listed quest, in file order (spec 46 §28). A missing file is empty.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QuestOpenings {
    rows: Vec<(u32, QuestOpening)>,
}

impl QuestOpenings {
    /// Reads the table. A blank line or one starting with `#` is skipped. Anything else is `<quest>:auto` or
    /// `<quest>:npc:<model>`. A line that does not read, or a quest listed twice, is an error with its number.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut rows = Vec::new();
        let mut seen = HashSet::new();
        for (number, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let at = |msg: &str| format!("quest starts line {}: {msg}", number + 1);
            let fields: Vec<&str> = line.split(':').collect();
            let (id, opening) = match fields.as_slice() {
                [id, "auto"] => {
                    let id: u32 = id.parse().map_err(|_| at("quest is not a number"))?;
                    (id, QuestOpening::Auto)
                }
                [id, "npc", model] => {
                    let id: u32 = id.parse().map_err(|_| at("quest is not a number"))?;
                    let model: u32 = model.parse().map_err(|_| at("npc model is not a number"))?;
                    (id, QuestOpening::Npc(model))
                }
                _ => return Err(at("expected <quest>:auto or <quest>:npc:<model>")),
            };
            if !seen.insert(id) {
                return Err(at("quest is listed twice"));
            }
            rows.push((id, opening));
        }
        Ok(Self { rows })
    }

    /// Reads the file of `path`. No path or no file means no starts.
    pub fn load(path: Option<&std::path::Path>) -> Result<Self, String> {
        let Some(path) = path.filter(|p| p.exists()) else {
            return Ok(Self::default());
        };
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::parse(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    pub fn get(&self, quest: u32) -> Option<QuestOpening> {
        self.rows.iter().find(|(id, _)| *id == quest).map(|(_, opening)| *opening)
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// `(quest, opening)` in file order.
    pub fn iter(&self) -> impl Iterator<Item = (u32, QuestOpening)> + '_ {
        self.rows.iter().copied()
    }
}

/// True when arriving on `map` from `from` would mark an objective of this kind (the same kinds [`QuestBooks::arrive`]
/// marks).
fn map_meets(
    areas: &BTreeMap<u32, u32>,
    subareas: &BTreeMap<u32, u32>,
    positions: &BTreeMap<u32, (i32, i32, u32)>,
    kind: ObjectiveKind,
    map: u32,
    from: Option<u32>,
) -> bool {
    match kind {
        ObjectiveKind::Discover(m) => m == map,
        ObjectiveKind::DiscoverAny(maps) => maps.contains(&map),
        ObjectiveKind::DiscoverArea(area) => areas.get(&map) == Some(&area),
        ObjectiveKind::DiscoverSub(sub) => subareas.get(&map) == Some(&sub),
        ObjectiveKind::DiscoverAnyMap => true,
        ObjectiveKind::DiscoverAt { x, y } | ObjectiveKind::Escort { x, y } => match positions.get(&map) {
            Some(&(mx, my, sa)) => {
                let from_sa = from.and_then(|f| positions.get(&f)).map_or(0, |p| p.2);
                (mx, my) == (x, y) && (sa == 0 || from_sa == 0 || sa == from_sa)
            }
            None => false,
        },
        _ => false,
    }
}

/// True when a won fight that killed `killed` would mark an objective of this kind. A souls objective of that monster
/// starts the quest; [`QuestBooks::defeat`] still marks only a defeat objective.
fn kill_meets(kind: ObjectiveKind, killed: &[(u32, u32)]) -> bool {
    let has = |model: u32, count: u32| {
        count > 0 && killed.iter().any(|&(killed_model, n)| killed_model == model && n >= count)
    };
    match kind {
        ObjectiveKind::Defeat { model, count } => has(model, count),
        ObjectiveKind::DefeatAll(pairs) => !pairs.is_empty() && pairs.iter().all(|&(m, n)| has(m, n)),
        ObjectiveKind::BringSouls { monster, count, .. } => has(monster, count),
        _ => false,
    }
}

/// The condition text of each `Q` line of `missoes.txt` (`Q<quest>:<npc>:<condition>`). The condition is the last
/// field and may contain `:`. A line that is not a `Q` line is skipped. A `Q` line that does not read is an error.
pub fn parse_conditions(text: &str) -> Result<BTreeMap<u32, String>, String> {
    let mut out = BTreeMap::new();
    for (number, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || !line.starts_with('Q') {
            continue;
        }
        let at = |msg: &str| format!("quest conditions line {}: {msg}", number + 1);
        let fields: Vec<&str> = line[1..].splitn(3, ':').collect();
        let [id, _, condition] = fields.as_slice() else {
            return Err(at("a quest has three fields: Q<quest>:<npc>:<condition>"));
        };
        let id: u32 = id.parse().map_err(|_| at("quest is not a number"))?;
        out.insert(id, (*condition).to_owned());
    }
    Ok(out)
}

/// Reads the condition text of each quest from `missoes.txt`. No path or no file means none.
pub fn load_conditions(path: Option<&std::path::Path>) -> Result<BTreeMap<u32, String>, String> {
    let Some(path) = path.filter(|p| p.exists()) else {
        return Ok(BTreeMap::new());
    };
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    parse_conditions(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Reads `missoes.txt` of the data pack (spec 46 §28): `Q<quest>:<npc>:<condition>` opens a quest, `S<step>:<xp>:
/// <kamas>:<model/quantity,...>:<question>` adds a step to it and `O<objective>:<kind>:...` adds an objective to the
/// last step. Steps keep the order of the file and neighbour each other. A kind this server does not meet yet
/// (`later`, `discover` with no field) becomes [`ObjectiveKind::Later`]. A line that does not read is refused with
/// its number.
pub fn parse_table(text: &str) -> Result<Vec<Quest>, String> {
    parse_table_with(text, &GenericHints::default())
}

/// [`parse_table`] with the language hints that tie a generic objective to the NPC its text names.
pub fn parse_table_with(text: &str, hints: &GenericHints) -> Result<Vec<Quest>, String> {
    let mut quests: Vec<Quest> = Vec::new();
    let mut givers: BTreeMap<u32, u32> = BTreeMap::new();
    for (number, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let at = |msg: &str| format!("quests line {}: {msg}", number + 1);
        let num = |field: &str, what: &str| -> Result<u32, String> {
            field.parse().map_err(|_| at(&format!("{what} is not a number")))
        };
        let (kind, rest) = line.split_at(1);
        match kind {
            "Q" => {
                let fields: Vec<&str> = rest.splitn(3, ':').collect();
                let [id, npc, _condition] = fields.as_slice() else {
                    return Err(at("a quest has three fields: Q<quest>:<npc>:<condition>"));
                };
                let id = num(id, "quest")?;
                if let Some(npc) = npc.parse::<u32>().ok().filter(|n| *n != 0) {
                    givers.insert(id, npc);
                }
                quests.push(Quest {
                    id,
                    account: false,
                    repeatable: false,
                    order: None,
                    requires: None,
                    steps: Vec::new(),
                });
            }
            "S" => {
                let fields: Vec<&str> = rest.split(':').collect();
                let [id, xp, kamas, items, question] = fields.as_slice() else {
                    return Err(at("a step has five fields: S<step>:<xp>:<kamas>:<items>:<question>"));
                };
                let quest = quests.last_mut().ok_or_else(|| at("a step before any quest"))?;
                let mut reward =
                    Reward { xp: num(xp, "xp")?.into(), kamas: num(kamas, "kamas")?.into(), items: Vec::new() };
                for item in items.split(',').filter(|i| !i.is_empty()) {
                    let (model, quantity) = item.split_once('/').ok_or_else(|| at("an item is model/quantity"))?;
                    reward.items.push(RewardItem {
                        model: num(model, "item model")?,
                        quantity: num(quantity, "item quantity")?,
                    });
                }
                let id = num(id, "step")?;
                if let Some(last) = quest.steps.last_mut() {
                    last.next = Some(id);
                }
                let previous = quest.steps.last().map(|last| last.id);
                quest.steps.push(Step {
                    id,
                    objectives: Vec::new(),
                    previous,
                    next: None,
                    question: if question.is_empty() { None } else { Some(num(question, "question")?) },
                    reward,
                });
            }
            "O" => {
                let fields: Vec<&str> = rest.split(':').collect();
                let step = quests
                    .last_mut()
                    .and_then(|q| q.steps.last_mut())
                    .ok_or_else(|| at("an objective before any step"))?;
                let [id, what, args @ ..] = fields.as_slice() else {
                    return Err(at("an objective has an id and a kind"));
                };
                let objective = num(id, "objective")?;
                let kind = match (*what, args) {
                    ("talk", [npc]) => ObjectiveKind::Talk(num(npc, "npc")?),
                    ("bring", [npc, model, count]) => ObjectiveKind::Bring {
                        npc: num(npc, "npc")?,
                        model: num(model, "item model")?,
                        count: num(count, "count")?,
                    },
                    ("show", [npc, model, count]) => ObjectiveKind::Show {
                        npc: num(npc, "npc")?,
                        model: num(model, "item model")?,
                        count: num(count, "count")?,
                    },
                    ("souls", [npc, monster, count]) => ObjectiveKind::BringSouls {
                        npc: num(npc, "npc")?,
                        monster: num(monster, "monster")?,
                        count: num(count, "count")?,
                    },
                    ("defeat", [model, count]) => {
                        ObjectiveKind::Defeat { model: num(model, "monster")?, count: num(count, "count")? }
                    }
                    ("discover", []) => discover_stand_in(objective).unwrap_or(ObjectiveKind::Later),
                    ("discover", [x, y]) => ObjectiveKind::DiscoverAt {
                        x: x.parse::<i32>().map_err(|_| at("x is not a number"))?,
                        y: y.parse::<i32>().map_err(|_| at("y is not a number"))?,
                    },
                    // an escort the table gives the world coordinate of (the destination is data, not a guess)
                    ("escort", [x, y]) => ObjectiveKind::Escort {
                        x: x.parse::<i32>().map_err(|_| at("x is not a number"))?,
                        y: y.parse::<i32>().map_err(|_| at("y is not a number"))?,
                    },
                    ("later", ["0"]) => generic_stand_in(objective).unwrap_or(ObjectiveKind::Generic),
                    ("later", ["5"]) => area_stand_in(objective).unwrap_or(ObjectiveKind::Later),
                    // talk (1), show (2) and deliver (3) with no NPC or item in the dump: met like a generic one, by the
                    // NPC its texts name (spec 31 §24)
                    ("later", ["1" | "2" | "3"]) => ObjectiveKind::Generic,
                    ("later", ["11"]) => ObjectiveKind::Duel,
                    ("later", [_type]) => ObjectiveKind::Later,
                    _ => return Err(at("unknown objective kind or wrong field count")),
                };
                step.objectives.push(Objective { id: objective, kind });
            }
            _ => return Err(at("a line starts with Q, S or O")),
        }
    }
    for quest in &mut quests {
        resolve_generic(quest, givers.get(&quest.id).copied(), hints);
    }
    Ok(quests)
}

/// The NPC an objective already talks to, when its kind names one.
fn npc_of(kind: ObjectiveKind) -> Option<u32> {
    match kind {
        ObjectiveKind::Talk(npc)
        | ObjectiveKind::OnOpen(npc)
        | ObjectiveKind::Bring { npc, .. }
        | ObjectiveKind::Show { npc, .. }
        | ObjectiveKind::BringSouls { npc, .. } => Some(npc),
        _ => None,
    }
}

/// What the language files say about the generic objectives: the free text of each one and the NPC names, so a text
/// that names an NPC can be tied to that NPC (read from the pack at start-up, never kept in the repository).
#[derive(Debug, Default, Clone)]
pub struct GenericHints {
    /// Objective id -> free text.
    pub texts: BTreeMap<u32, String>,
    /// Quest id -> name of the quest.
    pub titles: BTreeMap<u32, String>,
    /// Objective id -> the (monster, count) pairs of a type 6 objective that has more than one.
    pub pairs: BTreeMap<u32, Vec<(u32, u32)>>,
    /// Step id -> description of the step (a step whose objectives name no one may still name an NPC).
    pub step_texts: BTreeMap<u32, String>,
    /// NPC model by name, for the names long enough (three letters) to be told apart in a sentence.
    pub npcs: BTreeMap<String, u32>,
    /// A capitalised word of a name that at most four NPC names carry -> the NPC with the shortest of those names.
    pub words: BTreeMap<String, u32>,
    /// Objective ids an NPC script completes by itself (`roteiros-npc.txt`): they keep their own rule.
    pub scripted: BTreeSet<u32>,
    /// Type 4 objective id -> the place in words.
    pub places: BTreeMap<u32, String>,
    /// Type 10 (escort) objective id -> where to, when the objective carries coordinates.
    pub escorts: BTreeMap<u32, Option<(i32, i32)>>,
    /// Sub-areas that have maps: id and lower-case name (the ones whose name starts with `//` are not places).
    pub subareas: Vec<(u32, String)>,
}

impl GenericHints {
    /// The model of the NPC the text names: a whole name that occurs in it (the longest wins), else a capitalised word
    /// of a name (a given name or a surname) that few NPCs share.
    fn named_in(&self, text: &str) -> Option<u32> {
        self.whole_name_in(text)
            .or_else(|| text.split(|c: char| !c.is_alphanumeric()).find_map(|word| self.words.get(word).copied()))
    }

    /// The sub-area the words of a place name: the one whose whole name is the text, else the one sharing the most
    /// words with the text (heavier), the step description and the quest title, a word weighing less the more
    /// sub-areas carry it. None when no word ties them (spec 31 §24).
    fn place_for(&self, text: &str, step: &str, title: &str) -> Option<u32> {
        let lower = text.to_lowercase();
        if let Some((id, _)) = self.subareas.iter().find(|(_, name)| *name == lower) {
            return Some(*id);
        }
        let words = |t: &str| -> BTreeSet<String> {
            t.to_lowercase()
                .split(|c: char| !c.is_alphanumeric())
                .filter(|w| w.chars().count() >= 4)
                .map(str::to_string)
                .collect()
        };
        let mut carriers: BTreeMap<String, Vec<u32>> = BTreeMap::new();
        for (id, name) in &self.subareas {
            for word in words(name) {
                carriers.entry(word).or_default().push(*id);
            }
        }
        let mut score: BTreeMap<u32, f64> = BTreeMap::new();
        for (weight, source) in [(6.0, text), (2.0, step), (1.0, title)] {
            for word in words(source) {
                if let Some(ids) = carriers.get(&word) {
                    for id in ids {
                        *score.entry(*id).or_default() += weight / ids.len() as f64;
                    }
                }
            }
        }
        score
            .into_iter()
            .filter(|(_, s)| *s >= 1.0)
            .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)))
            .map(|(id, _)| id)
    }

    fn whole_name_in(&self, text: &str) -> Option<u32> {
        let word = |c: char| c.is_alphanumeric();
        self.npcs
            .iter()
            .filter(|(name, _)| {
                text.match_indices(name.as_str()).any(|(at, found)| {
                    let before = text[..at].chars().next_back().is_none_or(|c| !word(c));
                    let after = text[at + found.len()..].chars().next().is_none_or(|c| !word(c));
                    before && after
                })
            })
            .max_by_key(|(name, _)| name.chars().count())
            .map(|(_, id)| *id)
    }

    /// Reads the objective texts and the NPC names of the language files next to `maps` (`quests_pt.json` and
    /// `npc_pt.json`). No path or no file means no hints.
    pub fn load(maps: Option<&std::path::Path>, scripts: Option<&std::path::Path>) -> Result<GenericHints, String> {
        let mut hints = GenericHints::default();
        if let Some(path) = scripts.filter(|p| p.exists()) {
            let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
            let rules = crate::scripts::Scripts::parse(&text).map_err(|e| format!("{}: {e}", path.display()))?;
            for (_, rule) in rules.all_rules() {
                for act in rule.steps.iter().chain(&rule.otherwise) {
                    if let crate::scripts::Step::Complete { objective, .. } = *act {
                        hints.scripted.insert(objective);
                    }
                }
            }
        }
        let Some(dir) = maps.and_then(|m| m.parent()) else {
            return Ok(hints);
        };
        let read = |name: &str| -> Result<Option<retro_data::lang::LangFile>, String> {
            let path = dir.join(name);
            if !path.exists() {
                return Ok(None);
            }
            let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            retro_data::destination::lang_from_json(&text).map(Some).map_err(|e| format!("{}: {e}", path.display()))
        };
        if let Some(lang) = read("quests_pt.json")? {
            let quests = retro_data::typed_lang::Quests::read(&lang);
            hints.titles = quests.names.clone();
            hints.step_texts = quests.steps.iter().map(|(id, step)| (*id, step.description.clone())).collect();
            for (id, objective) in &quests.objectives {
                match (objective.kind, objective.params.first()) {
                    (4, Some(text)) => {
                        hints.places.insert(*id, text.clone());
                    }
                    (10, _) => {
                        hints.escorts.insert(*id, quests.points.get(id).copied());
                    }
                    _ => {}
                }
            }
            for (id, objective) in quests.objectives {
                if objective.kind == 6 {
                    let numbers: Vec<u32> = objective.params.iter().filter_map(|p| p.parse().ok()).collect();
                    if numbers.len() >= 4 && numbers.len() % 2 == 0 {
                        hints.pairs.insert(id, numbers.chunks(2).map(|c| (c[0], c[1])).collect());
                    }
                }
                if objective.kind == 0 {
                    if let Some(text) = objective.params.into_iter().next() {
                        hints.texts.insert(id, text);
                    }
                }
            }
        }
        if let Some(lang) = read("maps_pt.json")? {
            let maps = retro_data::typed_lang::Maps::read(&lang);
            let with_maps: BTreeSet<u32> = maps.maps.values().map(|m| m.subarea).collect();
            hints.subareas = maps
                .subareas
                .values()
                .filter(|sub| with_maps.contains(&sub.id) && !sub.name.starts_with("//"))
                .map(|sub| (sub.id, sub.name.to_lowercase()))
                .collect();
        }
        if let Some(lang) = read("npc_pt.json")? {
            for npc in retro_data::typed_lang::Npcs::read(&lang).npcs.into_values() {
                if npc.name.chars().count() >= 3 {
                    hints.npcs.entry(npc.name).or_insert(npc.id);
                }
            }
            let mut carriers: BTreeMap<String, Vec<(usize, u32)>> = BTreeMap::new();
            for (name, id) in &hints.npcs {
                for word in name.split(|c: char| !c.is_alphanumeric()) {
                    if word.chars().count() >= 3 && word.chars().next().is_some_and(char::is_uppercase) {
                        carriers.entry(word.to_string()).or_default().push((name.chars().count(), *id));
                    }
                }
            }
            hints.words = carriers
                .into_iter()
                .filter(|(_, who)| who.len() <= 4)
                .filter_map(|(word, who)| Some((word, who.into_iter().min()?.1)))
                .collect();
        }
        Ok(hints)
    }
}

/// Stand-in for the generic objectives with no rule of their own (spec 31 §24): the pack keeps only a free text for
/// them and the reference meets them by scripts the pack does not carry. Each one is met by opening the dialog with
/// the NPC its own text names; else the NPC of the nearest other objective of the quest (the same step, then the later
/// steps, then the earlier ones); else the NPC the texts of the quest name most; else the NPC that gives the quest. A
/// quest with no NPC at all is met by opening a dialog with any NPC ([`ObjectiveKind::OnAnyOpen`]). A type 6 objective
/// the pack gives with several pairs reads them from the language file ([`ObjectiveKind::DefeatAll`]).
fn resolve_generic(quest: &mut Quest, giver: Option<u32>, hints: &GenericHints) {
    let mut named: BTreeMap<u32, u32> = BTreeMap::new();
    for objective in quest.steps.iter().flat_map(|s| &s.objectives) {
        if let Some(npc) = hints.texts.get(&objective.id).and_then(|t| hints.named_in(t)) {
            *named.entry(npc).or_default() += 1;
        }
    }
    if let Some(npc) = hints.titles.get(&quest.id).and_then(|t| hints.named_in(t)) {
        *named.entry(npc).or_default() += 1;
    }
    for step in &quest.steps {
        if let Some(npc) = hints.step_texts.get(&step.id).and_then(|t| hints.named_in(t)) {
            *named.entry(npc).or_default() += 1;
        }
    }
    let common = named.iter().max_by_key(|(npc, n)| (**n, std::cmp::Reverse(**npc))).map(|(npc, _)| *npc);
    for index in 0..quest.steps.len() {
        let order = std::iter::once(index).chain(index + 1..quest.steps.len()).chain((0..index).rev());
        let near = order.flat_map(|i| quest.steps[i].objectives.iter()).find_map(|o| npc_of(o.kind));
        let step_text = hints.step_texts.get(&quest.steps[index].id).map_or("", String::as_str);
        let step_named = hints.named_in(step_text);
        for objective in &mut quest.steps[index].objectives {
            if objective.kind == ObjectiveKind::Later {
                if let Some(pairs) = hints.pairs.get(&objective.id) {
                    // a few small lists, read once at start-up: kept for the whole run
                    objective.kind = ObjectiveKind::DefeatAll(Box::leak(pairs.clone().into_boxed_slice()));
                } else if hints.scripted.contains(&objective.id) {
                } else if let Some(text) = hints.places.get(&objective.id) {
                    let title = hints.titles.get(&quest.id).map_or("", String::as_str);
                    objective.kind = hints
                        .place_for(text, step_text, title)
                        .map_or(ObjectiveKind::DiscoverAnyMap, ObjectiveKind::DiscoverSub);
                } else if let Some(point) = hints.escorts.get(&objective.id) {
                    objective.kind =
                        point.map_or(ObjectiveKind::DiscoverAnyMap, |(x, y)| ObjectiveKind::Escort { x, y });
                }
                continue;
            }
            if objective.kind != ObjectiveKind::Generic || hints.scripted.contains(&objective.id) {
                continue;
            }
            let own = hints.texts.get(&objective.id).and_then(|t| hints.named_in(t));
            let own = own.or(step_named);
            objective.kind = own.or(near).or(common).or(giver).map_or(ObjectiveKind::OnAnyOpen, ObjectiveKind::OnOpen);
        }
    }
}

/// Reads the map positions (x, y, super-area) of the language file `maps` at `path` (spec 46 §28). No path or no
/// file means none.
pub fn load_positions(path: Option<&std::path::Path>) -> Result<BTreeMap<u32, (i32, i32, u32)>, String> {
    let Some(path) = path.filter(|p| p.exists()) else {
        return Ok(BTreeMap::new());
    };
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let lang = retro_data::destination::lang_from_json(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let maps = retro_data::typed_lang::Maps::read(&lang);
    Ok(maps.maps.values().map(|m| (m.id, (m.x, m.y, maps.superarea_of(m.id).unwrap_or(0)))).collect())
}

/// Reads the sub-area of every map of the language file `maps` at `path`. No path or no file means none.
pub fn load_subareas(path: Option<&std::path::Path>) -> Result<BTreeMap<u32, u32>, String> {
    let Some(path) = path.filter(|p| p.exists()) else {
        return Ok(BTreeMap::new());
    };
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let lang = retro_data::destination::lang_from_json(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(retro_data::typed_lang::Maps::read(&lang).maps.values().map(|m| (m.id, m.subarea)).collect())
}

/// Reads the area of every map of the language file `maps` at `path`, through its sub-area. No path or no file means
/// none.
pub fn load_areas(path: Option<&std::path::Path>) -> Result<BTreeMap<u32, u32>, String> {
    let Some(path) = path.filter(|p| p.exists()) else {
        return Ok(BTreeMap::new());
    };
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let lang = retro_data::destination::lang_from_json(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let maps = retro_data::typed_lang::Maps::read(&lang);
    Ok(maps.maps.values().filter_map(|m| maps.subareas.get(&m.subarea).map(|sub| (m.id, sub.area))).collect())
}

/// Reads the file of `path`. No path or no file means no quests.
pub fn load_table(path: Option<&std::path::Path>) -> Result<Vec<Quest>, String> {
    load_table_with(path, &GenericHints::default())
}

/// [`load_table`] with the language hints of [`GenericHints::load`].
pub fn load_table_with(path: Option<&std::path::Path>, hints: &GenericHints) -> Result<Vec<Quest>, String> {
    let Some(path) = path.filter(|p| p.exists()) else {
        return Ok(Vec::new());
    };
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    parse_table_with(&text, hints)
}

impl QuestTable {
    /// Adds the quests of `more` that the table does not have yet, so a quest already there (the hand-written
    /// catalog) wins. A quest the table refuses is skipped and named in the returned list.
    pub fn merge_missing(&mut self, more: Vec<Quest>) -> Vec<String> {
        let mut refused = Vec::new();
        for quest in more {
            if self.quests.contains_key(&quest.id) {
                continue;
            }
            if let Err(message) = self.insert(quest) {
                refused.push(message);
            }
        }
        refused
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A gain that marked an objective and did not complete the step.
    fn open(quest: u32) -> QuestGain {
        QuestGain { quest, reward: None, finished: false }
    }

    /// The synthetic quest of spec 41 §26, plus an invented reward on step 11.
    fn sample() -> Quest {
        Quest {
            id: 1,
            account: false,
            repeatable: false,
            order: None,
            requires: None,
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
        assert_eq!(books.talk(who, 7001), vec![open(1)]);
        assert_eq!(books.status(who, 1).expect("step").objectives, vec![(100, true), (101, false)]);
        assert_eq!(books.saved(who)[0].done, vec![100], "the same npc on the next step stays open");
        assert!(books.talk(who, 7001).is_empty(), "already done");

        books.set(who, 1, QuestProgress { step: 10, done: BTreeSet::new(), finished: true });
        assert!(books.talk(who, 7001).is_empty(), "a finished quest stays as it was");
        assert!(books.saved(who)[0].done.is_empty());
    }

    #[test]
    fn delivering_items_marks_only_that_objective() {
        let mut books = QuestBooks::default();
        let mut quest = sample();
        quest.steps[0].objectives[0].kind = ObjectiveKind::Bring { npc: 7001, model: 9101, count: 3 };
        quest.steps[1].objectives[0].kind = ObjectiveKind::Bring { npc: 7001, model: 9101, count: 3 };
        books.table_mut().insert(quest).expect("quest");
        let who = CharacterId(1);
        assert!(books.due_items(who, 7001).is_empty(), "no quest yet");
        assert!(books.deliver(who, 1, 7001, 100).is_none());
        books.begin(who, 1);

        assert!(books.talk(who, 7001).is_empty(), "delivering is not talking");
        assert!(books.due_items(who, 7002).is_empty(), "another npc");
        assert_eq!(
            books.due_items(who, 7001),
            vec![DueItem { quest: 1, objective: 100, model: 9101, count: 3, keep: false }]
        );
        assert_eq!(books.deliver(who, 1, 7001, 100), Some(open(1)));
        assert_eq!(books.status(who, 1).expect("step").objectives, vec![(100, true), (101, false)]);
        assert!(books.due_items(who, 7001).is_empty(), "the next step stays open");
        assert!(books.deliver(who, 1, 7001, 100).is_none(), "already done");
        assert!(books.deliver(who, 1, 7001, 102).is_none(), "another step");

        books.set(who, 1, QuestProgress { step: 10, done: BTreeSet::new(), finished: true });
        assert!(books.due_items(who, 7001).is_empty(), "a finished quest stays as it was");
        assert!(books.deliver(who, 1, 7001, 100).is_none());
        assert!(books.saved(who)[0].done.is_empty());
    }

    #[test]
    fn defeating_the_monsters_alone_marks_only_that_objective() {
        let mut books = QuestBooks::default();
        let mut quest = sample();
        quest.steps[0].objectives[0].kind = ObjectiveKind::Defeat { model: 9001, count: 2 };
        quest.steps[0].objectives[1].kind = ObjectiveKind::Defeat { model: 9001, count: 0 };
        quest.steps[1].objectives[0].kind = ObjectiveKind::Defeat { model: 9001, count: 1 };
        books.table_mut().insert(quest).expect("quest");
        let who = CharacterId(1);
        let two = [(9001, 2)];
        assert!(books.defeat(who, &two).is_empty(), "no quest yet");
        books.begin(who, 1);

        assert!(books.defeat(who, &[(9002, 2)]).is_empty(), "another model");
        assert!(books.defeat(who, &[(9001, 1)]).is_empty(), "one is short of two, and nothing is kept");
        assert!(books.defeat(who, &[(9001, 1)]).is_empty(), "two fights of one do not add up to two");
        assert_eq!(books.status(who, 1).expect("step").objectives, vec![(100, false), (101, false)]);

        assert_eq!(books.defeat(who, &two), vec![open(1)], "a mate in the fight is credited as well");
        assert_eq!(books.status(who, 1).expect("step").objectives, vec![(100, true), (101, false)]);
        assert_eq!(books.saved(who)[0].done, vec![100], "a count of zero and the next step stay open");
        assert!(books.defeat(who, &two).is_empty(), "already done");

        books.set(who, 1, QuestProgress { step: 10, done: BTreeSet::new(), finished: true });
        assert!(books.defeat(who, &two).is_empty(), "a finished quest stays as it was");
        assert!(books.saved(who)[0].done.is_empty());
    }

    #[test]
    fn discovering_a_position_needs_the_coordinates_and_the_same_super_area() {
        let mut books = QuestBooks::default();
        let mut quest = sample();
        quest.steps[0].objectives[0].kind = ObjectiveKind::DiscoverAt { x: 1, y: 5 };
        books.table_mut().insert(quest).expect("quest");
        // 10 and 11 share 1,5 in super-areas 3 and 0; 12 is elsewhere
        books.set_positions(BTreeMap::from([(10, (1, 5, 3)), (11, (1, 5, 0)), (12, (2, 5, 3)), (13, (1, 5, 7))]));
        let who = CharacterId(1);
        books.begin(who, 1);
        assert!(books.discover(who, 12).is_empty(), "other coordinates");
        assert!(books.discover(who, 99).is_empty(), "no position known");
        assert!(books.arrive(who, 13, Some(10)).is_empty(), "same coordinates, another super-area");
        assert_eq!(books.arrive(who, 10, Some(12)), vec![open(1)]);
        assert_eq!(books.status(who, 1).expect("step").objectives, vec![(100, true), (101, false)]);
        assert!(books.arrive(who, 11, None).is_empty(), "already done");
    }

    #[test]
    fn discovering_the_map_marks_only_that_objective() {
        let mut books = QuestBooks::default();
        let mut quest = sample();
        quest.steps[0].objectives[0].kind = ObjectiveKind::Discover(1003);
        quest.steps[1].objectives[0].kind = ObjectiveKind::Discover(1003);
        books.table_mut().insert(quest).expect("quest");
        let who = CharacterId(1);
        assert!(books.discover(who, 1003).is_empty(), "no quest yet");
        books.begin(who, 1);

        assert!(books.discover(who, 1002).is_empty(), "another map");
        assert!(books.talk(who, 1003).is_empty(), "arriving is not talking");
        assert_eq!(books.status(who, 1).expect("step").objectives, vec![(100, false), (101, false)]);

        assert_eq!(books.discover(who, 1003), vec![open(1)]);
        assert_eq!(books.status(who, 1).expect("step").objectives, vec![(100, true), (101, false)]);
        assert_eq!(books.saved(who)[0].done, vec![100], "the same map on the next step stays open");
        assert_eq!(books.saved(who)[0].step, 10);
        assert!(!books.entries(who)[0].finished);
        assert!(books.discover(who, 1003).is_empty(), "already done");

        books.set(who, 1, QuestProgress { step: 10, done: BTreeSet::new(), finished: true });
        assert!(books.discover(who, 1003).is_empty(), "a finished quest stays as it was");
        assert!(books.saved(who)[0].done.is_empty());
    }

    #[test]
    fn a_generic_objective_is_met_by_its_answer_or_its_opening_and_an_area_by_any_of_its_maps() {
        let mut books = QuestBooks::default();
        let mut quest = sample();
        quest.steps[0].objectives[0].kind = ObjectiveKind::OnAnswer(1973);
        quest.steps[0].objectives[1].kind = ObjectiveKind::OnOpen(470);
        quest.steps[1].objectives[0].kind = ObjectiveKind::DiscoverArea(3);
        books.table_mut().insert(quest).expect("quest");
        books.set_areas(BTreeMap::from([(999, 3), (1000, 3), (7411, 18)]));
        let who = CharacterId(1);
        assert!(books.answer(who, 1973).is_empty(), "no quest yet");
        books.begin(who, 1);

        assert!(books.answer(who, 1832).is_empty(), "another answer");
        assert!(books.discover(who, 999).is_empty(), "an area is not met on the first step");
        assert_eq!(books.status(who, 1).expect("step").objectives, vec![(100, false), (101, false)]);
        assert_eq!(books.answer(who, 1973), vec![open(1)]);
        assert!(books.answer(who, 1973).is_empty(), "already done");
        assert_eq!(books.status(who, 1).expect("step").objectives, vec![(100, true), (101, false)]);
        assert!(books.talk(who, 471).is_empty(), "another NPC");
        let gains = books.talk(who, 470);
        assert_eq!(gains.len(), 1);
        assert!(gains[0].reward.is_some() && !gains[0].finished, "the opening ends the step: {gains:?}");
        books.advance(who, 1);

        assert!(books.discover(who, 7411).is_empty(), "another area");
        assert!(books.discover(who, 5).is_empty(), "a map of no area");
        assert!(books.answer(who, 1973).is_empty(), "an answer is not an area");
        let gains = books.discover(who, 1000);
        assert_eq!(gains.len(), 1, "any map of the area meets it: {gains:?}");
        assert!(gains[0].finished);
    }

    #[test]
    fn a_generic_and_an_area_objective_read_the_stand_in_tables() {
        let quests = parse_table(
            "Q8:0:\nS21:0:0::\nO48:later:0\nO149:later:0\nO284:later:5\nO999:later:5\nO204:later:0\nO263:later:0\n",
        )
        .expect("file");
        let kinds: Vec<_> = quests[0].steps[0].objectives.iter().map(|o| o.kind).collect();
        assert_eq!(
            kinds,
            vec![
                ObjectiveKind::OnAnswer(1973),
                ObjectiveKind::OnOpen(470),
                ObjectiveKind::DiscoverArea(3),
                ObjectiveKind::Later,
                ObjectiveKind::OnAnswer(1953),
                ObjectiveKind::OnOpen(470),
            ]
        );
    }

    /// One step, no neighbour, so completing it finishes the quest.
    fn lone(id: u32, objective: Objective, reward: Reward, requires: Option<u32>) -> Quest {
        Quest {
            id,
            account: false,
            repeatable: false,
            order: None,
            requires,
            steps: vec![Step {
                id: 10,
                objectives: vec![objective],
                previous: None,
                next: None,
                question: None,
                reward,
            }],
        }
    }

    #[test]
    fn the_reward_is_paid_when_the_step_is_completed_and_the_last_step_finishes_the_quest() {
        let mut books = QuestBooks::default();
        let reward = Reward { xp: 40, kamas: 10, items: vec![RewardItem { model: 700, quantity: 1 }] };
        let mut ongoing = sample();
        ongoing.steps[0].objectives = vec![
            Objective { id: 100, kind: ObjectiveKind::Talk(7001) },
            Objective { id: 101, kind: ObjectiveKind::Talk(7002) },
        ];
        ongoing.steps[0].reward = reward.clone();
        books.table_mut().insert(ongoing).expect("quest");
        let who = CharacterId(1);
        books.begin(who, 1);

        assert_eq!(books.talk(who, 7001), vec![open(1)], "one objective left: no reward");
        assert!(!books.entries(who)[0].finished);
        let paid = books.talk(who, 7002);
        assert_eq!(paid, vec![QuestGain { quest: 1, reward: Some(reward.clone()), finished: false }]);
        assert_eq!(books.saved(who)[0].step, 10, "a step with a neighbour does not advance");
        assert!(!books.saved(who)[0].finished);
        assert!(books.talk(who, 7002).is_empty(), "the reward is not paid again");

        books.set(who, 1, QuestProgress { step: 11, done: BTreeSet::new(), finished: false });
        let last = books.talk(who, 7001);
        assert!(last.is_empty(), "step 11 does not ask to talk to 7001");
        let mut last_step = sample();
        last_step.id = 3;
        last_step.steps[1].objectives[0].kind = ObjectiveKind::Talk(7001);
        last_step.steps[1].reward = Reward { xp: 5, kamas: 0, items: vec![] };
        books.table_mut().insert(last_step).expect("quest 3");
        assert_eq!(books.begin(who, 3), Some(10));
        books.set(who, 3, QuestProgress { step: 11, done: BTreeSet::new(), finished: false });
        assert_eq!(
            books.talk(who, 7001),
            vec![QuestGain { quest: 3, reward: Some(Reward { xp: 5, kamas: 0, items: vec![] }), finished: true }]
        );
        assert!(books.entries(who).iter().any(|entry| entry.id == 3 && entry.finished));
        assert_eq!(books.saved(who).iter().find(|row| row.quest == 3).expect("quest 3").step, 11);
        assert!(books.talk(who, 7001).is_empty(), "a finished quest pays nothing more");
    }

    #[test]
    fn a_quest_starts_only_after_the_one_it_requires_is_finished() {
        let mut books = QuestBooks::default();
        let talk = Objective { id: 100, kind: ObjectiveKind::Talk(7001) };
        books.table_mut().insert(lone(1, talk, Reward::default(), None)).expect("quest 1");
        books
            .table_mut()
            .insert(lone(2, Objective { id: 200, kind: ObjectiveKind::Later }, Reward::default(), Some(1)))
            .expect("quest 2");
        let who = CharacterId(1);
        let other = CharacterId(2);

        assert_eq!(books.begin(who, 2), None, "the required quest is not finished");
        assert!(books.status(who, 2).is_none());
        assert_eq!(books.begin(who, 1), Some(10));
        assert_eq!(books.begin(who, 2), None, "started is not finished");
        assert!(books.talk(who, 7001)[0].finished, "the only step has no neighbour");
        assert_eq!(books.begin(other, 2), None, "another character does not count");
        assert_eq!(books.begin(who, 2), Some(10));
        assert_eq!(books.begin(who, 2), None, "already started");
    }

    #[test]
    fn an_answer_advances_only_a_completed_step_that_has_a_next() {
        let mut books = QuestBooks::default();
        let mut quest = sample();
        quest.steps[0].objectives = vec![
            Objective { id: 100, kind: ObjectiveKind::Talk(7001) },
            Objective { id: 101, kind: ObjectiveKind::Talk(7002) },
        ];
        books.table_mut().insert(quest).expect("quest");
        let who = CharacterId(1);
        let other = CharacterId(2);

        assert_eq!(books.advance(who, 1), None, "the character has no quest");
        assert_eq!(books.advance(who, 9), None, "the catalog has no such quest");
        assert_eq!(books.begin(who, 1), Some(10));
        assert_eq!(books.advance(who, 1), None, "both objectives are still open");
        books.talk(who, 7001);
        assert_eq!(books.advance(who, 1), None, "one objective is still open");
        assert_eq!(books.saved(who)[0].step, 10);
        books.talk(who, 7002);
        assert_eq!(books.saved(who)[0].step, 10, "completing the step does not advance it");
        assert_eq!(books.advance(other, 1), None, "another character does not move this one");
        assert_eq!(books.advance(who, 1), Some(11));
        assert_eq!(books.saved(who)[0].step, 11);
        assert!(books.saved(who)[0].done.is_empty(), "the next step starts undone");
        assert!(!books.saved(who)[0].finished);
        assert_eq!(books.advance(who, 1), None, "the next step is still open");

        books.set(who, 1, QuestProgress { step: 11, done: BTreeSet::from([102]), finished: true });
        assert_eq!(books.advance(who, 1), None, "a finished quest stays");
        assert_eq!(books.saved(who)[0].step, 11);

        books
            .table_mut()
            .insert(lone(2, Objective { id: 200, kind: ObjectiveKind::Later }, Reward::default(), None))
            .expect("quest 2");
        books.set(who, 2, QuestProgress { step: 10, done: BTreeSet::from([200]), finished: false });
        assert_eq!(books.advance(who, 2), None, "a step with no next neighbour stays");
        assert!(!books.saved(who).iter().find(|row| row.quest == 2).expect("quest 2").finished);
    }

    /// The Astrub catalog holds the three quests with the pack's ids, and none of them clashes with the Incarnam one.
    #[test]
    fn the_astrub_catalog_holds_three_quests_with_the_pack_ids() {
        let mut table = QuestTable::default();
        for quest in incarnam().into_iter().chain(astrub()) {
            table.insert(quest).expect("quest");
        }
        let steps = |q: u32| table.get(q).expect("quest").steps.iter().map(|s| (s.id, s.next)).collect::<Vec<_>>();
        assert_eq!(steps(9), vec![(23, Some(27)), (27, None)]);
        assert_eq!(steps(12), vec![(38, Some(39)), (39, Some(40)), (40, None)]);
        assert_eq!(steps(147), vec![(263, None)]);
        let step = table.step(147, 263).expect("step");
        assert_eq!(step.reward, Reward { xp: 7500, kamas: 4000, items: vec![] });
        assert_eq!(step.objectives.len(), 2);
    }

    #[test]
    fn the_incarnam_catalog_holds_the_first_twelve_quests() {
        let mut table = QuestTable::default();
        for quest in incarnam() {
            table.insert(quest).expect("quest");
        }
        assert_eq!(table.len(), 24);

        // 172: one step, defeat the class monster alone and talk to 843, 105 XP.
        let quest = table.get(172).expect("quest 172");
        assert!(!quest.account);
        assert!(!quest.repeatable);
        assert_eq!(quest.requires, None);
        assert_eq!(quest.steps.len(), 1);
        let step = &quest.steps[0];
        assert_eq!((step.previous, step.next), (None, None));
        assert_eq!(step.question, Some(3548));
        assert_eq!(step.reward, Reward { xp: 105, kamas: 0, items: vec![] });
        assert!(step.objectives.iter().any(|o| o.kind == ObjectiveKind::Defeat { model: 973, count: 1 }));
        assert!(step.objectives.iter().any(|o| o.kind == ObjectiveKind::Talk(843)));

        // 173: deliver 3 of 384 to 846 (120 XP + 150 kamas), then discover 10307 (25 XP).
        let quest = table.get(173).expect("quest 173");
        assert_eq!(quest.steps.len(), 2);
        let first = table.step(173, 332).expect("step 332");
        assert_eq!(first.next, Some(346));
        assert_eq!(first.question, Some(3567));
        assert_eq!(first.reward, Reward { xp: 120, kamas: 150, items: vec![] });
        assert!(first.objectives.iter().any(|o| o.kind == ObjectiveKind::Bring { npc: 846, model: 384, count: 3 }));
        let second = table.step(173, 346).expect("step 346");
        assert_eq!((second.previous, second.next), (Some(332), None));
        assert_eq!(second.question, None);
        assert_eq!(second.reward, Reward { xp: 25, kamas: 0, items: vec![] });
        assert!(second.objectives.iter().any(|o| o.kind == ObjectiveKind::Discover(10307)));

        // 174: one step, defeat 976, 974, 971 and 980 alone, 370 XP + item 8536.
        let quest = table.get(174).expect("quest 174");
        assert_eq!(quest.requires, None);
        assert_eq!(quest.steps.len(), 1);
        let step = &quest.steps[0];
        assert_eq!((step.previous, step.next), (None, None));
        assert_eq!(step.question, Some(3573));
        assert_eq!(step.reward, Reward { xp: 370, kamas: 0, items: vec![RewardItem { model: 8536, quantity: 1 }] });
        for model in [976, 974, 971, 980] {
            assert!(step.objectives.iter().any(|o| o.kind == ObjectiveKind::Defeat { model, count: 1 }));
        }

        // 179: one step, talk to 860, 861, 862 and back to 855, 230 XP.
        let quest = table.get(179).expect("quest 179");
        assert_eq!(quest.steps.len(), 1);
        let step = &quest.steps[0];
        assert_eq!(step.question, Some(3636));
        assert_eq!(step.reward, Reward { xp: 230, kamas: 0, items: vec![] });
        for npc in [860, 861, 862, 855] {
            assert!(step.objectives.iter().any(|o| o.kind == ObjectiveKind::Talk(npc)));
        }

        // 180: one step, talk to 858, 859, 848 and back to 855, 150 XP + item 8535; requires 179.
        let quest = table.get(180).expect("quest 180");
        assert_eq!(quest.requires, Some(179));
        assert_eq!(quest.steps.len(), 1);
        let step = &quest.steps[0];
        assert_eq!((step.previous, step.next), (None, None));
        assert_eq!(step.question, Some(3637));
        assert_eq!(step.reward, Reward { xp: 150, kamas: 0, items: vec![RewardItem { model: 8535, quantity: 1 }] });
        for npc in [858, 859, 848, 855] {
            assert!(step.objectives.iter().any(|o| o.kind == ObjectiveKind::Talk(npc)));
        }

        // 181: two steps as in the pack: talk to 857 (343, 50 XP), then deliver 1 of 8528 to 858 (342, 75 kamas).
        let quest = table.get(181).expect("quest 181");
        assert_eq!(quest.requires, None);
        assert_eq!(quest.steps.len(), 2);
        let step = &quest.steps[0];
        assert_eq!((step.id, step.previous, step.next), (343, None, Some(342)));
        assert_eq!(step.question, Some(3646));
        assert_eq!(step.reward, Reward { xp: 50, kamas: 0, items: vec![] });
        assert_eq!(step.objectives, vec![Objective { id: 745, kind: ObjectiveKind::Talk(857) }]);
        let step = &quest.steps[1];
        assert_eq!((step.id, step.previous, step.next), (342, Some(343), None));
        assert_eq!(step.question, Some(3659));
        assert_eq!(step.reward, Reward { xp: 0, kamas: 75, items: vec![] });
        assert_eq!(
            step.objectives,
            vec![Objective { id: 744, kind: ObjectiveKind::Bring { npc: 858, model: 8528, count: 1 } }]
        );

        // 182: one step, deliver 1 of 8529 to 859, 150 XP; requires 181.
        let quest = table.get(182).expect("quest 182");
        assert_eq!(quest.requires, Some(181));
        assert_eq!(quest.steps.len(), 1);
        let step = &quest.steps[0];
        assert_eq!((step.previous, step.next), (None, None));
        assert_eq!(step.reward, Reward { xp: 150, kamas: 0, items: vec![] });
        assert!(step.objectives.iter().any(|o| o.kind == ObjectiveKind::Bring { npc: 859, model: 8529, count: 1 }));

        // 183: one step, talk to 868, 20 XP.
        let quest = table.get(183).expect("quest 183");
        assert_eq!(quest.requires, None);
        assert_eq!(quest.steps.len(), 1);
        let step = &quest.steps[0];
        assert_eq!((step.previous, step.next), (None, None));
        assert_eq!(step.question, Some(3706));
        assert_eq!(step.reward, Reward { xp: 20, kamas: 0, items: vec![] });
        assert!(step.objectives.iter().any(|o| o.kind == ObjectiveKind::Later));

        // 184: one step, deliver 6 of 289 and 6 of 421 to 869, 250 XP + 2 of 6897 + 1 of 8537.
        let quest = table.get(184).expect("quest 184");
        assert_eq!(quest.requires, None);
        assert_eq!(quest.steps.len(), 1);
        let step = &quest.steps[0];
        assert_eq!((step.previous, step.next), (None, None));
        assert_eq!(step.question, Some(3710));
        assert_eq!(
            step.reward,
            Reward {
                xp: 250,
                kamas: 0,
                items: vec![RewardItem { model: 6897, quantity: 2 }, RewardItem { model: 8537, quantity: 1 },],
            }
        );
        assert!(step.objectives.iter().any(|o| o.kind == ObjectiveKind::Bring { npc: 869, model: 289, count: 6 }));
        assert!(step.objectives.iter().any(|o| o.kind == ObjectiveKind::Bring { npc: 869, model: 421, count: 6 }));

        // 185: one step, deliver 4 of 311 to 870, 75 XP + 25 kamas.
        let quest = table.get(185).expect("quest 185");
        assert_eq!(quest.requires, None);
        assert_eq!(quest.steps.len(), 1);
        let step = &quest.steps[0];
        assert_eq!((step.previous, step.next), (None, None));
        assert_eq!(step.question, Some(3718));
        assert_eq!(step.reward, Reward { xp: 75, kamas: 25, items: vec![] });
        assert!(step.objectives.iter().any(|o| o.kind == ObjectiveKind::Bring { npc: 870, model: 311, count: 4 }));

        // 186: one step (351), talk to 870, 75 XP.
        let quest = table.get(186).expect("quest 186");
        assert_eq!(quest.requires, None);
        assert_eq!(quest.steps.len(), 1);
        let step = &quest.steps[0];
        assert_eq!((step.id, step.previous, step.next, step.question), (351, None, None, Some(3726)));
        assert_eq!(step.reward, Reward { xp: 75, kamas: 0, items: vec![] });
        assert!(step.objectives.iter().any(|o| o.id == 759 && o.kind == ObjectiveKind::Talk(870)));

        // 188: one step, defeat 999 alone (the only objective), 25 XP.
        let quest = table.get(188).expect("quest 188");
        assert_eq!(quest.requires, None);
        assert_eq!(quest.steps.len(), 1);
        let step = &quest.steps[0];
        assert_eq!((step.previous, step.next), (None, None));
        assert_eq!(step.question, Some(3771));
        assert_eq!(step.reward, Reward { xp: 25, kamas: 0, items: vec![] });
        assert!(step.objectives.iter().any(|o| o.kind == ObjectiveKind::Defeat { model: 999, count: 1 }));
        assert_eq!(step.objectives.len(), 1, "no talk objective: the fight ends the quest");

        // 192: one step (364), five deliveries to NPC 874 (objectives 787 to 791), no reward and no question.
        let quest = table.get(192).expect("quest 192");
        assert_eq!(quest.requires, None);
        assert_eq!(quest.steps.len(), 1);
        let step = &quest.steps[0];
        assert_eq!((step.id, step.previous, step.next, step.question), (364, None, None, None));
        assert_eq!(step.reward, Reward::default());
        let wanted = [(787, 8546, 1), (788, 421, 5), (789, 303, 10), (790, 1782, 1), (791, 289, 10)];
        assert_eq!(step.objectives.len(), wanted.len());
        for (objective, (id, model, count)) in step.objectives.iter().zip(wanted) {
            assert_eq!(*objective, Objective { id, kind: ObjectiveKind::Bring { npc: 874, model, count } });
        }

        // 193: one step (365), defeat 984 alone and talk to 884, 55 XP + 1 of the first dungeon key 8545 (spec 31 §20, spec 50 §2).
        let quest = table.get(193).expect("quest 193");
        assert_eq!(quest.requires, None);
        assert_eq!(quest.steps.len(), 1);
        let step = &quest.steps[0];
        assert_eq!((step.id, step.previous, step.next, step.question), (365, None, None, Some(3815)));
        assert_eq!(step.reward, Reward { xp: 55, kamas: 0, items: vec![RewardItem { model: 8545, quantity: 1 }] });
        assert!(step
            .objectives
            .iter()
            .any(|o| o.id == 793 && o.kind == ObjectiveKind::Defeat { model: 984, count: 1 }));
        assert!(step.objectives.iter().any(|o| o.id == 794 && o.kind == ObjectiveKind::Talk(884)));

        // 194: two steps, talk to 872 (366, 15 XP and 10 kamas) then deliver 1 of 8543 to 878 (367, no reward).
        let quest = table.get(194).expect("quest 194");
        assert_eq!(quest.requires, None);
        assert_eq!(quest.steps.len(), 2);
        let (first, second) = (&quest.steps[0], &quest.steps[1]);
        assert_eq!((first.id, first.previous, first.next, first.question), (366, None, Some(367), Some(3814)));
        assert_eq!(first.reward, Reward { xp: 15, kamas: 10, items: vec![] });
        assert_eq!(first.objectives, vec![Objective { id: 795, kind: ObjectiveKind::Talk(872) }]);
        assert_eq!((second.id, second.previous, second.next, second.question), (367, Some(366), None, Some(3817)));
        assert_eq!(second.reward, Reward::default());
        assert_eq!(
            second.objectives,
            vec![Objective { id: 796, kind: ObjectiveKind::Bring { npc: 878, model: 8543, count: 1 } }]
        );

        // 195: one step (368), defeat 979, 980 and 981 once each, talk to 854; 195 XP.
        let quest = table.get(195).expect("quest 195");
        assert_eq!(quest.steps.len(), 1);
        let step = &quest.steps[0];
        assert_eq!((step.id, step.question, step.next), (368, None, None));
        assert_eq!(step.reward, Reward { xp: 195, kamas: 0, items: vec![] });
        assert_eq!(
            step.objectives,
            vec![
                Objective { id: 797, kind: ObjectiveKind::Defeat { model: 979, count: 1 } },
                Objective { id: 798, kind: ObjectiveKind::Defeat { model: 980, count: 1 } },
                Objective { id: 799, kind: ObjectiveKind::Defeat { model: 981, count: 1 } },
                Objective { id: 800, kind: ObjectiveKind::Talk(854) },
            ]
        );

        // 196: one step (369), defeat 976, 977 and 975 once each, talk to 854; 195 XP.
        let quest = table.get(196).expect("quest 196");
        assert_eq!(quest.steps.len(), 1);
        let step = &quest.steps[0];
        assert_eq!((step.id, step.question, step.next), (369, None, None));
        assert_eq!(step.reward, Reward { xp: 195, kamas: 0, items: vec![] });
        assert_eq!(
            step.objectives,
            vec![
                Objective { id: 801, kind: ObjectiveKind::Defeat { model: 976, count: 1 } },
                Objective { id: 802, kind: ObjectiveKind::Defeat { model: 977, count: 1 } },
                Objective { id: 803, kind: ObjectiveKind::Defeat { model: 975, count: 1 } },
                Objective { id: 804, kind: ObjectiveKind::Talk(854) },
            ]
        );

        // 197: one step (370), defeat 996 twice, talk to 854; 195 XP.
        let quest = table.get(197).expect("quest 197");
        assert_eq!(quest.steps.len(), 1);
        let step = &quest.steps[0];
        assert_eq!((step.id, step.question, step.next), (370, None, None));
        assert_eq!(step.reward, Reward { xp: 195, kamas: 0, items: vec![] });
        assert_eq!(
            step.objectives,
            vec![
                Objective { id: 805, kind: ObjectiveKind::Defeat { model: 996, count: 2 } },
                Objective { id: 806, kind: ObjectiveKind::Talk(854) },
            ]
        );

        // 198: one step (371), defeat 1001 alone, talk to 886; question 3830, no reward.
        let quest = table.get(198).expect("quest 198");
        assert_eq!(quest.steps.len(), 1);
        let step = &quest.steps[0];
        assert_eq!((step.id, step.question, step.next), (371, Some(3830), None));
        assert_eq!(step.reward, Reward::default());
        assert_eq!(
            step.objectives,
            vec![
                Objective { id: 808, kind: ObjectiveKind::Defeat { model: 1001, count: 1 } },
                Objective { id: 809, kind: ObjectiveKind::Talk(886) },
            ]
        );

        // 199: one step (372), deliver 2 of item 884 to 887; 75 XP and 75 kamas.
        let quest = table.get(199).expect("quest 199");
        assert_eq!(quest.steps.len(), 1);
        let step = &quest.steps[0];
        assert_eq!((step.id, step.question, step.next), (372, None, None));
        assert_eq!(step.reward, Reward { xp: 75, kamas: 75, items: vec![] });
        assert_eq!(
            step.objectives,
            vec![Objective { id: 810, kind: ObjectiveKind::Bring { npc: 887, model: 884, count: 2 } }]
        );

        // 191: one step (363), defeat 1002 alone; 500 XP + item 8534.
        let quest = table.get(191).expect("quest 191");
        let step = &quest.steps[0];
        assert_eq!((step.id, step.question), (363, None));
        assert_eq!(step.reward, Reward { xp: 500, kamas: 0, items: vec![RewardItem { model: 8534, quantity: 1 }] });
        assert_eq!(step.objectives, vec![Objective { id: 786, kind: ObjectiveKind::Defeat { model: 1002, count: 1 } }]);

        // 189: one step (361) with the objective 782 that only the script of NPC 879 completes; 20 XP.
        let quest = table.get(189).expect("quest 189");
        assert_eq!(quest.steps.len(), 1);
        let step = &quest.steps[0];
        assert_eq!((step.id, step.question), (361, None));
        assert_eq!(step.reward, Reward { xp: 20, kamas: 0, items: vec![] });
        assert_eq!(step.objectives, vec![Objective { id: 782, kind: ObjectiveKind::Later }]);

        // 190: one step (362) with a discover at 1,5 (783) and a talk to 878 (784); no reward, no question.
        let quest = table.get(190).expect("quest 190");
        assert_eq!(quest.steps.len(), 1);
        let step = &quest.steps[0];
        assert_eq!((step.id, step.question, &step.reward), (362, None, &Reward::default()));
        assert_eq!(
            step.objectives,
            vec![
                Objective { id: 783, kind: ObjectiveKind::DiscoverAt { x: 1, y: 5 } },
                Objective { id: 784, kind: ObjectiveKind::Talk(878) },
            ]
        );

        // 200: one step (373) with the objective 811 that only the script of NPC 891 completes; 10 XP.
        let quest = table.get(200).expect("quest 200");
        assert_eq!(quest.steps.len(), 1);
        let step = &quest.steps[0];
        assert_eq!((step.id, step.question), (373, Some(3854)));
        assert_eq!(step.reward, Reward { xp: 10, kamas: 0, items: vec![] });
        assert_eq!(step.objectives, vec![Objective { id: 811, kind: ObjectiveKind::Later }]);
    }

    #[test]
    fn a_discover_with_no_coordinates_reads_the_stand_in_table() {
        let quests = parse_table("Q3:0:\nS4:0:0::\nO287:discover\nO192:discover\nO3503:discover\n").expect("file");
        let kinds: Vec<_> = quests[0].steps[0].objectives.iter().map(|o| o.kind).collect();
        assert!(matches!(kinds[0], ObjectiveKind::DiscoverAny(maps) if maps.contains(&7402) && maps.len() == 27));
        assert_eq!(kinds[1], ObjectiveKind::Discover(7386));
        assert_eq!(kinds[2], ObjectiveKind::Later, "an objective with no stand-in stays later");
        let real = parse_table("Q45:0:\nS135:0:0::\nO264:discover\n").expect("file");
        assert_eq!(real[0].steps[0].objectives[0].kind, ObjectiveKind::Discover(7571));
        let more = parse_table("Q4:0:\nS5:0:0::\nO454:discover\nO465:discover\nO159:discover\n").expect("file");
        let kinds: Vec<_> = more[0].steps[0].objectives.iter().map(|o| o.kind).collect();
        assert!(matches!(kinds[0], ObjectiveKind::DiscoverAny(maps) if maps.contains(&741)));
        assert!(matches!(kinds[1], ObjectiveKind::DiscoverAny(maps) if maps.len() == 6 && maps.contains(&1048)));
        assert!(matches!(kinds[2], ObjectiveKind::DiscoverAny(maps) if maps.contains(&7470)));
    }

    #[test]
    fn an_escort_with_a_coordinate_in_the_table_needs_no_language_hint() {
        let text = "Q1:0:\nS1:0:0::\nO7:escort:7:-18\nO8:later:10\n";
        let mut hints = GenericHints::default();
        hints.escorts.insert(7, Some((1, 1)));
        let quests = parse_table_with(text, &hints).expect("file");
        let kinds: Vec<_> = quests[0].steps[0].objectives.iter().map(|o| o.kind).collect();
        // the table coordinate wins over the language hint; the escort with none keeps the old fallback
        assert_eq!(kinds, vec![ObjectiveKind::Escort { x: 7, y: -18 }, ObjectiveKind::Later]);
        assert!(parse_table("Q1:0:\nS1:0:0::\nO7:escort:x:2\n").is_err());
    }

    /// The Incarnam and Astrub discover objectives with no field in the pack are 13 (the table of spec 41 section 26):
    /// 12 of them are a place read from the text, and only 264 comes from a quest script of the reference.
    #[test]
    fn the_thirteen_discover_objectives_of_the_early_quests_all_have_a_stand_in() {
        let ids = [178, 286, 287, 264, 192, 198, 454, 159, 460, 462, 463, 465, 466];
        let text: String = ids.iter().map(|id| format!("Q9:0:\nS1:0:0::\nO{id}:discover\n")).collect();
        let quests = parse_table(&text).expect("file");
        let kinds: Vec<_> = quests.iter().flat_map(|q| q.steps.iter()).flat_map(|s| s.objectives.iter()).collect();
        assert_eq!(kinds.len(), 13);
        assert!(kinds.iter().all(|o| o.kind != ObjectiveKind::Later), "every one reads a stand-in");
        let single: Vec<u32> =
            kinds.iter().filter(|o| matches!(o.kind, ObjectiveKind::Discover(_))).map(|o| o.id).collect();
        assert_eq!(single, vec![264, 192, 198], "one real map, two single-map readings of the text");
    }

    #[test]
    fn the_text_only_objectives_of_quests_3_4_and_24_read_their_stand_ins() {
        let text = "Q24:0:\nS71:0:0::\nO127:discover\nO128:discover\nO129:discover\nS72:0:0::\nO132:later:0\n\
                    Q4:0:\nS7:0:0::\nO35:later:0\nO36:discover\nO40:discover\nO41:later:0\nO39:later:0\n\
                    Q3:0:\nS2:0:0::\nO2:discover\nO32:later:0\nS32:0:0::\nO148:later:0\nO315:later:0\n";
        let quests = parse_table(text).expect("file");
        let kinds: Vec<Vec<ObjectiveKind>> =
            quests.iter().map(|q| q.steps.iter().flat_map(|s| s.objectives.iter().map(|o| o.kind)).collect()).collect();
        assert_eq!(
            kinds[0],
            vec![
                ObjectiveKind::DiscoverAny(&ASTRUB_FOREST),
                ObjectiveKind::DiscoverAny(&ASTRUB_MINES),
                ObjectiveKind::DiscoverAny(&ASTRUB_SOUTHEAST),
                ObjectiveKind::DiscoverAny(&ASTRUB_MINES),
            ]
        );
        assert_eq!(
            kinds[1],
            vec![
                ObjectiveKind::OnOpen(502),
                ObjectiveKind::Discover(7410),
                ObjectiveKind::Discover(7411),
                ObjectiveKind::OnOpen(457),
                ObjectiveKind::OnOpen(464),
            ]
        );
        assert_eq!(
            kinds[2],
            vec![
                ObjectiveKind::Discover(7396),
                ObjectiveKind::OnOpen(449),
                ObjectiveKind::OnOpen(449),
                ObjectiveKind::OnOpen(449),
            ]
        );
    }

    #[test]
    fn the_lair_objective_of_quest_13_reads_the_map_of_its_fixed_group() {
        let quests = parse_table("Q13:0:\nS36:0:0::\nO67:discover\n").expect("file");
        assert_eq!(quests[0].steps[0].objectives[0].kind, ObjectiveKind::Discover(7323));
    }

    #[test]
    fn the_quest_file_reads_and_the_hand_catalog_wins() {
        let text = "# header\nQ172:843:\nS329:105:0::3548\nO701:defeat:973:1\nO713:talk:843\nQ173:0:1:32\nS332:120:150:8536/2:\n\
                    O720:bring:846:384:3\nS346:25:0::\nO750:discover:5:1\nO751:discover\nO752:later:9\n";
        let quests = parse_table(text).expect("file");
        assert_eq!(quests.len(), 2);
        let q = &quests[1];
        assert_eq!(
            q.steps.iter().map(|s| (s.id, s.previous, s.next)).collect::<Vec<_>>(),
            vec![(332, None, Some(346)), (346, Some(332), None)]
        );
        assert_eq!(
            q.steps[0].reward,
            Reward { xp: 120, kamas: 150, items: vec![RewardItem { model: 8536, quantity: 2 }] }
        );
        assert_eq!(q.steps[0].objectives[0].kind, ObjectiveKind::Bring { npc: 846, model: 384, count: 3 });
        assert_eq!(
            q.steps[1].objectives.iter().map(|o| o.kind).collect::<Vec<_>>(),
            vec![ObjectiveKind::DiscoverAt { x: 5, y: 1 }, ObjectiveKind::Later, ObjectiveKind::Later]
        );
        assert_eq!(quests[0].steps[0].question, Some(3548));

        let mut table = QuestTable::default();
        let mut hand = quests[0].clone();
        hand.steps[0].reward.xp = 1;
        table.insert(hand).expect("hand quest");
        assert!(table.merge_missing(quests).is_empty());
        assert_eq!(table.len(), 2);
        assert_eq!(table.step(172, 329).expect("step").reward.xp, 1, "the hand-written quest wins");
        assert!(table.get(173).is_some());

        for bad in ["X1:2", "S1:0:0::", "Q1:0:\nO1:talk:2", "Q1:0:\nS1:0:0::\nO1:talk", "Q1:0:\nS1:a:0::"] {
            assert!(parse_table(bad).is_err(), "{bad}");
        }
        assert_eq!(load_table(None), Ok(Vec::new()));
    }

    /// With the real pack (`DOFUS_RETRO_DADOS/servidor/missoes.txt`): every line reads, and the Incarnam quests of the
    /// hand-written catalog are compared with the file. Differences are printed, not asserted.
    #[test]
    fn the_real_pack_file_reads_and_is_compared_with_the_hand_catalog() {
        let Some(pack) = std::env::var_os("DOFUS_RETRO_DADOS") else { return };
        let path = std::path::Path::new(&pack).join("servidor").join("missoes.txt");
        if !path.exists() {
            eprintln!("no {}", path.display());
            return;
        }
        let file = parse_table(&std::fs::read_to_string(&path).expect("read")).expect("every line reads");
        let mut table = QuestTable::default();
        for quest in file.iter().cloned() {
            table.insert(quest).unwrap_or_else(|m| panic!("{m}"));
        }
        eprintln!("missoes.txt: {} quests", table.len());
        let kinds = |step: &Step| step.objectives.iter().map(|o| o.kind).collect::<Vec<_>>();
        for hand in incarnam() {
            let Some(from_file) = table.get(hand.id) else {
                eprintln!("DIFF quest {}: not in the file", hand.id);
                continue;
            };
            let ids = |q: &Quest| q.steps.iter().map(|s| s.id).collect::<Vec<_>>();
            if ids(&hand) != ids(from_file) {
                eprintln!("DIFF quest {}: step ids {:?} vs file {:?}", hand.id, ids(&hand), ids(from_file));
            }
            if hand.steps.len() != from_file.steps.len() {
                eprintln!("DIFF quest {}: {} steps vs file {}", hand.id, hand.steps.len(), from_file.steps.len());
                continue;
            }
            for (a, b) in hand.steps.iter().zip(&from_file.steps) {
                if a.reward != b.reward {
                    eprintln!("DIFF quest {} step {}: reward {:?} vs file {:?}", hand.id, a.id, a.reward, b.reward);
                }
                if a.question != b.question {
                    eprintln!(
                        "DIFF quest {} step {}: question {:?} vs file {:?}",
                        hand.id, a.id, a.question, b.question
                    );
                }
                let (mut ka, mut kb) = (kinds(a), kinds(b));
                let key = |k: &ObjectiveKind| format!("{k:?}");
                ka.sort_by_key(key);
                kb.sort_by_key(key);
                if ka != kb {
                    eprintln!("DIFF quest {} step {}: objectives {:?} vs file {:?}", hand.id, a.id, ka, kb);
                }
            }
        }
    }

    #[test]
    fn show_and_soul_objectives_read_and_a_show_keeps_the_bag() {
        let quests = parse_table("Q1:0:\nS2:0:0::\nO3:show:70:1501:2\nO4:souls:71:799:3\n").expect("file");
        let kinds: Vec<_> = quests[0].steps[0].objectives.iter().map(|o| o.kind).collect();
        assert_eq!(
            kinds,
            vec![
                ObjectiveKind::Show { npc: 70, model: 1501, count: 2 },
                ObjectiveKind::BringSouls { npc: 71, monster: 799, count: 3 }
            ]
        );
        let mut books = QuestBooks::default();
        books.table_mut().insert(quests[0].clone()).expect("quest");
        let who = CharacterId(1);
        books.begin(who, 1);
        assert_eq!(
            books.due_items(who, 70),
            vec![DueItem { quest: 1, objective: 3, model: 1501, count: 2, keep: true }]
        );
        assert!(books.due_items(who, 71).is_empty(), "souls need a check the bag cannot make yet");
        assert!(books.deliver(who, 1, 70, 3).is_some());
    }

    #[test]
    fn a_generic_objective_takes_the_npc_of_its_text_then_its_neighbours_then_the_giver() {
        let text = "Q1:9:\nS2:0:0::\nO3:later:0\nO4:talk:70\nS5:0:0::\nO6:later:0\nQ7:8:\nS8:0:0::\nO9:later:0\nQ10:0:\nS11:0:0::\nO12:later:0\n";
        let kind = |quests: &[Quest], q: usize, o: u32| {
            quests[q].steps.iter().flat_map(|s| &s.objectives).find(|x| x.id == o).expect("objective").kind
        };
        let plain = parse_table(text).expect("file");
        assert_eq!(kind(&plain, 0, 3), ObjectiveKind::OnOpen(70), "the NPC of the same step");
        assert_eq!(kind(&plain, 0, 6), ObjectiveKind::OnOpen(70), "the NPC of an earlier step");
        assert_eq!(kind(&plain, 1, 9), ObjectiveKind::OnOpen(8), "the giver");
        assert_eq!(kind(&plain, 2, 12), ObjectiveKind::OnAnyOpen, "no NPC at all");
        let mut hints = GenericHints::default();
        hints.npcs.insert("Dona Rita".to_string(), 55);
        hints.words.insert("Rita".to_string(), 55);
        hints.texts.insert(3, "Fale com Dona Rita".to_string());
        hints.texts.insert(12, "Traga o pão para Rita".to_string());
        let named = parse_table_with(text, &hints).expect("file");
        assert_eq!(kind(&named, 0, 3), ObjectiveKind::OnOpen(55), "the whole name");
        assert_eq!(kind(&named, 2, 12), ObjectiveKind::OnOpen(55), "a word of the name");
        assert_eq!(kind(&named, 0, 6), ObjectiveKind::OnOpen(55), "the NPC the quest names most");
    }

    #[test]
    fn a_quest_with_no_npc_a_list_of_monsters_and_a_duel_are_met_by_their_own_rules() {
        let text = "Q1:0:\nS2:0:0::\nO3:later:0\nO4:later:1\nS5:0:0::\nO6:later:6\nS7:0:0::\nO8:later:11\n";
        let mut hints = GenericHints::default();
        hints.pairs.insert(6, vec![(10, 1), (11, 2)]);
        let quests = parse_table_with(text, &hints).expect("file");
        let kinds: Vec<_> = quests[0].steps.iter().flat_map(|s| s.objectives.iter().map(|o| o.kind)).collect();
        assert_eq!(
            kinds,
            vec![
                ObjectiveKind::OnAnyOpen,
                ObjectiveKind::OnAnyOpen,
                ObjectiveKind::DefeatAll(&[(10, 1), (11, 2)]),
                ObjectiveKind::Duel
            ]
        );
        let mut books = QuestBooks::default();
        books.table_mut().insert(quests[0].clone()).expect("quest");
        let who = CharacterId(1);
        books.begin(who, 1);
        assert!(books.talk(who, 999).iter().any(|g| g.reward.is_some()), "any NPC meets both");
        books.advance(who, 1);
        assert!(books.defeat(who, &[(10, 1)]).is_empty(), "one pair is not the list");
        assert!(books.defeat(who, &[(10, 1), (11, 1)]).is_empty(), "nor is a short count");
        assert_eq!(books.defeat(who, &[(11, 2), (10, 3)]).len(), 1, "every pair in one fight");
        books.advance(who, 1);
        assert!(books.talk(who, 999).is_empty(), "a talk is not a duel");
        assert_eq!(books.duel_won(who).len(), 1);
        assert!(books.duel_won(who).is_empty(), "once");
    }

    #[test]
    fn a_place_in_words_is_tied_to_a_sub_area_and_an_escort_to_its_coordinates() {
        let text =
            "Q1:0:\nS2:0:0::\nO3:discover\nS4:0:0::\nO5:discover\nS6:0:0::\nO7:later:10\nS8:0:0::\nO9:later:10\n";
        let mut hints = GenericHints {
            subareas: vec![
                (40, "cabana do lenhador".into()),
                (41, "floresta dos lenhadores".into()),
                (42, "porto".into()),
            ],
            ..GenericHints::default()
        };
        hints.places.insert(3, "A cabana do lenhador".into());
        hints.places.insert(5, "Um lugar sem nome conhecido".into());
        hints.escorts.insert(7, Some((7, -18)));
        hints.escorts.insert(9, None);
        let quests = parse_table_with(text, &hints).expect("file");
        let kinds: Vec<_> = quests[0].steps.iter().flat_map(|s| s.objectives.iter().map(|o| o.kind)).collect();
        assert_eq!(
            kinds,
            vec![
                ObjectiveKind::DiscoverSub(40),
                ObjectiveKind::DiscoverAnyMap,
                ObjectiveKind::Escort { x: 7, y: -18 },
                ObjectiveKind::DiscoverAnyMap
            ]
        );
        let mut books = QuestBooks::default();
        books.table_mut().insert(quests[0].clone()).expect("quest");
        books.set_subareas(BTreeMap::from([(100, 41), (101, 40)]));
        books.set_positions(BTreeMap::from([(200, (7, -18, 3)), (201, (7, -17, 3))]));
        let who = CharacterId(1);
        books.begin(who, 1);
        assert!(books.arrive(who, 100, None).is_empty(), "another sub-area");
        assert_eq!(books.arrive(who, 101, None).len(), 1, "a map of the sub-area");
        books.advance(who, 1);
        assert_eq!(books.arrive(who, 100, None).len(), 1, "any map change");
        books.advance(who, 1);
        assert!(books.arrive(who, 201, None).is_empty(), "not the destination");
        assert_eq!(books.arrive(who, 200, None).len(), 1, "the destination of the escort");
        books.advance(who, 1);
        assert_eq!(books.arrive(who, 201, None).len(), 1);
    }

    /// Plays one quest from its first step to the last at the engine level (no sockets): hands over the items and the
    /// kamas, treats the monsters as defeated and walks to the maps the objectives ask for. Returns the objective kinds
    /// that stopped it, or an empty list when the quest finished.
    fn play_whole_quest(
        books: &QuestBooks,
        who: CharacterId,
        quest: &Quest,
        scripted: &BTreeSet<(u32, u32)>,
        maps: &[(u32, i32, i32, u32)],
    ) -> Vec<String> {
        if let Some(first) = quest.requires.and_then(|id| books.table.get(id)).cloned() {
            let stuck = play_whole_quest(books, who, &first, scripted, maps);
            if !stuck.is_empty() {
                return stuck;
            }
        }
        if books.begin(who, quest.id).is_none() {
            return vec!["no first step".to_string()];
        }
        for _ in 0..quest.steps.len() + 1 {
            let Some(step_id) = books.step_of(who, quest.id) else {
                return Vec::new();
            };
            let step = quest.steps.iter().find(|s| s.id == step_id).expect("step");
            let mut stuck = Vec::new();
            for objective in &step.objectives {
                match objective.kind {
                    ObjectiveKind::Talk(npc) | ObjectiveKind::OnOpen(npc) => {
                        books.talk(who, npc);
                    }
                    ObjectiveKind::OnAnyOpen => {
                        books.talk(who, 0);
                    }
                    ObjectiveKind::DefeatAll(pairs) => {
                        books.defeat(who, pairs);
                    }
                    ObjectiveKind::Duel => {
                        books.duel_won(who);
                    }
                    ObjectiveKind::Bring { npc, .. }
                    | ObjectiveKind::Show { npc, .. }
                    | ObjectiveKind::BringSouls { npc, .. } => {
                        books.deliver(who, quest.id, npc, objective.id);
                    }
                    ObjectiveKind::Defeat { model, count } => {
                        books.defeat(who, &[(model, count)]);
                    }
                    ObjectiveKind::Discover(map) => {
                        books.arrive(who, map, None);
                    }
                    ObjectiveKind::DiscoverAny(list) => {
                        books.arrive(who, list[0], None);
                    }
                    ObjectiveKind::DiscoverArea(area) => {
                        if let Some((&map, _)) = books.areas.iter().find(|(_, a)| **a == area) {
                            books.arrive(who, map, None);
                        }
                    }
                    ObjectiveKind::DiscoverAt { x, y } | ObjectiveKind::Escort { x, y } => {
                        if let Some(&(map, ..)) = maps.iter().find(|m| (m.1, m.2) == (x, y)) {
                            books.arrive(who, map, None);
                        }
                    }
                    ObjectiveKind::DiscoverSub(sub) => {
                        if let Some((&map, _)) = books.subareas.iter().find(|(_, s)| **s == sub) {
                            books.arrive(who, map, None);
                        }
                    }
                    ObjectiveKind::DiscoverAnyMap => {
                        books.arrive(who, 1, None);
                    }
                    ObjectiveKind::OnAnswer(answer) => {
                        books.answer(who, answer);
                    }
                    ObjectiveKind::Later | ObjectiveKind::Generic => {
                        if scripted.contains(&(quest.id, objective.id)) {
                            books.complete(who, quest.id, objective.id);
                        }
                    }
                }
                if books.step_of(who, quest.id).is_none() {
                    return Vec::new();
                }
                if !books.objective_is(who, quest.id, objective.id, true) {
                    stuck.push(format!("{:?}", objective.kind));
                }
            }
            if !stuck.is_empty() {
                return stuck;
            }
            books.advance(who, quest.id);
        }
        Vec::new()
    }

    /// With the real pack, every quest of the catalog the server runs with is played at the engine level (spec 31 §24):
    /// the test lists the ones the engine still cannot finish, by the kind of objective that stops them.
    #[test]
    fn the_real_pack_quests_play_to_the_end_at_the_engine_level() {
        use crate::scripts::{Scripts, Step as Act};
        let Some(pack) = std::env::var_os("DOFUS_RETRO_DADOS") else { return };
        let dir = std::path::Path::new(&pack).join("servidor");
        let Ok(missoes) = std::fs::read_to_string(dir.join("missoes.txt")) else { return };
        let mut books = QuestBooks::default();
        for quest in incarnam().into_iter().chain(astrub()).chain(wanted()) {
            books.table_mut().insert(quest).unwrap_or_else(|m| panic!("{m}"));
        }
        let maps_path = std::path::Path::new(&pack).join("idioma").join("maps_pt.json");
        let hints = GenericHints::load(Some(&maps_path), Some(&dir.join("roteiros-npc.txt"))).expect("hints");
        books.table_mut().merge_missing(parse_table_with(&missoes, &hints).expect("table reads"));
        let positions = load_positions(Some(&maps_path)).expect("positions");
        books.set_areas(load_areas(Some(&maps_path)).expect("areas"));
        books.set_subareas(load_subareas(Some(&maps_path)).expect("subareas"));
        let maps: Vec<(u32, i32, i32, u32)> = positions.iter().map(|(m, &(x, y, sa))| (*m, x, y, sa)).collect();
        books.set_positions(positions);
        let mut scripted = BTreeSet::new();
        if let Ok(text) = std::fs::read_to_string(dir.join("roteiros-npc.txt")) {
            for (_, rule) in Scripts::parse(&text).expect("scripts read").all_rules() {
                for act in rule.steps.iter().chain(&rule.otherwise) {
                    if let Act::Complete { quest, objective } = *act {
                        scripted.insert((quest, objective));
                    }
                }
            }
        }
        let quests: Vec<Quest> = books.table.quests.values().cloned().collect();
        let mut failing: BTreeMap<String, Vec<u32>> = BTreeMap::new();
        let mut done = 0;
        for (n, quest) in quests.iter().enumerate() {
            let who = CharacterId(1000 + n as i64);
            let stuck = play_whole_quest(&books, who, quest, &scripted, &maps);
            if stuck.is_empty() {
                done += 1;
            } else {
                let mut causes = stuck;
                causes.sort();
                causes.dedup();
                for cause in causes {
                    let cause = cause.split(['{', '(']).next().unwrap_or("").trim().to_string();
                    failing.entry(cause).or_default().push(quest.id);
                }
            }
        }
        for (cause, ids) in &failing {
            eprintln!("QUEST-BATCH {cause}: {} quests {ids:?}", ids.len());
        }
        let kinds: Vec<ObjectiveKind> =
            quests.iter().flat_map(|q| &q.steps).flat_map(|s| &s.objectives).map(|o| o.kind).collect();
        let count = |f: fn(&ObjectiveKind) -> bool| kinds.iter().filter(|k| f(k)).count();
        eprintln!(
            "QUEST-BATCH places: {} by sub-area, {} by any map, {} escorts",
            count(|k| matches!(k, ObjectiveKind::DiscoverSub(_))),
            count(|k| matches!(k, ObjectiveKind::DiscoverAnyMap)),
            count(|k| matches!(k, ObjectiveKind::Escort { .. }))
        );
        eprintln!("QUEST-BATCH: {done} of {} quests play to the end", quests.len());
        assert_eq!(quests.len(), 362);
        assert!(done >= 362, "only {done} of {} quests play to the end", quests.len());
    }

    /// With the real pack: every quest, step and objective id the NPC script rules (`roteiros-npc.txt`) name exists in
    /// the catalog the server runs with (the hand-written Incarnam quests, then the pack table for the rest).
    #[test]
    fn the_real_npc_scripts_name_only_known_quest_ids() {
        use crate::scripts::{Scripts, State, Step as Act};
        let Some(pack) = std::env::var_os("DOFUS_RETRO_DADOS") else { return };
        let dir = std::path::Path::new(&pack).join("servidor");
        let (Ok(scripts), Ok(missoes)) =
            (std::fs::read_to_string(dir.join("roteiros-npc.txt")), std::fs::read_to_string(dir.join("missoes.txt")))
        else {
            return;
        };
        let scripts = Scripts::parse(&scripts).expect("scripts read");
        let mut table = QuestTable::default();
        for quest in incarnam() {
            table.insert(quest).unwrap_or_else(|m| panic!("{m}"));
        }
        table.merge_missing(parse_table(&missoes).expect("table reads"));
        let has_quest = |q: u32| table.get(q).is_some();
        let has_step = |q: u32, s: u32| table.step(q, s).is_some();
        let has_objective = |q: u32, o: u32| {
            table.get(q).is_some_and(|q| q.steps.iter().any(|s| s.objectives.iter().any(|x| x.id == o)))
        };
        let mut unknown = Vec::new();
        for (npc, rule) in scripts.all_rules() {
            for (state, _) in &rule.state {
                let ok = match *state {
                    State::Available(q) | State::Open(q) | State::Done(q) => has_quest(q),
                    State::Todo(q, o) | State::Has(q, o) => has_objective(q, o),
                    State::AtStep(q, s) => has_step(q, s),
                    _ => true,
                };
                if !ok {
                    unknown.push(format!("npc {npc}: {state:?}"));
                }
            }
            for act in rule.steps.iter().chain(&rule.otherwise) {
                let ok = match *act {
                    Act::Quest(q) | Act::Bring(q) => has_quest(q),
                    Act::Complete { quest, objective } => has_objective(quest, objective),
                    _ => true,
                };
                if !ok {
                    unknown.push(format!("npc {npc}: {act:?}"));
                }
            }
        }
        assert!(unknown.is_empty(), "unknown ids: {unknown:#?}");
    }

    /// `missoes-inicio.txt` (spec 46 §28): comments and blank lines are skipped, `npc` and `auto` keep file order, and
    /// a bad line or a repeated quest is refused with its number. No file is an empty table.
    #[test]
    fn the_start_table_reads_npc_and_auto_and_skips_comments() {
        let text = "# a port rule\n\n21:npc:7001\n20:auto\n";
        let openings = QuestOpenings::parse(text).expect("table");
        assert_eq!(openings.get(21), Some(QuestOpening::Npc(7001)));
        assert_eq!(openings.get(20), Some(QuestOpening::Auto));
        assert_eq!(openings.iter().map(|(id, _)| id).collect::<Vec<_>>(), vec![21, 20]);
        assert!(QuestOpenings::load(None).expect("no file").is_empty());
        for bad in ["x:auto", "1:npc", "1:npc:a", "1:later", "1:auto:2", "2:npc:1\n2:auto"] {
            assert!(QuestOpenings::parse(bad).is_err(), "{bad}");
        }
        let conditions = parse_conditions("#\nQ2:0:\nQ3:0:1:80\nS1:0:0::\n").expect("conditions");
        assert_eq!(conditions.get(&2).map(String::as_str), Some(""));
        assert_eq!(conditions.get(&3).map(String::as_str), Some("1:80"));
        assert_eq!(load_conditions(None).expect("no file"), BTreeMap::new());
    }

    fn one_step(id: u32, step: u32, objective: u32, kind: ObjectiveKind) -> Quest {
        Quest {
            id,
            account: false,
            repeatable: false,
            order: None,
            requires: None,
            steps: vec![Step {
                id: step,
                objectives: vec![Objective { id: objective, kind }],
                previous: None,
                next: None,
                question: None,
                reward: Reward::default(),
            }],
        }
    }

    /// A port start (spec 46 §28) does not start a quest twice, does not restart a finished one, refuses a condition
    /// the reader cannot read, and respects the minimum level. Killing the monster of a souls objective starts that
    /// quest and does not mark the objective. Arriving on a discover map starts the quest and then marks its only
    /// objective. A generic objective met by any dialog does not take the one slot of a talk, and file order wins
    /// over quest id. A first step with two objectives that the same kill meets stays open and pays nothing.
    #[test]
    fn a_port_start_does_not_repeat_a_started_or_finished_quest_or_ignore_its_condition() {
        let mut books = QuestBooks::default();
        let who = CharacterId(1);
        let facts = crate::conditions::Facts::default();
        let refuse = |_, _| false;
        for quest in [
            one_step(2, 10, 20, ObjectiveKind::Defeat { model: 10, count: 1 }),
            one_step(3, 11, 30, ObjectiveKind::BringSouls { npc: 1, monster: 10, count: 1 }),
            one_step(4, 12, 40, ObjectiveKind::Discover(50)),
            one_step(5, 13, 50, ObjectiveKind::Later),
            one_step(6, 14, 60, ObjectiveKind::OnAnyOpen),
            one_step(7, 15, 70, ObjectiveKind::Defeat { model: 99, count: 1 }),
            one_step(9, 19, 90, ObjectiveKind::DiscoverAnyMap),
        ] {
            books.table_mut().insert(quest).expect("quest");
        }
        books
            .table_mut()
            .insert(Quest {
                id: 8,
                account: false,
                repeatable: false,
                order: None,
                requires: None,
                steps: vec![Step {
                    id: 18,
                    objectives: vec![
                        Objective { id: 80, kind: ObjectiveKind::Defeat { model: 10, count: 1 } },
                        Objective { id: 81, kind: ObjectiveKind::DefeatAll(&[(10, 1)]) },
                    ],
                    previous: None,
                    next: None,
                    question: None,
                    reward: Reward { xp: 9, ..Reward::default() },
                }],
            })
            .expect("quest");
        books.table_mut().insert(one_step(21, 210, 211, ObjectiveKind::Talk(7001))).expect("quest");
        books.table_mut().insert(one_step(20, 200, 201, ObjectiveKind::Talk(7001))).expect("quest");
        books.set_openings(QuestOpenings::parse("2:auto\n5:npc:7001\n6:npc:7002\n7:auto\n").expect("starts"));
        books.set_conditions(BTreeMap::from([(2, "1:80".to_owned())]));
        let killed = [(10, 1)];
        assert!(
            books.open_from_table(who, 10, &facts, books.kill_starts(&killed)).is_empty(),
            "a condition the reader cannot read does not allow the start"
        );
        books.set_conditions(BTreeMap::from([(2, String::new())]));
        assert_eq!(books.open_from_table(who, 10, &facts, books.kill_starts(&killed)), vec![2]);
        assert!(books.open_from_table(who, 10, &facts, books.kill_starts(&killed)).is_empty(), "no second start");
        assert_eq!(books.defeat(who, &killed).len(), 1, "the same kill then marks the defeat objective");

        books.set_openings(
            QuestOpenings::parse("2:auto\n3:auto\n4:auto\n5:npc:7001\n6:auto\n7:auto\n9:auto\n").expect("starts"),
        );
        assert_eq!(books.open_from_table(who, 10, &facts, books.kill_starts(&killed)), vec![3]);
        assert!(books.defeat(who, &killed).is_empty(), "a souls objective is not marked by the kill");
        assert_eq!(books.status(who, 3).expect("started").objectives, vec![(30, false)]);
        assert!(!books.kill_starts(&killed).contains(&7), "another monster does not start quest 7");

        books.set(who, 5, QuestProgress { step: 13, done: BTreeSet::new(), finished: true });
        assert!(books.dialog_port(who, 7001, 10, &facts, refuse).is_none(), "a finished quest stays");

        books.set_openings(
            QuestOpenings::parse(
                "2:auto\n3:auto\n4:auto\n5:npc:7001\n6:auto\n7:auto\n9:auto\n21:npc:7001\n20:npc:7001\n",
            )
            .expect("starts"),
        );
        let mut levels = BTreeMap::new();
        levels.insert(21, 20);
        books.set_min_levels(levels);
        assert_eq!(
            books.dialog_port(who, 7001, 5, &facts, refuse),
            Some((20, DialogPort::Npc)),
            "quest 6 is met by any dialog and does not take the slot; quest 21 is below its level, so 20 starts"
        );
        assert_eq!(books.dialog_port(who, 7001, 20, &facts, refuse), Some((21, DialogPort::Npc)));

        assert!(books.arrival_starts(51, None).is_empty(), "another map");
        assert!(!books.arrival_starts(50, None).contains(&9), "arriving on any map does not start a quest");
        assert_eq!(books.open_from_table(who, 1, &facts, books.arrival_starts(50, None)), vec![4]);
        let gained = books.arrive(who, 50, None);
        assert_eq!(gained.len(), 1);
        assert!(gained[0].finished, "the only step ends when the arrival counts");

        books.set_openings(
            QuestOpenings::parse(
                "2:auto\n3:auto\n4:auto\n5:npc:7001\n6:auto\n7:auto\n8:auto\n9:auto\n21:npc:7001\n20:npc:7001\n",
            )
            .expect("starts"),
        );
        let started = books.open_from_table(who, 10, &facts, books.kill_starts(&killed));
        assert_eq!(started, vec![8]);
        let mut gains = books.defeat(who, &killed);
        assert!(gains.iter().any(|g| g.quest == 8 && g.finished && g.reward.is_some()));
        books.withhold_wide_start(who, &started, &mut gains);
        assert!(gains.iter().any(|g| g.quest == 8 && !g.finished && g.reward.is_none()));
        let progress = books.saved(who);
        let row = progress.iter().find(|row| row.quest == 8).expect("quest 8");
        assert!(!row.finished, "a first step with two objectives stays open");
        assert_eq!(row.done, vec![80, 81], "both objectives of that step stay marked");
    }

    /// With the real pack: every line of `missoes-inicio.txt` names a quest of `missoes.txt`, and every `npc` model
    /// is a model in `npcs.txt`. Returns when the pack is not there.
    #[test]
    fn the_real_pack_start_table_names_quests_and_npc_models() {
        let Some(pack) = std::env::var_os("DOFUS_RETRO_DADOS") else { return };
        let root = std::path::Path::new(&pack).join("servidor");
        let starts_path = root.join("missoes-inicio.txt");
        let quests_path = root.join("missoes.txt");
        let npcs_path = root.join("npcs.txt");
        if !starts_path.exists() || !quests_path.exists() || !npcs_path.exists() {
            eprintln!("missing {}, {} or {}", starts_path.display(), quests_path.display(), npcs_path.display());
            return;
        }
        let openings = QuestOpenings::load(Some(&starts_path)).expect("every start line reads");
        assert!(!openings.is_empty(), "the start table has quests");
        let mut quest_ids = BTreeSet::new();
        for line in std::fs::read_to_string(&quests_path).expect("read").lines() {
            let line = line.trim();
            let Some(rest) = line.strip_prefix('Q') else { continue };
            let Some((id, _)) = rest.split_once(':') else { continue };
            if let Ok(id) = id.parse::<u32>() {
                quest_ids.insert(id);
            }
        }
        let mut models = BTreeSet::new();
        for line in std::fs::read_to_string(&npcs_path).expect("read").lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(model) = line.split(':').nth(3).and_then(|m| m.parse::<u32>().ok()) {
                models.insert(model);
            }
        }
        for (id, opening) in openings.iter() {
            assert!(quest_ids.contains(&id), "quest {id} is not a Q line of missoes.txt");
            if let QuestOpening::Npc(model) = opening {
                assert!(models.contains(&model), "npc {model} of quest {id} is not in npcs.txt");
            }
        }
    }
}
