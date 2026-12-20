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

mod account;
mod alignment;
mod artisan;
mod bank;
mod catalog_actions;
mod cell_action;
mod chat;
mod chest;
mod collector;
mod combat;
mod console;
mod console_admin;
mod console_lot2;
mod console_lot3;
mod console_lot4;
mod dialog;
mod document;
mod dungeon;
mod escort;
mod fight_marks;
mod fight_options;
mod fight_watch;
mod forge;
mod friends;
mod ghost;
mod guild;
mod house;
mod jobs;
mod login;
mod market;
mod merchant;
mod mount;

mod movement;
mod object;
mod park;
mod party;
mod pet;
mod prism;
mod pvp;
mod quests;
mod scenario;
mod shop;
mod stable;
#[cfg(test)]
mod test_support;
mod trade;
mod wedding;
mod zaap;

pub use self::combat::{away_ticks, connected_ticks, respawn_groups};
use self::{combat::*, login::*, movement::*, shop::*};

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

use crate::moderation::{Block, Mark};
use crate::monsters::{group_id, Group, Monsters, GROUP_ID};

use crate::npcs::Npcs;

use crate::parties::{departure_messages, Refusal};

use crate::presence::{ConnId, Presence};

use crate::shops::Shops;

use crate::spells::Spells;

use crate::trades::{Player, Trade};

use crate::zaaps::{KnownZaaps, Zaaps};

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
    /// The capital cost of the base stats by class (spec 46 §6.21); empty without a file.
    pub boost_costs: &'a crate::boost::BoostCosts,
    /// Map and cell of a character whose line has no place.
    pub start: (u32, i32),
    /// A character without a place is born where its class is born (`birth_place`) instead of at `start`.
    pub birth_by_breed: bool,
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
    /// The dungeons (spec 50); empty without a file.
    pub dungeons: &'a crate::dungeons::Dungeons,
    /// The pet models (spec 52 §1); empty without a file.
    pub pets: &'a crate::pets::Pets,
    /// The mount paddocks (spec 52 §3); empty without a file.
    pub paddocks: &'a crate::paddocks::Paddocks,
    /// The zaaps of the maps (spec 46 §11); empty without a file.
    pub zaaps: &'a Zaaps,
    /// The zaaps each character has learned (spec 41 §24).
    pub known_zaaps: &'a KnownZaaps,
    /// The kamas the banks of the accounts hold (spec 21 §4).
    pub banks: &'a crate::bank::Banks,
    /// Quest catalog and each character's progress (spec 41 §26). The progress is written with the character.
    pub quest_books: &'a crate::quests::QuestBooks,
    /// The gathering tables (empty without a directory).
    pub gather: &'a GatherTable,
    /// The recipes of the workshops (spec 46 §10); empty without a file.
    pub recipes: &'a Recipes,
    /// Milliseconds of the server clock: the gathering counts them (tests give their own).
    pub clock_ms: u64,
    /// Drop rate of the server (`system.server.game.rate.drop` of the reference; default 1): it multiplies the chance of
    /// every rolled drop of a won fight.
    pub drop_rate: u32,
    /// The fights against monsters draw a challenge (spec 41 §31); the realm turns it on, most tests leave it off.
    pub fight_challenges: bool,
    /// The turn order of a fight is drawn by initiative when it starts (spec 41 §38); the realm turns it on, most tests
    /// leave it off because they play the character first.
    pub fight_by_initiative: bool,
}

/// Direction the character looks at when it enters (south-east, the client's default).
const ENTRY_DIRECTION: u8 = 1;

/// Longest chat text the server passes on, in characters. A longer one is cut to this (our rule, spec 41 §4f).
const MAX_CHAT_CHARS: usize = 200;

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
    /// The document the character is reading (its link can start a quest), None when none is open.
    document: Option<u32>,
    /// The scripted scene being played (it ends with `TV`), None when none is.
    scene: Option<scenario::Scene>,
    /// The scenes of the smith the character is talking to: the dice and the chest, None when it talks to no smith.
    smith: Option<(u32, u32)>,
    /// Question on screen of the dialog with an NPC, None when no dialog is open.
    talk: Option<u32>,
    /// The NPC model whose script asked the question on screen and the answers it offers (spec 41 §4h2).
    script: Option<(u32, Vec<u32>)>,
    /// NPC model whose shop is open (its items are the offers), None outside a shop.
    shop: Option<u32>,
    /// Fight of the character with a monster group (placement and start), None outside a fight.
    fight: Option<FightId>,
    /// Workshop window open for the character (spec 45 §18), None outside a craft.
    craft: Option<Crafting>,
    /// The instant (server clock, ms) a craft asked with `EK` is made, None when none is waiting (spec 45 §18.11).
    craft_due: Option<u64>,
    /// List of the zaaps open for the character (spec 41 §24): a trip is answered only while it is open.
    zaap: bool,
    /// List of the zaapi open for the character (spec 41 §24): a trip is answered only while it is open.
    zaapi: bool,
    /// The menu of the prisms is open for the character (spec 41 §35): a trip is answered only while it is open.
    prism_menu: bool,
    /// The bank is open for the character (spec 21 §4).
    bank: bool,
    /// The market window open for the character (spec 41 §32), None outside a market.
    market: Option<market::MarketOpen>,
    /// The stand window open for the character: its own, or the one of a merchant (spec 41 §33).
    stand: Option<merchant::StandUse>,
    /// The mount stable is open for the character (spec 52 §5).
    stable: bool,
    /// The exchange with the NPC that brings a ghost pet back is open (spec 52 §7.6).
    ghost: Option<ghost::GhostTrade>,
    /// The number of the collector whose exchange is open for the character (spec 53 §4).
    collecting: Option<u32>,
    /// The dialog on screen is with a banker (its answer 259 opens the bank).
    banker: bool,
    /// The dungeon the door keeper of the dialog on screen opens (spec 50 §2).
    keeper: Option<crate::dungeons::Entrance>,
    /// The NPC model of that keeper.
    keeper_model: Option<u32>,
    /// The notices of the pets of the bag, sent when the game is created (spec 52 §1.8).
    pet_notices: Vec<ServerMessage>,
    /// The house the character stands at and the code window it has open (spec 54).
    house: house::HouseUse,
}

/// The figure of a ghost (spec 41 §23).
const GHOST_FIGURE: u32 = 8004;

/// The energy a character gets back from the phoenix statue (spec 41 §23).
const REVIVE_ENERGY: i64 = 1000;

/// The phoenix statue that brings a ghost back: the map and the cell of it (spec 41 §23).
const PHOENIX_STATUE: (u32, i32) = (8534, 252);

/// Life, action points and movement points of a level 1 character, the same for the twelve classes (read from the
/// game's character rules: life 50 plus 5 per level above 1, 6 AP, 3 MP, and 1 more AP from level 100).
const START_LIFE: i64 = 50;

const START_AP: i64 = 6;

const START_MP: i64 = 3;

/// Pods of the game: 1000, 5 more per point of strength, and 9000 more on top.
/// The base strength and the jobs are not kept by the server yet, so only the strength of the worn objects counts.
const POD_BASE: i64 = 1000;

const POD_EXTRA: i64 = 9000;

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
        out.push(ServerMessage::Stats(sheet(c, &worn_bonus(c, inventories, items))));
    }
    out.push(pods_of(c, items, inventories));
    out
}

impl World<'_> {
    /// The NPCs on `map` as the table has them, with the ones the commands put there and without the ones they took off.
    pub fn npcs_on(&self, map: u32) -> Vec<Actor> {
        self.presence.edits.npcs_on(map, self.npcs.on(map))
    }

    /// The fight placement cells of `map`: the ones a command gave it, else the ones of the table.
    pub fn fight_places(&self, map: u32) -> Option<[Vec<i32>; 2]> {
        match self.presence.edits.places(map) {
            Some(places) => places.clone(),
            None => self.maps.fight_places(map).cloned(),
        }
    }

    /// The placement cells a fight of `map` uses: [`World::fight_places`] without the cells the map does not let a
    /// fighter stand on (inactive, or not walkable in a fight), as the table can come from a source that does not match
    /// the map file. A team left with no cell leaves the map without placement cells, and the fight then takes its
    /// cells from the walkable ones.
    pub fn fight_places_in_use(&self, map: u32) -> Option<[Vec<i32>; 2]> {
        let places = self.fight_places(map)?;
        let Some(grid) = self.maps.grid(map) else {
            return Some(places);
        };
        let kept = places.map(|team| team.into_iter().filter(|&c| grid.walkable(c, true)).collect::<Vec<i32>>());
        kept.iter().all(|team| !team.is_empty()).then_some(kept)
    }

    /// The place a character without one starts at, and the save point it has before it sets one: where its class is
    /// born when `birth_by_breed` is on, else `start`.
    pub fn start_of(&self, id: CharacterId) -> (u32, i32) {
        let born = self.birth_by_breed.then(|| self.characters.get(id)).flatten();
        born.and_then(|c| crate::maps::birth_place(c.breed.0)).unwrap_or(self.start)
    }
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
            document: None,
            scene: None,
            smith: None,
            talk: None,
            script: None,
            shop: None,
            fight: None,
            craft: None,
            craft_due: None,
            zaap: false,
            zaapi: false,
            prism_menu: false,
            bank: false,
            market: None,
            stand: None,
            stable: false,
            ghost: None,
            collecting: None,
            banker: false,
            keeper: None,
            keeper_model: None,
            pet_notices: Vec::new(),
            house: house::HouseUse::default(),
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
        let mut reply = self.handle_line(line, world, tickets);
        self.fill_experience(&mut reply, world);
        // the login lists how many characters the account has here: tell it again when they may have changed
        if let Some(account) =
            self.account.as_deref().filter(|_| ["AT", "AA", "AD"].iter().any(|p| line.starts_with(p)))
        {
            let count = world.characters.of_account(account).count();
            tickets.set_characters(account, self.server, u32::try_from(count).unwrap_or(u32::MAX));
        }
        // the reference refuses a second login only while a character of the account is in the game: from the choice on
        if let (Some(account), Some(_), true) = (self.account.as_deref(), self.selected, line.starts_with("AS")) {
            tickets.enter(account, self.server);
        }
        reply
    }

    /// The sheets in a reply carry the experience bar of the character (`<where its level starts>,<its experience>,<where
    /// the next level starts>`): the sheet builders do not know the level table, so the bar is written here, the one place
    /// every answer of the connection goes through. Without a level table the sheet keeps the bar it was built with.
    fn fill_experience(&self, reply: &mut Reply, world: &World) {
        if world.levels.is_empty() {
            return;
        }
        let Some(c) = self.selected.and_then(|id| world.characters.get(id)) else { return };
        let xp = c.xp.unwrap_or_else(|| world.levels.floor_xp(c.level));
        let bar = format!("{},{},{}", world.levels.floor_xp(c.level), xp, world.levels.floor_xp(c.level + 1).max(xp));
        for message in &mut reply.messages {
            if let ServerMessage::Stats(stats) = message {
                if let Some(group) = stats.groups.first_mut() {
                    *group = bar.clone();
                }
            }
        }
    }

    /// The account of the connection, once its ticket was taken.
    pub fn account_name(&self) -> Option<&str> {
        self.account.as_deref()
    }

    fn handle_line(&mut self, line: &str, world: &mut World, tickets: &mut TicketStore) -> Reply {
        let Ok(message) = ClientMessage::read(line, ClientPhase::Normal) else {
            return self.unread(line);
        };
        if let ClientMessage::SendTicket(ticket) = &message {
            return self.ticket(&ticket.0, tickets);
        }
        let Some(account) = self.account.clone() else {
            return Reply::default();
        };
        let me_id = self.selected.map_or(-1, |c| c.0);
        if self.fight.is_some_and(|id| {
            world.fights.get(id).is_none_or(|f| !f.heroes.contains(&me_id) && !f.spectators.contains(&me_id))
        }) {
            // the fight ended on another connection of its group: this character is back on its map, where it stood
            self.fight = None;
            self.pending = None;
            if let Some(me) = self.selected {
                self.follow_table(me, world);
            }
        }
        self.take_up_fight(world);
        fight_watch::sweep_flags(world);
        match message {
            ClientMessage::RequestRegionalVersion => {
                Reply { messages: vec![ServerMessage::RegionalVersion("0".into())], close: false }
            }
            ClientMessage::RequestQueue => self.queue_position(),
            ClientMessage::Gifts(_) => self.gifts(&account, world),
            ClientMessage::GiftAttribute { model, character } => self.gift_attribute(&account, model, character, world),
            ClientMessage::Identity(_) | ClientMessage::KeyIndex(_) => Reply::default(),
            ClientMessage::Revive(id) => self.revive(&account, id, world),
            ClientMessage::RandomName => self.random_name(world),
            ClientMessage::MimibioteAssociate { keep, eat } => self.mimibiote_associate(keep, eat, world),
            ClientMessage::MimibioteDissociate(id) => self.mimibiote_dissociate(id, world),
            ClientMessage::SwitchCharacter => self.switch_token(&account, tickets),
            ClientMessage::RequestCharacters => {
                Reply { messages: vec![self.list(world.characters, &account)], close: false }
            }
            ClientMessage::SelectCharacter(id) => {
                if world.presence.moderation.is_banned(&account, world.now) {
                    return Reply { messages: vec![], close: true };
                }
                // `SETMAX`: a character without a group does not come in when the server is full
                let full = world.presence.moderation.max_players().is_some_and(|max| {
                    world.presence.playing().len() >= max as usize
                        && world.characters.get(id).is_some_and(|c| crate::commands::group(c.group).is_none())
                });
                if full {
                    return Reply { messages: vec![ServerMessage::SelectionRefused], close: false };
                }
                let mine = world.characters.get(id).filter(|c| c.account == account).map(|c| (c.id, c.name.clone()));
                let messages = match mine {
                    Some((chosen, name)) => {
                        self.selected = Some(chosen);
                        self.merchant_returns(chosen, world);
                        self.tell_friends_of(chosen, world);
                        self.pets_on_login(&name, world, pet::now(world));
                        let mut messages = self.mount_on_login(world, &name);
                        messages.extend(
                            world
                                .characters
                                .get(chosen)
                                .map(|c| ServerMessage::SelectedCharacter(selected(c, world.inventories))),
                        );
                        // the packets between the sheet and the end of the entry, in the order of spec 41 §15b
                        messages.extend(self.entry_packets(chosen, world));
                        // the reference closes the entry with the regeneration interval, or with the life regained
                        // when the character comes back into a fight
                        let in_fight = world
                            .fights
                            .find_by_hero(chosen.0)
                            .and_then(|f| world.fights.get(f))
                            .is_some_and(|f| f.outcome().is_none());
                        messages.push(if in_fight {
                            ServerMessage::LifeRegained(0)
                        } else {
                            ServerMessage::LifeRegenInterval(2000)
                        });
                        messages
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
            ClientMessage::DeleteCharacter { id, answer } => self.delete(&account, id, &answer, world),
            ClientMessage::Speak { channel, text } => self.speak(channel, &text, world),
            ClientMessage::Whisper { name, text } => self.whisper(&name, &text, world),
            ClientMessage::Wings(kind) => self.wings(kind, world),
            ClientMessage::ConquestBalance => self.conquest_balance(world),
            ClientMessage::ConquestBonus => self.conquest_bonus(world),
            ClientMessage::ConquestWorld(kind) => self.conquest_world(kind, world),
            ClientMessage::PrismInfo => self.prism_info(world),
            ClientMessage::PrismJoin => self.prism_join(world),
            ClientMessage::AskDate => self.ask_date(world),
            ClientMessage::WhoIs(name) => self.who_is(&name, world),
            ClientMessage::SetState(kind) => self.set_state(kind, world),
            ClientMessage::Smiley(number) => self.smiley(number, world),
            ClientMessage::Channel { on, channel } => self.set_channel(on, channel, world),
            ClientMessage::AdminCommand(text) => self.console(&text, world),
            ClientMessage::DialogStart(actor) => self.dialog_start(actor, world),
            ClientMessage::DialogAnswer { question, answer } => self.dialog_answer(question, answer, world),
            ClientMessage::MoveItem { id, position, .. } => self.move_item(id, position, world),
            ClientMessage::MountRide => self.mount_ride(world),
            ClientMessage::MountShare(percent) => self.mount_share(percent, world),
            ClientMessage::MountRename(name) => self.mount_rename(&name, world),
            ClientMessage::MountDescribe(id) => self.mount_describe(id, world),
            ClientMessage::MountRelease => self.mount_release(world),
            ClientMessage::StableMove { action, id } => self.stable_move(action, id, world),
            ClientMessage::PenMove { action, id } => self.pen_move(action, id, world),
            ClientMessage::MountBuyPark => self.park_buy(world),
            ClientMessage::MountSellPark(price) => self.park_sell(price, world),
            ClientMessage::MountClosePanel => self.park_close_panel(),
            ClientMessage::MountRemoveObject(cell) => self.park_remove_object(cell, world),
            ClientMessage::MountDescribeInPark(id) => self.mount_describe(id, world),
            ClientMessage::MountCastrate => self.mount_castrate(world),
            ClientMessage::DialogEnd => {
                // the character leaves a dialog it is in: the server answers `DV` (and says nothing when there is none)
                let talking = self.talk.is_some() || self.banker || self.keeper.is_some();
                self.talk = None;
                self.banker = false;
                self.keeper = None;
                if talking {
                    Reply { messages: vec![ServerMessage::DialogEnded], close: false }
                } else {
                    Reply::default()
                }
            }
            ClientMessage::Place(cell) => self.place_fighter(cell, world),
            ClientMessage::Ready(ready) => self.ready(ready, world),
            ClientMessage::UseEmote(1) => self.sit(world),
            ClientMessage::CastSpell { spell, cell } => self.cast(spell, cell, world),
            ClientMessage::UseWeapon(cell) => self.strike(cell, world),
            ClientMessage::PassTurn => self.pass_turn(world),
            ClientMessage::Release => self.release(world),
            ClientMessage::JoinFight(target) => self.join_fight(target, world),
            ClientMessage::FightList => self.fight_list(world),
            ClientMessage::FightDetails(id) => self.fight_details(id, world),
            ClientMessage::FightBlockJoiners => self.fight_option(fight::FightOption::BlockJoiners, world),
            ClientMessage::FightPartyOnly => self.fight_option(fight::FightOption::PartyOnly, world),
            ClientMessage::FightAskHelp => self.fight_option(fight::FightOption::AskHelp, world),
            ClientMessage::FightBlockSpectators => self.fight_option(fight::FightOption::BlockSpectators, world),
            ClientMessage::LeaveFight(target) => self.leave_placement(target, world),
            ClientMessage::SpectateFight(number) => self.spectate_fight(number, world),
            ClientMessage::ExchangeRequest { kind: 0, target } => self.shop_open(target, world),
            ClientMessage::ExchangeRequest { kind: 6, .. } => self.stand_open_own(world),
            ClientMessage::ExchangeRequest { kind: 4, target } => self.stand_open_at(target, world),
            ClientMessage::MarketPut { item, lot, price } if self.stand.is_some() => {
                self.stand_add(item, u32::from(lot), price, world)
            }
            ClientMessage::StoreAdd { item, quantity, price } => self.stand_add(item, quantity, price, world),
            ClientMessage::TradeItem { add: false, item, quantity } if self.stand.is_some() => {
                self.stand_take(item, quantity, world)
            }
            ClientMessage::ShopBuy { model, quantity } if self.stand.is_some() => {
                self.stand_buy(model, quantity, world)
            }
            ClientMessage::MerchantTax => self.merchant_tax(world),
            ClientMessage::MerchantConfirm => self.merchant_confirm(world),
            ClientMessage::PublicMode(on) => self.public_mode(on, world),
            ClientMessage::BookSearch(job) => self.book_search(job, world),
            ClientMessage::ShortcutAdd { place, item } => self.shortcut_add(place, item, world),
            ClientMessage::ShortcutMove { from, to } => self.shortcut_move(from, to, world),
            ClientMessage::ShortcutRemove(place) => self.shortcut_remove(place, world),
            ClientMessage::ObviDissociate { id, .. } => self.obvi_dissociate(id, world),
            ClientMessage::ObviFeed { id, victim, .. } => self.obvi_feed(id, victim, world),
            ClientMessage::ObviSkin { id, skin, .. } => self.obvi_skin(id, skin, world),
            ClientMessage::ShopBuy { model, quantity } => self.shop_buy(model, quantity, world),
            ClientMessage::ShopSell { item, quantity } => self.shop_sell(item, quantity, world),
            ClientMessage::ExchangeLeave => self.leave_exchange(world),
            ClientMessage::AttackCollector(actor) => self.collector_attack(actor, world),
            ClientMessage::AskDuel(target) => self.ask_duel(target, world),
            ClientMessage::AcceptDuel(from) => self.accept_duel(from, world),
            ClientMessage::CancelDuel(_) => self.cancel_duel(world),
            ClientMessage::Aggress(target) => self.aggress(target, world),
            ClientMessage::ExchangeRequest { kind: 8, target } => self.collector_open(target, world),
            ClientMessage::TradeItem { add, item, quantity } if self.house.chest.is_some() => {
                self.chest_item(add, item, quantity, world)
            }
            ClientMessage::TradeKamas(kamas) if self.house.chest.is_some() => self.chest_kamas(kamas, world),
            ClientMessage::TradeItem { add, item, quantity } if self.collecting.is_some() => {
                self.collector_item(add, item, quantity, world)
            }
            ClientMessage::TradeKamas(kamas) if self.collecting.is_some() => self.collector_kamas(kamas, world),
            ClientMessage::ExchangeRequest { kind: kind @ (10 | 11), .. } => self.market_open(kind, world),
            ClientMessage::MarketCategory(category) => self.market_category(category, world),
            ClientMessage::MarketLines(model) => self.market_lines(model, world),
            ClientMessage::MarketAverage(model) => self.market_average(model, world),
            ClientMessage::MarketSearch { category, model } => self.market_search(category, model, world),
            ClientMessage::MarketBuy { line, lot, price } => self.market_buy(line, lot, price, world),
            ClientMessage::MarketPut { item, lot, price } => self.market_put(item, lot, price, world),
            ClientMessage::TradeItem { add: false, item, quantity } if self.market.is_some() => {
                self.market_take(item, quantity, world)
            }
            ClientMessage::ExchangeRequest { kind: 1, target } => self.trade_ask(target, world),
            ClientMessage::ExchangeRequest { kind: 17, target } => self.ghost_open(target, world),
            ClientMessage::ExchangeAccept => self.trade_accept(world),
            ClientMessage::TradeItem { add, item, quantity } if self.bank => self.bank_item(add, item, quantity, world),
            ClientMessage::TradeKamas(kamas) if self.bank => self.bank_kamas(kamas, world),
            ClientMessage::TradeItem { add, item, quantity } if self.ghost.is_some() => {
                self.ghost_item(add, item, quantity, world)
            }
            ClientMessage::TradeItem { add, item, quantity } if self.craft.is_some() => {
                self.craft_item(add, item, quantity, world)
            }
            ClientMessage::TradeItem { add, item, quantity } => self.trade_item(add, item, quantity, world),
            ClientMessage::TradeKamas(kamas) => self.trade_kamas(kamas, world),
            ClientMessage::TradeReady if self.ghost.is_some() => self.ghost_ready(world),
            ClientMessage::TradeReady if self.craft.is_some() => self.craft_ask(world),
            ClientMessage::TradeReady => self.trade_ready(world),
            ClientMessage::DestroyItem { id, quantity } => self.destroy_item(id, quantity, world),
            ClientMessage::DropItem { id, quantity } => self.drop_item(id, quantity, world),
            ClientMessage::UseItem(id) => self.use_item(id, world),
            ClientMessage::UseItemAt { id, cell, .. } => self.use_item_at(id, cell, world),
            ClientMessage::GuildCreate { emblem, name } => self.guild_create(emblem, &name, world),
            ClientMessage::GuildPanelClose => Reply::default(),
            ClientMessage::GuildInfo(what) => self.guild_info(what, world),
            ClientMessage::GuildInvite(name) => self.guild_invite(&name, world),
            ClientMessage::GuildAnswer { accept, inviter } => self.guild_answer(accept, inviter, world),
            ClientMessage::GuildKick(name) => self.guild_kick(&name, world),
            ClientMessage::GuildPromote { member, rank, share, rights } => {
                self.guild_promote(member, rank, share, rights, world)
            }
            ClientMessage::BoostStat(stat) => self.boost_stat(stat, world),
            ClientMessage::BoostSpell(spell) => self.boost_spell(spell, world),
            ClientMessage::GuildBoost(what) => self.guild_boost(Ok(what), world),
            ClientMessage::GuildBoostSpell(spell) => self.guild_boost(Err(spell), world),
            ClientMessage::GuildPlaceCollector => self.collector_place(world),
            ClientMessage::GuildRemoveCollector(id) => self.collector_remove(id, world),
            ClientMessage::PartyInvite(name) => self.party_invite(&name, world),
            ClientMessage::PartyAccept => self.party_accept(world),
            ClientMessage::PartyRefuse => self.party_refuse(world),
            ClientMessage::PartyLeave(target) => self.party_leave(target, world),
            ClientMessage::PartyFollow { on, who } => self.party_follow(on, who, world),
            ClientMessage::PartyFollowAll { on, who } => self.party_follow_all(on, who, world),
            ClientMessage::PartyWhere => self.party_where(world),
            ClientMessage::UseSkill { cell, skill } => match self.use_cell_action(cell, skill, world) {
                Some(reply) => reply,
                None => match self.use_zaap(cell, skill, world) {
                    Some(reply) => reply,
                    None => match self.use_house_object(cell, skill, world) {
                        Some(reply) => reply,
                        None => self.use_skill(cell, skill, world),
                    },
                },
            },
            ClientMessage::PrismMenu => self.prism_menu(world),
            ClientMessage::PrismAttack(prism) => self.prism_attack(prism, world),
            ClientMessage::WeddingAnswer(yes) => self.wedding_answer(yes, world),
            ClientMessage::ChallengeTarget(challenge) => self.challenge_target(challenge, world),
            ClientMessage::FlagCell(cell) => self.flag_cell(cell, world),
            ClientMessage::DocumentClose => self.document_close(),
            ClientMessage::TutorialDone { success, cell, orientation } => {
                self.scene_done(success, cell, orientation, world)
            }
            ClientMessage::DocumentQuest(quest) => self.document_quest(quest, world),
            ClientMessage::HouseBuy => self.house_buy(world),
            ClientMessage::HouseSell(price) => self.house_sell(price, world),
            ClientMessage::HouseClose => Reply::default(),
            ClientMessage::HouseExpel(who) => self.house_expel(who, world),
            ClientMessage::HouseGuild(text) => self.house_guild(&text, world),
            ClientMessage::GuildHouseTeleport(house) => self.guild_house_teleport(house, world),
            ClientMessage::GuildPaddockTeleport(map) => self.guild_paddock_teleport(map, world),
            ClientMessage::JobOptions { position, options, slots } => self.job_options(position, options, slots, world),
            ClientMessage::GuildCollectorDefence { join, collector } => self.collector_defence(join, collector, world),
            ClientMessage::HousePanel(skill) => self.house_panel(skill, world),
            ClientMessage::CodeClose => self.code_close(),
            ClientMessage::CodeEnter(code) => self.code_enter(&code, world),
            ClientMessage::CodeSet(code) => self.code_set(&code, world),
            ClientMessage::ZaapUse(map) => self.zaap_use(map, world),
            ClientMessage::ZaapLeave => self.zaap_leave(),
            ClientMessage::ZaapiUse(map) => self.zaapi_use(map, world),
            ClientMessage::ZaapiLeave => self.zaapi_leave(),
            ClientMessage::PrismUse(map) => self.prism_use(map, world),
            ClientMessage::PrismLeave => self.prism_leave(),
            ClientMessage::FriendList { enemy } => self.friend_list(enemy, world),
            ClientMessage::FriendAdd { enemy, name } => self.friend_add(enemy, &name, world),
            ClientMessage::FriendAddAccount { enemy, nickname } => self.friend_add_account(enemy, &nickname, world),
            ClientMessage::FriendRemove { enemy, nickname } => self.friend_remove(enemy, &nickname, world),
            ClientMessage::FriendNotices(on) => self.friend_notices(on, world),
            ClientMessage::QuestList => self.quest_list(world),
            ClientMessage::QuestSteps(quest) => self.quest_status(quest, world),
            _ => Reply::default(),
        }
    }

    /// The connection of this session closed: a character in a fight stays in it (spec 41 §7). Its turn passes when it
    /// is its turn, and the others of the fight hear what happened. Nothing outside a fight.
    pub fn disconnected(&mut self, world: &mut World) {
        // the game keeps the character when its connection closes, fight or not (spec 45 §17): its jobs go to the file
        crate::persist::save(world);
        self.guild_seen(world);
        if let Some(number) = self.collecting.take() {
            world.presence.collectors.set_exchanging(number, false);
        }
        self.chest_closed(world);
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
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::session::test_support::*;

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
            let result = realm.craft_after_wait(&mut s);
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
    fn a_kind_beyond_the_places_goes_in_and_a_quantity_is_kept_to_the_bag() {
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
        assert_eq!(realm.handle(&mut s, &format!("EMO+{d}|1")).messages.len(), 1, "the game has no limit on the kinds");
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
}
