//! Gathering on the server (spec 45 §12): the `GA500` action, its reward, the respawn of the object, and the tick that
//! moves the objects by themselves. The rules are the ones of `jobs` (spec 45 §3); the phases and their order are the
//! ones of §12.2 to §12.6. Nothing here reads the clock: the caller gives the instant of each call.
use crate::inventories::Inventories;
use crate::items::ItemTable;
use crate::jobs::{gather_quantity, gather_time_ms, meets_level, respawn_in, tool_matches, GatherTable};
use crate::maps::MapIndex;
use crate::objects::{Event, MapObjects, Phase};
use crate::presence::Presence;
use retro_protocol::ids::{CellId, CharacterId};
use retro_protocol::inventory::{slot, JobProgress};
use retro_protocol::map::{InteractiveState, ACTION_SKILL_USE};
use retro_protocol::ServerMessage;
use std::collections::{BTreeMap, HashMap};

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
        self.jobs.entry(character).or_default().insert(job, Job { level, xp });
    }

    /// The level of a job; 0 for a job the character does not know.
    pub fn level(&self, character: i64, job: u32) -> u32 {
        self.jobs.get(&character).and_then(|j| j.get(&job)).map_or(0, |j| j.level)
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
        let floor = table.job_xp(entry.level).unwrap_or(0);
        let ceiling = table.job_xp(entry.level + 1).unwrap_or(floor);
        Some(Gain {
            progress: JobProgress {
                job,
                level: entry.level,
                experience: (floor as i64, entry.xp as i64, ceiling as i64),
            },
            levelled: entry.level != before,
        })
    }
}

/// Everything the gathering keeps: the objects of the maps (with their queue) and the jobs of the characters.
#[derive(Debug, Default)]
pub struct Gathering {
    pub objects: MapObjects,
    pub jobs: JobBook,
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

/// Whether the weapon in hand is the tool of the job of the skill (spec 45 §2, step 4). A job without a tool rule, or a
/// job the tables do not list, is handled by the caller.
fn tool_ok(env: &Env, who: &Gatherer, job: u32) -> bool {
    let Some(tool) = env.table.job_tool(job) else { return false };
    let Some(rule) = tool.rule() else { return true };
    let weapon = env.inventories.of(who.owner).into_iter().find(|i| i.position == Some(slot::WEAPON));
    let (kind, id) = match weapon {
        Some(item) => (env.items.get(item.model).map(|m| m.kind), Some(item.model)),
        None => (None, None),
    };
    tool_matches(&rule, kind, id)
}

/// Starts a gathering of the object of `cell` with `skill` (`GA500`). Returns the packets for everyone on the map, in
/// order: the object goes to locked, then the actor's action. None (nothing is sent) when any check fails: the place
/// of the skill, the level, the tool, or the object not ready.
pub fn start(
    g: &mut Gathering,
    env: &Env,
    who: &Gatherer,
    cell: i32,
    skill: u32,
    now: u64,
) -> Option<Vec<ServerMessage>> {
    ensure_loaded(g, env.maps, who.map);
    let object = g.objects.get(who.map, cell)?;
    let animation = env.table.animation(object.graphic)?;
    let gs = env.table.skill(skill, animation.object)?;
    let (job, min_level) = (gs.job, gs.min_level);
    let level = g.jobs.level(who.character, job);
    if !meets_level(level, min_level) || !tool_ok(env, who, job) || object.phase != Phase::Ready {
        return None;
    }
    let duration = gather_time_ms(level, min_level)?;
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
    let (Some(gs), Some(graphic)) = (table.skill(skill, object), g.objects.get(map, cell).map(|o| o.graphic)) else {
        return;
    };
    let level = g.jobs.level(character, gs.job);
    if let Some(quantity) = gather_quantity(level, gs.min_level, seed(at, character, QUANTITY_SALT)) {
        let quantity = quantity as u32;
        reward(character, owner, gs.item, quantity, inventories, presence, sheet);
        if gs.xp > 0 {
            if let Some(gain) = g.jobs.add_xp(table, character, gs.job, gs.xp) {
                // the level-up packets come before the progress (spec 45 §13.2); the job list (`JS`) is pending
                if gain.levelled {
                    let up = ServerMessage::JobLevelUp { job: gs.job, level: gain.progress.level };
                    presence.send_to_player(CharacterId(character), up);
                    for message in sheet(character, true, inventories) {
                        presence.send_to_player(CharacterId(character), message);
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
}
