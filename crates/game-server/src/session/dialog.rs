//! NPC dialogs: questions, answers and their actions (teleport, learning a job, items, kamas, starting a quest,
//! advancing a quest step).

use super::*;
use crate::conditions;
use crate::scripts::Step;

pub(super) fn question_message(dialogs: &Dialogs, question: u32) -> Option<ServerMessage> {
    let q = dialogs.question(question)?;
    Some(ServerMessage::DialogQuestion { question, params: q.params.clone(), answers: q.answers.clone() })
}

/// The question this character is shown (spec 41 §4h). A character who is not chosen meets nothing, so a condition
/// fails and the other question is used.
fn shown_question(session: &Session, question: u32, world: &World) -> Option<u32> {
    let facts = match session.selected.and_then(|id| world.characters.get(id)) {
        Some(c) => facts_of(
            c,
            &worn_bonus(c, world.inventories, world.items),
            world.inventories,
            world.quest_books,
            &world.gathering.jobs,
        ),
        None => conditions::Facts::default(),
    };
    world.dialogs.shown(question, &facts)
}

/// Whether a script rule's quest state holds for the character (spec 41 §4h2).
fn script_holds(world: &World, id: retro_protocol::ids::CharacterId, state: crate::scripts::State) -> bool {
    use crate::scripts::State;
    let (open, done) = world.quest_books.states(id);
    match state {
        State::Any => true,
        State::Available(q) => {
            let level = world.characters.get(id).map_or(1, |c| c.level);
            world.quest_books.available(id, q) && world.quest_books.level_ok(q, level)
        }
        State::Open(q) => open.contains(&q),
        State::Done(q) => done.contains(&q),
        State::Todo(q, o) => world.quest_books.objective_is(id, q, o, false),
        State::Has(q, o) => world.quest_books.objective_is(id, q, o, true),
        State::AtStep(q, step) => world.quest_books.step_of(id, q) == Some(step),
        State::Breed(b) => world.characters.get(id).is_some_and(|c| u32::from(c.breed.0) == b),
        State::Holds(model) => world
            .characters
            .get(id)
            .is_some_and(|c| world.inventories.of(&c.name).iter().any(|item| item.model == model)),
        State::Wears(model) => world.characters.get(id).is_some_and(|c| {
            world.inventories.of(&c.name).iter().any(|item| item.model == model && item.position.is_some())
        }),
        State::Friends(n) => {
            world.characters.get(id).is_some_and(|c| world.presence.friends.of(&c.account).len() >= n as usize)
        }
        // the live place (`World::places`, kept by every walk, exit and fight end); the stored one is where the
        // character stood when the server started
        State::OnMap(map) => {
            let live = world.places.lock().unwrap_or_else(|p| p.into_inner()).get(&id).copied();
            live.or_else(|| world.characters.get(id).and_then(|c| c.place)).is_some_and(|p| p.0 == map)
        }
        State::OnCell(cell) => {
            let live = world.places.lock().unwrap_or_else(|p| p.into_inner()).get(&id).copied();
            live.or_else(|| world.characters.get(id).and_then(|c| c.place)).is_some_and(|p| p.1 == cell)
        }
    }
}

/// Why a character cannot learn a job from an answer (spec 45 §16.2), in the order the game checks them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum JobRefusal {
    /// Not a job of the list: nothing is sent.
    Unknown,
    /// Already known (`Im111`).
    Known,
    /// Too many jobs of its kind (`Im19`).
    Full,
    /// A known job is below the level (the failure question, or `Im18;30`).
    Level,
    /// The common job of a magic job is missing or below its level (`Im111`).
    BaseTooLow,
}

/// None when the character may learn `job` now; otherwise why not. The jobs are read from the gathering table, which
/// keeps a job at level 0 out of the book, so the known ones are the ones with a level above zero.
pub(super) fn job_refusal(jobs: &JobBook, character: i64, job: u32) -> Option<JobRefusal> {
    let base = MAGIC_JOBS.iter().find(|(magic, _)| *magic == job).map(|(_, base)| *base);
    if base.is_none() && !COMMON_JOBS.contains(&job) {
        return Some(JobRefusal::Unknown);
    }
    let level = |j: u32| jobs.level(character, j);
    if level(job) > 0 {
        return Some(JobRefusal::Known);
    }
    let known: Vec<u32> = COMMON_JOBS
        .iter()
        .copied()
        .chain(MAGIC_JOBS.iter().map(|(magic, _)| *magic))
        .filter(|j| level(*j) > 0)
        .collect();
    let common = known.iter().filter(|j| COMMON_JOBS.contains(j)).count();
    if common >= MAX_COMMON_JOBS {
        return Some(JobRefusal::Full);
    }
    if known.iter().any(|j| level(*j) < MIN_LEVEL_FOR_NEW_JOB) {
        return Some(JobRefusal::Level);
    }
    if let Some(base) = base {
        if known.len() - common >= MAX_MAGIC_JOBS {
            return Some(JobRefusal::Full);
        }
        if level(base) < MIN_LEVEL_FOR_MAGIC_JOB {
            return Some(JobRefusal::BaseTooLow);
        }
    }
    None
}

/// The character learns `job` at level 1 (the rules were checked by the caller): `Im02;<job>`, the skills of the job
/// (`JS`), its progress (`JX`), its options (`JO`) and `OT<job>` when the weapon in hand is its tool.
pub(super) fn learn_job_messages(world: &mut World, id: CharacterId, owner: &str, job: u32) -> Vec<ServerMessage> {
    world.gathering.jobs.learn(id.0, job, 1, 0);
    let mut messages = vec![im_message("02", Some(job.to_string()))];
    if let Some(skills) = gather::job_skill_list(job, 1) {
        messages.push(ServerMessage::JobSkills(vec![skills]));
    }
    if let Some(gain) = world.gathering.jobs.add_xp(world.gather, id.0, job, 0) {
        messages.push(ServerMessage::JobProgress(vec![gain.progress]));
    }
    messages.extend(world.gathering.jobs.options_message(id.0, job));
    if job_tool_in_hand(world, owner, job) {
        messages.push(ServerMessage::JobTool(Some(job)));
    }
    messages
}

/// Whether the weapon in hand is the tool of `job` (the same check the gathering makes).
pub(super) fn job_tool_in_hand(world: &World, owner: &str, job: u32) -> bool {
    let Some(rule) = world.gather.job_tool(job).and_then(|tool| tool.rule()) else {
        return false;
    };
    let Some(weapon) = world.inventories.of(owner).into_iter().find(|i| i.position == Some(slot::WEAPON)) else {
        return false;
    };
    let kind = world.items.get(weapon.model).map(|m| m.kind);
    tool_matches(&rule, kind, Some(weapon.model))
}

/// The notices of `gains`, then the move of each quest whose step they completed to the next one: the reference moves a
/// step on as soon as its last objective is done, whoever the NPC is.
fn settle_gains(
    world: &mut World,
    id: retro_protocol::ids::CharacterId,
    gains: Vec<crate::quests::QuestGain>,
) -> Vec<ServerMessage> {
    let moved: Vec<u32> = gains.iter().filter(|g| g.reward.is_some() && !g.finished).map(|g| g.quest).collect();
    let notices = super::quests::quest_notices(world, id, gains);
    for quest in moved {
        world.quest_books.advance(id, quest);
    }
    notices
}

/// The one quest this dialog may start from the port table, unless this NPC already gives a quest (author 20/12/2026,
/// spec 46 §28). `allow_bring` is false on a script: the script already chose its branch, so a bring row is skipped.
fn table_port(
    world: &World,
    id: CharacterId,
    model: u32,
    allow_bring: bool,
) -> Option<(u32, crate::quests::DialogPort)> {
    if world.dialogs.gives_quest(model) {
        return None;
    }
    let (level, facts) = super::quests::opening_facts(world, id);
    let name = world.characters.get(id).map(|c| c.name.clone());
    let books = &world.quest_books;
    let inventories = &world.inventories;
    books.dialog_port(id, model, level, &facts, |item, count| {
        if !allow_bring {
            return false;
        }
        let Some(name) = name.as_deref() else {
            return false;
        };
        let held: u32 = inventories.of(name).iter().filter(|i| i.model == item).map(|i| i.quantity).sum();
        held >= count
    })
}

/// A message with a code and, optionally, its parameters (`Im<code>;<params>`).
pub(super) fn im_message(code: &str, params: Option<String>) -> ServerMessage {
    ServerMessage::Info { code: code.to_owned(), params }
}

impl Session {
    /// `DC<actor>`: opens the dialog with an NPC of the character's map. The NPC must be on that map, its model must have
    /// a first question in the table, and no other dialog may be open; otherwise the dialog is refused (`DCE`). Opened:
    /// `DCK<actor>`, then the question the character's condition leaves (`DQ`, spec 41 §4h). A question with no other
    /// one is refused. A current objective that asks to talk to this model is marked done.
    /// A current objective that asks to deliver items to this model, when the bag holds enough, takes them (`Im022`) and
    /// is marked done. `Im055;<quest>` follows, once per quest. Completing the step pays its reward, and the last step
    /// finishes the quest (`Im056`, spec 41 §26). A refused dialog marks nothing and takes nothing.
    pub(super) fn dialog_start(&mut self, actor: i64, world: &mut World) -> Reply {
        let refused = Reply { messages: vec![ServerMessage::DialogRefused], close: false };
        let Some((map, _)) = self.place else {
            return refused;
        };
        if self.talk.is_some() {
            return refused;
        }
        let model = world
            .npcs_on(map)
            .iter()
            .find(|npc| npc.id() == Some(actor))
            .and_then(|npc| npc.name().parse::<u32>().ok());
        self.script = None;
        if let Some(reply) = self.smith_start(actor, model) {
            return reply;
        }
        if let Some(npc) = model.filter(|m| world.dialogs.scripts.has(*m)) {
            if let Some(reply) = self.script_start(actor, npc, world) {
                return reply;
            }
        }
        let opening =
            model.and_then(|m| world.dungeons.start_question(m)).or_else(|| model.and_then(|m| world.dialogs.start(m)));
        let Some(question) = opening.and_then(|q| shown_question(self, q, world)) else {
            return refused;
        };
        self.keeper = model.and_then(|m| world.dungeons.keeper(m));
        self.keeper_model = model;
        let Some(mut shown) = question_message(world.dialogs, question).or_else(|| self.keeper_question(question))
        else {
            self.keeper = None;
            return refused;
        };
        self.keeper_answers(&mut shown, question, world);
        self.banker = model.is_some_and(|m| crate::bank::BANKERS.contains(&m));
        if self.banker {
            self.bank_price_param(&mut shown, world);
        }
        self.talk = Some(question);
        let mut messages = vec![ServerMessage::DialogStarted(actor), shown];
        if let Some(id) = self.selected {
            if let Some(model) = model {
                let (extra, gains) = self.port_on_open(id, model, world, true);
                messages.extend(extra);
                // the reference moves a step on as soon as its last objective is done, whoever the NPC is
                let moved: Vec<u32> =
                    gains.iter().filter(|g| g.reward.is_some() && !g.finished).map(|g| g.quest).collect();
                messages.extend(super::quests::quest_notices(world, id, gains));
                for quest in moved {
                    world.quest_books.advance(id, quest);
                }
            }
        }
        Reply { messages, close: false }
    }

    /// Starts at most one quest from the port table around this talk (author 20/12/2026, spec 46 §28). An `auto` talk
    /// starts before the talk, so the talk counts. An `npc` row starts after the talk and the delivery, so that talk
    /// marks nothing of the new quest. A first step with more than one objective does not finish in this same action.
    fn port_on_open(
        &mut self,
        id: CharacterId,
        model: u32,
        world: &mut World,
        allow_bring: bool,
    ) -> (Vec<ServerMessage>, Vec<crate::quests::QuestGain>) {
        let port = table_port(world, id, model, allow_bring);
        let mut gains = Vec::new();
        let mut messages = Vec::new();
        match port {
            Some((quest, crate::quests::DialogPort::Talk)) => {
                let started = super::quests::begin_listed(world, id, &[quest]);
                messages.extend(super::quests::start_notices(&started));
                gains.extend(world.quest_books.talk(id, model));
                if allow_bring {
                    messages.extend(self.deliver_quest_items(id, model, world, &mut gains, None));
                }
                world.quest_books.withhold_wide_start(id, &started, &mut gains);
            }
            Some((quest, crate::quests::DialogPort::Bring { .. })) => {
                gains.extend(world.quest_books.talk(id, model));
                let started = super::quests::begin_listed(world, id, &[quest]);
                messages.extend(super::quests::start_notices(&started));
                messages.extend(self.deliver_quest_items(id, model, world, &mut gains, None));
                world.quest_books.withhold_wide_start(id, &started, &mut gains);
            }
            other => {
                gains.extend(world.quest_books.talk(id, model));
                if allow_bring {
                    messages.extend(self.deliver_quest_items(id, model, world, &mut gains, None));
                }
                if let Some((quest, crate::quests::DialogPort::Npc)) = other {
                    let started = super::quests::begin_listed(world, id, &[quest]);
                    messages.extend(super::quests::start_notices(&started));
                }
            }
        }
        (messages, gains)
    }

    /// Opens a dialog with an NPC that has a script (spec 41 §4h2): the first rule for answer 0 decides. None when no
    /// rule matches, so the question table is used.
    fn script_start(&mut self, actor: i64, npc: u32, world: &mut World) -> Option<Reply> {
        let id = self.selected?;
        world.dialogs.scripts.pick(npc, 0, |state| script_holds(world, id, state))?;
        let mut messages = vec![ServerMessage::DialogStarted(actor)];
        // The rule is chosen before the talk objective is marked, so `todo` still sees it open on the first visit.
        // A port start waits until after the script, so `avail` still sees the quest free. A bring row is not a
        // candidate here: the script already chose its branch (spec 46 §28).
        messages.extend(self.script_run(npc, 0, world).messages);
        let (extra, gains) = self.port_on_open(id, npc, world, false);
        messages.extend(extra);
        // the reference moves a step to the next one as soon as its last objective is done, paid or not, so a talk that
        // ends a step does not wait for a second one
        let moved: Vec<u32> = gains.iter().filter(|g| g.reward.is_some() && !g.finished).map(|g| g.quest).collect();
        messages.extend(super::quests::quest_notices(world, id, gains));
        for quest in moved {
            world.quest_books.advance(id, quest);
        }
        Some(Reply { messages, close: false })
    }

    /// Runs the first rule of `npc` that fits the quest states and `answer`. Nothing fits: the dialog ends.
    fn script_run(&mut self, npc: u32, answer: u32, world: &mut World) -> Reply {
        let Some(id) = self.selected else {
            return self.dialog_next(None, vec![], world);
        };
        let Some(rule) = world.dialogs.scripts.pick(npc, answer, |state| script_holds(world, id, state)).cloned()
        else {
            // No rule for this answer: the dialog table's actions for it (a quest start, say) still apply.
            if answer != 0 && !world.dialogs.actions(answer).is_empty() {
                return self.answer_actions(answer, world);
            }
            return self.dialog_next(None, vec![], world);
        };
        let mut messages = Vec::new();
        let mut gains = Vec::new();
        let mut steps = rule.steps.iter();
        let mut moved = None;
        let mut fought = None;
        while let Some(step) = steps.next() {
            match step {
                Step::AskHeld { question, answers } => {
                    let shown: Vec<u32> = answers
                        .iter()
                        .filter(|(_, model)| script_holds(world, id, crate::scripts::State::Holds(*model)))
                        .map(|(answer, _)| *answer)
                        .collect();
                    self.talk = Some(*question);
                    self.script = Some((npc, shown.clone()));
                    messages.push(ServerMessage::DialogQuestion {
                        question: *question,
                        params: vec![],
                        answers: shown,
                    });
                    messages.extend(settle_gains(world, id, gains));
                    return Reply { messages, close: false };
                }
                Step::Ask { question, answers } | Step::AskNamed { question, answers } => {
                    let params = match step {
                        Step::AskNamed { .. } => world.characters.get(id).map(|c| c.name.clone()).into_iter().collect(),
                        _ => vec![],
                    };
                    self.talk = Some(*question);
                    self.script = Some((npc, answers.clone()));
                    messages.push(ServerMessage::DialogQuestion {
                        question: *question,
                        params,
                        answers: answers.clone(),
                    });
                    messages.extend(settle_gains(world, id, gains));
                    return Reply { messages, close: false };
                }
                Step::Quest(quest) => messages.extend(self.dialog_begin_quest(*quest, world)),
                Step::Bring(quest) => {
                    let owed = |world: &World| world.quest_books.due_items(id, npc).iter().any(|d| d.quest == *quest);
                    let tried = owed(world);
                    messages.extend(self.deliver_quest_items(id, npc, world, &mut gains, Some(*quest)));
                    if !tried || owed(world) {
                        steps = rule.otherwise.iter();
                    }
                }
                Step::End => break,
                Step::Complete { quest, objective } => gains.extend(world.quest_books.complete(id, *quest, *objective)),
                Step::Take { model, count } => {
                    let owner = world.characters.get(id).map(|c| c.name.clone()).unwrap_or_default();
                    match self.take_model(&owner, *model, *count, world) {
                        Some(taken) => messages.extend(taken),
                        None => steps = rule.otherwise.iter(),
                    }
                }
                Step::Xp(xp) => {
                    messages.extend(super::quests::pay_reward(
                        world,
                        id,
                        &crate::quests::Reward { xp: *xp, ..Default::default() },
                    ));
                }
                Step::Energy { min, max } => {
                    let Some(energy) = world.characters.get(id).map(|c| c.energy) else { continue };
                    let mut rng = crate::item_roll::ItemRng::seeded(world.clock_ms ^ id.0 as u64);
                    let value = if *max > *min { rng.range(*min, *max) } else { *min };
                    world.characters.set_energy(id, crate::energy::raised(energy, value));
                    if let Some(c) = world.characters.get(id) {
                        messages.push(ServerMessage::Stats(sheet(c, &worn_bonus(c, world.inventories, world.items))));
                    }
                }
                Step::Teleport { map, cell } => {
                    moved = Some((*map, *cell));
                    break;
                }
                Step::Give { model, count } => {
                    let reward = crate::quests::Reward {
                        items: vec![crate::quests::RewardItem { model: *model, quantity: *count }],
                        ..Default::default()
                    };
                    messages.extend(super::quests::pay_reward(world, id, &reward));
                }
                Step::Compass { x, y } => messages.push(ServerMessage::Compass(Some((*x, *y)))),
                Step::Fight { monsters } => {
                    fought = Some(monsters.clone());
                    break;
                }
            }
        }
        let mut reply = self.dialog_next(None, messages, world);
        let notices = settle_gains(world, id, gains);
        let end = reply.messages.pop();
        reply.messages.extend(notices);
        reply.messages.extend(end);
        if let Some((map, cell)) = moved {
            reply.messages.extend(self.teleport_messages(map, cell, world));
        }
        if let Some(monsters) = fought {
            reply.messages.extend(self.scripted_fight(&monsters, world));
        }
        reply
    }

    /// Takes the items a current deliver objective asks of `npc`, when the bag holds the whole count, and records the
    /// gain. The bag changes (`OR` or `OQ`), then `Ow` and `Im022;<count>~<model>`. Short a count, another model, or a
    /// model the item table lacks: the bag stays and that objective stays open (spec 41 §26).
    fn deliver_quest_items(
        &mut self,
        id: retro_protocol::ids::CharacterId,
        npc: u32,
        world: &mut World,
        gains: &mut Vec<crate::quests::QuestGain>,
        only: Option<u32>,
    ) -> Vec<ServerMessage> {
        let Some(owner) = world.characters.get(id).map(|c| c.name.clone()) else {
            return Vec::new();
        };
        let due = world.quest_books.due_items(id, npc).into_iter().filter(|d| only.is_none_or(|q| q == d.quest));
        let mut messages = Vec::new();
        for item in due {
            if item.keep {
                let held: u32 =
                    world.inventories.of(&owner).iter().filter(|i| i.model == item.model).map(|i| i.quantity).sum();
                if held < item.count {
                    continue;
                }
            } else {
                let Some(taken) = self.take_model(&owner, item.model, item.count, world) else {
                    continue;
                };
                messages.extend(taken);
            }
            if let Some(gain) = world.quest_books.deliver(id, item.quest, npc, item.objective) {
                gains.push(gain);
            }
        }
        messages
    }

    /// Takes exactly `count` of `model` from `owner`. None when the item table lacks the model, the count is zero, or
    /// the bag holds less: nothing is removed in those cases.
    pub(super) fn take_model(
        &mut self,
        owner: &str,
        model: u32,
        count: u32,
        world: &mut World,
    ) -> Option<Vec<ServerMessage>> {
        if world.items.get(model).is_none() || count == 0 {
            return None;
        }
        let held: u32 = world.inventories.of(owner).iter().filter(|i| i.model == model).map(|i| i.quantity).sum();
        if held < count {
            return None;
        }
        let mut left = count;
        let mut messages = Vec::new();
        for carried in world.inventories.of(owner).into_iter().filter(|i| i.model == model) {
            if left == 0 {
                break;
            }
            let taken = left.min(carried.quantity);
            let Some(remaining) = world.inventories.take(owner, carried.id, taken) else {
                continue;
            };
            left -= taken;
            messages.push(if remaining == 0 {
                ServerMessage::ItemRemoved(carried.id)
            } else {
                ServerMessage::ItemQuantity { id: carried.id, quantity: remaining }
            });
        }
        if left != 0 {
            return None;
        }
        if let Some(c) = self.selected.and_then(|id| world.characters.get(id)) {
            messages.push(pods_of(c, world.items, world.inventories));
        }
        messages.push(im_message("022", Some(format!("{count}~{model}"))));
        Some(messages)
    }

    /// `DR<question>|<answer>`: an answer to the question on screen. What the answer does is in spec 46 §6.17: an
    /// answer that shows a question (`DQ`), learns a job, gives or takes items, adds kamas, starts a quest, or moves a
    /// completed step to the next one; then the dialog goes on with the question it leads to, or ends (`DV`); a
    /// teleport ends it and changes the map. A complex action not done yet ends it too, as does an answer that the
    /// question on screen does not offer.
    pub(super) fn dialog_answer(&mut self, question: u32, answer: u32, world: &mut World) -> Reply {
        if let Some(smith) = self.smith.take() {
            if self.talk == Some(question) {
                return self.smith_answer(smith, answer, world);
            }
        }
        if let Some((npc, answers)) = self.script.take() {
            let offered = self.talk == Some(question) && answers.contains(&answer);
            self.talk = None;
            if !offered {
                return self.dialog_next(None, vec![], world);
            }
            // The "dica" of a room NPC inside a dungeon that has a roaming boss (dungeon 774 / Lord Crow):
            // answering 2809 does not end the conversation; instead it asks the question whose number is the
            // dialog of the room where the boss currently stands (`Presence::boss.active()`), with the closing
            // answer 7655.
            if npc == 774 && answer == 2809 {
                if let Some(boss_map) = world.presence.boss.active() {
                    if let Some(dialog) = crate::dungeons::lord_crow_room_dialog(boss_map) {
                        let reply = Reply {
                            messages: vec![ServerMessage::DialogQuestion {
                                question: dialog,
                                params: vec![],
                                answers: vec![7655],
                            }],
                            close: false,
                        };
                        self.talk = Some(dialog);
                        self.script = Some((774, vec![7655]));
                        return self.with_answer_marks(Some(npc), answer, reply, world);
                    }
                }
            }
            let reply = self.script_run(npc, answer, world);
            return self.with_answer_marks(Some(npc), answer, reply, world);
        }
        if let Some(npc) = self.keeper_leaves_by(question, answer, world).filter(|_| self.talk == Some(question)) {
            self.talk = None;
            self.keeper = None;
            return self.script_run(npc, answer, world);
        }
        let keeper_answer = self.keeper_answer(question, answer, world);
        let offered = self.talk == Some(question)
            && (keeper_answer.is_some()
                || (!self.keeper.is_some_and(|k| k.question == question)
                    && world.dialogs.question(question).is_some_and(|q| q.answers.contains(&answer))));
        self.talk = None;
        if let Some(entrance) = keeper_answer.filter(|_| offered) {
            return self.dungeon_enter(entrance, answer, world);
        }
        if !offered {
            self.banker = false;
            self.keeper = None;
            return self.dialog_next(None, vec![], world);
        }
        if self.banker && answer == crate::bank::OPEN_ANSWER {
            self.banker = false;
            return self.bank_open(world);
        }
        let reply = self.answer_actions(answer, world);
        self.with_answer_marks(self.keeper_model, answer, reply, world)
    }

    /// Marks the generic objectives of the current steps that ask for `answer` (spec 41 §26 stand-in table). Their
    /// notices go in the reply before the end of the dialog; a step they complete moves the quest on at once.
    fn with_answer_marks(&mut self, npc: Option<u32>, answer: u32, mut reply: Reply, world: &mut World) -> Reply {
        let Some(id) = self.selected else {
            return reply;
        };
        // An NPC that already gives a quest keeps its current answers: no port start on them (spec 46 §28).
        let started = if npc.is_some_and(|model| world.dialogs.gives_quest(model)) {
            Vec::new()
        } else {
            let candidates = world.quest_books.answer_starts(answer);
            super::quests::begin_listed(world, id, &candidates)
        };
        let mut gains = world.quest_books.answer(id, answer);
        world.quest_books.withhold_wide_start(id, &started, &mut gains);
        if started.is_empty() && gains.is_empty() {
            return reply;
        }
        let mut notices = super::quests::start_notices(&started);
        notices.extend(settle_gains(world, id, gains));
        let at = reply.messages.iter().position(|m| *m == ServerMessage::DialogEnded).unwrap_or(reply.messages.len());
        reply.messages.splice(at..at, notices);
        reply
    }

    /// The actions of the answer in the dialog table. Several actions (spec 46 §6.17): the effects before the last one
    /// run first, their notices go ahead of the reply, and the last one decides how the dialog goes on.
    fn answer_actions(&mut self, answer: u32, world: &mut World) -> Reply {
        let actions = world.dialogs.actions(answer);
        let (last, earlier) = actions.split_last().map_or((Action::Close, &[][..]), |(l, e)| (*l, e));
        let mut before = Vec::new();
        for &action in earlier {
            let action = match action {
                Action::LearnJob { job, .. } => Action::LearnJob { job, success: None, failure: None },
                Action::Items { .. } | Action::Kamas(_) | Action::StartQuest(_) | Action::AdvanceQuest(_) => action,
                _ => continue,
            };
            let mut messages = self.dialog_action(action, world).messages;
            if messages.last() == Some(&ServerMessage::DialogEnded) {
                messages.pop();
            }
            before.extend(messages);
        }
        let mut reply = self.dialog_action(last, world);
        reply.messages.splice(0..0, before);
        reply
    }

    /// One action of an answer (see `dialog_answer`).
    fn dialog_action(&mut self, action: Action, world: &mut World) -> Reply {
        match action {
            Action::Ask(next) => self.dialog_next(Some(next), vec![], world),
            Action::LearnJob { job, success, failure } => self.dialog_learn(job, success, failure, world),
            Action::Items { model, quantity } => {
                let messages = self.dialog_items(model, quantity, world);
                self.dialog_next(None, messages, world)
            }
            Action::Kamas(amount) => {
                let messages = self.dialog_kamas(amount, world);
                self.dialog_next(None, messages, world)
            }
            Action::Teleport { map, cell } => self.dialog_teleport(map, cell, world),
            Action::Alignment { side, replace } => {
                let mut messages = Vec::new();
                if let Some(id) = self.selected {
                    let neutral = world.characters.get(id).is_some_and(|c| !c.standing.is_aligned());
                    if neutral || replace {
                        self.change_side(id, side, world, &mut messages);
                    }
                }
                self.dialog_next(None, messages, world)
            }
            Action::Stable => {
                let mut reply = self.dialog_next(None, vec![], world);
                reply.messages.extend(self.stable_open(world));
                reply
            }
            Action::GuildPanel => {
                let mut reply = self.dialog_next(None, vec![], world);
                reply.messages.extend(self.guild_panel_open(world));
                reply
            }
            Action::StartQuest(quest) => {
                let messages = self.dialog_begin_quest(quest, world);
                self.dialog_next(None, messages, world)
            }
            Action::AdvanceQuest(quest) => {
                self.dialog_advance_quest(quest, world);
                self.dialog_next(None, vec![], world)
            }
            Action::Wedding => {
                let reply = self.dialog_next(None, vec![], world);
                self.wedding_open(world);
                reply
            }
            Action::Divorce => {
                let messages = self.divorce(world);
                self.dialog_next(None, messages, world)
            }
            Action::Close => self.dialog_next(None, vec![], world),
        }
    }

    /// `M`: starts the quest on its first step (spec 41 §26). Started: `Im054;<quest>`, then the dialog ends. A quest
    /// the catalog does not know, or one the character already has, changes nothing; the dialog still ends.
    pub(super) fn dialog_begin_quest(&mut self, quest: u32, world: &mut World) -> Vec<ServerMessage> {
        let Some(id) = self.selected else {
            return vec![];
        };
        // Below the minimum level the quest does not start and nothing is said (spec 41 §26).
        let level = world.characters.get(id).map_or(1, |c| c.level);
        if !world.quest_books.level_ok(quest, level) || world.quest_books.begin(id, quest).is_none() {
            return vec![];
        }
        vec![im_message("054", Some(quest.to_string()))]
    }

    /// `A`: moves the quest to the next step when the current one is already done (spec 41 §26). The dialog ends
    /// either way. No notice: the reward already left when the step was completed, and the quest stays unfinished.
    /// A quest the character does not have, an objective still open, a step with no next neighbour, or a finished
    /// quest changes nothing.
    pub(super) fn dialog_advance_quest(&mut self, quest: u32, world: &mut World) {
        let Some(id) = self.selected else {
            return;
        };
        world.quest_books.advance(id, quest);
    }

    /// An answer that teleports (spec 18 §7): the dialog ends first (`DV`), then the character changes map as it does
    /// through an exit. Nothing moves when the character is in a fight, when the map is unknown or when the map has no
    /// such cell; the dialog ends in every case.
    pub(super) fn dialog_teleport(&mut self, map: u32, cell: i32, world: &mut World) -> Reply {
        let mut reply = self.dialog_next(None, vec![], world);
        reply.messages.extend(self.teleport_messages(map, cell, world));
        reply
    }

    /// The map change of a teleport; empty when the character is in a fight, the map is unknown or has no such cell.
    pub(super) fn teleport_messages(&mut self, map: u32, cell: i32, world: &mut World) -> Vec<ServerMessage> {
        let Some(id) = self.selected.filter(|_| self.fight.is_none()) else {
            return Vec::new();
        };
        let cell_exists = match world.maps.grid(map) {
            Some(grid) => usize::try_from(cell).is_ok_and(|c| c < grid.cells.len()),
            None => cell >= 0,
        };
        if world.maps.get(map).is_none() || !cell_exists {
            return Vec::new();
        }
        self.change_map(id, Exit { map, cell, side: None }, world).messages
    }

    /// Adds `messages`, then the question `next` (kept on the dialog) or the end of the dialog (`DV`).
    pub(super) fn dialog_next(&mut self, next: Option<u32>, mut messages: Vec<ServerMessage>, world: &World) -> Reply {
        let shown = next.and_then(|q| shown_question(self, q, world)).and_then(|q| {
            let mut message = question_message(world.dialogs, q)?;
            self.keeper_answers(&mut message, q, world);
            Some((q, message))
        });
        match shown {
            Some((q, message)) => {
                self.talk = Some(q);
                messages.push(message);
            }
            None => {
                self.talk = None;
                self.banker = false;
                self.keeper = None;
                messages.push(ServerMessage::DialogEnded);
            }
        }
        Reply { messages, close: false }
    }

    /// `J`: learns the job of an answer when the character may (spec 45 §16). Learned: `Im02;<job>`, the skills of the
    /// job at level 1 (`JS`), its progress (`JX`), its options (`JO`), `OT<job>` when the weapon in hand is its tool,
    /// then the success question.
    pub(super) fn dialog_learn(
        &mut self,
        job: u32,
        success: Option<u32>,
        failure: Option<u32>,
        world: &mut World,
    ) -> Reply {
        let Some((id, owner)) = self.selected.and_then(|id| world.characters.get(id).map(|c| (id, c.name.clone())))
        else {
            return self.dialog_next(None, vec![], world);
        };
        match job_refusal(&world.gathering.jobs, id.0, job) {
            None => {}
            Some(JobRefusal::Unknown) => return self.dialog_next(None, vec![], world),
            Some(JobRefusal::Known | JobRefusal::BaseTooLow) => {
                return self.dialog_next(None, vec![im_message("111", None)], world)
            }
            Some(JobRefusal::Full) => return self.dialog_next(None, vec![im_message("19", None)], world),
            Some(JobRefusal::Level) => {
                return match failure {
                    Some(question) => self.dialog_next(Some(question), vec![], world),
                    None => self.dialog_next(None, vec![im_message("18", Some("30".to_owned()))], world),
                };
            }
        }
        let messages = learn_job_messages(world, id, &owner, job);
        self.dialog_next(success, messages, world)
    }

    /// `G`: gives items of a model (`quantity` above zero) or takes them (below zero), spec 46 §6.17. Given: the sheet of
    /// the bag (`Ow`), `Im021;<quantity>~<model>`. Taken: each object of the model gives up units until the amount is
    /// gone, as the bag changes (`OR` or `OQ`), `Ow`, `Im022;<quantity>~<model>`. A model with no line is nothing.
    pub(super) fn dialog_items(&mut self, model: u32, quantity: i64, world: &mut World) -> Vec<ServerMessage> {
        match self.selected {
            Some(id) => give_items(world, id, model, quantity),
            None => vec![],
        }
    }

    /// `K`: adds kamas (a negative amount takes them), spec 46 §6.17. Refused (`Im182`) when the character would have
    /// less than nothing. Done: `Im045;<amount>` (or `Im046;<amount>` when taken), then the sheet (`STATS`).
    pub(super) fn dialog_kamas(&mut self, amount: i64, world: &mut World) -> Vec<ServerMessage> {
        match self.selected {
            Some(id) => give_kamas(world, id, amount),
            None => vec![],
        }
    }
}

/// `G` for the character `id` (see [`Session::dialog_items`]); the actions of the catalog tables use it too.
pub(super) fn give_items(world: &mut World, id: CharacterId, model: u32, quantity: i64) -> Vec<ServerMessage> {
    let Some(owner) = world.characters.get(id).map(|c| c.name.clone()) else {
        return vec![];
    };
    if world.items.get(model).is_none() || quantity == 0 {
        return vec![];
    }
    let mut messages = Vec::new();
    if quantity > 0 {
        let amount = u32::try_from(quantity).unwrap_or(u32::MAX);
        let object = world.inventories.create(world.items, &owner, model, amount, false, world.clock_ms);
        if let Some(item) = world.inventories.of(&owner).into_iter().find(|i| i.id == object) {
            messages.push(ServerMessage::ItemsAdded(vec![item]));
        }
    } else {
        let mut left = u32::try_from(quantity.unsigned_abs()).unwrap_or(u32::MAX);
        for carried in world.inventories.of(&owner).into_iter().filter(|i| i.model == model) {
            if left == 0 {
                break;
            }
            let taken = left.min(carried.quantity);
            left -= taken;
            let Some(remaining) = world.inventories.take(&owner, carried.id, taken) else {
                continue;
            };
            messages.push(if remaining == 0 {
                ServerMessage::ItemRemoved(carried.id)
            } else {
                ServerMessage::ItemQuantity { id: carried.id, quantity: remaining }
            });
        }
    }
    if let Some(c) = world.characters.get(id) {
        messages.push(pods_of(c, world.items, world.inventories));
    }
    let text = format!("{}~{model}", quantity.unsigned_abs());
    messages.push(im_message(if quantity > 0 { "021" } else { "022" }, Some(text)));
    messages
}

/// `K` for the character `id` (see [`Session::dialog_kamas`]); the actions of the catalog tables use it too.
pub(super) fn give_kamas(world: &mut World, id: CharacterId, amount: i64) -> Vec<ServerMessage> {
    let Some(c) = world.characters.get_mut(id) else {
        return vec![];
    };
    let now = i64::try_from(c.kamas).unwrap_or(i64::MAX);
    let next = now.saturating_add(amount);
    let Ok(next) = u64::try_from(next) else {
        return vec![im_message("182", None)];
    };
    c.kamas = next;
    let code = if amount < 0 { "046" } else { "045" };
    let mut messages = vec![im_message(code, Some(amount.unsigned_abs().to_string()))];
    if let Some(c) = world.characters.get(id) {
        messages.push(ServerMessage::Stats(sheet(c, &worn_bonus(c, world.inventories, world.items))));
    }
    messages
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::session::test_support::*;

    #[test]
    fn nothing_is_answered_before_the_ticket() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        let mut s = Session::new(SERVER);
        assert_eq!(realm.handle(&mut s, "AL"), Reply::default());
        assert_eq!(realm.handle(&mut s, "AS1"), Reply::default());
    }

    #[test]
    fn dialog_opens_on_the_first_question_and_answers_lead_to_the_next_ones() {
        let (mut realm, mut s) = talking();
        let opened = realm.handle(&mut s, "DC-1").messages;
        let first =
            ServerMessage::DialogQuestion { question: 9001, params: vec!["5".into()], answers: vec![9101, 9102, 9103] };
        assert_eq!(opened, vec![ServerMessage::DialogStarted(-1), first]);
        let second = realm.handle(&mut s, "DR9001|9101").messages;
        assert_eq!(second, vec![ServerMessage::DialogQuestion { question: 9002, params: vec![], answers: vec![9104] }]);
        let third = realm.handle(&mut s, "DR9002|9104").messages;
        assert_eq!(third, vec![ServerMessage::DialogQuestion { question: 9003, params: vec![], answers: vec![] }]);
        // the player leaves: the server answers `DV`, and no dialog is open any more
        assert_eq!(realm.handle(&mut s, "DV").messages, vec![ServerMessage::DialogEnded]);
        assert_eq!(realm.handle(&mut s, "DV"), Reply::default(), "nothing to leave");
        assert_eq!(realm.handle(&mut s, "DR9003|9104").messages, vec![ServerMessage::DialogEnded]);
    }

    #[test]
    fn answer_that_closes_is_complex_or_is_not_offered_ends_the_dialog() {
        let (mut realm, mut s) = talking();
        realm.handle(&mut s, "DC-1");
        assert_eq!(realm.handle(&mut s, "DR9001|9103").messages, vec![ServerMessage::DialogEnded], "F closes");
        realm.handle(&mut s, "DC-1");
        assert_eq!(realm.handle(&mut s, "DR9001|9102").messages, vec![ServerMessage::DialogEnded], "X closes");
        realm.handle(&mut s, "DC-1");
        assert_eq!(realm.handle(&mut s, "DR9001|9999").messages, vec![ServerMessage::DialogEnded], "not offered");
        realm.handle(&mut s, "DC-1");
        assert_eq!(realm.handle(&mut s, "DR9002|9104").messages, vec![ServerMessage::DialogEnded], "another question");
    }

    #[test]
    fn npc_without_dialog_unknown_npc_or_a_dialog_already_open_is_refused() {
        let (mut realm, mut s) = talking();
        for line in ["DC-2", "DC-3", "DC-9"] {
            assert_eq!(realm.handle(&mut s, line).messages, vec![ServerMessage::DialogRefused], "{line}");
        }
        realm.handle(&mut s, "DC-1");
        assert_eq!(realm.handle(&mut s, "DC-1").messages, vec![ServerMessage::DialogRefused], "one at a time");
        assert_eq!(realm.handle(&mut s, "DV").messages, vec![ServerMessage::DialogEnded]);
        assert_eq!(realm.handle(&mut s, "DC-1").messages[0], ServerMessage::DialogStarted(-1), "free again");
        realm.handle(&mut s, "DV");
        realm.dialogs = Dialogs::default();
        assert_eq!(realm.handle(&mut s, "DC-1").messages, vec![ServerMessage::DialogRefused], "no table, no dialog");
    }

    /// Invented questions. The first asks class 1, else the one that asks class 8, else the common one. The common
    /// answer asks a question for class 8, which otherwise shows 9403. 9500 asks class 8 and has no other question.
    const CLASS_DIALOGS: &str = "N7001:9400\n\
        Q9400::9410:9404:PG=1\n\
        Q9404::9414:9401:PG=8\n\
        Q9401::9411\n\
        Q9402::9412:9403:PG=8\n\
        Q9403::\n\
        R9411:P9402\n";

    fn class_talk(breed: u16) -> (Realm, Session) {
        let mut realm = Realm::new(&format!("conta:Bow:{breed}:0:1:-1:-1:-1\n"));
        realm.npcs = Npcs::parse("1001:250:2:7001:7101:100:1:-1:-1:-1:,,,,:-1\n").unwrap();
        realm.dialogs = Dialogs::parse(CLASS_DIALOGS).unwrap();
        let s = enter(&mut realm);
        (realm, s)
    }

    #[test]
    fn the_class_sees_the_question_its_condition_meets() {
        let ask = |question, answers| ServerMessage::DialogQuestion { question, params: vec![], answers };
        let (mut realm, mut s) = class_talk(8);
        assert_eq!(
            realm.handle(&mut s, "DC-1").messages,
            vec![ServerMessage::DialogStarted(-1), ask(9404, vec![9414])],
            "class 8"
        );
        let (mut realm, mut s) = class_talk(2);
        assert_eq!(
            realm.handle(&mut s, "DC-1").messages,
            vec![ServerMessage::DialogStarted(-1), ask(9401, vec![9411])],
            "another class"
        );
        assert_eq!(realm.handle(&mut s, "DR9401|9411").messages, vec![ask(9403, vec![])]);
        assert_eq!(s.talk, Some(9403), "the question on screen is the one the condition left");
        assert_eq!(realm.handle(&mut s, "DV").messages, vec![ServerMessage::DialogEnded]);
        realm.dialogs = Dialogs::parse("N7001:9500\nQ9500::::PG=8\n").unwrap();
        assert_eq!(realm.handle(&mut s, "DC-1").messages, vec![ServerMessage::DialogRefused], "no other question");
    }

    #[test]
    fn a_teleport_answer_ends_the_dialog_and_moves_the_character_as_an_exit_does() {
        let (mut realm, mut s) = teaching();
        realm.dialogs = Dialogs::parse("N7004:9201\nQ9201::9202;9203\nR9202:T1002,300\nR9203:T9999,5\n").unwrap();
        let moved = answer_first(&mut realm, &mut s, 9202);
        assert_eq!(moved.first(), Some(&ServerMessage::DialogEnded), "the dialog ends first: {moved:?}");
        assert!(
            moved.iter().any(|m| matches!(m, ServerMessage::MapData { map, .. } if map.0 == 1002)),
            "the new map is sent: {moved:?}"
        );
        assert_eq!(moved.len(), 2, "nothing else: {moved:?}");
        assert_eq!(realm.place_of(1), Some((1002, 300)), "the arrival cell is kept, as for an exit");
        assert_eq!(s.talk, None, "no question is left on screen");
    }

    #[test]
    fn an_alignment_answer_joins_a_neutral_character_and_a_replace_flag_changes_a_side() {
        let (mut realm, mut s) = teaching();
        realm.dialogs = Dialogs::parse("N7004:9201\nQ9201::9202;9203;9204\nR9202:Y1\nR9203:Y2\nR9204:Y2,1\n").unwrap();
        let joined = answer_first(&mut realm, &mut s, 9202);
        assert_eq!(joined.first(), Some(&ServerMessage::AlignmentChanged(1)), "{joined:?}");
        assert!(joined.contains(&ServerMessage::DialogEnded));
        assert_eq!(realm.characters.get(CharacterId(1)).unwrap().standing.side, 1);
        // a character that has a side keeps it unless the answer says to replace it
        let kept = answer_first(&mut realm, &mut s, 9203);
        assert!(!kept.contains(&ServerMessage::AlignmentChanged(2)), "{kept:?}");
        assert_eq!(realm.characters.get(CharacterId(1)).unwrap().standing.side, 1);
        let replaced = answer_first(&mut realm, &mut s, 9204);
        assert_eq!(replaced.first(), Some(&ServerMessage::AlignmentChanged(2)), "{replaced:?}");
        assert_eq!(realm.characters.get(CharacterId(1)).unwrap().standing.side, 2);
    }

    #[test]
    fn a_script_teleport_step_ends_the_dialog_and_moves_the_character() {
        let (mut realm, mut s) = teaching();
        realm.dialogs.scripts =
            crate::scripts::Scripts::parse("7004|-|0|ask:9300:9301\n7004|-|9301|tp:1002:300\n7004|-|9302|tp:9999:5\n")
                .unwrap();
        realm.handle(&mut s, "DC-1");
        let moved = realm.handle(&mut s, "DR9300|9301").messages;
        assert_eq!(moved.first(), Some(&ServerMessage::DialogEnded), "{moved:?}");
        assert!(moved.iter().any(|m| matches!(m, ServerMessage::MapData { map, .. } if map.0 == 1002)), "{moved:?}");
        assert_eq!(realm.place_of(1), Some((1002, 300)));
    }

    #[test]
    fn a_script_energy_step_adds_energy_up_to_the_maximum_and_sends_the_sheet() {
        let (mut realm, mut s) = teaching();
        realm.dialogs.scripts =
            crate::scripts::Scripts::parse("7004|-|0|ask:9300:9301\n7004|-|9301|energy:700;end\n").unwrap();
        realm.characters.set_energy(CharacterId(1), 9500);
        realm.handle(&mut s, "DC-1");
        let said = realm.handle(&mut s, "DR9300|9301").messages;
        assert!(
            said.iter().any(|m| matches!(m, ServerMessage::Stats(st) if st.energy() == Some((10_000, 10_000)))),
            "{said:?}"
        );
        assert_eq!(realm.characters.get(CharacterId(1)).unwrap().energy, 10_000);
    }

    /// The key door of a dungeon with two keys: the answer that spends them is offered only to a bag that holds both, takes
    /// one of each and moves the character; a bag with one key sees the question without the answer and keeps its key.
    #[test]
    fn a_key_door_takes_both_keys_and_moves_the_character_only_when_the_bag_holds_them() {
        let (mut realm, mut s) = teaching();
        realm.items = ItemTable::parse("9101:10:1:1:40::\n9102:10:1:1:40::\n").unwrap();
        realm.dialogs.scripts = crate::scripts::Scripts::parse(
            "7004|item:9101+item:9102|0|ask:9300:9301\n7004|-|0|ask:9300\n\
             7004|item:9101+item:9102|9301|take:9101:1;take:9102:1;tp:1002:300\n",
        )
        .unwrap();
        realm.inventories.give("Bow", 9101, 1, "");
        let shown = realm.handle(&mut s, "DC-1").messages;
        assert_eq!(
            shown.last(),
            Some(&ServerMessage::DialogQuestion { question: 9300, params: vec![], answers: vec![] }),
            "one key: no answer"
        );
        assert_eq!(
            realm.handle(&mut s, "DR9300|9301").messages,
            vec![ServerMessage::DialogEnded],
            "the answer is refused"
        );
        assert_eq!(realm.inventories.of("Bow").len(), 1, "the key stays");
        realm.inventories.give("Bow", 9102, 1, "");
        realm.handle(&mut s, "DC-1");
        let moved = realm.handle(&mut s, "DR9300|9301").messages;
        assert!(moved.contains(&im_message("022", Some("1~9101".into()))), "{moved:?}");
        assert!(moved.contains(&im_message("022", Some("1~9102".into()))), "{moved:?}");
        assert!(moved.iter().any(|m| matches!(m, ServerMessage::MapData { map, .. } if map.0 == 1002)), "{moved:?}");
        assert!(realm.inventories.of("Bow").is_empty(), "both keys are spent");
        assert_eq!(realm.place_of(1), Some((1002, 300)));
    }

    /// The keeper of the wabbit dungeon lets in only who wears the set: an item in the bag is not enough.
    #[test]
    fn a_wear_rule_holds_only_for_an_item_the_character_wears() {
        let (mut realm, mut s) = teaching();
        realm.items = ItemTable::parse("9101:16:1:1:40::\n").unwrap();
        realm.dialogs.scripts =
            crate::scripts::Scripts::parse("7004|wear:9101|0|ask:9300:9301\n7004|-|0|ask:9300\n").unwrap();
        let hat = realm.inventories.give("Bow", 9101, 1, "");
        let carried = realm.handle(&mut s, "DC-1").messages;
        assert_eq!(
            carried.last(),
            Some(&ServerMessage::DialogQuestion { question: 9300, params: vec![], answers: vec![] }),
            "carried, not worn"
        );
        realm.handle(&mut s, "DV");
        assert!(realm.inventories.set_position("Bow", hat, Some(6)));
        let worn = realm.handle(&mut s, "DC-1").messages;
        assert_eq!(
            worn.last(),
            Some(&ServerMessage::DialogQuestion { question: 9300, params: vec![], answers: vec![9301] }),
            "worn"
        );
    }

    #[test]
    fn a_teleport_to_an_unknown_map_ends_the_dialog_and_leaves_the_character_where_it_is() {
        let (mut realm, mut s) = teaching();
        realm.dialogs = Dialogs::parse("N7004:9201\nQ9201::9202;9203\nR9202:T1002,300\nR9203:T9999,5\n").unwrap();
        let before = realm.place_of(1);
        let refused = answer_first(&mut realm, &mut s, 9203);
        assert_eq!(refused, vec![ServerMessage::DialogEnded], "{refused:?}");
        assert_eq!(realm.place_of(1), before, "the character stays");
    }

    #[test]
    fn learning_a_job_from_an_answer_sends_the_packets_of_the_game_and_shows_the_success_question() {
        let (mut realm, mut s) = teaching();
        let learned = answer_first(&mut realm, &mut s, 9202);
        assert_eq!(learned[0], im_message("02", Some("2".into())));
        assert!(learned.contains(&job_progress(2, 1)), "{learned:?}");
        assert!(matches!(learned[learned.len() - 2], ServerMessage::JobOptions { .. }), "{learned:?}");
        assert_eq!(learned.last(), Some(&ServerMessage::DialogEnded));
        assert_eq!(realm.gathering.jobs.level(1, 2), 1, "the job starts at level 1");
        realm.handle(&mut s, "DV");
        // a new job needs the known one at 30 or more; then the success question of 9203 is shown and the dialog goes on
        realm.gathering.jobs.learn(1, 2, 30, 0);
        let next = answer_first(&mut realm, &mut s, 9203);
        assert_eq!(
            next.last(),
            Some(&ServerMessage::DialogQuestion { question: 9212, params: vec![], answers: vec![] })
        );
        assert_eq!(realm.gathering.jobs.level(1, 11), 1);
    }

    #[test]
    fn a_job_already_known_or_a_full_kind_is_refused_with_the_game_message() {
        let (mut realm, mut s) = teaching();
        realm.gathering.jobs.learn(1, 2, 1, 0);
        assert_eq!(
            answer_first(&mut realm, &mut s, 9202),
            vec![im_message("111", None), ServerMessage::DialogEnded],
            "known"
        );
        realm.handle(&mut s, "DV");
        realm.gathering.jobs.learn(1, 11, 1, 0);
        realm.gathering.jobs.learn(1, 13, 1, 0);
        assert_eq!(
            answer_first(&mut realm, &mut s, 9205),
            vec![im_message("19", None), ServerMessage::DialogEnded],
            "three common"
        );
        assert_eq!(realm.gathering.jobs.level(1, 14), 0, "nothing learned");
    }

    #[test]
    fn a_job_needs_every_known_job_at_level_30_or_the_failure_question_is_shown() {
        let (mut realm, mut s) = teaching();
        realm.gathering.jobs.learn(1, 2, 29, 0);
        assert_eq!(
            answer_first(&mut realm, &mut s, 9205),
            vec![im_message("18", Some("30".into())), ServerMessage::DialogEnded],
            "no failure question: the game says the level"
        );
        realm.handle(&mut s, "DV");
        // 9204 has a failure question: the level is short, so the failure question is shown instead
        let shown = answer_first(&mut realm, &mut s, 9204);
        assert_eq!(shown, vec![ServerMessage::DialogQuestion { question: 9213, params: vec![], answers: vec![] }]);
        realm.gathering.jobs.learn(1, 2, 30, 0);
        realm.handle(&mut s, "DV");
        assert_eq!(
            answer_first(&mut realm, &mut s, 9205)[0],
            im_message("02", Some("14".into())),
            "level 30 is enough"
        );
    }

    #[test]
    fn a_magic_job_needs_its_common_job_at_65_and_at_most_three_magic_jobs() {
        let (mut realm, mut s) = teaching();
        assert_eq!(
            answer_first(&mut realm, &mut s, 9206),
            vec![im_message("111", None), ServerMessage::DialogEnded],
            "no base"
        );
        realm.handle(&mut s, "DV");
        realm.gathering.jobs.learn(1, 17, 64, 0);
        assert_eq!(
            answer_first(&mut realm, &mut s, 9206),
            vec![im_message("111", None), ServerMessage::DialogEnded],
            "base at 64"
        );
        realm.handle(&mut s, "DV");
        realm.gathering.jobs.learn(1, 17, 65, 0);
        let learned = answer_first(&mut realm, &mut s, 9206);
        assert_eq!(learned[0], im_message("02", Some("43".into())));
        assert_eq!(realm.gathering.jobs.level(1, 43), 1);
        // a character with three magic jobs (at 30 or more) and one common job at 65 gets no fourth one
        let (mut realm, mut s) = teaching();
        realm.gathering.jobs.learn(1, 17, 65, 0);
        realm.gathering.jobs.learn(1, 44, 30, 0);
        realm.gathering.jobs.learn(1, 45, 30, 0);
        realm.gathering.jobs.learn(1, 46, 30, 0);
        assert_eq!(
            answer_first(&mut realm, &mut s, 9206),
            vec![im_message("19", None), ServerMessage::DialogEnded],
            "three magic"
        );
    }

    #[test]
    fn answers_give_and_take_items_and_add_kamas_with_the_game_messages() {
        let (mut realm, mut s) = teaching();
        realm.items = ItemTable::parse("9101:10:1:1:40::\n").unwrap();
        assert_eq!(realm.handle(&mut s, "DC-1").messages.len(), 2);
        let refused = realm.handle(&mut s, "DR9201|9207").messages;
        assert_eq!(refused, vec![im_message("182", None), ServerMessage::DialogEnded], "no kamas to take");
        realm.handle(&mut s, "DC-1");
        let given = realm.handle(&mut s, "DR9201|9208").messages;
        assert!(given.contains(&im_message("021", Some("2~9101".into()))), "{given:?}");
        assert_eq!(given.last(), Some(&ServerMessage::DialogEnded));
        assert_eq!(realm.inventories.of("Bow").iter().map(|i| i.quantity).sum::<u32>(), 2);
        realm.handle(&mut s, "DC-1");
        let taken = realm.handle(&mut s, "DR9201|9209").messages;
        assert!(taken.contains(&im_message("022", Some("1~9101".into()))), "{taken:?}");
        assert_eq!(realm.inventories.of("Bow").iter().map(|i| i.quantity).sum::<u32>(), 1);
    }

    #[test]
    fn character_place_wins_over_the_start_place_and_a_map_outside_the_pack_gets_no_answer() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1:1002:44\nconta:Breeze:4:1:1:-1:-1:-1:9999:1\n");
        let mut s = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut s, &format!("AT{ticket}"));
        realm.handle(&mut s, "AS1");
        let messages = realm.handle(&mut s, "GC1").messages;
        assert!(matches!(&messages[1], ServerMessage::MapData { map: MapId(1002), .. }), "{messages:?}");
        realm.handle(&mut s, "AS2");
        assert_eq!(realm.handle(&mut s, "GC1"), Reply::default());
    }

    #[test]
    fn creation_refusals_are_answered_with_their_reason() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\nouta:Breeze:4:1:1:-1:-1:-1\n");
        let mut s = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut s, &format!("AT{ticket}"));
        let refused = |reply: Reply| reply.messages;
        assert_eq!(
            refused(realm.handle(&mut s, &create_line("breeze", 1))),
            [ServerMessage::CreationRefused(CreationRefusal::NameTaken)]
        );
        for breed in [0, 13] {
            assert_eq!(
                refused(realm.handle(&mut s, &create_line("Nome", breed))),
                [ServerMessage::CreationRefused(CreationRefusal::Failed)],
                "class {breed}"
            );
        }
        // a color that is not a number does not read: still an answer, not silence
        assert_eq!(
            refused(realm.handle(&mut s, "AANome|1|0|zz|-1|-1")),
            [ServerMessage::CreationRefused(CreationRefusal::Failed)]
        );
        for name in ["Aaron", "Bruno", "Carla", "Denis"] {
            assert!(matches!(realm.handle(&mut s, &create_line(name, 1)).messages[0], ServerMessage::CreationAccepted));
        }
        assert_eq!(
            refused(realm.handle(&mut s, &create_line("Edson", 1))),
            [ServerMessage::CreationRefused(CreationRefusal::AccountFull)]
        );
    }

    #[test]
    fn deletion_removes_the_character_and_answers_with_the_list() {
        let mut realm = Realm::new(
            "conta:Bow:2:0:5:-1:-1:-1\nouta:Breeze:4:1:1:-1:-1:-1\nconta:Dani:3:0:20:-1:-1:-1\nconta:Chris:1:0:1:-1:-1:-1\n",
        );
        realm.places.lock().unwrap().insert(CharacterId(2), (1002, 7));
        let mut s = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut s, &format!("AT{ticket}"));
        // Dani is level 20: refused, the secret answer is not kept
        assert_eq!(realm.handle(&mut s, "AD3|resposta").messages, [ServerMessage::DeletionRefused]);
        // an id of another account, an unknown id and a line that does not read are refused
        assert_eq!(realm.handle(&mut s, "AD2|").messages, [ServerMessage::DeletionRefused]);
        assert_eq!(realm.handle(&mut s, "AD99|").messages, [ServerMessage::DeletionRefused]);
        assert_eq!(realm.handle(&mut s, "ADx|").messages, [ServerMessage::DeletionRefused]);
        // Bow goes; the ids of the others stay, and so does Breeze's stored place
        let reply = realm.handle(&mut s, "AD1|");
        assert_eq!(names(&reply.messages), ["Dani", "Chris"]);
        assert_eq!(realm.characters.get(CharacterId(3)).unwrap().name, "Dani");
        assert_eq!(realm.characters.get(CharacterId(4)).unwrap().name, "Chris");
        assert_eq!(realm.place_of(2), Some((1002, 7)));
        assert_eq!(realm.place_of(1), None);
    }

    #[test]
    fn the_ticket_puts_the_account_in_the_game_and_the_login_hears_of_each_creation_and_deletion() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        let mut s = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        assert_eq!(realm.store.connected_on("conta"), None);
        realm.handle(&mut s, &format!("AT{ticket}"));
        assert_eq!(realm.store.connected_on("conta"), None, "a connection that only lists is not in the game");
        assert_eq!(realm.store.characters_of("conta", SERVER), Some(1));
        realm.handle(&mut s, &create_line("Edson", 1));
        assert_eq!(realm.store.characters_of("conta", SERVER), Some(2));
        realm.handle(&mut s, "AD1|");
        assert_eq!(realm.store.characters_of("conta", SERVER), Some(1));
        realm.handle(&mut s, "AS2");
        assert_eq!(realm.store.connected_on("conta"), Some(SERVER), "the chosen character is");
        assert_eq!(s.account_name(), Some("conta"));
    }

    #[test]
    fn a_character_of_level_20_goes_only_with_the_answer_the_account_keeps() {
        let text = "conta:Dani:3:0:20:-1:-1:-1\nconta:Bow:2:0:5:-1:-1:-1\n";
        let mut realm = Realm::new(text);
        let (characters, store) = crate::persist::testing::stored(text);
        realm.characters = characters;
        let hash = store::password::hash("password").unwrap();
        let account = store::Account {
            name: "conta".into(),
            password_hash: hash,
            nickname: "Nick".into(),
            question: "pergunta".into(),
            answer: String::new(),
            points: 0,
        };
        store.put_accounts(&[account]).unwrap();
        let mut s = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut s, &format!("AT{ticket}"));
        // an account with no answer kept refuses level 20, even with an empty answer
        assert_eq!(realm.handle(&mut s, "AD1|").messages, [ServerMessage::DeletionRefused]);
        store.set_account_answer("conta", "minha resposta").unwrap();
        assert_eq!(realm.handle(&mut s, "AD1|errada").messages, [ServerMessage::DeletionRefused]);
        assert_eq!(
            realm.handle(&mut s, "AD1|minha resposta").messages,
            [ServerMessage::DeletionRefused],
            "spaces go as %20"
        );
        assert_eq!(names(&realm.handle(&mut s, "AD1|minha%20resposta").messages), ["Bow"]);
        assert!(realm.characters.get(CharacterId(1)).is_none());
    }

    #[test]
    fn deleting_a_character_takes_its_bag_and_leaves_the_others_untouched() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\nconta:Breeze:4:1:1:-1:-1:-1\n");
        realm.inventories.give("Bow", 7, 1, "");
        let kept = realm.inventories.give("Breeze", 8, 3, "");
        realm.gathering.jobs.learn(1, 2, 1, 0);
        realm.gathering.jobs.learn(2, 11, 1, 0);
        let mut s = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut s, &format!("AT{ticket}"));
        assert!(!realm.handle(&mut s, "AD1|").messages.contains(&ServerMessage::DeletionRefused));
        assert!(realm.inventories.of("Bow").is_empty());
        assert_eq!(realm.inventories.of("Breeze").iter().map(|i| i.id).collect::<Vec<_>>(), [kept]);
        assert!(realm.gathering.jobs.saved(1).is_empty());
        assert_eq!(realm.gathering.jobs.saved(2).len(), 1, "the job of the other character stays under its number");
    }

    #[test]
    fn valid_walk_is_answered_and_its_end_is_kept_after_the_client_finishes() {
        let (mut realm, grid, from) = walking();
        let (_, target, _) = neighbours(&grid, from).into_iter().find(|n| n.2).unwrap();
        let mut s = enter(&mut realm);
        let walk = realm.handle(&mut s, &ClientMessage::RequestMove(walk_to(&grid, from, target)).write());
        let [ServerMessage::Movement { action, actor, path }] = &walk.messages[..] else {
            panic!("expected the walk, got {walk:?}");
        };
        assert_eq!(
            (*actor, path.destination(), path.0.first().map(|s| s.cell)),
            (1, Some(CellId(target as u16)), Some(CellId(from as u16)))
        );
        // the walk waits for the client: until GKK the character is still on the start cell
        assert_eq!(realm.place_of(1), None);
        assert_eq!(realm.handle(&mut s, &ClientMessage::ActionFinished(*action).write()), Reply::default());
        assert_eq!(realm.place_of(1).map(|p| p.1), Some(target));
        // the same connection sees the character on the new cell, and so does a new connection
        let entered = realm.handle(&mut s, "GI").messages;
        let [ServerMessage::MapActors(changes), _, _] = &entered[..] else { panic!("{entered:?}") };
        let [ActorChange::Enter(actor)] = &changes[..] else { panic!("{changes:?}") };
        assert_eq!(actor.cell(), Some(CellId(target as u16)));
        let mut again = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut again, &format!("AT{ticket}"));
        realm.handle(&mut again, "AS1");
        realm.handle(&mut again, "GC1");
        let back = realm.handle(&mut again, "GI").messages;
        let [ServerMessage::MapActors(changes), _, _] = &back[..] else { panic!("{back:?}") };
        let [ActorChange::Enter(actor)] = &changes[..] else { panic!("{changes:?}") };
        assert_eq!(actor.cell(), Some(CellId(target as u16)));
    }

    #[test]
    fn walk_onto_an_exit_answers_the_new_map_and_the_arrival_cell_is_kept() {
        let (mut realm, grid, from) = walking();
        let map = realm.start.0;
        let (_, target, _) = neighbours(&grid, from).into_iter().find(|n| n.2).unwrap();
        let mut index = MapIndex::with(&[(map, "synthetic", "ab"), (1002, "other", "cd")]);
        index.set_grid(map, grid.clone());
        index.set_grid(1002, grid.clone());
        let exits = crate::maps::parse_exits(&format!("{map}:{target}>1002:40 right\n")).unwrap();
        realm.maps = index.with_exits(exits).unwrap();
        let mut s = enter(&mut realm);
        let walk = realm.handle(&mut s, &ClientMessage::RequestMove(walk_to(&grid, from, target)).write());
        let [ServerMessage::Movement { action, .. }] = &walk.messages[..] else { panic!("{walk:?}") };
        let reply = realm.handle(&mut s, &ClientMessage::ActionFinished(*action).write());
        assert_eq!(
            reply.messages,
            vec![ServerMessage::MapData { map: MapId(1002), data: MapDate("other".into()), key: MapKey("cd".into()) }]
        );
        assert_eq!(realm.place_of(1), Some((1002, 40)));
        // the content request enters the character on the arrival cell
        let entered = realm.handle(&mut s, "GI").messages;
        let [ServerMessage::MapActors(changes), _, _] = &entered[..] else { panic!("{entered:?}") };
        let [ActorChange::Enter(actor)] = &changes[..] else { panic!("{changes:?}") };
        assert_eq!(actor.cell(), Some(CellId(40)));
    }

    /// Tests that NPC 774's "dica" hint inside a dungeon room asks the dialog of the
    /// room where the boss currently stands (`Presence::boss.active()`), instead of just ending.
    #[test]
    fn test_774_dica_hint_depends_on_boss_room() {
        use crate::dungeons::lord_crow_room_dialog;
        assert!(lord_crow_room_dialog(9592).is_some(), "room 9592 has dialog 3187");
        assert!(lord_crow_room_dialog(9595).is_some(), "room 9595 has dialog 3193");
        assert!(lord_crow_room_dialog(9724).is_some(), "room 9724 has dialog 3194");
        assert!(lord_crow_room_dialog(1).is_none(), "unknown map returns None");
    }
}
