//! Gathering on the server (spec 45 §12): the `GA500` action, its reward, the respawn of the object, and the tick that
//! moves the objects by themselves. The rules are the ones of `jobs` (spec 45 §3); the phases and their order are the
//! ones of §12.2 to §12.6. Nothing here reads the clock: the caller gives the instant of each call.
use crate::characters::Character;
use crate::inventories::Inventories;
use crate::items::ItemTable;
use crate::jobs::{
    fish_catch, fish_start, gather_quantity, gather_time_ms, meets_level, respawn_in, tool_matches, GatherSkill,
    GatherTable, SkillKind,
};
use crate::maps::MapIndex;
use crate::objects::{Event, MapObjects, Phase};
use crate::presence::Presence;
use retro_protocol::ids::{CellId, CharacterId};
use retro_protocol::inventory::{slot, JobProgress, JobSkill, JobSkills};
use retro_protocol::map::{InteractiveState, ACTION_SKILL_USE};
use retro_protocol::ServerMessage;
use std::collections::{BTreeMap, HashMap, HashSet};

/// The top level of a job (spec 45 §13.2).
pub const MAX_JOB_LEVEL: u32 = 100;

/// The sheet packets of a character, built by the caller, which has the characters: the pods (`Ow`), and with `true`
/// also the sheet (`STATS`, first). Empty for a character the caller does not know.
pub type Sheet<'a> = &'a dyn Fn(i64, bool, &Inventories) -> Vec<ServerMessage>;

/// The experience of the jobs of the characters: the job level and the experience of each job they know.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct JobBook {
    jobs: HashMap<i64, BTreeMap<u32, Job>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Job {
    level: u32,
    xp: u64,
    /// The place of the job in the character's list (`JO`, spec 45 §15).
    slot: u32,
    /// The options of the job (`JO`, spec 45 §15): bit 1, 2 and 4.
    options: u32,
    /// The public places of the job (`JO`).
    public_slots: u32,
}

/// Whether a job is a magic one (spec 45 §15): its place is among 3, 4 and 5, the others among 0, 1 and 2.
fn is_mage_job(job: u32) -> bool {
    (43..51).contains(&job) || (62..65).contains(&job)
}

/// The lowest free place of a new job of the character: 0 to 2, or 3 to 5 for a magic job. When all are taken (the
/// game refuses a seventh job, which this book does not check), the first place of the group.
fn free_slot(known: &BTreeMap<u32, Job>, job: u32) -> u32 {
    let places = if is_mage_job(job) { 3..6 } else { 0..3 };
    places.clone().find(|p| known.values().all(|j| j.slot != *p)).unwrap_or(places.start)
}

/// The progress of a job as the `JX` packet gives it: the floor of its level, its experience and the ceiling.
fn progress(table: &GatherTable, job: u32, entry: Job) -> JobProgress {
    let floor = table.job_xp(entry.level).unwrap_or(0);
    let ceiling = table.job_xp(entry.level + 1).unwrap_or(floor);
    JobProgress { job, level: entry.level, experience: (floor as i64, entry.xp as i64, ceiling as i64) }
}

/// What a gain of experience did to a job: the progress to send (`JX`) and whether the level went up (`JN`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gain {
    pub progress: JobProgress,
    pub levelled: bool,
}

impl JobBook {
    /// Puts a job the character knows, at `level` with `xp`. Nothing gives a job to a character yet (spec 45 §12.8),
    /// so this is how a job gets there.
    pub fn learn(&mut self, character: i64, job: u32, level: u32, xp: u64) {
        let known = self.jobs.entry(character).or_default();
        let (slot, options, public_slots) = match known.get(&job) {
            Some(j) => (j.slot, j.options, j.public_slots),
            None => (free_slot(known, job), 0, 0),
        };
        known.insert(job, Job { level, xp, slot, options, public_slots });
    }

    /// Takes a job away from a character; false when it did not know it.
    pub fn unlearn(&mut self, character: i64, job: u32) -> bool {
        self.jobs.get_mut(&character).is_some_and(|known| known.remove(&job).is_some())
    }

    /// The level of a job; 0 for a job the character does not know.
    pub fn level(&self, character: i64, job: u32) -> u32 {
        self.jobs.get(&character).and_then(|j| j.get(&job)).map_or(0, |j| j.level)
    }

    /// The jobs the character knows and their levels.
    pub fn levels(&self, character: i64) -> Vec<(u32, u32)> {
        self.jobs
            .get(&character)
            .into_iter()
            .flatten()
            .filter(|(_, j)| j.level > 0)
            .map(|(job, j)| (*job, j.level))
            .collect()
    }

    /// Adds experience to a known job. The level goes up while the experience reaches the next level of the table,
    /// and stops at the end of the table. A job at the top level (spec 45 §13.2) takes no experience. None for a job
    /// the character does not know.
    pub fn add_xp(&mut self, table: &GatherTable, character: i64, job: u32, xp: u64) -> Option<Gain> {
        let entry = self.jobs.get_mut(&character)?.get_mut(&job)?;
        if entry.level == 0 {
            return None;
        }
        let before = entry.level;
        if entry.level < MAX_JOB_LEVEL {
            entry.xp += xp;
        }
        while entry.level < MAX_JOB_LEVEL {
            let Some(next) = table.job_xp(entry.level + 1) else { break };
            if entry.xp < next {
                break;
            }
            entry.level += 1;
        }
        Some(Gain { progress: progress(table, job, *entry), levelled: entry.level != before })
    }

    /// The `JO` packet of a job the character knows (spec 45 §15): its place, its options and its public places (0 and 0
    /// until the player sets them). None for a job the character does not know.
    pub fn options_message(&self, character: i64, job: u32) -> Option<ServerMessage> {
        let entry = self.jobs.get(&character)?.get(&job).filter(|j| j.level > 0)?;
        Some(ServerMessage::JobOptions { position: entry.slot, options: entry.options, slots: entry.public_slots })
    }

    /// `JO` from the client (spec 45 §15): keeps the options (only bits 1, 2 and 4 count) and the public places of the
    /// job in the place `position`, and answers the packet with what was kept. None when no job of the character is
    /// there. The caller writes them to the store (`persist::save_job_options`).
    pub fn set_options(&mut self, character: i64, position: u32, options: u32, slots: u32) -> Option<ServerMessage> {
        let entry = self.jobs.get_mut(&character)?.values_mut().find(|j| j.slot == position && j.level > 0)?;
        entry.options = options & 7;
        entry.public_slots = slots;
        Some(ServerMessage::JobOptions { position, options: entry.options, slots })
    }

    /// The options and public places of the jobs that have some, for the store. The job is named by its number, not by
    /// its place, so a restart cannot mix them.
    pub fn option_rows(&self) -> Vec<store::settings::JobOptionsRow> {
        let mut rows: Vec<store::settings::JobOptionsRow> = self
            .jobs
            .iter()
            .filter_map(|(character, known)| {
                let jobs: Vec<(u32, u32, u32)> = known
                    .iter()
                    .filter(|(_, j)| j.options != 0 || j.public_slots != 0)
                    .map(|(job, j)| (*job, j.options, j.public_slots))
                    .collect();
                (!jobs.is_empty()).then_some(store::settings::JobOptionsRow { character: *character, jobs })
            })
            .collect();
        rows.sort_by_key(|r| r.character);
        rows
    }

    /// Gives the jobs already known the options the store kept (a job the character does not know is left out).
    pub fn restore_options(&mut self, rows: &[store::settings::JobOptionsRow]) {
        for r in rows {
            let Some(known) = self.jobs.get_mut(&r.character) else { continue };
            for (job, options, slots) in &r.jobs {
                if let Some(entry) = known.get_mut(job) {
                    entry.options = options & 7;
                    entry.public_slots = *slots;
                }
            }
        }
    }

    /// Forgets the jobs of a deleted character.
    pub fn forget(&mut self, character: i64) {
        self.jobs.remove(&character);
    }

    /// The jobs of a character as the file keeps them (spec 45 §17): each job and its experience, in the order of the
    /// places, so that a restart gives the same places. Empty for a character with no job.
    pub fn saved(&self, character: i64) -> Vec<(u32, u64)> {
        let Some(known) = self.jobs.get(&character) else { return Vec::new() };
        let mut list: Vec<(u32, Job)> = known.iter().map(|(job, j)| (*job, *j)).collect();
        list.sort_by_key(|(_, j)| j.slot);
        list.into_iter().map(|(job, j)| (job, j.xp)).collect()
    }

    /// Gives a character the jobs of the file (spec 45 §17): each job is learned at level 1, then its experience is
    /// added, as the game does when it loads a character, so the level comes out of the table. Without the table the
    /// level stays 1 and the experience is kept.
    pub fn restore(&mut self, table: &GatherTable, character: i64, saved: &[(u32, u64)]) {
        for &(job, xp) in saved {
            self.learn(character, job, 1, 0);
            self.add_xp(table, character, job, xp);
        }
    }

    /// The job packets a character gets when it comes into the game (spec 45 §15): the skills (`JS`) of the jobs the
    /// list covers, the progress (`JX`) of every job, and the options (`JO`) of every job. Empty for a character with
    /// no job.
    pub fn login_packets(&self, table: &GatherTable, character: i64) -> Vec<ServerMessage> {
        let Some(known) = self.jobs.get(&character) else { return Vec::new() };
        let known: Vec<(u32, Job)> = known.iter().filter(|(_, j)| j.level > 0).map(|(job, j)| (*job, *j)).collect();
        if known.is_empty() {
            return Vec::new();
        }
        let skills: Vec<JobSkills> = known.iter().filter_map(|(job, j)| job_skill_list(*job, j.level)).collect();
        let mut out = Vec::new();
        if !skills.is_empty() {
            out.push(ServerMessage::JobSkills(skills));
        }
        out.push(ServerMessage::JobProgress(known.iter().map(|(job, j)| progress(table, *job, *j)).collect()));
        out.extend(known.iter().filter_map(|(job, _)| self.options_message(character, *job)));
        out
    }
}

/// Gives the jobs of every character of the file to the job book at the start (spec 45 §17).
pub fn restore_jobs<'a>(book: &mut JobBook, table: &GatherTable, characters: impl IntoIterator<Item = &'a Character>) {
    for character in characters {
        book.restore(table, character.id.0, &character.jobs);
    }
}

/// Everything the gathering keeps: the objects of the maps (with their queue) and the jobs of the characters.
#[derive(Debug, Default)]
pub struct Gathering {
    pub objects: MapObjects,
    pub jobs: JobBook,
    /// The sliding doors of the maps and the state of each one (spec 50 §7).
    pub doors: crate::doors::Doors,
    /// The fishings in progress, by map and cell: whether each one works, decided when it starts (spec 45 §14).
    fishing: HashMap<(u32, i32), bool>,
    /// The characters with a gathering in progress: a second one is refused until the first ends (spec 45 §13.4).
    busy: HashSet<i64>,
}

/// The read-only tables a gathering uses.
pub struct Env<'a> {
    pub table: &'a GatherTable,
    pub maps: &'a MapIndex,
    pub items: &'a ItemTable,
    pub inventories: &'a Inventories,
}

/// Who gathers: the character, its name (the bag is kept by name) and the map it is on.
pub struct Gatherer<'a> {
    pub character: i64,
    pub owner: &'a str,
    pub map: u32,
}

/// Puts the interactive cells of `map` in the object state, the first time the map is used.
fn ensure_loaded(g: &mut Gathering, maps: &MapIndex, map: u32) {
    if !g.objects.is_loaded(map) {
        g.objects.load(map, &maps.interactive_cells(map));
    }
}

/// The objects of `map` that are not ready, as the `GDF` packet of a character entering the map gives them (spec 45
/// §12.7). Empty when all of them are ready.
pub fn map_states(g: &mut Gathering, maps: &MapIndex, map: u32) -> Vec<InteractiveState> {
    ensure_loaded(g, maps, map);
    g.objects.not_ready(map).into_iter().map(|(cell, phase)| state(cell, phase)).collect()
}

fn state(cell: i32, phase: Phase) -> InteractiveState {
    InteractiveState { cell: CellId(cell as u16), state: phase.frame(), interactive: None }
}

/// A seed for one draw: the instant, the character and a salt per kind of draw, so the draws do not repeat each other.
fn seed(at: u64, character: i64, salt: u64) -> u64 {
    at ^ (character as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ salt
}

const QUANTITY_SALT: u64 = 0x51;
const RESPAWN_SALT: u64 = 0xA7;
/// The salts of the fishing draws: whether it works (at the start), and which item it gives (at the end).
const FISH_SALT: u64 = 0xF1;
const FISH_ITEM_SALT: u64 = 0x1F;

/// Whether the weapon in hand is a tool the skill accepts (spec 45 §2, step 4; spec 45 §14 for the rods). A skill with a
/// list of rods takes only those; otherwise the tool of its job. A job the tables do not list, with no rods, is refused.
fn tool_ok(env: &Env, who: &Gatherer, gs: &GatherSkill) -> bool {
    let job_tool = env.table.job_tool(gs.job);
    if job_tool.is_none() && gs.rods.is_empty() {
        return false;
    }
    let Some(rule) = gs.tool_rule(job_tool) else { return true };
    let weapon = env.inventories.of(who.owner).into_iter().find(|i| i.position == Some(slot::WEAPON));
    let (kind, id) = match weapon {
        Some(item) => (env.items.get(item.model).map(|m| m.kind), Some(item.model)),
        None => (None, None),
    };
    tool_matches(&rule, kind, id)
}

/// Whether the cell of `map` holds an interactive object that is ready to be used (spec 45 §12.2). The map is loaded the
/// first time it is asked for, as a gathering does.
pub fn is_ready_at(g: &mut Gathering, maps: &MapIndex, map: u32, cell: i32) -> bool {
    ensure_loaded(g, maps, map);
    g.objects.get(map, cell).is_some_and(|object| object.phase == Phase::Ready)
}

/// The hour of the day (0 to 23) of a server clock reading in milliseconds, in UTC (spec 45 §14, pending 1). It is the
/// hour a fishing uses for its chance.
pub fn server_hour(clock_ms: u64) -> u32 {
    server_hour_in(clock_ms, SERVER_UTC_OFFSET_HOURS)
}

/// The hour of the day at `offset` hours from UTC (the time zone of the server, spec 45 §11 pending 1).
pub fn server_hour_in(clock_ms: u64, offset: i32) -> u32 {
    let hours = (clock_ms / 3_600_000) as i64 + i64::from(offset);
    hours.rem_euclid(24) as u32
}

/// The time zone the hours of the fishing luck follow, in hours from UTC: the game reads the clock of the machine, so
/// the zone is the one of the host. Ours is UTC until the author names another.
pub const SERVER_UTC_OFFSET_HOURS: i32 = 0;

/// Starts a gathering of the object of `cell` with `skill` (`GA500`). Returns the packets for everyone on the map, in
/// order: the object goes to locked, then the actor's action. None (nothing is sent) when any check fails: the place
/// of the skill, the level, the tool, or the object not ready. `hour` is the hour of the server clock, which only a
/// fishing uses (its chance) and a gathering ignores.
pub fn start(
    g: &mut Gathering,
    env: &Env,
    who: &Gatherer,
    cell: i32,
    skill: u32,
    now: u64,
    hour: u32,
) -> Option<Vec<ServerMessage>> {
    ensure_loaded(g, env.maps, who.map);
    if g.busy.contains(&who.character) {
        return None;
    }
    let object = g.objects.get(who.map, cell)?;
    let animation = env.table.animation(object.graphic)?;
    let gs = env.table.skill(skill, animation.object)?;
    let (job, min_level) = (gs.job, gs.min_level);
    let level = g.jobs.level(who.character, job);
    if !meets_level(level, min_level) || !tool_ok(env, who, gs) || object.phase != Phase::Ready {
        return None;
    }
    let (duration, works) = match gs.kind {
        SkillKind::Gather => (gather_time_ms(level, min_level)?, None),
        kind => {
            let attempt = fish_start(kind, level, min_level, hour, seed(now, who.character, FISH_SALT))?;
            (attempt.duration_ms, Some(attempt.success))
        }
    };
    if let Some(works) = works {
        g.fishing.insert((who.map, cell), works);
    }
    g.busy.insert(who.character);
    g.objects.set_phase(who.map, cell, Phase::Locked);
    g.objects.timers.schedule(
        now + duration,
        Event::Harvest {
            map: who.map,
            cell,
            character: who.character,
            owner: who.owner.to_owned(),
            skill,
            object: animation.object,
        },
    );
    Some(vec![
        ServerMessage::MapObjects(vec![state(cell, Phase::Locked)]),
        ServerMessage::GameAction {
            action: Some(0),
            kind: ACTION_SKILL_USE,
            fields: vec![who.character.to_string(), format!("{cell},{duration}")],
        },
    ])
}

/// Sends the phase of a cell to everyone on the map.
fn show(presence: &Presence, map: u32, cell: i32, phase: Phase) {
    presence.send_to_map(map, None, ServerMessage::MapObjects(vec![state(cell, phase)]));
}

/// Brings the due changes of the objects, in order, up to `now`: each one is applied at its own instant, and what it
/// schedules in turn is applied too when it is due by `now`. Packets go to the players of the maps (the objects) and to
/// the character (its reward, its experience and its sheet); the reward goes to the bag of the character.
pub fn tick(
    now: u64,
    table: &GatherTable,
    g: &mut Gathering,
    inventories: &mut Inventories,
    presence: &Presence,
    sheet: Sheet,
) {
    loop {
        let due = g.objects.timers.due_entries(now);
        if due.is_empty() {
            break;
        }
        for (at, event) in due {
            apply(at, event, table, g, inventories, presence, sheet);
        }
    }
}

fn apply(
    at: u64,
    event: Event,
    table: &GatherTable,
    g: &mut Gathering,
    inventories: &mut Inventories,
    presence: &Presence,
    sheet: Sheet,
) {
    match event {
        Event::Frame { map, cell, from, to } => {
            if g.objects.set_phase_from(map, cell, from, to) {
                show(presence, map, cell, to);
            }
        }
        Event::Respawn { map, cell } => {
            if !g.objects.set_phase_from(map, cell, Phase::NotReady, Phase::Readying) {
                return;
            }
            show(presence, map, cell, Phase::Readying);
            let graphic = g.objects.get(map, cell).map(|o| o.graphic);
            if let Some(animation) = graphic.and_then(|gr| table.animation(gr)) {
                g.objects.timers.schedule(
                    at + animation.readying_ms,
                    Event::Frame { map, cell, from: Phase::Readying, to: Phase::Ready },
                );
            }
        }
        Event::Harvest { map, cell, character, owner, skill, object } => {
            harvest(at, map, cell, character, &owner, skill, object, table, g, inventories, presence, sheet);
        }
    }
}

/// The end of the gathering: the reward (item, then experience), the object in use, and its two later changes (not
/// ready after the animation, the respawn after the drawn time).
#[allow(clippy::too_many_arguments)]
fn harvest(
    at: u64,
    map: u32,
    cell: i32,
    character: i64,
    owner: &str,
    skill: u32,
    object: u32,
    table: &GatherTable,
    g: &mut Gathering,
    inventories: &mut Inventories,
    presence: &Presence,
    sheet: Sheet,
) {
    g.busy.remove(&character);
    let (Some(gs), Some(graphic)) = (table.skill(skill, object), g.objects.get(map, cell).map(|o| o.graphic)) else {
        return;
    };
    let level = g.jobs.level(character, gs.job);
    // a gathering gives its item at each end; a fishing gives one only when it worked (spec 45 §14)
    let works = g.fishing.remove(&(map, cell)).unwrap_or(false);
    let catch = match gs.kind {
        SkillKind::Gather => {
            gather_quantity(level, gs.min_level, seed(at, character, QUANTITY_SALT)).map(|q| (gs.item, q, gs.xp))
        }
        _ => fish_catch(gs, level, works, seed(at, character, FISH_ITEM_SALT), seed(at, character, QUANTITY_SALT))
            .map(|c| (c.item, c.quantity, c.xp)),
    };
    if let Some((item, quantity, xp)) = catch {
        reward(character, owner, item, quantity as u32, inventories, presence, sheet);
        if xp > 0 {
            if let Some(gain) = g.jobs.add_xp(table, character, gs.job, xp) {
                // the order of the game (spec 45 §13.2, §15): the job skills, the level, the sheet, the options, then
                // the progress
                if gain.levelled {
                    if let Some(skills) = job_skills_message(gs.job, gain.progress.level) {
                        presence.send_to_player(CharacterId(character), skills);
                    }
                    let up = ServerMessage::JobLevelUp { job: gs.job, level: gain.progress.level };
                    presence.send_to_player(CharacterId(character), up);
                    for message in sheet(character, true, inventories) {
                        presence.send_to_player(CharacterId(character), message);
                    }
                    if let Some(options) = g.jobs.options_message(character, gs.job) {
                        presence.send_to_player(CharacterId(character), options);
                    }
                }
                presence.send_to_player(CharacterId(character), ServerMessage::JobProgress(vec![gain.progress]));
            }
        }
    }
    g.objects.set_phase(map, cell, Phase::InUse);
    show(presence, map, cell, Phase::InUse);
    let Some(animation) = table.animation(graphic) else { return };
    g.objects
        .timers
        .schedule(at + animation.in_use_ms, Event::Frame { map, cell, from: Phase::InUse, to: Phase::NotReady });
    let respawn = respawn_in(gs.respawn_min, gs.respawn_max, seed(at, character, RESPAWN_SALT));
    g.objects.timers.schedule(at + respawn, Event::Respawn { map, cell });
}

/// The item of a gathering goes to the bag, then the character is told (spec 45 §13.1): the stack (`OQ`) or the new
/// object (`OAKO`), then the pods of a stack (`Ow`), the notice of the item (`Im021`) and the quantity (`IQ`). The bag
/// takes everything: the game has no weight or slot check here (spec 45 §13.5).
fn reward(
    character: i64,
    owner: &str,
    model: u32,
    quantity: u32,
    inventories: &mut Inventories,
    presence: &Presence,
    sheet: Sheet,
) {
    let stacks =
        inventories.of(owner).into_iter().any(|i| i.model == model && i.position.is_none() && i.effects.is_empty());
    let id = inventories.add(owner, model, quantity, "");
    let mut sent = Vec::new();
    if stacks {
        let total = inventories.of(owner).into_iter().find(|i| i.id == id).map_or(0, |i| i.quantity);
        sent.push(ServerMessage::ItemQuantity { id, quantity: total });
        sent.extend(sheet(character, false, inventories));
    } else if let Some(item) = inventories.of(owner).into_iter().find(|i| i.id == id) {
        sent.push(ServerMessage::ItemsAdded(vec![item]));
    }
    sent.push(ServerMessage::Info { code: "021".to_owned(), params: Some(format!("{quantity}~{model}")) });
    sent.push(ServerMessage::QuantityGained { actor: character, quantity });
    for message in sent {
        presence.send_to_player(CharacterId(character), message);
    }
}

/// How an entry of a job's list gives its numbers (spec 45 §15).
#[derive(Clone, Copy)]
enum Rule {
    /// A gathering: the quantity goes from the minimum (1, or 6 at the top level) to the constant plus `level / 5`.
    Gather(i64),
    /// A fishing: a fixed quantity range.
    Fish(i64, i64),
    /// A crafting: the places and the chance follow the level.
    Craft,
    /// A crafting with a fixed place count and chance.
    CraftFixed(i64, i64),
    /// A magic workshop: three places and the level as the chance (spec 48 §8).
    Magic,
}

/// One entry of the list of a job: the skill, the level it appears above (0: from the first level), and its rule.
#[derive(Clone, Copy)]
struct Listed {
    skill: u32,
    above: u32,
    rule: Rule,
}

const fn listed(skill: u32, above: u32, rule: Rule) -> Listed {
    Listed { skill, above, rule }
}

use Rule::{Craft, CraftFixed, Fish, Gather, Magic};

const WOODCUTTER: &[Listed] = &[
    listed(158, 99, Gather(-18)),
    listed(35, 89, Gather(-16)),
    listed(38, 79, Gather(-14)),
    listed(155, 79, Gather(-14)),
    listed(174, 74, Gather(-13)),
    listed(34, 69, Gather(-12)),
    listed(41, 59, Gather(-10)),
    listed(33, 49, Gather(-8)),
    listed(154, 49, Gather(-8)),
    listed(37, 39, Gather(-6)),
    listed(139, 34, Gather(-5)),
    listed(141, 34, Gather(-5)),
    listed(10, 29, Gather(-4)),
    listed(40, 19, Gather(-2)),
    listed(39, 9, Gather(0)),
    listed(6, 0, Gather(2)),
    listed(101, 0, Craft),
];

const MINER: &[Listed] = &[
    listed(161, 99, Gather(-18)),
    listed(30, 79, Gather(-14)),
    listed(31, 69, Gather(-12)),
    listed(29, 59, Gather(-10)),
    listed(55, 49, Gather(-8)),
    listed(162, 49, Gather(-8)),
    listed(56, 39, Gather(-6)),
    listed(28, 29, Gather(-4)),
    listed(26, 19, Gather(-2)),
    listed(25, 9, Gather(0)),
    listed(24, 0, Gather(2)),
    listed(32, 0, Craft),
    listed(48, 0, Craft),
];

const ALCHEMIST: &[Listed] = &[
    listed(160, 49, Gather(-8)),
    listed(74, 49, Gather(-8)),
    listed(73, 39, Gather(-6)),
    listed(72, 29, Gather(-4)),
    listed(71, 19, Gather(-2)),
    listed(69, 9, Gather(0)),
    listed(68, 0, Gather(2)),
    listed(23, 0, Craft),
];

const FARMER: &[Listed] = &[
    listed(54, 69, Gather(-12)),
    listed(58, 59, Gather(-10)),
    listed(159, 49, Gather(-8)),
    listed(52, 49, Gather(-8)),
    listed(50, 39, Gather(-6)),
    listed(46, 29, Gather(-4)),
    listed(57, 19, Gather(-2)),
    listed(53, 9, Gather(0)),
    listed(45, 0, Gather(2)),
    listed(47, 0, Craft),
    listed(122, 0, CraftFixed(1, 100)),
];

const FISHER: &[Listed] = &[
    listed(131, 74, Fish(0, 1)),
    listed(127, 69, Fish(0, 1)),
    listed(130, 49, Fish(0, 1)),
    listed(126, 39, Fish(0, 1)),
    listed(129, 19, Fish(0, 1)),
    listed(125, 9, Fish(0, 1)),
    listed(140, 0, Fish(0, 1)),
    listed(136, 0, Fish(1, 1)),
    listed(124, 0, Fish(0, 1)),
    listed(128, 0, Fish(0, 1)),
    listed(133, 0, Craft),
];

/// The shoemaker teaches by the NPC of Astrub (map 7616): two creation skills, boots (13) and belt (14), both on the work table.
const SHOEMAKER: &[Listed] = &[listed(14, 0, Craft), listed(13, 0, Craft)];

/// The list of a job the packets cover (spec 45 §15): woodcutter, miner, alchemist, farmer and fisher. None for the others.
const fn magic(skill: u32) -> [Listed; 1] {
    [listed(skill, 0, Magic)]
}

const DAGGER_MAGE: &[Listed] = &magic(1);
const SWORD_MAGE: &[Listed] = &magic(113);
const HAMMER_MAGE: &[Listed] = &magic(116);
const SHOVEL_MAGE: &[Listed] = &magic(117);
const AXE_MAGE: &[Listed] = &magic(115);
const BOW_MAGE: &[Listed] = &magic(118);
const WAND_MAGE: &[Listed] = &magic(119);
const STAFF_MAGE: &[Listed] = &magic(120);
const ROPE_MAGE: &[Listed] = &[listed(163, 0, Magic), listed(164, 0, Magic)];
const JEWEL_MAGE: &[Listed] = &[listed(169, 0, Magic), listed(168, 0, Magic)];
const COSTUME_MAGE: &[Listed] = &[listed(165, 0, Magic), listed(166, 0, Magic), listed(167, 0, Magic)];

fn list_of(job: u32) -> Option<&'static [Listed]> {
    match job {
        2 => Some(WOODCUTTER),
        15 => Some(SHOEMAKER),
        24 => Some(MINER),
        26 => Some(ALCHEMIST),
        28 => Some(FARMER),
        36 => Some(FISHER),
        43 => Some(DAGGER_MAGE),
        44 => Some(SWORD_MAGE),
        45 => Some(HAMMER_MAGE),
        46 => Some(SHOVEL_MAGE),
        47 => Some(AXE_MAGE),
        48 => Some(BOW_MAGE),
        49 => Some(WAND_MAGE),
        50 => Some(STAFF_MAGE),
        62 => Some(ROPE_MAGE),
        63 => Some(JEWEL_MAGE),
        64 => Some(COSTUME_MAGE),
        _ => None,
    }
}

/// The numbers of one entry at `level`, as the `JS` packet gives them: `[a, b, c, d]`. A gathering or a fishing gives
/// the least, the most, 0 and the time; a crafting gives the places, 0, 0 and the chance.
fn params(rule: Rule, level: u32) -> [i64; 4] {
    let lvl = i64::from(level);
    let time = 12_000 - 100 * lvl;
    let bonus = if level == 100 { 5 } else { 0 };
    match rule {
        Gather(constant) => [1 + bonus, constant + lvl / 5, 0, time],
        Fish(least, most) => [least, most, 0, time],
        Craft => {
            let places = if level < 10 {
                2
            } else if level == 100 {
                9
            } else {
                lvl / 20 + 3
            };
            let chance = if level == 100 {
                99
            } else if level < 10 {
                50
            } else {
                54 + (lvl / 10 - 1) * 5
            };
            [places, 0, 0, chance]
        }
        CraftFixed(places, chance) => [places, 0, 0, chance],
        Magic => [3, 0, 0, lvl],
    }
}

/// The skills of a job at `level` (spec 45 §15), in the order of the list. None for a job the list does not cover, and
/// for level 0 (a job the character does not know).
pub fn job_skill_list(job: u32, level: u32) -> Option<JobSkills> {
    if level == 0 {
        return None;
    }
    let list = list_of(job)?;
    let skills = list
        .iter()
        .filter(|e| level > e.above)
        .map(|e| JobSkill { skill: e.skill, params: params(e.rule, level) })
        .collect();
    Some(JobSkills { job, skills })
}

/// The `JS` packet of one job at a level after it went up, when the list covers the job.
fn job_skills_message(job: u32, level: u32) -> Option<ServerMessage> {
    job_skill_list(job, level).map(|skills| ServerMessage::JobSkills(vec![skills]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> GatherTable {
        GatherTable::parse(
            "6:2:1:0:303:10:6000:10000\n",
            "2:type:19\n",
            "7500:1:633:1000\n",
            "1:0\n2:100\n3:300\n4:600\n",
        )
        .unwrap()
    }

    #[test]
    fn a_job_levels_up_at_each_threshold_of_the_table_and_stops_at_its_end() {
        let t = table();
        let mut book = JobBook::default();
        book.learn(1, 2, 1, 0);
        let gain = book.add_xp(&t, 1, 2, 99).unwrap();
        assert!(!gain.levelled);
        assert_eq!(gain.progress.experience, (0, 99, 100));
        let gain = book.add_xp(&t, 1, 2, 1).unwrap();
        assert!(gain.levelled, "100 reaches level 2");
        assert_eq!(gain.progress.level, 2);
        assert_eq!(gain.progress.experience, (100, 100, 300));
        let gain = book.add_xp(&t, 1, 2, 100_000).unwrap();
        assert_eq!(gain.progress.level, 4, "the table ends at level 4");
        assert_eq!(gain.progress.experience, (600, 100_100, 600), "no ceiling past the end of the table");
        assert_eq!(book.level(1, 2), 4);
    }

    #[test]
    fn a_job_at_the_top_level_takes_no_experience_but_still_reports_its_progress() {
        let t = table();
        let mut book = JobBook::default();
        book.learn(1, 2, MAX_JOB_LEVEL, 500);
        let gain = book.add_xp(&t, 1, 2, 50).unwrap();
        assert!(!gain.levelled);
        assert_eq!(gain.progress.level, MAX_JOB_LEVEL);
        assert_eq!(gain.progress.experience.1, 500, "the game leaves the experience as it was (spec 45 §13.2)");
    }

    #[test]
    fn a_job_the_character_does_not_know_gets_no_experience() {
        let t = table();
        let mut book = JobBook::default();
        assert_eq!(book.level(1, 2), 0);
        assert!(book.add_xp(&t, 1, 2, 10).is_none());
        book.learn(1, 2, 0, 0);
        assert!(book.add_xp(&t, 1, 2, 10).is_none(), "level 0 is not known");
    }

    #[test]
    fn the_hour_of_the_server_clock_is_the_hour_of_the_day() {
        assert_eq!(server_hour(0), 0);
        assert_eq!(server_hour(12 * 3_600_000 + 5), 12);
        assert_eq!(server_hour(25 * 3_600_000), 1, "the day wraps");
    }

    #[test]
    fn a_new_job_takes_the_lowest_free_place_of_its_group() {
        let mut book = JobBook::default();
        book.learn(1, 2, 1, 0);
        book.learn(1, 36, 1, 0);
        assert_eq!(book.options_message(1, 2), Some(ServerMessage::JobOptions { position: 0, options: 0, slots: 0 }));
        assert_eq!(book.options_message(1, 36), Some(ServerMessage::JobOptions { position: 1, options: 0, slots: 0 }));
        book.learn(1, 44, 1, 0);
        assert_eq!(book.options_message(1, 44), Some(ServerMessage::JobOptions { position: 3, options: 0, slots: 0 }));
        book.learn(1, 36, 5, 9);
        assert_eq!(book.options_message(1, 36), Some(ServerMessage::JobOptions { position: 1, options: 0, slots: 0 }));
        assert_eq!(book.options_message(1, 99), None, "a job the character does not know");
    }

    #[test]
    fn the_skill_list_of_a_job_follows_the_level_and_its_numbers_are_the_games() {
        // the woodcutter at level 1: the gathering from the first level, and the crafting of the places and chance
        let at_one = job_skill_list(2, 1).unwrap();
        assert_eq!(at_one.job, 2);
        assert_eq!(
            at_one.skills,
            vec![JobSkill { skill: 6, params: [1, 2, 0, 11_900] }, JobSkill { skill: 101, params: [2, 0, 0, 50] },]
        );
        // at level 100 the minimum is 6 (the top bonus) and the most is the constant plus 20
        let top = job_skill_list(2, 100).unwrap();
        assert_eq!(top.skills[0], JobSkill { skill: 158, params: [6, 2, 0, 2_000] });
        assert_eq!(top.skills.last(), Some(&JobSkill { skill: 101, params: [9, 0, 0, 99] }));
        // the miner at level 50: the entries from level 50 down, and the two crafts
        let miner: Vec<u32> = job_skill_list(24, 50).unwrap().skills.iter().map(|s| s.skill).collect();
        assert_eq!(miner, vec![55, 162, 56, 28, 26, 25, 24, 32, 48]);
        assert_eq!(job_skill_list(24, 0), None, "a job the character does not know has no list");
        assert_eq!(job_skill_list(7, 10), None, "a job the list does not cover");
        let shoemaker = job_skill_list(15, 1).unwrap();
        assert_eq!(
            shoemaker.skills.iter().map(|s| (s.skill, s.params)).collect::<Vec<_>>(),
            vec![(14, [2, 0, 0, 50]), (13, [2, 0, 0, 50])]
        );
    }

    #[test]
    fn the_fishing_list_gives_0_to_1_and_the_sure_fish_1_and_a_craft_at_the_end() {
        let at_thirty = job_skill_list(36, 30).unwrap();
        let ids: Vec<u32> = at_thirty.skills.iter().map(|s| s.skill).collect();
        assert_eq!(ids, vec![129, 125, 140, 136, 124, 128, 133], "from level 20 the sea fish, from level 10 the river");
        assert_eq!(at_thirty.skills[3], JobSkill { skill: 136, params: [1, 1, 0, 9_000] });
        assert_eq!(at_thirty.skills[0], JobSkill { skill: 129, params: [0, 1, 0, 9_000] });
        let top = job_skill_list(36, 100).unwrap();
        assert_eq!(top.skills.len(), 11, "every fish at the top level");
        assert_eq!(top.skills[0], JobSkill { skill: 131, params: [0, 1, 0, 2_000] });
        assert_eq!(top.skills[10], JobSkill { skill: 133, params: [9, 0, 0, 99] });
    }

    #[test]
    fn the_farmer_has_a_craft_with_one_place_and_a_sure_chance() {
        let farmer = job_skill_list(28, 1).unwrap();
        assert_eq!(farmer.skills.last(), Some(&JobSkill { skill: 122, params: [1, 0, 0, 100] }));
    }

    #[test]
    fn the_login_packets_are_the_skills_the_progress_and_the_options_of_the_known_jobs() {
        let t = table();
        let mut book = JobBook::default();
        assert!(book.login_packets(&t, 1).is_empty(), "a character with no job gets nothing");
        book.learn(1, 2, 1, 0);
        book.learn(1, 36, 30, 0);
        book.learn(1, 44, 0, 0);
        let packets = book.login_packets(&t, 1);
        let [ServerMessage::JobSkills(skills), ServerMessage::JobProgress(progress), ServerMessage::JobOptions { position: 0, .. }, ServerMessage::JobOptions { position: 1, .. }] =
            &packets[..]
        else {
            panic!("the skills, the progress, then the options of each known job (a level-0 job is not known)");
        };
        assert_eq!(skills.iter().map(|j| j.job).collect::<Vec<_>>(), vec![2, 36]);
        assert_eq!(progress.iter().map(|p| p.job).collect::<Vec<_>>(), vec![2, 36]);
    }
}
