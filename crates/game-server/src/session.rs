//! State machine of one game connection. It takes one line and answers with typed messages; no sockets, so it is tested
//! with synthetic lines.
//!
//! Order the client follows: ticket (`AT`), regional version (`AV`), character list (`AL`), choice (`AS<id>`), game
//! creation (`GC1`: `GCK` and the map `GDM`), map content (`GI`: the character as an actor, then `GDK`), walks
//! (`GA001<path>`: `GA<action>;1;<actor>;<path>` or `GA;0`, then `GKK<action>` when the client has played it; spec 41
//! §4c). Creation (`AA`) and deletion (`AD`) change the list of the account (spec 41 §3b). The characters of the other
//! connections on the same map are told by entries (`GM|+`), walks (`GA`) and leavings (`GM|-`) (spec 41 §4d). A walk
//! that ends on an exit cell changes the map when the client finishes it: the answer is the new map (`GDM`), the
//! character leaves the old one, and enters the new one with the content request (`GI`) (spec 41 §4e). Other messages
//! are read and ignored.

use crate::characters::{Character, Characters};
use crate::crafting::{self, Crafting, Recipes};
use crate::dialogs::{Action, Dialogs};
use crate::energy;
use crate::experience::Levels;
use crate::fight::{self, Ending, Fight, Hero, Who};
use crate::fights::{FightId, Fights};
use crate::gather::{self, Env, Gatherer, Gathering, JobBook};
use crate::inventories::Inventories;
use crate::items::{Bonus, ItemTable};
use crate::jobs::{tool_matches, GatherTable};
use crate::maps::{Exit, MapIndex};
use crate::monsters::{group_id, Group, Monsters, GROUP_ID};
use crate::npcs::Npcs;
use crate::parties::{departure_messages, Refusal};
use crate::presence::{ConnId, Presence};
use crate::shops::Shops;
use crate::spells::Spells;
use crate::trades::{Player, Trade};
use retro_game::grid::Grid;
use retro_game::pathfinding::{check, PathCheck};
use retro_protocol::fight::HeroLine;
use retro_protocol::ids::{BreedId, CellId, CharacterId, Color, Gender, MapDate, MapId, MapKey, ServerId, SpriteId};
use retro_protocol::inventory::{
    slot, CarriedItem, CraftResult, PartyMember, ShopOffer, TradeItem, EXCHANGE_CRAFT, EXCHANGE_PLAYER,
};
use retro_protocol::map::{Actor, ActorChange, ChatMessage, LearnedSpell, Stats};
use retro_protocol::path::{encode_cell, MovePath};
use retro_protocol::server::{CharacterSummary, CreationRefusal, SelectedCharacter};
use retro_protocol::{ClientMessage, ClientPhase, ServerMessage};
use server_common::TicketStore;
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

/// Where each character stands after its last walk, by character id. Shared by the connections of the server, so a
/// character that comes back starts where it stopped. Kept in memory: the character file is read only.
pub type Places = Mutex<HashMap<CharacterId, (u32, i32)>>;

/// What the session reads from the server: the characters, the map index, the start place and the places.
pub struct World<'a> {
    /// Mutable: a creation or a deletion changes the list (its file).
    pub characters: &'a mut Characters,
    pub maps: &'a MapIndex,
    /// NPCs of the maps: the actors a character gets when it enters its map.
    pub npcs: &'a Npcs,
    /// Monster groups of the maps (what each one is, by generation): the actors a character gets when it enters its map.
    pub monsters: &'a Monsters,
    /// Seconds of the server clock (the respawn and the fights read it; tests give their own).
    pub now: u64,
    /// Dialogs with the NPCs: the first question of each model and the answers of each question.
    pub dialogs: &'a Dialogs,
    /// Items each NPC model sells (prices come from the item table).
    pub shops: &'a Shops,
    /// Spell tables and the starting spells of the classes.
    pub spells: &'a Spells,
    /// Experience each level needs (empty without a table: the level then stays).
    pub levels: &'a Levels,
    /// Map and cell of a character whose line has no place.
    pub start: (u32, i32),
    pub places: &'a Places,
    /// Who is in the game and on which map; the others on the map of a character hear its entry, walks and leaving.
    pub presence: &'a mut Presence,
    /// Item models (equipment positions and levels); empty without a file.
    pub items: &'a ItemTable,
    /// Objects the characters carry; written to their file when they change.
    pub inventories: &'a mut Inventories,
    /// The fights in progress, by id: the session of a character names the one it is in.
    pub fights: &'a mut Fights,
    /// Gathering: the objects of the maps, their queue, and the jobs of the characters (spec 45 §12).
    pub gathering: &'a mut Gathering,
    /// The gathering tables (empty without a directory).
    pub gather: &'a GatherTable,
    /// The recipes of the workshops (spec 46 §10); empty without a file.
    pub recipes: &'a Recipes,
    /// Milliseconds of the server clock: the gathering counts them (tests give their own).
    pub clock_ms: u64,
}

/// The groups of `map` that are on it now: each one in the generation the presence has for it, left out while it is in a
/// fight or gone.
fn visible_groups(world: &World, map: u32) -> Vec<Group> {
    (0..world.monsters.count(map))
        .filter(|k| !world.presence.group_hidden(map, group_id(*k)))
        .filter_map(|k| {
            let generation = world.presence.group_generation(map, group_id(k));
            world.monsters.group(map, k, generation, world.maps, world.npcs)
        })
        .collect()
}

/// The clock of the fights, at `now_ms` (spec 41 §7 and §11): the turn of a fighter whose player is away counts one off when
/// it starts; when the count is at zero the fighter leaves the fight, and when its time is up its turn passes by itself.
/// The messages go to the characters of each fight, and a fight that ends this way gets its end (spec 41 §13).
pub fn away_ticks(now_ms: u64, world: &mut World) {
    for id in world.fights.ids() {
        let Some(fight) = world.fights.get_mut(id) else {
            continue;
        };
        let tick = fight.away_clock(now_ms);
        let mut messages = tick.messages;
        if tick.gone || tick.due {
            if let Some(grid) = world.maps.grid(fight.map) {
                if tick.gone {
                    messages.extend(fight.leave_away(&grid, &world.spells.table));
                } else {
                    messages.extend(fight.pass_away(&grid, &world.spells.table));
                }
            }
        }
        for &hero in &fight.heroes {
            for message in &messages {
                world.presence.send_to_character(hero, message.clone());
            }
        }
        end_without_action(world, id);
    }
}

/// The clock of the fights for the characters who are connected, at `now_ms` (spec 41 §18 and §19): it marks the turn of
/// the fighter who plays, starts a fight whose placement time is up, and passes a turn whose time is up. The messages go
/// to the characters of the fight; a fight that ends this way gets its end (spec 41 §13). Runs after `away_ticks`.
pub fn connected_ticks(now_ms: u64, world: &mut World) {
    for id in world.fights.ids() {
        let Some(fight) = world.fights.get_mut(id) else {
            continue;
        };
        let messages = if fight.placement_over(now_ms) {
            fight.start_on_time()
        } else if fight.turn_over(now_ms) {
            match world.maps.grid(fight.map) {
                Some(grid) => fight.pass_on_time(&grid, &world.spells.table),
                None => Vec::new(),
            }
        } else {
            Vec::new()
        };
        // the turn that is now in play (a new one after a pass, or the first one) starts at `now_ms`
        fight.mark_clock(now_ms);
        for &hero in &fight.heroes {
            for message in &messages {
                world.presence.send_to_character(hero, message.clone());
            }
        }
        end_without_action(world, id);
    }
}

/// The end of `fight`, already out of the registry (spec 41 §4n to §4r, §13): every character of it gets its share of the
/// win (experience, kamas, its drops), its level-ups and its entry of `GE` (the same message for all, its header names the
/// one it is for), and the map it goes back to. A won fight takes its group off the map until it respawns; a lost one
/// puts the same group back. Returns the packets of each character, the characters of the fight in order. Sending them
/// (and leaving the fight) is up to the caller.
fn conclude(world: &mut World, fight: Fight) -> Vec<(i64, Vec<ServerMessage>)> {
    let level_of = |world: &World, hero: i64| world.characters.get(CharacterId(hero)).map_or(1, |c| c.level);
    let winners: Vec<(i64, u32)> = fight.heroes.iter().map(|&h| (h, level_of(world, h))).collect();
    let gains = fight.gains(&winners);
    let mut endings = Vec::new();
    let mut after: Vec<(i64, Option<ServerMessage>, Vec<ServerMessage>)> = Vec::new();
    let lost = fight.outcome() == Some(1);
    // the losers with energy left go back to their save point (spec 41 §22)
    let mut returns: HashMap<i64, (u32, i32)> = HashMap::new();
    // the characters the loss kills by energy (spec 41 §23)
    let mut deaths: Vec<i64> = Vec::new();
    for (&hero, gain) in fight.heroes.iter().zip(gains) {
        let me = CharacterId(hero);
        // a lost fight takes energy from each character of it, and so does the character who left it dead (spec 41 §15);
        // a loser who keeps some energy is left with one point of life
        let mut loss_message = None;
        let mut life_left = None;
        if lost || fight.has_left(hero) {
            let loss = energy::loss(level_of(world, hero));
            let before = world.characters.get(me).map_or(energy::MAX_ENERGY, |c| c.energy);
            let left = energy::after_loss(before, loss);
            world.characters.set_energy(me, left);
            loss_message = Some(ServerMessage::Info { code: "034".to_owned(), params: Some(loss.to_string()) });
            if left > 0 {
                life_left = Some(1);
            }
            if left == energy::DEAD {
                deaths.push(hero);
            }
            if lost && left > 0 {
                let start = world.start;
                if let Some(place) = world.characters.save_point_or(me, start).filter(|p| world.maps.get(p.0).is_some())
                {
                    returns.insert(hero, place);
                }
            }
        }
        // the items of the fight go to the bag of its character, and its entry lists them (`model~quantity`)
        let mut won = Vec::new();
        if let Some(owner) = world.characters.get(me).map(|c| c.name.clone()) {
            for (model, quantity) in fight.items_for(hero) {
                let Some(effects) = world.items.get(model).map(|m| m.effects.clone()) else {
                    continue;
                };
                world.inventories.add(&owner, model, quantity, &effects);
                won.push((model, quantity));
            }
        }
        let life = life_left.unwrap_or_else(|| fight.hero_life(hero).max(1));
        let progress = world.characters.progress(me, life, gain.xp, gain.kamas, world.levels);
        // the entry shows the experience bar after the gain, at the level the character has now
        let who = world.characters.get(me).map_or_else(
            || Who { name: String::new(), figure: 0, level: 1, xp_min: 0, xp: 0, xp_max: 0 },
            |c| {
                let xp = c.xp.unwrap_or_else(|| world.levels.floor_xp(c.level));
                Who {
                    name: c.name.clone(),
                    figure: figure(c).0,
                    level: c.level,
                    xp_min: world.levels.floor_xp(c.level),
                    xp,
                    xp_max: world.levels.floor_xp(c.level + 1).max(xp),
                }
            },
        );
        let mut own = Vec::new();
        if let Some((before, after_level)) = progress {
            own.extend((before + 1..=after_level).map(ServerMessage::LevelUp));
            if let Some(c) = world.characters.get(me) {
                own.push(ServerMessage::Stats(sheet(c, &worn_bonus(c, world.inventories))));
            }
        }
        after.push((hero, loss_message, own));
        endings.push(Ending { hero, gain, who, items: won });
    }
    if endings.iter().any(|e| !e.items.is_empty()) {
        if let Err(message) = world.inventories.save() {
            eprintln!("game-server: {message}");
        }
    }
    if let Some(group) = fight.group {
        let map = fight.map;
        if fight.outcome() == Some(0) {
            let generation = world.presence.group_generation(map, group);
            // A fixed group with no time never comes back: its wait ends after the end of time (spec 41 §21).
            let delay = world.monsters.respawn_wait(map, group, generation).unwrap_or(u64::MAX - world.now);
            world.presence.group_won(map, group, world.now, delay);
        } else if let Some(back) = world.monsters.group(
            map,
            (GROUP_ID - group) as usize,
            world.presence.group_generation(map, group),
            world.maps,
            world.npcs,
        ) {
            world.presence.group_lost(map, group, back.actor);
        }
    }
    // every character goes back to its cell of the map (the place is kept in memory and in the file)
    let map = fight.map;
    {
        let mut places = world.places.lock().unwrap_or_else(|p| p.into_inner());
        for &hero in &fight.heroes {
            let place = returns.get(&hero).copied().unwrap_or((map, fight.cell_of(hero)));
            places.insert(CharacterId(hero), place);
        }
    }
    // a loser that goes back leaves the map of the fight: the others there are told, and it enters the other map
    for &hero in returns.keys() {
        world.presence.leave_fighter(hero);
    }
    if let Err(error) = world.characters.save_places(world.places, &world.gathering.jobs) {
        eprintln!("game-server: the character file was not written: {error}");
    }
    let mut out = Vec::new();
    for (hero, loss_message, own) in after {
        // the map of the packets: the save point of a loser that goes back, else the map of the fight
        let arrival = returns.get(&hero).map_or(map, |place| place.0);
        let map_data = world.maps.get(arrival).map(|entry| ServerMessage::MapData {
            map: MapId(arrival),
            data: MapDate(entry.date.clone()),
            key: MapKey(entry.key.clone()),
        });
        let mut theirs: Vec<ServerMessage> = loss_message.into_iter().collect();
        theirs.push(fight.end_for(hero, &endings));
        if deaths.contains(&hero) {
            theirs.extend(death_messages(world, hero, map, fight.cell_of(hero)));
        }
        theirs.extend(own);
        theirs.extend(map_data.clone());
        out.push((hero, theirs));
    }
    out
}

/// The fight `id` is over after a move that no character asked for (a disconnect, the clock; spec 41 §13): it leaves the
/// registry, and each character of it that is connected gets its end, as after an action. Nothing while it goes on.
fn end_without_action(world: &mut World, id: FightId) {
    if !world.fights.get(id).is_some_and(|f| f.outcome().is_some()) {
        return;
    }
    let Some(fight) = world.fights.remove(id) else {
        return;
    };
    for (hero, messages) in conclude(world, fight) {
        for message in messages {
            world.presence.send_to_character(hero, message);
        }
        world.presence.leave_fight(hero);
    }
}

/// Groups whose respawn time came (by `now`): they come back in their next composition, and the players on their map
/// are told (`GM|+`). Returns them (map, group id). Called by the server's clock.
pub fn respawn_groups(
    now: u64,
    monsters: &Monsters,
    maps: &MapIndex,
    npcs: &Npcs,
    presence: &mut Presence,
) -> Vec<(u32, i64)> {
    let due = presence.respawn_due(now);
    for &(map, group) in &due {
        let generation = presence.group_generation(map, group);
        if let Some(g) = monsters.group(map, (GROUP_ID - group) as usize, generation, maps, npcs) {
            presence.announce_group(map, g.actor);
        }
    }
    due
}

/// Direction the character looks at when it enters (south-east, the client's default).
const ENTRY_DIRECTION: u8 = 1;

/// Longest chat text the server passes on, in characters. A longer one is cut to this (our rule, spec 41 §4f).
const MAX_CHAT_CHARS: usize = 200;

/// The chat text as the server passes it on: `None` when it is empty (nothing is said), else cut to `MAX_CHAT_CHARS`.
fn chat_text(text: &str) -> Option<String> {
    if text.trim().is_empty() {
        return None;
    }
    Some(text.chars().take(MAX_CHAT_CHARS).collect())
}

/// `DQ` of a question of the dialog table: its parameters and the answers it offers. None for a question not in the table.
/// Writes the objects and the characters after a purchase or a sale; a write that fails is printed, the answer stays.
fn save_shop(world: &World) {
    if let Err(message) = world.inventories.save() {
        eprintln!("game-server: {message}");
    }
    if let Err(error) = world.characters.save_places(world.places, &world.gathering.jobs) {
        eprintln!("game-server: {error}");
    }
}

/// The ready marks a change took back, one message per side that was ready (`EK0<character>`), to both sides.
fn unready_messages(ready: &[bool], players: &[Player; 2]) -> Vec<ServerMessage> {
    ready
        .iter()
        .zip(players.iter())
        .filter(|(was, _)| **was)
        .map(|(_, p)| ServerMessage::TradeReady { ready: false, player: p.character.0 })
        .collect()
}

/// Sends `theirs` to the other connection of a trade and returns `mine` as the reply of this one.
fn route(mine: Vec<ServerMessage>, other: ConnId, theirs: Vec<ServerMessage>, world: &World) -> Reply {
    for message in theirs {
        world.presence.send_to(other, message);
    }
    Reply { messages: mine, close: false }
}

fn question_message(dialogs: &Dialogs, question: u32) -> Option<ServerMessage> {
    let q = dialogs.question(question)?;
    Some(ServerMessage::DialogQuestion { question, params: q.params.clone(), answers: q.answers.clone() })
}

/// The jobs an NPC answer can teach (spec 45 §16.1): the common ones, and the magic ones with the common job each needs.
const COMMON_JOBS: [u32; 22] = [2, 11, 13, 14, 15, 16, 17, 18, 19, 20, 24, 25, 26, 27, 28, 31, 36, 41, 56, 58, 60, 65];
const MAGIC_JOBS: [(u32, u32); 11] =
    [(43, 17), (44, 11), (45, 14), (46, 20), (47, 31), (48, 13), (49, 19), (50, 18), (62, 15), (63, 16), (64, 27)];
const MAX_COMMON_JOBS: usize = 3;
const MAX_MAGIC_JOBS: usize = 3;
/// Every job the character knows must be at this level before a new one is learned (spec 45 §16.2).
const MIN_LEVEL_FOR_NEW_JOB: u32 = 30;
/// The common job a magic job needs must be at this level (spec 45 §16.2).
const MIN_LEVEL_FOR_MAGIC_JOB: u32 = 65;

/// Why a character cannot learn a job from an answer (spec 45 §16.2), in the order the game checks them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum JobRefusal {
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
fn job_refusal(jobs: &JobBook, character: i64, job: u32) -> Option<JobRefusal> {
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

/// Whether the weapon in hand is the tool of `job` (the same check the gathering makes).
fn job_tool_in_hand(world: &World, owner: &str, job: u32) -> bool {
    let Some(rule) = world.gather.job_tool(job).and_then(|tool| tool.rule()) else {
        return false;
    };
    let Some(weapon) = world.inventories.of(owner).into_iter().find(|i| i.position == Some(slot::WEAPON)) else {
        return false;
    };
    let kind = world.items.get(weapon.model).map(|m| m.kind);
    tool_matches(&rule, kind, Some(weapon.model))
}

/// A message with a code and, optionally, its parameters (`Im<code>;<params>`).
fn im_message(code: &str, params: Option<String>) -> ServerMessage {
    ServerMessage::Info { code: code.to_owned(), params }
}

/// A walk asked and not yet acknowledged by `GKK`: action number, end cell, direction at the end.
type Pending = (u32, i32, u8);

/// What to send after one line, and whether to close the connection after sending it.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Reply {
    pub messages: Vec<ServerMessage>,
    pub close: bool,
}

pub struct Session {
    server: ServerId,
    /// The connection of this session in the presence; None for a session without a connection (no one hears it).
    link: Option<ConnId>,
    /// Account whose ticket was accepted. Nothing is answered before that.
    account: Option<String>,
    /// Character chosen with `AS` (of that account).
    selected: Option<CharacterId>,
    /// Map and cell of the character in the game, once `GC1` has been answered.
    place: Option<(u32, i32)>,
    /// Direction the character looks at: the last step of its last walk.
    direction: u8,
    /// Grid of the map of the character. None when the map cannot be read: then nothing walks.
    grid: Option<Grid>,
    pending: Option<Pending>,
    next_action: u32,
    /// Question on screen of the dialog with an NPC, None when no dialog is open.
    talk: Option<u32>,
    /// NPC model whose shop is open (its items are the offers), None outside a shop.
    shop: Option<u32>,
    /// Fight of the character with a monster group (placement and start), None outside a fight.
    fight: Option<FightId>,
    /// Workshop window open for the character (spec 45 §18), None outside a craft.
    craft: Option<Crafting>,
}

impl Session {
    pub fn new(server: ServerId) -> Self {
        Session {
            server,
            link: None,
            account: None,
            selected: None,
            place: None,
            direction: ENTRY_DIRECTION,
            grid: None,
            pending: None,
            next_action: 1,
            talk: None,
            shop: None,
            fight: None,
            craft: None,
        }
    }

    /// A session of the open connection `conn`: the others on its map hear it.
    pub fn linked(server: ServerId, conn: ConnId) -> Self {
        Session { link: Some(conn), ..Session::new(server) }
    }

    /// First message of the connection.
    pub fn greeting(&self) -> ServerMessage {
        ServerMessage::GameHello
    }

    /// Handles one line. Lines that do not parse or are not expected in this state get no answer.
    pub fn handle(&mut self, line: &str, world: &mut World, tickets: &mut TicketStore) -> Reply {
        let Ok(message) = ClientMessage::read(line, ClientPhase::Normal) else {
            return self.unread(line);
        };
        if let ClientMessage::SendTicket(ticket) = &message {
            return self.ticket(&ticket.0, tickets);
        }
        let Some(account) = self.account.clone() else {
            return Reply::default();
        };
        if self.fight.is_some_and(|id| world.fights.get(id).is_none()) {
            // the fight ended on another connection of its group: this character is back on its map, where it stood
            self.fight = None;
            self.pending = None;
            if let Some(me) = self.selected {
                self.follow_table(me, world);
            }
        }
        match message {
            ClientMessage::RequestRegionalVersion => {
                Reply { messages: vec![ServerMessage::RegionalVersion("0".into())], close: false }
            }
            ClientMessage::RequestCharacters => {
                Reply { messages: vec![self.list(world.characters, &account)], close: false }
            }
            ClientMessage::SelectCharacter(id) => {
                let mine = world.characters.get(id).filter(|c| c.account == account);
                let messages = match mine {
                    Some(c) => {
                        self.selected = Some(c.id);
                        vec![ServerMessage::SelectedCharacter(selected(c, world.inventories))]
                    }
                    None => vec![ServerMessage::SelectionRefused],
                };
                Reply { messages, close: false }
            }
            ClientMessage::CreateGame(_) => self.create_game(world),
            ClientMessage::RequestMapContent => self.map_content(world),
            ClientMessage::RequestMove(path) => self.walk(&path, world),
            ClientMessage::ActionFinished(action) => self.finish(action, world),
            ClientMessage::CreateCharacter { name, breed, gender, colors } => {
                self.create(&account, &name, breed, gender, colors, world)
            }
            ClientMessage::DeleteCharacter { id, .. } => self.delete(&account, id, world),
            ClientMessage::Speak { channel, text } => self.speak(channel, &text, world),
            ClientMessage::Whisper { name, text } => self.whisper(&name, &text, world),
            ClientMessage::DialogStart(actor) => self.dialog_start(actor, world),
            ClientMessage::DialogAnswer { question, answer } => self.dialog_answer(question, answer, world),
            ClientMessage::MoveItem { id, position, .. } => self.move_item(id, position, world),
            ClientMessage::DialogEnd => {
                self.talk = None;
                Reply::default()
            }
            ClientMessage::Place(cell) => self.place_fighter(cell, world),
            ClientMessage::Ready(ready) => self.ready(ready, world),
            ClientMessage::CastSpell { spell, cell } => self.cast(spell, cell, world),
            ClientMessage::PassTurn => self.pass_turn(world),
            ClientMessage::Release => self.release(world),
            ClientMessage::JoinFight(target) => self.join_fight(target, world),
            ClientMessage::ExchangeRequest { kind: 0, target } => self.shop_open(target, world),
            ClientMessage::ShopBuy { model, quantity } => self.shop_buy(model, quantity, world),
            ClientMessage::ShopSell { item, quantity } => self.shop_sell(item, quantity, world),
            ClientMessage::ExchangeLeave => self.leave_exchange(world),
            ClientMessage::ExchangeRequest { kind: 1, target } => self.trade_ask(target, world),
            ClientMessage::ExchangeAccept => self.trade_accept(world),
            ClientMessage::TradeItem { add, item, quantity } if self.craft.is_some() => {
                self.craft_item(add, item, quantity, world)
            }
            ClientMessage::TradeItem { add, item, quantity } => self.trade_item(add, item, quantity, world),
            ClientMessage::TradeKamas(kamas) => self.trade_kamas(kamas, world),
            ClientMessage::TradeReady if self.craft.is_some() => self.craft_ready(world),
            ClientMessage::TradeReady => self.trade_ready(world),
            ClientMessage::DestroyItem { id, quantity } => self.destroy_item(id, quantity, world),
            ClientMessage::PartyInvite(name) => self.party_invite(&name, world),
            ClientMessage::PartyAccept => self.party_accept(world),
            ClientMessage::PartyRefuse => self.party_refuse(world),
            ClientMessage::PartyLeave(target) => self.party_leave(target, world),
            ClientMessage::UseSkill { cell, skill } => self.use_skill(cell, skill, world),
            _ => Reply::default(),
        }
    }

    /// The list of the account's characters, the answer to `AL` and to a creation or deletion.
    fn list(&self, characters: &Characters, account: &str) -> ServerMessage {
        ServerMessage::CharacterList {
            subscription_ms: 0,
            characters: characters.of_account(account).map(|c| summary(c, self.server)).collect(),
        }
    }

    /// A line of the account that does not read: a creation or a deletion gets its refusal (the client waits for one),
    /// anything else gets no answer.
    fn unread(&self, line: &str) -> Reply {
        if self.account.is_none() {
            return Reply::default();
        }
        if line.starts_with("AA") {
            return Reply { messages: vec![ServerMessage::CreationRefused(CreationRefusal::Failed)], close: false };
        }
        if line.starts_with("AD") {
            return Reply { messages: vec![ServerMessage::DeletionRefused], close: false };
        }
        Reply::default()
    }

    /// `AA`: adds the character to the account and answers `AAK` with the list; a refusal is `AAE` with its reason.
    /// Refused as a general failure once a character is chosen: the creation belongs to the list before the choice.
    fn create(
        &mut self,
        account: &str,
        name: &str,
        breed: BreedId,
        gender: Gender,
        colors: [Color; 3],
        world: &mut World,
    ) -> Reply {
        if self.selected.is_some() {
            return Reply { messages: vec![ServerMessage::CreationRefused(CreationRefusal::Failed)], close: false };
        }
        match world.characters.create(account, name, breed, gender, colors) {
            Ok(_) => Reply {
                messages: vec![ServerMessage::CreationAccepted, self.list(world.characters, account)],
                close: false,
            },
            Err(reason) => Reply { messages: vec![ServerMessage::CreationRefused(reason)], close: false },
        }
    }

    /// `AD<id>|<answer>`: removes the character and answers with the list; `ADE` when it cannot be removed. The answer
    /// is not read: a character of level 20 or more is refused (no secret answer is kept yet). Refused once a
    /// character is chosen, as the ids after it move back, and while the character is in the game on another
    /// connection.
    fn delete(&mut self, account: &str, id: CharacterId, world: &mut World) -> Reply {
        if self.selected.is_some()
            || world.presence.is_playing(id)
            || !world.characters.delete(account, id, world.places)
        {
            return Reply { messages: vec![ServerMessage::DeletionRefused], close: false };
        }
        Reply { messages: vec![self.list(world.characters, account)], close: false }
    }

    /// `Od<object>|<quantity>` (the client's destruction): takes `quantity` of an object of the bag out of the character's
    /// list (the object goes when none is left). Refused (`OdE`) when the object is not the character's, is worn, the
    /// quantity is 0, or the character is in a fight. Answers with `OR` or `OQ`, then the sheet and the pods.
    fn destroy_item(&mut self, id: u32, quantity: u32, world: &mut World) -> Reply {
        let refused = Reply { messages: vec![ServerMessage::ItemDestroyRefused], close: false };
        let Some(cid) = self.selected else {
            return refused;
        };
        let Some(owner) = world.characters.get(cid).map(|c| c.name.clone()) else {
            return refused;
        };
        if self.fight.is_some() || quantity == 0 {
            return refused;
        }
        let Some(object) = world.inventories.of(&owner).into_iter().find(|i| i.id == id) else {
            return refused;
        };
        if object.position.is_some() {
            return refused;
        }
        let Some(left) = world.inventories.take(&owner, id, quantity) else {
            return refused;
        };
        let mut messages = vec![if left == 0 {
            ServerMessage::ItemRemoved(id)
        } else {
            ServerMessage::ItemQuantity { id, quantity: left }
        }];
        if let Some(c) = world.characters.get(cid) {
            messages.push(ServerMessage::Stats(sheet(c, &worn_bonus(c, world.inventories))));
            messages.push(pods_of(c, world.items, world.inventories));
        }
        if let Err(message) = world.inventories.save() {
            eprintln!("game-server: {message}");
        }
        Reply { messages, close: false }
    }

    /// `OM<object>|<position>` (the client's move): wears the object at the position, or takes it to the bag (-1). It is
    /// allowed when the type of the object takes that position and the character has the level; otherwise the server
    /// answers with the position the object has now (the protocol has no refusal for this). What wore the position before
    /// goes to the bag, and the server says so with its own `OM`. Not during a fight. The quantity of the client is not
    /// used: a worn object is one object. The objects are written to their file.
    fn move_item(&mut self, id: u32, position: i32, world: &mut World) -> Reply {
        let Some((owner, level)) =
            self.selected.and_then(|s| world.characters.get(s)).map(|c| (c.name.clone(), c.level))
        else {
            return Reply::default();
        };
        let Some(current) = world.inventories.of(&owner).into_iter().find(|i| i.id == id) else {
            return Reply::default();
        };
        let target: Option<Option<u8>> = match position {
            -1 => Some(None),
            p => u8::try_from(p).ok().map(Some),
        };
        let allowed = self.fight.is_none()
            && match target {
                Some(None) => true,
                Some(Some(p)) => world.items.may_wear(current.model, p, level),
                None => false,
            };
        let Some(wanted) = target.filter(|_| allowed) else {
            return Reply { messages: vec![ServerMessage::ItemMoved { id, position: current.position }], close: false };
        };
        let mut messages = Vec::new();
        if let Some(p) = wanted {
            for other in world.inventories.worn_at(&owner, p).into_iter().filter(|other| *other != id) {
                world.inventories.set_position(&owner, other, None);
                messages.push(ServerMessage::ItemMoved { id: other, position: None });
            }
        }
        world.inventories.set_position(&owner, id, wanted);
        messages.push(ServerMessage::ItemMoved { id, position: wanted });
        if let Some(c) = self.selected.and_then(|s| world.characters.get(s)) {
            messages.push(ServerMessage::Stats(sheet(c, &worn_bonus(c, world.inventories))));
            messages.push(pods_of(c, world.items, world.inventories));
        }
        if let Err(message) = world.inventories.save() {
            eprintln!("game-server: {message}");
        }
        Reply { messages, close: false }
    }

    /// `GC1`: the game is created for the chosen character; the answer names the map with its date and key. The place
    /// is the one of its last walk, else the line's, else the start. A map that is not in the pack gets no answer.
    fn create_game(&mut self, world: &World) -> Reply {
        let Some(id) = self.selected else {
            return Reply::default();
        };
        let Some(c) = world.characters.get(id) else {
            return Reply::default();
        };
        let stored = world.places.lock().unwrap_or_else(|p| p.into_inner()).get(&id).copied();
        let (map, cell) = stored.or(c.place).unwrap_or(world.start);
        let Some(entry) = world.maps.get(map) else {
            return Reply::default();
        };
        self.place = Some((map, cell));
        self.direction = ENTRY_DIRECTION;
        self.grid = world.maps.grid(map);
        self.pending = None;
        let messages = vec![
            ServerMessage::GameCreated { state: 1, name: c.name.clone() },
            ServerMessage::MapData {
                map: MapId(map),
                data: MapDate(entry.date.clone()),
                key: MapKey(entry.key.clone()),
            },
        ];
        Reply { messages, close: false }
    }

    /// `GI`: the character stands on its cell (as an actor), with the characters already on the map; the others on the
    /// map get its entry. Then the map content is complete.
    /// The place of a character as the table of places has it (spec 41 §22): a fight of another connection can have
    /// moved it to its save point. The grid follows the map.
    fn follow_table(&mut self, id: CharacterId, world: &World) {
        let Some(place) = world.places.lock().unwrap_or_else(|p| p.into_inner()).get(&id).copied() else {
            return;
        };
        if self.place.map(|p| p.0) != Some(place.0) {
            self.grid = world.maps.grid(place.0);
        }
        self.place = Some(place);
    }

    fn map_content(&mut self, world: &mut World) -> Reply {
        let Some(id) = self.selected else {
            return Reply::default();
        };
        self.follow_table(id, world);
        let Some((map, cell)) = self.place else {
            return Reply::default();
        };
        let Some(c) = world.characters.get(id) else {
            return Reply::default();
        };
        let name = c.name.clone();
        let stats = ServerMessage::Stats(sheet(c, &worn_bonus(c, world.inventories)));
        if let Some(reply) = self.rejoin(id, &name, stats, world) {
            return reply;
        }
        let Some(c) = world.characters.get(id) else {
            return Reply::default();
        };
        let actor = Actor::character(
            c.id.0,
            &c.name,
            c.breed.0,
            c.gender,
            CellId(cell as u16),
            self.direction,
            figure(c),
            c.colors,
            &[],
        );
        let others = match self.link {
            Some(conn) => world.presence.enter(conn, map, id, actor.clone()),
            None => Vec::new(),
        };
        let mut changes = vec![ActorChange::Enter(actor)];
        changes.extend(others.into_iter().map(ActorChange::Enter));
        changes.extend(world.npcs.on(map).iter().cloned().map(ActorChange::Enter));
        changes.extend(visible_groups(world, map).into_iter().map(|g| ActorChange::Enter(g.actor)));
        let mut messages = vec![
            ServerMessage::MapActors(changes),
            ServerMessage::Stats(sheet(c, &worn_bonus(c, world.inventories))),
            pods_of(c, world.items, world.inventories),
            learned(world, c),
        ];
        messages.extend(state_messages(c));
        // the jobs of the character, as the game sends them on entering (spec 45 §15)
        messages.extend(world.gathering.jobs.login_packets(world.gather, c.id.0));
        messages.push(ServerMessage::MapComplete);
        let objects = gather::map_states(world.gathering, world.maps, map);
        if !objects.is_empty() {
            messages.insert(messages.len() - 1, ServerMessage::MapObjects(objects));
        }
        Reply { messages, close: false }
    }

    /// The character of this session comes back into the fight it was in (spec 41 §8): the map is ready, the fight is sent
    /// to it alone (the sheet after the join, as the game does), and it fights through this connection, not on its map.
    /// None when the character is in no fight in progress; the map is then sent as usual.
    fn rejoin(&mut self, id: CharacterId, name: &str, stats: ServerMessage, world: &mut World) -> Option<Reply> {
        let fight_id = world.fights.find_by_hero(id.0)?;
        let fight = world.fights.get_mut(fight_id)?;
        if fight.outcome().is_some() {
            return None;
        }
        let mut packets = fight.rejoin(id.0, world.clock_ms);
        let others: Vec<i64> = fight.heroes.iter().copied().filter(|&h| h != id.0).collect();
        for hero in others {
            let info = ServerMessage::Info { code: "1184".to_owned(), params: Some(name.to_owned()) };
            world.presence.send_to_character(hero, info);
        }
        if let Some(conn) = self.link {
            world.presence.leave(conn);
            world.presence.join_fight(conn, id.0);
        }
        self.fight = Some(fight_id);
        // the join is the first packet of the fight, and the sheet follows it, as in the game
        packets.insert(1, stats);
        let mut messages = vec![ServerMessage::MapComplete];
        messages.extend(packets);
        Some(Reply { messages, close: false })
    }

    /// The connection of this session closed: a character in a fight stays in it (spec 41 §7). Its turn passes when it
    /// is its turn, and the others of the fight hear what happened. Nothing outside a fight.
    pub fn disconnected(&mut self, world: &mut World) {
        // the game keeps the character when its connection closes, fight or not (spec 45 §17): its jobs go to the file
        if let Err(error) = world.characters.save_places(world.places, &world.gathering.jobs) {
            eprintln!("game-server: the character file was not written: {error}");
        }
        let (Some(fight_id), Some(me), Some(grid)) = (self.fight, self.selected, self.grid.as_ref()) else {
            return;
        };
        let Some(name) = world.characters.get(me).map(|c| c.name.clone()) else {
            return;
        };
        let Some(fight) = world.fights.get_mut(fight_id) else {
            return;
        };
        let messages = fight.disconnect(me.0, &name, grid, &world.spells.table);
        self.tell_others(&messages, world);
        end_without_action(world, fight_id);
    }

    /// `F`: a dead character (energy `-1`) asks to become a ghost, and so does a ghost again (spec 41 §23). With energy left
    /// the request is ignored. The ghost gets its figure and the orientation block; the others on the map see the figure.
    fn release(&mut self, world: &mut World) -> Reply {
        let (Some(id), Some((_, cell))) = (self.selected, self.place) else {
            return Reply::default();
        };
        if world.characters.get(id).is_none_or(|c| c.energy > 0) {
            return Reply::default();
        }
        world.characters.set_energy(id, 0);
        self.state_changed(id, cell, world)
    }

    /// The character `id` is a ghost, and the state of it goes to its connection and to the others on its map.
    fn state_changed(&mut self, id: CharacterId, cell: i32, world: &World) -> Reply {
        let Some(c) = world.characters.get(id) else {
            return Reply::default();
        };
        let messages = vec![
            ServerMessage::Stats(sheet(c, &worn_bonus(c, world.inventories))),
            ServerMessage::AccountRights("6bk".into()),
        ];
        if let Some(conn) = self.link {
            world.presence.send_to_others(conn, ServerMessage::MapActors(vec![ActorChange::Change(body(c, cell))]));
        }
        Reply { messages, close: false }
    }

    /// The phoenix statue brings a ghost back (spec 41 §23): its energy goes to the revive value and its life to one, and
    /// its figure is the one of a living character. Nothing for a character that is not a ghost.
    fn resurrect(&mut self, id: CharacterId, world: &mut World) -> Reply {
        let Some((_, cell)) = self.place else {
            return Reply::default();
        };
        if world.characters.get(id).is_none_or(|c| c.energy != 0) {
            return Reply::default();
        }
        world.characters.set_energy(id, REVIVE_ENERGY);
        world.characters.set_life(id, 1);
        self.state_changed(id, cell, world)
    }

    /// `GA500<cell>;<skill>` (spec 45 §18.3): a craft skill opens the workshop; any other skill is a gathering.
    fn use_skill(&mut self, cell: CellId, skill: u32, world: &mut World) -> Reply {
        if let Some(reply) = self.open_workshop(cell, skill, world) {
            return reply;
        }
        self.gather(cell, skill, world)
    }

    /// Opens the workshop for a craft skill when the character knows the job of the skill, the skill has recipes and the
    /// cell holds an object that is ready. `ECK3|<places>;<skill>` is the answer. None when the checks fail.
    fn open_workshop(&mut self, cell: CellId, skill: u32, world: &mut World) -> Option<Reply> {
        let (Some(id), Some((map, _))) = (self.selected, self.place) else {
            return None;
        };
        let busy = self.fight.is_some() || self.talk.is_some() || self.shop.is_some() || self.craft.is_some();
        if busy || self.trading(world) || !gather::is_ready_at(world.gathering, world.maps, map, i32::from(cell.0)) {
            return None;
        }
        let known: Vec<u32> = world.gathering.jobs.saved(id.0).into_iter().map(|(job, _)| job).collect();
        for job in known {
            if !world.recipes.has_skill(job, skill) {
                continue;
            }
            let level = world.gathering.jobs.level(id.0, job);
            let Some(list) = gather::job_skill_list(job, level) else { continue };
            let Some(entry) = list.skills.iter().find(|s| s.skill == skill) else { continue };
            let Ok(places) = u32::try_from(entry.params[0]) else { continue };
            self.craft = Some(Crafting::new(job, skill, places));
            let opened = ServerMessage::CraftStarted { kind: EXCHANGE_CRAFT, slots: places, skill };
            return Some(Reply { messages: vec![opened], close: false });
        }
        None
    }

    /// `EMO+<item>|<quantity>` / `EMO-<item>|<quantity>` with a workshop open (spec 45 §18.4): puts a bag item in the
    /// window, or takes it back. Answered to the character only.
    fn craft_item(&mut self, add: bool, item: u32, quantity: u32, world: &mut World) -> Reply {
        let Some(id) = self.selected else {
            return Reply::default();
        };
        let Some(owner) = world.characters.get(id).map(|c| c.name.clone()) else {
            return Reply::default();
        };
        let in_bag = world
            .inventories
            .of(&owner)
            .into_iter()
            .find(|o| o.id == item && o.position.is_none())
            .map_or(0, |o| o.quantity);
        let Some(window) = self.craft.as_mut() else {
            return Reply::default();
        };
        let total = if add { window.add(item, quantity, in_bag) } else { window.take(item, quantity) };
        let Some(total) = total else {
            return Reply::default();
        };
        let item = TradeItem { add, item, quantity: total, model: None, effects: String::new() };
        Reply { messages: vec![ServerMessage::TradeItem { mine: true, item }], close: false }
    }

    /// `EK` with a workshop open (spec 45 §18.5 to §18.7). The ingredients must all be in the bag; without a recipe the
    /// answer is `EI` and the window is emptied, with nothing taken. With a recipe the result is drawn, the ingredients
    /// go out, the item (or the failure) is given, and the job gets its experience.
    fn craft_ready(&mut self, world: &mut World) -> Reply {
        let (Some(id), Some(window)) = (self.selected, self.craft.clone()) else {
            return Reply::default();
        };
        let Some(owner) = world.characters.get(id).map(|c| c.name.clone()) else {
            return Reply::default();
        };
        let impossible = Reply { messages: vec![ServerMessage::CraftResult(CraftResult::Impossible)], close: false };
        let bag = world.inventories.of(&owner);
        let held = |item: u32| bag.iter().find(|o| o.id == item && o.position.is_none());
        let all_held =
            window.put.iter().all(|(item, quantity)| matches!(held(*item), Some(o) if o.quantity >= *quantity));
        if !all_held {
            return impossible;
        }
        let (job, skill, places) = (window.job, window.skill, window.places);
        let made = window
            .by_model(|item| held(item).map(|o| o.model))
            .and_then(|models| world.recipes.made(job, skill, &models));
        let Some(made) = made else {
            if let Some(window) = self.craft.as_mut() {
                window.put.clear();
            }
            return impossible;
        };
        let level = world.gathering.jobs.level(id.0, job);
        let kinds = window.kinds();
        let seed = world.clock_ms ^ (id.0 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ crafting::CRAFT_SALT;
        let chance = crafting::chance(level, kinds, places);
        let success = crafting::succeeds(level, skill, chance, crafting::roll(seed));
        let stacks = bag.iter().any(|i| i.model == made && i.position.is_none() && i.effects.is_empty());
        let mut messages = Vec::new();
        for (item, quantity) in &window.put {
            match world.inventories.take(&owner, *item, *quantity) {
                Some(left) if left > 0 => messages.push(ServerMessage::ItemQuantity { id: *item, quantity: left }),
                _ => messages.push(ServerMessage::ItemRemoved(*item)),
            }
        }
        if success {
            let new_id = world.inventories.add(&owner, made, 1, "");
            if stacks {
                let total = world.inventories.of(&owner).into_iter().find(|i| i.id == new_id).map_or(0, |i| i.quantity);
                messages.push(ServerMessage::ItemQuantity { id: new_id, quantity: total });
            } else if let Some(item) = world.inventories.of(&owner).into_iter().find(|i| i.id == new_id) {
                messages.push(ServerMessage::ItemsAdded(vec![item]));
            }
        }
        messages.extend(gather_sheet(world.characters, world.items, id.0, false, &*world.inventories));
        if success {
            messages.push(ServerMessage::CraftResult(CraftResult::Made(made)));
        } else {
            messages.push(ServerMessage::CraftResult(CraftResult::Failed));
            messages.push(ServerMessage::Info { code: "0118".to_owned(), params: None });
        }
        let xp = crafting::experience(level, kinds);
        if xp > 0 {
            if let Some(gain) = world.gathering.jobs.add_xp(world.gather, id.0, job, xp) {
                if gain.levelled {
                    let level = gain.progress.level;
                    messages.extend(gather::job_skill_list(job, level).map(|s| ServerMessage::JobSkills(vec![s])));
                    messages.push(ServerMessage::JobLevelUp { job, level });
                    messages.extend(gather_sheet(world.characters, world.items, id.0, true, &*world.inventories));
                    messages.extend(world.gathering.jobs.options_message(id.0, job));
                }
                messages.push(ServerMessage::JobProgress(vec![gain.progress]));
            }
        }
        if let Some(window) = self.craft.as_mut() {
            window.put.clear();
        }
        if let Err(message) = world.inventories.save() {
            eprintln!("game-server: the inventory file was not written: {message}");
        }
        if let Err(error) = world.characters.save_places(world.places, &world.gathering.jobs) {
            eprintln!("game-server: the character file was not written: {error}");
        }
        Reply { messages, close: false }
    }

    /// `EV` with a workshop open: closes it. Nothing in the bag has changed, since the ingredients only leave it on a craft.
    fn leave_craft(&mut self) -> Reply {
        self.craft = None;
        Reply { messages: vec![ServerMessage::ExchangeEnded(String::new())], close: false }
    }

    /// `GA500<cell>;<skill>`: starts a gathering of the object of the cell (spec 45 §12.4). A failed check answers nothing.
    /// The packets go to everyone on the map, the actor included, in the order of the game.
    fn gather(&mut self, cell: CellId, skill: u32, world: &mut World) -> Reply {
        let (Some(id), Some((map, _))) = (self.selected, self.place) else {
            return Reply::default();
        };
        if self.fight.is_some() {
            return Reply::default();
        }
        if skill == 0 && (map, i32::from(cell.0)) == PHOENIX_STATUE {
            return self.resurrect(id, world);
        }
        let Some(owner) = world.characters.get(id).map(|c| c.name.clone()) else {
            return Reply::default();
        };
        let who = Gatherer { character: id.0, owner: &owner, map };
        let env = Env { table: world.gather, maps: world.maps, items: world.items, inventories: &*world.inventories };
        let hour = gather::server_hour(world.clock_ms);
        let Some(messages) = gather::start(world.gathering, &env, &who, i32::from(cell.0), skill, world.clock_ms, hour)
        else {
            return Reply::default();
        };
        if let Some(conn) = self.link {
            for message in &messages {
                world.presence.send_to_others(conn, message.clone());
            }
        }
        Reply { messages, close: false }
    }

    /// `GA001<path>`: the path is checked against the grid of the map (`check`: straight segments, walkable cells). A
    /// valid path, or the part of it that can be walked, is answered to this connection and shown to the others on
    /// its map with the same action; its end is kept until `GKK`. Anything else is refused with `GA;0`. An exit does not
    /// stop a walk: the change of map comes on `GKK`.
    fn walk(&mut self, path: &MovePath, world: &mut World) -> Reply {
        let refused = Reply { messages: vec![ServerMessage::ActionRefused], close: false };
        if self.trading(world) || self.craft.is_some() {
            return refused;
        }
        if self.turn_expired(world) {
            return self.pass_turn(world);
        }
        let hero = self.hero();
        let messages = match (self.fight.and_then(|id| world.fights.get_mut(id)), self.grid.as_ref()) {
            (Some(fight), Some(grid)) => Some(fight.walk(hero, grid, path)),
            _ => None,
        };
        if let Some(messages) = messages {
            return self.after_fight(messages, world);
        }
        if self.fight.is_some() {
            return refused;
        }
        let (Some(id), Some((_, from)), Some(grid), None) =
            (self.selected, self.place, self.grid.as_ref(), self.pending)
        else {
            return refused;
        };
        let (walked, end) = match check(grid, from, path, &HashSet::new()) {
            PathCheck::Accepted { path: walked, .. } => {
                let end = walked.destination().map_or(from, |c| i32::from(c.0));
                (walked, end)
            }
            PathCheck::Stopped { steps, cell, path: walked } if steps > 0 => (walked, cell),
            _ => return refused,
        };
        let direction = walked.0.last().map_or(self.direction, |s| s.direction.number());
        let action = self.next_action;
        self.next_action += 1;
        self.pending = Some((action, end, direction));
        // the notice starts on the cell the character leaves, with direction 0 as the game writes it
        let notice = MovePath::read(&format!("a{}{walked}", encode_cell(CellId(from as u16)))).unwrap_or_default();
        let movement = ServerMessage::Movement { action, actor: id.0, path: notice };
        if let Some(conn) = self.link {
            world.presence.send_to_others(conn, movement.clone());
        }
        Reply { messages: vec![movement], close: false }
    }

    /// `GKK<action>`: the client has played its walk. Only the walk that is pending moves the character.
    fn finish(&mut self, action: u32, world: &mut World) -> Reply {
        let Some((pending, end, direction)) = self.pending else {
            return Reply::default();
        };
        if pending != action {
            return Reply::default();
        }
        self.pending = None;
        self.direction = direction;
        if let (Some(id), Some((map, _))) = (self.selected, self.place) {
            if let Some(exit) = world.maps.exit(map, end) {
                return self.change_map(id, exit, world);
            }
            self.place = Some((map, end));
            world.places.lock().unwrap_or_else(|p| p.into_inner()).insert(id, (map, end));
            if let Err(error) = world.characters.save_places(world.places, &world.gathering.jobs) {
                eprintln!("game-server: the character file was not written: {error}");
            }
            if let Some(conn) = self.link {
                world.presence.set_place(conn, CellId(end as u16), direction);
            }
            return self.meet_group(id, map, end, world);
        }
        Reply::default()
    }

    /// The walk ended on the cell of a monster group of the map or next to it: the fight starts with that group. The
    /// character leaves the map (the others there are told `GM|-`), the group leaves it too, and the answer is the join
    /// (`GJK`), the placement cells (`GP`) and the fighters' cells (`GIC`). Nothing when no group on the map is next to
    /// the walk, or the character has no fight to start.
    fn meet_group(&mut self, id: CharacterId, map: u32, end: i32, world: &mut World) -> Reply {
        let nothing = Reply::default();
        let Some(grid) = self.grid.as_ref() else {
            return nothing;
        };
        let groups = visible_groups(world, map);
        let cells: Vec<i32> = groups.iter().map(|g| g.cell).collect();
        let next_to = |g: &Group| end == g.cell || (0..8u8).any(|d| grid.neighbor(end, d, false) == g.cell);
        let Some(group) = groups.iter().find(|g| next_to(g)) else {
            return nothing;
        };
        let blocked = |c: i32| {
            cells.contains(&c)
                || world.maps.exit(map, c).is_some()
                || world.npcs.on(map).iter().any(|a| a.cell().is_some_and(|x| i32::from(x.0) == c))
        };
        let candidates = fight::placement_cells(grid, blocked);
        let Some(hero) = world.characters.get(id).map(|c| hero_of(c, &worn_bonus(c, world.inventories))) else {
            return Reply::default();
        };
        let Some(mut fight) = Fight::new(grid, id.0, end, group.cell, hero, &group.members, &candidates)
            .map(|f| f.with_summon_sheets(world.monsters.sheets()))
        else {
            return nothing;
        };
        fight.start_placement(world.clock_ms);
        let messages = vec![
            ServerMessage::MapActors(vec![ActorChange::Leave(group.id)]),
            fight.join(),
            fight.places(),
            fight.gm_packet(),
            fight.positions(),
        ];
        let conn = self.link;
        if let Some(conn) = conn {
            world.presence.leave(conn);
        }
        world.presence.take_group(conn, map, group.id);
        fight.map = map;
        fight.group = Some(group.id);
        let fight_id = world.fights.create(fight);
        self.fight = Some(fight_id);
        if let Some(conn) = conn {
            world.presence.join_fight(conn, id.0);
        }
        Reply { messages, close: false }
    }

    /// `Gp<cell>`: the character picks its placement cell in its team (refused silently otherwise).
    fn place_fighter(&mut self, cell: CellId, world: &mut World) -> Reply {
        let hero = self.hero();
        let messages: Vec<ServerMessage> = self
            .fight
            .and_then(|id| world.fights.get_mut(id))
            .and_then(|f| f.place(hero, i32::from(cell.0)))
            .into_iter()
            .collect();
        self.tell_others(&messages, world);
        Reply { messages, close: false }
    }

    /// `GR1` / `GR0`: the character is (not) ready; ready starts the fight (see `Fight::set_ready`).
    fn ready(&mut self, ready: bool, world: &mut World) -> Reply {
        let hero = self.hero();
        let messages =
            self.fight.and_then(|id| world.fights.get_mut(id)).map_or_else(Vec::new, |f| f.set_ready(hero, ready));
        self.tell_others(&messages, world);
        self.mark_turn(world);
        Reply { messages, close: false }
    }

    /// `GA300<spell>;<cell>` in a fight: the spell on a monster of the cell (see `Fight::cast`). Nothing outside a fight.
    fn cast(&mut self, spell: u32, cell: CellId, world: &mut World) -> Reply {
        if self.turn_expired(world) {
            return self.pass_turn(world);
        }
        let known = self.selected.and_then(|id| world.characters.get(id)).map(|c| world.spells.classes.of(c.breed.0));
        let known = known.map_or_else(Vec::new, <[_]>::to_vec);
        let hero = self.hero();
        let messages = match (self.fight.and_then(|id| world.fights.get_mut(id)), self.grid.as_ref()) {
            (Some(fight), Some(grid)) => fight.cast(hero, grid, spell, i32::from(cell.0), &world.spells.table, &known),
            _ => return Reply::default(),
        };
        self.after_fight(messages, world)
    }

    /// `Gt`: the character passes its turn; the monsters play (see `Fight::pass`). Nothing outside a fight.
    /// Marks at the present moment the turn that is in play in the fight of this session (spec 41 §18): the clock of the
    /// fights starts counting from the action that began it.
    fn mark_turn(&self, world: &mut World) {
        if let Some(fight) = self.fight.and_then(|id| world.fights.get_mut(id)) {
            fight.mark_clock(world.clock_ms);
        }
    }

    /// The turn of the character has run its time before this action: the turn ends in its place (spec 41 §18, item 3).
    fn turn_expired(&self, world: &World) -> bool {
        let hero = self.hero();
        self.fight.and_then(|id| world.fights.get(id)).is_some_and(|f| f.turn_expired(hero, world.clock_ms))
    }

    /// `Gt`: the character passes its turn; the monsters play (see `Fight::pass`). Nothing outside a fight.
    fn pass_turn(&mut self, world: &mut World) -> Reply {
        let hero = self.hero();
        let messages = match (self.fight.and_then(|id| world.fights.get_mut(id)), self.grid.as_ref()) {
            (Some(fight), Some(grid)) => fight.pass(hero, grid, &world.spells.table),
            _ => return Reply::default(),
        };
        self.after_fight(messages, world)
    }

    /// `GA903;<id>`: the character joins the fight of the character `target` during its placement (see
    /// `fight::join_refusal`: another map, a fight already started, a full team; a dead target is refused too). The joiner
    /// gets the join (`GJK`), the placement cells (`GP`) and the fighters' cells (`GIC`); the other characters of the fight
    /// hear its cell, and its map hears it leave (`GM|-`). A refusal is `GA;0`, as for a refused walk (the game's
    /// own refusal code is not checked yet).
    fn join_fight(&mut self, target: i64, world: &mut World) -> Reply {
        let refused = Reply { messages: vec![ServerMessage::ActionRefused], close: false };
        let (Some(me), Some((map, _)), None) = (self.selected, self.place, self.fight) else {
            return refused;
        };
        if self.trading(world) {
            return refused;
        }
        let Some(fight_id) = world.fights.find_by_hero(target) else {
            return refused;
        };
        let Some(c) = world.characters.get(me) else {
            return refused;
        };
        let stats = hero_of(c, &worn_bonus(c, world.inventories));
        let Some(fight) = world.fights.get_mut(fight_id) else {
            return refused;
        };
        let refusal = fight::join_refusal(fight.started, fight.heroes.len(), fight.map == map);
        if refusal.is_some() || !fight.is_alive(target) || fight.heroes.contains(&me.0) {
            return refused;
        }
        let Some(cell) = fight.join_hero(me.0, stats) else {
            return refused;
        };
        let gm = fight.gm_packet();
        let messages = vec![fight.join(), fight.places(), gm.clone(), fight.positions()];
        let others: Vec<i64> = fight.heroes.iter().copied().filter(|&h| h != me.0).collect();
        for hero in others {
            world.presence.send_to_character(hero, gm.clone());
            world.presence.send_to_character(hero, ServerMessage::FightCells(vec![(me.0, CellId(cell as u16))]));
        }
        if let Some(conn) = self.link {
            world.presence.leave(conn);
            world.presence.join_fight(conn, me.0);
        }
        self.fight = Some(fight_id);
        Reply { messages, close: false }
    }

    /// The character of this session (the hero of its fight actions); -1 without one.
    fn hero(&self) -> i64 {
        self.selected.map_or(-1, |c| c.0)
    }

    /// Sends the messages of an action of the fight of this session to the other characters in it (`ActionRefused` is
    /// only for the one who acted). With one character in a fight there is no other one: nothing is sent.
    fn tell_others(&self, messages: &[ServerMessage], world: &World) {
        let Some(fight) = self.fight.and_then(|id| world.fights.get(id)) else {
            return;
        };
        let me = self.hero();
        for &hero in fight.heroes.iter().filter(|&&h| h != me) {
            for message in messages.iter().filter(|m| !matches!(m, ServerMessage::ActionRefused)) {
                world.presence.send_to_character(hero, message.clone());
            }
        }
    }

    /// After an action of a fight: when a team has no fighter alive, the fight ends (see [`conclude`]). The others of the
    /// fight hear it on their connections (see `Presence::send_to_character`), and the character of this session gets its
    /// own packets in its answer; it goes back to its cell of the map.
    fn after_fight(&mut self, mut messages: Vec<ServerMessage>, world: &mut World) -> Reply {
        self.tell_others(&messages, world);
        self.mark_turn(world);
        let finished = self.fight.and_then(|id| world.fights.get(id)).is_some_and(|f| f.outcome().is_some());
        if !finished {
            return Reply { messages, close: false };
        }
        let Some(fight_id) = self.fight.take() else {
            return Reply { messages, close: false };
        };
        let Some(fight) = world.fights.remove(fight_id) else {
            return Reply { messages, close: false };
        };
        let mine = self.selected.filter(|id| fight.heroes.contains(&id.0));
        let me = self.hero();
        for (hero, packets) in conclude(world, fight) {
            if hero == me {
                messages.extend(packets);
            } else {
                for message in packets {
                    world.presence.send_to_character(hero, message);
                }
            }
            world.presence.leave_fight(hero);
        }
        if let Some(id) = mine {
            self.pending = None;
            self.follow_table(id, world);
        }
        Reply { messages, close: false }
    }

    /// The walk ended on an exit: the character leaves its map (the others there are told `GM|-`) and the answer is the
    /// map it leads to (`GDM`). The client then asks for the content (`GI`), which enters it on the arrival cell. The
    /// arrival cell is the place kept in memory and in the characters file, so a new connection starts there too.
    fn change_map(&mut self, id: CharacterId, exit: Exit, world: &mut World) -> Reply {
        let Some(entry) = world.maps.get(exit.map) else {
            return Reply::default();
        };
        if let Some(conn) = self.link {
            world.presence.leave(conn);
        }
        self.place = Some((exit.map, exit.cell));
        self.direction = ENTRY_DIRECTION;
        self.grid = world.maps.grid(exit.map);
        world.places.lock().unwrap_or_else(|p| p.into_inner()).insert(id, (exit.map, exit.cell));
        if let Err(error) = world.characters.save_places(world.places, &world.gathering.jobs) {
            eprintln!("game-server: the character file was not written: {error}");
        }
        let message = ServerMessage::MapData {
            map: MapId(exit.map),
            data: MapDate(entry.date.clone()),
            key: MapKey(entry.key.clone()),
        };
        Reply { messages: vec![message], close: false }
    }

    /// `ER0|<actor>`: opens the shop of the NPC with this actor number. The NPC must be on the map of the character, its
    /// model must sell an item the item table prices, and no dialog or fight may be on; otherwise refused (`ERE`).
    /// Opened: `ECK0|<actor>`, then the offers (`EL`), each one at the price of the table.
    fn shop_open(&mut self, actor: i64, world: &World) -> Reply {
        let refused = Reply { messages: vec![ServerMessage::ExchangeRefused("E".into())], close: false };
        let Some((map, _)) = self.place else {
            return refused;
        };
        if self.selected.is_none()
            || self.fight.is_some()
            || self.talk.is_some()
            || self.shop.is_some()
            || self.link.is_some_and(|conn| world.presence.trades.busy(conn))
        {
            return refused;
        }
        let model = world
            .npcs
            .on(map)
            .iter()
            .find(|npc| npc.id() == Some(actor))
            .and_then(|npc| npc.name().parse::<u32>().ok());
        let Some(model) = model else {
            return refused;
        };
        let offers: Vec<ShopOffer> = world
            .shops
            .items(model)
            .iter()
            .filter_map(|&item| {
                let price = world.items.get(item)?.price;
                Some(ShopOffer {
                    model: item,
                    effects: String::new(),
                    currency: None,
                    price: i64::from(price),
                    rest: ";".into(),
                })
            })
            .collect();
        if offers.is_empty() {
            return refused;
        }
        self.shop = Some(model);
        Reply {
            messages: vec![
                ServerMessage::ExchangeStarted { kind: 0, target: Some(actor) },
                ServerMessage::ShopOffers(offers),
            ],
            close: false,
        }
    }

    /// `EB<model>|<quantity>`: buys from the open shop an item it sells, at the price of the table times the quantity. The
    /// kamas must cover it; otherwise refused (`EBE`). Bought: the object goes to the bag (`OAKO`), the sheet, `EBK`.
    fn shop_buy(&mut self, model: u32, quantity: u32, world: &mut World) -> Reply {
        let Some(npc) = self.shop else {
            return Reply::default();
        };
        let refused = Reply { messages: vec![ServerMessage::BuyRefused], close: false };
        let Some(id) = self.selected else {
            return refused;
        };
        let unit = world.items.get(model).map(|m| u64::from(m.price));
        let total = unit.map(|u| u.saturating_mul(u64::from(quantity)));
        let sold_here = world.shops.items(npc).contains(&model);
        let (Some(total), true, true) = (total, sold_here, quantity > 0) else {
            return refused;
        };
        let Some(c) = world.characters.get_mut(id) else {
            return refused;
        };
        if c.kamas < total {
            return refused;
        }
        c.kamas -= total;
        let owner = c.name.clone();
        let object = world.inventories.add(&owner, model, quantity, "");
        let Some(item) = world.inventories.of(&owner).into_iter().find(|i| i.id == object) else {
            return refused;
        };
        let mut messages = vec![ServerMessage::ItemsAdded(vec![item])];
        if let Some(c) = world.characters.get(id) {
            messages.push(ServerMessage::Stats(sheet(c, &worn_bonus(c, world.inventories))));
            messages.push(pods_of(c, world.items, world.inventories));
        }
        messages.push(ServerMessage::BuyAccepted);
        save_shop(world);
        Reply { messages, close: false }
    }

    /// `ES<item>|<quantity>`: sells to the open shop an object of the bag that is not worn. Each unit gives the price of
    /// its model in the table divided by ten. Refused (`ESE`) when the object is not in the bag, its model has no price,
    /// or the quantity is none. Sold: the object goes or loses the units (`OR` or `OQ`), the sheet, `ESK`.
    fn shop_sell(&mut self, item: u32, quantity: u32, world: &mut World) -> Reply {
        if self.shop.is_none() {
            return Reply::default();
        }
        let refused = Reply { messages: vec![ServerMessage::SellRefused], close: false };
        let Some(id) = self.selected else {
            return refused;
        };
        let Some(owner) = world.characters.get(id).map(|c| c.name.clone()) else {
            return refused;
        };
        let Some(object) = world.inventories.of(&owner).into_iter().find(|i| i.id == item && i.position.is_none())
        else {
            return refused;
        };
        let Some(unit) = world.items.get(object.model).map(|m| u64::from(m.price) / 10) else {
            return refused;
        };
        let sold = quantity.min(object.quantity);
        if sold == 0 {
            return refused;
        }
        let Some(left) = world.inventories.take(&owner, item, sold) else {
            return refused;
        };
        let mut messages = vec![if left == 0 {
            ServerMessage::ItemRemoved(item)
        } else {
            ServerMessage::ItemQuantity { id: item, quantity: left }
        }];
        if let Some(c) = world.characters.get_mut(id) {
            c.kamas = c.kamas.saturating_add(unit * u64::from(sold));
        }
        if let Some(c) = world.characters.get(id) {
            messages.push(ServerMessage::Stats(sheet(c, &worn_bonus(c, world.inventories))));
            messages.push(pods_of(c, world.items, world.inventories));
        }
        messages.push(ServerMessage::SellAccepted);
        save_shop(world);
        Reply { messages, close: false }
    }

    /// `EV`: leaves the open shop (`EV` back, with nothing after it). Without a shop open nothing is written.
    fn shop_leave(&mut self) -> Reply {
        if self.shop.take().is_none() {
            return Reply::default();
        }
        Reply { messages: vec![ServerMessage::ExchangeEnded(String::new())], close: false }
    }

    /// True when this connection is in an open trade.
    fn trading(&self, world: &World) -> bool {
        self.link.is_some_and(|conn| world.presence.trades.is_open(conn))
    }

    /// `ER1|<character>`: asks a player of the map for a trade. Refused (`ERE`) when either one is busy, in a dialog, a
    /// shop or a fight, or the character is not on the map. The invitation goes to both: `ERK<asker>|<asked>|1`.
    fn trade_ask(&mut self, target: i64, world: &mut World) -> Reply {
        let refused = Reply { messages: vec![ServerMessage::ExchangeRefused("E".into())], close: false };
        let (Some(me), Some(id), Some((map, _))) = (self.link, self.selected, self.place) else {
            return refused;
        };
        if self.fight.is_some() || self.talk.is_some() || self.shop.is_some() || world.presence.trades.busy(me) {
            return refused;
        }
        let asked = CharacterId(target);
        let Some(other) = world.presence.find_on_map(map, asked) else {
            return refused;
        };
        let from = Player { conn: me, character: id };
        if !world.presence.trades.invite(from, Player { conn: other, character: asked }) {
            return refused;
        }
        let message = ServerMessage::ExchangeAsked { from: id.0, to: target, kind: EXCHANGE_PLAYER };
        world.presence.send_to(other, message.clone());
        Reply { messages: vec![message], close: false }
    }

    /// `EA`: accepts the invitation. The trade opens for both: `ECK1|<the other character>`.
    fn trade_accept(&mut self, world: &mut World) -> Reply {
        let Some(me) = self.link else {
            return Reply::default();
        };
        let Some([asker, mine]) = world.presence.trades.accept(me) else {
            return Reply::default();
        };
        world.presence.send_to(
            asker.conn,
            ServerMessage::ExchangeStarted { kind: EXCHANGE_PLAYER, target: Some(mine.character.0) },
        );
        Reply {
            messages: vec![ServerMessage::ExchangeStarted { kind: EXCHANGE_PLAYER, target: Some(asker.character.0) }],
            close: false,
        }
    }

    /// `EMO+<item>|<quantity>` / `EMO-<item>|<quantity>`: puts objects of the bag in the trade, or takes them out. The
    /// quantity is the total now in the trade. Refused silently: a worn object, one of another bag, more than the bag has,
    /// nothing to take out. Any change takes the ready marks of both sides back.
    fn trade_item(&mut self, add: bool, item: u32, quantity: u32, world: &mut World) -> Reply {
        let (Some(me), Some(id)) = (self.link, self.selected) else {
            return Reply::default();
        };
        let Some(owner) = world.characters.get(id).map(|c| c.name.clone()) else {
            return Reply::default();
        };
        let Some(object) = world.inventories.of(&owner).into_iter().find(|o| o.id == item && o.position.is_none())
        else {
            return Reply::default();
        };
        let Some((trade, s)) = world.presence.trades.trade_mut(me) else {
            return Reply::default();
        };
        let offered = trade.offers[s].items.get(&item).copied().unwrap_or(0);
        let total = if add {
            if quantity == 0 || offered.saturating_add(quantity) > object.quantity {
                return Reply::default();
            }
            offered + quantity
        } else {
            if quantity == 0 || offered == 0 {
                return Reply::default();
            }
            offered.saturating_sub(quantity)
        };
        if total == 0 {
            trade.offers[s].items.remove(&item);
        } else {
            trade.offers[s].items.insert(item, total);
        }
        let ready = trade.clear_ready();
        let players = trade.players;
        let unready = unready_messages(&ready, &players);
        let mut mine = vec![ServerMessage::TradeItem {
            mine: true,
            item: TradeItem { add, item, quantity: total, model: None, effects: String::new() },
        }];
        mine.extend(unready.iter().cloned());
        let mut theirs = vec![ServerMessage::TradeItem {
            mine: false,
            item: TradeItem { add, item, quantity: total, model: Some(object.model), effects: object.effects.clone() },
        }];
        theirs.extend(unready);
        route(mine, players[1 - s].conn, theirs, world)
    }

    /// `EMG<kamas>`: sets the kamas this side offers. Refused silently above the kamas of the character. Any change
    /// takes the ready marks of both sides back.
    fn trade_kamas(&mut self, kamas: i64, world: &mut World) -> Reply {
        let (Some(me), Some(id)) = (self.link, self.selected) else {
            return Reply::default();
        };
        let Ok(offered) = u64::try_from(kamas) else {
            return Reply::default();
        };
        let Some(have) = world.characters.get(id).map(|c| c.kamas) else {
            return Reply::default();
        };
        if offered > have {
            return Reply::default();
        }
        let Some((trade, s)) = world.presence.trades.trade_mut(me) else {
            return Reply::default();
        };
        trade.offers[s].kamas = offered;
        let ready = trade.clear_ready();
        let players = trade.players;
        let unready = unready_messages(&ready, &players);
        let mut mine = vec![ServerMessage::TradeKamas { mine: true, kamas }];
        mine.extend(unready.iter().cloned());
        let mut theirs = vec![ServerMessage::TradeKamas { mine: false, kamas }];
        theirs.extend(unready);
        route(mine, players[1 - s].conn, theirs, world)
    }

    /// `EK`: toggles the ready mark of this side (`EK1<character>` or `EK0<character>` to both). When both are ready the
    /// trade is done at once (see `swap`), and the trade ends for both.
    fn trade_ready(&mut self, world: &mut World) -> Reply {
        let (Some(me), Some(id)) = (self.link, self.selected) else {
            return Reply::default();
        };
        let Some((trade, s)) = world.presence.trades.trade_mut(me) else {
            return Reply::default();
        };
        let now = !trade.offers[s].ready;
        trade.offers[s].ready = now;
        let both = trade.offers.iter().all(|o| o.ready);
        let players = trade.players;
        let mark = ServerMessage::TradeReady { ready: now, player: id.0 };
        if !both {
            return route(vec![mark.clone()], players[1 - s].conn, vec![mark], world);
        }
        let Some(trade) = world.presence.trades.take(me) else {
            return Reply::default();
        };
        let sides = Self::swap(&trade, world).unwrap_or_else(|| {
            [vec![ServerMessage::ExchangeEnded(String::new())], vec![ServerMessage::ExchangeEnded(String::new())]]
        });
        let mut mine = vec![mark.clone()];
        mine.extend(sides[s].iter().cloned());
        let mut theirs = vec![mark];
        theirs.extend(sides[1 - s].iter().cloned());
        route(mine, players[1 - s].conn, theirs, world)
    }

    /// The swap of a trade whose two sides are ready: objects and kamas change owner, the sheets and the weights follow,
    /// and the bags and characters are written. Refused as a whole (None, nothing changes) when an offer no longer fits
    /// the bag or the kamas of its side. Returns what each side is told, the end of the trade included.
    fn swap(trade: &Trade, world: &mut World) -> Option<[Vec<ServerMessage>; 2]> {
        let mut owners: [String; 2] = [String::new(), String::new()];
        let mut kamas = [0u64; 2];
        for i in 0..2 {
            let c = world.characters.get(trade.players[i].character)?;
            owners[i] = c.name.clone();
            kamas[i] = trade.offers[i].kamas;
            if c.kamas < kamas[i] {
                return None;
            }
            for (&item, &quantity) in &trade.offers[i].items {
                let object =
                    world.inventories.of(&owners[i]).into_iter().find(|o| o.id == item && o.position.is_none())?;
                if object.quantity < quantity {
                    return None;
                }
            }
        }
        let mut messages: [Vec<ServerMessage>; 2] = [Vec::new(), Vec::new()];
        for i in 0..2 {
            let j = 1 - i;
            for (&item, &quantity) in &trade.offers[i].items {
                let object = world.inventories.of(&owners[i]).into_iter().find(|o| o.id == item)?;
                let left = world.inventories.take(&owners[i], item, quantity)?;
                messages[i].push(if left == 0 {
                    ServerMessage::ItemRemoved(item)
                } else {
                    ServerMessage::ItemQuantity { id: item, quantity: left }
                });
                let before = world.inventories.next_id();
                let got = world.inventories.add(&owners[j], object.model, quantity, &object.effects);
                let received: Vec<CarriedItem> =
                    world.inventories.of(&owners[j]).into_iter().filter(|o| o.id == got || o.id >= before).collect();
                if !received.is_empty() {
                    messages[j].push(ServerMessage::ItemsAdded(received));
                }
            }
        }
        // each side loses its offer and gets the other one (the kamas were checked above)
        let mut next = [0u64; 2];
        for i in 0..2 {
            let c = world.characters.get(trade.players[i].character)?;
            next[i] = c.kamas - kamas[i] + kamas[1 - i];
        }
        for (player, kamas) in trade.players.iter().zip(next) {
            if let Some(c) = world.characters.get_mut(player.character) {
                c.kamas = kamas;
            }
        }
        for (player, out) in trade.players.iter().zip(messages.iter_mut()) {
            if let Some(c) = world.characters.get(player.character) {
                out.push(ServerMessage::Stats(sheet(c, &worn_bonus(c, world.inventories))));
                out.push(pods_of(c, world.items, world.inventories));
            }
            out.push(ServerMessage::ExchangeEnded(String::new()));
        }
        save_shop(world);
        Some(messages)
    }

    /// `EV` while a trade or an invitation is on: both sides are told it ended, nothing changes.
    fn trade_leave(&mut self, world: &mut World) -> Reply {
        let Some(me) = self.link else {
            return Reply::default();
        };
        for other in world.presence.trades.close(me) {
            world.presence.send_to(other, ServerMessage::ExchangeEnded(String::new()));
        }
        Reply { messages: vec![ServerMessage::ExchangeEnded(String::new())], close: false }
    }

    /// `EV`: ends the trade or the invitation of this connection when there is one, else leaves the shop.
    fn leave_exchange(&mut self, world: &mut World) -> Reply {
        if self.craft.is_some() {
            return self.leave_craft();
        }
        if self.link.is_some_and(|conn| world.presence.trades.busy(conn)) {
            self.trade_leave(world)
        } else {
            self.shop_leave()
        }
    }

    /// `DC<actor>`: opens the dialog with an NPC of the character's map. The NPC must be on that map, its model must have
    /// a first question in the table, and no other dialog may be open; otherwise the dialog is refused (`DCE`). Opened:
    /// `DCK<actor>`, then the first question (`DQ`).
    fn dialog_start(&mut self, actor: i64, world: &World) -> Reply {
        let refused = Reply { messages: vec![ServerMessage::DialogRefused], close: false };
        let Some((map, _)) = self.place else {
            return refused;
        };
        if self.talk.is_some() {
            return refused;
        }
        let model = world
            .npcs
            .on(map)
            .iter()
            .find(|npc| npc.id() == Some(actor))
            .and_then(|npc| npc.name().parse::<u32>().ok());
        let Some(question) = model.and_then(|m| world.dialogs.start(m)) else {
            return refused;
        };
        let Some(shown) = question_message(world.dialogs, question) else {
            return refused;
        };
        self.talk = Some(question);
        Reply { messages: vec![ServerMessage::DialogStarted(actor), shown], close: false }
    }

    /// `DR<question>|<answer>`: an answer to the question on screen. What the answer does is in spec 46 §6.17: an
    /// answer that shows a question (`DQ`), learns a job, gives or takes items, or adds kamas; then the dialog goes on
    /// with the question it leads to, or ends (`DV`); a teleport ends it and changes the map. A complex action not done
    /// yet ends it too, as does an answer that the question on screen does not offer.
    fn dialog_answer(&mut self, question: u32, answer: u32, world: &mut World) -> Reply {
        let offered = self.talk == Some(question)
            && world.dialogs.question(question).is_some_and(|q| q.answers.contains(&answer));
        self.talk = None;
        if !offered {
            return self.dialog_next(None, vec![], world);
        }
        match world.dialogs.action(answer) {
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
            Action::Close => self.dialog_next(None, vec![], world),
        }
    }

    /// An answer that teleports (spec 18 §7): the dialog ends first (`DV`), then the character changes map as it does
    /// through an exit. Nothing moves when the character is in a fight, when the map is unknown or when the map has no
    /// such cell; the dialog ends in every case.
    fn dialog_teleport(&mut self, map: u32, cell: i32, world: &mut World) -> Reply {
        let mut reply = self.dialog_next(None, vec![], world);
        let Some(id) = self.selected.filter(|_| self.fight.is_none()) else {
            return reply;
        };
        let cell_exists = match world.maps.grid(map) {
            Some(grid) => usize::try_from(cell).is_ok_and(|c| c < grid.cells.len()),
            None => cell >= 0,
        };
        if world.maps.get(map).is_none() || !cell_exists {
            return reply;
        }
        reply.messages.extend(self.change_map(id, Exit { map, cell, side: None }, world).messages);
        reply
    }

    /// Adds `messages`, then the question `next` (kept on the dialog) or the end of the dialog (`DV`).
    fn dialog_next(&mut self, next: Option<u32>, mut messages: Vec<ServerMessage>, world: &World) -> Reply {
        let shown = next.and_then(|q| question_message(world.dialogs, q).map(|message| (q, message)));
        match shown {
            Some((q, message)) => {
                self.talk = Some(q);
                messages.push(message);
            }
            None => {
                self.talk = None;
                messages.push(ServerMessage::DialogEnded);
            }
        }
        Reply { messages, close: false }
    }

    /// `J`: learns the job of an answer when the character may (spec 45 §16). Learned: `Im02;<job>`, the skills of the
    /// job at level 1 (`JS`), its progress (`JX`), its options (`JO`), `OT<job>` when the weapon in hand is its tool,
    /// then the success question.
    fn dialog_learn(&mut self, job: u32, success: Option<u32>, failure: Option<u32>, world: &mut World) -> Reply {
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
        world.gathering.jobs.learn(id.0, job, 1, 0);
        let mut messages = vec![im_message("02", Some(job.to_string()))];
        if let Some(skills) = gather::job_skill_list(job, 1) {
            messages.push(ServerMessage::JobSkills(vec![skills]));
        }
        if let Some(gain) = world.gathering.jobs.add_xp(world.gather, id.0, job, 0) {
            messages.push(ServerMessage::JobProgress(vec![gain.progress]));
        }
        messages.extend(world.gathering.jobs.options_message(id.0, job));
        if job_tool_in_hand(world, &owner, job) {
            messages.push(ServerMessage::JobTool(Some(job)));
        }
        self.dialog_next(success, messages, world)
    }

    /// `G`: gives items of a model (`quantity` above zero) or takes them (below zero), spec 46 §6.17. Given: the sheet of
    /// the bag (`Ow`), `Im021;<quantity>~<model>`. Taken: each object of the model gives up units until the amount is
    /// gone, as the bag changes (`OR` or `OQ`), `Ow`, `Im022;<quantity>~<model>`. A model with no line is nothing.
    fn dialog_items(&mut self, model: u32, quantity: i64, world: &mut World) -> Vec<ServerMessage> {
        let Some(owner) = self.selected.and_then(|id| world.characters.get(id)).map(|c| c.name.clone()) else {
            return vec![];
        };
        if world.items.get(model).is_none() || quantity == 0 {
            return vec![];
        }
        let mut messages = Vec::new();
        if quantity > 0 {
            let amount = u32::try_from(quantity).unwrap_or(u32::MAX);
            let object = world.inventories.add(&owner, model, amount, "");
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
        if let Some(c) = self.selected.and_then(|id| world.characters.get(id)) {
            messages.push(pods_of(c, world.items, world.inventories));
        }
        let text = format!("{}~{model}", quantity.unsigned_abs());
        messages.push(im_message(if quantity > 0 { "021" } else { "022" }, Some(text)));
        messages
    }

    /// `K`: adds kamas (a negative amount takes them), spec 46 §6.17. Refused (`Im182`) when the character would have
    /// less than nothing. Done: `Im045;<amount>` (or `Im046;<amount>` when taken), then the sheet (`STATS`).
    fn dialog_kamas(&mut self, amount: i64, world: &mut World) -> Vec<ServerMessage> {
        let Some(id) = self.selected else {
            return vec![];
        };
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
            messages.push(ServerMessage::Stats(sheet(c, &worn_bonus(c, world.inventories))));
        }
        messages
    }

    /// The player of this session when it is in the game (a connection and a selected character).
    fn party_me(&self) -> Option<Player> {
        self.place?;
        Some(Player { conn: self.link?, character: self.selected? })
    }

    /// Sends each message to its connection; the ones for this session are returned as its reply.
    fn party_deliver(me: ConnId, messages: Vec<(ConnId, ServerMessage)>, world: &World) -> Vec<ServerMessage> {
        let mut mine = Vec::new();
        for (conn, message) in messages {
            if conn == me {
                mine.push(message);
            } else {
                world.presence.send_to(conn, message);
            }
        }
        mine
    }

    /// `PI<name>`: invites the character of that name, if it is in the game. Both get `PIK<from>|<to>`; a refused
    /// invitation gets `PIE<code>` (n: not in the game or oneself, a: busy, f: full group) to the one who asked.
    fn party_invite(&mut self, name: &str, world: &mut World) -> Reply {
        let Some(me) = self.party_me() else {
            return Reply::default();
        };
        let refused = |r: Refusal| Reply {
            messages: r.code().map(|c| ServerMessage::PartyInviteRefused(c.to_owned())).into_iter().collect(),
            close: false,
        };
        let Some((other_conn, other_id, other_name)) = world.presence.find_playing(name) else {
            return refused(Refusal::Unknown);
        };
        let Some(my_name) = world.characters.get(me.character).map(|c| c.name.clone()) else {
            return Reply::default();
        };
        let to = Player { conn: other_conn, character: other_id };
        if let Err(r) = world.presence.parties.invite(me, to) {
            return refused(r);
        }
        let message = ServerMessage::PartyInvited { from: my_name, to: other_name };
        world.presence.send_to(other_conn, message.clone());
        Reply { messages: vec![message], close: false }
    }

    /// `PA`: accepts the invitation this session got. Made group: both get `PCK<leader>`, `PL<leader>` and the members
    /// (`PM+`). A newcomer to a group gets the same and the others get `PM+` with the newcomer only. The inviter gets
    /// `PR` (the invitation is closed, as the game does). A group filled meanwhile: the inviter gets
    /// `PIE f` and both get `PR`.
    fn party_accept(&mut self, world: &mut World) -> Reply {
        let Some(me) = self.party_me() else {
            return Reply::default();
        };
        let inviter = world.presence.parties.inviter_of(me.conn);
        let joined = match world.presence.parties.accept(me.conn) {
            Ok(joined) => joined,
            Err(Refusal::NoInvite) => return Reply::default(),
            Err(r) => {
                if let Some(inviter) = inviter {
                    world.presence.send_to(inviter, ServerMessage::PartyInviteRefused(r.code().unwrap_or("f").into()));
                    world.presence.send_to(inviter, ServerMessage::PartyInviteClosed);
                }
                return Reply { messages: vec![ServerMessage::PartyInviteClosed], close: false };
            }
        };
        let leader_name = world.characters.get(joined.leader).map(|c| c.name.clone()).unwrap_or_default();
        let records: Vec<_> = joined.members.iter().filter_map(|p| party_record(world, p.character)).collect();
        let Some(newcomer) = party_record(world, joined.newcomer.character) else {
            return Reply::default();
        };
        let mut messages = Vec::new();
        for member in &joined.members {
            if joined.created || member.conn == joined.newcomer.conn {
                messages.push((member.conn, ServerMessage::PartyCreated(leader_name.clone())));
                messages.push((member.conn, ServerMessage::PartyLeader(joined.leader.0)));
                messages.push((member.conn, ServerMessage::PartyMembers { joined: true, members: records.clone() }));
            } else {
                messages
                    .push((member.conn, ServerMessage::PartyMembers { joined: true, members: vec![newcomer.clone()] }));
            }
        }
        if let Some(inviter) = inviter {
            messages.push((inviter, ServerMessage::PartyInviteClosed));
        }
        Reply { messages: Self::party_deliver(me.conn, messages, world), close: false }
    }

    /// `PR`: refuses the invitation this session got, or cancels the one it made. The other side gets `PR` too.
    fn party_refuse(&mut self, world: &mut World) -> Reply {
        let Some(me) = self.party_me() else {
            return Reply::default();
        };
        let Some(other) = world.presence.parties.refuse(me.conn) else {
            return Reply::default();
        };
        world.presence.send_to(other, ServerMessage::PartyInviteClosed);
        Reply { messages: vec![ServerMessage::PartyInviteClosed], close: false }
    }

    /// `PV`: leaves the group. `PV<character>` (leader only) takes that member out. Everyone left in the group is
    /// told (`PM-`, `PL` when the lead changed, `PV` when the group ended for one of them).
    fn party_leave(&mut self, target: Option<i64>, world: &mut World) -> Reply {
        let Some(me) = self.party_me() else {
            return Reply::default();
        };
        let departure = match target {
            None => world.presence.parties.leave(me.conn),
            Some(id) => world.presence.parties.expel(me.conn, CharacterId(id)),
        };
        let Some(departure) = departure else {
            return Reply::default();
        };
        Reply { messages: Self::party_deliver(me.conn, departure_messages(&departure), world), close: false }
    }

    /// `BM$|<text>|`: the group channel. Only the members hear it, the speaker included (its line comes back as the
    /// reply). Outside a group it says nothing.
    fn speak_group(&mut self, text: &str, world: &mut World) -> Reply {
        let Some(me) = self.party_me() else {
            return Reply::default();
        };
        let (Some(text), Some(c)) = (chat_text(text), world.characters.get(me.character)) else {
            return Reply::default();
        };
        if world.presence.parties.group(me.conn).is_none() {
            return Reply::default();
        }
        let message = ServerMessage::Chat(ChatMessage {
            channel: "$".into(),
            id: c.id.0,
            name: c.name.clone(),
            text,
            extra: vec![],
        });
        let messages = world
            .presence
            .parties
            .group_conns(me.conn)
            .into_iter()
            .map(|conn| (conn, message.clone()))
            .collect::<Vec<_>>();
        Reply { messages: Self::party_deliver(me.conn, messages, world), close: false }
    }

    /// `BM*|<text>|`: the map channel. Everyone on the map hears it, the speaker included (as the game does).
    /// The other channels are not handled yet (spec 41 §4f) and get no answer.
    fn speak(&mut self, channel: char, text: &str, world: &mut World) -> Reply {
        if channel == '$' {
            return self.speak_group(text, world);
        }
        let (Some(id), Some(_), '*') = (self.selected, self.place, channel) else {
            return Reply::default();
        };
        let (Some(text), Some(c)) = (chat_text(text), world.characters.get(id)) else {
            return Reply::default();
        };
        let message = ServerMessage::Chat(ChatMessage {
            channel: String::new(),
            id: c.id.0,
            name: c.name.clone(),
            text,
            extra: vec![],
        });
        if let Some(conn) = self.link {
            world.presence.send_to_others(conn, message.clone());
        }
        Reply { messages: vec![message], close: false }
    }

    /// `BM<name>|<text>|`: private message to the character of that name, if it is in the game on any map. It gets
    /// `cMKF` (from the sender) and the speaker gets `cMKT` (with the target's name). Without such a character the
    /// speaker gets `cMEf<name>` (spec 41 §4f).
    fn whisper(&mut self, name: &str, text: &str, world: &mut World) -> Reply {
        let (Some(id), Some(_)) = (self.selected, self.place) else {
            return Reply::default();
        };
        let (Some(text), Some(me)) = (chat_text(text), world.characters.get(id)) else {
            return Reply::default();
        };
        let (sender_id, sender_name) = (me.id.0, me.name.clone());
        let Some((target_conn, target_id, target_name)) = world.presence.find_playing(name) else {
            return Reply { messages: vec![ServerMessage::WhisperRefused(name.to_owned())], close: false };
        };
        let received =
            ChatMessage { channel: "F".into(), id: sender_id, name: sender_name, text: text.clone(), extra: vec![] };
        world.presence.send_to(target_conn, ServerMessage::Chat(received));
        let echo = ChatMessage { channel: "T".into(), id: target_id.0, name: target_name, text, extra: vec![] };
        Reply { messages: vec![ServerMessage::Chat(echo)], close: false }
    }

    /// The ticket works once: it is taken out of the store whatever the answer. It must be for this server.
    fn ticket(&mut self, text: &str, tickets: &mut TicketStore) -> Reply {
        let refused = Reply { messages: vec![ServerMessage::TicketRefused], close: true };
        if self.account.is_some() {
            return refused;
        }
        match tickets.take(text) {
            Some(grant) if grant.server == self.server => {
                self.account = Some(grant.account);
                Reply { messages: vec![ServerMessage::TicketAccepted("0".into())], close: false }
            }
            _ => refused,
        }
    }
}

fn summary(c: &Character, server: ServerId) -> CharacterSummary {
    CharacterSummary {
        id: c.id,
        name: c.name.clone(),
        level: c.level,
        sprite: figure(c),
        colors: c.colors,
        equipment: String::new(),
        merchant: false,
        server,
        rest: vec!["0".into()],
    }
}

fn selected(c: &Character, inventories: &Inventories) -> SelectedCharacter {
    SelectedCharacter {
        id: c.id,
        name: c.name.clone(),
        level: c.level,
        breed: i32::from(c.breed.0),
        gender: c.gender,
        sprite: figure(c),
        colors: c.colors,
        inventory: CarriedItem::write_list(&inventories.of(&c.name)),
    }
}

/// `SL`: the spells the character knows when it enters the game, at level 1 (the starting spells of its class, with
/// their places on the bar). Empty without a spell folder.
fn learned(world: &World, c: &Character) -> ServerMessage {
    let spells = world
        .spells
        .classes
        .of(c.breed.0)
        .iter()
        .map(|s| LearnedSpell { id: s.spell, level: s.level, position: format!("{:x}", s.place) })
        .collect();
    ServerMessage::Spells(spells)
}

/// Figure (look) of a character: the class times ten, plus one for the female (the client's own rule, `ui.rs`).
/// The record of a member in the group panel (`PM`): id, name, figure, the three colors (-1 for none), items (none in
/// this rule), life and the most it has, level, then initiative and prospecting at 100 and the side 0. The most life is
/// the base and the level's gain, without the worn bonus (not read here).
fn party_record(world: &World, character: CharacterId) -> Option<PartyMember> {
    let c = world.characters.get(character)?;
    let max_life = START_LIFE + 5 * (i64::from(c.level) - 1).max(0);
    let life = c.life.unwrap_or(max_life).min(max_life);
    let color = |k: usize| c.colors[k].0.map_or(-1, i64::from).to_string();
    Some(PartyMember {
        fields: vec![
            c.id.0.to_string(),
            c.name.clone(),
            figure(c).0.to_string(),
            color(0),
            color(1),
            color(2),
            String::new(),
            format!("{life},{max_life}"),
            c.level.to_string(),
            "100".into(),
            "100".into(),
            "0".into(),
        ],
    })
}

/// The figure of a character on the map: its class and sex, but a ghost (energy 0) has the ghost figure and a dead one
/// (energy `energy::DEAD`) the class with a 3 in place of the sex (spec 41 §23).
fn figure(c: &Character) -> SpriteId {
    match c.energy {
        0 => SpriteId(GHOST_FIGURE),
        energy::DEAD => SpriteId(u32::from(c.breed.0) * 10 + 3),
        _ => SpriteId(u32::from(c.breed.0) * 10 + u32::from(c.gender)),
    }
}

/// The figure of a ghost (spec 41 §23).
const GHOST_FIGURE: u32 = 8004;

/// The energy a character gets back from the phoenix statue (spec 41 §23).
const REVIVE_ENERGY: i64 = 1000;

/// The phoenix statue that brings a ghost back: the map and the cell of it (spec 41 §23).
const PHOENIX_STATUE: (u32, i32) = (8534, 252);

/// The body of a character as the others on its map see it: its figure, at its cell.
fn body(c: &Character, cell: i32) -> Actor {
    Actor::character(
        c.id.0,
        &c.name,
        c.breed.0,
        c.gender,
        CellId(cell as u16),
        ENTRY_DIRECTION,
        figure(c),
        c.colors,
        &[],
    )
}

/// The packets of a character that the game kills by energy (spec 41 §23): the orientation is blocked and its death
/// packet comes; the others on its map see its figure change, except the connection of the character.
fn death_messages(world: &World, hero: i64, map: u32, cell: i32) -> Vec<ServerMessage> {
    if let Some(c) = world.characters.get(CharacterId(hero)) {
        let change = ServerMessage::MapActors(vec![ActorChange::Change(body(c, cell))]);
        world.presence.send_to_map(map, world.presence.fight_conn(hero), change);
    }
    vec![ServerMessage::AccountRights("3K".into()), ServerMessage::Dead]
}

/// The packets that tell a character its state when it enters its map (spec 41 §23): the dead one gets the death packets,
/// the ghost the orientation block.
fn state_messages(c: &Character) -> Vec<ServerMessage> {
    match c.energy {
        0 => vec![ServerMessage::AccountRights("6bk".into())],
        energy::DEAD => vec![ServerMessage::AccountRights("3K".into()), ServerMessage::Dead],
        _ => Vec::new(),
    }
}

/// Life, action points and movement points of a level 1 character, the same for the twelve classes (read from the
/// game's character rules: life 50 plus 5 per level above 1, 6 AP, 3 MP, and 1 more AP from level 100).
const START_LIFE: i64 = 50;
const START_AP: i64 = 6;
const START_MP: i64 = 3;

/// What the objects worn by the character add to its sheet: the characteristic effects of each one worn.
fn worn_bonus(c: &Character, inventories: &Inventories) -> Bonus {
    let mut bonus = Bonus::default();
    for item in inventories.of(&c.name).iter().filter(|i| i.worn()) {
        bonus += Bonus::of_effects(&item.effects);
    }
    bonus
}

/// The sheet of the character for a fight or the map: its life now (after the last fight, full at first), its life at
/// most, its AP, MP and prospection with what the worn objects give.
fn hero_of(c: &Character, worn: &Bonus) -> Hero {
    let level = i64::from(c.level.max(1));
    // Vitality adds to the life at most, as the game does (its fighter: base life plus the vitality stat).
    let max_life = START_LIFE + 5 * (level - 1) + worn.life + worn.traits[1];
    let ap = base_ap(c) + worn.ap;
    let life = c.life.unwrap_or(max_life).min(max_life);
    Hero {
        life,
        max_life,
        ap,
        mp: START_MP + worn.mp,
        prospecting: i64::from(fight::PROSPECTION) + worn.prospecting,
        stats: worn.stats.clone(),
        line: fighter_line(c, worn, level, life),
    }
}

/// The character's fighter line for a fight (spec 43 R8-O1). The record keeps neither
/// the alignment, the grade, the wings, the dishonour nor the equipment text, so those are written as `0`, no wings,
/// no dishonour and an empty text; the characteristics are only what the worn objects give (the base is not kept).
fn fighter_line(c: &Character, worn: &Bonus, level: i64, life: i64) -> HeroLine {
    let effects = [111, 128, 214, 210, 213, 211, 212, 160, 161];
    HeroLine {
        cell: 0,
        id: 0,
        name: c.name.clone(),
        class: i32::from(c.breed.0),
        figure: figure(c).0 as i32,
        size: 100,
        sex: i32::from(c.gender),
        level: level as i32,
        alignment: 0,
        grade: 0,
        show_wings: false,
        dishonoured: false,
        colors: c.colors.map(|color| color.0),
        stuff: String::new(),
        life,
        stats: effects.map(|effect| worn.stats.get(effect)),
        team: 0,
        mount: None,
    }
}

/// AP of a turn without objects: 6, and 7 from level 100.
fn base_ap(c: &Character) -> i64 {
    START_AP + i64::from(c.level.max(1) >= 100)
}

/// The sheet (`As`) sent when the character enters the map, fights or wears and takes objects: life, action and movement
/// points, its kamas, and the equipment part of each stat.
fn sheet(c: &Character, worn: &Bonus) -> Stats {
    let hero = hero_of(c, worn);
    Stats::minimal((hero.life, hero.max_life), base_ap(c), START_MP, i64::try_from(c.kamas).unwrap_or(i64::MAX))
        .with_energy(c.energy, energy::MAX_ENERGY)
        .with_equipment(&worn.equipment())
}

/// Pods of the game: 1000, 5 more per point of strength, and 9000 more on top.
/// The base strength and the jobs are not kept by the server yet, so only the strength of the worn objects counts.
const POD_BASE: i64 = 1000;
const POD_EXTRA: i64 = 9000;

/// `Ow<used>|<max>`: the weight the character carries (the weight of each model times its quantity, `itens.txt`) and
/// its maximum with the strength the worn objects give.
fn pods_of(c: &Character, items: &ItemTable, inventories: &Inventories) -> ServerMessage {
    let used = inventories
        .of(&c.name)
        .iter()
        .map(|i| items.get(i.model).map_or(0, |m| i64::from(m.weight)) * i64::from(i.quantity))
        .sum();
    let strength = worn_bonus(c, inventories).traits[0];
    let max = (POD_BASE + 5 * strength).max(POD_BASE) + POD_EXTRA;
    ServerMessage::Pods { used, max }
}

/// The sheet packets of a character after a gathering (spec 45 §13.2): the pods, and with `with_stats` the sheet
/// (`STATS`) before them. Empty for a character that is not known.
pub(crate) fn gather_sheet(
    characters: &Characters,
    items: &ItemTable,
    id: i64,
    with_stats: bool,
    inventories: &Inventories,
) -> Vec<ServerMessage> {
    let Some(c) = characters.get(CharacterId(id)) else { return Vec::new() };
    let mut out = Vec::new();
    if with_stats {
        out.push(ServerMessage::Stats(sheet(c, &worn_bonus(c, inventories))));
    }
    out.push(pods_of(c, items, inventories));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::effect;
    use retro_game::pathfinding::{compress, find_path, PathOptions};
    use retro_game::synthetic;
    use retro_protocol::ids::{BreedId, Color, Gender};
    use retro_protocol::path::{Direction, Step};
    use server_common::random::Random;
    use server_common::tickets::Grant;

    const SERVER: ServerId = ServerId(601);

    /// What the tests own: the characters, the maps, the NPCs, the dialogs, the places, the tickets, and the start place.
    struct Realm {
        characters: Characters,
        maps: MapIndex,
        npcs: Npcs,
        monsters: Monsters,
        dialogs: Dialogs,
        shops: Shops,
        spells: Spells,
        places: Places,
        presence: Presence,
        items: ItemTable,
        inventories: Inventories,
        fights: Fights,
        store: TicketStore,
        rng: Random,
        start: (u32, i32),
        levels: Levels,
        now: u64,
        gathering: Gathering,
        gather: GatherTable,
        recipes: Recipes,
        clock_ms: u64,
    }

    impl Realm {
        /// Characters from `text`; maps 1001 and 1002 without grids; the start place is 1001:200.
        fn new(text: &str) -> Self {
            Realm {
                characters: Characters::parse(text).unwrap(),
                maps: MapIndex::with(&[(1001, "synthetic", "ab"), (1002, "synthetic", "")]),
                npcs: Npcs::default(),
                monsters: Monsters::default(),
                dialogs: Dialogs::default(),
                shops: Shops::default(),
                spells: Spells::default(),
                levels: Levels::default(),
                places: Places::default(),
                presence: Presence::default(),
                items: ItemTable::default(),
                inventories: Inventories::default(),
                fights: Fights::default(),
                store: TicketStore::default(),
                rng: Random::with_seed(5),
                start: (1001, 200),
                gathering: Gathering::default(),
                gather: GatherTable::default(),
                recipes: Recipes::default(),
                clock_ms: 0,
                now: 0,
            }
        }

        fn handle(&mut self, s: &mut Session, line: &str) -> Reply {
            let mut world = World {
                characters: &mut self.characters,
                maps: &self.maps,
                npcs: &self.npcs,
                monsters: &self.monsters,
                now: self.now,
                dialogs: &self.dialogs,
                shops: &self.shops,
                spells: &self.spells,
                levels: &self.levels,
                start: self.start,
                places: &self.places,
                presence: &mut self.presence,
                items: &self.items,
                inventories: &mut self.inventories,
                fights: &mut self.fights,
                gathering: &mut self.gathering,
                gather: &self.gather,
                recipes: &self.recipes,
                clock_ms: self.clock_ms,
            };
            s.handle(line, &mut world, &mut self.store)
        }

        /// A ticket for `account` on `server`.
        fn ticket(&mut self, account: &str, server: ServerId) -> String {
            let grant = Grant { account: account.into(), server };
            self.store.issue(grant, &mut self.rng).0
        }

        fn place_of(&self, id: i64) -> Option<(u32, i32)> {
            self.places.lock().unwrap().get(&CharacterId(id)).copied()
        }
    }

    /// A session of `account` with Bow (character 1) in the game, after `GC1` and `GI`.
    fn enter(realm: &mut Realm) -> Session {
        let mut s = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut s, &format!("AT{ticket}"));
        realm.handle(&mut s, "AS1");
        realm.handle(&mut s, "GC1");
        realm.handle(&mut s, "GI");
        s
    }

    /// A realm whose only character (Bow, no place) starts on the first synthetic map, with that map's grid.
    fn walking() -> (Realm, Grid, i32) {
        let synth = synthetic::maps().remove(0);
        let grid = Grid::from_cells(synth.plain.width, synth.plain.height, &synth.plain.cells);
        let map = synth.plain.id;
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        realm.maps = MapIndex::with(&[(map, "synthetic", "ab")]);
        realm.maps.set_grid(map, grid.clone());
        realm.start = (map, synth.input);
        (realm, grid, synth.input)
    }

    /// Neighbours of `from` that exist on the grid: (direction, cell, walkable).
    fn neighbours(grid: &Grid, from: i32) -> Vec<(u8, i32, bool)> {
        (0..8u8)
            .filter_map(|d| {
                let n = grid.neighbor(from, d, false);
                grid.cell(n)?;
                Some((d, n, grid.walkable(n, false)))
            })
            .collect()
    }

    /// The walk of the client to `to`: shortest path, compressed (what the client sends in `GA001`).
    fn walk_to(grid: &Grid, from: i32, to: i32) -> MovePath {
        let cells = find_path(grid, from, to, &PathOptions::default()).unwrap();
        compress(grid, from, &cells, false).unwrap()
    }

    #[test]
    fn greeting_is_game_hello() {
        assert_eq!(Session::new(SERVER).greeting(), ServerMessage::GameHello);
    }

    #[test]
    fn nothing_is_answered_before_the_ticket() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        let mut s = Session::new(SERVER);
        assert_eq!(realm.handle(&mut s, "AL"), Reply::default());
        assert_eq!(realm.handle(&mut s, "AS1"), Reply::default());
    }

    #[test]
    fn game_is_created_with_the_map_then_the_character_is_an_actor() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\nconta:Breeze:4:1:1:-1:-1:-1:1002:44\n");
        let mut s = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut s, &format!("AT{ticket}"));
        assert_eq!(realm.handle(&mut s, "GC1"), Reply::default(), "no character chosen yet");
        realm.handle(&mut s, "AS1");
        let created = realm.handle(&mut s, "GC1").messages;
        assert_eq!(
            created,
            vec![
                ServerMessage::GameCreated { state: 1, name: "Bow".into() },
                ServerMessage::MapData {
                    map: MapId(1001),
                    data: MapDate("synthetic".into()),
                    key: MapKey("ab".into())
                },
            ]
        );
        let entered = realm.handle(&mut s, "GI").messages;
        let [ServerMessage::MapActors(changes), ServerMessage::Stats(sheet), ServerMessage::Pods { .. }, ServerMessage::Spells(_), ServerMessage::MapComplete] =
            &entered[..]
        else {
            panic!("expected the actor, the sheet and GDK, got {entered:?}");
        };
        let [ActorChange::Enter(actor)] = &changes[..] else { panic!("one actor, got {changes:?}") };
        assert_eq!((actor.id(), actor.cell()), (Some(1), Some(CellId(200))));
        // the figure is the class times ten plus the gender (Bow: class 2, male); the sheet has the start values
        assert_eq!(actor.sprite().map(|s| s.sprite), Some(SpriteId(20)));
        // Bow is level 5: 50 life plus 5 per level above 1
        assert_eq!(sheet, &Stats::minimal((70, 70), START_AP, START_MP, 0));
        // messages after entering get no answer and do not close the connection
        assert_eq!(realm.handle(&mut s, "GA001;1;1;x"), Reply::default());
    }

    #[test]
    fn the_npcs_of_the_map_come_after_the_character_as_actors() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        // invented NPC lines: one on the map the character enters, one on the other map
        realm.npcs =
            Npcs::parse("1001:250:2:7001:7101:100:1:-1:-1:-1:,,,,:-1\n1002:10:0:7002:7102:100:0:-1:-1:-1:,,,,:-1\n")
                .unwrap();
        let mut s = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut s, &format!("AT{ticket}"));
        realm.handle(&mut s, "AS1");
        realm.handle(&mut s, "GC1");
        let entered = realm.handle(&mut s, "GI").messages;
        let [ServerMessage::MapActors(changes), ServerMessage::Stats(_), ServerMessage::Pods { .. }, ServerMessage::Spells(_), ServerMessage::MapComplete] =
            &entered[..]
        else {
            panic!("expected the actors, the sheet and GDK, got {entered:?}");
        };
        let [ActorChange::Enter(me), ActorChange::Enter(npc)] = &changes[..] else {
            panic!("the character then the NPC of the map, got {changes:?}")
        };
        assert_eq!(me.id(), Some(1));
        assert_eq!(
            (npc.id(), npc.cell(), npc.kind()),
            (Some(-1), Some(CellId(250)), Some(retro_protocol::map::ActorKind::Npc))
        );
    }

    /// A second group on the synthetic map (the same invented monsters), next to the first one: (map, its cell).
    fn second_group(realm: &Realm) -> (u32, i32) {
        let map = realm.start.0;
        let cell = realm.monsters.group(map, 1, 0, &realm.maps, &Npcs::default()).expect("a second group").cell;
        (map, cell)
    }

    #[test]
    fn walking_onto_the_second_group_starts_the_fight_with_it() {
        let (mut realm, grid, from, _group) = group_realm();
        let (map, second) = second_group(&realm);
        let (tx1, _rx1) = std::sync::mpsc::channel();
        realm.presence.open(1, tx1);
        let mut s1 = log_in(&mut realm, 1);
        realm.handle(&mut s1, "GI");
        realm.handle(&mut s1, &format!("GA001{}", walk_to(&grid, from, second)));
        let fought = realm.handle(&mut s1, "GKK1").messages;
        let [ServerMessage::MapActors(gone), ServerMessage::FightJoined(_), ..] = &fought[..] else {
            panic!("the fight with the second group, got {fought:?}")
        };
        assert_eq!(gone, &vec![ActorChange::Leave(crate::monsters::group_id(1))]);
        assert!(realm.presence.group_hidden(map, crate::monsters::group_id(1)));
        assert!(!realm.presence.group_hidden(map, GROUP_ID), "the first group stays on the map");
    }

    #[test]
    fn a_won_group_comes_back_after_the_respawn_time_as_a_new_composition_and_the_map_hears_it() {
        let (mut realm, _grid, _from, _group) = group_realm();
        let map = realm.start.0;
        let (tx, rx) = std::sync::mpsc::channel();
        realm.presence.open(77, tx);
        let watcher = retro_protocol::map::Actor::character(
            9,
            "Watcher",
            2,
            0,
            CellId(200),
            1,
            retro_protocol::ids::SpriteId(2),
            [Color::NONE; 3],
            &[],
        );
        realm.presence.enter(77, map, CharacterId(9), watcher);
        realm.presence.group_won(map, GROUP_ID, 100, 120);
        assert!(realm.presence.group_hidden(map, GROUP_ID), "gone while it respawns");
        let npcs = Npcs::default();
        assert!(respawn_groups(219, &realm.monsters, &realm.maps, &npcs, &mut realm.presence).is_empty());
        assert_eq!(
            respawn_groups(220, &realm.monsters, &realm.maps, &npcs, &mut realm.presence),
            vec![(map, GROUP_ID)]
        );
        assert!(!realm.presence.group_hidden(map, GROUP_ID));
        assert_eq!(realm.presence.group_generation(map, GROUP_ID), 1);
        let expected = realm.monsters.group(map, 0, 1, &realm.maps, &npcs).expect("the new composition").actor;
        let heard: Vec<ServerMessage> = rx.try_iter().collect();
        assert!(
            heard
                .iter()
                .any(|m| matches!(m, ServerMessage::MapActors(c) if c == &vec![ActorChange::Enter(expected.clone())])),
            "the watcher hears the group back: {heard:?}"
        );
    }

    /// The synthetic map with a monster group on it (invented monsters 9001 and 9002); the character stands at `from`.
    fn group_realm() -> (Realm, Grid, i32, i32) {
        let (mut realm, grid, from) = walking();
        let map = realm.start.0;
        let table = crate::monsters::Table::parse(
            "9001:1:7001:100:a1120a:-1:501c1c:3\n9002:1:7002:120:ffffff:-1:-1:4\n",
            &format!("{map}:3:3:-1:8:9001,1|9002,1\n"),
        )
        .unwrap()
        .with_sheets("9001:1:3:50:6:3:10:0,0,0,0,0,0,0:\n9002:1:4:60:6:3:5:0,0,0,0,0,0,0:\n")
        .unwrap()
        .with_rewards("9001:1:200:50:70\n9002:1:300:10:10\n")
        .unwrap();
        realm.monsters = Monsters::place(&table, &realm.maps, &Npcs::default());
        let group = realm.monsters.group(map, 0, 0, &realm.maps, &Npcs::default()).map(|g| g.cell).unwrap();
        (realm, grid, from, group)
    }

    /// Account, game and map of a linked connection (the content request is left to the caller).
    fn log_in(realm: &mut Realm, conn: u64) -> Session {
        let mut s = Session::linked(SERVER, conn);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut s, &format!("AT{ticket}"));
        realm.handle(&mut s, "AS1");
        realm.handle(&mut s, "GC1");
        s
    }

    #[test]
    fn walking_onto_the_group_starts_the_fight_and_the_others_stop_seeing_the_group() {
        let (mut realm, grid, from, group) = group_realm();
        // a table where the win of this fight takes the character up a level (Bow is level 5, with 40 experience)
        realm.levels = Levels::parse("1:0\n2:10\n3:20\n4:30\n5:40\n6:50\n7:60\n8:70\n9:80\n10:90\n").unwrap();
        let map = realm.start.0;
        let (tx1, _rx1) = std::sync::mpsc::channel();
        realm.presence.open(1, tx1);
        let (tx2, rx2) = std::sync::mpsc::channel();
        realm.presence.open(2, tx2);
        let mut s1 = log_in(&mut realm, 1);
        realm.handle(&mut s1, "GI");
        let mut s2 = log_in(&mut realm, 2);
        realm.handle(&mut s2, "GI");

        let walk = realm.handle(&mut s1, &format!("GA001{}", walk_to(&grid, from, group))).messages;
        assert!(matches!(walk[0], ServerMessage::Movement { action: 1, .. }), "{walk:?}");
        let fought = realm.handle(&mut s1, "GKK1").messages;
        let [ServerMessage::MapActors(gone), ServerMessage::FightJoined(join), ServerMessage::FightPlaces(places), ServerMessage::MapActors(gm), ServerMessage::FightCells(cells)] =
            &fought[..]
        else {
            panic!("join, places, the fighters' lines and cells after the group leaves, got {fought:?}")
        };
        assert_eq!(gone, &vec![ActorChange::Leave(GROUP_ID)]);
        assert_eq!(gm.len(), cells.len(), "one `+` line for each fighter (spec 43, R8-O2)");
        assert!(gm.iter().all(|a| matches!(a, ActorChange::Raw(s) if s.starts_with('+'))), "{gm:?}");
        assert_eq!((join.state, join.kind, join.time_ms), (2, 4, 45_000));
        assert_eq!(
            cells.len(),
            1 + realm.monsters.group(map, 0, 0, &realm.maps, &Npcs::default()).map_or(0, |g| g.members.len()),
            "the character and the monsters"
        );
        assert_eq!(cells[0], (1, CellId(group as u16)));
        assert!(realm.presence.group_hidden(map, GROUP_ID));

        // the other connection on the map sees the character and the group leave
        let heard: Vec<ServerMessage> = rx2.try_iter().collect();
        assert!(heard.contains(&ServerMessage::MapActors(vec![ActorChange::Leave(1)])), "{heard:?}");
        assert!(heard.contains(&ServerMessage::MapActors(vec![ActorChange::Leave(GROUP_ID)])), "{heard:?}");

        // a character entering the map later gets no group
        // a second character, not in the fight (the first one comes back into it, spec 41 §8)
        realm.characters = Characters::parse("conta:Bow:2:0:5:-1:-1:-1\nconta:Belle:2:0:5:-1:-1:-1\n").unwrap();
        let mut s3 = log_in_as(&mut realm, 3, 2);
        let entered = realm.handle(&mut s3, "GI").messages;
        let [ServerMessage::MapActors(changes), ..] = &entered[..] else { panic!("{entered:?}") };
        assert!(!changes.iter().any(|c| matches!(c, ActorChange::Enter(a) if a.id() == Some(GROUP_ID))));

        // while in the fight: walking is refused, a cell of the other team or of a monster is refused, a cell of
        // the own team is taken, and ready starts the turns once
        assert_eq!(
            realm.handle(&mut s1, &format!("GA001{}", walk_to(&grid, from, group))).messages,
            vec![ServerMessage::ActionRefused]
        );
        let own = join_places(&places.teams[0]);
        assert_eq!(realm.handle(&mut s1, &format!("Gp{}", cells[1].1 .0)).messages, vec![]);
        let mine = own.iter().copied().find(|c| *c != group).expect("a second cell of the team");
        assert_eq!(
            realm.handle(&mut s1, &format!("Gp{mine}")).messages,
            vec![ServerMessage::FightCells(vec![(1, CellId(mine as u16))])]
        );
        let started = realm.handle(&mut s1, "GR1").messages;
        assert_eq!(started[0], ServerMessage::FighterReady { ready: true, id: 1 });
        assert_eq!(started[2], ServerMessage::FightStarted);
        let monsters =
            realm.monsters.group(map, 0, 0, &realm.maps, &Npcs::default()).map_or(0, |g| g.members.len()) as i64;
        // the monsters play by initiative (not by their place in the group): the character first, then each monster once
        let ServerMessage::TurnOrder(order) = &started[3] else { panic!("turn order, got {:?}", started[3]) };
        let mut rest: Vec<i64> = order.iter().skip(1).copied().collect();
        rest.sort_unstable_by(|a, b| b.cmp(a));
        assert_eq!(order[0], 1);
        assert_eq!(rest, (0..monsters).map(|i| -2000 - i).collect::<Vec<i64>>());
        assert_eq!(started[5], ServerMessage::TurnStarted { id: 1, time_ms: 30_000 });
        assert!(realm.handle(&mut s1, "GR1").messages.is_empty());

        // the character passes its turn: the monsters play (walk, hit) and the turn comes back to the character
        let passed = realm.handle(&mut s1, "Gt").messages;
        assert_eq!(passed.first(), Some(&ServerMessage::TurnFinished(1)), "{passed:?}");
        assert!(passed.iter().any(|m| matches!(m, ServerMessage::TurnStarted { id, .. } if *id < 0)), "{passed:?}");
        assert_eq!(passed.last(), Some(&ServerMessage::TurnStarted { id: 1, time_ms: 30_000 }), "{passed:?}");

        // the character casts on the one monster left alive (next to it): the fight ends (GE) and it goes back to the map
        let monster_cell = grid.neighbor(mine, 1, true);
        let fight = realm.fights.get_mut(s1.fight.expect("the fight goes on")).expect("the fight goes on");
        for f in fight.fighters.iter_mut().filter(|f| f.team == 1) {
            f.life = 0;
        }
        let target = fight.fighters.iter_mut().find(|f| f.team == 1).expect("a monster");
        target.cell = monster_cell;
        target.life = 10;
        let won = realm.handle(&mut s1, &format!("GA3007;{monster_cell}")).messages;
        assert!(won.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })), "{won:?}");
        assert!(matches!(won.last(), Some(ServerMessage::MapData { .. })), "{won:?}");
        assert!(s1.fight.is_none(), "the fight is over");
        // the end (GE) carries Bow's line and the experience it won; then the level up (AN from 6) and the new sheet (As)
        let raw = won
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightEnded { raw, .. } => Some(raw.clone()),
                _ => None,
            })
            .expect("the end");
        let end = retro_protocol::fight::read_fight_end(&raw).expect("the end reads back");
        assert_eq!(end.entries[0].name, "Bow", "{raw}");
        assert!(end.entries[0].xp_won > 0 && end.entries[0].kamas_won >= 0, "{raw}");
        let at = |f: fn(&ServerMessage) -> bool| won.iter().position(f).expect("the message");
        let ge = at(|m| matches!(m, ServerMessage::FightEnded { .. }));
        let an = at(|m| matches!(m, ServerMessage::LevelUp(6)));
        let sheet = at(|m| matches!(m, ServerMessage::Stats(_)));
        assert!(ge < an && an < sheet, "{won:?}");
    }

    /// The group realm with three characters of the account: Bow (1), Belle (2) and Chris (3), all at the start.
    fn three_heroes() -> (Realm, Grid, i32, i32) {
        let (mut realm, grid, from, group) = group_realm();
        realm.characters =
            Characters::parse("conta:Bow:2:0:5:-1:-1:-1\nconta:Belle:2:0:5:-1:-1:-1\nconta:Chris:2:0:5:-1:-1:-1\n")
                .unwrap();
        (realm, grid, from, group)
    }

    /// Account and game of a linked connection with the character `id` of the account.
    fn log_in_as(realm: &mut Realm, conn: u64, id: i64) -> Session {
        let mut s = Session::linked(SERVER, conn);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut s, &format!("AT{ticket}"));
        realm.handle(&mut s, &format!("AS{id}"));
        realm.handle(&mut s, "GC1");
        s
    }

    fn ending_of(messages: &[ServerMessage]) -> retro_protocol::fight::FightEnd {
        let raw = messages
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightEnded { raw, .. } => Some(raw.clone()),
                _ => None,
            })
            .expect("a GE");
        retro_protocol::fight::read_fight_end(&raw).expect("the end reads back")
    }

    #[test]
    fn a_second_character_joins_the_placement_and_the_fight_starts_when_all_are_ready() {
        let (mut realm, grid, from, group) = three_heroes();
        let (tx1, rx1) = std::sync::mpsc::channel();
        realm.presence.open(1, tx1);
        let (tx2, _rx2) = std::sync::mpsc::channel();
        realm.presence.open(2, tx2);
        let (tx3, rx3) = std::sync::mpsc::channel();
        realm.presence.open(3, tx3);
        let mut s1 = log_in_as(&mut realm, 1, 1);
        realm.handle(&mut s1, "GI");
        let mut s2 = log_in_as(&mut realm, 2, 2);
        realm.handle(&mut s2, "GI");
        let mut s3 = log_in_as(&mut realm, 3, 3);
        realm.handle(&mut s3, "GI");

        realm.handle(&mut s1, &format!("GA001{}", walk_to(&grid, from, group)));
        let fought = realm.handle(&mut s1, "GKK1").messages;
        assert!(fought.iter().any(|m| matches!(m, ServerMessage::FightJoined(_))), "{fought:?}");

        // the second character joins during the placement: its join, the places and the cells of the fight
        let joined = realm.handle(&mut s2, "GA903;1").messages;
        let [ServerMessage::FightJoined(join), ServerMessage::FightPlaces(places), ServerMessage::MapActors(gm), ServerMessage::FightCells(cells)] =
            &joined[..]
        else {
            panic!("join, places, the fighters' lines and cells, got {joined:?}")
        };
        assert_eq!(gm.len(), cells.len(), "the character and each monster, the joiner included");
        assert_eq!((join.state, join.kind), (2, 4));
        let mine = cells.iter().find(|(id, _)| *id == 2).expect("the second character has a cell").1 .0 as i32;
        assert!(join_places(&places.teams[0]).contains(&mine), "a cell of its team");
        assert_ne!(cells[0].1 .0 as i32, mine, "not the cell of the first character");
        // the first character hears the new one; the map hears the second one leave
        let heard: Vec<ServerMessage> = rx1.try_iter().collect();
        assert!(heard.contains(&ServerMessage::FightCells(vec![(2, CellId(mine as u16))])), "{heard:?}");
        let heard3: Vec<ServerMessage> = rx3.try_iter().collect();
        assert!(heard3.contains(&ServerMessage::MapActors(vec![ActorChange::Leave(2)])), "{heard3:?}");
        // a character already in a fight cannot be asked to join again
        assert_eq!(realm.handle(&mut s2, "GA903;1").messages, vec![ServerMessage::ActionRefused]);

        // ready: the first alone does not start the fight; the second one does
        assert_eq!(realm.handle(&mut s1, "GR1").messages, vec![ServerMessage::FighterReady { ready: true, id: 1 }]);
        let started = realm.handle(&mut s2, "GR1").messages;
        assert_eq!(started[0], ServerMessage::FighterReady { ready: true, id: 2 });
        assert_eq!(started[2], ServerMessage::FightStarted);
        let ServerMessage::TurnOrder(order) = &started[3] else { panic!("turn order, got {:?}", started[3]) };
        assert_eq!(order[..2], [1, 2], "the characters play in the order they joined");
        assert!(started.contains(&ServerMessage::TurnStarted { id: 1, time_ms: 30_000 }));
        assert!(rx1.try_iter().any(|m| m == ServerMessage::FightStarted));
        // after the start a third character is refused
        assert_eq!(realm.handle(&mut s3, "GA903;1").messages, vec![ServerMessage::ActionRefused]);

        // the turns alternate: the second character cannot pass on the first one's turn
        assert!(realm.handle(&mut s2, "Gt").messages.is_empty());
        let passed = realm.handle(&mut s1, "Gt").messages;
        assert!(passed.contains(&ServerMessage::TurnStarted { id: 2, time_ms: 30_000 }), "{passed:?}");

        // the monsters fall: the second character's pass ends the fight for both
        let id = realm.fights.find_by_hero(1).expect("the fight");
        for f in realm.fights.get_mut(id).unwrap().fighters.iter_mut().filter(|f| f.team == 1) {
            f.life = 0;
        }
        let ended = realm.handle(&mut s2, "Gt").messages;
        let end = ending_of(&ended);
        assert_eq!(end.me, 2, "the header names the one it is for");
        assert_eq!(end.entries.iter().map(|e| e.id).collect::<Vec<_>>(), vec![1, 2], "one entry per character");
        assert!(end.entries[0].xp_won > 0 && end.entries[0].xp_won == end.entries[1].xp_won, "{end:?}");
        assert!(end.entries.iter().all(|e| e.kamas_won >= 10), "{end:?}");
        assert_eq!(ending_of(&rx1.try_iter().collect::<Vec<_>>()).me, 1, "the first one hears its own end");
        assert!(realm.place_of(1).is_some() && realm.place_of(2).is_some(), "both go back to the map");
        assert!(s2.fight.is_none(), "the second session leaves the fight");
        assert!(realm.fights.get(id).is_none());
    }

    fn info(code: &str, params: &str) -> ServerMessage {
        ServerMessage::Info { code: code.to_owned(), params: Some(params.to_owned()) }
    }

    /// The world of the realm, as the server builds it for one step.
    fn world_of(realm: &mut Realm) -> World<'_> {
        World {
            characters: &mut realm.characters,
            maps: &realm.maps,
            npcs: &realm.npcs,
            monsters: &realm.monsters,
            now: realm.now,
            dialogs: &realm.dialogs,
            shops: &realm.shops,
            spells: &realm.spells,
            levels: &realm.levels,
            start: realm.start,
            places: &realm.places,
            presence: &mut realm.presence,
            items: &realm.items,
            inventories: &mut realm.inventories,
            fights: &mut realm.fights,
            gathering: &mut realm.gathering,
            gather: &realm.gather,
            recipes: &realm.recipes,
            clock_ms: realm.clock_ms,
        }
    }

    /// The connection of `s` closes, as the server does when its socket ends (spec 41 §7).
    fn disconnect(realm: &mut Realm, s: &mut Session) {
        let mut world = world_of(realm);
        s.disconnected(&mut world);
    }

    /// The clock of the fights at `now`, as the server's clock runs it (spec 41 §7, §11, §13, §15, §16).
    fn clock(realm: &mut Realm, now: u64) {
        let mut world = world_of(realm);
        away_ticks(now, &mut world);
        connected_ticks(now, &mut world);
    }

    /// The fighter who plays in fight `id`.
    fn playing(realm: &Realm, id: FightId) -> i64 {
        let fight = realm.fights.get(id).expect("the fight");
        fight.order[fight.current]
    }

    #[test]
    fn a_character_that_loses_its_connection_stays_in_the_fight_and_comes_back_into_it() {
        let (mut realm, grid, from, group) = three_heroes();
        let (tx1, rx1) = std::sync::mpsc::channel();
        realm.presence.open(1, tx1);
        let (tx2, _rx2) = std::sync::mpsc::channel();
        realm.presence.open(2, tx2);
        let mut s1 = log_in_as(&mut realm, 1, 1);
        realm.handle(&mut s1, "GI");
        let mut s2 = log_in_as(&mut realm, 2, 2);
        realm.handle(&mut s2, "GI");
        realm.handle(&mut s1, &format!("GA001{}", walk_to(&grid, from, group)));
        realm.handle(&mut s1, "GKK1");
        realm.handle(&mut s2, "GA903;1");
        realm.handle(&mut s1, "GR1");
        realm.handle(&mut s2, "GR1");
        let id = realm.fights.find_by_hero(1).expect("the fight");
        rx1.try_iter().count();

        // the second character's connection closes while the first one plays: the fight goes on, and the first hears it
        disconnect(&mut realm, &mut s2);
        assert_eq!(realm.fights.find_by_hero(2), Some(id), "it stays in the fight");
        let heard: Vec<ServerMessage> = rx1.try_iter().collect();
        assert!(heard.contains(&info("1182", "Belle~20")), "{heard:?}");

        // its turn comes: the first character passes, then the clock counts the away turn and passes it
        realm.handle(&mut s1, "Gt");
        let t0 = 10_000_000;
        clock(&mut realm, t0);
        assert!(rx1.try_iter().any(|m| m == info("0162", "Belle~19")));
        clock(&mut realm, t0 + 32_000);
        assert!(rx1.try_iter().any(|m| m == ServerMessage::TurnStarted { id: 1, time_ms: 30_000 }));

        // it logs in again: the map is ready, then the fight in its order, and no map of its own
        let (tx3, rx3) = std::sync::mpsc::channel();
        realm.presence.open(3, tx3);
        let mut s3 = log_in_as(&mut realm, 3, 2);
        let back = realm.handle(&mut s3, "GI").messages;
        let [ServerMessage::MapComplete, ServerMessage::FightJoined(join), ServerMessage::Stats(_), ServerMessage::MapActors(gm), ServerMessage::FightStarted, ServerMessage::TurnOrder(order), ServerMessage::TurnStarted { id: 1, .. }, ..] =
            &back[..]
        else {
            panic!("the fight comes back in order, got {back:?}")
        };
        assert_eq!((join.state, join.kind), (3, 4), "a fight in progress");
        assert_eq!(gm.len(), order.len(), "the fighters' lines: the characters and the monsters");
        assert_eq!(s3.fight, Some(id), "the session is in the fight");
        assert!(rx1.try_iter().any(|m| m == info("1184", "Belle")), "the first one hears it comes back");
        assert!(realm.fights.get(id).unwrap().away.is_empty(), "its count is taken off");

        // its connection hears the fight again: the first character's pass reaches it
        realm.handle(&mut s1, "Gt");
        assert!(rx3.try_iter().any(|m| m == ServerMessage::TurnStarted { id: 2, time_ms: 30_000 }));
    }

    /// Two characters (1 and 2) in a fight that started, the first one playing; the second one's connection is `s2`.
    fn fight_of_two(
        realm: &mut Realm,
        grid: &Grid,
        from: i32,
        group: i32,
    ) -> (Session, Session, FightId, std::sync::mpsc::Receiver<ServerMessage>) {
        let (tx1, rx1) = std::sync::mpsc::channel();
        realm.presence.open(1, tx1);
        let (tx2, _rx2) = std::sync::mpsc::channel();
        realm.presence.open(2, tx2);
        let mut s1 = log_in_as(realm, 1, 1);
        realm.handle(&mut s1, "GI");
        let mut s2 = log_in_as(realm, 2, 2);
        realm.handle(&mut s2, "GI");
        realm.handle(&mut s1, &format!("GA001{}", walk_to(grid, from, group)));
        realm.handle(&mut s1, "GKK1");
        realm.handle(&mut s2, "GA903;1");
        realm.handle(&mut s1, "GR1");
        realm.handle(&mut s2, "GR1");
        let id = realm.fights.find_by_hero(1).expect("the fight");
        (s1, s2, id, rx1)
    }

    #[test]
    fn a_count_at_zero_takes_the_character_out_of_the_fight_and_it_does_not_come_back_into_it() {
        let (mut realm, grid, from, group) = three_heroes();
        let (mut s1, mut s2, id, rx1) = fight_of_two(&mut realm, &grid, from, group);
        rx1.try_iter().count();
        disconnect(&mut realm, &mut s2);
        realm.handle(&mut s1, "Gt");
        // one start of its turn per round: the count goes 19, 18, ..., 1 with a message, then 0 takes it out
        let mut t = 10_000_000;
        for left in (0..20).rev() {
            clock(&mut realm, t);
            if left == 0 {
                break;
            }
            assert!(rx1.try_iter().any(|m| m == info("0162", &format!("Belle~{left}"))), "the count {left}");
            t += 32_000;
            clock(&mut realm, t);
            realm.handle(&mut s1, "Gt");
            t += 1_000;
        }
        assert_eq!(realm.fights.find_by_hero(1), Some(id), "the fight goes on for the first one");
        assert_eq!(realm.fights.find_by_hero(2), None, "the second one left it");
        assert!(rx1.try_iter().any(|m| m == ServerMessage::TurnStarted { id: 1, time_ms: 30_000 }), "its turn passed");

        // it logs in again: it is not sent back into the fight, it gets the common map
        let (tx3, _rx3) = std::sync::mpsc::channel();
        realm.presence.open(3, tx3);
        let mut s3 = log_in_as(&mut realm, 3, 2);
        let back = realm.handle(&mut s3, "GI").messages;
        assert!(!back.iter().any(|m| matches!(m, ServerMessage::FightJoined(_))), "{back:?}");
        assert!(s3.fight.is_none());
    }

    #[test]
    fn the_sixth_disconnection_takes_the_character_out_of_the_fight_and_the_fight_goes_on() {
        let (mut realm, grid, from, group) = three_heroes();
        let (_s1, mut s2, id, rx1) = fight_of_two(&mut realm, &grid, from, group);
        rx1.try_iter().count();
        // five disconnections, each one followed by a login back into the fight
        for conn in 10..15 {
            disconnect(&mut realm, &mut s2);
            let (tx, _rx) = std::sync::mpsc::channel();
            realm.presence.open(conn, tx);
            s2 = log_in_as(&mut realm, conn, 2);
            realm.handle(&mut s2, "GI");
            assert_eq!(realm.fights.find_by_hero(2), Some(id), "it is back in the fight");
        }
        let comebacks: Vec<ServerMessage> = rx1.try_iter().collect();
        assert!(comebacks.contains(&info("1184", "Belle")), "the first one hears the comebacks");
        // the sixth: no count message, the character is out, and the first character keeps its fight
        disconnect(&mut realm, &mut s2);
        assert_eq!(realm.fights.find_by_hero(2), None, "it left the fight");
        assert_eq!(realm.fights.find_by_hero(1), Some(id), "the fight goes on");
        let heard: Vec<ServerMessage> = rx1.try_iter().collect();
        assert!(!heard.iter().any(|m| matches!(m, ServerMessage::Info { code, .. } if code == "1182")), "{heard:?}");
    }

    #[test]
    fn the_turn_of_a_connected_character_passes_by_itself_after_its_time_and_the_other_hears_it() {
        let (mut realm, grid, from, group) = three_heroes();
        realm.clock_ms = 10_000_000;
        let (_s1, _s2, id, rx1) = fight_of_two(&mut realm, &grid, from, group);
        rx1.try_iter().count();
        let first = playing(&realm, id);
        clock(&mut realm, 10_031_999);
        assert_eq!(playing(&realm, id), first, "not yet");
        clock(&mut realm, 10_032_000);
        let heard: Vec<ServerMessage> = rx1.try_iter().collect();
        assert!(heard.contains(&ServerMessage::TurnFinished(first)), "{heard:?}");
        assert_ne!(playing(&realm, id), first, "the turn went on");
    }

    #[test]
    fn a_character_that_comes_back_gets_the_time_left_of_its_turn() {
        let (mut realm, grid, from, group) = three_heroes();
        realm.clock_ms = 10_000_000;
        let (_s1, mut s2, id, _rx1) = fight_of_two(&mut realm, &grid, from, group);
        let playing_now = playing(&realm, id);
        disconnect(&mut realm, &mut s2);
        realm.clock_ms = 10_010_000;
        clock(&mut realm, 10_010_000);
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(12, tx);
        let mut back = log_in_as(&mut realm, 12, 2);
        let reply = realm.handle(&mut back, "GI");
        assert!(
            reply.messages.contains(&ServerMessage::TurnStarted { id: playing_now, time_ms: 20_000 }),
            "{:?}",
            reply.messages
        );
    }

    #[test]
    fn the_placement_starts_the_fight_by_itself_when_its_time_is_up() {
        let (mut realm, grid, from, group) = three_heroes();
        realm.clock_ms = 10_000_000;
        let (mut s1, tx1_rx) = {
            let (tx1, rx1) = std::sync::mpsc::channel();
            realm.presence.open(1, tx1);
            (log_in_as(&mut realm, 1, 1), rx1)
        };
        realm.handle(&mut s1, "GI");
        realm.handle(&mut s1, &format!("GA001{}", walk_to(&grid, from, group)));
        realm.handle(&mut s1, "GKK1");
        let id = realm.fights.find_by_hero(1).expect("the fight");
        tx1_rx.try_iter().count();
        clock(&mut realm, 10_044_999);
        assert!(!realm.fights.get(id).unwrap().started, "not yet");
        clock(&mut realm, 10_045_000);
        assert!(realm.fights.get(id).unwrap().started, "the fight started by itself");
        let heard: Vec<ServerMessage> = tx1_rx.try_iter().collect();
        assert!(heard.contains(&ServerMessage::FightStarted), "{heard:?}");
        assert!(heard.contains(&ServerMessage::TurnStarted { id: 1, time_ms: 30_000 }), "{heard:?}");
    }

    #[test]
    fn a_fight_that_the_clock_ends_gives_its_end_to_the_connected_characters() {
        let (mut realm, grid, from, group) = three_heroes();
        let (mut s1, mut s2, id, rx1) = fight_of_two(&mut realm, &grid, from, group);
        rx1.try_iter().count();
        disconnect(&mut realm, &mut s2);
        realm.handle(&mut s1, "Gt");
        // the first character is dead: the second one, away, is the only one left in its team
        for f in realm.fights.get_mut(id).unwrap().fighters.iter_mut().filter(|f| f.id == 1) {
            f.life = 0;
        }
        // the clock counts the away turns; the fight ends when the count is at zero (or before, if the monsters win)
        let mut t = 10_000_000;
        for _ in 0..25 {
            if realm.fights.get(id).is_none() {
                break;
            }
            clock(&mut realm, t);
            t += 32_000;
            clock(&mut realm, t);
            t += 1_000;
        }
        assert!(realm.fights.get(id).is_none(), "the fight is over");
        let heard: Vec<ServerMessage> = rx1.try_iter().collect();
        assert!(heard.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })), "{heard:?}");
        assert_eq!(ending_of(&heard).me, 1, "the header names the one it is for");
        assert!(realm.place_of(1).is_some(), "the connected character goes back to its map");
    }

    #[test]
    fn the_sixth_disconnection_that_ends_the_fight_gives_its_end_to_the_connected_characters() {
        let (mut realm, grid, from, group) = three_heroes();
        let (mut s1, mut s2, id, rx1) = fight_of_two(&mut realm, &grid, from, group);
        // the first character is dead; it passes its turn, and the second one is the only one left
        for f in realm.fights.get_mut(id).unwrap().fighters.iter_mut().filter(|f| f.id == 1) {
            f.life = 0;
        }
        realm.handle(&mut s1, "Gt");
        rx1.try_iter().count();
        for conn in 10..15 {
            disconnect(&mut realm, &mut s2);
            if realm.fights.get(id).is_none() {
                break;
            }
            let (tx, _rx) = std::sync::mpsc::channel();
            realm.presence.open(conn, tx);
            s2 = log_in_as(&mut realm, conn, 2);
            realm.handle(&mut s2, "GI");
        }
        if realm.fights.get(id).is_some() {
            disconnect(&mut realm, &mut s2);
        }
        assert!(realm.fights.get(id).is_none(), "the fight is over");
        let heard: Vec<ServerMessage> = rx1.try_iter().collect();
        assert!(heard.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })), "{heard:?}");
        assert_eq!(ending_of(&heard).me, 1, "the header names the one it is for");
    }

    #[test]
    fn a_lost_fight_puts_the_same_group_back_on_its_map_and_the_others_there_are_told() {
        let (mut realm, grid, from, group) = group_realm();
        let map = realm.start.0;
        let (tx1, _rx1) = std::sync::mpsc::channel();
        realm.presence.open(1, tx1);
        let (tx2, rx2) = std::sync::mpsc::channel();
        realm.presence.open(2, tx2);
        let mut s1 = log_in(&mut realm, 1);
        realm.handle(&mut s1, "GI");
        let mut s2 = log_in(&mut realm, 2);
        realm.handle(&mut s2, "GI");
        let walk = realm.handle(&mut s1, &format!("GA001{}", walk_to(&grid, from, group))).messages;
        assert!(matches!(walk[0], ServerMessage::Movement { action: 1, .. }), "{walk:?}");
        realm.handle(&mut s1, "GKK1");
        assert!(realm.presence.group_hidden(map, GROUP_ID), "in the fight, so off the map");
        // the character loses its life: the fight ends at the next message (GE), and the group goes back
        let fight = realm.fights.get_mut(s1.fight.expect("the fight goes on")).expect("the fight goes on");
        let me = fight.heroes[0];
        for f in fight.fighters.iter_mut().filter(|f| f.id == me) {
            f.life = 0;
        }
        let ended = realm.handle(&mut s1, "Gt").messages;
        assert!(ended.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })), "{ended:?}");
        assert!(s1.fight.is_none(), "the fight is over");
        assert!(!realm.presence.group_hidden(map, GROUP_ID), "the lost group is back on its map");
        let npcs = Npcs::default();
        let back = realm.monsters.group(map, 0, 0, &realm.maps, &npcs).expect("the same group").actor;
        let heard: Vec<ServerMessage> = rx2.try_iter().collect();
        assert!(heard.contains(&ServerMessage::MapActors(vec![ActorChange::Enter(back)])), "{heard:?}");
    }

    /// Bow (level 5) fights the group with `energy` and loses it: the character id and the messages of the end.
    fn lost_group_fight(energy: i64) -> (Realm, CharacterId, Vec<ServerMessage>) {
        let (realm, id, ended, _) = lost_group_fight_from(energy, None);
        (realm, id, ended)
    }

    /// The lost fight of `lost_group_fight`, with a save point when `save` is given. Also returns the session of the
    /// character after the end.
    fn lost_group_fight_from(
        energy: i64,
        save: Option<(u32, i32)>,
    ) -> (Realm, CharacterId, Vec<ServerMessage>, Session) {
        let (mut realm, grid, from, group) = group_realm();
        let (tx1, _rx1) = std::sync::mpsc::channel();
        realm.presence.open(1, tx1);
        let mut s1 = log_in(&mut realm, 1);
        realm.handle(&mut s1, "GI");
        let id = realm.characters.named("Bow").unwrap().id;
        realm.characters.set_energy(id, energy);
        if let Some(place) = save {
            // the save point is another map of the test realm (its grid is not needed to be there)
            realm.maps = MapIndex::with(&[(1001, "synthetic", "ab"), (1002, "synthetic", "")]);
            realm.maps.set_grid(1001, grid.clone());
            realm.characters.set_save_point(id, place);
        }
        realm.handle(&mut s1, &format!("GA001{}", walk_to(&grid, from, group)));
        realm.handle(&mut s1, "GKK1");
        let fight = realm.fights.get_mut(s1.fight.expect("the fight goes on")).expect("the fight goes on");
        let me = fight.heroes[0];
        for f in fight.fighters.iter_mut().filter(|f| f.id == me) {
            f.life = 0;
        }
        let ended = realm.handle(&mut s1, "Gt").messages;
        (realm, id, ended, s1)
    }

    fn sheet_of(messages: &[ServerMessage]) -> Stats {
        messages
            .iter()
            .find_map(|m| match m {
                ServerMessage::Stats(s) => Some(s.clone()),
                _ => None,
            })
            .expect("a sheet after the fight")
    }

    #[test]
    fn a_lost_fight_takes_ten_energy_for_each_level_and_says_so_before_the_end() {
        let (realm, id, ended) = lost_group_fight(energy::MAX_ENERGY);
        let loss = ended
            .iter()
            .position(|m| *m == ServerMessage::Info { code: "034".into(), params: Some("50".into()) })
            .expect("the loss is said");
        let end = ended.iter().position(|m| matches!(m, ServerMessage::FightEnded { .. })).expect("the end");
        assert!(loss < end, "the loss comes before the end: {ended:?}");
        assert_eq!(realm.characters.get(id).unwrap().energy, 9950);
        let sheet = sheet_of(&ended);
        assert_eq!(sheet.energy(), Some((9950, 10_000)));
        assert_eq!(sheet.life().map(|(now, _)| now), Some(1), "a loser with energy keeps one point of life");
    }

    #[test]
    fn a_loser_with_energy_goes_back_to_its_save_point_and_enters_it_on_asking_for_the_map() {
        let (mut realm, id, ended, mut s1) = lost_group_fight_from(energy::MAX_ENERGY, Some((1002, 77)));
        let end = ended.iter().position(|m| matches!(m, ServerMessage::FightEnded { .. })).expect("the end");
        let arrival = ended
            .iter()
            .position(|m| matches!(m, ServerMessage::MapData { map: MapId(1002), .. }))
            .expect("the map of the save point is sent");
        assert!(end < arrival, "the map change comes after the end: {ended:?}");
        assert_eq!(realm.places.lock().unwrap().get(&id).copied(), Some((1002, 77)));
        assert_eq!(s1.place, Some((1002, 77)), "the session of the loser takes the save point");
        let entered = realm.handle(&mut s1, "GI").messages;
        assert!(entered.iter().any(|m| matches!(m, ServerMessage::MapActors(_))), "{entered:?}");
        assert_eq!(s1.place, Some((1002, 77)));
    }

    #[test]
    fn a_loser_left_dead_by_energy_stays_on_the_fight_map() {
        let (realm, id, ended, s1) = lost_group_fight_from(30, Some((1002, 77)));
        assert_eq!(realm.characters.get(id).unwrap().energy, energy::DEAD);
        assert!(!ended.iter().any(|m| matches!(m, ServerMessage::MapData { map: MapId(1002), .. })), "{ended:?}");
        assert_eq!(s1.place.map(|p| p.0), Some(1001));
        assert_eq!(realm.places.lock().unwrap().get(&id).map(|p| p.0), Some(1001));
    }

    #[test]
    fn a_loss_that_empties_the_energy_gives_the_death_packets_and_the_dead_figure() {
        let (realm, id, ended, _) = lost_group_fight_from(30, None);
        assert!(ended.contains(&ServerMessage::AccountRights("3K".into())), "{ended:?}");
        assert!(ended.contains(&ServerMessage::Dead), "{ended:?}");
        let c = realm.characters.get(id).unwrap();
        assert_eq!(super::figure(c), SpriteId(u32::from(c.breed.0) * 10 + 3));
    }

    #[test]
    fn the_dead_ask_to_be_ghosts_and_a_character_with_energy_is_ignored() {
        let (mut realm, id, _, mut s1) = lost_group_fight_from(30, None);
        let asked = realm.handle(&mut s1, "F").messages;
        assert!(asked.contains(&ServerMessage::AccountRights("6bk".into())), "{asked:?}");
        assert_eq!(realm.characters.get(id).unwrap().energy, 0);
        assert_eq!(super::figure(realm.characters.get(id).unwrap()), SpriteId(8004));
        let (mut living, living_id, _, mut alive) = lost_group_fight_from(9950, None);
        assert!(living.handle(&mut alive, "F").messages.is_empty());
        assert_eq!(living.characters.get(living_id).unwrap().energy, 9900);
    }

    #[test]
    fn entering_the_map_tells_a_dead_or_a_ghost_its_state() {
        for (energy, expected) in [
            (energy::DEAD, vec![ServerMessage::AccountRights("3K".into()), ServerMessage::Dead]),
            (0, vec![ServerMessage::AccountRights("6bk".into())]),
        ] {
            let (mut realm, _, _) = walking();
            let (tx1, _rx1) = std::sync::mpsc::channel();
            realm.presence.open(1, tx1);
            let id = realm.characters.named("Bow").unwrap().id;
            realm.characters.set_energy(id, energy);
            let mut s1 = log_in(&mut realm, 1);
            let entered = realm.handle(&mut s1, "GI").messages;
            for message in &expected {
                assert!(entered.contains(message), "energy {energy}: {entered:?}");
            }
        }
    }

    #[test]
    fn the_phoenix_statue_brings_a_ghost_back_with_one_life_and_no_other_cell_does() {
        let (mut realm, _, _) = walking();
        realm.maps = MapIndex::with(&[(8534, "synthetic", "")]);
        let (tx1, _rx1) = std::sync::mpsc::channel();
        realm.presence.open(1, tx1);
        let id = realm.characters.named("Bow").unwrap().id;
        realm.characters.set_energy(id, 0);
        realm.places.lock().unwrap().insert(id, (8534, 252));
        let mut s1 = log_in(&mut realm, 1);
        realm.handle(&mut s1, "GI");
        assert!(realm.handle(&mut s1, "GA500253;0").messages.is_empty(), "another cell");
        assert_eq!(realm.characters.get(id).unwrap().energy, 0);
        let back = realm.handle(&mut s1, "GA500252;0").messages;
        assert!(back.contains(&ServerMessage::AccountRights("6bk".into())), "{back:?}");
        assert_eq!(realm.characters.get(id).unwrap().energy, 1000);
        assert_eq!(realm.characters.get(id).unwrap().life, Some(1));
        assert!(realm.handle(&mut s1, "GA500252;0").messages.is_empty(), "a living character is not brought back");
    }

    #[test]
    fn a_loss_that_empties_the_energy_leaves_the_character_dead_by_energy() {
        let (realm, id, ended) = lost_group_fight(30);
        assert_eq!(realm.characters.get(id).unwrap().energy, energy::DEAD);
        assert!(ended.contains(&ServerMessage::Info { code: "034".into(), params: Some("50".into()) }), "{ended:?}");
        assert_eq!(sheet_of(&ended).energy(), Some((energy::DEAD, 10_000)));
    }

    fn join_places(cells: &[CellId]) -> Vec<i32> {
        cells.iter().map(|c| i32::from(c.0)).collect()
    }

    // Invented numbers: model 7001 talks (three questions), 7002 has no dialog, 7003 has a question not in the table.
    const DIALOGS: &str = "N7001:9001\nN7003:9999\nQ9001:5:9101;9102;9103\nQ9002::9104\nQ9003::\n\
        R9101:P9002\nR9102:X\nR9103:F\nR9104:P9003\n";

    /// The character Bow in the game on the synthetic map, with three NPCs on it (-1, -2, -3) and the dialogs above.
    fn talking() -> (Realm, Session) {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        realm.npcs = Npcs::parse(
            "1001:250:2:7001:7101:100:1:-1:-1:-1:,,,,:-1\n\
             1001:251:2:7002:7102:100:0:-1:-1:-1:,,,,:-1\n\
             1001:252:2:7003:7103:100:0:-1:-1:-1:,,,,:-1\n",
        )
        .unwrap();
        realm.dialogs = Dialogs::parse(DIALOGS).unwrap();
        let s = enter(&mut realm);
        (realm, s)
    }

    /// The NPC -1 of `talking` is the model 7001, which sells 9101 (40 kamas), 9102 (100) and 9103 (no line in the item table: no price).
    /// Bow has `kamas` kamas.
    fn shop_realm(kamas: u64) -> (Realm, Session) {
        let (mut realm, s) = talking();
        realm.shops = Shops::parse("7001:9101,9102,9103\n").unwrap();
        realm.items = ItemTable::parse("9101:10:1:1:40::\n9102:10:1:1:100::\n").unwrap();
        let id = realm.characters.named("Bow").unwrap().id;
        realm.characters.get_mut(id).unwrap().kamas = kamas;
        (realm, s)
    }

    fn offer(model: u32, price: i64) -> ShopOffer {
        ShopOffer { model, effects: String::new(), currency: None, price, rest: ";".into() }
    }

    #[test]
    fn shop_opens_with_the_priced_offers_and_other_npcs_or_a_shop_already_open_are_refused() {
        let (mut realm, mut s) = shop_realm(0);
        assert_eq!(
            realm.handle(&mut s, "ER0|-1").messages,
            vec![
                ServerMessage::ExchangeStarted { kind: 0, target: Some(-1) },
                ServerMessage::ShopOffers(vec![offer(9101, 40), offer(9102, 100)]),
            ]
        );
        assert_eq!(
            realm.handle(&mut s, "ER0|-1").messages,
            vec![ServerMessage::ExchangeRefused("E".into())],
            "one shop"
        );
        assert_eq!(realm.handle(&mut s, "EV").messages, vec![ServerMessage::ExchangeEnded(String::new())]);
        assert_eq!(
            realm.handle(&mut s, "ER0|-2").messages,
            vec![ServerMessage::ExchangeRefused("E".into())],
            "no shop"
        );
        assert_eq!(realm.handle(&mut s, "EV"), Reply::default(), "nothing open, nothing written");
    }

    #[test]
    fn buying_takes_the_price_and_refuses_without_kamas_or_an_offer() {
        let (mut realm, mut s) = shop_realm(130);
        realm.handle(&mut s, "ER0|-1");
        let bought = realm.handle(&mut s, "EB9101|1").messages;
        assert!(
            matches!(&bought[..], [ServerMessage::ItemsAdded(v), ServerMessage::Stats(_), ServerMessage::Pods { .. }, ServerMessage::BuyAccepted]
                if v.len() == 1 && v[0].model == 9101 && v[0].quantity == 1 && v[0].position.is_none()),
            "{bought:?}"
        );
        assert_eq!(realm.characters.named("Bow").unwrap().kamas, 90);
        assert_eq!(
            realm.handle(&mut s, "EB9102|1").messages,
            vec![ServerMessage::BuyRefused],
            "90 kamas, 100 needed at 1"
        );
        assert_eq!(realm.handle(&mut s, "EB9102|2").messages, vec![ServerMessage::BuyRefused], "two cost 200");
        assert_eq!(realm.handle(&mut s, "EB9103|1").messages, vec![ServerMessage::BuyRefused], "no price");
        assert_eq!(realm.handle(&mut s, "EB9101|0").messages, vec![ServerMessage::BuyRefused], "no quantity");
        assert_eq!(realm.characters.named("Bow").unwrap().kamas, 90, "refusals take nothing");
        assert_eq!(realm.inventories.of("Bow").len(), 1);
    }

    #[test]
    fn a_character_without_kamas_cannot_buy() {
        let (mut realm, mut s) = shop_realm(39);
        realm.handle(&mut s, "ER0|-1");
        assert_eq!(realm.handle(&mut s, "EB9101|1").messages, vec![ServerMessage::BuyRefused]);
        assert!(realm.inventories.of("Bow").is_empty());
    }

    #[test]
    fn selling_gives_a_tenth_of_the_price_and_takes_the_object_out_of_the_bag() {
        let (mut realm, mut s) = shop_realm(0);
        realm.handle(&mut s, "ER0|-1");
        let id = realm.inventories.give("Bow", 9101, 3, "");
        assert_eq!(
            realm
                .handle(&mut s, &format!("ES{id}|2"))
                .messages
                .into_iter()
                .filter(|m| !matches!(m, ServerMessage::Pods { .. }))
                .collect::<Vec<_>>(),
            vec![
                ServerMessage::ItemQuantity { id, quantity: 1 },
                ServerMessage::Stats(match realm.characters.named("Bow") {
                    Some(c) => sheet(c, &Bonus::default()),
                    None => panic!("Bow"),
                }),
                ServerMessage::SellAccepted,
            ]
        );
        assert_eq!(realm.characters.named("Bow").unwrap().kamas, 8, "2 units at 40 / 10");
        assert_eq!(realm.handle(&mut s, &format!("ES{id}|5")).messages.last(), Some(&ServerMessage::SellAccepted));
        assert!(realm.inventories.of("Bow").is_empty(), "the last unit leaves the bag");
        assert_eq!(realm.characters.named("Bow").unwrap().kamas, 12, "1 unit more at 4");
        assert_eq!(realm.handle(&mut s, &format!("ES{id}|1")).messages, vec![ServerMessage::SellRefused], "gone");
        assert_eq!(realm.handle(&mut s, "ES9999|1").messages, vec![ServerMessage::SellRefused], "not in the bag");
    }

    #[test]
    fn a_worn_object_and_a_quantity_of_none_are_not_sold() {
        let (mut realm, mut s) = shop_realm(0);
        realm.handle(&mut s, "ER0|-1");
        let id = realm.inventories.give("Bow", 9101, 1, "");
        realm.inventories.set_position("Bow", id, Some(1));
        assert_eq!(realm.handle(&mut s, &format!("ES{id}|1")).messages, vec![ServerMessage::SellRefused], "worn");
        realm.inventories.set_position("Bow", id, None);
        assert_eq!(realm.handle(&mut s, &format!("ES{id}|0")).messages, vec![ServerMessage::SellRefused], "none");
        assert_eq!(realm.characters.named("Bow").unwrap().kamas, 0);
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
        // the player leaves: the server writes nothing, and no dialog is open any more
        assert_eq!(realm.handle(&mut s, "DV"), Reply::default());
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
        assert_eq!(realm.handle(&mut s, "DV"), Reply::default());
        assert_eq!(realm.handle(&mut s, "DC-1").messages[0], ServerMessage::DialogStarted(-1), "free again");
        realm.handle(&mut s, "DV");
        realm.dialogs = Dialogs::default();
        assert_eq!(realm.handle(&mut s, "DC-1").messages, vec![ServerMessage::DialogRefused], "no table, no dialog");
    }

    // Invented numbers: model 7004 is the teacher (actor -1). Its answers learn jobs, give and take items, and add kamas.
    // 9202 learns the common job 2; 9203 the common 11 and shows 9212; 9204 the common 13 with failure 9213; 9205 the
    // common 14; 9206 the magic 43 (base 17); 9207 takes 500 kamas; 9208 gives 2 of 9101; 9209 takes 1 of 9101; 9210
    // learns 28; 9211 learns 65.
    const TEACHING: &str = "N7004:9201\n\
        Q9201::9202;9203;9204;9205;9206;9207;9208;9209;9210;9211\n\
        Q9212::\n\
        Q9213::\n\
        R9202:J2\nR9203:J11,9212\nR9204:J13,9212,9213\nR9205:J14\nR9206:J43\nR9207:K-500\nR9208:G9101,2\n\
        R9209:G9101,-1\nR9210:J28\nR9211:J65\n";

    /// Bow (character 1) in front of the teacher, which is actor -1 on the synthetic map, with the dialog above.
    fn teaching() -> (Realm, Session) {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        realm.npcs = Npcs::parse("1001:250:2:7004:7104:100:0:-1:-1:-1:,,,,:-1\n").unwrap();
        realm.dialogs = Dialogs::parse(TEACHING).unwrap();
        let s = enter(&mut realm);
        (realm, s)
    }

    /// Opens the dialog with the teacher and answers `answer` to the first question, as the player does.
    fn answer_first(realm: &mut Realm, s: &mut Session, answer: u32) -> Vec<ServerMessage> {
        if realm.handle(s, "DC-1").messages.is_empty() {
            panic!("the dialog opens");
        }
        realm.handle(s, &format!("DR9201|{answer}")).messages
    }

    fn job_progress(job: u32, level: u32) -> ServerMessage {
        ServerMessage::JobProgress(vec![retro_protocol::inventory::JobProgress { job, level, experience: (0, 0, 0) }])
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
    fn entering_the_game_sends_the_starting_spells_of_the_class_at_level_1_with_their_places() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        // invented spells: class 2 (Bow) starts with 9001 on place 1 and 9002 on place 2; class 3 has 9003
        let classes = crate::spells::ClassSpells::parse("2:9001:1:1\n2:9002:1:2\n3:9003:1:1\n").unwrap();
        realm.spells = crate::spells::Spells { table: crate::spells::SpellTable::default(), classes };
        let mut s = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut s, &format!("AT{ticket}"));
        realm.handle(&mut s, "AS1");
        realm.handle(&mut s, "GC1");
        let entered = realm.handle(&mut s, "GI").messages;
        let [_, _, _, ServerMessage::Spells(known), _] = &entered[..] else { panic!("{entered:?}") };
        let got: Vec<(u32, u8, &str)> = known.iter().map(|k| (k.id, k.level, k.position.as_str())).collect();
        assert_eq!(got, vec![(9001, 1, "1"), (9002, 1, "2")]);
    }

    #[test]
    fn figure_and_list_follow_class_and_gender() {
        // our rule, as the client draws it: class times ten, plus one for the female
        let male = Character {
            id: CharacterId(1),
            account: "conta".into(),
            name: "Bow".into(),
            breed: BreedId(9),
            gender: 0,
            level: 1,
            colors: [Color(Some(1)), Color(Some(2)), Color::NONE],
            place: None,
            life: None,
            xp: None,
            kamas: 0,
            energy: energy::MAX_ENERGY,
            save_point: None,
            jobs: Vec::new(),
        };
        let female = Character { gender: 1, ..male.clone() };
        assert_eq!(figure(&male), SpriteId(90));
        assert_eq!(figure(&female), SpriteId(91));
        let listed = summary(&female, SERVER);
        assert_eq!((listed.sprite, listed.colors[0]), (SpriteId(91), Color(Some(1))));
        assert_eq!(selected(&female, &Inventories::default()).sprite, SpriteId(91));
    }

    /// Invented models for the tests: a hat (type 16, level 1) and a sword (type 6, level 3, one hand).
    const ITEMS: &str = "9001:16:1:2:10:6:1f#0#0#0\n9002:6:3:5:50:1:70#2#0#0#0+1\n";

    #[test]
    fn destroying_takes_the_quantity_and_refuses_worn_or_strangers_and_pods_follow_weight_and_strength() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\nconta:Rookie:2:0:2:-1:-1:-1\n");
        realm.items = ItemTable::parse(&format!("{ITEMS}9005:16:1:2:10:6:{:x}#3#0#0#0\n", effect::STRENGTH)).unwrap();
        let potion = realm.inventories.give("Bow", 9002, 5, "");
        let hat = realm.inventories.give("Bow", 9001, 1, "");
        let belt = realm.inventories.give("Bow", 9005, 1, &format!("{:x}#3#0#0#0", effect::STRENGTH));
        let other = realm.inventories.give("Rookie", 9002, 1, "");
        let mut s = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut s, &format!("AT{ticket}"));
        realm.handle(&mut s, "AS1");
        let said = |realm: &mut Realm, s: &mut Session, line: &str| {
            realm
                .handle(s, line)
                .messages
                .into_iter()
                .filter(|m| !matches!(m, ServerMessage::Stats(_)))
                .collect::<Vec<_>>()
        };
        // weights: the hat 2, the belt 2, the potion 5; five potions and the two others weigh 29 at the start
        assert_eq!(
            said(&mut realm, &mut s, &format!("Od{potion}|2")),
            vec![ServerMessage::ItemQuantity { id: potion, quantity: 3 }, ServerMessage::Pods { used: 19, max: 10000 }],
            "two of five potions go, the rest stays and the weight drops by ten"
        );
        assert_eq!(
            said(&mut realm, &mut s, &format!("Od{potion}|9")),
            vec![ServerMessage::ItemRemoved(potion), ServerMessage::Pods { used: 4, max: 10000 }],
            "more than there is takes them all: the object goes"
        );
        assert!(
            said(&mut realm, &mut s, &format!("OM{belt}|6")).contains(&ServerMessage::Pods { used: 4, max: 10015 }),
            "the belt gives 3 strength: 5 pods each, on the 1000 and the 9000 of the game"
        );
        assert_eq!(said(&mut realm, &mut s, &format!("Od{belt}|1")), vec![ServerMessage::ItemDestroyRefused], "worn");
        assert_eq!(
            said(&mut realm, &mut s, &format!("Od{other}|1")),
            vec![ServerMessage::ItemDestroyRefused],
            "not Bow's"
        );
        assert_eq!(
            said(&mut realm, &mut s, &format!("Od{hat}|0")),
            vec![ServerMessage::ItemDestroyRefused],
            "no quantity"
        );
        assert_eq!(said(&mut realm, &mut s, "Od999|1"), vec![ServerMessage::ItemDestroyRefused], "no such object");
        assert_eq!(realm.inventories.of("Bow").len(), 2, "the hat and the belt stay");
    }

    #[test]
    fn worn_objects_change_the_sheet_and_the_new_sheet_follows_each_move() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        let hat_model = 9004;
        realm.items = ItemTable::parse(&format!(
            "9004:16:1:2:10:6:{:x}#14#0#0#0,{:x}#3#0#0#0,{:x}#2#0#0#0,{:x}#3#0#0#0\n",
            effect::LIFE,
            effect::AP,
            effect::STRENGTH,
            effect::VITALITY
        ))
        .unwrap();
        let hat = realm.inventories.give(
            "Bow",
            hat_model,
            1,
            &format!(
                "{:x}#14#0#0#0,{:x}#3#0#0#0,{:x}#2#0#0#0,{:x}#3#0#0#0",
                effect::LIFE,
                effect::AP,
                effect::STRENGTH,
                effect::VITALITY
            ),
        );
        let mut s = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut s, &format!("AT{ticket}"));
        realm.handle(&mut s, "AS1");
        let sheet_of = |messages: &[ServerMessage]| -> Stats {
            let found: Vec<&Stats> = messages
                .iter()
                .filter_map(|m| match m {
                    ServerMessage::Stats(st) => Some(st),
                    _ => None,
                })
                .collect();
            assert_eq!(found.len(), 1, "one As after OM: {messages:?}");
            found[0].clone()
        };
        let base_life = 50 + 5 * (5 - 1);
        let wear = realm.handle(&mut s, &format!("OM{hat}|6")).messages;
        assert!(matches!(wear.first(), Some(ServerMessage::ItemMoved { .. })), "the move comes first: {wear:?}");
        let worn = sheet_of(&wear);
        assert_eq!(worn.life().map(|(_, max)| max), Some(base_life + 20 + 3), "life and vitality of the hat");
        assert_eq!(worn.ap().map(|a| a.value()), Some(START_AP + 3));
        assert_eq!(worn.traits()[0].equipment, 2, "strength is the first trait");
        let off = realm.handle(&mut s, &format!("OM{hat}|-1")).messages;
        let bare = sheet_of(&off);
        assert_eq!(bare.life().map(|(_, max)| max), Some(base_life));
        assert_eq!(bare.ap().map(|a| a.value()), Some(START_AP));
        assert_eq!(bare.traits()[0].value(), 0);
    }

    #[test]
    fn selection_lists_the_objects_and_wearing_follows_the_type_and_the_level() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\nconta:Rookie:2:0:2:-1:-1:-1\n");
        realm.items = ItemTable::parse(ITEMS).unwrap();
        let hat = realm.inventories.give("Bow", 9001, 1, "1f#0#0#0");
        let sword = realm.inventories.give("Bow", 9002, 1, "");
        let novice_sword = realm.inventories.give("Rookie", 9002, 1, "");
        let mut s = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut s, &format!("AT{ticket}"));
        let ask = realm.handle(&mut s, "AS1").messages;
        let [ServerMessage::SelectedCharacter(chosen)] = &ask[..] else { panic!("expected ASK, got {ask:?}") };
        assert_eq!(chosen.inventory, CarriedItem::write_list(&realm.inventories.of("Bow")));
        assert_eq!(chosen.inventory.matches(';').count(), 2);

        // The sheet that follows a move is checked in the next test; here only the item messages count.
        let moved = |realm: &mut Realm, s: &mut Session, line: &str| {
            realm
                .handle(s, line)
                .messages
                .into_iter()
                .filter(|m| !matches!(m, ServerMessage::Stats(_) | ServerMessage::Pods { .. }))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            moved(&mut realm, &mut s, &format!("OM{hat}|6")),
            vec![ServerMessage::ItemMoved { id: hat, position: Some(6) }],
            "a hat is worn on the hat place"
        );
        assert_eq!(
            moved(&mut realm, &mut s, &format!("OM{hat}|1")),
            vec![ServerMessage::ItemMoved { id: hat, position: Some(6) }],
            "a hat is not a weapon: refused with the place it has"
        );
        assert_eq!(
            moved(&mut realm, &mut s, &format!("OM{sword}|6")),
            vec![ServerMessage::ItemMoved { id: sword, position: None }],
            "a sword is not a hat: refused, the sword stays in the bag"
        );
        assert_eq!(
            moved(&mut realm, &mut s, &format!("OM{sword}|1")),
            vec![ServerMessage::ItemMoved { id: sword, position: Some(1) }]
        );
        let second_hat = realm.inventories.give("Bow", 9001, 1, "");
        assert_eq!(
            moved(&mut realm, &mut s, &format!("OM{second_hat}|6")),
            vec![
                ServerMessage::ItemMoved { id: hat, position: None },
                ServerMessage::ItemMoved { id: second_hat, position: Some(6) },
            ],
            "the hat that wore the place goes to the bag, and the server says so"
        );
        assert_eq!(
            moved(&mut realm, &mut s, &format!("OM{second_hat}|-1")),
            vec![ServerMessage::ItemMoved { id: second_hat, position: None }]
        );
        assert!(realm.handle(&mut s, "OM999|1").messages.is_empty(), "an object of another character is unknown here");
        assert!(
            realm.handle(&mut s, &format!("OM{hat}|99")).messages.len() == 1,
            "a position out of the protocol is refused"
        );

        let mut novice = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut novice, &format!("AT{ticket}"));
        realm.handle(&mut novice, "AS2");
        assert_eq!(
            realm.handle(&mut novice, &format!("OM{novice_sword}|1")).messages,
            vec![ServerMessage::ItemMoved { id: novice_sword, position: None }],
            "level 2 is too low for the level 3 sword"
        );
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
    fn ticket_then_list_shows_only_the_accounts_characters() {
        let mut realm =
            Realm::new("conta:Bow:2:0:5:-1:-1:-1\nconta:Breeze:4:1:1:255:-1:-1\noutra:Stranger:1:0:1:-1:-1:-1\n");
        let mut s = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        assert_eq!(
            realm.handle(&mut s, &format!("AT{ticket}")),
            Reply { messages: vec![ServerMessage::TicketAccepted("0".into())], close: false }
        );
        assert_eq!(realm.handle(&mut s, "AV").messages, vec![ServerMessage::RegionalVersion("0".into())]);
        let list = realm.handle(&mut s, "AL").messages;
        let [ServerMessage::CharacterList { characters: names, .. }] = &list[..] else {
            panic!("expected the list, got {list:?}");
        };
        let names: Vec<&str> = names.iter().map(|x| x.name.as_str()).collect();
        assert_eq!(names, ["Bow", "Breeze"]);
    }

    #[test]
    fn choice_of_own_character_is_accepted_and_of_another_is_refused() {
        let mut realm =
            Realm::new("conta:Bow:2:0:5:-1:-1:-1\nconta:Breeze:4:1:1:255:-1:-1\noutra:Stranger:1:0:1:-1:-1:-1\n");
        let mut s = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut s, &format!("AT{ticket}"));
        let ok = realm.handle(&mut s, "AS2").messages;
        let [ServerMessage::SelectedCharacter(sel)] = &ok[..] else { panic!("expected ASK, got {ok:?}") };
        assert_eq!((sel.id, sel.name.as_str(), sel.breed, sel.level), (CharacterId(2), "Breeze", 4, 1));
        assert_eq!(realm.handle(&mut s, "AS3").messages, vec![ServerMessage::SelectionRefused]);
        assert_eq!(realm.handle(&mut s, "AS99").messages, vec![ServerMessage::SelectionRefused]);
    }

    #[test]
    fn unknown_ticket_is_refused_and_closes() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        let mut s = Session::new(SERVER);
        let reply = realm.handle(&mut s, &format!("AT{}", "x".repeat(32)));
        assert_eq!(reply, Reply { messages: vec![ServerMessage::TicketRefused], close: true });
        assert_eq!(realm.handle(&mut s, "AL"), Reply::default());
    }

    #[test]
    fn used_ticket_is_refused() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        let ticket = realm.ticket("conta", SERVER);
        let mut first = Session::new(SERVER);
        assert!(!realm.handle(&mut first, &format!("AT{ticket}")).close);
        let mut second = Session::new(SERVER);
        assert!(realm.handle(&mut second, &format!("AT{ticket}")).close);
        assert_eq!(realm.store.pending(), 0);
    }

    #[test]
    fn ticket_of_another_server_is_refused_and_spent() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        let ticket = realm.ticket("conta", ServerId(602));
        let mut s = Session::new(SERVER);
        assert!(realm.handle(&mut s, &format!("AT{ticket}")).close);
        assert_eq!(realm.store.pending(), 0);
    }

    #[test]
    fn second_ticket_on_the_same_connection_is_refused() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        let first = realm.ticket("conta", SERVER);
        let second = realm.ticket("outra", SERVER);
        let mut s = Session::new(SERVER);
        realm.handle(&mut s, &format!("AT{first}"));
        assert!(realm.handle(&mut s, &format!("AT{second}")).close);
    }

    /// `AA` line with the given name and class (colors: the first one is 255, the others none).
    fn create_line(name: &str, breed: u16) -> String {
        let colors = [Color(Some(255)), Color::NONE, Color::NONE];
        ClientMessage::CreateCharacter { name: name.into(), breed: BreedId(breed), gender: Gender::Male, colors }
            .write()
    }

    /// The names of a list answer, in order.
    fn names(messages: &[ServerMessage]) -> Vec<String> {
        let [ServerMessage::CharacterList { characters, .. }] = messages else { panic!("{messages:?}") };
        characters.iter().map(|c| c.name.clone()).collect()
    }

    #[test]
    fn creation_is_accepted_then_the_list_follows() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\nouta:Breeze:4:1:1:-1:-1:-1\n");
        let mut s = Session::new(SERVER);
        assert!(realm.handle(&mut s, &create_line("Nome", 1)).messages.is_empty(), "nothing before the ticket");
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut s, &format!("AT{ticket}"));
        let reply = realm.handle(&mut s, &create_line("Nome", 1));
        let [ServerMessage::CreationAccepted, list] = &reply.messages[..] else { panic!("{reply:?}") };
        assert_eq!(names(std::slice::from_ref(list)), ["Bow", "Nome"]);
        assert_eq!(realm.characters.get(CharacterId(3)).unwrap().account, "conta");
        // the new character is in the list the client asks for next
        let again = realm.handle(&mut s, "AL");
        assert_eq!(names(&again.messages), ["Bow", "Nome"]);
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
    fn creation_is_refused_once_a_character_is_chosen() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        let mut s = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut s, &format!("AT{ticket}"));
        realm.handle(&mut s, "AS1");
        assert_eq!(
            realm.handle(&mut s, &create_line("Nome", 1)).messages,
            [ServerMessage::CreationRefused(CreationRefusal::Failed)]
        );
        assert_eq!(realm.characters.of_account("conta").count(), 1);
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
        // Bow goes; the ids after it move back, and so does Breeze's stored place
        let reply = realm.handle(&mut s, "AD1|");
        assert_eq!(names(&reply.messages), ["Dani", "Chris"]);
        assert_eq!(realm.characters.get(CharacterId(2)).unwrap().name, "Dani");
        assert_eq!(realm.place_of(1), Some((1002, 7)));
        assert_eq!(realm.place_of(2), None);
    }

    #[test]
    fn walk_end_is_written_to_the_character_file_and_a_new_server_starts_there() {
        let path = std::env::temp_dir().join(format!(
            "game-server-personagens-{}-{}.txt",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        ));
        std::fs::write(&path, "# personagens\nconta:Bow:2:0:5:-1:-1:-1\nconta:Breeze:4:1:1:-1:-1:-1\n").unwrap();
        let (mut realm, grid, from) = walking();
        let map = realm.start.0;
        realm.characters = Characters::from_file(&path).unwrap();
        let (_, target, _) = neighbours(&grid, from).into_iter().find(|n| n.2).unwrap();
        let mut s = enter(&mut realm);
        let walk = realm.handle(&mut s, &ClientMessage::RequestMove(walk_to(&grid, from, target)).write());
        let [ServerMessage::Movement { action, .. }] = &walk.messages[..] else { panic!("{walk:?}") };
        realm.handle(&mut s, &ClientMessage::ActionFinished(*action).write());
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(
            text,
            format!("# personagens\nconta:Bow:2:0:5:-1:-1:-1:{map}:{target}\nconta:Breeze:4:1:1:-1:-1:-1\n")
        );
        // a new server reads the same file, and its character enters on the saved cell
        let reopened = Characters::from_file(&path).unwrap();
        assert_eq!(reopened.get(CharacterId(1)).unwrap().place, Some((map, target)));
        let mut newer = Realm::new(&text);
        newer.characters = reopened;
        newer.maps = realm.maps.clone();
        let s2 = enter(&mut newer);
        assert_eq!(s2.place, Some((map, target)));
        std::fs::remove_file(&path).unwrap();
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
        let [ServerMessage::MapActors(changes), _, _, _, _] = &entered[..] else { panic!("{entered:?}") };
        let [ActorChange::Enter(actor)] = &changes[..] else { panic!("{changes:?}") };
        assert_eq!(actor.cell(), Some(CellId(target as u16)));
        let mut again = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut again, &format!("AT{ticket}"));
        realm.handle(&mut again, "AS1");
        realm.handle(&mut again, "GC1");
        let back = realm.handle(&mut again, "GI").messages;
        let [ServerMessage::MapActors(changes), _, _, _, _] = &back[..] else { panic!("{back:?}") };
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
        let [ServerMessage::MapActors(changes), _, _, _, _] = &entered[..] else { panic!("{entered:?}") };
        let [ActorChange::Enter(actor)] = &changes[..] else { panic!("{changes:?}") };
        assert_eq!(actor.cell(), Some(CellId(40)));
    }

    #[test]
    fn walk_into_a_wall_or_off_the_line_is_refused() {
        let (mut realm, grid, from) = walking();
        let around = neighbours(&grid, from);
        let (wall_d, wall, _) = *around.iter().find(|n| !n.2).unwrap();
        let mut s = enter(&mut realm);
        let into_wall = MovePath(vec![Step { direction: Direction::new(wall_d).unwrap(), cell: CellId(wall as u16) }]);
        let reply = realm.handle(&mut s, &ClientMessage::RequestMove(into_wall).write());
        assert_eq!(reply.messages, vec![ServerMessage::ActionRefused]);
        // a cell next to the start declared with another direction: the segment never reaches it
        let (ok_d, ok_cell, _) = *around.iter().find(|n| n.2 && n.0 != 0).unwrap();
        let other_d = around.iter().map(|n| n.0).find(|d| *d != ok_d).unwrap();
        let off_line =
            MovePath(vec![Step { direction: Direction::new(other_d).unwrap(), cell: CellId(ok_cell as u16) }]);
        let reply = realm.handle(&mut s, &ClientMessage::RequestMove(off_line).write());
        assert_eq!(reply.messages, vec![ServerMessage::ActionRefused]);
        assert_eq!(realm.place_of(1), None, "a refused walk moves nothing");
    }

    #[test]
    fn the_hero_line_carries_the_record_and_leaves_the_unknown_parts_at_zero() {
        let c = Character {
            id: CharacterId(7),
            account: "a".into(),
            name: "Breeze".into(),
            breed: BreedId(3),
            gender: 1,
            level: 12,
            colors: [Color(Some(0xab)), Color(None), Color(Some(0x10))],
            place: None,
            life: Some(40),
            xp: None,
            kamas: 0,
            energy: energy::MAX_ENERGY,
            save_point: None,
            jobs: Vec::new(),
        };
        let worn = Bonus::default();
        let line = hero_of(&c, &worn).line;
        assert_eq!(line.name, "Breeze");
        assert_eq!(line.class, 3);
        assert_eq!(line.figure, 31, "the breed times ten plus the gender, as the map's figure");
        assert_eq!((line.size, line.sex, line.level), (100, 1, 12));
        assert_eq!((line.alignment, line.grade, line.show_wings, line.dishonoured), (0, 0, false, false));
        assert_eq!(line.colors, [Some(0xab), None, Some(0x10)]);
        assert_eq!(line.life, 40, "the life left after the last fight");
        assert_eq!(line.stuff, "");
        assert_eq!(line.stats, [0; 9], "only the worn objects give characteristics");
    }

    #[test]
    fn a_second_walk_waits_for_the_first_and_an_unknown_action_moves_nothing() {
        let (mut realm, grid, from) = walking();
        let around = neighbours(&grid, from);
        let (_, first, _) = *around.iter().find(|n| n.2).unwrap();
        let mut s = enter(&mut realm);
        let walk = realm.handle(&mut s, &ClientMessage::RequestMove(walk_to(&grid, from, first)).write());
        let [ServerMessage::Movement { action, .. }] = &walk.messages[..] else { panic!("{walk:?}") };
        let again = realm.handle(&mut s, &ClientMessage::RequestMove(walk_to(&grid, from, first)).write());
        assert_eq!(again.messages, vec![ServerMessage::ActionRefused]);
        realm.handle(&mut s, &ClientMessage::ActionFinished(action + 5).write());
        assert_eq!(realm.place_of(1), None, "another action does not end this walk");
        realm.handle(&mut s, &ClientMessage::ActionFinished(*action).write());
        assert_eq!(realm.place_of(1).map(|p| p.1), Some(first));
    }

    #[test]
    fn the_sheet_of_a_character_grows_with_its_level_and_keeps_its_life_after_a_fight() {
        let mut c = Character {
            id: CharacterId(1),
            account: "conta".into(),
            name: "Bow".into(),
            breed: BreedId(2),
            gender: 0,
            level: 5,
            colors: [Color(Some(1)), Color(Some(2)), Color::NONE],
            place: None,
            life: None,
            xp: None,
            kamas: 0,
            energy: energy::MAX_ENERGY,
            save_point: None,
            jobs: Vec::new(),
        };
        let none = Bonus::default();
        assert_eq!(
            hero_of(&c, &none),
            Hero {
                life: 70,
                max_life: 70,
                ap: 6,
                mp: 3,
                prospecting: 100,
                stats: crate::formulas::FightStats::default(),
                line: fighter_line(&c, &none, 5, 70),
            },
            "level 5: 50 plus 5 per level above 1"
        );
        c.life = Some(20);
        assert_eq!(hero_of(&c, &none).life, 20, "the life left after the last fight");
        c.level = 100;
        c.life = None;
        assert_eq!(
            hero_of(&c, &none),
            Hero {
                life: 545,
                max_life: 545,
                ap: 7,
                mp: 3,
                prospecting: 100,
                stats: crate::formulas::FightStats::default(),
                line: fighter_line(&c, &none, 100, 545),
            },
            "level 100: one more AP"
        );
    }

    /// Bow (character 1, with `kamas` kamas) and Breeze (character 2) of one account, each one in the game on the start
    /// map, on connections 1 and 2. Returns the messages each connection gets from the others.
    fn two_traders(
        kamas: u64,
    ) -> (Realm, Session, Session, std::sync::mpsc::Receiver<ServerMessage>, std::sync::mpsc::Receiver<ServerMessage>)
    {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\nconta:Breeze:2:0:5:-1:-1:-1\n");
        let (tx1, rx1) = std::sync::mpsc::channel();
        realm.presence.open(1, tx1);
        let (tx2, rx2) = std::sync::mpsc::channel();
        realm.presence.open(2, tx2);
        let a = trader(&mut realm, 1, 1);
        let b = trader(&mut realm, 2, 2);
        let bow = realm.characters.named("Bow").unwrap().id;
        realm.characters.get_mut(bow).unwrap().kamas = kamas;
        // what the two of them heard when they entered (Breeze is told to Bow, and the reverse) is not part of a trade
        heard(&rx1);
        heard(&rx2);
        (realm, a, b, rx1, rx2)
    }

    /// A linked session of `account` with the character `character` in the game (after `GC1` and `GI`).
    fn trader(realm: &mut Realm, conn: u64, character: i64) -> Session {
        let mut s = Session::linked(SERVER, conn);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut s, &format!("AT{ticket}"));
        realm.handle(&mut s, &format!("AS{character}"));
        realm.handle(&mut s, "GC1");
        realm.handle(&mut s, "GI");
        s
    }

    fn heard(rx: &std::sync::mpsc::Receiver<ServerMessage>) -> Vec<ServerMessage> {
        rx.try_iter().collect()
    }

    fn invited(realm: &mut Realm, a: &mut Session, b: &mut Session) {
        assert_eq!(realm.handle(a, "ER1|2").messages, vec![ServerMessage::ExchangeAsked { from: 1, to: 2, kind: 1 }]);
        assert_eq!(realm.handle(b, "EA").messages, vec![ServerMessage::ExchangeStarted { kind: 1, target: Some(1) }]);
    }

    #[test]
    fn a_trade_swaps_objects_and_kamas_once_both_are_ready() {
        let (mut realm, mut a, mut b, rx_a, rx_b) = two_traders(500);
        let object = realm.inventories.give("Bow", 9201, 3, "");
        let (rx_a, rx_b) = (rx_a, rx_b);
        invited(&mut realm, &mut a, &mut b);
        assert_eq!(heard(&rx_b), vec![ServerMessage::ExchangeAsked { from: 1, to: 2, kind: 1 }]);
        assert_eq!(heard(&rx_a), vec![ServerMessage::ExchangeStarted { kind: 1, target: Some(2) }]);
        realm.handle(&mut a, &format!("EMO+{object}|2"));
        assert_eq!(
            heard(&rx_b),
            vec![ServerMessage::TradeItem {
                mine: false,
                item: TradeItem { add: true, item: object, quantity: 2, model: Some(9201), effects: String::new() },
            }]
        );
        realm.handle(&mut a, "EMG40");
        heard(&rx_b);
        assert_eq!(
            realm.handle(&mut a, "EK").messages,
            vec![ServerMessage::TradeReady { ready: true, player: 1 }],
            "one side ready is not a trade"
        );
        heard(&rx_b);
        let done = realm.handle(&mut b, "EK").messages;
        assert_eq!(done[0], ServerMessage::TradeReady { ready: true, player: 2 });
        assert_eq!(done.last(), Some(&ServerMessage::ExchangeEnded(String::new())));
        assert!(done.iter().any(
            |m| matches!(m, ServerMessage::ItemsAdded(v) if v.len() == 1 && v[0].model == 9201 && v[0].quantity == 2)
        ));
        assert!(heard(&rx_a).contains(&ServerMessage::ItemQuantity { id: object, quantity: 1 }));
        assert_eq!(realm.inventories.of("Bow").iter().find(|o| o.id == object).map(|o| o.quantity), Some(1));
        let breeze = realm.inventories.of("Breeze");
        assert_eq!(breeze.len(), 1);
        assert_eq!((breeze[0].model, breeze[0].quantity, breeze[0].position), (9201, 2, None));
        assert_eq!(realm.characters.named("Bow").unwrap().kamas, 460);
        assert_eq!(realm.characters.named("Breeze").unwrap().kamas, 40);
        assert!(!realm.presence.trades.busy(1) && !realm.presence.trades.busy(2), "the trade is over for both");
    }

    #[test]
    fn leaving_the_trade_ends_it_for_both_and_changes_nothing() {
        let (mut realm, mut a, mut b, rx_a, _rx_b) = two_traders(500);
        let object = realm.inventories.give("Bow", 9201, 3, "");
        invited(&mut realm, &mut a, &mut b);
        realm.handle(&mut a, &format!("EMO+{object}|1"));
        heard(&rx_a);
        assert_eq!(realm.handle(&mut b, "EV").messages, vec![ServerMessage::ExchangeEnded(String::new())]);
        assert_eq!(heard(&rx_a), vec![ServerMessage::ExchangeEnded(String::new())]);
        assert_eq!(realm.inventories.of("Bow")[0].quantity, 3);
        assert!(realm.inventories.of("Breeze").is_empty());
        assert_eq!(realm.handle(&mut a, "EK"), Reply::default(), "no trade, nothing answered");
    }

    #[test]
    fn changing_the_offer_after_ready_takes_the_ready_marks_back() {
        let (mut realm, mut a, mut b, rx_a, rx_b) = two_traders(500);
        invited(&mut realm, &mut a, &mut b);
        realm.handle(&mut a, "EK");
        heard(&rx_a);
        heard(&rx_b);
        assert_eq!(
            realm.handle(&mut a, "EMG10").messages,
            vec![
                ServerMessage::TradeKamas { mine: true, kamas: 10 },
                ServerMessage::TradeReady { ready: false, player: 1 }
            ]
        );
        assert_eq!(
            heard(&rx_b),
            vec![
                ServerMessage::TradeKamas { mine: false, kamas: 10 },
                ServerMessage::TradeReady { ready: false, player: 1 }
            ]
        );
        assert_eq!(
            realm.handle(&mut b, "EK").messages,
            vec![ServerMessage::TradeReady { ready: true, player: 2 }],
            "a is not ready any more: no swap"
        );
        assert_eq!(realm.characters.named("Bow").unwrap().kamas, 500, "nothing moved");
        assert_eq!(realm.characters.named("Breeze").unwrap().kamas, 0);
    }

    #[test]
    fn cancelling_before_the_accept_ends_the_invitation_for_both() {
        let (mut realm, mut a, mut b, rx_a, rx_b) = two_traders(500);
        realm.handle(&mut a, "ER1|2");
        heard(&rx_b);
        assert_eq!(realm.handle(&mut a, "EV").messages, vec![ServerMessage::ExchangeEnded(String::new())]);
        assert_eq!(heard(&rx_b), vec![ServerMessage::ExchangeEnded(String::new())]);
        assert_eq!(realm.handle(&mut b, "EA"), Reply::default(), "the invitation is gone");
        assert!(heard(&rx_a).is_empty());
    }

    #[test]
    fn refusals_leave_the_trade_as_it_was() {
        let (mut realm, mut a, mut b, _rx_a, _rx_b) = two_traders(500);
        let refused = vec![ServerMessage::ExchangeRefused("E".into())];
        assert_eq!(realm.handle(&mut a, "ER1|1").messages, refused, "not itself");
        assert_eq!(realm.handle(&mut a, "ER1|99").messages, refused, "nobody with that character");
        let object = realm.inventories.give("Bow", 9201, 3, "");
        let other = realm.inventories.give("Breeze", 9202, 1, "");
        invited(&mut realm, &mut a, &mut b);
        assert_eq!(realm.handle(&mut b, "ER1|1").messages, refused, "busy: already in a trade");
        assert_eq!(realm.handle(&mut a, "ER1|2").messages, refused, "busy: already in a trade");
        assert_eq!(realm.handle(&mut a, &format!("EMO+{other}|1")).messages, vec![], "object of another bag");
        assert_eq!(realm.handle(&mut a, &format!("EMO+{object}|4")).messages, vec![], "more than the bag has");
        assert_eq!(realm.handle(&mut a, &format!("EMO+{object}|0")).messages, vec![], "no quantity");
        assert_eq!(realm.handle(&mut a, "EMG501").messages, vec![], "more kamas than it has");
        assert_eq!(realm.handle(&mut a, "EMG-1").messages, vec![], "negative kamas");
        realm.inventories.set_position("Bow", object, Some(1));
        assert_eq!(realm.handle(&mut a, &format!("EMO+{object}|1")).messages, vec![], "worn object");
        realm.inventories.set_position("Bow", object, None);
        realm.presence.leave(2);
        assert_eq!(realm.handle(&mut a, "EK"), Reply::default(), "leaving the map ended the trade");
        assert!(!realm.presence.trades.busy(1));
    }

    #[test]
    fn a_player_who_left_the_map_cannot_be_asked() {
        let (mut realm, mut a, _b, _rx_a, _rx_b) = two_traders(500);
        realm.presence.leave(2);
        assert_eq!(realm.handle(&mut a, "ER1|2").messages, vec![ServerMessage::ExchangeRefused("E".into())]);
    }

    /// Synthetic fishing tables (spec 45 §16): a river fish (skill 124, job 36, from level 0, rods 4001 and 4002, items
    /// 1782 and 1844), the river fish of level 10 (skill 125, rod 4001), and the pichon (skill 136, always works, rod 2188
    /// only), all on object 1 (graphic 7500, 633 ms in use, readies in 1000 ms).
    fn fishing_tables() -> GatherTable {
        GatherTable::parse(
            "124:36:1:0:1782:10:6000:10000:fish:1782,1844:4001,4002\n\
             125:36:1:10:1844:15:6000:10000:fish:1844:4001\n\
             136:36:1:0:2187:5:6000:10000:fish-sure:2187:2188\n",
            "36:none\n",
            "7500:1:633:1000\n",
            "1:0\n2:100\n3:300\n4:600\n",
        )
        .unwrap()
    }

    /// Bow (character 1) at fishing level `level` with `weapon` in hand, in the game on map 1001 with fishing objects on
    /// the cells 200 to 400 (one per attempt), through connection 5.
    fn fisher(level: u32, weapon: u32) -> (Realm, Session, std::sync::mpsc::Receiver<ServerMessage>) {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        realm.gather = fishing_tables();
        realm.items =
            ItemTable::parse("2001:19:1:1:1:1:\n4001:21:1:1:1:1:\n4002:21:1:1:1:1:\n2188:21:1:1:1:1:\n").unwrap();
        realm.maps.set_interactive(1001, (200..=400).map(|c| (c, 7500)).collect());
        realm.gathering.jobs.learn(1, 36, level, 0);
        let rod = realm.inventories.give("Bow", weapon, 1, "");
        assert!(realm.inventories.set_position("Bow", rod, Some(retro_protocol::inventory::slot::WEAPON)));
        let (tx, rx) = std::sync::mpsc::channel();
        realm.presence.open(5, tx);
        let mut s = log_in(&mut realm, 5);
        realm.handle(&mut s, "GI");
        (realm, s, rx)
    }

    /// The duration of the action of a gathering answered to the actor (`fields`: the cell, then the duration).
    fn action_duration(messages: &[ServerMessage]) -> u64 {
        messages
            .iter()
            .find_map(|m| match m {
                ServerMessage::GameAction { fields, .. } => fields.get(1)?.split_once(',')?.1.parse().ok(),
                _ => None,
            })
            .expect("the action of the gathering")
    }

    #[test]
    fn the_pichon_always_works_and_its_catch_is_an_item_and_its_experience() {
        let (mut realm, mut s, rx) = fisher(1, 2188);
        let start = realm.handle(&mut s, "GA500200;136").messages;
        // level 1 at the minimum 0: the time is 15 900 ms, and a working fishing takes half
        assert_eq!(action_duration(&start), 7_950);
        tick(&mut realm, 7_950);
        let got = without_frames(heard(&rx));
        assert!(
            got.iter().any(|m| matches!(m, ServerMessage::QuantityGained { actor: 1, quantity: 1..=2 })),
            "a catch of 1 or 2 units"
        );
        assert!(realm.inventories.of("Bow").into_iter().any(|i| i.model == 2187), "the pichon gives its fish");
        assert!(
            got.contains(&ServerMessage::JobProgress(vec![retro_protocol::inventory::JobProgress {
                job: 36,
                level: 1,
                experience: (0, 5, 100),
            }])),
            "the experience of the pichon"
        );
    }

    #[test]
    fn a_failed_fishing_takes_its_full_time_and_gives_nothing_while_a_working_one_gives_its_catch() {
        let (mut realm, mut s, rx) = fisher(30, 4001);
        // hour 12 of the server clock: a chance of 66.6 for a level from 30 (spec 45 §11); each attempt uses its own
        // instant, so each draw is its own; the first failure is checked, and the others must each give their catch
        let noon = 12 * 3_600_000u64;
        let mut seen_failure = false;
        for i in 0..200u64 {
            let now = noon + i * 1_000;
            realm.clock_ms = now;
            let cell = 200 + i as i32;
            let messages = realm.handle(&mut s, &format!("GA500{cell};124")).messages;
            let duration = action_duration(&messages);
            let full = 13_000;
            assert!(duration == full || duration == full / 2, "the time is full or half");
            tick(&mut realm, now + duration);
            let got = without_frames(heard(&rx));
            let rewarded = got.iter().any(|m| matches!(m, ServerMessage::QuantityGained { .. }));
            if duration == full {
                assert!(!rewarded, "a failed fishing gives nothing");
                assert!(!got.iter().any(|m| matches!(m, ServerMessage::JobProgress(_))), "and no experience");
                seen_failure = true;
                break;
            }
            assert!(rewarded, "a working fishing gives its catch");
        }
        assert!(seen_failure, "a failure in 200 attempts at 66.6 percent");
    }

    #[test]
    fn at_the_sure_hours_a_river_fish_always_works() {
        let (mut realm, mut s, _rx) = fisher(30, 4001);
        for (i, hour) in [23u64, 2, 6, 18].into_iter().enumerate() {
            let now = hour * 3_600_000;
            realm.clock_ms = now;
            let messages = realm.handle(&mut s, &format!("GA500{};124", 200 + i)).messages;
            assert_eq!(action_duration(&messages), 6_500, "hour {hour}: the chance is 100 and the time is halved");
        }
    }

    #[test]
    fn a_fishing_needs_a_rod_of_its_skill_and_the_level_of_its_skill() {
        // an axe does not fish
        let (mut realm, mut s, _rx) = fisher(30, 2001);
        assert!(realm.handle(&mut s, "GA500200;124").messages.is_empty(), "an axe in hand");
        // a rod of the river fish works (4002 is in its list)
        let (mut realm, mut s, _rx) = fisher(30, 4002);
        assert!(!realm.handle(&mut s, "GA500200;124").messages.is_empty(), "a rod of the list");
        // the pichon takes its own rod only
        let (mut realm, mut s, _rx) = fisher(1, 4001);
        assert!(realm.handle(&mut s, "GA500200;136").messages.is_empty(), "the pichon does not take 4001");
        let (mut realm, mut s, _rx) = fisher(1, 2188);
        assert!(!realm.handle(&mut s, "GA500200;136").messages.is_empty(), "its own rod");
        // the level 10 fish is not for a fisher of level 9
        let (mut realm, mut s, _rx) = fisher(9, 4001);
        assert!(realm.handle(&mut s, "GA500200;125").messages.is_empty(), "level 9 is under the minimum 10");
        let (mut realm, mut s, _rx) = fisher(10, 4001);
        assert!(!realm.handle(&mut s, "GA500200;125").messages.is_empty(), "level 10 is enough");
    }

    #[test]
    fn entering_the_game_sends_the_skills_the_progress_and_the_options_of_the_jobs() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        realm.gather = fishing_tables();
        realm.gathering.jobs.learn(1, 2, 1, 0);
        realm.gathering.jobs.learn(1, 36, 30, 2_000);
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(5, tx);
        let mut s = log_in(&mut realm, 5);
        let got = realm.handle(&mut s, "GI").messages;
        let skills = got.iter().find_map(|m| match m {
            ServerMessage::JobSkills(list) => Some(list.clone()),
            _ => None,
        });
        let skills = skills.expect("the skills of the jobs");
        assert_eq!(skills.iter().map(|j| j.job).collect::<Vec<_>>(), vec![2, 36], "the woodcutter, then the fisher");
        assert!(
            got.contains(&ServerMessage::JobOptions { position: 0, options: 0, slots: 0 }),
            "the woodcutter's place"
        );
        assert!(got.contains(&ServerMessage::JobOptions { position: 1, options: 0, slots: 0 }), "the fisher's place");
        let map_complete = got.iter().position(|m| *m == ServerMessage::MapComplete).expect("the map is complete");
        let jobs = got.iter().position(|m| matches!(m, ServerMessage::JobSkills(_))).unwrap();
        assert!(jobs < map_complete, "the jobs come before the map is complete");
    }

    /// Synthetic gathering tables (spec 45 §12): a tree (object 1, graphic 7500) that the woodcutter (job 2) takes with
    /// skill 6 from level 0 (item 303, 10 XP, respawn 6000 to 10000 ms). The woodcutter needs an axe (tool type 19). The
    /// tree is in use for 633 ms and readies in 1000 ms.
    fn woodcutting_tables() -> GatherTable {
        GatherTable::parse(
            "6:2:1:0:303:10:6000:10000\n",
            "2:type:19\n",
            "7500:1:633:1000\n",
            "1:0\n2:100\n3:300\n4:600\n",
        )
        .unwrap()
    }

    /// Recipes of the workshops of the test: the one-kind recipe (9001 from 9101) and the two-kind one (9004 from 9101
    /// and 9102), both for the lumberjack skill (101) of job 2.
    fn craft_recipes() -> Recipes {
        Recipes::parse("2:101:9001:9101*1\n2:101:9004:9101*1;9102*1\n").expect("parses")
    }

    /// The bag of Bow as (model, quantity), in the order of the bag.
    fn bag_of_bow(realm: &Realm) -> Vec<(u32, u32)> {
        realm.inventories.of("Bow").iter().map(|i| (i.model, i.quantity)).collect()
    }

    /// Bow at lumberjack level 10 (three places, a chance of 54 for two kinds) with a workshop cell (200) and the craft
    /// recipes, in the game on map 1001, through connection 5.
    fn craftsman() -> (Realm, Session, std::sync::mpsc::Receiver<ServerMessage>) {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        realm.recipes = craft_recipes();
        realm.maps.set_interactive(1001, vec![(200, 7500)]);
        realm.gathering.jobs.learn(1, 2, 10, 0);
        let (tx, rx) = std::sync::mpsc::channel();
        realm.presence.open(5, tx);
        let mut s = log_in(&mut realm, 5);
        realm.handle(&mut s, "GI");
        (realm, s, rx)
    }

    #[test]
    fn a_workshop_opens_for_a_known_job_on_a_ready_object_with_its_places() {
        let (mut realm, mut s, _rx) = craftsman();
        let opened = realm.handle(&mut s, "GA500200;101");
        assert_eq!(
            opened.messages,
            vec![ServerMessage::CraftStarted { kind: EXCHANGE_CRAFT, slots: 3, skill: 101 }],
            "level 10 has three places"
        );
        assert!(s.craft.is_some());
    }

    #[test]
    fn a_craft_skill_on_a_cell_without_an_object_or_without_the_job_opens_nothing() {
        let (mut realm, mut s, _rx) = craftsman();
        assert!(realm.handle(&mut s, "GA500201;101").messages.is_empty(), "no object on the cell");
        assert!(s.craft.is_none());
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        realm.recipes = craft_recipes();
        realm.maps.set_interactive(1001, vec![(200, 7500)]);
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(5, tx);
        let mut s = log_in(&mut realm, 5);
        realm.handle(&mut s, "GI");
        assert!(realm.handle(&mut s, "GA500200;101").messages.is_empty(), "the job is not known");
        assert!(s.craft.is_none());
    }

    #[test]
    fn a_single_kind_at_level_10_is_always_made_and_the_job_gets_its_experience() {
        let (mut realm, mut s, _rx) = craftsman();
        let ingredient = realm.inventories.give("Bow", 9101, 1, "");
        realm.handle(&mut s, "GA500200;101");
        let put = realm.handle(&mut s, &format!("EMO+{ingredient}|1"));
        assert!(matches!(
            put.messages.as_slice(),
            [ServerMessage::TradeItem { mine: true, item: TradeItem { add: true, quantity: 1, .. } }]
        ));
        let made = realm.handle(&mut s, "EK");
        assert!(made.messages.contains(&ServerMessage::CraftResult(CraftResult::Made(9001))));
        assert!(made.messages.contains(&ServerMessage::ItemRemoved(ingredient)));
        assert!(made.messages.iter().any(|m| matches!(m, ServerMessage::ItemsAdded(v) if v[0].model == 9001)));
        assert!(made.messages.iter().any(|m| matches!(m, ServerMessage::JobProgress(_))), "the job gets experience");
        assert_eq!(bag_of_bow(&realm), vec![(9001, 1)], "the ingredient is gone, the item is in the bag");
        assert_eq!(realm.gathering.jobs.saved(1).iter().find(|(j, _)| *j == 2).map(|(_, xp)| *xp), Some(1));
    }

    #[test]
    fn two_kinds_at_level_10_are_made_about_half_the_time_and_a_failure_still_takes_them() {
        let (mut realm, mut s, _rx) = craftsman();
        realm.inventories.give("Bow", 9101, 300, "");
        realm.inventories.give("Bow", 9102, 300, "");
        realm.handle(&mut s, "GA500200;101");
        let (mut made, mut failed) = (0, 0);
        for attempt in 0..300u64 {
            realm.clock_ms = attempt * 7 + 1;
            let first = realm.inventories.of("Bow").into_iter().find(|i| i.model == 9101).map(|i| i.id).unwrap();
            let second = realm.inventories.of("Bow").into_iter().find(|i| i.model == 9102).map(|i| i.id).unwrap();
            realm.handle(&mut s, &format!("EMO+{first}|1"));
            realm.handle(&mut s, &format!("EMO+{second}|1"));
            let result = realm.handle(&mut s, "EK");
            if result.messages.contains(&ServerMessage::CraftResult(CraftResult::Failed)) {
                failed += 1;
                assert!(result.messages.contains(&ServerMessage::Info { code: "0118".to_owned(), params: None }));
            } else {
                made += 1;
            }
        }
        assert_eq!(made + failed, 300);
        assert!((120..=210).contains(&made), "a chance of 54 in 101 draws: {made} made of 300");
        let left: u32 = bag_of_bow(&realm).iter().filter(|(m, _)| *m == 9101 || *m == 9102).map(|(_, q)| q).sum();
        assert_eq!(left, 0, "every attempt took both ingredients");
    }

    #[test]
    fn a_missing_recipe_empties_the_window_and_takes_nothing() {
        let (mut realm, mut s, _rx) = craftsman();
        let first = realm.inventories.give("Bow", 9101, 1, "");
        let second = realm.inventories.give("Bow", 9102, 1, "");
        realm.handle(&mut s, "GA500200;101");
        realm.handle(&mut s, &format!("EMO+{first}|1"));
        realm.handle(&mut s, &format!("EMO+{second}|1"));
        realm.recipes = Recipes::parse("2:101:9001:9101*1\n").expect("parses");
        let refused = realm.handle(&mut s, "EK");
        assert_eq!(refused.messages, vec![ServerMessage::CraftResult(CraftResult::Impossible)]);
        assert!(s.craft.as_ref().is_some_and(|w| w.put.is_empty()), "the window is emptied");
        assert_eq!(bag_of_bow(&realm).len(), 2, "nothing was taken");
    }

    #[test]
    fn a_third_kind_has_no_place_and_a_quantity_is_kept_to_the_bag() {
        let (mut realm, mut s, _rx) = craftsman();
        let a = realm.inventories.give("Bow", 9101, 2, "");
        let b = realm.inventories.give("Bow", 9102, 1, "");
        let c = realm.inventories.give("Bow", 9103, 1, "");
        let d = realm.inventories.give("Bow", 9104, 1, "");
        realm.handle(&mut s, "GA500200;101");
        let clipped = realm.handle(&mut s, &format!("EMO+{a}|5"));
        assert!(matches!(
            clipped.messages.as_slice(),
            [ServerMessage::TradeItem { item: TradeItem { quantity: 2, .. }, .. }]
        ));
        realm.handle(&mut s, &format!("EMO+{b}|1"));
        realm.handle(&mut s, &format!("EMO+{c}|1"));
        assert!(realm.handle(&mut s, &format!("EMO+{d}|1")).messages.is_empty(), "three places are full");
    }

    #[test]
    fn leaving_the_workshop_closes_it_and_the_ingredients_stay_in_the_bag() {
        let (mut realm, mut s, _rx) = craftsman();
        let ingredient = realm.inventories.give("Bow", 9101, 1, "");
        realm.handle(&mut s, "GA500200;101");
        realm.handle(&mut s, &format!("EMO+{ingredient}|1"));
        let closed = realm.handle(&mut s, "EV");
        assert_eq!(closed.messages, vec![ServerMessage::ExchangeEnded(String::new())]);
        assert!(s.craft.is_none());
        assert_eq!(bag_of_bow(&realm), vec![(9101, 1)]);
    }

    /// Bow (character 1) at woodcutting level 1 with an axe in hand, in the game on map 1001 with the tree on cell 200,
    /// through connection 5. Returns the realm, the session and what connection 5 hears.
    fn woodcutter() -> (Realm, Session, std::sync::mpsc::Receiver<ServerMessage>) {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        realm.gather = woodcutting_tables();
        realm.items = ItemTable::parse("2001:19:1:1:1:1:\n2002:20:1:1:1:1:\n").unwrap();
        realm.maps.set_interactive(1001, vec![(200, 7500)]);
        realm.gathering.jobs.learn(1, 2, 1, 0);
        let axe = realm.inventories.give("Bow", 2001, 1, "");
        assert!(realm.inventories.set_position("Bow", axe, Some(retro_protocol::inventory::slot::WEAPON)));
        let (tx, rx) = std::sync::mpsc::channel();
        realm.presence.open(5, tx);
        let mut s = log_in(&mut realm, 5);
        realm.handle(&mut s, "GI");
        (realm, s, rx)
    }

    /// Moves the clock of the realm to `ms` and brings the due changes of the objects, as the server does each second.
    fn tick(realm: &mut Realm, ms: u64) {
        realm.clock_ms = ms;
        let (characters, items) = (&realm.characters, &realm.items);
        let sheet = |id: i64, stats: bool, inv: &Inventories| gather_sheet(characters, items, id, stats, inv);
        crate::gather::tick(ms, &realm.gather, &mut realm.gathering, &mut realm.inventories, &realm.presence, &sheet);
    }

    /// The frames of the object packets, in order.
    fn frames(messages: &[ServerMessage]) -> Vec<u32> {
        messages
            .iter()
            .filter_map(|m| match m {
                ServerMessage::MapObjects(v) => v.first().map(|o| o.state),
                _ => None,
            })
            .collect()
    }

    fn tree_frame(state: u32) -> ServerMessage {
        ServerMessage::MapObjects(vec![retro_protocol::map::InteractiveState {
            cell: CellId(200),
            state,
            interactive: None,
        }])
    }

    #[test]
    fn a_woodcutter_with_an_axe_cuts_the_tree_gets_the_wood_and_the_tree_comes_back() {
        let (mut realm, mut s, rx) = woodcutter();
        let start = realm.handle(&mut s, "GA500200;6").messages;
        assert_eq!(
            start,
            vec![
                tree_frame(2),
                ServerMessage::GameAction { action: Some(0), kind: 501, fields: vec!["1".into(), "200,11900".into()] },
            ],
            "locked, then the action of 11.9 s (level 1, minimum 0)"
        );
        assert!(heard(&rx).is_empty(), "the actor hears its own packets from the reply, not from the map");
        assert!(realm.handle(&mut s, "GA500200;6").messages.is_empty(), "the tree is locked now");

        tick(&mut realm, 11_899);
        assert!(heard(&rx).is_empty(), "nothing before the duration");
        tick(&mut realm, 11_900);
        let got = heard(&rx);
        let quantity = got
            .iter()
            .find_map(|m| match m {
                ServerMessage::QuantityGained { actor: 1, quantity } => Some(*quantity),
                _ => None,
            })
            .expect("the gain is shown on the map");
        assert!((1..=2).contains(&quantity), "1 to 2 + difference / 5 with difference 1");
        assert!(got.contains(&ServerMessage::JobProgress(vec![retro_protocol::inventory::JobProgress {
            job: 2,
            level: 1,
            experience: (0, 10, 100),
        }])));
        assert_eq!(frames(&got), vec![3], "in use after the reward");
        let wood = realm.inventories.of("Bow").into_iter().find(|i| i.model == 303).map(|i| i.quantity);
        assert_eq!(wood, Some(quantity), "the wood is in the bag");

        tick(&mut realm, 12_532);
        assert!(heard(&rx).is_empty());
        tick(&mut realm, 12_533);
        assert_eq!(frames(&heard(&rx)), vec![4], "not ready after the animation of 633 ms");

        // the respawn is drawn from 6000 to 10000 ms after the reward; then the tree readies for 1000 ms
        let mut seen = Vec::new();
        for ms in 12_534..=23_000 {
            tick(&mut realm, ms);
            seen.extend(frames(&heard(&rx)).into_iter().map(|f| (ms, f)));
        }
        let [(readying_at, 5), (ready_at, 1)] = seen[..] else { panic!("readying then ready, got {seen:?}") };
        assert!((17_900..=21_900).contains(&readying_at), "respawn of 6000 to 10000 ms after the reward at 11900");
        assert_eq!(ready_at, readying_at + 1000);

        let again = realm.handle(&mut s, "GA500200;6").messages;
        assert_eq!(again.first(), Some(&tree_frame(2)), "the tree can be cut again");
    }

    /// The packets of the actor, without the frames of the object (they go to the map).
    fn without_frames(messages: Vec<ServerMessage>) -> Vec<ServerMessage> {
        messages.into_iter().filter(|m| !matches!(m, ServerMessage::MapObjects(_))).collect()
    }

    #[test]
    fn the_first_wood_is_a_new_object_and_the_next_one_stacks_on_it_with_the_game_packets() {
        let (mut realm, mut s, rx) = woodcutter();
        realm.handle(&mut s, "GA500200;6");
        tick(&mut realm, 11_900);
        let [ServerMessage::ItemsAdded(new), ServerMessage::Info { code, params }, ServerMessage::QuantityGained { actor: 1, quantity: first }, ServerMessage::JobProgress(_)] =
            &without_frames(heard(&rx))[..]
        else {
            panic!("a new object, the notice, the quantity, then the progress");
        };
        assert_eq!(code, "021");
        assert_eq!(params.as_deref(), Some(format!("{first}~303").as_str()), "the notice is quantity~model");
        assert_eq!((new.len(), new[0].model, new[0].quantity), (1, 303, *first));
        let id = new[0].id;

        tick(&mut realm, 23_000);
        realm.handle(&mut s, "GA500200;6");
        tick(&mut realm, 34_900);
        let [ServerMessage::ItemQuantity { id: stack, quantity: total }, ServerMessage::Pods { .. }, ServerMessage::Info { .. }, ServerMessage::QuantityGained { actor: 1, quantity: second }, ServerMessage::JobProgress(_)] =
            &without_frames(heard(&rx))[..]
        else {
            panic!("the stack is told with its new total, then the pods, the notice, the quantity and the progress");
        };
        assert_eq!(*stack, id, "the same object");
        assert_eq!(*total, first + second, "the total of the stack");
    }

    #[test]
    fn a_harvest_that_levels_the_job_up_sends_the_level_then_the_sheet_then_the_progress() {
        let (mut realm, mut s, rx) = woodcutter();
        realm.gathering.jobs.learn(1, 2, 1, 95);
        realm.handle(&mut s, "GA500200;6");
        tick(&mut realm, 11_900);
        let [ServerMessage::ItemsAdded(_), ServerMessage::Info { .. }, ServerMessage::QuantityGained { actor: 1, .. }, ServerMessage::JobSkills(list), ServerMessage::JobLevelUp { job: 2, level: 2 }, ServerMessage::Stats(_), ServerMessage::Pods { .. }, ServerMessage::JobOptions { position: 0, options: 0, slots: 0 }, ServerMessage::JobProgress(progress)] =
            &without_frames(heard(&rx))[..]
        else {
            panic!("the reward, then the skills (JS), the level (JN), the sheet and the pods, the options (JO), then the progress (JX)");
        };
        assert_eq!(list.iter().map(|j| j.job).collect::<Vec<_>>(), vec![2], "the job that went up, at its new level");
        assert_eq!(
            progress,
            &vec![retro_protocol::inventory::JobProgress { job: 2, level: 2, experience: (100, 105, 300) }]
        );
    }

    #[test]
    fn cancelling_or_leaving_the_map_does_not_stop_the_harvest_and_the_reward_follows_the_character() {
        let (mut realm, mut s, rx) = woodcutter();
        realm.handle(&mut s, "GA500200;6");
        assert!(realm.handle(&mut s, "GKE0|200").messages.is_empty(), "a cancel has no answer and stops nothing");
        // the character goes to map 1002 before the end: the object is told to map 1001 only
        let actor = retro_protocol::map::Actor::character(
            1,
            "Bow",
            2,
            0,
            CellId(40),
            1,
            retro_protocol::ids::SpriteId(2),
            [Color::NONE; 3],
            &[],
        );
        realm.presence.enter(5, 1002, CharacterId(1), actor);
        tick(&mut realm, 11_900);
        let got = heard(&rx);
        assert!(frames(&got).is_empty(), "nobody on map 1001 is told, the character is on 1002");
        assert!(
            got.iter().any(|m| matches!(m, ServerMessage::QuantityGained { actor: 1, .. })),
            "the reward and its notice still reach the character"
        );
        assert!(realm.inventories.of("Bow").iter().any(|i| i.model == 303), "the wood is in the bag");
    }

    #[test]
    fn a_harvest_ends_in_the_bag_when_the_character_has_disconnected() {
        let (mut realm, mut s, _rx) = woodcutter();
        realm.handle(&mut s, "GA500200;6");
        realm.presence.close(5);
        tick(&mut realm, 11_900);
        assert!(realm.inventories.of("Bow").iter().any(|i| i.model == 303), "the wood is in the bag");
    }

    #[test]
    fn a_job_and_its_experience_are_back_after_a_log_out_and_a_new_start() {
        let path = std::env::temp_dir().join(format!(
            "game-server-metiers-{}-{}.txt",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        ));
        std::fs::write(&path, "conta:Bow:2:0:5:-1:-1:-1\n").unwrap();
        let (mut realm, mut s, _rx) = woodcutter();
        realm.characters = Characters::from_file(&path).unwrap();
        realm.gathering.jobs = crate::gather::JobBook::default();
        realm.gathering.jobs.learn(1, 2, 1, 0);
        realm.handle(&mut s, "GA500200;6");
        tick(&mut realm, 11_900);
        let gathered = realm.gathering.jobs.saved(1);
        assert!(gathered[0].1 > 0, "the harvest gives experience to the job");
        disconnect(&mut realm, &mut s);
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(text, format!("conta:Bow:2:0:5:-1:-1:-1:j2,{}\n", gathered[0].1));

        // a new start reads the file: the job and its experience come back, and the game sends them on entering
        let mut newer = Realm::new(&text);
        newer.gather = woodcutting_tables();
        newer.characters = Characters::from_file(&path).unwrap();
        crate::gather::restore_jobs(&mut newer.gathering.jobs, &newer.gather, newer.characters.all());
        assert_eq!(newer.gathering.jobs.saved(1), gathered);
        let (tx, _rx) = std::sync::mpsc::channel();
        newer.presence.open(5, tx);
        let mut s2 = log_in(&mut newer, 5);
        let entering = newer.handle(&mut s2, "GI");
        assert!(
            entering.messages.iter().any(|m| matches!(m, ServerMessage::JobProgress(v)
                if v.iter().any(|p| p.job == 2 && p.level == newer.gathering.jobs.level(1, 2) && p.experience.1 == gathered[0].1 as i64))),
            "the progress of the job is sent on entering"
        );
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn the_gathering_needs_an_axe_a_job_a_skill_an_object_and_a_ready_cell() {
        let (mut realm, mut s, rx) = woodcutter();
        let axe = realm.inventories.of("Bow").into_iter().find(|i| i.model == 2001).unwrap().id;

        assert!(realm.inventories.set_position("Bow", axe, None));
        assert!(realm.handle(&mut s, "GA500200;6").messages.is_empty(), "no axe in hand");
        assert!(realm.inventories.set_position("Bow", axe, Some(retro_protocol::inventory::slot::WEAPON)));

        realm.gathering.jobs = crate::gather::JobBook::default();
        assert!(realm.handle(&mut s, "GA500200;6").messages.is_empty(), "the job is not known");
        realm.gathering.jobs.learn(1, 2, 0, 0);
        assert!(realm.handle(&mut s, "GA500200;6").messages.is_empty(), "level 0 is not known either");
        realm.gathering.jobs.learn(1, 2, 1, 0);

        assert!(realm.handle(&mut s, "GA500200;7").messages.is_empty(), "a skill the object does not take");
        assert!(realm.handle(&mut s, "GA500201;6").messages.is_empty(), "a cell without an object");
        assert!(heard(&rx).is_empty(), "a refusal sends nothing to anyone");

        assert!(!realm.handle(&mut s, "GA500200;6").messages.is_empty(), "all the checks pass now");
    }

    #[test]
    fn a_wrong_tool_is_refused_and_a_character_entering_the_map_is_told_the_objects_out_of_ready() {
        let (mut realm, mut s, _rx) = woodcutter();
        let axe = realm.inventories.of("Bow").into_iter().find(|i| i.model == 2001).unwrap().id;
        assert!(realm.inventories.set_position("Bow", axe, None));
        let pick = realm.inventories.give("Bow", 2002, 1, "");
        assert!(realm.inventories.set_position("Bow", pick, Some(retro_protocol::inventory::slot::WEAPON)));
        assert!(realm.handle(&mut s, "GA500200;6").messages.is_empty(), "a pickaxe does not cut wood");

        assert!(realm.inventories.set_position("Bow", pick, None));
        assert!(realm.inventories.set_position("Bow", axe, Some(retro_protocol::inventory::slot::WEAPON)));
        assert!(!realm.handle(&mut s, "GA500200;6").messages.is_empty());

        let mut again = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut again, &format!("AT{ticket}"));
        realm.handle(&mut again, "AS1");
        realm.handle(&mut again, "GC1");
        let entered = realm.handle(&mut again, "GI").messages;
        assert!(entered.contains(&tree_frame(2)), "the locked tree comes in the map content");
    }
}
